using System.IO;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;

namespace Flux;

public sealed class AuthFailed : Exception { public AuthFailed() : base("Kod reddedildi") { } }

/// <summary>Arayuze giden durum kodu (Link.Status). Son: yeniden denemek ise yaramaz, Link durur.</summary>
public sealed class DurumHata(string kod, bool son = false) : IOException(kod) { public string Kod => Message; public bool Son => son; }

/// <summary>Yakalama yeniden deneme sirasi: once hemen (mod/HDR degisimi), sonra artan aralik, 6'dan sonra vazgec.</summary>
public sealed class Yeniden
{
    static readonly int[] Ms = [0, 500, 1000, 2000, 4000, 8000];
    int n;
    /// <param name="saglam">son yakalama bir sure duzgun kare verdi: sayac bastan</param>
    /// <returns>beklenecek ms; -1 = vazgec</returns>
    public int Sonraki(bool saglam) { if (saglam) n = 0; return n < Ms.Length ? Ms[n++] : -1; }
}

/// <summary>Bir telefon oturumu: AUTH/HELLO, monitor modu, CONFIG, yakalama+gonderim, ACK/gecikme, girdi.</summary>
public sealed class Session
{
    public volatile string Phone = "";
    public volatile string ResText = "";
    public volatile Target Tgt;
    public double Fps, Mbps, LatMs, MaxLatMs;
    public long Sent, Dropped, Acked, Bytes;
    /// <summary>Telefona goruntu gidiyor (ilk kareden sonra). Oturumun surmesi: acik.</summary>
    public volatile bool Live;
    volatile bool acik;
    /// <summary>Link'te durur: telefon yeniden baglansa da sayac sifirlanmaz.</summary>
    public Yeniden Dene = new();
    volatile DurumHata bitis;
    long bekleAt, ilkKare, sonKare;   // TickCount64; bekleAt > 0: yakalama kapali, o ana kadar bekleniyor
    string sonKod;
    public string FfmpegErr => cap?.Err ?? "";

    readonly object wl = new(), ql = new();
    readonly Queue<long> inflight = new();
    Socket s; Capture cap; volatile bool sentKey;
    Sec sec;   // Wi-Fi'da el sikismasindan sonra; USB'de null
    /// <summary>Arayuz icin: baglanti sifreli mi (Wi-Fi v2).</summary>
    public volatile bool Secure;
    long lastAckUs;
    /// <summary>Telefon "Ayir" dedi (SETTINGS ayir:1): Link bir sure yeniden baglanmaz.</summary>
    public volatile bool Ayrildi;
    public Action<byte[], bool> Tap;   // self-test: gonderilen birimleri gozlemle
    public Action HedefDene;   // self-test: hedef ekranin kaybolmasini taklit et (Start basinda, firlatir)

    public void Close() { try { s?.Close(); } catch { } }

    /// <summary>Telefon SETTINGS yolladi ve ayarlar degisti: arayuz kendini esitlesin.</summary>
    public static event Action SettingsChanged;

    Cfg cfg; Target fixedTg; int nw, nh, hz, curW, curH, curRate, curPos;
    readonly object rc = new();

    /// <param name="code">Wi-Fi'da 6 haneli kod, USB'de "usb"</param>
    public void Run(Socket sock, string code, Cfg cfg, Target fixedTarget = null)
    {
        s = sock; s.NoDelay = true; s.SendTimeout = 2000; s.ReceiveTimeout = 6000;
        this.cfg = cfg; fixedTg = fixedTarget;
        try
        {
            (byte t, byte[] d) f;
            if (code == "usb")
            {
                // USB: usbmux tuneli, sifresiz (telefon "usb"yi yalniz yerel donguden kabul eder)
                Wire.Send(s, wl, Wire.Auth, Encoding.UTF8.GetBytes(JsonSerializer.Serialize(new { code })));
                try { f = Wire.Read(s); }
                catch (SocketException e) when (e.SocketErrorCode == SocketError.TimedOut) { throw new DurumHata("telefon_yanitsiz"); }
                catch (Exception e) when (e is IOException or SocketException) { throw new DurumHata("uygulama_kapali"); }
            }
            else
            {
                // Wi-Fi: ECDH + kod onayi, sonra her cerceve AES-GCM (Wire.PcHandshake)
                sec = Wire.PcHandshake(s, wl, code);
                Secure = true;
                f = Wire.Read(s, sec);
            }
            if (f.t != Wire.Hello) throw new IOException("HELLO yok");
            using var hj = JsonDocument.Parse(f.d);
            var hr = hj.RootElement;
            Phone = hr.GetProperty("name").GetString();
            nw = hr.GetProperty("w").GetInt32(); nh = hr.GetProperty("h").GetInt32();
            cfg.NW = nw; cfg.NH = nh;
            hz = hr.TryGetProperty("hz", out var hzE) ? Math.Clamp(hzE.GetInt32(), 30, 120) : 60;

            acik = true;
            new Thread(PingLoop) { IsBackground = true }.Start();
            try { lock (rc) Start(true); }
            catch (Exception e) when (e is not DurumHata) { Log("yakalama baslamadi: " + e.Message); throw new DurumHata("hata_yakalama"); }
            new Thread(StatLoop) { IsBackground = true }.Start();
            ReadLoop();
        }
        catch when (bitis != null) { throw bitis; }
        finally
        {
            acik = Live = false;
            try { s.Close(); } catch { }
            // Apply/Watchdog rc altinda yeni yakalama kuruyor olabilir: bitmesini bekle, sonra kapat (sahipsiz ffmpeg/ekran kalmasin)
            lock (rc) { try { cap?.Dispose(); } catch { } }
            applyT.Dispose();
            lock (wl) sec?.Dispose();
        }
    }

