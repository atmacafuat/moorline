using System.IO;
using System.Buffers.Binary;
using System.Diagnostics;
using System.Globalization;
using System.IO.MemoryMappedFiles;
using System.Net;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Xml;
using System.Xml.Linq;

namespace Odak;

/// <summary>Minimal usbmuxd client (plist over TCP 127.0.0.1:27015).</summary>
public static class Mux
{
    public class Err(int code) : Exception("usbmux " + code) { public int Code = code; }
    static int tag;

    static Socket Open()
    {
        var s = new Socket(AddressFamily.InterNetwork, SocketType.Stream, ProtocolType.Tcp) { NoDelay = true };
        try { s.Connect(IPAddress.Loopback, 27015); } catch { s.Dispose(); throw; }
        return s;
    }

    static byte[] Recv(Socket s, int n)
    {
        var b = new byte[n]; int o = 0;
        while (o < n) { int r = s.Receive(b, o, n - o, SocketFlags.None); if (r <= 0) throw new IOException("usbmuxd kapandi"); o += r; }
        return b;
    }

    static object Parse(XElement e) => e.Name.LocalName switch
    {
        "dict" => Dict(e),
        "array" => e.Elements().Select(Parse).ToList(),
        "integer" => long.Parse(e.Value, CultureInfo.InvariantCulture),
        "true" => true,
        "false" => false,
        _ => e.Value,
    };

    static Dictionary<string, object> Dict(XElement d)
    {
        var r = new Dictionary<string, object>(); var k = d.Elements().ToList();
        for (int i = 0; i + 1 < k.Count; i += 2) r[k[i].Value] = Parse(k[i + 1]);
        return r;
    }

    static Dictionary<string, object> Rpc(Socket s, Dictionary<string, object> req)
    {
        var dict = new XElement("dict");
        foreach (var kv in req) dict.Add(new XElement("key", kv.Key), new XElement(kv.Value is string ? "string" : "integer", kv.Value));
        var doc = new XDocument(new XDeclaration("1.0", "UTF-8", null),
            new XDocumentType("plist", "-//Apple//DTD PLIST 1.0//EN", "http://www.apple.com/DTDs/PropertyList-1.0.dtd", null),
            new XElement("plist", new XAttribute("version", "1.0"), dict));
        var body = Encoding.UTF8.GetBytes(doc.Declaration + "\n" + doc.DocumentType + doc.Root);
        var h = new byte[16];
        BinaryPrimitives.WriteUInt32LittleEndian(h.AsSpan(0), (uint)(16 + body.Length));
        BinaryPrimitives.WriteUInt32LittleEndian(h.AsSpan(4), 1);
        BinaryPrimitives.WriteUInt32LittleEndian(h.AsSpan(8), 8);
        BinaryPrimitives.WriteUInt32LittleEndian(h.AsSpan(12), (uint)Interlocked.Increment(ref tag));
        s.Send(h); s.Send(body);
        var rh = Recv(s, 16);
        var rb = Recv(s, (int)BinaryPrimitives.ReadUInt32LittleEndian(rh) - 16);
        using var xr = XmlReader.Create(new StringReader(Encoding.UTF8.GetString(rb)), new XmlReaderSettings { DtdProcessing = DtdProcessing.Ignore });
        return Dict(XDocument.Load(xr).Root.Element("dict"));
    }

    static Dictionary<string, object> Req(string type) => new() { ["MessageType"] = type, ["ClientVersionString"] = "odak", ["ProgName"] = "odak" };

    /// <summary>DeviceID of the USB entry (the phone is often also listed as Network, which fails with Result 2).</summary>
    static long? UsbDevice()
    {
        using var s = Open();
        var r = Rpc(s, Req("ListDevices"));
        if (r.TryGetValue("DeviceList", out var l))
            foreach (Dictionary<string, object> d in (List<object>)l)
                if (d.TryGetValue("Properties", out var p) && ((Dictionary<string, object>)p).GetValueOrDefault("ConnectionType") as string == "USB")
                    return (long)d["DeviceID"];
        return null;
    }

