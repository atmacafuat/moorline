import SwiftUI
import UIKit

// Nötr grafit palet; vurgu kırmızısı yalnız canlı durum ve tek ana eylem (Gönder).
extension UIColor {
    convenience init(hex: UInt32) {
        self.init(red: CGFloat((hex >> 16) & 255) / 255, green: CGFloat((hex >> 8) & 255) / 255,
                  blue: CGFloat(hex & 255) / 255, alpha: 1)
    }
}

func dyn(_ acik: UInt32, _ koyu: UInt32) -> Color {
    Color(uiColor: UIColor { $0.userInterfaceStyle == .dark ? UIColor(hex: koyu) : UIColor(hex: acik) })
}

enum T {
    static let zemin = dyn(0xF6F7F9, 0x0B0C0E)
    static let yuzey = dyn(0xFFFFFF, 0x17181B)
    static let yuzey2 = dyn(0xECEEF1, 0x222428)
    static let murekkep = dyn(0x0E0F12, 0xF2F3F5)
    static let gumus = dyn(0x6B7079, 0x8E939B)
    static let ikincil = dyn(0x9AA0A8, 0x5C6169)
    static let cizgi = dyn(0xDDE1E6, 0x2C2F35)
    static let kirmizi = dyn(0xE0452A, 0xF0553A)
    static let yesil = dyn(0x2E9E5B, 0x3FC27A)   // yalnız "bağlı" durumu
    static let film = Color(uiColor: UIColor(hex: 0x0B0C0E))   // kare zemini (iki temada da koyu)
}

// Yazı: Instrument Serif büyük başlık, Geist gövde/etiket, Geist Mono sayı/adres/teknik değer.
// Hepsi Dynamic Type ile ölçeklenir (relativeTo); dosya yüklenmezse aynı ölçüde sistem yazısına düşer.
enum F {
    enum Ag {
        case regular, medium, semibold, bold
        var ad: String {
            switch self {
            case .regular: "Geist-Regular"
            case .medium: "Geist-Medium"
            case .semibold: "Geist-SemiBold"
            case .bold: "Geist-Bold"
            }
        }
        var sistem: Font.Weight {
            switch self {
            case .regular: .regular
            case .medium: .medium
            case .semibold: .semibold
            case .bold: .bold
            }
        }
    }

    private static let geistVar = UIFont(name: "Geist-Regular", size: 12) != nil
    private static let monoVar = UIFont(name: "GeistMono-Regular", size: 12) != nil
    private static let serifVar = UIFont(name: "InstrumentSerif-Regular", size: 12) != nil

    static func geist(_ boy: CGFloat, _ ag: Ag = .regular, _ stil: Font.TextStyle = .body) -> Font {
        geistVar ? .custom(ag.ad, size: boy, relativeTo: stil) : .system(stil, weight: ag.sistem)
    }
    // Geist Mono eşit genişlikli: rakamlar kendiliğinden tabular.
    static func mono(_ boy: CGFloat, _ stil: Font.TextStyle = .body, orta: Bool = false) -> Font {
        if !monoVar { return .system(stil, design: .monospaced, weight: orta ? .medium : .regular) }
        return .custom(orta ? "GeistMono-Medium" : "GeistMono-Regular", size: boy, relativeTo: stil)
    }
    static func serif(_ boy: CGFloat, _ stil: Font.TextStyle = .largeTitle, italik: Bool = false) -> Font {
        if !serifVar { return .system(stil, design: .serif) }
        return .custom(italik ? "InstrumentSerif-Italic" : "InstrumentSerif-Regular", size: boy, relativeTo: stil)
    }

    // Belirteçler (taslak ölçüleri).
    static let dev = serif(76, .largeTitle)          // dev sayı (Profil, Depolama)
    static let buyuk = serif(40, .largeTitle)        // sayfa başlığı
    static let baslik = serif(30, .title)            // detay / boş durum başlığı
    static let levha = serif(24, .title2)            // kart başlığı, PC adı
    static let bolum = geist(16, .semibold, .headline)
    static let govde = geist(15)
    static let govdeKalin = geist(15, .semibold)
    static let alt = geist(13, .regular, .subheadline)
    static let altKalin = geist(13, .semibold, .subheadline)
    static let dip = geist(12, .regular, .footnote)
    static let minik = geist(11, .medium, .caption)
    static let sayi = mono(15)                       // satır değeri
    static let sayiAlt = mono(13, .subheadline)
    static let kod = mono(12, .caption)              // adres, teknik değer