    /// <summary>rc kilidi altinda: (gerekirse) sanal ekrani ayarla, CONFIG yolla, yakalamayi baslat.</summary>
    void Start(bool attach)
    {
        HedefDene?.Invoke();
        var (w, h) = cfg.Size(nw, nh);
        Target tg = attach ? fixedTg : Tgt;
        if (tg == null)
        {
            // sanal ekran yok ya da takilamadi: ana ekrani sessizce aynalama; yalniz ayarda acikca secilen monitor
            bool var = Display.VddDevice() != null;
            tg = var ? Display.AttachVdd(w, h, hz, cfg.Pos) : Display.Bul(cfg.Monitor);
            if (tg == null) throw new DurumHata("hata_sanal_ekran", !var);
        }
        if (!tg.Vdd) { w = tg.W; h = tg.H; }   // secilen monitoru oldugu gibi yakala
        Tgt = tg; ResText = $"{tg.W}x{tg.H}";
        curW = w; curH = h; curRate = cfg.Mbps; curPos = cfg.Pos;
        SendConfig();
        ps = null; sentKey = false; lock (ql) inflight.Clear();
        bekleAt = ilkKare = 0;
        Capture c = null;
        c = new Capture(tg, cfg.Mbps, Math.Min(hz, 60), Display.Hdr(tg.Device), (au, key) => { if (cap == c) OnAu(au, key); });   // eski yakalamanin artiklari gitmesin
        cap = c;
        c.Start();
        sonKod = null;
    }

    static readonly string LogPath = Path.Combine(Path.GetTempPath(), "flux.log");
    static void Log(string m) { try { if (new FileInfo(LogPath) is { Exists: true, Length: > 262144 }) File.Delete(LogPath); File.AppendAllText(LogPath, $"{DateTime.Now:HH:mm:ss} {m}\n"); } catch { } }

    // ffmpeg'in NVENC'i hic acamadigini soyleyen satirlari ("nvenc" tek basina olmaz: her satirin onekinde gecebilir)
    static readonly Regex Nv = new("nvcuda|nvEncodeAPI|No capable devices", RegexOptions.IgnoreCase),
        EskiSurucu = new("required nvenc API|required Nvidia driver", RegexOptions.IgnoreCase);   // kart var, surucu eski

