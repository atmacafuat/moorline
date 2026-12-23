using System.Collections.Concurrent;
using System.IO;
using System.Net;
using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace Flux;

/// <summary>
/// --headless: pencere/tepsi yok, kontrol stdin/stdout'ta satir basina bir JSON (UTF-8).
/// cikis: {"tur":"merhaba","surum":1,"ayar":{..}} ; degisince en cok 2/sn {"tur":"durum",..} ;
///        {"tur":"olay","ad":"baglandi"|"koptu"|"ayar",..} ; {"tur":"hata","mesaj":..}
/// giris: {"komut":"baglan"|"kes"|"ayir"|"ayar"|"cik"} ; ayar alanlari: mode, ip, code, res (0-2), mbps, rot, pos.
/// "durum" ve kalici hatadaki "mesaj" kisa koddur (Link.Status), metne sayfa cevirir. Kalici hatadan sonra surec cikar (kod 3).
/// Ilk "baglan"a kadar Link baslamaz: ffmpeg yok, ag denemesi yok. stdin EOF = "cik".
/// </summary>
static class Headless
{
    static readonly BlockingCollection<string> outq = new(256);
    static readonly Link link = new();
    static bool started;
    static Thread writer;

    // okuyucu durursa satir duser, akis tikanmaz; kapanista (CompleteAdding sonrasi) sessiz
    static void Emit(object o) { try { outq.TryAdd(JsonSerializer.Serialize(o)); } catch { } }
    static void Hata(string m) => Emit(new { tur = "hata", mesaj = m });

    static object Ayar()
    {
        var c = Cfg.I;
        return new { mode = c.Mode, ip = c.Ip, code = c.Code, res = c.ResIndex, mbps = c.Mbps, rot = c.Rot, pos = c.Pos };
    }

    public static int Run()
    {
        var stdout = new StreamWriter(Console.OpenStandardOutput(), new UTF8Encoding(false)) { AutoFlush = true };
        writer = new Thread(() => { try { foreach (var l in outq.GetConsumingEnumerable()) stdout.WriteLine(l); } catch { } }) { IsBackground = true, Name = "flux-out" };
        writer.Start();
        Emit(new { tur = "merhaba", surum = 1, ayar = Ayar() });
        Session.SettingsChanged += () => Emit(new { tur = "olay", ad = "ayar", ayar = Ayar() });
        new Thread(StatusLoop) { IsBackground = true, Name = "flux-durum" }.Start();

        var stdin = new StreamReader(Console.OpenStandardInput(), new UTF8Encoding(false));
        string line;
        while ((line = stdin.ReadLine()) != null)
        {
            if (line.Trim() == "") continue;
            try { if (!Handle(JsonNode.Parse(line))) break; }
            catch (Exception e) { Hata("gecersiz komut: " + e.Message); }
        }
        Kapat();
        return 0;
    }

    static void Kapat()
    {
        link.Shutdown();
        outq.CompleteAdding();
        writer.Join(1000);
    }

    /// <returns>false: cik</returns>
    static bool Handle(JsonNode j)
    {
        string k = (string)j?["komut"];
        switch (k)
        {
            case "baglan":
                if (!started) { started = true; link.Start(); }
                link.Connect(); break;
            case "kes": link.Disconnect(); break;
            case "ayir": link.Ayir(); break;
            case "ayar": SetAyar(j); break;
            case "cik": return false;
            default: Hata("bilinmeyen komut: " + k); break;
        }
        return true;
    }

    static void SetAyar(JsonNode j)
    {
        var c = Cfg.I;
        string mode = (string)j["mode"] ?? c.Mode, ip = ((string)j["ip"] ?? c.Ip).Trim(), code = ((string)j["code"] ?? c.Code).Trim();
        if (mode == "wifi") { Hata("wifi disabled"); return; }
        if (mode != "usb") { Hata("mode: usb"); return; }
        if (ip != "" && !(IPAddress.TryParse(ip, out var a) && a.AddressFamily == System.Net.Sockets.AddressFamily.InterNetwork)) { Hata("ip gecersiz"); return; }
        if (code != "" && !(code.Length == 6 && code.All(char.IsAsciiDigit))) { Hata("code 6 hane"); return; }
        int res = (int?)j["res"] ?? c.ResIndex, rot = (int?)j["rot"] ?? c.Rot, pos = (int?)j["pos"] ?? c.Pos;
        if (res is < 0 or > 2 || rot is < 0 or > 1 || pos is < 0 or > 2) { Hata("res 0-2, rot 0-1, pos 0-2"); return; }
        bool relink = mode != c.Mode || ip != c.Ip || code != c.Code;
        c.Mode = mode; c.Ip = ip; c.Code = code; c.ResIndex = res; c.Rot = rot; c.Pos = pos;
        if (j["mbps"] != null) c.SetMbps(Math.Clamp((int)j["mbps"], 10, 150));
        c.Save();
        if (relink) link.Cur?.Close();   // yeni baglanti bilgisiyle yeniden kur (Enabled ise Link tekrar dener)
        else link.Cur?.Apply();
        Emit(new { tur = "olay", ad = "ayar", ayar = Ayar() });
    }

    static void StatusLoop()
    {
        string last = ""; bool wasLive = false;
        while (true)
        {
            // kalici hata (surucu yok, NVENC yok, yakalama olmuyor): tek kod yolla ve cik; Moorline hatayi gosterir, Baslat yine acik
            if (link.Olum is { } olum) { Hata(olum); Kapat(); Environment.Exit(3); }
            var ses = link.Cur; var c = Cfg.I;
            bool live = ses?.Live == true && link.Enabled;
            var (w, h) = c.Size(c.NW, c.NH);
            string st = JsonSerializer.Serialize(new
            {
                tur = "durum", durum = live ? "canli" : link.Status, canli = live, telefon = live ? ses.Phone : "",
                ms = live && ses.Acked > 0 ? (int)Math.Round(ses.LatMs) : 0, fps = live ? (int)Math.Round(ses.Fps) : 0, mbps = live ? (int)Math.Round(ses.Mbps) : 0,
                link = c.Mode, guvenli = live && ses.Secure, cozunurluk = live && ses.ResText != "" ? ses.ResText : $"{w}x{h}",
            });
            if (live != wasLive) { wasLive = live; Emit(new { tur = "olay", ad = live ? "baglandi" : "koptu" }); }
            if (st != last) { last = st; try { outq.TryAdd(st); } catch { return; } }
            Thread.Sleep(500);
        }
    }
}
