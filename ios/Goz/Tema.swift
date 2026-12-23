import SwiftUI
import UIKit

// Tasarım v3 (moorline-notlar/tasarim-v3/claude2): sistem iOS dili. Açık: #F2F2F7 zemin + beyaz grup;
// koyu: siyah zemin + #1C1C1E grup. Tek vurgu mavi (ana eylem, seçili sekme, ilerleme); yeşil bağlı/bitti,
// turuncu kopuk/uyarı, kırmızı yalnız tehlike. Bileşen listesi: Goz/TASARIM.md.
extension UIColor {
    convenience init(hex: UInt32, alpha: CGFloat = 1) {
        self.init(red: CGFloat((hex >> 16) & 255) / 255, green: CGFloat((hex >> 8) & 255) / 255,
                  blue: CGFloat(hex & 255) / 255, alpha: alpha)
    }
}

func dyn(_ acik: UInt32, _ koyu: UInt32, _ acikA: CGFloat = 1, _ koyuA: CGFloat = 1) -> Color {
    Color(uiColor: UIColor {
        $0.userInterfaceStyle == .dark ? UIColor(hex: koyu, alpha: koyuA) : UIColor(hex: acik, alpha: acikA)
    })
}

enum T {
    static let zemin = dyn(0xF2F2F7, 0x000000)           // sayfa
    static let yuzey = dyn(0xFFFFFF, 0x1C1C1E)           // grup, kart
    static let murekkep = dyn(0x1D1D1F, 0xF5F5F7)        // birincil yazı
    static let gumus = dyn(0x5C5C63, 0xA4A4AB)           // ikincil yazı, simge
    static let ikincil = dyn(0x8E8E93, 0x6C6C70)         // üçüncül (sönük nokta, pasif)
    static let cizgi = dyn(0x3C3C43, 0xFFFFFF, 0.12, 0.08)   // ayraç
    static let dolgu = dyn(0x767680, 0x787880, 0.13, 0.28)   // ikincil düğme, kaydırıcı yolu, çip
    static let dolgu2 = dyn(0x767680, 0x787880, 0.08, 0.16)  // arama alanı, sönük karo
    static let yuzey2 = dolgu                            // eski ad: dolgu ile aynı
    static let vurgu = dyn(0x0A66D8, 0x0B68D9)           // ana düğme zemini, ilerleme, seçili
    static let vurguYazi = dyn(0x0A62CF, 0x5AAEFF)       // vurgu renginde metin/simge
    static let yesil = dyn(0x2FBF55, 0x30D158)           // bağlı noktası, bitti
    static let yesilYazi = dyn(0x1B7F37, 0x41D46E)       // yeşil metin (puan, "İzinli")
    static let turuncu = dyn(0xFF9500, 0xFF9F0A)         // kopuk noktası, uyarı zemini
    static let turuncuYazi = dyn(0xA85400, 0xFFB340)     // uyarı metni/simgesi
    static let tehlike = dyn(0xC4001A, 0xFF6B62)         // Kapat, Unut, hata
    // Eski ad: v2'de tek vurgu kırmızıydı; v3'te vurgu mavidir. Ekranlar T.vurgu / T.tehlike'ye geçecek.
    static let kirmizi = vurgu
    static let film = Color(uiColor: UIColor(hex: 0x111111))   // kare/vizör zemini (iki temada da koyu)
    static let kart = dyn(0x1D1D1F, 0x1C1C1E)            // koyu blok (adacık dili): üstünde kartYazi
    static let kartYazi = Color(uiColor: UIColor(hex: 0xF5F5F7))
}

// Yazı: maket SF Pro (sistem). Metin stilleri Dynamic Type ile ölçeklenir; 28 pt ve üstü dev sayılar
// sabit boyda kalır. Sayılar eşit genişlikli rakam (yüzde titremez); adres/IP düz yazı (monospace değil).
enum F {
    enum Ag {
        case regular, medium, semibold, bold
        var sistem: Font.Weight {
            switch self {
            case .regular: .regular
            case .medium: .medium
            case .semibold: .semibold
            case .bold: .bold
            }
        }
    }

