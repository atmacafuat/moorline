using System.ComponentModel;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Threading;
using Microsoft.Win32;
using Dr = System.Drawing;
using Wf = System.Windows.Forms;

namespace Odak;

// Faz 5: sekmeler, Wi-Fi baglantisi, LUT, tepsi
public partial class MainWindow
{
    readonly List<(int w, int h, int fps)> fmtAll = new();
    string fmtCodec;
    Wf.NotifyIcon tray;
    bool exiting, trayTipShown, linkLoading;
    string trayText;
    EventWaitHandle showEv;
    DispatcherTimer linkTimer;

    // 3840x2160 yalniz HEVC ile sunulur
    void FillFormats()
    {
        string codec = (E.HasState ? Sx(E.State, "codec") : null) ?? "h264";
        fmtCodec = codec;
        bool was = upd; upd = true;
        CbFmt.Items.Clear();
        foreach (var (w, h, fps) in fmtAll.Where(x => x.w <= 1920 || codec == "hevc").OrderByDescending(x => x.w).ThenByDescending(x => x.fps))
            CbFmt.Items.Add(new Opt($"{w}×{h}{(w >= 3840 ? " (4K)" : "")}, {fps} fps", new Dictionary<string, int> { ["w"] = w, ["h"] = h, ["fps"] = fps }));
        if (E.HasState)
        {
            var s = E.State;
            int w = (int)(N(s, "w") ?? 0), h = (int)(N(s, "h") ?? 0), fps = (int)Math.Round(N(s, "fps") ?? 0);
            foreach (Opt o in CbFmt.Items) { var d = (Dictionary<string, int>)o.V; if (d["w"] == w && d["h"] == h && d["fps"] == fps) CbFmt.SelectedItem = o; }
        }
        upd = was;
    }

    void ShowWifiInfo()
    {
        var s = E.State;
        bool on = F(s, "wifi_enabled");
        string ip = Sx(s, "ip");
        WifiInfo.Text = on && !string.IsNullOrEmpty(ip) ? "Telefon yayında: " + ip : on ? "Telefon yayında" : "Telefonda Wi-Fi kapalı. Telefondan elle açılır.";
        BtnIpUse.Visibility = Cfg.I.Mode == "wifi" && !string.IsNullOrEmpty(ip) && ip != TbIp.Text.Trim() ? Visibility.Visible : Visibility.Collapsed;
    }

    public void SelectTab(int i)
    {
        (i == 1 ? TabImg : i == 2 ? TabLink : TabCam).IsChecked = true;
        ApplyTab();
    }

    void ApplyTab()
    {
        PgCam.Visibility = TabCam.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        Cfg.I.Tab = TabImg.IsChecked == true ? 1 : TabLink.IsChecked == true ? 2 : 0; Dirty();
        PgImg.Visibility = TabImg.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        PgLink.Visibility = TabLink.IsChecked == true ? Visibility.Visible : Visibility.Collapsed;
        SideScroll.ScrollToTop();
    }

    void WireExtras()
    {
        foreach (var t in new[] { TabCam, TabImg, TabLink }) t.Click += (_, _) => ApplyTab();

        Tgs["portrait_blur"] = TgBlur; Tgs["auto_frame"] = TgFrame; Tgs["wifi_enabled"] = TgWifi;
        foreach (var (k, tg) in Tgs) { var key = k; var t = tg; t.Click += (_, _) => { tgTouched[key] = DateTime.UtcNow; E.Set(key, t.IsChecked == true); }; }

        foreach (var (lab, val) in new[] { ("USB", "usb") })   // v1: Wi-Fi disabled
        {
            var rb = new RadioButton { Content = lab, GroupName = "link", Tag = val, Style = (Style)FindResource("SegItem") };
            rb.Click += (_, _) => { if (Cfg.I.Mode == val) return; if (demo) Cfg.I.Mode = val; else K.SetLink(val, null, null); SyncLinkUi(); };
            SegLink.Children.Add(rb);
        }
        linkTimer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(700) };
        linkTimer.Tick += (_, _) =>
        {
            linkTimer.Stop();
            K.SetLink(null, TbIp.Text.Trim(), TbCode.Text.Trim());
        };
        void Edited() { if (demo || linkLoading) return; linkTimer.Stop(); linkTimer.Start(); ShowWifiInfo(); }
        TbIp.TextChanged += (_, _) => Edited();
        TbCode.TextChanged += (_, _) => Edited();
        BtnIpUse.Click += (_, _) => { if (Sx(E.State, "ip") is { } ip) TbIp.Text = ip; };
        SyncLinkUi();

