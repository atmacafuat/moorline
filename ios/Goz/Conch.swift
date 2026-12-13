import SwiftUI

// Ses yayını (kod adı Conch) kabuğu ve hareket dili (PC helm/ses.js + ses.css ile aynı): kabuk çizimi 24'lük ızgarada, öz (13.42, 13.96).
// bagliyor → kabuktan dışa üç halka; bagli → yeşil öz; bağlıdan düşünce halka bir kez kabuğa toplanır.
// Dalga: uzantının yazdığı gerçek seviye (0..1); 0 iken düz çizgi ve kare çizilmez. Reduce Motion'da döngü, toplanma ve dalga hareketi yok.

struct ConchKabuk: Shape {
    static let oz = CGPoint(x: 13.42, y: 13.96)

    func path(in r: CGRect) -> Path {
        var p = Path()
        p.move(to: CGPoint(x: 14.79, y: 13.96))
        p.addCurve(to: CGPoint(x: 13.42, y: 12.59), control1: CGPoint(x: 14.79, y: 13.20), control2: CGPoint(x: 14.18, y: 12.59))
        p.addCurve(to: CGPoint(x: 12.05, y: 13.96), control1: CGPoint(x: 12.66, y: 12.59), control2: CGPoint(x: 12.05, y: 13.20))
        p.addCurve(to: CGPoint(x: 14.33, y: 16.24), control1: CGPoint(x: 12.05, y: 15.22), control2: CGPoint(x: 13.07, y: 16.24))
        p.addCurve(to: CGPoint(x: 16.61, y: 13.96), control1: CGPoint(x: 15.59, y: 16.24), control2: CGPoint(x: 16.61, y: 15.22))
        p.addCurve(to: CGPoint(x: 12.85, y: 10.20), control1: CGPoint(x: 16.61, y: 11.88), control2: CGPoint(x: 14.93, y: 10.20))
        p.addCurve(to: CGPoint(x: 9.09, y: 13.96), control1: CGPoint(x: 10.77, y: 10.20), control2: CGPoint(x: 9.09, y: 11.88))
        p.addCurve(to: CGPoint(x: 15.24, y: 19.87), control1: CGPoint(x: 9.22, y: 17.26), control2: CGPoint(x: 11.94, y: 19.87))
        p.addCurve(to: CGPoint(x: 21.40, y: 13.96), control1: CGPoint(x: 18.55, y: 19.87), control2: CGPoint(x: 21.27, y: 17.26))
        p.addCurve(to: CGPoint(x: 13.94, y: 4.21), control1: CGPoint(x: 21.41, y: 9.39), control2: CGPoint(x: 18.35, y: 5.39))
        p.addCurve(to: CGPoint(x: 2.60, y: 8.92), control1: CGPoint(x: 9.53, y: 3.03), control2: CGPoint(x: 4.88, y: 4.96))
        p.addLine(to: CGPoint(x: 8.08, y: 11.19))
        return p.applying(Self.olcek(r))
    }

    // 24'lük ızgarayı r'nin ortasına sığdırır
    static func olcek(_ r: CGRect) -> CGAffineTransform {
        let s: CGFloat = min(r.width, r.height) / 24
        return CGAffineTransform(translationX: r.midX - 12 * s, y: r.midY - 12 * s).scaledBy(x: s, y: s)
    }
}

enum ConchHal: Equatable {
    case kapali, bagliyor, bagli
}

// Koyu karo içinde kabuk; halkalar karoya kırpılır (PC'deki kabuk sahnesinin küçüğü).
struct ConchSahne: View {
    let hal: ConchHal
    var boy: CGFloat = 64
    @Environment(\.accessibilityReduceMotion) private var az
    @State private var topla = 0