    /// <summary>ddagrab masaustu erisimini kaybedince (yeni pencere, mod degisimi) ffmpeg kapanir; yeniden baslat (Yeniden sirasiyla, sonra vazgec).</summary>
    void Watchdog()
    {
        lock (rc)
        {
            if (!acik || cap == null) return;
            long simdi = Environment.TickCount64;
            if (bekleAt > simdi) return;
            if (bekleAt == 0)
            {
                bool hdrFlip = cap.Alive && Display.Hdr(Tgt.Device) != cap.Hdr;   // HDR acildi/kapandi: dogru bit derinligiyle yeniden kur
                if (cap.Alive && !hdrFlip) return;
                string err = cap.Err.Trim();
                cap.Dispose();
                Log(hdrFlip ? "HDR degisti, yakalama yeniden kuruluyor" : $"yakalama durdu, yeniden baslatiliyor: {err}");
                if (!hdrFlip)
                {
                    // kilit ekrani / UAC: masaustu yakalanamaz ama gecici; deneme hakki harcanmaz
                    if (!Display.MasaustuAcik()) { Live = false; bekleAt = simdi + 1000; return; }
                    string kod = EskiSurucu.IsMatch(err) ? "hata_surucu" : Nv.IsMatch(err) ? "hata_nvidia" : sonKod ?? "hata_yakalama";
                    bool saglam = ilkKare > 0 && sonKare - ilkKare >= 3000;
                    ilkKare = sonKare = 0;   // bir kez sayilir: Start kare gelmeden firlatirsa sayac yeniden sifirlanmasin
                    int ms = kod is "hata_nvidia" or "hata_surucu" && Sent == 0 ? -1 : Dene.Sonraki(saglam);
                    if (ms < 0) { Log("vazgecildi: " + kod); bitis = new DurumHata(kod, true); Close(); return; }
                    if (ms > 0) { Live = false; bekleAt = simdi + ms; return; }
                }
            }
            bekleAt = 0;
            try
            {
                // topoloji degismis olabilir (output_idx kayar): hedefi tazele, VDD kaybolduysa yeniden tak
                if (Tgt != null) Tgt = Display.List().FirstOrDefault(t => t.Device == Tgt.Device) ?? (Tgt.Vdd && fixedTg == null ? null : Tgt);
                Start(false);
            }
            catch (Exception e)
            {
                Live = false;
                var d = e as DurumHata; sonKod = d?.Kod;
                Log("yeniden baslatma hatasi: " + e.Message);
                if (d?.Son == true) { bitis = d; Close(); }
            }
        }
    }

    void SendConfig()
    {
        var t = Tgt;
        var j = JsonSerializer.Serialize(new { w = t.W, h = t.H, codec = "hevc", res = cfg.ResIndex, rate = cfg.Mbps, rot = cfg.Rot, link = cfg.Mode });
        try { Wire.Send(s, wl, Wire.Config, Encoding.UTF8.GetBytes(j), c: sec); } catch { }
    }

    /// <summary>Ayarlar degisti: gerekirse kodlayiciyi/sanal ekrani yeniden kur, konumu tasi, yeni CONFIG yolla.</summary>
    public void Apply() => applyT.Change(300, Timeout.Infinite);   // ard arda gelen ayarlari birlestir (kaydirici)

    readonly Timer applyT;
    public Session() { applyT = new Timer(_ => DoApply()); }

    void DoApply()
    {
        lock (rc)
        {
            if (!acik || cap == null) return;
            try
            {
                var (w, h) = cfg.Size(nw, nh);
                bool mode = fixedTg == null && Tgt.Vdd && (w != curW || h != curH), rate = cfg.Mbps != curRate;
                if (mode || rate) { cap.Dispose(); if (mode) Tgt = null; Start(false); }
                else
                {
                    if (cfg.Pos != curPos && Tgt.Vdd)
                    {
                        Display.Place(Tgt.Device, cfg.Pos);
                        Tgt = Display.List().FirstOrDefault(t => t.Device == Tgt.Device) ?? Tgt;
                    }
                    curPos = cfg.Pos; SendConfig();
                }
            }
            catch { Close(); }
        }
    }

    void OnSettings(byte[] d)
    {
        try
        {
            using var j = JsonDocument.Parse(d); var r = j.RootElement;
            if (r.TryGetProperty("ayir", out var ayE) && ayE.TryGetInt32(out int ay) && ay == 1) { Ayrildi = true; Close(); return; }
            if (r.TryGetProperty("res", out var e) && e.TryGetInt32(out int res)) cfg.ResIndex = Math.Clamp(res, 0, 2);
            if (r.TryGetProperty("rate", out e) && e.TryGetInt32(out int rate)) cfg.SetMbps(Math.Clamp(rate, 10, 150));
            if (r.TryGetProperty("rot", out e) && e.TryGetInt32(out int rot)) cfg.Rot = rot == 1 ? 1 : 0;
            cfg.Save();
        }
        catch { return; }
        SettingsChanged?.Invoke();
        Apply();
    }

    void PingLoop()
    {
        try { while (s.Connected && acik) { Thread.Sleep(2000); Wire.Send(s, wl, Wire.Ping, default, c: sec); } } catch { }
    }