        BtnLut.Click += (_, _) =>
        {
            var dlg = new OpenFileDialog { Filter = "3D LUT (*.cube)|*.cube", Title = "LUT dosyası seç" };
            if (dlg.ShowDialog(this) == true) { Cfg.I.Lut = dlg.FileName; Cfg.I.Save(); ShowLut(); }
        };
        BtnLutClear.Click += (_, _) => { Cfg.I.Lut = ""; Cfg.I.Save(); ShowLut(); };
        BtnImgReset.Click += (_, _) => { Cfg.I.ResetImage(); Cfg.I.Save(); SyncImg(); };
        ShowLut();
    }

    void SyncLinkUi()
    {
        linkLoading = true;
        bool wifi = Engine.WifiEnabled && Cfg.I.Mode == "wifi";
        foreach (RadioButton rb in SegLink.Children) rb.IsChecked = (string)rb.Tag == Cfg.I.Mode;
        TbIp.Text = Cfg.I.Ip; TbCode.Text = Cfg.I.Code;
        linkLoading = false;
        WifiBody.Visibility = wifi ? Visibility.Visible : Visibility.Collapsed;
        LinkNote.Text = wifi
            ? "Telefonda Wi-Fi yayınını açın, ekrandaki IP adresini ve 6 haneli kodu bir kez girin. Görüntü şifresiz gider: yalnız ev ağında kullanın."
            : "iPhone USB kablosuyla bağlanır. En düşük gecikme için varsayılan yol.";
        ShowWifiInfo();
    }

    void ShowLut()
    {
        var l = Cfg.I.Lut;
        LutName.Text = l == "" ? "LUT yok" : System.IO.Path.GetFileName(l) + (demo || System.IO.File.Exists(l) ? "" : " (bulunamadı)");
        BtnLutClear.Visibility = l == "" ? Visibility.Collapsed : Visibility.Visible;
        C["img_lut"].Row.Opacity = l == "" ? 0.38 : 1;
        C["img_lut"].S.IsEnabled = l != "";
    }

    void SyncImg()
    {
        var g = Cfg.I;
        SetVal(C["img_sharp"], g.Sharp); SetVal(C["img_contrast"], g.Contrast); SetVal(C["img_bright"], g.Bright);
        SetVal(C["img_sat"], g.Sat); SetVal(C["img_warm"], g.Warm); SetVal(C["img_lut"], g.LutStrength);
        ShowLut();
    }

    // ---------------- kalici durum (settings.json) ----------------
    DispatcherTimer persistTimer;

    /// <summary>1 sn icinde tek yazim (zamanlayici sifirlanmaz: surekli degisen deger yazimi aclikta birakmaz).</summary>
    void Dirty()
    {
        if (demo) return;
        if (persistTimer == null) { persistTimer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) }; persistTimer.Tick += (_, _) => PersistNow(); }
        if (!persistTimer.IsEnabled) persistTimer.Start();
    }

    void PersistNow()
    {
        if (demo) return;
        persistTimer?.Stop();
        var g = Cfg.I;
        if (WindowState != WindowState.Minimized)
        {
            var r = RestoreBounds;
            if (!r.IsEmpty && r.Width > 0 && !double.IsNaN(r.Left)) { g.WinL = r.Left; g.WinT = r.Top; g.WinW = r.Width; g.WinH = r.Height; }
            g.WinMax = WindowState == WindowState.Maximized;
        }
        g.Ip = TbIp.Text.Trim(); g.Code = TbCode.Text.Trim();
        g.Save();
    }

    void RestoreWindow()
    {
        var g = Cfg.I;
        if (!(g.WinW >= 400 && g.WinH >= 300)) return;
        var wa = SystemParameters.WorkArea;
        Width = Math.Min(g.WinW, wa.Width); Height = Math.Min(g.WinH, wa.Height);
        double k = SystemParameters.PrimaryScreenWidth / Wf.Screen.PrimaryScreen.Bounds.Width;   // px -> DIP
        bool seen = false;
        foreach (var sc in Wf.Screen.AllScreens)
        {
            var b = sc.WorkingArea;
            var t = new Rect(g.WinL, g.WinT, Width, 40);   // baslik cubugu bir ekranda tutulabilir olmali
            t.Intersect(new Rect(b.Left * k, b.Top * k, b.Width * k, b.Height * k));
            if (!t.IsEmpty && t.Width >= 100 && t.Height >= 20) { seen = true; break; }
        }
        WindowStartupLocation = WindowStartupLocation.Manual;
        if (seen) { Left = g.WinL; Top = g.WinT; }
        else { Left = wa.Left + (wa.Width - Width) / 2; Top = wa.Top + (wa.Height - Height) / 2; }
        if (g.WinMax) { WindowState = WindowState.Maximized; SyncMax(); }
    }

    // ---------------- tepsi ----------------
    static Dr.Icon MakeIcon()
    {
        using var bm = new Dr.Bitmap(32, 32);
        using (var g = Dr.Graphics.FromImage(bm))
        {
            g.SmoothingMode = Dr.Drawing2D.SmoothingMode.AntiAlias;
            g.FillEllipse(new Dr.SolidBrush(Dr.Color.FromArgb(11, 10, 9)), 1, 1, 30, 30);
            g.DrawEllipse(new Dr.Pen(Dr.Color.FromArgb(0x3D, 0x39, 0x35), 1.2f), 1, 1, 30, 30);
            g.FillEllipse(new Dr.SolidBrush(Dr.Color.FromArgb(0x14, 0x21, 0x3B)), 8, 8, 16, 16);
            g.DrawEllipse(new Dr.Pen(Dr.Color.FromArgb(0xD2, 0xB2, 0x82), 2.4f), 8, 8, 16, 16);
            g.FillEllipse(new Dr.SolidBrush(Dr.Color.FromArgb(180, 0x5C, 0x83, 0xC4)), 12, 12, 4, 4);
        }
        return Dr.Icon.FromHandle(bm.GetHicon());
    }

    void InitTray()
    {
        if (demo) return;
        var menu = new Wf.ContextMenuStrip();
        menu.Items.Add("Göster", null, (_, _) => ShowFromTray());
        menu.Items.Add("Çıkış", null, (_, _) => { exiting = true; Close(); });
        tray = new Wf.NotifyIcon { Icon = System.Drawing.Icon.ExtractAssociatedIcon(Environment.ProcessPath) ?? MakeIcon(), Text = "Odak", ContextMenuStrip = menu, Visible = true };
        tray.MouseClick += (_, e) => { if (e.Button == Wf.MouseButtons.Left) ShowFromTray(); };
        Application.Current.SessionEnding += (_, _) => { exiting = true; PersistNow(); };
        if (startTray) { ShowInTaskbar = false; WindowState = WindowState.Minimized; Loaded += (_, _) => Hide(); }
        showEv = new EventWaitHandle(false, EventResetMode.AutoReset, Program.ShowEvent);   // ikinci ornek bunu tetikler
        ThreadPool.RegisterWaitForSingleObject(showEv, (_, _) => Dispatcher.BeginInvoke(ShowFromTray), null, -1, false);
    }

    void ShowFromTray()
    {
        ShowInTaskbar = true; Show();
        if (WindowState == WindowState.Minimized) WindowState = Cfg.I.WinMax ? WindowState.Maximized : WindowState.Normal;
        Activate();
    }

    void UpdateTray()
    {
        if (tray == null) return;
        var t = "Odak: " + (E.Connected ? $"bağlı, {E.Fps:0} fps" : Engine.Metin(E.Status));
        if (t.Length > 63) t = t[..63];
        if (t != trayText) { trayText = t; tray.Text = t; }
    }

    protected override void OnClosing(CancelEventArgs e)
    {
        PersistNow();
        if (!exiting && tray != null)
        {
            e.Cancel = true;
            Hide();
            if (!trayTipShown) { trayTipShown = true; tray.ShowBalloonTip(2500, "Odak", "Tepside çalışıyor, sanal kamera açık.", Wf.ToolTipIcon.Info); }
            return;
        }
        base.OnClosing(e);
    }
}
