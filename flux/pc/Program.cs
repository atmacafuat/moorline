using System.Globalization;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Text.Json;
using System.Windows;

namespace Flux;

static class Program
{
    [DllImport("kernel32")] static extern bool AttachConsole(int pid);
    [DllImport("user32")] static extern bool SetCursorPos(int x, int y);
    static Mutex tek;   // tek ornek; surec bitince birakilir

    [STAThread]
    static int Main(string[] a)
    {
        CultureInfo.DefaultThreadCurrentCulture = CultureInfo.InvariantCulture;
        CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;
        // cokuste sanal ekrani masaustunde birakma
        AppDomain.CurrentDomain.UnhandledException += (_, _) => { try { var d = Display.VddDevice(); if (d != null) Display.Detach(d); } catch { } };
        if (a.Contains("--test") || a.Contains("--list") || a.Contains("--probe"))
        {
            AttachConsole(-1);
            var o = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)) { AutoFlush = true };
            Console.SetOut(o);
            if (a.Contains("--list")) { foreach (var t in Display.List()) Console.WriteLine(t); return 0; }
            if (a.Contains("--probe")) { try { using var s = Mux.Connect(Link.Port); Console.WriteLine("tunel acildi"); } catch (Exception e) { Console.WriteLine("usbmux: " + e.Message); } return 0; }
            if (a.Contains("crypto")) return CryptoTest();
            if (a.Contains("yakalama")) return YakalamaTest(a.Contains("hedefsiz"), a.Contains("kayip"), a.Contains("son"));
            return SelfTest(a.Contains("vdd"), a.Contains("portrait"));
        }
        bool headless = a.Contains("--headless"), demo = a.Any(x => x.StartsWith("--demo"));
        // pencere, basliksiz ve --ayir ayni kilidi paylasir: iki Flux ayni sanal ekrani/telefonu kapismasin (demo baglanmaz, kilitsiz)
        if (!demo)
        {
            tek = new Mutex(true, @"Local\Flux", out bool ilk);
            if (!ilk)
            {
                if (headless) { var o = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)) { AutoFlush = true }; o.WriteLine("{\"tur\":\"hata\",\"mesaj\":\"zaten acik\"}"); }
                return 1;
            }
        }
        // eski "Acilista baslat" kaydi kaldi ise sil (ozellik kaldirildi)
        try { using var k = Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run", true); k?.DeleteValue("Flux", false); } catch { }
        if (a.Contains("--ayir")) { var d = Display.VddDevice(); if (d != null) Display.Detach(d); else Display.ClearMark(); return 0; }
        if (headless) return Headless.Run();
        var app = new Application();
        return app.Run(new MainWindow(a.Contains("--tray"), a));
    }

    /// <summary>Sahte telefon (loopback) + gercek Session: 5 sn yakala+kodla, say, olc.</summary>
    static int SelfTest(bool vdd, bool portrait = false)
    {
        Target tg;
        if (vdd)
        {
            tg = portrait ? Display.AttachVdd(1170, 2532, 60) : Display.AttachVdd(2532, 1170, 60);
            if (tg == null) { Console.WriteLine("VDD bulunamadi"); return 2; }
        }
        else tg = Display.List().First(t => t.X == 0 && t.Y == 0);
        Console.WriteLine("hedef: " + tg);
        Console.WriteLine("ffmpeg: " + Capture.BuildArgs(tg, 60, 60));

        var lis = new TcpListener(IPAddress.Loopback, 0); lis.Start();
        int n = 0, keys = 0, staticN = 0, noAud = 0; long bytes = 0; bool vps = false; var sizes = new List<int>();
        string dump = Path.Combine(Path.GetTempPath(), portrait ? "flux-test-portrait.hevc" : "flux-test.hevc");
        using var df = File.Create(dump);   // ffprobe ile gercek kodlanan boyut/bozukluk kontrolu
        bool staticPhase = true; long firstTs = 0, lastTs = 0; string cfgJson = "";
        var phone = new Thread(() =>
        {
            using var c = lis.AcceptTcpClient(); c.NoDelay = true; var s = c.Client; var wl = new object();
            Wire.Read(s);
            Wire.Send(s, wl, Wire.Hello, Encoding.UTF8.GetBytes("{\"name\":\"Test\",\"w\":2532,\"h\":1170,\"scale\":3,\"hz\":60,\"ver\":1}"));
            try
            {
                while (true)
                {
                    var (t, d) = Wire.Read(s);
                    if (t == Wire.Config) cfgJson = Encoding.UTF8.GetString(d);
                    if (t != Wire.Video) continue;
                    n++; bytes += d.Length - 8; sizes.Add(d.Length - 8);
                    if (staticPhase) staticN++;
                    long now = Wire.NowUs; if (firstTs == 0) firstTs = now; lastTs = now;
                    var au = d.AsSpan(8);
                    df.Write(au);
                    if (!(au.Length > 4 && (au[0] == 0 && au[1] == 0 && (au[2] == 1 ? au[3] >> 1 == 35 : au[2] == 0 && au[3] == 1 && au[4] >> 1 == 35)))) noAud++;
                    for (int i = 0; i + 3 < au.Length && i < 64; i++) if (au[i] == 0 && au[i + 1] == 0 && au[i + 2] == 1) { int nt = (au[i + 3] >> 1) & 0x3f; if (nt == 32) vps = true; if (nt == 19 || nt == 20) keys++; }
                    Wire.Send(s, wl, Wire.Ack, d.AsSpan(0, 8));
                }
            }
            catch { }
        }) { IsBackground = true };
        phone.Start();

        var ses = new Session(); var cfg = new Cfg { Res = "retina", UsbMbps = 60 };
        var sock = new Socket(AddressFamily.InterNetwork, SocketType.Stream, ProtocolType.Tcp);
        sock.Connect(IPAddress.Loopback, ((IPEndPoint)lis.LocalEndpoint).Port);
        var run = new Thread(() => { try { ses.Run(sock, "usb", cfg, tg); } catch (Exception e) { Console.WriteLine("oturum: " + e.Message); } }) { IsBackground = true };
        run.Start();

        // 1.5 sn durgun ekran (dup_frames=0 kontrolu), sonra 3.5 sn imlec hareketi
        Thread.Sleep(1500); staticPhase = false;
        var end = DateTime.UtcNow.AddSeconds(3.5); double ang = 0;
        while (DateTime.UtcNow < end)
        {
            ang += 0.15;
            SetCursorPos(tg.X + tg.W / 2 + (int)(Math.Cos(ang) * tg.W / 4), tg.Y + tg.H / 2 + (int)(Math.Sin(ang) * tg.H / 4));
            Thread.Sleep(8);
        }
        ses.Close(); run.Join(3000);
        double dur = (lastTs - firstTs) / 1e6;
        Console.WriteLine($"CONFIG: {cfgJson}");
        Console.WriteLine($"toplam AU: {n}  (durgun 1.5 sn: {staticN})  sure: {dur:0.00}s  fps: {(dur > 0 ? n / dur : 0):0.0}  hareketli fps: {(n - staticN) / 3.5:0.0}");
        Console.WriteLine($"ort AU: {(n > 0 ? bytes / n : 0)} B  maks: {(sizes.Count > 0 ? sizes.Max() : 0)} B  Mbps: {(dur > 0 ? bytes * 8 / 1e6 / dur : 0):0.0}");
        Console.WriteLine($"Display dinamik: {Display.LastAttachDynamic}  AUD'suz birim: {noAud}  dosya: {dump}");
        Console.WriteLine($"anahtar kare (VPS): {vps}  IDR: {keys}  atlanan: {ses.Dropped}  ACK gecikme ort: {ses.LatMs:0.00} ms  maks: {ses.MaxLatMs:0.00} ms");
        if (ses.FfmpegErr != "") Console.WriteLine("ffmpeg stderr: " + ses.FfmpegErr.Trim());
        if (vdd) Display.Detach(tg.Device);
        return n > 0 && vps ? 0 : 1;
    }

    /// <summary>--test yakalama [hedefsiz | kayip [son]]: gercek Session, sahte telefon (loopback), sahte ffmpeg (MOORLINE_FFMPEG; pc/tests/yakalama_dene.py).
    /// Ekran yakalanmaz, monitor modu degismez. Cikti: bitis kodu, canli degisimleri, kare sayisi.</summary>
    static int YakalamaTest(bool hedefsiz, bool kayip, bool kalici)
    {
        // sanal ekran takili/kurulu makinede hedefsiz deneme gercek ekrani degistirirdi
        if (hedefsiz && Display.VddDevice() != null) { Console.WriteLine("ATLANDI"); return 0; }
        var tg = hedefsiz ? null : new Target(@"\\.\YOK", "", "NVIDIA", 0, 0, 0, 0, 640, 360, false);
        var lis = new TcpListener(IPAddress.Loopback, 0); lis.Start();
        int kare = 0;
        new Thread(() =>
        {
            try
            {
                using var c = lis.AcceptTcpClient(); var s = c.Client; var wl = new object();
                Wire.Read(s);
                Wire.Send(s, wl, Wire.Hello, "{\"name\":\"Test\",\"w\":2532,\"h\":1170,\"hz\":60}"u8);
                new Thread(() => { try { while (true) { Wire.Send(s, wl, Wire.Ping, default); Thread.Sleep(1000); } } catch { } }) { IsBackground = true }.Start();
                while (true) { var (t, d) = Wire.Read(s); if (t == Wire.Video) { kare++; Wire.Send(s, wl, Wire.Ack, d.AsSpan(0, 8)); } }
            }
            catch { }
        }) { IsBackground = true }.Start();
        var ses = new Session(); var sock = new Socket(AddressFamily.InterNetwork, SocketType.Stream, ProtocolType.Tcp);
        sock.Connect(IPAddress.Loopback, ((IPEndPoint)lis.LocalEndpoint).Port);
        if (kayip) ses.HedefDene = () => { if (ses.Sent > 0) throw new DurumHata("hata_sanal_ekran", kalici); };   // kare geldikten sonra hedef yok
        string kod = "surdu"; bool son = false; var canli = new List<int>(); bool onceki = false;
        var run = new Thread(() => { try { ses.Run(sock, "usb", new Cfg(), tg); } catch (DurumHata e) { kod = e.Kod; son = e.Son; } catch (Exception e) { kod = e.GetType().Name; } }) { IsBackground = true };
        var sw = System.Diagnostics.Stopwatch.StartNew(); run.Start();
        while (run.IsAlive && sw.ElapsedMilliseconds < (kayip ? 40000 : 25000)) { if (ses.Live != onceki) { onceki = !onceki; canli.Add(onceki ? 1 : 0); } Thread.Sleep(20); }
        bool sonCanli = ses.Live;
        if (run.IsAlive) { ses.Close(); run.Join(3000); kod = "surdu"; }
        Console.WriteLine(JsonSerializer.Serialize(new { kod, son, canli, sonCanli, kare, ms = sw.ElapsedMilliseconds }));
        return 0;
    }

    // ---- --test crypto: PC el sikismasi + GCM cerceve, loopback'te C# telefonla ----

    /// <summary>HKDF'yi RFC 5869'dan elle hesapla (CryptoKit hkdfDerivedSymmetricKey ile ayni tanim): .NET arguman sirasini dogrular.</summary>
    static byte[] Hkdf(byte[] z, byte[] salt, byte[] info, int len)
    {
        var prk = HMACSHA256.HashData(salt, z);
        var okm = new List<byte>(); byte[] t = [];
        for (byte i = 1; okm.Count < len; i++) { t = HMACSHA256.HashData(prk, (byte[])[.. t, .. info, i]); okm.AddRange(t); }
        return okm.Take(len).ToArray();
    }

    /// <summary>ios/Flux/Net.swift telefon tarafinin C# esi. mode: "ok", "fake" (kodu bilmiyor), "old" (v1: HANDSHAKE'i reddeder).</summary>
    static Sec FakePhone(Socket s, string code, string mode)
    {
        var wl = new object();
        var (t, pcPub) = Wire.Read(s);
        if (mode == "old" || t != Wire.Handshake || pcPub.Length != 65) { s.Close(); return null; }
        using var ec = ECDiffieHellman.Create(ECCurve.NamedCurves.nistP256);
        var p = ec.ExportParameters(false).Q; byte[] telPub = [4, .. p.X, .. p.Y];
        byte[] tr = [.. pcPub, .. telPub];
        using var peer = ECDiffieHellman.Create(new ECParameters { Curve = ECCurve.NamedCurves.nistP256, Q = new ECPoint { X = pcPub[1..33], Y = pcPub[33..] } });
        var k = Hkdf(ec.DeriveRawSecretAgreement(peer.PublicKey), tr, Encoding.ASCII.GetBytes("flux v1"), 96);
        byte[] mk = [.. k[64..], .. Encoding.ASCII.GetBytes(code)];
        var r = RandomNumberGenerator.GetBytes(32);
        var ctel = mode == "fake" ? RandomNumberGenerator.GetBytes(32) : HMACSHA256.HashData(mk, (byte[])[.. "tel"u8, .. tr, .. r]);
        Wire.Send(s, wl, Wire.Handshake, telPub, ctel);
        var (t2, ppc) = Wire.Read(s);
        if (t2 != Wire.Auth || mode != "fake" && !CryptographicOperations.FixedTimeEquals(ppc, HMACSHA256.HashData(mk, (byte[])[.. "pc"u8, .. tr]))) { s.Close(); return null; }
        Wire.Send(s, wl, Wire.Auth, r);
        return new Sec(k[32..64], k[..32], Wire.DirTelPc, Wire.DirPcTel);
    }

    static int CryptoTest()
    {
        int fail = 0;
        void Check(bool ok, string m) { Console.WriteLine((ok ? "OK   " : "HATA ") + m); if (!ok) fail++; }

        // ayni kodla tam tur: HELLO, buyuk VIDEO'lar, ACK
        Exception Pair(string pcCode, string telCode, string mode, Action<Sec, Socket, Sec, Socket> body = null)
        {
            var lis = new TcpListener(IPAddress.Loopback, 0); lis.Start();
            Sec ts = null; Socket tsock = null;
            var ph = new Thread(() => { try { tsock = lis.AcceptSocket(); ts = FakePhone(tsock, telCode, mode); } catch { } }) { IsBackground = true };
            ph.Start();
            var c = new Socket(AddressFamily.InterNetwork, SocketType.Stream, ProtocolType.Tcp) { ReceiveTimeout = 3000 };
            c.Connect(IPAddress.Loopback, ((IPEndPoint)lis.LocalEndpoint).Port);
            try { var ps = Wire.PcHandshake(c, new object(), pcCode); ph.Join(); body?.Invoke(ps, c, ts, tsock); return null; }
            catch (Exception e) { return e; }
            finally { c.Close(); tsock?.Close(); lis.Stop(); }
        }

        var e1 = Pair("123456", "123456", "ok", (ps, c, ts, t) =>
        {
            var wt = new object(); var wp = new object();
            Wire.Send(t, wt, Wire.Hello, "{\"ver\":2}"u8, c: ts);
            var (h, hd) = Wire.Read(c, ps);
            Check(h == Wire.Hello && Encoding.UTF8.GetString(hd) == "{\"ver\":2}", "HELLO sifreli geldi");
            var rnd = new Random(1); bool same = true;
            var rd = new Thread(() =>
            {
                for (int i = 0; i < 50; i++) { var (vt, vd) = Wire.Read(t, ts); same &= vt == Wire.Video && vd.Length == 8 + 1000 * i * i % 1_000_003; Wire.Send(t, wt, Wire.Ack, vd.AsSpan(0, 8), c: ts); }
            });
            rd.Start();
            for (int i = 0; i < 50; i++) { var au = new byte[1000 * i * i % 1_000_003]; rnd.NextBytes(au); Wire.Send(c, wp, Wire.Video, Wire.U64(i), au, ps); }
            int acks = 0; for (int i = 0; i < 50; i++) { var (at, ad) = Wire.Read(c, ps); if (at == Wire.Ack && System.Buffers.Binary.BinaryPrimitives.ReadInt64BigEndian(ad) == i) acks++; }
            rd.Join();
            Check(same && acks == 50, "50 VIDEO (1 MB'a kadar) + 50 ACK gidip geldi");
        });
        Check(e1 == null, "dogru kod: el sikisma" + (e1 == null ? "" : " -> " + e1.Message));
        var e2 = Pair("654321", "123456", "ok");
        Check(e2 is AuthFailed, "yanlis kod reddedildi (" + e2?.GetType().Name + ")");
        var e3 = Pair("123456", "123456", "fake");
        Check(e3 is IOException && e3.Message.Contains("kimliği"), "kodu bilmeyen sahte telefon reddedildi (" + e3?.Message + ")");
        var e4 = Pair("123456", "123456", "old");
        Check(e4 is IOException && e4.Message.Contains("eski"), "eski telefon net durumla reddedildi (" + e4?.Message + ")");

        // bozulma ve verim (bellekte, ayni anahtarlar)
        var k1 = RandomNumberGenerator.GetBytes(32); var k2 = RandomNumberGenerator.GetBytes(32);
        using var a = new Sec(k1.ToArray(), k2.ToArray(), 1, 2); using var b = new Sec(k2.ToArray(), k1.ToArray(), 2, 1);
        var f = new byte[4 + 1 + 1_000_000 + Sec.Tag];
        System.Buffers.Binary.BinaryPrimitives.WriteUInt32BigEndian(f, (uint)(f.Length - 4));
        a.Seal(f); f[100] ^= 1;
        bool rej = false; try { b.Open(f.AsSpan(0, 4), f.AsSpan(4)); } catch (IOException) { rej = true; }
        Check(rej, "degistirilmis cerceve reddedildi");
        using var a2 = new Sec(k1.ToArray(), k2.ToArray(), 1, 2); using var b2 = new Sec(k2.ToArray(), k1.ToArray(), 2, 1);
        var sw = System.Diagnostics.Stopwatch.StartNew(); long n = 0;
        while (sw.ElapsedMilliseconds < 1500) { a2.Seal(f); b2.Open(f.AsSpan(0, 4), f.AsSpan(4)); n++; }
        double mbs = n * 1e6 / 1048576 / sw.Elapsed.TotalSeconds;
        Console.WriteLine($"seal+open 1 MB cerceve: {mbs:0} MB/s  (150 Mbps = 18 MB/s -> {18.0 / mbs * 100:0.0}% tek cekirdek)");
        Console.WriteLine(fail == 0 ? "SONUC: gecti" : $"SONUC: {fail} hata");
        return fail == 0 ? 0 : 1;
    }
}
