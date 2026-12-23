using System.Collections.Concurrent;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using Dr = System.Drawing;
using DrI = System.Drawing.Imaging;

namespace Odak;

/// <summary>--headless: pencere/tepsi yok; Helm stdin'den satir basina bir JSON komut yollar, stdout'tan JSON satirlari okur.
/// Ilk "baglan"a kadar motor (telkam-host, ffmpeg, usbmux/Wi-Fi denemesi) baslamaz. stdin EOF = "cik".</summary>
static class Headless
{
    // ponytail: sinirli kuyruk; okuyucu durursa satirlar duser ama motor ve akis yolu hic beklemez
    static readonly BlockingCollection<string> q = new(512);
    static Oturum K;
    static Onizleme Pv;

    // kapanista CompleteAdding sonrasi TryAdd InvalidOperationException atar; arka plan is parcaciginda sureci cokertmesin
    public static void Out(string line) { try { q.TryAdd(line); } catch (InvalidOperationException) { } }
    static void Out(JsonObject o) => Out(o.ToJsonString());
    static void Err(string m) => Out(new JsonObject { ["tur"] = "hata", ["mesaj"] = m });
    static void Olay(string ad, JsonNode veri) => Out(new JsonObject { ["tur"] = "olay", ["ad"] = ad, ["veri"] = veri });
    static void OlayRaw(string ad, JsonElement veri) => Out("{\"tur\":\"olay\",\"ad\":\"" + ad + "\",\"veri\":" + veri.GetRawText() + "}");

