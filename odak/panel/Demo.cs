using System.IO;
using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;

namespace Odak;

// --screenshot <png> ve --demo: motoru acmadan sahte verilerle arayuz
public partial class MainWindow
{
    const string DemoCaps = """
    {"type":"caps","cameras":[{"id":"u","device_type":"BuiltInUltraWideCamera","position":"back"},{"id":"w","device_type":"BuiltInWideAngleCamera","position":"back"},{"id":"f","device_type":"BuiltInWideAngleCamera","position":"front"}],
     "formats":[{"w":3840,"h":2160,"max_fps":30},{"w":1920,"h":1080,"max_fps":60},{"w":1280,"h":720,"max_fps":60}],
     "codecs":["h264","hevc"],"portrait_blur":true,"auto_frame":true,"wifi":{"enabled":false,"ip":"192.168.1.42","port_video":5000,"port_control":5001},
     "iso_min":25,"iso_max":3200,"exp_min_ns":250000,"exp_max_ns":66666667,"ev_min":-2,"ev_max":2,"zoom_min":1,"zoom_max":5,
     "ae_custom":true,"af_lock":true,"af_lens_position":true,"wb_gains":true,"torch":true,"focus_point":true}
    """;
    const string DemoState = """
    {"type":"state","camera":"w","w":1920,"h":1080,"fps":60,"codec":"hevc","bitrate":10000000,"portrait_blur":true,"blur_strength":0.6,"auto_frame":false,"wifi_enabled":false,"ip":"192.168.1.42","ae":"manual","iso":125,"exposure_ns":8333333,"ev":0,"af":"auto","lens_position":0.62,
     "awb":"manual","kelvin":5200,"tint":6,"zoom":1.4,"torch":false,"thermal":"nominal"}
    """;

    void LoadDemo()
    {
        E.Caps = JsonDocument.Parse(DemoCaps).RootElement.Clone();
        E.State = JsonDocument.Parse(DemoState).RootElement.Clone();
        E.HasCaps = E.HasState = true;
        E.Connected = true; E.Status = "Bağlı"; E.Fps = 59.8; E.Mbps = 10.1; E.ShmOpened = true; E.Written = 1000;
        var g = Cfg.I;   // yalniz bellekte: demo hicbir sey kaydetmez
        g.Mode = "usb"; g.Ip = "192.168.1.42"; g.Code = "482913";
        g.Sharp = 35; g.Contrast = 12; g.Bright = 0; g.Sat = 18; g.Warm = 10; g.Lut = @"C:\Luts\Sicak-film.cube"; g.LutStrength = 70;
        ApplyCaps();
        SyncLinkUi(); SyncImg();
        TgMirror.IsChecked = true;
        CbPre.Items.Add("Akşam masası"); CbPre.SelectedIndex = 0;
        liveSince = DateTime.UtcNow - new TimeSpan(0, 12, 48);
        PaintScene();
        Tick();
        Canvas.SetLeft(FocusMark, 441); Canvas.SetTop(FocusMark, 150); FocusMark.Opacity = 1;   // tiklama isareti
        if (!shot)
        {
            var t = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromMilliseconds(500) };
            t.Tick += (_, _) => Tick();
            t.Start();
        }
    }

    public void SaveShot(string path)
    {
        Root.UpdateLayout();
        var rtb = new RenderTargetBitmap((int)Root.ActualWidth, (int)Root.ActualHeight, 96, 96, PixelFormats.Pbgra32);
        rtb.Render(Root);
        var enc = new PngBitmapEncoder();
        enc.Frames.Add(BitmapFrame.Create(rtb));
        using var fs = File.Create(path);
        enc.Save(fs);
    }

    static double Sm(double a, double b, double x) { var t = Math.Clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); }
    static double Lerp(double a, double b, double t) => a + (b - a) * t;

    // maketteki sahnenin sade bir karsiligi: sicak duvar, pencere, lamba, portre silueti
    void PaintScene()
    {
        int W = Engine.PW, H = Engine.PH;
        var px = new byte[W * H * 4];
        for (int y = 0; y < H; y++)
            for (int x = 0; x < W; x++)
            {
                double nx = x / (double)W, ny = y / (double)H;
                double r, g, b;
                double wt = Sm(0, 0.45, nx); double wt2 = Sm(0.45, 1, nx);
                r = Lerp(Lerp(75, 94, wt), 42, wt2); g = Lerp(Lerp(74, 87, wt), 41, wt2); b = Lerp(Lerp(69, 77, wt), 40, wt2);
                // pencere
                double win = Sm(0.05, 0.1, nx) * (1 - Sm(0.3, 0.34, nx)) * Sm(0.08, 0.16, ny) * (1 - Sm(0.62, 0.72, ny));
                r = Lerp(r, 232, win * .85); g = Lerp(g, 232, win * .85); b = Lerp(b, 224, win * .85);
                // lamba
                double d = Math.Sqrt(Math.Pow((nx - 0.875) * 1.78, 2) + Math.Pow(ny - 0.62, 2)); double lamp = Math.Clamp(1 - d / 0.26, 0, 1) * 0.45;
                r = Lerp(r, 255, lamp); g = Lerp(g, 207, lamp); b = Lerp(b, 134, lamp);
                // govde
                double sh = (1 - Sm(0.0, 0.2, Math.Abs(nx - 0.5) - (0.12 + 0.22 * Sm(0.7, 1.0, ny)))) * Sm(0.70, 0.78, ny);
                r = Lerp(r, 40, sh); g = Lerp(g, 51, sh); b = Lerp(b, 58, sh);
                // bas
                double hd = Math.Sqrt(Math.Pow((nx - 0.5) * 1.78 / 0.13, 2) + Math.Pow((ny - 0.49) / 0.165, 2));
                double head = 1 - Sm(0.92, 1.0, hd);
                double lit = Sm(0.35, 0.65, nx);
                r = Lerp(r, Lerp(168, 66, lit), head); g = Lerp(g, Lerp(138, 52, lit), head); b = Lerp(b, Lerp(116, 44, lit), head);
                double hair = head * (1 - Sm(0.33, 0.40, ny)) * (ny < 0.40 ? 1 : 0);
                r = Lerp(r, 36, hair); g = Lerp(g, 28, hair); b = Lerp(b, 24, hair);
                // masa
                double desk = Sm(0.84, 0.86, ny);
                r = Lerp(r, 30, desk); g = Lerp(g, 25, desk); b = Lerp(b, 22, desk);
                // vinyet
                double v = 1 - 0.45 * Sm(0.45, 0.8, Math.Sqrt(Math.Pow(nx - 0.5, 2) + Math.Pow(ny - 0.5, 2)) * 1.5);
                int o = (y * W + x) * 4;
                px[o] = (byte)Math.Clamp(b * v, 0, 255); px[o + 1] = (byte)Math.Clamp(g * v, 0, 255); px[o + 2] = (byte)Math.Clamp(r * v, 0, 255); px[o + 3] = 255;
            }
        bmp.WritePixels(new Int32Rect(0, 0, W, H), px, W * 4, 0);
    }
}
