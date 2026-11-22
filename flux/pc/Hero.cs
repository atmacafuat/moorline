using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Shapes;
using static Flux.Ui;

namespace Flux;

/// <summary>Dizustu + iPhone cizimi (tasarim SVG'siyle ayni koordinatlar) ve "flux" seridi.</summary>
public sealed class Hero : Canvas
{
    static readonly LinearGradientBrush Rib = MakeRib();
    static LinearGradientBrush MakeRib()
    {
        var g = new LinearGradientBrush(new GradientStopCollection { new(Color.FromRgb(0xff, 0xe9, 0xc7), 0), new(Color.FromRgb(0xcf, 0xe0, 0xff), .5), new(Color.FromRgb(0xe6, 0xdc, 0xff), 1) }, new Point(0, 0), new Point(1, 0));
        g.Freeze(); return g;
    }

    /// <summary>Periyodik ikinci derece dalga: SVG 'q ... t ...' dizisinin acik hali (WPF'te 't' yok, kontrol noktasi yansitilir).</summary>
    static string Wave(double y, double a, bool rev = false)
    {
        var sb = new StringBuilder(FormattableString.Invariant($"M{(rev ? 1688 : -844)} {y}"));
        for (int i = 0; i < 12; i++) sb.Append(Seg(i, a, rev));
        return sb.ToString();
    }

    static string Seg(int i, double a, bool rev)
    {
        bool up = i % 2 == 0;
        return FormattableString.Invariant($" q {(rev ? -1 : 1) * (up ? 106 : 105)} {(up ? -a : a)} {(rev ? -211 : 211)} 0");
    }

    static readonly Geometry Top = Geometry.Parse(Wave(200, 46)), Bot = Geometry.Parse(Wave(236, 34)), W2 = Geometry.Parse(Wave(232, 34)), W3 = Geometry.Parse(Wave(244, 24)),
        Band = Geometry.Parse(Wave(200, 46) + " L1688 236" + string.Concat(Enumerable.Range(0, 12).Select(i => FormattableString.Invariant($" q {(i % 2 == 0 ? -106 : -105)} {(i % 2 == 0 ? 34 : -34)} -211 0"))) + " Z");

    static Path Line(Geometry g, double sw, double op) => new() { Data = g, Stroke = Rib, StrokeThickness = sw, Opacity = op };

    /// <summary>Ekran dikdortgenine kirpilmis serit; ty: dikey kayma, fillOp: bant dolgusu.</summary>
    static Canvas Ribbon(Rect screen, double rad, double ty, double fillOp)
    {
        var host = new Canvas { Clip = new RectangleGeometry(screen, rad, rad), Width = 400, Height = 230, IsHitTestVisible = false };
        bool still = !SystemParameters.ClientAreaAnimation;   // hareketi azalt
        Canvas Drift(double secs, bool reverse, params UIElement[] kids)
        {
            var c = new Canvas(); var t = new TranslateTransform(); c.RenderTransform = t;
            foreach (var k in kids) c.Children.Add(k);
            if (!still)
            {
                var a = new DoubleAnimation(reverse ? 422 : 0, reverse ? 0 : 422, TimeSpan.FromSeconds(secs)) { RepeatBehavior = RepeatBehavior.Forever };
                Timeline.SetDesiredFrameRate(a, 30);
                t.BeginAnimation(TranslateTransform.XProperty, a);
            }
            return c;
        }
        var scaled = new Canvas { RenderTransform = new TransformGroup { Children = { new ScaleTransform(.5, .5), new TranslateTransform(0, ty) } } };
        scaled.Children.Add(Drift(31, true, Line(W2, 2, .55)));
        scaled.Children.Add(Drift(44, false, Line(W3, 1.6, .4)));
        scaled.Children.Add(Drift(22, false, new Path { Data = Band, Fill = Rib, Opacity = fillOp }, Line(Top, 2.6, 1), Line(Bot, 1.6, .6)));
        host.Children.Add(scaled);
        return host;
    }