    /// <summary>Returns a raw tunnel socket to the given phone port. Err(-1) = no USB phone.</summary>
    public static Socket Connect(int port)
    {
        long id = UsbDevice() ?? throw new Err(-1);
        var s = Open();
        try
        {
            var q = Req("Connect"); q["DeviceID"] = id; q["PortNumber"] = (long)(((port & 0xff) << 8) | (port >> 8));
            int n = (int)(long)Rpc(s, q)["Number"];
            if (n != 0) throw new Err(n);
            return s;
        }
        catch { s.Dispose(); throw; }
    }
}

/// <summary>Kill-on-close Job Object: Odak (cokse bile) kapaninca ffmpeg ve kendi actigi telkam-host kalmaz.</summary>
public static class Job
{
    [DllImport("kernel32", SetLastError = true)] static extern IntPtr CreateJobObject(IntPtr a, string n);
    [DllImport("kernel32", SetLastError = true)] static extern bool SetInformationJobObject(IntPtr j, int c, ref Ext i, int n);
    [DllImport("kernel32", SetLastError = true)] static extern bool AssignProcessToJobObject(IntPtr j, IntPtr p);

    [StructLayout(LayoutKind.Sequential)]
    struct Ext
    {
        public long UserTime, JobUserTime; public uint Flags; public UIntPtr MinWs, MaxWs; public uint ActiveProcs; public UIntPtr Affinity; public uint Prio, Sched;
        public ulong R1, R2, R3, R4, R5, R6;   // IO_COUNTERS
        public UIntPtr ProcMem, JobMem, PeakProc, PeakJob;
    }

    static readonly IntPtr H = Make();   // handle kept for the process lifetime; the OS closes it on exit

    static IntPtr Make()
    {
        var h = CreateJobObject(IntPtr.Zero, null);
        var i = new Ext { Flags = 0x2000 };   // JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        if (h != IntPtr.Zero) SetInformationJobObject(h, 9, ref i, Marshal.SizeOf<Ext>());   // JobObjectExtendedLimitInformation
        return h;
    }

    public static void Add(Process p) { try { if (H != IntPtr.Zero) AssignProcessToJobObject(H, p.Handle); } catch { } }
}

/// <summary>Tunnels (USB) or TCP (Wi-Fi), ffmpeg decode, shared-memory writer, control channel.</summary>
public sealed unsafe class Engine
{
    public const int PW = 640, PH = 360;
    const int Fs4K = 3840 * 2160 * 3 / 2;
    const string Map = @"Global\TelKamFrame";
    static readonly string FfmpegFallback = System.IO.Path.Combine(System.Environment.GetFolderPath(System.Environment.SpecialFolder.LocalApplicationData), @"Microsoft\WinGet\Packages\Gyan.FFmpeg_Microsoft.Winget.Source_8wekyb3d8bbwe\ffmpeg-9.0-full_build\bin\ffmpeg.exe");

    // state shared with UI
    /// <summary>Durum kodu; Helm sayfasi cevirir (kamera.js DURUM), pencere kipi Metin() ile.</summary>
    public volatile string Status = "iphone_yok";
    /// <summary>"kod: ayrinti"; sayfa kodu cevirir.</summary>
    public volatile bool Connected;
    public volatile string LastError;
    public double Fps, Mbps;
    public long Frames, BytesIn, Written;
    public DateTime FirstFrame;
    /// <summary>Sanal kamera gercekten var: telkam-host onu yasadigi surece tutar, surucu kayitli degilse hemen cikar.
    /// ShmOpened bunu soylemez: esleme ancak bir uygulama kamerayi acinca olusur, sonra da hep acik kalir.</summary>
    public volatile bool SanalKamera;
    public bool ShmOpened, Mirror, NoWifiDefaults;   // NoWifiDefaults: kayitli telefon ayarlari var, Wi-Fi varsayilanlarini gonderme
    public volatile bool PreviewOn = true;
    public JsonElement Caps, State;
    public volatile bool HasCaps, HasState;
    public readonly byte[] Preview = new byte[PW * PH * 4];
    public readonly object PvLock = new();
    public volatile bool PvDirty;
    public event Action CapsChanged, StateChanged;
    public volatile int Session;              // +1 per opened control link (new phone session)
    public bool Stopped => stop;
    public const bool WifiEnabled = false;   // v1: Wi-Fi disabled, see docs/SECURITY-DECISIONS.md #7
    public bool Wifi => WifiEnabled && Cfg.I.Mode == "wifi";

