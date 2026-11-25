using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;

namespace Flux;

/// <summary>ffmpeg: ddagrab + hevc_nvenc, FLV (gelismis, hvc1) olarak stdout'a. Her FLV etiketi boy onekli = tam bir erisim birimi:
/// zamanlayici/AUD tahmini yok, kare bolunmez. Annex-B'ye cevrilip gonderilir.</summary>
public sealed class Capture : IDisposable
{
    static readonly string FfmpegFallback = System.IO.Path.Combine(System.Environment.GetFolderPath(System.Environment.SpecialFolder.LocalApplicationData), @"Microsoft\WinGet\Packages\Gyan.FFmpeg_Microsoft.Winget.Source_8wekyb3d8bbwe\ffmpeg-9.0-full_build\bin\ffmpeg.exe");
    readonly Process p;
    readonly Action<byte[], bool> onAu;
    byte[] buf = new byte[1 << 22]; int len;
    long lastRead;
    volatile bool dead;
    public string Err = "";
    public string Args;

    public readonly bool Hdr;

    /// <param name="hdr">Windows HDR acik: 10 bit (HDR10 PQ BT.2020) yakala, main10 kodla, VUI renk etiketleri</param>
    public static string BuildArgs(Target t, int mbps, int fps, bool hdr = false)
    {
        // Cikis boyutu monitorun modundan gelir (VDD'de mod zaten secilen cozunurluk).
        string dev = t.Adapter != 0 ? $"-init_hw_device d3d11va=dda:{t.Adapter} -filter_hw_device dda " : "";
        string fmt = hdr ? "x2bgr10" : "bgra";
        bool rot = t.Rot is 2 or 4;   // donmus monitor (DMDO_90 yedegi): ddagrab yuzeyi yatay verir, CPU'da cevir
        string dl = t.AName.Contains("NVIDIA") && !rot ? "" : $",hwdownload,format={fmt}";   // Intel cikisi: kareleri NVENC icin sisteme indir
        string tr = t.Rot == 2 ? ",transpose=cclock" : t.Rot == 4 ? ",transpose=clock" : "";
        string col = hdr ? ",setparams=color_primaries=bt2020:color_trc=smpte2084:colorspace=bt2020nc" : "";
        // -nostdin: basliksiz kipte stdin Helm'in komut borusu; ffmpeg onu okumasin
        return $"-hide_banner -nostdin -loglevel error -nostats {dev}" +
               $"-filter_complex ddagrab=output_idx={t.Output}:framerate={fps}:draw_mouse=1:output_fmt={fmt}{dl}{tr}{col} " +
               // bufsize = bir karelik butce (kbit); tamsayi Mbit bolmesi 60+ Mbps'de VBV'yi bir karenin altina dusuruyordu
               $"-c:v hevc_nvenc {(hdr ? "-profile:v main10 " : "")}-preset p1 -tune ull -zerolatency 1 -bf 0 -rc cbr -b:v {mbps}M -maxrate {mbps}M -bufsize {Math.Max(500, mbps * 1000 / fps)}k " +
               // intra-refresh periyodu = -g: kayip kareden sonra goruntu en gec 1 sn'de toparlanir
               $"-intra-refresh 1 -g {fps} -aud 1 -forced-idr 1 -flags low_delay -fps_mode passthrough -flush_packets 1 -flvflags no_duration_filesize -f flv pipe:1";
    }

    public Capture(Target t, int mbps, int fps, bool hdr, Action<byte[], bool> onAu)
    {
        this.onAu = onAu; Hdr = hdr;
        Args = BuildArgs(t, mbps, fps, hdr);
        string m = Environment.GetEnvironmentVariable("MOORLINE_FFMPEG") ?? "";   // Moorline'in buldugu/indirdigi kopya
        string exe = File.Exists(m) ? m : File.Exists(FfmpegFallback) && !OnPath() ? FfmpegFallback : "ffmpeg";
        p = new Process { StartInfo = new ProcessStartInfo(exe, Args) { UseShellExecute = false, CreateNoWindow = true, RedirectStandardOutput = true, RedirectStandardError = true } };
    }

    static bool OnPath() => (Environment.GetEnvironmentVariable("PATH") ?? "").Split(';').Any(d => d != "" && File.Exists(Path.Combine(d, "ffmpeg.exe")));

    // ---- Job Object: Flux nasil biterse bitsin (oldurulme dahil) ffmpeg kalmaz ----
    [DllImport("kernel32")] static extern IntPtr CreateJobObject(IntPtr a, string n);
    [DllImport("kernel32")] static extern bool SetInformationJobObject(IntPtr j, int cls, ref ExtLimits i, int n);
    [DllImport("kernel32")] static extern bool AssignProcessToJobObject(IntPtr j, IntPtr p);
    [StructLayout(LayoutKind.Sequential)]
    struct ExtLimits   // JOBOBJECT_EXTENDED_LIMIT_INFORMATION
    {
        public long UserTime, JobUserTime; public uint Flags; public UIntPtr MinWs, MaxWs; public uint ActiveProcs; public UIntPtr Affinity; public uint Prio, Sched;
        public ulong R, W, O, Rb, Wb, Ob;   // IO_COUNTERS
        public UIntPtr ProcMem, JobMem, PeakProcMem, PeakJobMem;
    }
    static readonly IntPtr Job = MakeJob();
    static IntPtr MakeJob()
    {
        var j = CreateJobObject(IntPtr.Zero, null);
        var i = new ExtLimits { Flags = 0x2000 };   // JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE; tutamac surecle olur
        SetInformationJobObject(j, 9, ref i, Marshal.SizeOf<ExtLimits>());
        return j;
    }