    // Ad eski (Geist); artık sistem yazısı.
    static func geist(_ boy: CGFloat, _ ag: Ag = .regular, _ stil: Font.TextStyle = .body) -> Font {
        boy >= 28 ? .system(size: boy, weight: ag.sistem) : .system(stil, weight: ag.sistem)
    }
    static func mono(_ boy: CGFloat, _ stil: Font.TextStyle = .body, orta: Bool = false) -> Font {
        geist(boy, orta ? .medium : .regular, stil).monospacedDigit()
    }
    // Ad eski (Instrument Serif); maket başlıkları SF Display kalın.
    static func serif(_ boy: CGFloat, _ stil: Font.TextStyle = .largeTitle, italik: Bool = false) -> Font {
        let f = geist(boy, boy >= 28 ? .bold : .semibold, stil)
        return italik ? f.italic() : f
    }

    // Belirteçler (maket ölçüleri, iPhone).
    static let dev = Font.system(size: 56, weight: .semibold).monospacedDigit()   // dev sayı (Profil, Depolama)
    static let buyuk = Font.largeTitle.weight(.bold)      // 34/700 sayfa başlığı (.lt)
    static let baslik = Font.title2.weight(.bold)         // 22/700 detay, uyarı, boş durum başlığı
    static let levha = Font.headline                      // 17/600 kart başlığı, PC adı
    static let bolum = Font.title3.weight(.bold)          // 20/700 bölüm başlığı (.sec)
    static let govde = Font.body                          // 17 hücre başlığı
    static let govdeKalin = Font.body.weight(.semibold)
    static let alt = Font.subheadline                     // 15 alt başlık
    static let altKalin = Font.subheadline.weight(.semibold)
    static let dip = Font.footnote                        // 13 hücre alt satırı
    static let minik = Font.caption.weight(.medium)       // 12 çip, rozet
    static let sayi = Font.body.monospacedDigit()
    static let sayiAlt = Font.subheadline.monospacedDigit()
    static let kod = Font.footnote.monospacedDigit()      // adres, teknik değer
}

// Hareket: maketteki iki eğri. yay = --spring (.5 sn, sakin), zipla = --bounce (.6 sn, hafif taşma).
enum H {
    static let yay = Animation.spring(response: 0.5, dampingFraction: 0.86)
    static let zipla = Animation.spring(response: 0.6, dampingFraction: 0.74)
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
    // Ekran zemini; liste hücreleri yüzey rengi.
    func zeminli() -> some View {
        scrollContentBackground(.hidden).background { T.zemin.ignoresSafeArea() }
    }
    // Düz yüzey (gölgesiz, çizgisiz). Varsayılan köşe maketteki kart (22).
    func kagit(_ r: CGFloat = 22) -> some View {
        background(T.yuzey, in: RoundedRectangle(cornerRadius: r, style: .continuous))
    }
    // Kart (.pcard): 18 iç boşluk + yüzey + 22 köşe.
    func kartli(_ ic: CGFloat = 18) -> some View {
        padding(ic).kagit(22)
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
    var olcek: CGFloat = 0.96
    @Environment(\.accessibilityReduceMotion) private var az
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .scaleEffect(configuration.isPressed && !az ? olcek : 1)
            .animation(H.yay, value: configuration.isPressed)
    }
}

// Ana düğme (.pbtn): tam genişlik, 50 pt kapsül, vurgu zemin. ikincil: dolgu zemin (Durdur, İptal).
struct AnaDugmeStili: ButtonStyle {
    var ikincil = false
    @Environment(\.isEnabled) private var etkin
    @Environment(\.accessibilityReduceMotion) private var az
    func makeBody(configuration: Configuration) -> some View {
        let zemin: Color = ikincil ? T.dolgu : T.vurgu
        let yazi: Color = ikincil ? T.murekkep : .white
        let basili = configuration.isPressed && !az
        return configuration.label
            .font(F.govdeKalin)
            .labelStyle(.titleAndIcon)
            .lineLimit(1).minimumScaleFactor(0.7)
            .foregroundStyle(yazi)
            .frame(maxWidth: .infinity, minHeight: 50)
            .padding(.horizontal, 16)
            .background(zemin, in: Capsule())
            .contentShape(Capsule())
            .opacity(etkin ? 1 : 0.45)
            .scaleEffect(basili ? 0.97 : 1)
            .animation(H.yay, value: configuration.isPressed)
    }
}

