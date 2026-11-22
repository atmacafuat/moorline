using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Shapes;

namespace Flux;

/// <summary>cubic-bezier(0.32, 0.72, 0, 1) - tasarimdaki yay benzeri yavaslama.</summary>
public sealed class BezierEase : EasingFunctionBase
{
    const double X1 = .32, Y1 = .72, X2 = 0, Y2 = 1;
    protected override double EaseInCore(double t)
    {
        double lo = 0, hi = 1, s = t;
        for (int i = 0; i < 24; i++)
        {
            s = (lo + hi) / 2;
            double x = 3 * (1 - s) * (1 - s) * s * X1 + 3 * (1 - s) * s * s * X2 + s * s * s;
            if (x < t) lo = s; else hi = s;
        }
        return 3 * (1 - s) * (1 - s) * s * Y1 + 3 * (1 - s) * s * s * Y2 + s * s * s;
    }
    protected override Freezable CreateInstanceCore() => new BezierEase();
}

public static class Ui
{
    public static readonly BezierEase Ease = new();
    static readonly BrushConverter bc = new();
    public static SolidColorBrush B(string hex) { var b = (SolidColorBrush)bc.ConvertFromString(hex); b.Freeze(); return b; }
    public static readonly SolidColorBrush White = B("#FFFFFF"), Dim = B("#8CFFFFFF");

    public static void Anim(IAnimatable t, DependencyProperty p, double to, int ms = 520)
        => t.BeginAnimation(p, new DoubleAnimation(to, TimeSpan.FromMilliseconds(ms)) { EasingFunction = Ease });

    public static void Fade(UIElement e, bool show, int ms = 380)
    {
        Anim(e, UIElement.OpacityProperty, show ? 1 : 0, ms);
        e.IsHitTestVisible = show;
    }

    public static Path P(string d, Brush stroke, double sw, Brush fill = null) => new()
    {
        Data = Geometry.Parse(d), Stroke = stroke, StrokeThickness = sw, Fill = fill,
        StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round, StrokeLineJoin = PenLineJoin.Round,
    };

    public static Path R(double x, double y, double w, double h, double r, Brush stroke, double sw, Brush fill = null) => new()
    {
        Data = new RectangleGeometry(new Rect(x, y, w, h), r, r), Stroke = stroke, StrokeThickness = sw, Fill = fill,
    };

    public static Path Dot(double cx, double cy, double r, Brush fill) => new() { Data = new EllipseGeometry(new Point(cx, cy), r, r), Fill = fill };

    /// <summary>viewBox'i vw x vh olan simge, w x h piksel.</summary>
    public static FrameworkElement Icon(double w, double h, double vw, double vh, params UIElement[] kids)
    {
        var c = new Canvas { Width = vw, Height = vh };
        foreach (var k in kids) c.Children.Add(k);
        return new Viewbox { Width = w, Height = h, Child = c, IsHitTestVisible = false };
    }

    // 64'luk viewBox simgeleri (tasarimla ayni)
    public static FrameworkElement Plug(Brush b, double size) => Icon(size, size, 64, 64, P("M24 8v14M40 8v14M18 22h28v10a14 14 0 0 1-28 0zM32 46v10", b, 5));
    public static FrameworkElement Wifi(Brush b, double size) => Icon(size, size, 64, 64, P("M8 26a34 34 0 0 1 48 0M16 35a22 22 0 0 1 32 0M24 44a11 11 0 0 1 16 0", b, 5), Dot(32, 52, 4, b));
}

/// <summary>Ince segmentli denetim: secili pil iki oge arasinda kayar.</summary>
public sealed class SegBar : Border
{
    readonly Grid g = new();
    readonly Border pill = new() { CornerRadius = new CornerRadius(7), HorizontalAlignment = HorizontalAlignment.Left, Background = Ui.B("#21FFFFFF"), BorderBrush = Ui.B("#40FFFFFF"), BorderThickness = new Thickness(0, .5, 0, 0), IsHitTestVisible = false };
    readonly TranslateTransform tt = new();
    readonly int n; int sel;
    public event Action<int> Picked;

