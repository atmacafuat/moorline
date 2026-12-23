using Dr = System.Drawing;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using Wf = System.Windows.Forms;
using static Flux.Ui;

namespace Flux;

public partial class MainWindow : Window
{
    [DllImport("dwmapi")] static extern int DwmSetWindowAttribute(IntPtr h, int attr, ref int v, int size);
    [DllImport("dwmapi")] static extern int DwmExtendFrameIntoClientArea(IntPtr h, ref Mar m);
    [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int attr, out RC r, int size);
    [StructLayout(LayoutKind.Sequential)] struct Mar { public int l, r, t, b; }
    [StructLayout(LayoutKind.Sequential)] struct RC { public int l, t, r, b; }

    readonly Link link = new();
    readonly Wf.NotifyIcon tray;
    readonly Wf.ToolStripMenuItem toggleItem;
    readonly DispatcherTimer timer = new() { Interval = TimeSpan.FromMilliseconds(500) };
    readonly bool startTray;
    readonly Hero hero = new();
    readonly bool demo, demoConnected;
    readonly string shot;
    bool quit, sheetOpen;
    string lastState = "";

    SegBar sPos, sYon, sRes, sLink;
    ThinSlider slRate;
    TextBlock resVal, rateVal;

    public MainWindow(bool startTray, string[] args)
    {
        this.startTray = startTray;
        demoConnected = args.Contains("--demo-connected");
        bool demoSet = args.Contains("--demo-settings");
        demo = demoConnected || demoSet || args.Contains("--demo-waiting");
        int si = Array.IndexOf(args, "--shot"); shot = si >= 0 && si + 1 < args.Length ? args[si + 1] : null;
        InitializeComponent();
        var c = Cfg.I;
        if (!double.IsNaN(c.WinL) && !demo) { WindowStartupLocation = WindowStartupLocation.Manual; Left = c.WinL; Top = c.WinT; }

        var ic = B("#BFFFFFFF");
        GearBtn.Content = Icon(16, 16, 16, 16, P("M2 4h12M2 8h12M2 12h12", ic, 1.2),
            Knob(5, 4), Knob(11, 8), Knob(7, 12));
        CloseBtn.Content = Icon(10, 10, 10, 10, P("M1 1l8 8M9 1l-8 8", ic, 1));
        SheetClose.Content = Icon(10, 10, 10, 10, P("M2 2l6 6M8 2l-6 6", White, 1.4));
        WifiIcon.Content = Wifi(B("#B8FFFFFF"), 16);
        HeroHost.Child = hero;
        BuildRows();
        CodeIn.TextChanged += (_, _) => CodeHint.Visibility = CodeIn.Text.Length == 0 ? Visibility.Visible : Visibility.Collapsed;
        PreviewKeyDown += (_, e) => { if (e.Key == Key.Escape && sheetOpen) SetSheet(false); };
        Sync(); hero.SetConnected(false);

        var menu = new Wf.ContextMenuStrip();
        menu.Items.Add("Göster", null, (_, _) => ShowFromTray());
        toggleItem = new Wf.ToolStripMenuItem("Bağlan", null, (_, _) => Toggle());
        menu.Items.Add(toggleItem);
        menu.Items.Add(new Wf.ToolStripSeparator());
        menu.Items.Add("Çık", null, (_, _) => { quit = true; Close(); });
        tray = new Wf.NotifyIcon { Icon = MakeIcon(), Text = "Flux", ContextMenuStrip = menu, Visible = !demo };
        tray.MouseClick += (_, e) => { if (e.Button == Wf.MouseButtons.Left) ShowFromTray(); };

        if (!demo) { link.Start(); if (c.AutoConnect) link.Connect(); }
        timer.Tick += (_, _) => Refresh(); timer.Start();
        Session.SettingsChanged += () => Dispatcher.BeginInvoke(Sync);
        AppDomain.CurrentDomain.ProcessExit += (_, _) => link.Shutdown();
        if (startTray) { ShowInTaskbar = false; WindowState = WindowState.Minimized; Loaded += (_, _) => Hide(); }
        if (demo) Loaded += (_, _) => Demo(demoSet);
    }

    static UIElement Knob(double x, double y) => new System.Windows.Shapes.Path { Data = new EllipseGeometry(new Point(x, y), 1.6, 1.6), Fill = B("#161619"), Stroke = B("#BFFFFFFF"), StrokeThickness = 1.2 };