// Hap düğme (.btn): satır/kart içi "Aç", "Tekrar dene". 44 pt dokunma yüksekliği.
struct HapDugmeStili: ButtonStyle {
    var ikincil = false
    @Environment(\.isEnabled) private var etkin
    @Environment(\.accessibilityReduceMotion) private var az
    func makeBody(configuration: Configuration) -> some View {
        let zemin: Color = ikincil ? T.dolgu : T.vurgu
        let yazi: Color = ikincil ? T.murekkep : .white
        let basili = configuration.isPressed && !az
        return configuration.label
            .font(F.altKalin)
            .lineLimit(1)
            .foregroundStyle(yazi)
            .padding(.horizontal, 18)
            .frame(minWidth: 44, minHeight: 44)
            .background(zemin, in: Capsule())
            .contentShape(Capsule())
            .opacity(etkin ? 1 : 0.45)
            .scaleEffect(basili ? 0.96 : 1)
            .animation(H.yay, value: configuration.isPressed)
    }
}

extension ButtonStyle where Self == AnaDugmeStili {
    static var ana: AnaDugmeStili { AnaDugmeStili() }
    static var anaIkincil: AnaDugmeStili { AnaDugmeStili(ikincil: true) }
}

extension ButtonStyle where Self == HapDugmeStili {
    static var hap: HapDugmeStili { HapDugmeStili() }
    static var hapIkincil: HapDugmeStili { HapDugmeStili(ikincil: true) }
}

// Liste dışı bölüm başlığı (.sec: 20/700; üstte 26, altta 10 boşluk çağıran ekranda).
struct Etiket: View {
    let metin: String
    var sag: String? = nil
    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            Text(L(metin)).font(F.bolum).foregroundStyle(T.murekkep)
            Spacer()
            if let sag { Text(sag).font(F.kod).foregroundStyle(T.gumus) }
        }
        .accessibilityAddTraits(.isHeader)
    }
}

// Durum noktası (.dot): yeşil bağlı, turuncu kopuk, gri bilinmiyor.
struct DurumNoktasi: View {
    var renk: Color = T.yesil
    var body: some View {
        Circle().fill(renk).frame(width: 8, height: 8).accessibilityHidden(true)
    }
}

// Renkli karo (.cell .tile): 32 pt, 8 köşe, beyaz simge.
struct RenkKaro: View {
    let simge: String
    var renk: Color = T.vurgu
    var boy: CGFloat = 32
    var body: some View {
        Image(systemName: simge)
            .font(.system(size: boy * 0.5, weight: .medium))
            .foregroundStyle(.white)
            .frame(width: boy, height: boy)
            .background(renk, in: RoundedRectangle(cornerRadius: boy / 4, style: .continuous))
            .accessibilityHidden(true)
    }
}