    readonly TranslateTransform lapT = new(), telT = new();
    readonly RotateTransform telR = new(0, 337, 134);
    readonly Canvas lit, dark;   // telefon: yanik / bekleyen detaylar
    readonly Path telFrame, cable;
    readonly SolidColorBrush screenBr = new(Color.FromRgb(0x08, 0x08, 0x0a));
    int pos = 2; bool portrait, connected;

    public Hero()
    {
        Width = 400; Height = 230;
        var stroke = B("#3b3b42");
        var lap = new Canvas { RenderTransform = lapT };
        lap.Children.Add(R(40, 40, 210, 132, 9, stroke, 1, B("#0b0b0d")));
        lap.Children.Add(R(46, 46, 198, 120, 4, null, 0, B("#101116")));
        lap.Children.Add(Ribbon(new Rect(46, 46, 198, 120), 4, 20, .18));
        lap.Children.Add(P("M18 176 H272 L264 188 H26 Z", null, 0, B("#2a2a30")));
        lap.Children.Add(R(128, 176, 34, 3, 1.5, null, 0, B("#1c1c21")));
        Children.Add(lap);

        cable = P("M288 148 C 270 160, 290 190, 268 183", B("#66FFFFFF"), 1.5);
        cable.StrokeDashArray = new DoubleCollection { 2, 2.667 };
        Children.Add(cable);

        var tel = new Canvas { RenderTransform = new TransformGroup { Children = { telR, telT } } };
        telFrame = R(288, 110, 98, 48, 10, new SolidColorBrush(Color.FromRgb(0x3b, 0x3b, 0x42)), 1, B("#0b0b0d"));
        tel.Children.Add(telFrame);
        tel.Children.Add(R(292, 114, 90, 40, 7, null, 0, screenBr));
        lit = new Canvas { Opacity = 0 };
        lit.Children.Add(Ribbon(new Rect(292, 114, 90, 40), 7, 25, .2));
        lit.Children.Add(P("M318 125v11l3-3 2 4.4 1.8-.8-2-4.3h4z", B("#111111"), .8, White));
        tel.Children.Add(lit);
        dark = new Canvas();
        dark.Children.Add(P("M318 162 L332 158 H344 L358 162", B("#2a2a30"), 3));
        tel.Children.Add(dark);
        Children.Add(tel);
    }

    /// <summary>true: iPhone yanik (serit, imlec), false: bekliyor (koyu ekran, kesikli kablo).</summary>
    public void SetConnected(bool c)
    {
        connected = c;
        var d = TimeSpan.FromMilliseconds(450);
        Anim(lit, OpacityProperty, c ? 1 : 0, 450);
        Anim(dark, OpacityProperty, c ? 0 : 1, 450);
        UpdateCable();
        ((SolidColorBrush)telFrame.Stroke).BeginAnimation(SolidColorBrush.ColorProperty, new ColorAnimation(c ? Color.FromArgb(0x8C, 255, 255, 255) : Color.FromRgb(0x3b, 0x3b, 0x42), d));
        screenBr.BeginAnimation(SolidColorBrush.ColorProperty, new ColorAnimation(c ? Color.FromRgb(0x10, 0x11, 0x16) : Color.FromRgb(0x08, 0x08, 0x0a), d));
    }

    void UpdateCable() => Anim(cable, OpacityProperty, !connected && pos == 2 && !portrait ? 1 : 0, 450);

    /// <summary>p: 0 sol, 1 ust, 2 sag; port: iPhone 90 derece doner.</summary>
    public void SetLayout(int p, bool port)
    {
        pos = p; portrait = port;
        double[] lx = { 70, 35, 0 }, ly = { 0, 40, 0 }, tx = { -280, -157, 0 }, ty = { 0, -100, 0 };
        Anim(lapT, TranslateTransform.XProperty, lx[p], 560); Anim(lapT, TranslateTransform.YProperty, ly[p], 560);
        Anim(telT, TranslateTransform.XProperty, tx[p], 560); Anim(telT, TranslateTransform.YProperty, ty[p], 560);
        Anim(telR, RotateTransform.AngleProperty, port ? 90 : 0, 560);
        UpdateCable();
    }
}
