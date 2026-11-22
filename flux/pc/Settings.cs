using System.IO;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace Flux;

/// <summary>%APPDATA%\Flux\settings.json</summary>
public sealed class Cfg
{
    public string Mode { get; set; } = "usb";      // usb | wifi
    public string Ip { get; set; } = "";
    public string Code { get; set; } = "";
    public string Res { get; set; } = "retina";    // retina | dengeli | buyuk
    public int UsbMbps { get; set; } = 60;
    public int WifiMbps { get; set; } = 25;
    public bool AutoConnect { get; set; } = true;
    public string Monitor { get; set; } = "";      // VDD yoksa kullanilacak aygit adi (\.\DISPLAY2)
    public double WinL { get; set; } = double.NaN;
    public double WinT { get; set; } = double.NaN;

    public int Rot { get; set; }                   // 0 yatay, 1 dikey
    public int Pos { get; set; } = 2;              // sanal ekran konumu: 0 sol, 1 ust, 2 sag
    [JsonIgnore] public int NW = 2532, NH = 1170;  // telefonun yerel yatay cozunurlugu (HELLO'dan)
    [JsonIgnore] public int ResIndex { get => Res == "dengeli" ? 1 : Res == "buyuk" ? 2 : 0; set => Res = value == 1 ? "dengeli" : value == 2 ? "buyuk" : "retina"; }
    public void SetMbps(int v) { if (Mode == "wifi") WifiMbps = v; else UsbMbps = v; }

    public int Mbps => Mode == "wifi" ? WifiMbps : UsbMbps;

    /// <summary>Telefon yerel cozunurlugunden secilen cozunurluk (cift sayi).</summary>
    public (int w, int h) Size(int nw, int nh)
    {
        double k = Res == "dengeli" ? 2.0 / 3 : Res == "buyuk" ? 0.5 : 1;
        int w = (int)Math.Round(nw * k / 2) * 2, h = (int)Math.Round(nh * k / 2) * 2;
        return Rot == 1 ? (h, w) : (w, h);
    }

    static readonly string File_ = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Flux", "settings.json");
    public static readonly Cfg I = Load();
    static Cfg Load() { Cfg c; try { c = JsonSerializer.Deserialize<Cfg>(File.ReadAllText(File_)) ?? new Cfg(); } catch { c = new Cfg(); } c.Mode = "usb"; return c; }  // v1: Wi-Fi disabled, see docs/SECURITY-DECISIONS.md #7
    static readonly object sl = new();
    /// <summary>UI ve oturum is parcacigindan cagrilir: kilitli, gecici dosya + yer degistirme (yarim JSON kalmaz).</summary>
    public void Save()
    {
        lock (sl)
        {
            try
            {
                Directory.CreateDirectory(Path.GetDirectoryName(File_));
                string tmp = File_ + ".tmp";
                File.WriteAllText(tmp, JsonSerializer.Serialize(this, new JsonSerializerOptions { WriteIndented = true }));
                File.Move(tmp, File_, true);
            }
            catch { }
        }
    }
}
