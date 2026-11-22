using System.Globalization;
using System.Windows;
using System.Windows.Media;

namespace Odak;

/// <summary>Cetvel olcegi: 0..1 arasi konumlar, etiket (null = etiketsiz buyuk centik), kucuk centik sayisi.</summary>
public sealed record RulerSpec(double[] Pos, string[] Lab, int Minor = 28);

/// <summary>Slider sablonlarinin okudugu eklenti ozellikleri.</summary>
public static class Ruler
{
    public static readonly DependencyProperty SpecProperty = DependencyProperty.RegisterAttached("Spec", typeof(RulerSpec), typeof(Ruler), new PropertyMetadata(null));
    public static readonly DependencyProperty AutoProperty = DependencyProperty.RegisterAttached("Auto", typeof(bool), typeof(Ruler), new PropertyMetadata(false));
    public static readonly DependencyProperty StripProperty = DependencyProperty.RegisterAttached("Strip", typeof(Brush), typeof(Ruler), new PropertyMetadata(null));
    public static void SetSpec(DependencyObject o, RulerSpec v) => o.SetValue(SpecProperty, v);
    public static RulerSpec GetSpec(DependencyObject o) => (RulerSpec)o.GetValue(SpecProperty);
    public static void SetAuto(DependencyObject o, bool v) => o.SetValue(AutoProperty, v);
    public static bool GetAuto(DependencyObject o) => (bool)o.GetValue(AutoProperty);
    public static void SetStrip(DependencyObject o, Brush v) => o.SetValue(StripProperty, v);
    public static Brush GetStrip(DependencyObject o) => (Brush)o.GetValue(StripProperty);
}

/// <summary>Sabit cetvel: taban cizgisi, kucuk/buyuk centikler ve kazinmis rakamlar. Iginenin altindaki sabit katman.</summary>
public sealed class RulerScale : FrameworkElement
{
    public const double Base = 14, Inset = 4.5;

    static FrameworkPropertyMetadata R => new(null, FrameworkPropertyMetadataOptions.AffectsRender);
    public static readonly DependencyProperty SpecProperty = DependencyProperty.Register(nameof(Spec), typeof(RulerSpec), typeof(RulerScale), R);
    public static readonly DependencyProperty MinorBrushProperty = DependencyProperty.Register(nameof(MinorBrush), typeof(Brush), typeof(RulerScale), R);
    public static readonly DependencyProperty MajorBrushProperty = DependencyProperty.Register(nameof(MajorBrush), typeof(Brush), typeof(RulerScale), R);
    public static readonly DependencyProperty LabelBrushProperty = DependencyProperty.Register(nameof(LabelBrush), typeof(Brush), typeof(RulerScale), R);
    public static readonly DependencyProperty LabelFontProperty = DependencyProperty.Register(nameof(LabelFont), typeof(FontFamily), typeof(RulerScale), R);
    public RulerSpec Spec { get => (RulerSpec)GetValue(SpecProperty); set => SetValue(SpecProperty, value); }
    public Brush MinorBrush { get => (Brush)GetValue(MinorBrushProperty); set => SetValue(MinorBrushProperty, value); }
    public Brush MajorBrush { get => (Brush)GetValue(MajorBrushProperty); set => SetValue(MajorBrushProperty, value); }
    public Brush LabelBrush { get => (Brush)GetValue(LabelBrushProperty); set => SetValue(LabelBrushProperty, value); }
    public FontFamily LabelFont { get => (FontFamily)GetValue(LabelFontProperty); set => SetValue(LabelFontProperty, value); }

    protected override void OnRender(DrawingContext dc)
    {
        var s = Spec;
        double ppd = VisualTreeHelper.GetDpi(this).PixelsPerDip, w = ActualWidth;
        double Sn(double v) => Math.Round(v * ppd) / ppd;
        double px = 1 / ppd;
        dc.DrawRectangle(Brushes.Transparent, null, new Rect(0, 0, w, ActualHeight));   // hit-test degil, yalniz cizim sinirlari
        dc.DrawRectangle(MinorBrush, null, new Rect(-Inset, Sn(Base), w + 2 * Inset, px));
        if (s == null) return;
        for (int i = 0; i <= s.Minor; i++) dc.DrawRectangle(MinorBrush, null, new Rect(Sn(w * i / s.Minor), Sn(Base), px, 5));
        var tf = new Typeface(LabelFont ?? new FontFamily("Segoe UI"), FontStyles.Normal, FontWeights.Normal, FontStretches.Normal);
        for (int i = 0; i < s.Pos.Length; i++)
        {
            double x = w * s.Pos[i];
            dc.DrawRectangle(MajorBrush, null, new Rect(Sn(x), Sn(Base), px, 10));
            if (string.IsNullOrEmpty(s.Lab[i])) continue;
            var ft = new FormattedText(s.Lab[i], CultureInfo.InvariantCulture, FlowDirection.LeftToRight, tf, 11, LabelBrush, ppd);
            dc.DrawText(ft, new Point(Sn(x - ft.Width / 2), Base + 14));
        }
    }
}

/// <summary>Zoom kadrani: tirtikli tekerlek ve altindan kayan log olcek. Ortadaki sabit igne sablonda.</summary>
public sealed class DialScale : FrameworkElement
{
    public const double K = 190, WheelH = 32;   // log birimi basina piksel