    volatile bool stop;
    volatile bool restart;
    volatile bool useHw = true;
    volatile bool lost;                       // a live session ended: show "reconnecting" wording
    volatile string phoneCodec = "h264";
    volatile int phoneW = 1920;
    volatile uint shmSlot;                    // slotSize of the mapping (0 = not opened yet)
    volatile string runKey;                   // pipeline configuration the current ffmpeg was started with
    bool wifiDef;
    Socket vSock, cSock;
    Process ffmpeg, host;
    byte* shm;
    Stream ctl;
    readonly object wlock = new();

    /// <summary>telkam-host.exe: kur.ps1'in kaydettigi DLL'in yani (kurulu Moorline depoyu bilmez); kayit yoksa ust klasorlerdeki vcam\bin (gelistirme).</summary>
    public static string HostYolu(string dll, string taban)
    {
        if (!string.IsNullOrEmpty(dll) && Path.Combine(Path.GetDirectoryName(dll) ?? "", "telkam-host.exe") is var h && File.Exists(h)) return h;
        for (var d = new DirectoryInfo(taban); d != null; d = d.Parent)
            if (Path.Combine(d.FullName, "vcam", "bin", "telkam-host.exe") is var p && File.Exists(p)) return p;
        return null;
    }

    static string KayitliDll()
    {
        try { using var k = Microsoft.Win32.Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Classes\CLSID\{E496FA53-5A62-4F67-A155-F668356D0CD6}\InprocServer32"); return k?.GetValue(null) as string; }
        catch { return null; }
    }

    static bool HostAcik() { var l = Process.GetProcessesByName("telkam-host"); foreach (var p in l) p.Dispose(); return l.Length > 0; }

    [DllImport("kernel32")] static extern uint SetThreadExecutionState(uint f);

    public void Start()
    {
        StartHost();
        foreach (var f in new Action[] { VideoLoop, CtlLoop, ShmLoop, StatsLoop, WatchLoop })
            new Thread(() => f()) { IsBackground = true }.Start();
    }

    public void Stop()
    {
        stop = true;
        try { vSock?.Close(); } catch { }
        try { cSock?.Close(); } catch { }
        try { if (ffmpeg is { HasExited: false }) ffmpeg.Kill(true); } catch { }
        try { if (host is { HasExited: false }) host.Kill(true); } catch { }
    }

    /// <summary>USB/Wi-Fi, IP or code changed: drop both connections, the loops reconnect.</summary>
    public void ApplyLink()
    {
        wifiDef = false; lost = false; HasCaps = HasState = false;
        authRejects = 0;
        linkGen++;
        restart = true;
        try { vSock?.Close(); } catch { }
        try { cSock?.Close(); } catch { }
    }
    volatile int linkGen;
    // Wi-Fi: the phone closes the control link without a line when the code is wrong, and renews the code
    // after 5 misses. Stop after 2 so retries don't burn the phone's attempts; ApplyLink (new code) resets it.
    volatile int authRejects;
    bool AuthBlocked => Wifi && authRejects >= 2;
    const string AuthMsg = "kod_red";

    void StartHost()
    {
        if (HostAcik()) return;
        var exe = HostYolu(KayitliDll(), AppContext.BaseDirectory);
        if (exe == null) return;
        try { host = Process.Start(new ProcessStartInfo(exe) { UseShellExecute = false, CreateNoWindow = true, WindowStyle = ProcessWindowStyle.Hidden, WorkingDirectory = Path.GetDirectoryName(exe) }); Job.Add(host); }
        catch (Exception e) { LastError = "sanal_kamera: " + e.Message; }
    }

    static string FindFfmpeg()
    {
        var m = Environment.GetEnvironmentVariable("MOORLINE_FFMPEG");   // Moorline'in buldugu/indirdigi kopya
        if (File.Exists(m)) return m;
        foreach (var d in (Environment.GetEnvironmentVariable("PATH") ?? "").Split(';', StringSplitOptions.RemoveEmptyEntries))
            try { var p = Path.Combine(d.Trim('"'), "ffmpeg.exe"); if (File.Exists(p)) return p; } catch { }
        return FfmpegFallback;
    }

    static void Nap(int ms) => Thread.Sleep(ms);
    // backoff wait that ends early when the link settings change
    void Pause(int ms) { int g = linkGen; var t = Environment.TickCount64 + ms; while (!stop && g == linkGen && Environment.TickCount64 < t) Thread.Sleep(50); }

    // ---------------- link (USB tunnel or Wi-Fi TCP + AUTH) ----------------
    Socket OpenLink(int port)
    {
        if (!Wifi) return Mux.Connect(port);
        if (!IPAddress.TryParse(Cfg.I.Ip.Trim(), out var ip)) throw new ArgumentException("ip");
        var s = new Socket(AddressFamily.InterNetwork, SocketType.Stream, ProtocolType.Tcp) { NoDelay = true };
        try
        {
            var ar = s.BeginConnect(ip, port, null, null);
            if (!ar.AsyncWaitHandle.WaitOne(3000)) throw new TimeoutException("zaman asimi");
            s.EndConnect(ar);
            s.SetSocketOption(SocketOptionLevel.Socket, SocketOptionName.KeepAlive, true);
            s.SetSocketOption(SocketOptionLevel.Tcp, SocketOptionName.TcpKeepAliveTime, 5);
            s.SetSocketOption(SocketOptionLevel.Tcp, SocketOptionName.TcpKeepAliveInterval, 2);
            s.SetSocketOption(SocketOptionLevel.Tcp, SocketOptionName.TcpKeepAliveRetryCount, 3);
            // the phone shows the code as "123 456"; send digits only
            var code = new StringBuilder();
            foreach (var ch in Cfg.I.Code) if (ch >= '0' && ch <= '9') code.Append(ch);
            s.Send(Encoding.ASCII.GetBytes("AUTH " + code + "\n"));
            return s;
        }
        catch { s.Dispose(); throw; }
    }

    bool WifiIncomplete => Wifi && !IPAddress.TryParse(Cfg.I.Ip.Trim(), out _);

    string Why(Exception e)
    {
        if (e is Mux.Err me)
            return me.Code == -1 ? (lost ? "kablo_cikti" : "iphone_yok")
                                 : (lost ? "uygulama_kapandi" : "uygulama_kapali");
        if (e is ArgumentException) return "ip_gir";
        if (e is InvalidDataException) return "kod_red";
        if (Wifi && (e is SocketException || e is TimeoutException || e is IOException))
            return lost ? "koptu" : "telefon_yok";
        if (e is SocketException || e is IOException) return lost ? "koptu" : "iphone_yok";
        return "hata";
    }

    /// <summary>Pencere kipi icin Turkce metin.</summary>
    public static string Metin(string kod) => kod switch
    {
        "bagli" => "Bağlı",
        "iphone_yok" => "iPhone bekleniyor (USB kablosu)",
        "kablo_cikti" => "Kablo çıkarıldı, takılınca devam eder",
        "uygulama_kapali" => "iPhone'da Kamera'yı açın",
        "uygulama_kapandi" => "iPhone'da Kamera kapandı, açılınca devam eder",
        "koptu" => "Bağlantı koptu, yeniden bağlanılıyor",
        "ip_gir" => "Wi-Fi: telefonun IP adresini girin",
        "kod_red" => "Kod reddedildi: telefondaki kodu yeniden girin",
        "telefon_yok" => "Telefon bulunamadı, yeniden deneniyor",
        _ => "Hata",
    };

    // ---------------- pipeline configuration ----------------
    (string codec, int w, int h) Target()
    {
        string c = phoneCodec == "hevc" ? "hevc" : "h264";
        bool k4 = phoneW >= 3000 && (shmSlot == 0 || shmSlot >= Fs4K);   // old 1080p-only mapping => stay at 1080p
        return (c, k4 ? 3840 : 1920, k4 ? 2160 : 1080);
    }

    string KeyOf() { var (c, w, h) = Target(); return $"{c}|{w}x{h}|{Mirror}|{useHw}|{Cfg.I.Filters()}"; }

    // image filters / codec / resolution / mirror changed (stable for 400 ms): restart ffmpeg + reconnect
    void WatchLoop()
    {
        string pend = null; long since = 0;
        while (!stop)
        {
            Nap(150);
            var rk = runKey;
            if (rk == null) { pend = null; continue; }
            var k = KeyOf();
            if (k == rk) { pend = null; continue; }
            if (k != pend) { pend = k; since = Environment.TickCount64; continue; }
            if (Environment.TickCount64 - since < 400) continue;
            pend = null; restart = true;
            try { vSock?.Close(); } catch { }
        }
    }

    // ---------------- video ----------------
    void VideoLoop()
    {
        int fails = 0;
        while (!stop)
        {
            long f0 = Frames;
            if (AuthBlocked) { Status = AuthMsg; Pause(1000); continue; }
            try { RunVideo(); }
            catch (Exception e) { if (!restart) { Status = Why(e); if (e is not Mux.Err && e is not SocketException && e is not ArgumentException && e is not InvalidDataException && e is not TimeoutException && e is not IOException) LastError = "cozucu: " + e.Message; } }
            Connected = false;
            if (restart) { restart = false; fails = 0; continue; }
            if (Frames > f0) { lost = true; fails = 1; Status = "koptu"; }
            else fails++;
            if (WifiIncomplete) fails = 1;
            Pause(Math.Min(5, fails) * 1000);   // backoff 1 -> 5 s
        }
    }

    void RunVideo()
    {
        var test = Environment.GetEnvironmentVariable("ODAK_H264");   // diagnostics: replay a file instead of the phone
        var sock = test == null ? OpenLink(5000) : null;
        vSock = sock;
        if (sock != null && Wifi) sock.ReceiveTimeout = 5000;
        // the control channel tells us the codec / resolution: give it a moment before choosing the decoder
        for (int i = 0; i < 30 && !HasState && !stop && !restart; i++) Thread.Sleep(50);
        if (restart) { try { sock?.Close(); } catch { } return; }
        Status = "bagli"; Connected = true; lost = false;
        var key = KeyOf(); var (codec, W, H) = Target();
        int FS = W * H * 3 / 2;
        runKey = key;
        bool hw = useHw;
        var psi = new ProcessStartInfo(FindFfmpeg()) { RedirectStandardInput = true, RedirectStandardOutput = true, RedirectStandardError = true, CreateNoWindow = true, UseShellExecute = false };
        foreach (var a in "-hide_banner -loglevel error -flags low_delay -probesize 32 -analyzeduration 0".Split(' ')) psi.ArgumentList.Add(a);
        if (hw) { psi.ArgumentList.Add("-hwaccel"); psi.ArgumentList.Add("d3d11va"); }
        var vf = Cfg.I.Filters();
        if (Mirror) vf += (vf == "" ? "" : ",") + "hflip";
        vf += (vf == "" ? "" : ",") + $"scale={W}:{H}";
        foreach (var a in new[] { "-f", codec, "-i", "pipe:0", "-vf", vf, "-pix_fmt", "nv12", "-fps_mode", "passthrough", "-f", "rawvideo", "pipe:1" }) psi.ArgumentList.Add(a);
        using var p = Process.Start(psi);
        Job.Add(p);
        ffmpeg = p;
        string err = null;
        p.ErrorDataReceived += (_, e) => { if (e.Data != null) err = e.Data; };
        p.BeginErrorReadLine();
        long start = Frames;
        var reader = new Thread(() => ReadFrames(p, W, H, FS)) { IsBackground = true };
        reader.Start();
        long t0 = Environment.TickCount64; bool got = false;
        try
        {
            SetThreadExecutionState(0x80000001);   // goruntu akarken PC uyumasin (CONTINUOUS|SYSTEM); finally'de kalkar
            Stream ns = test == null ? new NetworkStream(sock) : File.OpenRead(test);
            var stdin = p.StandardInput.BaseStream;
            var buf = new byte[65536];
            int n;
            while (!stop && (n = ns.Read(buf, 0, buf.Length)) > 0)
            {
                got = true;
                Interlocked.Add(ref BytesIn, n);
                stdin.Write(buf, 0, n);
                stdin.Flush();
            }
        }
        catch (IOException) when (!stop && !restart && p.WaitForExit(300))
        {
            throw new ApplicationException(err ?? "ffmpeg kapandi");   // boru koptu cunku cozucu kapandi; telefon yerinde (Why: "hata")
        }
        finally
        {
            runKey = null;
            SetThreadExecutionState(0x80000000);
            try { sock?.Close(); } catch { }
            bool selfExit = p.HasExited;
            try { if (!p.HasExited) p.Kill(true); } catch { }
            reader.Join(1000);
            if (selfExit && hw && Frames == start && !restart) { useHw = false; LastError = "donanim: " + err; }
            else if (selfExit && err != null) LastError = "cozucu: " + err;
        }
        if (!got && Wifi && !restart && Environment.TickCount64 - t0 < 4000) throw new InvalidDataException("auth");
    }

    void ReadFrames(Process p, int W, int H, int FS)
    {
        try
        {
            var os = p.StandardOutput.BaseStream;
            var buf = new byte[FS];
            long no = 0;
            while (true)
            {
                int off = 0;
                while (off < FS) { int n = os.Read(buf, off, FS - off); if (n <= 0) return; off += n; }
                no++;
                if (FirstFrame == default) FirstFrame = DateTime.UtcNow;
                WriteShm(buf, no, W, H, FS);
                if (no % 3 == 0 && PreviewOn) MakePreview(buf, W, H);
                Interlocked.Increment(ref Frames);
            }
        }
        catch { }
    }

    public void SetMirror(bool m) => Mirror = m;   // WatchLoop sees the changed key and restarts the pipeline

    void MakePreview(byte[] b, int W, int H)
    {
        int kx = W / PW, ky = H / PH;
        lock (PvLock)
        {
            int o = 0;
            for (int y = 0; y < PH; y++)
            {
                int sy = y * ky, row = sy * W, uv = W * H + (sy >> 1) * W;
                for (int x = 0; x < PW; x++)
                {
                    int sx = x * kx, c = b[row + sx] - 16, i = uv + (sx & ~1), d = b[i] - 128, e = b[i + 1] - 128;
                    int r = (298 * c + 409 * e + 128) >> 8, g = (298 * c - 100 * d - 208 * e + 128) >> 8, bl = (298 * c + 516 * d + 128) >> 8;
                    Preview[o++] = (byte)Math.Clamp(bl, 0, 255); Preview[o++] = (byte)Math.Clamp(g, 0, 255); Preview[o++] = (byte)Math.Clamp(r, 0, 255); Preview[o++] = 255;
                }
            }
            PvDirty = true;
        }
    }

    // ---------------- shared memory ----------------
    void ShmLoop()
    {
        while (!stop && shm == null)
        {
            try
            {
                var mmf = MemoryMappedFile.OpenExisting(Map, MemoryMappedFileRights.ReadWrite);
                var va = mmf.CreateViewAccessor(0, 0, MemoryMappedFileAccess.ReadWrite);
                byte* p = null;
                va.SafeMemoryMappedViewHandle.AcquirePointer(ref p);
                if (*(uint*)p != 0x4D414B54u) throw new IOException("magic yok");
                *(uint*)(p + 32) = 60; *(uint*)(p + 36) = 1;
                shmSlot = *(uint*)(p + 12);
                shm = p; ShmOpened = true;   // handles intentionally kept open for the process lifetime
            }
            catch { }
            Nap(1000);
        }
    }

    void WriteShm(byte[] buf, long no, int W, int H, int FS)
    {
        byte* b = shm;
        if (b == null) return;
        long s = Volatile.Read(ref *(long*)(b + 16));
        int i = (int)((s + 1) & 1);
        uint hdr = *(uint*)(b + 8), slot = *(uint*)(b + 12);
        if (slot < FS) return;
        fixed (byte* src = buf) Buffer.MemoryCopy(src, b + hdr + (long)i * slot, slot, FS);
        byte* sl = b + 40 + 32 * i;
        *(uint*)sl = (uint)W; *(uint*)(sl + 4) = (uint)H; *(uint*)(sl + 8) = 0x3231564Eu; *(uint*)(sl + 12) = 0;
        *(long*)(sl + 16) = Stopwatch.GetTimestamp(); *(long*)(sl + 24) = no;
        Interlocked.Exchange(ref *(long*)(b + 16), s + 1);
        Interlocked.Increment(ref Written);
    }

    // ---------------- control channel ----------------
    void CtlLoop()
    {
        int fails = 0;
        while (!stop)
        {
            bool ok = false, opened = false;
            if (AuthBlocked) { Status = AuthMsg; Pause(1000); continue; }
            try
            {
                if (WifiIncomplete) throw new ArgumentException("ip");
                using var sock = OpenLink(5001);
                opened = true;
                Session++;
                cSock = sock;
                var ns = new NetworkStream(sock);
                lock (wlock) ctl = ns;
                using var sr = new StreamReader(ns, Encoding.UTF8);
                string line;
                while (!stop && (line = sr.ReadLine()) != null) { ok = true; Handle(line); }
            }
            catch { }
            lock (wlock) ctl = null;
            HasCaps = HasState = false;
            if (Wifi && opened && !ok && !stop) authRejects++; else if (ok) authRejects = 0;
            fails = ok ? 1 : fails + 1;
            Pause(Math.Min(5, fails) * 1000);
        }
    }

    static string Str(JsonElement e, string k) => e.TryGetProperty(k, out var v) && v.ValueKind == JsonValueKind.String ? v.GetString() : null;

    void Handle(string line)
    {
        try
        {
            using var d = JsonDocument.Parse(line);
            var r = d.RootElement;
            switch (r.GetProperty("type").GetString())
            {
                case "caps": Caps = r.Clone(); HasCaps = true; CapsChanged?.Invoke(); WifiDefaults(); break;
                case "state":
                    State = r.Clone(); HasState = true;
                    if (Str(r, "codec") is { } c) phoneCodec = c;
                    if (r.TryGetProperty("w", out var w) && w.ValueKind == JsonValueKind.Number) phoneW = w.GetInt32();
                    StateChanged?.Invoke(); WifiDefaults(); break;
                case "error": LastError = "telefon: " + r.GetProperty("msg").GetString(); break;
            }
        }
        catch { }
    }

    // Wi-Fi: HEVC 10 Mbps once per link (the user may change it afterwards)
    void WifiDefaults()
    {
        if (NoWifiDefaults || !Wifi || wifiDef || !HasCaps || !HasState) return;
        wifiDef = true;
        bool hevc = false;
        if (Caps.TryGetProperty("codecs", out var cs) && cs.ValueKind == JsonValueKind.Array) foreach (var x in cs.EnumerateArray()) if (x.GetString() == "hevc") hevc = true;
        if (!hevc) return;
        if (phoneCodec != "hevc") Set("codec", "hevc");
        Set("bitrate", 10_000_000L);
    }

    public void Set(string key, object value) => SendRaw(new JsonObject { ["type"] = "set", ["key"] = key, ["value"] = JsonSerializer.SerializeToNode(value) }.ToJsonString());

    void SendRaw(string json)
    {
        lock (wlock)
        {
            if (ctl == null) return;
            try { var b = Encoding.UTF8.GetBytes(json + "\n"); ctl.Write(b, 0, b.Length); ctl.Flush(); } catch { }
        }
    }

    // ---------------- stats ----------------
    void StatsLoop()
    {
        long f = 0, by = 0; bool once = false;
        while (!stop)
        {
            Nap(1000);
            bool host = HostAcik(); SanalKamera = host && once; once = host;   // iki kez ust uste: kayitsiz DLL'de hemen cikan host yanip sonmesin
            long nf = Frames, nb = BytesIn;
            Fps = nf - f; Mbps = (nb - by) * 8 / 1e6; f = nf; by = nb;
        }
    }
}
