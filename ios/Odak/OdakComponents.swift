import SwiftUI
import UIKit

// MARK: Şekiller

/// Üçte bir kuralı.
struct OdakIzgara: Shape {
    func path(in rect: CGRect) -> Path {
        var p = Path()
        for i in 1...2 {
            let f = CGFloat(i) / 3
            let x = rect.minX + rect.width * f
            let y = rect.minY + rect.height * f
            p.move(to: CGPoint(x: x, y: rect.minY))
            p.addLine(to: CGPoint(x: x, y: rect.maxY))
            p.move(to: CGPoint(x: rect.minX, y: y))
            p.addLine(to: CGPoint(x: rect.maxX, y: y))
        }
        return p
    }
}

/// Yatay tek çizgi (bağlantı çizimi).
struct OdakCizgi: Shape {
    func path(in rect: CGRect) -> Path {
        var p = Path()
        p.move(to: CGPoint(x: rect.minX, y: rect.midY))
        p.addLine(to: CGPoint(x: rect.maxX, y: rect.midY))
        return p
    }
}

// MARK: Düğmeler (cam yalnız burada)

/// İkinci ekran'daki kapat düğmesiyle aynı: cam daire, xmark. Yalnız kapağı kapatır.
struct OdakKapatDugmesi: View {
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "xmark").font(.body.weight(.semibold))
        }
        .buttonStyle(.glass)
        .buttonBorderShape(.circle)
        .controlSize(.large)
        .accessibilityLabel("Kapat")
    }
}

/// Vizör denetimi: 44 pt cam daire. Açıkken beyaz cam + koyu simge; ana eylem (Karart) kırmızı cam.
struct OdakCamDugme: View {
    let icon: String
    var active = false
    var vurgu = false
    let label: String
    let action: () -> Void

    private var cam: Glass {
        if vurgu { return Glass.regular.tint(OdakTema.accent).interactive() }
        if active { return Glass.regular.tint(Color.white.opacity(0.9)).interactive() }
        return Glass.regular.interactive()
    }

    var body: some View {
        Button(action: action) {
            Image(systemName: icon)
                .font(.system(size: 17, weight: .semibold))
                .foregroundStyle(active && !vurgu ? Color.black : Color.white)
                .frame(width: 44, height: 44)
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .glassEffect(cam, in: .circle)
        .accessibilityLabel(L(label))
        .accessibilityAddTraits(active ? AccessibilityTraits.isSelected : AccessibilityTraits())
    }
}

/// Bağlan ekranındaki seçim kapsülü (Wi-Fi, Kadraj). Açıkken beyaz cam.
struct OdakSecimDugmesi: View {
    let icon: String
    let title: String
    var on = false
    let action: () -> Void

    private var cam: Glass {
        on ? Glass.regular.tint(Color.white.opacity(0.9)).interactive() : Glass.regular.interactive()
    }

    var body: some View {
        Button(action: action) {
            Label(L(title), systemImage: icon)
                .font(F.bolum)
                .foregroundStyle(on ? Color.black : OdakTema.text1)
                .padding(.horizontal, 22)
                .frame(minHeight: 50)
                .contentShape(Capsule())
        }
        .buttonStyle(.plain)
        .glassEffect(cam, in: .capsule)
        .accessibilityAddTraits(on ? AccessibilityTraits.isSelected : AccessibilityTraits())
    }
}

/// "0,5" ve "1×": seçili olan açık zeminli.
struct OdakLensSecici: View {
    let cam: OdakCamState
    let pick: (Bool) -> Void   // true: 1×, false: 0,5