    void ReadLoop()
    {
        while (true)
        {
            var (t, d) = Wire.Read(s, sec);   // 6 sn ses yoksa ReceiveTimeout -> IOException -> oturum biter
            switch (t)
            {
                case Wire.Ack when d.Length >= 8:
                    long ts = System.Buffers.Binary.BinaryPrimitives.ReadInt64BigEndian(d);
                    double lat = (Wire.NowUs - ts) / 1000.0;
                    lock (ql) { while (inflight.Count > 0 && inflight.Peek() <= ts) inflight.Dequeue(); }
                    LatMs = LatMs == 0 ? lat : LatMs * 0.8 + lat * 0.2; MaxLatMs = Math.Max(MaxLatMs, lat); Acked++; lastAckUs = Wire.NowUs;
                    break;
                case Wire.Settings:
                    OnSettings(d);
                    break;
            }
        }
    }

    void OnAu(byte[] au, bool key)
    {
        long ts = Wire.NowUs;
        sonKare = Environment.TickCount64; if (ilkKare == 0) ilkKare = sonKare;
        lock (ql)
        {
            if (inflight.Count > 0 && ts - inflight.Peek() > 1_000_000) inflight.Clear();   // ACK'ler kayboldu
            if (inflight.Count > 3 && sentKey && !key) { Dropped++; return; }
            inflight.Enqueue(ts);
        }
        au = WithParams(au, ts);
        try { Wire.Send(s, wl, Wire.Video, Wire.U64(ts), au, c: sec); } catch { Close(); return; }
        if (key) sentKey = true;
        Live = acik;
        Interlocked.Increment(ref Sent); Interlocked.Add(ref Bytes, au.Length);
        Tap?.Invoke(au, key);
    }

    byte[] ps; long psTs;

    /// <summary>NAL baslangic ofsetleri (00 00 01 oncesi sifir dahil) ve turleri; yalniz ilk 200 bayt.</summary>
    static List<(int off, int type)> Nals(byte[] a)
    {
        var l = new List<(int, int)>();
        for (int i = 0; i + 3 < a.Length && i < 200; i++)
            if (a[i] == 0 && a[i + 1] == 0 && a[i + 2] == 1) l.Add((i > 0 && a[i - 1] == 0 ? i - 1 : i, (a[i + 3] >> 1) & 0x3f));
        return l;
    }

    /// <summary>VPS/SPS/PPS'i ilk ciktidan sakla; anahtar kare olmayan birimlere (ilk kare ve her ~1 sn) AUD'dan sonra ekle.</summary>
    byte[] WithParams(byte[] au, long ts)
    {
        var n = Nals(au);
        int v = n.FindIndex(x => x.type == 32);
        if (v >= 0)
        {
            // her VPS'te tazele (yeni akisin parametreleri)
            {
                int e = n.FindIndex(v, x => x.type != 32 && x.type != 33 && x.type != 34);
                int end = e >= 0 ? n[e].off : au.Length;
                ps = au[n[v].off..end];
            }
            psTs = ts; return au;
        }
        if (ps == null || ts - psTs < 1_000_000 && Sent > 0) return au;
        int at = n.Count > 1 && n[0].type == 35 ? n[1].off : 0;   // AUD'dan sonra
        var r = new byte[au.Length + ps.Length];
        Buffer.BlockCopy(au, 0, r, 0, at); Buffer.BlockCopy(ps, 0, r, at, ps.Length); Buffer.BlockCopy(au, at, r, at + ps.Length, au.Length - at);
        psTs = ts; return r;
    }

    [DllImport("kernel32")] static extern uint SetThreadExecutionState(uint f);

    void StatLoop()
    {
        SetThreadExecutionState(0x80000003);   // oturum boyunca PC ve ekran uyumasin (CONTINUOUS|SYSTEM|DISPLAY); is parcacigi bitince kalkar
        long s0 = 0, b0 = 0; var t0 = DateTime.UtcNow;
        while (acik)
        {
            Thread.Sleep(500); Watchdog(); Thread.Sleep(500); Watchdog();
            var now = DateTime.UtcNow; double dt = (now - t0).TotalSeconds; t0 = now;
            long s1 = Sent, b1 = Bytes;
            // ACK durduysa bayat ortalama yerine en eski bekleyen karenin yasini goster
            lock (ql) if (Acked > 0 && Wire.NowUs - lastAckUs > 1_000_000 && inflight.Count > 0) LatMs = Math.Max(LatMs, (Wire.NowUs - inflight.Peek()) / 1000.0);
            Fps = (s1 - s0) / dt; Mbps = (b1 - b0) * 8 / 1e6 / dt; s0 = s1; b0 = b1;
            try { Wire.Send(s, wl, Wire.Stats, Encoding.UTF8.GetBytes(JsonSerializer.Serialize(new { ms = (int)Math.Round(LatMs), fps = (int)Math.Round(Fps), mbps = (int)Math.Round(Mbps) })), c: sec); } catch { }
        }
    }
}