    // ---------- ayar satirlari ----------
    static TextBlock Lbl(string t) => new() { Text = t, FontSize = 12, Foreground = B("#99FFFFFF") };
    static TextBlock Val() => new() { FontSize = 12, Foreground = B("#D9FFFFFF"), Typography = { NumeralAlignment = FontNumeralAlignment.Tabular } };
    static Grid Head(TextBlock l, TextBlock v)
    {
        var g = new Grid(); g.Children.Add(l); v.HorizontalAlignment = HorizontalAlignment.Right; v.VerticalAlignment = VerticalAlignment.Bottom; g.Children.Add(v);
        return g;
    }
    static StackPanel Col(double gap, params UIElement[] k)
    {
        var s = new StackPanel { Margin = new Thickness(0, 0, 0, 18) };
        for (int i = 0; i < k.Length; i++) { if (k[i] is FrameworkElement f && i > 0) f.Margin = new Thickness(0, gap, 0, 0); s.Children.Add(k[i]); }
        return s;
    }
    static TextBlock Aa(double size) => new() { Text = "Aa", FontSize = size, FontWeight = FontWeights.SemiBold, Foreground = White };

    void BuildRows()
    {
        var w = White; var d = Dim;
        sPos = new SegBar(40,
            Icon(34, 18, 34, 18, R(1, 6, 10, 6, 1.5, w, 1.2), R(13, 2, 20, 13, 2, d, 1.2)),
            Icon(34, 22, 34, 22, R(12, 1, 10, 6, 1.5, w, 1.2), R(7, 9, 20, 12, 2, d, 1.2)),
            Icon(34, 18, 34, 18, R(1, 2, 20, 13, 2, d, 1.2), R(23, 6, 10, 6, 1.5, w, 1.2)));
        sPos.Picked += i => { Cfg.I.Pos = i; Changed(); };
        Rows.Children.Add(Col(8, Lbl("Konum"), sPos));

        sYon = new SegBar(30, Icon(20, 14, 20, 14, R(1, 2, 18, 10, 2.5, w, 1.2)), Icon(14, 20, 14, 20, R(2, 1, 10, 18, 2.5, w, 1.2))) { Width = 120, HorizontalAlignment = HorizontalAlignment.Right };
        sYon.Picked += i => { Cfg.I.Rot = i; Changed(); };
        var yonRow = new Grid { Margin = new Thickness(0, 0, 0, 18) };
        var yl = Lbl("Yön"); yl.VerticalAlignment = VerticalAlignment.Center;
        yonRow.Children.Add(yl); yonRow.Children.Add(sYon);
        Rows.Children.Add(yonRow);

        resVal = Val();
        sRes = new SegBar(40, Aa(11), Aa(14), Aa(18));
        sRes.Picked += i => { Cfg.I.ResIndex = i; Changed(); };
        Rows.Children.Add(Col(8, Head(Lbl("Çözünürlük"), resVal), sRes));

        sLink = new SegBar(36, Plug(w, 16), Wifi(w, 16));
        sLink.Picked += i =>
        {
            Cfg.I.Mode = i == 1 ? "wifi" : "usb"; Cfg.I.Save(); Sync();
            if (link.Enabled) link.Cur?.Close();   // yeni moda gec
        };
        // v1: Wi-Fi disabled, see docs/SECURITY-DECISIONS.md #7 (sLink not shown)

        rateVal = Val();
        slRate = new ThinSlider(10, 150, 5);
        slRate.Moved += v => rateVal.Text = v + " Mbps";
        slRate.Committed += v => { Cfg.I.SetMbps(v); Changed(); };
        Rows.Children.Add(Col(6, Head(Lbl("Bit hızı"), rateVal), slRate));
    }

    /// <summary>Yerel degisiklik: kaydet, arayuzu esitle, canli oturuma uygula.</summary>
    void Changed() { Cfg.I.Save(); Sync(); link.Cur?.Apply(); }

    /// <summary>Cfg'den arayuze (telefon da ayar degistirebilir).</summary>
    void Sync()
    {
        var c = Cfg.I;
        sPos.Set(c.Pos); sYon.Set(c.Rot); sRes.Set(c.ResIndex); sLink.Set(c.Mode == "wifi" ? 1 : 0);
        slRate.Value = c.Mbps; rateVal.Text = c.Mbps + " Mbps";
        var (rw, rh) = c.Size(c.NW, c.NH); resVal.Text = $"{rw} × {rh}";
        hero.SetLayout(c.Pos, c.Rot == 1);
    }

