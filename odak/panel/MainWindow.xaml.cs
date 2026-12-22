using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Documents;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Imaging;
using System.Windows.Shell;
using System.Windows.Threading;
using Shp = System.Windows.Shapes;

namespace Odak;

public partial class MainWindow : Window
{
    sealed record Opt(string L, object V) { public override string ToString() => L; }

    delegate IEnumerable<(double v, string l)> Marks(double lo, double hi);

    sealed class Ctl
    {
        public string Key; public Slider S; public TextBlock V, Label; public Run Note; public Grid Row;
        public bool Log, Rev, Auto; public double Lo, Hi, Mul = 1;
        public string Unit, AutoTag; public Marks Mk;
        public Func<double, string> Fmt; public Func<double, object> Pack;
        public DateTime Touched; public long LastSend; public bool Pending;
        public Action<double> Local;   // PC-side setting: not sent to the phone
        public double Real => Log ? Math.Exp(S.Value) : S.Value;
    }

    readonly Oturum K = new();
    Engine E => K.E;
    readonly bool demo, shot;
    readonly Dictionary<string, Ctl> C = new();
    readonly Dictionary<string, RadioButton[]> Segs = new();
    readonly Dictionary<string, ToggleButton> Tgs = new();
    readonly Dictionary<string, DateTime> tgTouched = new();
    readonly bool startTray;
    readonly Dictionary<string, DateTime> segTouched = new();
    readonly List<RadioButton> camBtns = new();
    readonly WriteableBitmap bmp = new(Engine.PW, Engine.PH, 96, 96, PixelFormats.Bgra32, null);
    readonly SolidColorBrush bracketBrush = new();
    bool upd, focusOK, preUpd, isLive;
    DateTime comboTouched, torchTouched, camTouched, liveSince;

    Brush Br(string k) => (Brush)FindResource(k);
    Color Col(string k) => (Color)FindResource(k);