    static FrameworkPropertyMetadata R => new(null, FrameworkPropertyMetadataOptions.AffectsRender);
    public static readonly DependencyProperty ValueProperty = DependencyProperty.Register(nameof(Value), typeof(double), typeof(DialScale), new FrameworkPropertyMetadata(1.0, FrameworkPropertyMetadataOptions.AffectsRender));
    public static readonly DependencyProperty MinimumProperty = DependencyProperty.Register(nameof(Minimum), typeof(double), typeof(DialScale), new FrameworkPropertyMetadata(1.0, FrameworkPropertyMetadataOptions.AffectsRender));
    public static readonly DependencyProperty MaximumProperty = DependencyProperty.Register(nameof(Maximum), typeof(double), typeof(DialScale), new FrameworkPropertyMetadata(5.0, FrameworkPropertyMetadataOptions.AffectsRender));
    public static readonly DependencyProperty FillBrushProperty = DependencyProperty.Register(nameof(FillBrush), typeof(Brush), typeof(DialScale), R);
    public static readonly DependencyProperty NotchBrushProperty = DependencyProperty.Register(nameof(NotchBrush), typeof(Brush), typeof(DialScale), R);
    public static readonly DependencyProperty EdgeBrushProperty = DependencyProperty.Register(nameof(EdgeBrush), typeof(Brush), typeof(DialScale), R);
    public static readonly DependencyProperty LabelBrushProperty = DependencyProperty.Register(nameof(LabelBrush), typeof(Brush), typeof(DialScale), R);
    public static readonly DependencyProperty CurrentBrushProperty = DependencyProperty.Register(nameof(CurrentBrush), typeof(Brush), typeof(DialScale), R);
    public static readonly DependencyProperty LabelFontProperty = DependencyProperty.Register(nameof(LabelFont), typeof(FontFamily), typeof(DialScale), R);
    public double Value { get => (double)GetValue(ValueProperty); set => SetValue(ValueProperty, value); }
    public double Minimum { get => (double)GetValue(MinimumProperty); set => SetValue(MinimumProperty, value); }
    public double Maximum { get => (double)GetValue(MaximumProperty); set => SetValue(MaximumProperty, value); }
    public Brush FillBrush { get => (Brush)GetValue(FillBrushProperty); set => SetValue(FillBrushProperty, value); }
    public Brush NotchBrush { get => (Brush)GetValue(NotchBrushProperty); set => SetValue(NotchBrushProperty, value); }
    public Brush EdgeBrush { get => (Brush)GetValue(EdgeBrushProperty); set => SetValue(EdgeBrushProperty, value); }
    public Brush LabelBrush { get => (Brush)GetValue(LabelBrushProperty); set => SetValue(LabelBrushProperty, value); }
    public Brush CurrentBrush { get => (Brush)GetValue(CurrentBrushProperty); set => SetValue(CurrentBrushProperty, value); }
    public FontFamily LabelFont { get => (FontFamily)GetValue(LabelFontProperty); set => SetValue(LabelFontProperty, value); }

    public static string Fmt(double v) => v.ToString("0.0", CultureInfo.InvariantCulture).Replace('.', ',') + "×";

    protected override void OnRender(DrawingContext dc)
    {
        double ppd = VisualTreeHelper.GetDpi(this).PixelsPerDip, w = ActualWidth, c = w / 2, px = 1 / ppd;
        double v = Math.Max(Value, 1e-6);
        double Sn(double x) => Math.Round(x * ppd) / ppd;
        var wheel = new Rect(0, 0, w, WheelH);
        dc.DrawRoundedRectangle(FillBrush, null, wheel, 5, 5);
        dc.PushClip(new RectangleGeometry(wheel, 5, 5));
        double phase = ((c - K * Math.Log(v)) % 4 + 4) % 4;
        for (double x = phase; x < w; x += 4) dc.DrawRectangle(NotchBrush, null, new Rect(Sn(x), 0, px, WheelH));
        dc.Pop();
        dc.DrawRoundedRectangle(null, new Pen(EdgeBrush, 1), new Rect(0.5, 0.5, w - 1, WheelH - 1), 5, 5);

        var tf = new Typeface(LabelFont ?? new FontFamily("Segoe UI"), FontStyles.Normal, FontWeights.Normal, FontStretches.Normal);
        FormattedText T(string s, Brush b) => new(s, CultureInfo.InvariantCulture, FlowDirection.LeftToRight, tf, 11, b, ppd);
        foreach (var n in new[] { 0.5, 1, 2, 3, 5, 8, 10 })
        {
            if (n < Minimum - 1e-6 || n > Maximum + 1e-6) continue;
            double x = c + K * (Math.Log(n) - Math.Log(v));
            if (Math.Abs(x - c) < 26 || x < 8 || x > w - 8) continue;
            var ft = T((n < 1 ? "0,5" : n.ToString("0", CultureInfo.InvariantCulture)) + "×", LabelBrush);
            dc.DrawText(ft, new Point(Sn(x - ft.Width / 2), WheelH + 6));
        }
        var cur = T(Fmt(v), CurrentBrush);
        dc.DrawText(cur, new Point(Sn(c - cur.Width / 2), WheelH + 6));
    }
}
