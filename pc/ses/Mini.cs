using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Runtime.InteropServices;
using System.Windows.Forms;

namespace Ses;

/// <summary>
/// Mini oynatıcı: sürekli DEĞİL. Yalnız medya tuşu / Conch kısayolu basılınca imlecin ekranında sağ altta ~2,6 sn belirir
/// (kapak, başlık, eylem simgesi ya da seviye çubuğu), sonra gizlenir. Odak almaz (WS_EX_NOACTIVATE, ShowWithoutActivation),
/// tıklamayı altına geçirir (katmanlı + WS_EX_TRANSPARENT, HTTRANSPARENT), görev çubuğunda/Alt+Tab'da yok (WS_EX_TOOLWINDOW).
/// Gizliyken de tutamacı vardır: Kisayol'un WM_HOTKEY'leri buraya gelir.
/// </summary>
sealed class Mini : Form
{
    public sealed record Icerik(string Baslik, string Alt, byte[] Kapak, string Glif, float Seviye = -1);

    public const string OYNAT = "", DURAKLAT = "", SONRAKI = "", ONCEKI = "", SES = "", SUS = "", NOTA = "";
    static readonly Color ZEMIN = Color.FromArgb(34, 36, 40), YAZI = Color.FromArgb(242, 243, 245), IKINCIL = Color.FromArgb(150, 153, 160),
        KUTU = Color.FromArgb(52, 55, 61), KIR = Color.FromArgb(240, 85, 58);
    const int GEN = 340, YUK = 84;

    Icerik ic;
    Image kapak;
    readonly System.Windows.Forms.Timer sure = new() { Interval = 2600 };