    // ---------- ayarlar sayfasi ----------
    void SetSheet(bool open)
    {
        sheetOpen = open;
        if (open) Sheet.Visibility = Visibility.Visible;
        Main.IsHitTestVisible = !open;
        Anim(SheetT, TranslateTransform.YProperty, open ? 0 : 520);
        Anim(MainS, ScaleTransform.ScaleXProperty, open ? .64 : 1); Anim(MainS, ScaleTransform.ScaleYProperty, open ? .64 : 1);
        Anim(MainT, TranslateTransform.YProperty, open ? -205 : 0); Anim(Bottom, OpacityProperty, open ? 0 : 1, 300); Anim(InfoRow, OpacityProperty, open ? 0 : 1, 300);
        if (!open)
        {
            var t = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(560) };
            t.Tick += (_, _) => { t.Stop(); if (!sheetOpen) Sheet.Visibility = Visibility.Collapsed; };
            t.Start();
        }
    }

    void Gear_Click(object s, RoutedEventArgs e) => SetSheet(!sheetOpen);

    // ---------- pencere ----------
    static Dr.Icon MakeIcon()
    {
        using var bmp = new Dr.Bitmap(32, 32);
        using (var g = Dr.Graphics.FromImage(bmp))
        {
            g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
            using var br = new System.Drawing.Drawing2D.LinearGradientBrush(new Dr.Rectangle(0, 0, 32, 32), Dr.Color.FromArgb(255, 233, 199), Dr.Color.FromArgb(207, 224, 255), 45f);
            g.FillEllipse(br, 2, 2, 28, 28);
            using var pen = new Dr.Pen(Dr.Color.FromArgb(22, 22, 25), 3f);
            g.DrawBezier(pen, 8, 16, 12, 6, 20, 6, 24, 16); g.DrawBezier(pen, 8, 16, 12, 26, 20, 26, 24, 16);
        }
        return Dr.Icon.FromHandle(bmp.GetHicon());
    }

    protected override void OnSourceInitialized(EventArgs e)
    {
        base.OnSourceInitialized(e);
        var h = new WindowInteropHelper(this).Handle;
        // Mica + koyu mod + yuvarlak kose; WPF arka plani saydam, cerceve istemciye uzatilir (WindowChrome GlassFrameThickness=-1).
        int dark = 1, mica = 2, round = 2;
        DwmSetWindowAttribute(h, 20, ref dark, 4);     // DWMWA_USE_IMMERSIVE_DARK_MODE
        DwmSetWindowAttribute(h, 38, ref mica, 4);     // DWMWA_SYSTEMBACKDROP_TYPE: 2 = Mica
        DwmSetWindowAttribute(h, 33, ref round, 4);    // DWMWA_WINDOW_CORNER_PREFERENCE
        var m = new Mar { l = -1, r = -1, t = -1, b = -1 };
        DwmExtendFrameIntoClientArea(h, ref m);
        HwndSource.FromHwnd(h).CompositionTarget.BackgroundColor = System.Windows.Media.Colors.Transparent;
    }

    void ShowFromTray() { Show(); ShowInTaskbar = true; WindowState = WindowState.Normal; Activate(); }
    void Close_Click(object s, RoutedEventArgs e) { Hide(); }   // tepsiye

    protected override void OnClosing(System.ComponentModel.CancelEventArgs e)
    {
        if (!demo) { Cfg.I.WinL = Left; Cfg.I.WinT = Top; Cfg.I.Save(); }
        if (!quit && !demo) { e.Cancel = true; Hide(); return; }
        tray.Visible = false;
        link.Shutdown();
        base.OnClosing(e);
    }

    void Toggle() { if (link.Enabled) link.Disconnect(); else link.Connect(); }
    void Ayir_Click(object s, RoutedEventArgs e) => link.Ayir();
    void Pill_Click(object s, MouseButtonEventArgs e) { if (!link.Enabled && !demo) link.Connect(); }

    // ---------- Wi-Fi kod / IP ----------
    void WifiLink_Click(object s, RoutedEventArgs e)
    {
        Fade(WifiLink, false, 250); Fade(WifiEntry, true, 250);
        CodeIn.Text = ""; CodeIn.Focus();
    }

    void CodeIn_KeyDown(object s, KeyEventArgs e)
    {
        if (e.Key == Key.Enter) WifiGo_Click(null, null);
        else if (e.Key == Key.Escape) { Fade(WifiEntry, false, 250); Fade(WifiLink, true, 250); e.Handled = true; }
    }

    void WifiGo_Click(object s, RoutedEventArgs e)
    {
        var t = CodeIn.Text.Trim();
        if (t.Contains('.'))
        {
            if (!System.Net.IPAddress.TryParse(t, out var ip) || ip.AddressFamily != System.Net.Sockets.AddressFamily.InterNetwork) { CodeIn.SelectAll(); return; }
            Cfg.I.Ip = t;
        }
        else if (t.Length > 0)
        {
            if (t.Length != 6 || !t.All(char.IsAsciiDigit)) { CodeIn.SelectAll(); return; }   // kod 6 hane
            Cfg.I.Code = t;
        }
        Cfg.I.Mode = "wifi"; Cfg.I.Save(); Sync();
        Fade(WifiEntry, false, 250); Fade(WifiLink, true, 250);
        link.Cur?.Close(); link.Connect();
    }

    // ---------- durum ----------
    void Refresh()
    {
        var ses = link.Cur; bool live = demoConnected || (ses?.Live == true && link.Enabled);
        string st = Link.Metin(link.Status), mode = Cfg.I.Mode;
        string key = live ? "live" : !link.Enabled && !demo ? "off" : "wait-" + mode;
        if (key != lastState)
        {
            lastState = key;
            hero.SetConnected(live);
            Fade(Pill, !live, 380); Fade(LiveBox, live, 380); Fade(AyirBtn, live, 380);
            if (!live)
            {
                PillText.Text = key == "off" ? "Bağlan" : mode == "wifi" ? "Wi-Fi'da aranıyor" : "iPhone'u tak";
                PillIcon.Content = mode == "wifi" && key != "off" ? Wifi(White, 16) : Plug(White, 16);
                Pill.Cursor = key == "off" ? Cursors.Hand : Cursors.Arrow;
            }
            Fade(WifiBox, !live, 380);
        }
        if (live)
        {
            PhoneText.Text = demoConnected && ses == null ? "iPhone 12" : ses.Phone;
            MsText.Text = demoConnected && ses == null ? "8 ms" : ses.Acked > 0 ? ses.LatMs.ToString("0") + " ms" : "";
        }
        // VDD yoksa mevcut monitor oldugu gibi yakalanir: konum/yon/cozunurluk uygulanamaz
        bool fixedMon = live && ses?.Tgt is { Vdd: false };
        foreach (var r in new UIElement[] { sPos, sYon, sRes }) { r.IsEnabled = !fixedMon; r.Opacity = fixedMon ? .35 : 1; }
        if (fixedMon) resVal.Text = ses.ResText;
        bool bad = !live && (link.Olum != null || st == "Ayrıldı" || st.StartsWith("Kod yanlış")) || !live && link.Enabled && (st.Contains("hata") || st.Contains("yanlış") || st.Contains("koptu") || st.Contains("açık değil") || st.Contains("yok") || st.Contains("bulunamadı") || st.Contains("ulaşılamıyor"));
        ErrText.Text = bad && !demo ? st : "";
        toggleItem.Text = link.Enabled ? "Bağlantıyı kes" : "Bağlan";
        tray.Text = "Flux · " + (live ? "bağlı" : link.Enabled ? "bekliyor" : "kapalı");
    }

    // ---------- demo / ekran goruntusu ----------
    async void Demo(bool settings)
    {
        Topmost = true; Refresh();
        await Task.Delay(700);
        if (settings) SetSheet(true);
        if (shot == null) return;
        await Task.Delay(1500);
        var h = new WindowInteropHelper(this).Handle;
        DwmGetWindowAttribute(h, 9, out var r, 16);   // DWMWA_EXTENDED_FRAME_BOUNDS (fiziksel piksel)
        using var bmp = new Dr.Bitmap(r.r - r.l, r.b - r.t);
        using (var g = Dr.Graphics.FromImage(bmp)) g.CopyFromScreen(r.l, r.t, 0, 0, bmp.Size);
        bmp.Save(shot, Dr.Imaging.ImageFormat.Png);
        quit = true; Close();
    }
}