    public static int Run()
    {
        var o = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)) { AutoFlush = true, NewLine = "\n" };
        var writer = new Thread(() => { try { foreach (var l in q.GetConsumingEnumerable()) o.WriteLine(l); } catch { } }) { IsBackground = true };
        writer.Start();

        K = new Oturum();
        K.CapsChanged += () => OlayRaw("caps", K.E.Caps);
        K.StateChanged += () => OlayRaw("state", K.E.State);
        Pv = new Onizleme(() => K.E, Gate);
        Out(new JsonObject { ["tur"] = "merhaba", ["surum"] = 1, ["uygulama"] = "odak", ["pid"] = Environment.ProcessId, ["onizleme"] = Pv.Url, ["ayar"] = Ayar() });
        new Thread(StatusLoop) { IsBackground = true }.Start();

        var inp = new StreamReader(Console.OpenStandardInput(), new UTF8Encoding(false));
        while (true)
        {
            string line;
            try { line = inp.ReadLine(); } catch { line = null; }
            if (line == null || Handle(line)) break;
        }
        K.Stop();
        K.Flush();
        q.CompleteAdding();
        writer.Join(1000);
        return 0;
    }

    static bool Want() => Pv.On && Pv.Clients > 0;
    static void Gate() { if (K.Started) K.E.PreviewOn = Want(); }

    static JsonObject Ayar()
    {
        var g = Cfg.I;
        return new JsonObject
        {
            ["mode"] = g.Mode, ["ip"] = g.Ip, ["code"] = g.Code,
            ["netlik"] = g.Sharp, ["kontrast"] = g.Contrast, ["parlaklik"] = g.Bright, ["doygunluk"] = g.Sat, ["sicaklik"] = g.Warm, ["lut"] = g.Lut,
            ["ayna"] = g.Mirror, ["set"] = g.Preset,
        };
    }

    static void StatusLoop()
    {
        string last = null, lastErr = null;
        while (true)
        {
            Thread.Sleep(500);   // en cok saniyede 2 durum satiri, yalniz degisince
            var e = K.E; bool on = K.Started;
            var s = new JsonObject
            {
                ["tur"] = "durum", ["durum"] = on ? e.Status : "kapali", ["bagli"] = on && e.Connected, ["sanal"] = on && e.SanalKamera,
                ["fps"] = on ? Math.Round(e.Fps, 1) : 0, ["mbps"] = on ? Math.Round(e.Mbps, 1) : 0,
            }.ToJsonString();
            if (s != last) { last = s; Out(s); }
            var err = on ? e.LastError : null;
            if (err != null && err != lastErr) Err(err);
            lastErr = err;
        }
    }

    /// <summary>true = cik.</summary>
    static bool Handle(string line)
    {
        if (string.IsNullOrWhiteSpace(line)) return false;
        JsonElement r;
        try { using var d = JsonDocument.Parse(line); r = d.RootElement.Clone(); }
        catch { Err("gecersiz json"); return false; }
        var k = Oturum.Sx(r, "komut");
        try
        {
            switch (k)
            {
                case "cik": return true;
                case "baglan": K.Start(Want()); break;
                case "kes": K.Stop(); break;
                case "set":
                    if (Oturum.Sx(r, "key") is not { } key || !r.TryGetProperty("value", out var v)) Err("set: key ve value gerekli");
                    else if (!K.Started) Err("set: once baglan");
                    else K.E.Set(key, v);
                    break;
                case "baglanti": if (Link(r)) Olay("ayar", Ayar()); break;
                case "goruntu": if (Img(r)) Olay("ayar", Ayar()); break;
                case "ayna":
                    if (Bool(r, "acik") is { } m) { K.SetMirror(m); Olay("ayar", Ayar()); } else Err("ayna: acik gerekli");
                    break;
                case "ayar":   // birlesik: baglanti + goruntu alanlari + "ayna"
                    Link(r); Img(r);
                    if (Bool(r, "ayna") is { } am) K.SetMirror(am);
                    Olay("ayar", Ayar());
                    break;
                case "set_listele": Olay("setler", Setler()); break;
                case "set_kaydet":
                    if (K.SavePreset(Oturum.Sx(r, "ad"))) Olay("setler", Setler()); else Err("set_kaydet: ad bos ya da telefon durumu yok");
                    break;
                case "set_sil":
                    if (K.DeletePreset(Oturum.Sx(r, "ad"))) Olay("setler", Setler()); else Err("set_sil: set yok");
                    break;
                case "set_yukle":
                    K.LoadPreset(Oturum.Sx(r, "ad")).ContinueWith(t => { if (t.IsCompletedSuccessfully && t.Result) Olay("ayar", Ayar()); else Err("set_yukle: set yok"); });
                    break;
                case "onizleme":
                    if (Bool(r, "acik") is { } p) { Pv.On = p; Gate(); } else Err("onizleme: acik gerekli");
                    break;
                default: Err("bilinmeyen komut: " + (k ?? "(yok)")); break;
            }
        }
        catch (Exception e) { Err(k + ": " + e.Message); }
        return false;
    }

    static bool? Bool(JsonElement r, string k) => r.TryGetProperty(k, out var v) && v.ValueKind is JsonValueKind.True or JsonValueKind.False ? v.ValueKind == JsonValueKind.True : null;

    static JsonArray Setler() => new(Oturum.Presets().Select(n => (JsonNode)n).ToArray());

    static bool Link(JsonElement r)
    {
        var mode = Oturum.Sx(r, "mode");
        if (mode == "wifi") { Err("wifi disabled"); return false; }
        if (mode != null && mode != "usb") { Err("baglanti: mode usb"); return false; }
        K.SetLink(mode, Oturum.Sx(r, "ip")?.Trim(), Oturum.Sx(r, "code")?.Trim());
        return true;
    }

    static bool Img(JsonElement r)
    {
        var g = Cfg.I; bool ch = false;
        void Num(string k, double lo, Action<double> set)
        {
            if (!r.TryGetProperty(k, out var v)) return;
            if (v.ValueKind != JsonValueKind.Number) { Err("goruntu: " + k + " sayi olmali"); return; }
            set(Math.Round(Math.Clamp(v.GetDouble(), lo, 100))); ch = true;
        }
        Num("netlik", 0, x => g.Sharp = x);
        Num("kontrast", -100, x => g.Contrast = x);
        Num("parlaklik", -100, x => g.Bright = x);
        Num("doygunluk", -100, x => g.Sat = x);
        Num("sicaklik", -100, x => g.Warm = x);
        if (Oturum.Sx(r, "lut") is { } lut)
        {
            if (lut == "" || File.Exists(lut)) { g.Lut = lut; ch = true; }
            else Err("goruntu: lut bulunamadi");
        }
        if (ch) g.Save();   // motorun WatchLoop'u yeni filtre zincirini gorup boru hattini yeniden kurar
        return ch;
    }
}