    [DllImport("dwmapi")] static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int n);

    public Mini()
    {
        FormBorderStyle = FormBorderStyle.None; ShowInTaskbar = false; StartPosition = FormStartPosition.Manual;
        TopMost = true; DoubleBuffered = true; BackColor = ZEMIN; Opacity = .97;   // Opacity < 1 → WinForms katmanlı pencere kurar
        sure.Tick += (_, _) => { sure.Stop(); Hide(); };
    }

    protected override bool ShowWithoutActivation => true;

    protected override CreateParams CreateParams
    {
        get { var c = base.CreateParams; c.ExStyle |= 0x08000000 | 0x80 | 0x8 | 0x20; return c; }   // NOACTIVATE TOOLWINDOW TOPMOST TRANSPARENT
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        int yuvarla = 2; DwmSetWindowAttribute(Handle, 33, ref yuvarla, 4);   // Windows 11 köşe; 10'da etkisiz
    }

    protected override void WndProc(ref Message m)
    {
        if (m.Msg == 0x312) { Kisayol.Bas((int)m.WParam); return; }   // WM_HOTKEY
        if (m.Msg == 0x84) { m.Result = -1; return; }                  // WM_NCHITTEST → HTTRANSPARENT
        if (m.Msg == 0x21) { m.Result = 3; return; }                   // WM_MOUSEACTIVATE → MA_NOACTIVATE
        base.WndProc(ref m);
    }

    public void Goster(Icerik yeni)
    {
        if (!ReferenceEquals(ic?.Kapak, yeni.Kapak)) { kapak?.Dispose(); kapak = Resim(yeni.Kapak); }
        ic = yeni;
        float s = DeviceDpi / 96f;
        var ek = Screen.FromPoint(Cursor.Position).WorkingArea;
        int g = (int)(GEN * s), y = (int)(YUK * s), k = (int)(20 * s);
        Bounds = new Rectangle(ek.Right - g - k, ek.Bottom - y - k, g, y);
        Invalidate();
        if (!Visible) Show();
        sure.Stop(); sure.Start();
    }

    protected override void OnPaint(PaintEventArgs e) { if (ic != null) Ciz(e.Graphics, ClientSize, ic, kapak, DeviceDpi / 96f); }

    static Image Resim(byte[] b)
    {
        if (b == null || b.Length == 0) return null;
        try { return Image.FromStream(new MemoryStream(b)); } catch { return null; }
    }

    static string simge;
    static Font Simge(float pt)
    {
        simge ??= new InstalledFontCollection().Families.Any(f => f.Name == "Segoe Fluent Icons") ? "Segoe Fluent Icons" : "Segoe MDL2 Assets";
        return new Font(simge, pt, GraphicsUnit.Pixel);
    }

    static GraphicsPath Yuvarlak(RectangleF r, float y)
    {
        var p = new GraphicsPath(); float d = y * 2;
        p.AddArc(r.X, r.Y, d, d, 180, 90); p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90); p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        p.CloseFigure(); return p;
    }

    public static void Ciz(Graphics g, Size boy, Icerik ic, Image kapak, float s)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias; g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        g.InterpolationMode = InterpolationMode.HighQualityBicubic;
        g.Clear(ZEMIN);
        float p = 12 * s, kb = boy.Height - 2 * p;
        var kr = new RectangleF(p, p, kb, kb);
        using (var yol = Yuvarlak(kr, 10 * s))
        {
            if (kapak != null) { g.SetClip(yol); g.DrawImage(kapak, kr); g.ResetClip(); }
            else
            {
                using var b = new SolidBrush(KUTU); g.FillPath(b, yol);
                using var f = Simge(kb * .42f); using var yb = new SolidBrush(IKINCIL);
                g.DrawString(NOTA, f, yb, kr, new StringFormat { Alignment = StringAlignment.Center, LineAlignment = StringAlignment.Center });
            }
        }
        float gb = 40 * s, x = kr.Right + 12 * s, gx = boy.Width - p - gb, w = gx - x - 8 * s;
        // eylem simgesi (sağda, yuvarlak)
        var gr = new RectangleF(gx, (boy.Height - gb) / 2, gb, gb);
        using (var b = new SolidBrush(KUTU)) g.FillEllipse(b, gr);
        using (var f = Simge(17 * s)) using (var b = new SolidBrush(ic.Glif == SUS ? KIR : YAZI))
            g.DrawString(ic.Glif, f, b, gr, new StringFormat { Alignment = StringAlignment.Center, LineAlignment = StringAlignment.Center });
        // metin
        var tf = TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine | TextFormatFlags.NoPadding;
        using var f1 = new Font("Segoe UI Semibold", 14.5f * s, GraphicsUnit.Pixel);
        using var f2 = new Font("Segoe UI", 12.5f * s, GraphicsUnit.Pixel);
        bool cubuk = ic.Seviye >= 0;
        float y1 = cubuk ? p + 2 * s : boy.Height / 2f - 20 * s;
        TextRenderer.DrawText(g, ic.Baslik ?? "", f1, new Rectangle((int)x, (int)y1, (int)w, (int)(20 * s)), YAZI, tf);
        TextRenderer.DrawText(g, ic.Alt ?? "", f2, new Rectangle((int)x, (int)(y1 + 21 * s), (int)w, (int)(18 * s)), IKINCIL, tf);
        if (cubuk)
        {
            float cy = boy.Height - p - 6 * s, ch = 4 * s;
            using var b0 = new SolidBrush(KUTU); using var b1 = new SolidBrush(ic.Glif == SUS ? IKINCIL : YAZI);
            using (var t = Yuvarlak(new RectangleF(x, cy, w, ch), ch / 2)) g.FillPath(b0, t);
            float dw = Math.Max(ch, w * Math.Clamp(ic.Seviye, 0, 1));
            using (var t = Yuvarlak(new RectangleF(x, cy, dw, ch), ch / 2)) g.FillPath(b1, t);
        }
    }

    /// <summary>Deneme: pencere açmadan çizimi PNG'ye yazar.</summary>
    public static void Png(string yol, Icerik ic, float s = 1.25f)
    {
        using var bmp = new Bitmap((int)(GEN * s), (int)(YUK * s));
        using var g = Graphics.FromImage(bmp);
        using var k = Resim(ic.Kapak);
        Ciz(g, bmp.Size, ic, k, s);
        bmp.Save(yol, System.Drawing.Imaging.ImageFormat.Png);
    }
}