    public SegBar(double itemH, params FrameworkElement[] items)
    {
        n = items.Length;
        CornerRadius = new CornerRadius(9); Padding = new Thickness(3); Background = Ui.B("#0DFFFFFF"); Child = g;
        pill.RenderTransform = tt;
        for (int i = 0; i < n; i++) g.ColumnDefinitions.Add(new ColumnDefinition());
        Grid.SetColumnSpan(pill, n); g.Children.Add(pill);
        for (int i = 0; i < n; i++)
        {
            int k = i;
            items[i].HorizontalAlignment = HorizontalAlignment.Center; items[i].VerticalAlignment = VerticalAlignment.Center;
            var cell = new Border { Height = itemH, Background = Brushes.Transparent, Cursor = Cursors.Hand, Child = items[i] };
            cell.MouseLeftButtonUp += (_, _) => { if (k == sel) return; Set(k); Picked?.Invoke(k); };
            Grid.SetColumn(cell, i); g.Children.Add(cell);
        }
        g.SizeChanged += (_, _) => { pill.Width = g.ActualWidth / n; tt.BeginAnimation(TranslateTransform.XProperty, null); tt.X = sel * pill.Width; };
    }

    public void Set(int i)
    {
        sel = i;
        if (pill.Width > 0) Ui.Anim(tt, TranslateTransform.XProperty, i * pill.Width, 420);
    }
}

/// <summary>Ince cubuklu kaydirici; surukleme sirasinda Moved, birakinca Committed.</summary>
public sealed class ThinSlider : Grid
{
    readonly Border fill = new() { Height = 3, CornerRadius = new CornerRadius(1.5), Background = Ui.White, HorizontalAlignment = HorizontalAlignment.Left };
    readonly Ellipse thumb = new() { Width = 16, Height = 16, Fill = Ui.White, HorizontalAlignment = HorizontalAlignment.Left, Effect = new System.Windows.Media.Effects.DropShadowEffect { BlurRadius = 4, ShadowDepth = 1, Opacity = .5 } };
    readonly int min, max, step; int val; bool drag;
    public event Action<int> Moved, Committed;
    public int Value { get => val; set { val = Math.Clamp(value, min, max); Layout(); } }

    public ThinSlider(int min, int max, int step)
    {
        this.min = min; this.max = max; this.step = step; Height = 24; Background = Brushes.Transparent; Cursor = Cursors.Hand;
        Children.Add(new Border { Height = 3, CornerRadius = new CornerRadius(1.5), Background = Ui.B("#1FFFFFFF") });
        Children.Add(fill); Children.Add(thumb);
        SizeChanged += (_, _) => Layout();
        MouseLeftButtonDown += (_, e) => { drag = true; CaptureMouse(); Pick(e); };
        MouseMove += (_, e) => { if (drag) Pick(e); };
        MouseLeftButtonUp += (_, _) => { if (!drag) return; drag = false; ReleaseMouseCapture(); Committed?.Invoke(val); };
    }

    void Pick(MouseEventArgs e)
    {
        double w = Math.Max(1, ActualWidth - 16), x = Math.Clamp(e.GetPosition(this).X - 8, 0, w);
        val = Math.Clamp((int)Math.Round((min + x / w * (max - min)) / step) * step, min, max);
        Layout(); Moved?.Invoke(val);
    }

    void Layout()
    {
        double w = Math.Max(0, ActualWidth - 16), x = w * (val - min) / (max - min);
        thumb.Margin = new Thickness(x, 0, 0, 0); fill.Width = x + 8;
    }
}

/// <summary>Kucuk anahtar: 36x20, 14 px dugme.</summary>
public sealed class Sw : Border
{
    readonly Ellipse knob = new() { Width = 14, Height = 14, HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(3, 0, 0, 0), RenderTransform = new TranslateTransform(), Fill = new SolidColorBrush(Colors.White) };
    readonly SolidColorBrush bg = new(Color.FromArgb(0x2E, 255, 255, 255));
    bool on;
    public event Action<bool> Toggled;
    public bool On { get => on; set { on = value; Show(); } }

    public Sw()
    {
        Width = 36; Height = 20; CornerRadius = new CornerRadius(10); Background = bg; Child = knob; Cursor = Cursors.Hand;
        MouseLeftButtonUp += (_, _) => { on = !on; Show(); Toggled?.Invoke(on); };
    }

    void Show()
    {
        var d = TimeSpan.FromMilliseconds(300);
        bg.BeginAnimation(SolidColorBrush.ColorProperty, new ColorAnimation(on ? Colors.White : Color.FromArgb(0x2E, 255, 255, 255), d));
        ((SolidColorBrush)knob.Fill).BeginAnimation(SolidColorBrush.ColorProperty, new ColorAnimation(on ? Color.FromRgb(0x16, 0x16, 0x19) : Colors.White, d));
        Ui.Anim((TranslateTransform)knob.RenderTransform, TranslateTransform.XProperty, on ? 16 : 0, 320);
    }
}
