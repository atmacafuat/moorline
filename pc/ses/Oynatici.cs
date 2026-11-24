using System.Runtime.InteropServices;
using Windows.Media;
using Windows.Media.Audio;
using Windows.Media.MediaProperties;
using Windows.Media.Render;
using WinRT;

namespace Ses;

[ComImport, Guid("5b0d3235-4dba-4d44-865e-8f1d0e4fd04d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
unsafe interface IMemoryBufferByteAccess { void GetBuffer(out byte* buffer, out uint capacity); }

/// <summary>
/// Yol 2 oynatıcı: titreşim tamponu (tek üretici/tek tüketici halka, float stereo 48k) + AudioGraph.
/// Üretici (ağ iş parçacığı) Yaz() ile s16 paket ekler; tüketici AudioGraph kuantumu. Saat kayması: tampon
/// doluluğunun ortalaması hedeften saparsa okuma hızı en çok ±%0,5 değişir (doğrusal ara değer). Boşalınca
/// sessizlik + yeniden dolum (hedefe kadar), taşınca paket atılır. Oynatma yolunda yönetilen ayırma yok
/// (kare havuzu); WinRT buffer/başvuru sarmalayıcıları kuantum başına küçük kalır.
/// </summary>
sealed class Oynatici
{
    public const int SR = 48000;
    const int CAP = SR * 2;                 // 2 sn kare
    readonly float[] halka = new float[CAP * 2];
    long yazF;                              // yazılan kare (üretici)
    long okF;                               // okunan tam kare (tüketici yayınlar)
    double okPoz;                           // kesirli okuma konumu (yalnız tüketici)
    double ort;                             // doluluk ortalaması (kare)
    bool doluyor = true;
    long kirpKare = -1;                     // dolumdan sonra başlangıç fazlasına bakılacak Kare (-1: yok)
    public volatile int HedefMs = 40;
    public long Dusen, Bosalma, Kare;
    public double Oran = 1;
    float kazanc = 1;
    public float SolK = 1, SagK = 1;          // kanal dengesi (Denge())

    /// <summary>Denge -1 (sol) .. 1 (sağ) → kanal kazançları; yalnız karşı kanal kısılır, ortada ikisi 1.</summary>
    public static (float sol, float sag) Denge(float b) { b = Math.Clamp(b, -1, 1); return (Math.Min(1, 1 - b), Math.Min(1, 1 + b)); }

    AudioGraph graf;
    AudioFrameInputNode giris;
    readonly AudioFrame[] havuz = new AudioFrame[8];
    int havuzI;
    public int GrafGecikmeMs;
    public bool Caliyor => graf != null;
    public string Hata = "";

    int HedefF => HedefMs * SR / 1000;
    public double TamponMs => (Volatile.Read(ref yazF) - Volatile.Read(ref okF)) * 1000.0 / SR;
    public double OrtMs => ort * 1000.0 / SR;

    public float Kazanc { set { kazanc = value; if (giris != null) giris.OutgoingGain = value; } }

    /// <summary>s16le stereo; false = taşma, atıldı.</summary>
    public unsafe bool Yaz(byte* p, int bayt)
    {
        int n = bayt / 4;
        long w = yazF, dolu = w - Volatile.Read(ref okF);
        if (dolu + n > Math.Min(CAP - 1, HedefF * 3 + SR / 10)) { Dusen++; return false; }  // hedef*3 + 100 ms üstü fazlalık
        short* s = (short*)p;
        for (int i = 0; i < n; i++)
        {
            int j = (int)((w + i) % CAP) * 2;
            halka[j] = s[2 * i] * (1f / 32768f);
            halka[j + 1] = s[2 * i + 1] * (1f / 32768f);
        }
        Volatile.Write(ref yazF, w + n);
        return true;
    }

    /// <summary>Yeni akış: tampon boşaltılır, yeniden dolum.</summary>
    public void Sifirla()
    {
        lock (this) { okPoz = yazF; Volatile.Write(ref okF, yazF); ort = 0; doluyor = true; Oran = 1; }
    }

    public unsafe void Doldur(float* o, int m)
    {
        lock (this)
        {
            long w = Volatile.Read(ref yazF);
            double dolu = w - okPoz;
            ort = ort == 0 ? dolu : ort + (dolu - ort) * 0.03;   // ~0,3 sn zaman sabiti (10 ms kuantum)
            if (doluyor)
            {
                if (dolu < HedefF) { new Span<float>(o, m * 2).Clear(); return; }
                doluyor = false; ort = dolu; kirpKare = Kare + SR / 2;
            }
            int h = HedefF;
            // Grafik geç başlarsa (AudioGraph açılışı 40-200 ms, makineye göre) tampon hedefi aşar; fazlası
            // ±%0,5 hız düzeltmesiyle ancak dakikalar içinde erir. Dolumdan 0,5 sn sonra (başlangıç çekişi
            // geçmiş, ortalama oturmuş) bir kez bakılır: ortalama hedef+10 ms üstündeyse ortalamanın fazlası
            // atılır (anlık doluluk değil: titreşimde paylı ortalama hedefte kalır). Tek sefer: sürekli akışta
            // titreşim davranışı değişmez.
            if (kirpKare >= 0 && Kare >= kirpKare)
            {
                kirpKare = -1;
                double at = Math.Min(ort - h, dolu - h / 2);
                if (ort > h + SR / 100 && at > 0) { okPoz += at; Volatile.Write(ref okF, (long)okPoz); ort -= at; }
            }
            Oran = 1 + Math.Clamp((ort - h) / SR * 0.5, -0.005, 0.005);  // 10 ms sapma → %0,5 (tavan, ~8 sent)
            double r = okPoz;
            for (int i = 0; i < m; i++)
            {
                long a = (long)r;
                if (a + 1 >= w)
                {   // boşaldı: kalan sessizlik, hedefe kadar yeniden dolum
                    new Span<float>(o + i * 2, (m - i) * 2).Clear();
                    Bosalma++; doluyor = true; r = Math.Min(r, w); break;
                }
                float f = (float)(r - a);
                int j0 = (int)(a % CAP) * 2, j1 = (int)((a + 1) % CAP) * 2;
                o[2 * i] = (halka[j0] + (halka[j1] - halka[j0]) * f) * SolK;
                o[2 * i + 1] = (halka[j0 + 1] + (halka[j1 + 1] - halka[j0 + 1]) * f) * SagK;
                r += Oran;
            }
            okPoz = r;
            Kare += m;
            Volatile.Write(ref okF, (long)r);
        }
    }

    public async Task<bool> Baslat()
    {
        if (graf != null) return true;
        var ayar = new AudioGraphSettings(AudioRenderCategory.Media)
        {
            QuantumSizeSelectionMode = QuantumSizeSelectionMode.LowestLatency,
            DesiredRenderDeviceAudioProcessing = Windows.Media.AudioProcessing.Raw,
        };
        var g = await AudioGraph.CreateAsync(ayar);
        if (g.Status != AudioGraphCreationStatus.Success) { Hata = "AudioGraph: " + g.Status; return false; }
        var cikis = await g.Graph.CreateDeviceOutputNodeAsync();
        if (cikis.Status != AudioDeviceNodeCreationStatus.Success) { g.Graph.Dispose(); Hata = "çıkış: " + cikis.Status; return false; }
        var enc = AudioEncodingProperties.CreatePcm(SR, 2, 32);
        enc.Subtype = MediaEncodingSubtypes.Float;
        var n = g.Graph.CreateFrameInputNode(enc);
        n.OutgoingGain = kazanc;
        n.AddOutgoingConnection(cikis.DeviceOutputNode);
        for (int i = 0; i < havuz.Length; i++) havuz[i] ??= new AudioFrame((uint)(SR / 10 * 8));  // 100 ms kapasite
        n.QuantumStarted += Kuantum;
        graf = g.Graph; giris = n;
        GrafGecikmeMs = (int)(graf.LatencyInSamples * 1000L / Math.Max(1, graf.EncodingProperties.SampleRate))
                        + graf.SamplesPerQuantum * 1000 / (int)Math.Max(1, graf.EncodingProperties.SampleRate);
        Hata = "";
        graf.Start();
        return true;
    }

    public void Durdur()
    {
        var g = graf; graf = null;
        if (g == null) return;
        giris.QuantumStarted -= Kuantum;
        try { g.Stop(); } catch { }
        g.Dispose(); giris = null;
    }

    unsafe void Kuantum(AudioFrameInputNode s, FrameInputNodeQuantumStartedEventArgs e)
    {
        int m = e.RequiredSamples;
        if (m <= 0) return;
        m = Math.Min(m, SR / 10);
        var kare = havuz[havuzI++ & 7];   // ponytail: 8 karelik döngü, kuyruk 1-2 kare tutar; sorun çıkarsa kuantum başı yeni AudioFrame
        using (var b = kare.LockBuffer(AudioBufferAccessMode.Write))
        {
            b.Length = (uint)(m * 8);
            using var r = b.CreateReference();
            r.As<IMemoryBufferByteAccess>().GetBuffer(out byte* p, out _);
            Doldur((float*)p, m);
        }
        s.AddFrame(kare);
    }
}