    private func cell(_ text: String, selected: Bool, isOne: Bool, label: String) -> some View {
        Button(action: { pick(isOne) }) {
            Text(text)
                .font(F.mono(12, .footnote, orta: true))
                .foregroundStyle(selected ? OdakTema.text1 : OdakTema.text2)
                .frame(width: 38, height: 38)
                .background(Circle().fill(Color.white.opacity(selected ? 0.18 : 0)))
                .frame(width: 44, height: 44)   // görünür 38, dokunma 44
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(L(label))
        .accessibilityAddTraits(selected ? AccessibilityTraits.isSelected : AccessibilityTraits())
    }

    var body: some View {
        HStack(spacing: 0) {
            cell("0,5", selected: cam.isUltra, isOne: false, label: "Ultra geniş lens")
            cell(cam.isUltra ? "1×" : OdakBicim.zoom(cam.zoom), selected: !cam.isUltra, isOne: true, label: "Geniş lens")
        }
        .padding(3)
        .glassEffect(.regular.interactive(), in: .capsule)
    }
}

// MARK: Durum

/// Vizördeki küçük durum kapsülü: canlıda kırmızı nokta + süre + biçim + hız + ısı (rakamlar sabit genişlik).
struct OdakDurumKapsulu: View {
    let link: OdakConnState
    let cam: OdakCamState
    let start: Date?

    private var sicak: Bool { cam.thermal.rawValue >= OdakThermal.serious.rawValue }

    private var a11y: String {
        switch link {
        case .streaming:
            return L("Yayında") + ", \(cam.wifi ? "Wi-Fi, " : "")\(cam.h)p \(cam.fps) " + L("kare") + ", \(OdakBicim.mbps(cam.bitrate)) " + L("megabit") + ", \(OdakBicim.thermalWord(cam.thermal))"
        case .pcConnected: return L("PC bağlı")
        case .waiting: return L("Önizleme")
        }
    }

    var body: some View {
        HStack(spacing: 8) {
            if link == .streaming {
                Circle().fill(OdakTema.accent).frame(width: 8, height: 8)
                TimelineView(.periodic(from: Date(), by: 1)) { ctx in
                    Text(odakFmtHMS(Int(ctx.date.timeIntervalSince(start ?? ctx.date))))
                }
                Rectangle().fill(OdakTema.text3).frame(width: 0.5, height: 14)
                Text(verbatim: "\(cam.h)p\(cam.fps)")
                Text(OdakBicim.mbps(cam.bitrate) + " Mbps").foregroundStyle(OdakTema.text2)
                if cam.wifi {
                    Image(systemName: "wifi").foregroundStyle(OdakTema.text2)
                }
                Image(systemName: sicak ? "thermometer.high" : "thermometer.medium")
                    .foregroundStyle(odakThermalColor(cam.thermal))
            } else {
                Circle().fill(OdakTema.text3).frame(width: 8, height: 8)
                Text(link == .pcConnected ? L("PC bağlı") : L("Önizleme"))
            }
        }
        .font(F.mono(12, .footnote, orta: true))
        .foregroundStyle(OdakTema.text1)
        .lineLimit(1)
        .padding(.horizontal, 14)
        .frame(height: 36)
        .glassEffect(.regular, in: .capsule)
        .dynamicTypeSize(...DynamicTypeSize.xLarge)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(a11y)
    }
}

/// Tek satır uyarı kapsülü; varsa tek eylem (kırmızı).
struct OdakUyari: View {
    let icon: String
    let text: String
    var eylem: String? = nil
    var yap: () -> Void = {}

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: icon).foregroundStyle(OdakTema.warn)
            Text(L(text)).foregroundStyle(OdakTema.text1).lineLimit(1)
            if let e = eylem {
                Button(L(e), action: yap)
                    .buttonStyle(.glassProminent)
                    .tint(OdakTema.accent)
                    .controlSize(.small)
            }
        }
        .font(F.altKalin)
        .padding(.leading, 14)
        .padding(.trailing, eylem == nil ? 14 : 6)
        .frame(minHeight: 40)
        .glassEffect(.regular, in: .capsule)
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    }
}

// MARK: Vizör parçaları

struct OdakIsareti: View {
    let locked: Bool
    @State private var shown = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 6)
                .strokeBorder(Color.white, lineWidth: 1)
                .frame(width: 64, height: 64)
            if locked {
                Text("AE/AF kilitli")
                    .font(F.geist(11, .semibold, .caption))
                    .foregroundStyle(Color.black)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 3)
                    .background(Capsule().fill(Color.white))
                    .fixedSize()
                    .offset(y: -52)
            }
        }
        .scaleEffect((shown || reduceMotion) ? 1 : 1.15)
        .onAppear { withAnimation(OdakTema.ease(0.24)) { shown = true } }
        .allowsHitTesting(false)
    }
}