// Gruplu liste (.grp): yüzey + 20 köşe; satırlar arasına 0,5 pt ayraç (karo hizasından başlar).
struct ListeGrubu<Icerik: View>: View {
    var ayracGirinti: CGFloat = 62
    @ViewBuilder let icerik: Icerik
    var body: some View {
        Group(subviews: icerik) { parcalar in
            VStack(spacing: 0) {
                ForEach(parcalar) { p in
                    if p.id != parcalar.first?.id {
                        Rectangle().fill(T.cizgi).frame(height: 0.5).padding(.leading, ayracGirinti)
                    }
                    p
                }
            }
        }
        .background(T.yuzey, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
        .clipShape(RoundedRectangle(cornerRadius: 20, style: .continuous))
    }
}

// Grup satırı (.cell): karo + başlık/alt satır + sağ öğe; en az 58 pt.
struct ListeSatiri<Sag: View>: View {
    var simge: String? = nil
    var renk: Color = T.vurgu
    let baslik: String
    var alt: String? = nil
    @ViewBuilder let sag: Sag
    var body: some View {
        HStack(spacing: 14) {
            if let simge { RenkKaro(simge: simge, renk: renk) }
            VStack(alignment: .leading, spacing: 2) {
                Text(L(baslik)).font(F.govde).foregroundStyle(T.murekkep).lineLimit(1)
                if let alt { Text(L(alt)).font(F.dip).foregroundStyle(T.gumus).lineLimit(1) }
            }
            .padding(.vertical, 10)
            Spacer(minLength: 8)
            sag.font(F.alt).foregroundStyle(T.gumus)
        }
        .padding(.horizontal, 16)
        .frame(minHeight: 58)
        .contentShape(Rectangle())
    }
}

extension ListeSatiri where Sag == EmptyView {
    init(simge: String? = nil, renk: Color = T.vurgu, baslik: String, alt: String? = nil) {
        self.init(simge: simge, renk: renk, baslik: baslik, alt: alt) { EmptyView() }
    }
}

// Faz rozeti (.phase): Sırada / Gidiyor / Bitti / Koptu.
struct FazRozeti: View {
    enum Tur { case duz, gidiyor, tamam, uyari }
    let metin: String
    var tur: Tur = .duz
    var simge: String? = nil
    var body: some View {
        let renk: Color = switch tur {
        case .duz: T.murekkep
        case .gidiyor: T.vurguYazi
        case .tamam: T.yesilYazi
        case .uyari: T.turuncuYazi
        }
        let zemin: Color = switch tur {
        case .duz: T.dolgu
        case .gidiyor: T.vurgu.opacity(0.14)
        case .tamam: T.yesil.opacity(0.16)
        case .uyari: T.turuncu.opacity(0.16)
        }
        HStack(spacing: 5) {
            if let simge { Image(systemName: simge).imageScale(.small) }
            Text(L(metin))
        }
        .font(F.minik.weight(.semibold))
        .foregroundStyle(renk)
        .padding(.horizontal, 9)
        .frame(minHeight: 22)
        .background(zemin, in: Capsule())
    }
}

// PC bulunamayınca bakılacaklar (UyariBlogu ve eşleştirme hatası): tek satır.
struct PCIpucu: View {
    var body: some View {
        Label("Aynı Wi-Fi · Moorline açık · Güvenlik duvarı", systemImage: "wifi")
            .font(F.minik)
            .foregroundStyle(T.gumus)
            .lineLimit(2)
    }
}

// Kritik uyarı (.palert): "PC yok" gibi; simge + büyük başlık + alt satır + tek ana düğme. Arıyorken döner.
struct UyariBlogu: View {
    var simge = "link"
    let baslik: String
    var alt: String? = nil
    var dugme = "Tekrar ara"
    var dugmeSimge = "magnifyingglass"
    var araniyor = false
    let eylem: () -> Void
    var body: some View {
        VStack(spacing: 0) {
            Image(systemName: simge)
                .font(.system(size: 34, weight: .regular))
                .foregroundStyle(T.turuncuYazi)
                .accessibilityHidden(true)
            Text(L(baslik)).font(F.baslik).foregroundStyle(T.murekkep).padding(.top, 10)
            if let alt { Text(L(alt)).font(F.alt).foregroundStyle(T.gumus).padding(.top, 2) }
            PCIpucu().padding(.top, 8)
            Button(action: eylem) {
                if araniyor {
                    HStack(spacing: 8) { ProgressView().tint(.white); Text("Aranıyor") }
                } else {
                    Label(L(dugme), systemImage: dugmeSimge)
                }
            }
            .buttonStyle(.ana)
            .disabled(araniyor)
            .padding(.top, 16)
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity)
        .padding(20)
        .kagit(22)
    }
}