    public void Start()
    {
        p.Start();
        AssignProcessToJobObject(Job, p.Handle);
        new Thread(() => { try { Err += p.StandardError.ReadToEnd(); } catch { } }) { IsBackground = true }.Start();
        new Thread(ReadLoop) { IsBackground = true, Name = "flux-read" }.Start();
    }

    void ReadLoop()
    {
        var s = p.StandardOutput.BaseStream; var tmp = new byte[1 << 20];
        try
        {
            int n;
            while (!dead && (n = s.Read(tmp, 0, tmp.Length)) > 0) { lastRead = Stopwatch.GetTimestamp(); Feed(tmp, n); }
        }
        catch { }
        dead = true;
    }

    /// <summary>FLV etiketlerini ayikla: [u8 tur][u24 boy][u32 zaman+akis id 7 bayt][veri][u32 onceki boy]. Ilk 13 bayt dosya basligi.</summary>
    void Feed(byte[] d, int n)
    {
        if (len + n > buf.Length) Array.Resize(ref buf, Math.Max(buf.Length * 2, len + n));
        Buffer.BlockCopy(d, 0, buf, len, n); len += n;
        int pos = 0;
        if (!header) { if (len < 13) return; pos = 13; header = true; }
        while (len - pos >= 11)
        {
            int sz = buf[pos + 1] << 16 | buf[pos + 2] << 8 | buf[pos + 3];
            if (len - pos < 11 + sz + 4) break;
            if (buf[pos] == 9 && sz > 5) Video(pos + 11, sz);
            pos += 11 + sz + 4;
        }
        Buffer.BlockCopy(buf, pos, buf, 0, len - pos); len -= pos;
    }

    /// <summary>Gelismis FLV HEVC etiketi: b0 = 0x80 | kareTuru&lt;&lt;4 | paketTuru, sonra 'hvc1'. 0 = hvcC, 1 = CTS(3)+kare, 3 = kare.</summary>
    void Video(int o, int sz)
    {
        int b0 = buf[o], pt = b0 & 0x0f; bool key = (b0 >> 4 & 7) == 1;
        if ((b0 & 0x80) == 0) return;
        if (pt == 0) { ps = HvcC(o + 5, sz - 5); return; }
        if (pt != 1 && pt != 3) return;
        int a = o + (pt == 1 ? 8 : 5), e = o + sz;
        var au = new MemoryStream(sz + (ps?.Length ?? 0) + 64);
        bool first = true;
        while (a + nl <= e)
        {
            int l = 0; for (int k = 0; k < nl; k++) l = l << 8 | buf[a + k];
            a += nl; if (l <= 0 || a + l > e) break;
            bool aud = (buf[a] >> 1 & 0x3f) == 35;
            if (first && !aud && key && ps != null) au.Write(ps);
            au.Write(StartCode); au.Write(buf, a, l);
            if (first && aud && key && ps != null) au.Write(ps);   // anahtar karede VPS/SPS/PPS AUD'dan hemen sonra
            first = false; a += l;
        }
        if (au.Length > 0 && !dead) onAu(au.ToArray(), key);
    }

    static readonly byte[] StartCode = [0, 0, 0, 1];
    byte[] ps; int nl = 4; bool header;

    /// <summary>HEVCDecoderConfigurationRecord: 22 bayt sabit, [21]&amp;3 = uzunluk boyu-1, [22] dizi sayisi; her dizi: tur, u16 adet, (u16 boy + NAL)*.</summary>
    byte[] HvcC(int o, int sz)
    {
        if (sz < 23) return ps;
        nl = (buf[o + 21] & 3) + 1;
        var m = new MemoryStream();
        int a = o + 23, e = o + sz;
        for (int k = 0, arrays = buf[o + 22]; k < arrays && a + 3 <= e; k++)
        {
            int cnt = buf[a + 1] << 8 | buf[a + 2]; a += 3;
            for (int j = 0; j < cnt && a + 2 <= e; j++)
            {
                int l = buf[a] << 8 | buf[a + 1]; a += 2;
                if (a + l > e) break;
                m.Write(StartCode); m.Write(buf, a, l); a += l;
            }
        }
        return m.ToArray();
    }

    // dup_frames acik: durgun ekranda da kare gelir; 2 sn sessizlik = takildi (HDR/mod degisimi)
    public bool Alive
    {
        get
        {
            try
            {
                return !dead && !p.HasExited &&
                    (lastRead == 0 ? (DateTime.Now - p.StartTime).TotalSeconds < 5 : (Stopwatch.GetTimestamp() - lastRead) < 2 * Stopwatch.Frequency);
            }
            catch { return false; }   // surec hic baslamadiysa
        }
    }

    public void Dispose()
    {
        dead = true;
        try { if (!p.HasExited) p.Kill(true); } catch { }
        p.Dispose();
    }
}