    // UIKit bileşenleri (gezinme başlığı, segment) aynı aileyle; sekme çubuğu sistemde kalır.
    private static func ui(_ ad: String, _ boy: CGFloat, _ stil: UIFont.TextStyle) -> UIFont {
        guard let f = UIFont(name: ad, size: boy) else { return .preferredFont(forTextStyle: stil) }
        return UIFontMetrics(forTextStyle: stil).scaledFont(for: f)
    }
    @MainActor static func gorunumKur() {
        let nav = UINavigationBar.appearance()
        nav.largeTitleTextAttributes = [.font: ui("InstrumentSerif-Regular", 40, .largeTitle)]
        nav.titleTextAttributes = [.font: ui("Geist-SemiBold", 17, .headline)]
        let seg = UISegmentedControl.appearance()
        let segYazi = ui("Geist-Medium", 13.5, .subheadline)
        seg.setTitleTextAttributes([.font: segYazi], for: .normal)
        seg.setTitleTextAttributes([.font: segYazi], for: .selected)
    }
}

// Hareket: sabit poz + kısa yay; banyo yalnız yeni inceleme belirirken.
enum H {
    static let yay = Animation.spring(response: 0.38, dampingFraction: 0.82)
    static let cik = Animation.timingCurve(0.16, 1, 0.3, 1, duration: 0.22)
    static let banyo = Animation.timingCurve(0.2, 0.7, 0.1, 1, duration: 1.1)
}

// Banyo belirme: yeni kare karanlıktan çıkar. Reduce Motion'da yalnız görünür.
struct Banyo: ViewModifier {
    let etkin: Bool
    @Environment(\.accessibilityReduceMotion) private var az
    @State private var acik = false
    func body(content: Content) -> some View {
        content
            .brightness(etkin && !acik ? -0.6 : 0)
            .saturation(etkin && !acik ? 0 : 1)
            .onAppear {
                guard etkin, !acik else { return }
                if az { acik = true } else { withAnimation(H.banyo.delay(0.05)) { acik = true } }
            }
    }
}

extension View {
    func banyo(_ etkin: Bool) -> some View { modifier(Banyo(etkin: etkin)) }
    // Ekran zemini: grafit, liste hücreleri yüzey rengi.
    func zeminli() -> some View {
        scrollContentBackground(.hidden).background { T.zemin.ignoresSafeArea() }
    }
}

// Boş durum: tek simge + tek kelime (sistem bileşeni).
struct Bos: View {
    let simge: String
    let ad: String
    var body: some View {
        ContentUnavailableView {
            Label(L(ad), systemImage: simge).font(F.baslik)
        }
        .foregroundStyle(T.gumus)
    }
}

// PC yokken önbellekten: "son 14:32"; bağlıyken PC adı.
extension Depo {
    var altBaslik: String {
        if taban != nil { return pcAd ?? L("Bağlı") }
        if let s = son { return String(localized: "PC yok · son \(s.formatted(.dateTime.hour().minute()))") }
        return L("PC yok")
    }
}

// Basınca hafif küçülür; Reduce Motion'da sabit.
struct Bas: ButtonStyle {
    var olcek: CGFloat = 0.95
    @Environment(\.accessibilityReduceMotion) private var az
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed && !az ? olcek : 1)
            .animation(.easeOut(duration: 0.15), value: configuration.isPressed)
    }
}

extension T {
    static let kart = dyn(0x0E0F12, 0x222428)       // koyu vurgulu blok (kumanda ana uygulaması)
    static let kartYazi = Color(uiColor: UIColor(hex: 0xF2F3F5))
}

// Liste dışı bölüm başlığı (sistem liste başlığıyla aynı ölçü).
struct Etiket: View {
    let metin: String
    var sag: String? = nil
    var body: some View {
        HStack {
            Text(L(metin)).font(F.bolum).foregroundStyle(T.murekkep)
            Spacer()
            if let sag { Text(sag).font(F.kod).foregroundStyle(T.gumus) }
        }
        .accessibilityAddTraits(.isHeader)
    }
}

extension View {
    // Düz yüzey (cam değil, çizgisiz).
    func kagit(_ r: CGFloat = 16) -> some View {
        background(T.yuzey, in: RoundedRectangle(cornerRadius: r, style: .continuous))
    }
}
