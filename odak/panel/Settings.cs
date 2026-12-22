using System.Globalization;
using System.IO;
using System.Text;
using System.Text.Json;

namespace Odak;

/// <summary>%APPDATA%\Odak\settings.json: baglanti + PC tarafi goruntu ayarlari.</summary>
public sealed class Cfg
{
    public string Mode { get; set; } = "usb";          // usb | wifi
    public string Ip { get; set; } = "";
    public string Code { get; set; } = "";
    public double Sharp { get; set; }                  // 0..100
    public double Contrast { get; set; }               // -100..100
    public double Bright { get; set; }
    public double Sat { get; set; }
    public double Warm { get; set; }                   // -100 (soguk) .. 100 (sicak)
    public string Lut { get; set; } = "";
    public double LutStrength { get; set; } = 100;     // 0..100
    // son oturum: pencere, sekme, PC tarafi, telefon ayarlari
    public double WinL { get; set; }
    public double WinT { get; set; }
    public double WinW { get; set; }
    public double WinH { get; set; }
    public bool WinMax { get; set; }
    public int Tab { get; set; }
    public string Preset { get; set; } = "";
    public bool Mirror { get; set; }
    public Dictionary<string, JsonElement> Phone { get; set; } = new();   // camera, format{w,h,fps}, codec, bitrate, ae, iso, ...

    static readonly string File_ = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Odak", "settings.json");
    public static readonly Cfg I = Load();

    static Cfg Load() { var c = Load0(); c.Mode = "usb"; return c; }   // v1: Wi-Fi disabled, see docs/SECURITY-DECISIONS.md #7
    static Cfg Load0()
    {
        try { return JsonSerializer.Deserialize<Cfg>(File.ReadAllText(File_)) ?? new Cfg(); }
        catch { return new Cfg(); }
    }

    public void Save()
    {
        lock (this)   // arayuz ve motor iş parçacıkları aynı anda kaydedebilir
            try { Directory.CreateDirectory(Path.GetDirectoryName(File_)); File.WriteAllText(File_, JsonSerializer.Serialize(this, new JsonSerializerOptions { WriteIndented = true })); }
            catch { }
    }

    public void ResetImage() { Sharp = Contrast = Bright = Sat = Warm = 0; Lut = ""; LutStrength = 100; }

    static string N(double v) => v.ToString("0.###", CultureInfo.InvariantCulture);

    /// <summary>ffmpeg -vf zinciri (bos = filtre yok). Her degisiklikte boru hatti yeniden kurulur.</summary>
    public string Filters()
    {
        var f = new List<string>();
        if (Sharp >= 1) f.Add($"unsharp=5:5:{N(Sharp / 100 * 1.5)}:5:5:0");
        if (Contrast != 0 || Bright != 0 || Sat != 0)
        {
            // "eq" yalniz GPL ffmpeg'de var, Moorline LGPL paketi indirir. lutyuv ayni tabloyu kurar (vf_eq.c create_lut, 8 bit):
            // Y = 256*(k*(y/255-0.5)+0.5+p), U/V = 256*(d*(u/255-0.5)+0.5). Sinir disi degeri lutyuv kirpar.
            string k = N(1 + Contrast / 200), uv = $"256*({N(1 + Sat / 100)}*(val/255-0.5)+0.5)";
            f.Add($"format=yuv420p,lutyuv=y=256*({k}*(val/255-0.5)+0.5+{N(Bright / 100 * 0.25)}):u={uv}:v={uv}");
        }
        if (Warm != 0) f.Add($"colorchannelmixer=rr={N(1 + Warm / 100 * 0.2)}:bb={N(1 - Warm / 100 * 0.2)}");
        var s = string.Join(",", f);
        if (Lut != "" && System.IO.File.Exists(Lut) && !Lut.Contains('\'') && LutStrength >= 1)
        {
            var lut = "lut3d=file='" + Lut.Replace("\\", "/").Replace(":", "\\:") + "':interp=tetrahedral";
            if (s != "") s += ",";
            if (LutStrength >= 99) s += lut;
            else { var k = LutStrength / 100; s += $"split[a][b];[b]{lut}[c];[a][c]blend=all_expr=A*{N(1 - k)}+B*{N(k)}"; }
        }
        return s;
    }
}