    public MainWindow(bool demo = false, bool shot = false, bool startTray = false)
    {
        this.demo = demo; this.shot = shot; this.startTray = startTray;
        InitializeComponent();
        if (shot) { SizeToContent = SizeToContent.WidthAndHeight; Root.Width = 1440; Root.Height = 900; }
        else if (demo) { }
        else { Width = Math.Min(1440, SystemParameters.WorkArea.Width); Height = Math.Min(900, SystemParameters.WorkArea.Height); }
        Pv.Source = bmp;
        bracketBrush.Color = Col("Text3Color");
        Brackets.Stroke = bracketBrush;
        BuildControls();
        WireChrome();
        WireExtras();
        RefreshPresets(Cfg.I.Preset);
        SetLive(false, true);
        if (demo) { LoadDemo(); return; }
        RestoreWindow();
        SelectTab(Cfg.I.Tab);
        TgMirror.IsChecked = Cfg.I.Mirror;
        SizeChanged += (_, _) => Dirty();
        LocationChanged += (_, _) => Dirty();
        K.CapsChanged += () => Dispatcher.BeginInvoke(ApplyCaps);
        K.StateChanged += () => Dispatcher.BeginInvoke(ApplyState);
        K.Touch += k => Dispatcher.BeginInvoke(() => Touched(k));
        K.Changed += () => Dispatcher.BeginInvoke(() => { SyncImg(); TgMirror.IsChecked = Cfg.I.Mirror; });
        Closed += (_, _) => { PersistNow(); tray?.Dispose(); K.Stop(); };
        InitTray();
        K.Start();
        var t = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(33) };
        t.Tick += (_, _) => Tick();
        t.Start();
    }

    // ---------------- pencere ----------------
    [DllImport("dwmapi")] static extern int DwmSetWindowAttribute(IntPtr h, int attr, ref int v, int size);

    protected override void OnSourceInitialized(EventArgs e)
    {
        base.OnSourceInitialized(e);
        if (shot) return;
        try
        {
            var h = new WindowInteropHelper(this).Handle;
            int round = 2; DwmSetWindowAttribute(h, 33, ref round, 4);   // DWMWA_WINDOW_CORNER_PREFERENCE = round
            // Mica yok: cam cerceve baslik cubuguna uzatilinca Windows kendi min/max/kapat dugmelerini bizimkilerin ustune ciziyordu.
        }
        catch { /* duz renk baslik cubugu kalir */ }
    }

    void SyncMax()
    {
        bool mx = WindowState == WindowState.Maximized;
        Root.Margin = mx ? new Thickness(SystemParameters.WindowResizeBorderThickness.Left + 1) : new Thickness(0);
        MaxGlyph.Text = mx ? "" : "";   // geri yukle : buyut
    }

    void WireChrome()
    {
        BtnMin.Click += (_, _) => WindowState = WindowState.Minimized;
        BtnMax.Click += (_, _) => WindowState = WindowState == WindowState.Maximized ? WindowState.Normal : WindowState.Maximized;
        BtnClose.Click += (_, _) => Close();   // gercek cikis tepsiden; pencere kapaninca tepsiye iner
        StateChanged += (_, _) => { SyncMax(); Dirty(); };
        CbPre.SelectionChanged += (_, _) => { if (!preUpd && CbPre.SelectedItem is string n) { TbName.Text = n; Cfg.I.Preset = n; Dirty(); LoadPreset(n); } };
        BtnSave.Click += (_, _) =>
        {
            if (CbPre.SelectedItem is string n) TbName.Text = n;
            SavePop.IsOpen = true;
            Dispatcher.BeginInvoke(() => { TbName.Focus(); TbName.SelectAll(); }, DispatcherPriority.Input);
        };
        BtnSaveOk.Click += (_, _) => { SavePreset(); SavePop.IsOpen = false; };
        TbName.KeyDown += (_, e) => { if (e.Key == Key.Enter) { SavePreset(); SavePop.IsOpen = false; } };
        BtnDelete.Click += (_, _) => { DeletePreset(); SavePop.IsOpen = false; };
        CbFmt.SelectionChanged += (_, _) => { if (!upd && CbFmt.SelectedItem is Opt o) { comboTouched = DateTime.UtcNow; E.Set("format", o.V); } };
        TgTorch.Click += (_, _) => { torchTouched = DateTime.UtcNow; E.Set("torch", TgTorch.IsChecked == true); };
        TgMirror.Click += (_, _) => K.SetMirror(TgMirror.IsChecked == true);
    }

    // ---------------- bicim yardimcilari ----------------
    static string D(double v, string f) => v.ToString(f, CultureInfo.InvariantCulture).Replace('.', ',');
    static string Sg(double v, string f)   // isaretli: +1,5 / −0,5 / ±0,0
    {
        if (Math.Abs(v) < 0.05 && f.Contains('.')) return "±" + D(0, f);
        return (v < 0 ? "−" : v > 0 ? "+" : "") + D(Math.Abs(v), f);
    }
    static string ExpFmt(double ns) { double s = ns / 1e9; return s >= 0.5 ? D(s, "0.0") + "\"" : "1/" + Math.Round(1 / s).ToString(CultureInfo.InvariantCulture); }

    static IEnumerable<(double, string)> IsoMarks(double lo, double hi)
    { for (double v = 25; v <= 3200 * 1.01; v *= 2) if (v >= lo * 0.999 && v <= hi * 1.001) yield return (v, v.ToString("0", CultureInfo.InvariantCulture)); }

    static IEnumerable<(double, string)> ShutterMarks(double lo, double hi)
    {
        var lab = new HashSet<int> { 15, 60, 250, 1000, 4000, 16000 };
        foreach (int d in new[] { 15, 30, 60, 125, 250, 500, 1000, 2000, 4000, 8000, 16000 })
        { double ns = 1e9 / d; if (ns >= lo * 0.999 && ns <= hi * 1.001) yield return (ns, lab.Contains(d) ? "1/" + d : null); }
    }

    static Marks Steps(double a, double b, double step, Func<double, string> lab) => (lo, hi) =>
    {
        var l = new List<(double, string)>();
        for (double v = a; v <= b + 1e-9; v += step) if (v >= lo - 1e-9 && v <= hi + 1e-9) l.Add((v, lab(v)));
        return l;
    };

    // ---------------- kontrol kurulumu ----------------
    Ctl AddSlider(StackPanel body, string label, string key, double lo, double hi, Func<double, string> fmt, string unit = null, bool log = false, bool rev = false,
                  Func<double, object> pack = null, double mul = 1, bool snap = false, Marks marks = null, Brush strip = null, int size = 17, bool dial = false)
    {
        var c = new Ctl { Key = key, Log = log, Rev = rev, Fmt = fmt, Unit = unit, Mk = marks, Pack = pack ?? (v => v), Mul = mul };
        c.S = new Slider { Style = (Style)FindResource(dial ? "DialSlider" : "RulerSlider"), IsDirectionReversed = rev };
        if (dial) c.S.HorizontalAlignment = HorizontalAlignment.Left;
        c.V = new TextBlock { FontSize = size, HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Bottom };
        if (dial) c.V.FontFamily = (FontFamily)FindResource("FxMedium");
        else c.V.Style = (Style)FindResource("Engrave");
        c.V.FontSize = size;
        c.Label = new TextBlock { Style = (Style)FindResource("Lbl"), VerticalAlignment = VerticalAlignment.Bottom, Text = label, Margin = new Thickness(0, 0, 0, size >= 30 ? 5 : size >= 17 ? 1 : 0) };
        if (key == "ev") { c.Note = new Run(""); c.Note.SetResourceReference(TextElement.ForegroundProperty, "Text3"); c.Label.Inlines.Add(c.Note); }
        if (snap) { c.S.IsSnapToTickEnabled = true; c.S.TickFrequency = 1; }
        if (strip != null) Ruler.SetStrip(c.S, strip);
        c.Row = new Grid { Margin = new Thickness(0, body.Children.Count > 0 ? 18 : 0, 0, 0) };
        c.Row.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        c.Row.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
        var head = new Grid { Margin = new Thickness(0, 0, 0, dial ? 10 : -3) };
        head.Children.Add(c.Label); head.Children.Add(c.V);
        Grid.SetRow(c.S, 1);
        c.Row.Children.Add(head); c.Row.Children.Add(c.S);
        body.Children.Add(c.Row);
        C[key] = c;
        SetRange(c, lo, hi);
        c.S.ValueChanged += (_, _) => { Show(c); if (upd) return; c.Touched = DateTime.UtcNow; Throttle(c); };
        if (dial) WireDial(c);
        return c;
    }

    void WireDial(Ctl c)
    {
        double lastX = 0;
        void Zoom(double f) => c.S.Value = Math.Clamp(c.S.Value * f, c.S.Minimum, c.S.Maximum);
        c.S.PreviewMouseLeftButtonDown += (_, e) => { c.S.CaptureMouse(); lastX = e.GetPosition(c.S).X; e.Handled = true; };
        c.S.PreviewMouseMove += (_, e) =>
        {
            if (!c.S.IsMouseCaptured || e.LeftButton != MouseButtonState.Pressed) return;
            double x = e.GetPosition(c.S).X; Zoom(Math.Exp(-(x - lastX) / DialScale.K)); lastX = x;
        };
        c.S.PreviewMouseLeftButtonUp += (_, _) => c.S.ReleaseMouseCapture();
        c.S.MouseWheel += (_, e) => { Zoom(Math.Exp(e.Delta / 120.0 * 0.06)); e.Handled = true; };
    }

    void SetRange(Ctl c, double lo, double hi)
    {
        if (!(hi > lo) || (c.Log && lo <= 0)) return;
        bool u = upd; upd = true;
        c.Lo = lo; c.Hi = hi;
        c.S.Minimum = c.Log ? Math.Log(lo) : lo; c.S.Maximum = c.Log ? Math.Log(hi) : hi;
        c.S.SmallChange = (c.S.Maximum - c.S.Minimum) / 100; c.S.LargeChange = (c.S.Maximum - c.S.Minimum) / 20;
        upd = u;
        if (c.Mk != null)
        {
            var pos = new List<double>(); var lab = new List<string>();
            foreach (var (v, l) in c.Mk(lo, hi))
            {
                double f = c.Log ? (Math.Log(v) - Math.Log(lo)) / (Math.Log(hi) - Math.Log(lo)) : (v - lo) / (hi - lo);
                if (c.Rev) f = 1 - f;
                pos.Add(Math.Clamp(f, 0, 1)); lab.Add(l);
            }
            Ruler.SetSpec(c.S, new RulerSpec(pos.ToArray(), lab.ToArray()));
        }
        Show(c);
    }

    void SetVal(Ctl c, double real)
    {
        bool u = upd; upd = true;
        c.S.Value = c.Log ? Math.Log(Math.Max(real, c.Lo > 0 ? c.Lo : 1e-9)) : real;
        upd = u;
        Show(c);
    }

    // buyuk, kazinmis okuma: sayi + kucuk birim
    void Show(Ctl c)
    {
        var t = c.V; t.Inlines.Clear();
        t.Inlines.Add(new Run(c.Fmt(c.Real)));
        string suf = c.Auto && c.AutoTag != null ? c.AutoTag : c.Unit;
        if (!string.IsNullOrEmpty(suf))
        {
            var r = new Run(" " + suf) { FontSize = 12, FontFamily = (FontFamily)FindResource("UiRegular") };
            r.SetResourceReference(TextElement.ForegroundProperty, "Text2");
            t.Inlines.Add(r);
        }
        t.SetResourceReference(TextBlock.ForegroundProperty, c.Auto ? "Text2" : "Text1");
    }

    // Otomatik: igne ici bos, surukleme yok, deger telefondan okunur
    void SetAuto(Ctl c, bool a)
    {
        c.Auto = a;
        Ruler.SetAuto(c.S, a);
        c.S.IsHitTestVisible = !a;
        Show(c);
    }

    string SegVal(string k)
    {
        if (Segs.TryGetValue(k, out var rbs)) foreach (var rb in rbs) if (rb.IsChecked == true) return (string)rb.Tag;
        return null;
    }

    void RefreshModes()
    {
        bool aeMan = SegVal("ae") == "manual", afMan = SegVal("af") == "manual", awbMan = SegVal("awb") == "manual";
        SetAuto(C["iso"], !aeMan); SetAuto(C["exposure_ns"], !aeMan);
        SetAuto(C["ev"], aeMan); C["ev"].Row.Opacity = aeMan ? 0.38 : 1; C["ev"].Note.Text = aeMan ? "  otomatikte" : "";
        SetAuto(C["lens_position"], !afMan);
        SetAuto(C["kelvin"], !awbMan); SetAuto(C["tint"], !awbMan);
    }

    // at most one message per 50 ms, the final value is always sent
    void Throttle(Ctl c)
    {
        long now = Environment.TickCount64, wait = 50 - (now - c.LastSend);
        if (wait <= 0) { Flush(c); return; }
        if (c.Pending) return;
        c.Pending = true;
        var t = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(wait + 1) };
        t.Tick += (_, _) => { t.Stop(); c.Pending = false; Flush(c); };
        t.Start();
    }

    void Flush(Ctl c) { c.LastSend = Environment.TickCount64; if (c.Local != null) c.Local(c.Real); else E.Set(c.Key, c.Pack(c.Real)); }

    void AddSeg(string key, Panel host, string[] labels, string[] vals)
    {
        var rbs = new RadioButton[labels.Length];
        for (int i = 0; i < labels.Length; i++)
        {
            var rb = new RadioButton { Content = labels[i], GroupName = key, Tag = vals[i], Style = (Style)FindResource("SegItem") };
            var v = vals[i];
            rb.Click += (_, _) => { segTouched[key] = DateTime.UtcNow; E.Set(key, v); RefreshModes(); };
            rbs[i] = rb; host.Children.Add(rb);
        }
        Segs[key] = rbs;
    }

    void BuildControls()
    {
        PgCam.IsEnabled = PhoneFx.IsEnabled = Deck.IsEnabled = false;

        AddSeg("ae", SegAe, new[] { "Otomatik", "Manuel" }, new[] { "auto", "manual" });
        AddSlider(PozBody, "Enstantane", "exposure_ns", 1e5, 1e8, ExpFmt, log: true, rev: true, pack: v => (long)Math.Round(v), marks: ShutterMarks, size: 30);
        AddSlider(PozBody, "ISO", "iso", 25, 3200, v => D(v, "0"), log: true, marks: IsoMarks);
        AddSlider(PozBody, "Pozlama telafisi", "ev", -2, 2, v => Sg(v, "0.0"), marks: Steps(-2, 2, 1, v => Sg(v, "0")));

        AddSeg("af", SegAf, new[] { "Otomatik", "Manuel" }, new[] { "auto", "manual" });
        var lens = AddSlider(OdakBody, "Mercek konumu", "lens_position", 0, 1, v => D(v, "0.00"),
            marks: Steps(0, 1, 0.25, v => v == 0 ? "Yakın" : v == 1 ? "Uzak" : D(v, "0.##")));
        lens.AutoTag = "otomatik";

        AddSeg("awb", SegAwb, new[] { "Otomatik", "Manuel", "Kilit" }, new[] { "auto", "manual", "lock" });
        AddSlider(WbBody, "Sıcaklık", "kelvin", 2500, 8000, v => D(v, "0"), unit: "K", pack: v => Math.Round(v), marks: Steps(3000, 8000, 1000, v => D(v, "0")), strip: Br("StripKelvin"));
        AddSlider(WbBody, "Ton", "tint", -150, 150, v => Sg(Math.Round(v), "0"), pack: v => Math.Round(v), marks: Steps(-150, 150, 75, v => Sg(v, "0")), strip: Br("StripTint"));

        var zl = AddSlider(ZoomBody, "Yakınlaştırma", "zoom", 1, 5, DialScale.Fmt, size: 15, dial: true);
        zl.Label.Style = (Style)FindResource("Lbl");

        AddSlider(BitBody, "Bit hızı", "bitrate", 5, 100, v => D(v, "0"), unit: "Mbps", pack: v => (long)(Math.Round(v) * 1e6), mul: 1e6, snap: true, marks: Steps(10, 100, 10, v => D(v, "0")));

        AddSeg("codec", SegCodec, new[] { "H.264", "HEVC" }, new[] { "h264", "hevc" });

        AddSlider(BlurBody, "Bulanıklık gücü", "blur_strength", 0, 1, v => D(v * 100, "0"), unit: "%", marks: Steps(0, 1, 0.25, v => D(v * 100, "0")));

        var g = Cfg.I;
        void Img(string key, string label, double lo, double hi, double init, Action<double> set, StackPanel body, string unit = null, Func<double, string> fmt = null, Marks mk = null, double step = 0)
        {
            var c = AddSlider(body, label, key, lo, hi, fmt ?? (v => Sg(Math.Round(v), "0")), unit: unit, marks: mk, snap: step > 0);
            c.Local = v => { set(Math.Round(v)); g.Save(); };
            SetVal(c, init);
        }
        Img("img_sharp", "Netlik", 0, 100, g.Sharp, v => g.Sharp = v, ImgBody, fmt: v => D(Math.Round(v), "0"), mk: Steps(0, 100, 25, v => D(v, "0")));
        Img("img_contrast", "Kontrast", -100, 100, g.Contrast, v => g.Contrast = v, ImgBody, mk: Steps(-100, 100, 50, v => Sg(v, "0")));
        Img("img_bright", "Parlaklık", -100, 100, g.Bright, v => g.Bright = v, ImgBody, mk: Steps(-100, 100, 50, v => Sg(v, "0")));
        Img("img_sat", "Doygunluk", -100, 100, g.Sat, v => g.Sat = v, ImgBody, mk: Steps(-100, 100, 50, v => Sg(v, "0")));
        Img("img_warm", "Renk sıcaklığı", -100, 100, g.Warm, v => g.Warm = v, ImgBody, mk: Steps(-100, 100, 50, v => Sg(v, "0")));
        Img("img_lut", "LUT gücü", 0, 100, g.LutStrength, v => g.LutStrength = v, LutBody, unit: "%", fmt: v => D(Math.Round(v), "0"), mk: Steps(0, 100, 25, v => D(v, "0")));

        RefreshModes();
    }

    // ---------------- caps / state ----------------
    static double? N(JsonElement e, string k) => Oturum.N(e, k);
    static bool F(JsonElement e, string k) => Oturum.F(e, k);
    static string Sx(JsonElement e, string k) => Oturum.Sx(e, k);

    static (string, string) CamLabel(JsonElement c)
    {
        var t = Sx(c, "device_type") ?? "";
        if (Sx(c, "position") == "front") return ("Ön", null);
        if (t.Contains("UltraWide")) return ("Ultra geniş", "0,5×");
        if (t.Contains("Telephoto")) return ("Tele", null);
        return ("Geniş", "1×");
    }

    void ApplyCaps()
    {
        var c = E.Caps;
        if (c.ValueKind != JsonValueKind.Object) return;
        upd = true;
        SegCam.Children.Clear(); camBtns.Clear();
        if (c.TryGetProperty("cameras", out var cams) && cams.ValueKind == JsonValueKind.Array)
            foreach (var cam in cams.EnumerateArray())
            {
                var id = Sx(cam, "id"); var (name, fac) = CamLabel(cam);
                var sp = new StackPanel { Orientation = Orientation.Horizontal };
                sp.Children.Add(new TextBlock { Text = name });
                if (fac != null) sp.Children.Add(new TextBlock { Text = fac, Style = (Style)FindResource("SegSub") });
                var rb = new RadioButton { Content = sp, GroupName = "cam", Tag = id, Style = (Style)FindResource("SegItem") };
                rb.Click += (_, _) => { camTouched = comboTouched = DateTime.UtcNow; E.Set("camera", id); };
                camBtns.Add(rb); SegCam.Children.Add(rb);
            }
        fmtAll.Clear();
        fmtAll.AddRange(Oturum.Formats(c));
        bool hevcOk = false;
        if (c.TryGetProperty("codecs", out var cdc) && cdc.ValueKind == JsonValueKind.Array) foreach (var x in cdc.EnumerateArray()) if (x.GetString() == "hevc") hevcOk = true;
        Segs["codec"][1].IsEnabled = hevcOk;
        Segs["codec"][0].IsEnabled = c.TryGetProperty("codecs", out _) ;
        fmtCodec = null;
        FillFormats();
        upd = false;

        SetRange(C["iso"], N(c, "iso_min") ?? 25, N(c, "iso_max") ?? 3200);
        SetRange(C["exposure_ns"], N(c, "exp_min_ns") ?? 1e5, N(c, "exp_max_ns") ?? 1e8);
        SetRange(C["ev"], N(c, "ev_min") ?? -2, N(c, "ev_max") ?? 2);
        SetRange(C["zoom"], N(c, "zoom_min") ?? 1, N(c, "zoom_max") ?? 5);
        bool ae = F(c, "ae_custom"), lens = F(c, "af_lens_position"), wb = F(c, "wb_gains");
        C["iso"].S.IsEnabled = C["exposure_ns"].S.IsEnabled = ae;
        Segs["ae"][1].IsEnabled = ae;
        Segs["af"][1].IsEnabled = F(c, "af_lock") || lens;
        C["lens_position"].S.IsEnabled = lens;
        Segs["awb"][1].IsEnabled = wb;
        C["kelvin"].S.IsEnabled = C["tint"].S.IsEnabled = wb;
        TgTorch.IsEnabled = F(c, "torch");
        TgBlur.IsEnabled = F(c, "portrait_blur"); C["blur_strength"].S.IsEnabled = TgBlur.IsEnabled;
        TgFrame.IsEnabled = F(c, "auto_frame");
        TgWifi.IsEnabled = c.TryGetProperty("wifi", out var wf) && wf.ValueKind == JsonValueKind.Object;
        TgBlur.ToolTip = TgBlur.IsEnabled ? null : "Bu telefon desteklemiyor";
        TgFrame.ToolTip = TgFrame.IsEnabled ? null : "Bu telefon desteklemiyor";
        focusOK = F(c, "focus_point");
        Pv.Cursor = focusOK ? Cursors.Cross : Cursors.Arrow;
        PvHint.Visibility = focusOK ? Visibility.Visible : Visibility.Collapsed;
        if (E.HasState) ApplyState();
    }

    void ApplyState()
    {
        var s = E.State;
        if (s.ValueKind != JsonValueKind.Object) return;
        var now = DateTime.UtcNow;
        if ((now - comboTouched).TotalSeconds > 1.5)
        {
            upd = true;
            var id = Sx(s, "camera");
            foreach (var rb in camBtns) rb.IsChecked = (string)rb.Tag == id;
            int w = (int)(N(s, "w") ?? 0), h = (int)(N(s, "h") ?? 0), fps = (int)Math.Round(N(s, "fps") ?? 0);
            foreach (Opt o in CbFmt.Items) { var d = (Dictionary<string, int>)o.V; if (d["w"] == w && d["h"] == h && d["fps"] == fps && !Equals(CbFmt.SelectedItem, o)) CbFmt.SelectedItem = o; }
            upd = false;
        }
        foreach (var (k, c) in C)
        {
            var v = N(s, k);
            if (v == null || c.S.IsMouseCaptureWithin || c.Pending || (now - c.Touched).TotalSeconds < 1.2) continue;
            SetVal(c, Math.Clamp(v.Value / c.Mul, c.Lo, c.Hi));
        }
        foreach (var (k, rbs) in Segs)
        {
            var v = Sx(s, k);
            if (v == null || (segTouched.TryGetValue(k, out var t) && (now - t).TotalSeconds < 1.2)) continue;
            foreach (var rb in rbs) rb.IsChecked = (string)rb.Tag == v;
        }
        if ((now - torchTouched).TotalSeconds > 1.2) TgTorch.IsChecked = F(s, "torch");
        foreach (var (k, tg) in Tgs)
            if (!(tgTouched.TryGetValue(k, out var tt) && (now - tt).TotalSeconds < 1.2) && s.TryGetProperty(k, out var tv) && tv.ValueKind is JsonValueKind.True or JsonValueKind.False) tg.IsChecked = tv.ValueKind == JsonValueKind.True;
        if (Sx(s, "codec") is { } cd && cd != fmtCodec) { upd = true; FillFormats(); upd = false; }
        ShowWifiInfo();
        RefreshModes();
    }

    // ---------------- canli durum ----------------
    void Anim(DependencyObject o, DependencyProperty p, AnimationTimeline t)
    {
        if (demo || !SystemParameters.ClientAreaAnimation) { ((IAnimatable)o).BeginAnimation(p, null); return; }
        ((IAnimatable)o).BeginAnimation(p, t);
    }

    static KeySpline Ease => new(0.2, 0, 0, 1);

    void SetLive(bool live, bool init = false)
    {
        if (!init && live == isLive) return;
        isLive = live;
        if (live && liveSince == default) liveSince = DateTime.UtcNow;
        if (!live) liveSince = default;
        BadgeText.Text = live ? "Yayında" : "Bekliyor";
        BadgeTimer.Visibility = live ? Visibility.Visible : Visibility.Collapsed;
        var res = live ? "Accent" : "Text3";
        RingOuter.SetResourceReference(Shp.Shape.StrokeProperty, res);
        RingDot.SetResourceReference(Shp.Shape.FillProperty, res);
        var to = Col(live ? "AccentColor" : "Text3Color");
        if (demo || !SystemParameters.ClientAreaAnimation) { bracketBrush.BeginAnimation(SolidColorBrush.ColorProperty, null); bracketBrush.Color = to; }
        else
        {
            var a = new ColorAnimationUsingKeyFrames();
            a.KeyFrames.Add(new SplineColorKeyFrame(to, TimeSpan.FromMilliseconds(420), Ease));
            bracketBrush.BeginAnimation(SolidColorBrush.ColorProperty, a);
        }
        // tek surekli hareket: yavas canli nokta (4 sn dongu, 1 -> 0,55)
        if (live) Anim(RingDot, OpacityProperty, new DoubleAnimation(1, 0.55, TimeSpan.FromSeconds(2)) { AutoReverse = true, RepeatBehavior = RepeatBehavior.Forever, EasingFunction = new SineEase { EasingMode = EasingMode.EaseInOut } });
        else Anim(RingDot, OpacityProperty, null);
    }

    void SetNum(TextBlock tb, string num, string unit)
    {
        tb.Inlines.Clear();
        var n = new Run(num); n.SetResourceReference(TextElement.ForegroundProperty, "Text1"); n.SetResourceReference(TextElement.FontFamilyProperty, "FxMedium");
        tb.Inlines.Add(n);
        if (unit != null) tb.Inlines.Add(new Run(" " + unit));
    }

    void SetFg(Shp.Shape s, string key) => s.SetResourceReference(Shp.Shape.StrokeProperty, key);

    // ---------------- periodic UI ----------------
    void Tick()
    {
        E.PreviewOn = IsVisible && WindowState != WindowState.Minimized;
        UpdateTray();
        if (!E.PreviewOn && !demo) return;
        if (E.PvDirty)
            lock (E.PvLock) { bmp.WritePixels(new Int32Rect(0, 0, Engine.PW, Engine.PH), E.Preview, Engine.PW * 4, 0); E.PvDirty = false; }
        bool caps = E.HasCaps;
        PgCam.IsEnabled = PhoneFx.IsEnabled = Deck.IsEnabled = caps;
        PgCam.Opacity = PhoneFx.Opacity = Deck.Opacity = caps ? 1 : 0.45;

        SetLive(E.Connected && E.Fps > 0);
        if (isLive) { var el = DateTime.UtcNow - liveSince; BadgeTimer.Text = $"{(int)el.TotalHours:00}:{el.Minutes:00}:{el.Seconds:00}"; }

        var s = E.HasState ? E.State : default;
        string th = E.HasState ? Sx(s, "thermal") : null;
        int w = (int)(N(s, "w") ?? 0), h = (int)(N(s, "h") ?? 0), fps = (int)Math.Round(N(s, "fps") ?? 0);
        bool hasFmt = E.HasState && w > 0;
        PvFmt.Text = hasFmt ? $"{w}×{h}   {fps} fps" : "";

        StRing.SetResourceReference(Shp.Shape.StrokeProperty, E.Connected ? "Accent" : "Text3");
        StDot.SetResourceReference(Shp.Shape.FillProperty, E.Connected ? "Accent" : "Text3");
        StConn.Text = E.Connected ? $"Bağlı, iPhone ({(E.Wifi ? "Wi-Fi" : "USB")})" : Engine.Metin(E.Status);
        SetNum(StFmt, hasFmt ? $"{w}×{h}" : "-", null);
        SetNum(StFps, D(E.Fps, "0.0"), "fps");
        SetNum(StMbps, D(E.Mbps, "0.0"), "Mbps");

        (string txt, string key) = th switch
        {
            "nominal" => ("Isı normal", "Text2"),
            "fair" => ("Isı ılık", "Warn"),
            "serious" => ("Isı yüksek", "Warn"),
            "critical" => ("Isı kritik", "Danger"),
            _ => ("Isı -", "Text2"),
        };
        StTherm.Text = txt; StTherm.SetResourceReference(TextBlock.ForegroundProperty, key);
        bool warn = key != "Text2";
        StWarnIcon.Visibility = warn ? Visibility.Visible : Visibility.Collapsed;
        if (warn) SetFg(StWarnIcon, key);

        StVcam.Text = "Sanal kamera: " + (!E.ShmOpened ? "kamera açılınca bağlanır" : E.Written > 0 ? "görüntü yazılıyor" : "hazır");
        var err = E.LastError;
        StErr.Text = err ?? ""; StErrBox.Visibility = string.IsNullOrEmpty(err) ? Visibility.Collapsed : Visibility.Visible;

        bool hot = th == "serious" || th == "critical";
        WarnCard.Visibility = hot ? Visibility.Visible : Visibility.Collapsed;
        if (hot)
        {
            bool crit = th == "critical";
            WarnTitle.Text = crit ? "Telefon aşırı ısındı" : "Telefon ısındı";
            WarnText.Text = crit ? "Görüntü kalitesi düşebilir veya akış durabilir. Telefonu serinletin." : "Kalite düşebilir. Bit hızını düşürün veya telefonu serinletin.";
            WarnCard.SetResourceReference(Border.BorderBrushProperty, crit ? "Danger" : "Warn");
            SetFg(WarnIcon, crit ? "Danger" : "Warn");
        }
    }

    void PvClick(object sender, MouseButtonEventArgs e)
    {
        if (!focusOK) return;
        double cw = Pv.ActualWidth, ch = Pv.ActualHeight;
        double w = cw / ch > 16.0 / 9 ? ch * 16 / 9 : cw, h = w * 9 / 16;
        var p = e.GetPosition(Pv);
        double x = (p.X - (cw - w) / 2) / w, y = (p.Y - (ch - h) / 2) / h;
        if (x < 0 || x > 1 || y < 0 || y > 1) return;
        // tiklanan noktada 72 px kose cercevesi, 1,2 sn sonra silinir
        Canvas.SetLeft(FocusMark, p.X - 36); Canvas.SetTop(FocusMark, p.Y - 36);
        var a = new DoubleAnimationUsingKeyFrames();
        a.KeyFrames.Add(new DiscreteDoubleKeyFrame(1, TimeSpan.Zero));
        a.KeyFrames.Add(new DiscreteDoubleKeyFrame(1, TimeSpan.FromMilliseconds(1200)));
        a.KeyFrames.Add(new SplineDoubleKeyFrame(0, TimeSpan.FromMilliseconds(1440), Ease));
        FocusMark.BeginAnimation(OpacityProperty, a);
        if (E.Mirror) x = 1 - x;   // preview is flipped, the sensor is not
        E.Set("focus_point", new { x, y });
    }

    // ---------------- presets (mantik Oturum'da) ----------------
    void RefreshPresets(string select = null)
    {
        preUpd = true;
        CbPre.Items.Clear();
        foreach (var n in Oturum.Presets()) CbPre.Items.Add(n);
        if (select != null) CbPre.SelectedItem = select;
        preUpd = false;
    }

    void SavePreset() { if (K.SavePreset(TbName.Text)) RefreshPresets(Cfg.I.Preset); }

    void DeletePreset() { if (K.DeletePreset(TbName.Text)) { TbName.Text = ""; RefreshPresets(); } }

    void LoadPreset(string name) => _ = K.LoadPreset(name);

    // geri yukleme/set telefona gonderirken telefonun eski durumu arayuzu geri cekmesin
    void Touched(string k)
    {
        var now = DateTime.UtcNow;
        if (k == "codec") segTouched["codec"] = now;
        else if (k is "camera" or "format") { comboTouched = now; if (k == "camera") camTouched = now; }
    }
}