/// Eğim ±1° içindeyse beyaz ve düz; dışındaysa yarı saydam ve eğik.
struct OdakTeraziCizgisi: View {
    let angle: Double   // yakalama açısı (RotationCoordinator): 0/90/180/270
    let front: Bool
    @StateObject private var mon = OdakLevelMonitor()

    /// Görüntünün ufka göre eğimi (radyan, + = cihaz saat yönünde dönmüş).
    /// Görüntünün "yukarısı" cihaz ekseninde: arka kamera açı kadar, ön kamera (ters monte) 180 - açı.
    private var tilt: Double {
        let g = mon.g
        if hypot(Double(g.x), Double(g.y)) < 0.3 { return 0 }   // düz yatıyor: terazi anlamsız
        let up = (front ? 180 - angle : angle) * Double.pi / 180
        return remainder(atan2(Double(g.y), Double(g.x)) - up - Double.pi, 2 * Double.pi)
    }

    var body: some View {
        let t = tilt
        let aligned = abs(t * 180 / Double.pi) <= 1
        let c = aligned ? Color.white : Color.white.opacity(0.5)
        return ZStack {
            Path { p in
                p.move(to: CGPoint(x: 0, y: 5))
                p.addLine(to: CGPoint(x: 12, y: 5))
                p.move(to: CGPoint(x: 120, y: 5))
                p.addLine(to: CGPoint(x: 132, y: 5))
            }
            .stroke(c, lineWidth: 2)
            Path { p in
                p.move(to: CGPoint(x: 26, y: 5))
                p.addLine(to: CGPoint(x: 106, y: 5))
            }
            .stroke(c, lineWidth: 1.4)
        }
        .frame(width: 132, height: 10)
        .rotationEffect(.radians(aligned ? 0 : -t))   // ufuk çizgisi cihazın tersine döner
        .allowsHitTesting(false)
        .onAppear { mon.start() }
        .onDisappear { mon.stop() }
        .onChange(of: aligned) { _, now in
            if now { odakHaptic(success: false) }
        }
    }
}

// MARK: Bağlantı çizimi

/// Telefon ↔ PC. Bağlantı kurulunca çizgi soldan sağa dolar, PC aydınlanır; kablo/Wi-Fi değişince ortadaki
/// simge yer değiştirir. Sürekli hareket yok: yalnız durum değişiminde kısa geçiş (animasyonu çağıran verir).
struct OdakBaglantiCizimi: View {
    let wifi: Bool
    let bagli: Bool

    private var ton: Color { bagli ? OdakTema.text1 : OdakTema.text2 }

    var body: some View {
        HStack(spacing: 0) {
            Image(systemName: "iphone")
                .font(.system(size: 60, weight: .thin))
                .foregroundStyle(OdakTema.text1)
            ZStack {
                OdakCizgi()
                    .stroke(OdakTema.text3, style: StrokeStyle(lineWidth: 1.5, lineCap: .round, dash: [0.5, 6]))
                OdakCizgi()
                    .trim(from: 0, to: bagli ? 1 : 0)
                    .stroke(OdakTema.text1, style: StrokeStyle(lineWidth: 1.5, lineCap: .round))
                ZStack {
                    if wifi {
                        Image(systemName: "wifi")
                            .font(.system(size: 17, weight: .semibold))
                            .foregroundStyle(ton)
                            .transition(.scale(scale: 0.6).combined(with: .opacity))
                    } else {
                        FluxFisIkon(renk: ton, kalinlik: 1.5)
                            .scaleEffect(1.3)
                            .transition(.scale(scale: 0.6).combined(with: .opacity))
                    }
                }
                .frame(width: 44, height: 44)
                .background(Circle().fill(OdakTema.bg1))
            }
            .frame(width: 116, height: 44)
            .padding(.horizontal, 6)
            Image(systemName: "desktopcomputer")
                .font(.system(size: 66, weight: .thin))
                .foregroundStyle(ton)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(bagli ? L("Telefon bilgisayara bağlandı") : (wifi ? L("Telefon Wi-Fi ile bilgisayarı bekliyor") : L("Telefon kabloyla bilgisayarı bekliyor")))
    }
}