/// <summary>127.0.0.1'de gecici portta MJPEG (multipart/x-mixed-replace). Yol rastgele jeton; baska her istek 404.
/// Kare yalniz On ve en az bir istemci varken uretilir (motorun PreviewOn kapisi).</summary>
sealed class Onizleme
{
    readonly TcpListener l = new(IPAddress.Loopback, 0);
    readonly byte[] path;
    readonly Func<Engine> eng;
    readonly Action changed;
    readonly object gate = new();
    readonly Dr.Bitmap bm = new(Engine.PW, Engine.PH, DrI.PixelFormat.Format32bppArgb);
    byte[] jpg; long seq;
    public volatile bool On;
    public volatile int Clients;
    public string Url { get; }

    public Onizleme(Func<Engine> eng, Action changed)
    {
        this.eng = eng; this.changed = changed;
        var token = Convert.ToHexString(RandomNumberGenerator.GetBytes(16)).ToLowerInvariant();
        path = Encoding.ASCII.GetBytes("/" + token);
        l.Start();
        Url = $"http://127.0.0.1:{((IPEndPoint)l.LocalEndpoint).Port}/{token}";
        new Thread(Accept) { IsBackground = true }.Start();
    }

    void Accept()
    {
        while (true)
        {
            TcpClient c;
            try { c = l.AcceptTcpClient(); } catch { return; }
            new Thread(() => Serve(c)) { IsBackground = true }.Start();
        }
    }

    static void W(Stream s, string t) { var b = Encoding.ASCII.GetBytes(t); s.Write(b, 0, b.Length); }

    static string FirstLine(Stream s)
    {
        var b = new List<byte>();
        while (b.Count < 8192)
        {
            int x = s.ReadByte(); if (x < 0) return null;
            b.Add((byte)x);
            int n = b.Count;
            if (n >= 4 && b[n - 4] == '\r' && b[n - 3] == '\n' && b[n - 2] == '\r' && b[n - 1] == '\n') break;
        }
        var t = Encoding.ASCII.GetString(b.ToArray());
        int i = t.IndexOf('\r');
        return i < 0 ? t : t[..i];
    }

    void Serve(TcpClient c)
    {
        using (c)
            try
            {
                var s = c.GetStream(); s.ReadTimeout = s.WriteTimeout = 5000;   // okumayan istemci is parcacigini ve Clients sayacini sonsuza tutmasin
                var p = FirstLine(s)?.Split(' ');
                if (p is not { Length: >= 2 } || p[0] != "GET" || !CryptographicOperations.FixedTimeEquals(Encoding.ASCII.GetBytes(p[1]), path))
                { W(s, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"); return; }
                W(s, "HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=kare\r\nCache-Control: no-cache, no-store\r\nConnection: close\r\n\r\n");
                Interlocked.Increment(ref Clients); changed();
                try
                {
                    long mine = 0;
                    while (!(c.Client.Poll(0, SelectMode.SelectRead) && c.Client.Available == 0))   // istemci kapattiysa cik
                    {
                        var (b, n) = Frame();
                        if (b == null || n == mine) { Thread.Sleep(15); continue; }
                        mine = n;
                        W(s, $"--kare\r\nContent-Type: image/jpeg\r\nContent-Length: {b.Length}\r\n\r\n"); s.Write(b, 0, b.Length); W(s, "\r\n");
                    }
                }
                finally { Interlocked.Decrement(ref Clients); changed(); }
            }
            catch { }
    }

    (byte[], long) Frame()
    {
        var e = eng();
        lock (gate)
        {
            if (!On) return (null, 0);
            if (e.PvDirty)
            {
                var d = bm.LockBits(new Dr.Rectangle(0, 0, Engine.PW, Engine.PH), DrI.ImageLockMode.WriteOnly, DrI.PixelFormat.Format32bppArgb);
                lock (e.PvLock) { Marshal.Copy(e.Preview, 0, d.Scan0, e.Preview.Length); e.PvDirty = false; }   // BGRA, stride 2560
                bm.UnlockBits(d);
                using var ms = new MemoryStream();
                bm.Save(ms, DrI.ImageFormat.Jpeg);
                jpg = ms.ToArray(); seq++;
            }
            return (jpg, seq);
        }
    }
}
