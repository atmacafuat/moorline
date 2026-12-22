using System.IO;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Windows;

namespace Odak;

static class Program
{
    [DllImport("kernel32")] static extern bool AttachConsole(int pid);

    // pencere kipi, --headless ve --selftest ayni kilidi paylasir: motoru ayni anda tek ornek calistirir
    public const string ShowEvent = @"Local\OdakGoster";
    static Mutex single;
    static bool First() { single = new Mutex(true, @"Local\OdakTekOrnek", out bool created); return created; }

    [STAThread]
    static int Main(string[] a)
    {
        CultureInfo.DefaultThreadCurrentCulture = CultureInfo.InvariantCulture;
        CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;
        int i = Array.IndexOf(a, "--selftest");
        if (i >= 0)
        {
            AttachConsole(-1);
            Console.SetOut(new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)) { AutoFlush = true });
            if (!First()) { Console.WriteLine("zaten acik"); return 2; }
            return SelfTest(i + 1 < a.Length && int.TryParse(a[i + 1], out var n) ? n : 10);
        }
        if (Array.IndexOf(a, "--dump-settings") >= 0)
        {
            AttachConsole(-1);
            Console.SetOut(new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)) { AutoFlush = true });
            Console.WriteLine(JsonSerializer.Serialize(Cfg.I, new JsonSerializerOptions { WriteIndented = true }));
            return 0;
        }
        if (Array.IndexOf(a, "--test") >= 0)   // pc/tests/kamera_arac_dene.py: motor, kilit, ayar yazimi yok
        {
            AttachConsole(-1);
            Console.SetOut(new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)) { AutoFlush = true });
            var t = new Cfg { Sharp = 30, Contrast = 40, Bright = -20, Sat = 60, Warm = 25 };
            Console.WriteLine(JsonSerializer.Serialize(new { suzgec = t.Filters(), renk = new Cfg { Contrast = 40, Bright = -20, Sat = 60 }.Filters(), bos = new Cfg().Filters(), host = Engine.HostYolu(a.ElementAtOrDefault(i = Array.IndexOf(a, "--test") + 1), a.ElementAtOrDefault(i + 1) ?? AppContext.BaseDirectory) }));
            return 0;
        }
        i = Array.IndexOf(a, "--probe");   // diagnostics: odak --probe <phone port>
        if (i >= 0)
        {
            AttachConsole(-1);
            try { using var s = Mux.Connect(int.Parse(a[i + 1])); Console.WriteLine("tunel acildi"); }
            catch (Mux.Err e) { Console.WriteLine("usbmux hata " + e.Code); }
            return 0;
        }
        i = Array.IndexOf(a, "--screenshot");   // docs: odak --screenshot <png> [sekme 0 kamera, 1 goruntu, 2 baglanti]  (motorsuz, sahte verili 1440x900 goruntu)
        if (i >= 0 && i + 1 < a.Length) return Shot(a[i + 1], i + 2 < a.Length && int.TryParse(a[i + 2], out var tab) ? tab : 1);
        if (Array.IndexOf(a, "--demo") >= 0) { new Application().Run(new MainWindow(demo: true)); return 0; }
        if (Array.IndexOf(a, "--headless") >= 0)
        {
            if (First()) return Headless.Run();
            using var o = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false));
            o.Write("{\"tur\":\"hata\",\"mesaj\":\"zaten acik\"}\n");
            return 2;
        }
        if (!First()) { try { EventWaitHandle.OpenExisting(ShowEvent).Set(); } catch { } return 0; }   // acik pencereyi one getir
        new Application().Run(new MainWindow(startTray: Array.IndexOf(a, "--tray") >= 0));
        return 0;
    }

    static int Shot(string path, int tab)
    {
        var app = new Application();
        var w = new MainWindow(demo: true, shot: true);
        w.Show();
        w.SelectTab(tab);
        app.Dispatcher.BeginInvoke(System.Windows.Threading.DispatcherPriority.ContextIdle, () =>
        {
            try { w.SaveShot(Path.GetFullPath(path)); }
            finally { app.Shutdown(); }
        });
        app.Run();
        return 0;
    }

    static double Ev(JsonElement s) => s.TryGetProperty("ev", out var v) && v.ValueKind == JsonValueKind.Number ? v.GetDouble() : double.NaN;

    static bool WaitFor(Func<bool> c, int ms)
    {
        var t = Environment.TickCount64 + ms;
        while (Environment.TickCount64 < t) { if (c()) return true; Thread.Sleep(20); }
        return c();
    }

    static int SelfTest(int secs)
    {
        var e = new Engine();
        e.Start();
        var t0 = DateTime.UtcNow;
        bool capsOk = WaitFor(() => e.HasCaps, 8000), ev1 = false, ev0 = false;
        if (capsOk)
        {
            WaitFor(() => e.HasState, 3000);
            e.Set("ev", 1.0);
            ev1 = WaitFor(() => e.HasState && Ev(e.State) > 0.5, 4000);
            e.Set("ev", 0.0);
            ev0 = WaitFor(() => e.HasState && Ev(e.State) < 0.5, 4000);
        }
        // fps is measured from the first decoded frame
        while ((DateTime.UtcNow - t0).TotalSeconds < secs)
        {
            Thread.Sleep(100);
        }
        long frames = e.Frames;
        double span = e.FirstFrame == default ? 0 : (DateTime.UtcNow - e.FirstFrame).TotalSeconds;
        double fps = span > 0.5 ? (frames - 1) / span : 0;
        double mbps = (DateTime.UtcNow - t0).TotalSeconds > 0 ? e.BytesIn * 8 / 1e6 / (DateTime.UtcNow - t0).TotalSeconds : 0;
        string status = e.Status;
        e.Stop();
        Console.WriteLine("{" +
            $"\"frames\":{frames},\"fps\":{fps:0.0},\"mbps\":{mbps:0.0},\"shm_opened\":{e.ShmOpened.ToString().ToLower()},\"shm_frames_written\":{e.Written}," +
            $"\"caps\":{(capsOk ? "true" : "false")},\"ev_roundtrip\":{(ev1 && ev0 ? "true" : "false")},\"status\":\"{status}\",\"last_error\":\"{e.LastError?.Replace("\"", "'")}\"" + "}");
        return fps >= 25 && capsOk ? 0 : 1;
    }
}