    var body: some View {
        let kabukBoy: CGFloat = boy * 0.72
        let birim: CGFloat = kabukBoy / 24
        let oz: CGPoint = CGPoint(x: boy / 2 + (ConchKabuk.oz.x - 12) * birim, y: boy / 2 + (ConchKabuk.oz.y - 12) * birim)
        let halkaR: CGFloat = 8 * birim
        let bagli: Bool = hal == .bagli
        let sekil = RoundedRectangle(cornerRadius: boy * 0.26, style: .continuous)

        ZStack {
            sekil.fill(T.kart)
            if hal == .bagliyor {
                if az {
                    ConchHalka(r: halkaR * 1.35, kalinlik: 1).opacity(0.45).position(oz)
                } else {
                    ConchHalkalar(r: halkaR).position(oz)
                }
            }
            ConchHalka(r: halkaR, kalinlik: 2)
                .keyframeAnimator(initialValue: ConchToplama(), trigger: topla) { icerik, v in
                    icerik.scaleEffect(v.olcek).opacity(v.opak)
                } keyframes: { _ in
                    KeyframeTrack(\.olcek) {
                        MoveKeyframe(1.75)
                        CubicKeyframe(0.7, duration: 0.34)
                    }
                    KeyframeTrack(\.opak) {
                        MoveKeyframe(1)
                        LinearKeyframe(0.8, duration: 0.24)
                        LinearKeyframe(0, duration: 0.1)
                    }
                }
                .position(oz)
            ConchKabuk()
                .stroke(T.kartYazi, style: StrokeStyle(lineWidth: max(1.5, birim * 1.65), lineCap: .round, lineJoin: .round))
                .frame(width: kabukBoy, height: kabukBoy)
                .opacity(hal == .kapali ? 0.4 : 1)
            Circle()
                .fill(T.yesil)
                .frame(width: birim * 2.2, height: birim * 2.2)
                .scaleEffect(bagli ? 1 : 0.4)
                .opacity(bagli ? 1 : 0)
                .position(oz)
        }
        .frame(width: boy, height: boy)
        .clipShape(sekil)
        .animation(az ? nil : H.yay, value: hal)
        .onChange(of: hal) { eski, yeni in
            if eski == .bagli && yeni != .bagli && !az { topla += 1 }
        }
        .accessibilityHidden(true)
    }
}

private struct ConchToplama {
    var olcek: CGFloat = 1
    var opak: Double = 0
}

private struct ConchHalka: View {
    let r: CGFloat
    let kalinlik: CGFloat

    var body: some View {
        Circle()
            .stroke(T.kartYazi, lineWidth: kalinlik)
            .frame(width: r * 2, height: r * 2)
    }
}

// Üç halka, 1,8 sn döngü, 0,6 sn arayla; yalnız bağlanırken görünümde (bağlanınca kalkar, kare çizimi durur).
private struct ConchHalkalar: View {
    let r: CGFloat
    private static let devir: Double = 1.8

    var body: some View {
        TimelineView(.animation) { zaman in
            let t: Double = zaman.date.timeIntervalSinceReferenceDate
            ZStack {
                ForEach(0..<3, id: \.self) { i in
                    let faz: Double = (t + Double(i) * Self.devir / 3).truncatingRemainder(dividingBy: Self.devir) / Self.devir
                    let cik: Double = 1 - pow(1 - faz, 3)
                    let opak: Double = faz < 0.15 ? faz / 0.15 * 0.7 : 0.7 * (1 - cik)
                    ConchHalka(r: r, kalinlik: 1)
                        .scaleEffect(0.9 + 1.0 * cik)
                        .opacity(opak)
                }
            }
        }
    }
}

// Seviye dalgası: genlik seviyeyle yumuşak değişir (0,25 sn), faz zamanla akar; seviye 0 ya da Reduce Motion'da zaman durur.
struct ConchDalga: View {
    let seviye: Double
    @Environment(\.accessibilityReduceMotion) private var az

    var body: some View {
        let durgun: Bool = seviye <= 0 || az
        TimelineView(.animation(minimumInterval: 1.0 / 30, paused: durgun)) { zaman in
            let faz: CGFloat = durgun ? 0 : CGFloat(zaman.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1000))
            ConchDalgaSekli(genlik: CGFloat(seviye), faz: faz * 5)
                .stroke(T.murekkep.opacity(seviye > 0 ? 0.85 : 0.25), style: StrokeStyle(lineWidth: 1.5, lineCap: .round, lineJoin: .round))
                .animation(.easeOut(duration: 0.25), value: seviye)
        }
        .accessibilityHidden(true)
    }
}

private struct ConchDalgaSekli: Shape {
    var genlik: CGFloat
    var faz: CGFloat

    var animatableData: CGFloat {
        get { genlik }
        set { genlik = newValue }
    }

    func path(in r: CGRect) -> Path {
        var p = Path()
        let orta: CGFloat = r.midY
        let A: CGFloat = genlik * r.height * 0.46
        let adim: CGFloat = 2
        var x: CGFloat = 0
        while x <= r.width {
            let u: CGFloat = r.width > 0 ? x / r.width : 0
            let zarf: CGFloat = pow(max(0, sin(.pi * u)), 1.6)
            let d1: CGFloat = 0.62 * sin(u * 19 + faz)
            let d2: CGFloat = 0.38 * sin(u * 41 - faz * 1.7)
            let nokta = CGPoint(x: r.minX + x, y: orta + A * zarf * (d1 + d2))
            if x == 0 { p.move(to: nokta) } else { p.addLine(to: nokta) }
            x += adim
        }
        return p
    }
}
