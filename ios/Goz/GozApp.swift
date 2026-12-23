import SwiftUI
import UIKit

@main
struct GozApp: App {
    @UIApplicationDelegateAdaptor(Temsilci.self) private var temsilci
    var body: some Scene {
        WindowGroup { Ana() }
    }
}

// Arka plan yüklemesi (video) bitince iOS uygulamayı uyandırır; oturum yeniden kurulur, delege öğeyi "gitti" yapar.
final class Temsilci: NSObject, UIApplicationDelegate {
    func application(_ application: UIApplication, didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
        Goc.v2()
        if Arka.acik, !Demo.acik { Arka.ortak.askiya(false) }   // önceki süreçten kalan görevlerin olayları gelsin; akışta kapanmışsa sürsün
        return true
    }

    func application(_ application: UIApplication, handleEventsForBackgroundURLSession identifier: String,
                     completionHandler: @escaping () -> Void) {
        Arka.ortak.olaylar(identifier, completionHandler)
    }

    // Yön ekran başına: Göz dikey, İkinci ekran yatay, Kamera ters dikey hariç hepsi.
    static var yon: UIInterfaceOrientationMask = .portrait

    func application(_ application: UIApplication, supportedInterfaceOrientationsFor window: UIWindow?) -> UIInterfaceOrientationMask {
        Self.yon
    }

    @MainActor static func yonAyarla(_ m: UIInterfaceOrientationMask) {
        yon = m
        for case let s as UIWindowScene in UIApplication.shared.connectedScenes {
            s.requestGeometryUpdate(.iOS(interfaceOrientations: m)) { _ in }
            for w in s.windows {
                var vc = w.rootViewController
                while let v = vc { v.setNeedsUpdateOfSupportedInterfaceOrientations(); vc = v.presentedViewController }
            }
        }
    }
}

// Ekranın kendiliğinden kilitlenmesini durduran tek yer: isteyen varken açık kalır, biri bırakınca diğerlerininki düşmez.
@MainActor
enum UyanikTut {
    private static var isteyenler: Set<String> = []

    static func ayarla(_ kim: String, _ acik: Bool) {
        if acik { isteyenler.insert(kim) } else { isteyenler.remove(kim) }
        let tut = !isteyenler.isEmpty
        if UIApplication.shared.isIdleTimerDisabled != tut { UIApplication.shared.isIdleTimerDisabled = tut }
    }
}

// Ekran ve Kamera sekmelerinden açılan iki tam ekran akış. Açıkken Göz'ün ağ işleri durur (Model.akisAcik).
enum Kapak: String, Identifiable {
    case ikinciEkran, kamera
    var id: String { rawValue }
    var yon: UIInterfaceOrientationMask { self == .ikinciEkran ? .landscape : .allButUpsideDown }
}

@MainActor
final class Model: ObservableObject {
    @Published var ogeler: [Oge] = []
    @Published var tasarruf = Kopru.tasarruf { didSet { Kopru.tasarruf = tasarruf } }
    @Published private(set) var gonderiyor = false
    // İkinci ekran / Kamera açıkken Wi-Fi akışa kalır: otomatik gönderim, yenileme, tarama ve arka plan yüklemeleri durur.
    @Published var akisAcik = false {
        didSet { if akisAcik != oldValue, !Demo.acik, Arka.acik { Arka.ortak.askiya(akisAcik) } }
    }

    // Kendiliğinden gönderim; veri tasarrufu açıksa yalnız elle (Gönder / aşağı çekme).
    func otomatik(_ taban: URL?) async {
        guard !akisAcik else { return }
        if tasarruf { yukle() } else { await gonder(taban) }
    }

    // Saniyede bir çağrılır; giden listesi büyüdü (500), sira.json değişmediyse çözülmez.
    private var siraTarih: Date?
    func yukle() {
        if !Sira.grupVar, !Demo.acik, Kopru.sira.numberOfItems > 0 { Kopru.topla() }
        let t = (try? Sira.json.resourceValues(forKeys: [.contentModificationDateKey]))?.contentModificationDate
        if let t, t == siraTarih { return }
        siraTarih = t
        let yeni = Sira.oku().sorted { $0.tarih > $1.tarih }
        if yeni != ogeler { ogeler = yeni }
    }

    func gonder(_ taban: URL?) async {
        guard let taban, !gonderiyor, !Demo.acik else { yukle(); return }
        gonderiyor = true
        await Gonderici.gonder(taban: taban, videoDahil: true)
        gonderiyor = false
        yukle()
    }

    var bekleyen: Bool { ogeler.contains { $0.durum == "bekliyor" } }
    var bekleyenSayi: Int { ogeler.filter { $0.durum == "bekliyor" }.count }

    func sil(_ id: String) {
        Sira.sil(id)
        yukle()
    }
}

// Sekmeler (tasarım v3 sözlüğü): Göz (Bugün / İncelemeler / Profil), Aktarım (Wake), PC (kumanda), Yayın (ikinci ekran + ses),
// Kamera. Arama Göz'ün içinde (büyüteç): altıncı sekme iPhone'da "Daha Fazla"ya düşürüyordu.
// Ayarlar sekme değil: her sekmenin dişlisinden itilir.
struct Ana: View {
    @StateObject private var bulucu = Bulucu()
    @StateObject private var model = Model()
    // Demo verisi depo kurulurken dolar: açılışta sunulan kapaklar (Keşif) ilk görünüşte boş deste görmesin.
    @StateObject private var depo: Depo = {
        let d = Depo()
        if Demo.acik { Demo.doldur(d) }
        return d
    }()
    // PC kumandası Ana'da yaşar; v2'de Göz ucundan gider (aynı bulucu).
    @StateObject private var kumanda = Kumanda()
    @StateObject private var esles = EslesDurumu()
    @ObservedObject private var wake = WakeGunluk.ortak
    // Ekran görüntüsü kapısı: -ekran bugun | incelemeler | detay | kesif | profil | ayarlar | depolama | tani |
    // pc | ekran | ikinciekran | kamerasekme | kamera | wake | ara
    @State private var sekme = ["pc": 1, "ekran": 2, "ikinciekran": 2, "kamerasekme": 3, "kamera": 3, "wake": 5][Demo.ekran] ?? 0
    @State private var bolum = ["incelemeler": 1, "detay": 1, "kesif": 1, "profil": 2][Demo.ekran] ?? 0
    @State private var kapak: Kapak? = Demo.acik ? ["ikinciekran": Kapak.ikinciEkran, "kamera": .kamera][Demo.ekran] : nil
    @State private var taniAcik = 0
    @State private var pcAraniyor = true
    @State private var sayac = 0
    @Environment(\.scenePhase) private var faz
    private let saat = Timer.publish(every: 1, on: .main, in: .common).autoconnect()

    // Kumanda ağı yalnız PC sekmesi görünürken ya da tanı açıkken; akış sırasında ve arka planda durur.
    private var pcEtkin: Bool { (sekme == 1 || taniAcik > 0) && kapak == nil && faz == .active }

    var body: some View {
        kapakli
            .modifier(KumandaYasami(bulucu: bulucu, k: kumanda, etkin: pcEtkin, araniyor: $pcAraniyor))
            .environmentObject(depo)
            .environmentObject(model)
            .environmentObject(kumanda)
            .environmentObject(esles)
            .environment(\.pcTani, PCTani(bulucu: bulucu, acik: $taniAcik))
            .sheet(isPresented: $esles.acik) { EslesSayfasi(esles: esles).font(F.govde) }
            // Eşleşme onaylandı / kaldırıldı / PC iptal etti: eski adres bırakılır, keşif baştan.
            .onChange(of: esles.hazir) { _, h in
                if h == nil { bulucu.taban = nil; bulucu.ad = nil }
                if !model.akisAcik { bulucu.yeniden() }
            }
            .task {
                Telefon.ortak.basla()
                if !model.akisAcik { bulucu.basla() }
                model.yukle()
                // Ekran görüntüsü kapısı: kapak açılıp kapanıyor mu (-kapat).
                if Demo.acik, Demo.arg("kapat") != nil, kapak != nil {
                    try? await Task.sleep(for: .seconds(2))
                    kapak = nil
                }
            }
            .onChange(of: faz) { _, y in
                if y == .active { Kasa.tazele(); esles.tazele() }   // uzantı jetonu iptal görmüş olabilir
                if y == .active, !model.akisAcik {
                    bulucu.yeniden(); model.yukle()
                    Task { await model.otomatik(bulucu.taban) }
                    Task { await depo.yenile() }
                    if let t = bulucu.taban {
                        Task { await Telefon.ortak.pil(taban: t, zorla: true); await Telefon.ortak.pano(taban: t) }
                    }
                }
            }
            .onChange(of: bulucu.taban) { _, t in
                depo.taban = t
                depo.pcAd = bulucu.ad
                guard !model.akisAcik else { return }
                Task { await model.otomatik(t) }
                Task { await depo.yenile(); await depo.canliYenile() }
            }
            .onChange(of: bulucu.ad) { _, a in depo.pcAd = a }
            .onChange(of: model.ogeler.filter { $0.durum == "gitti" }.count) { _, _ in
                // yeni giden öğenin incelemesi birazdan düşer
                Task {
                    try? await Task.sleep(nanoseconds: 4_000_000_000)
                    if !model.akisAcik { await depo.yenile() }
                }
            }
            .onReceive(saat) { _ in
                guard faz == .active, !model.akisAcik else { return }
                model.yukle()
                if model.bekleyen, let t = bulucu.taban { Task { await model.otomatik(t) } }
                sayac += 1
                if let t = bulucu.taban {   // telefon uçları (C-PROTOKOL): kendi sınırlarını Telefon tutar
                    Task { await Telefon.ortak.pil(taban: t) }
                    if sayac % 2 == 0 { Task { await Telefon.ortak.pano(taban: t) } }
                    if sayac % 10 == 0 { Task { await Telefon.ortak.bildirimleriYokla(taban: t) } }
                }
                if sayac % 2 == 0, bulucu.taban != nil { Task { await depo.canliYenile() } }   // v10: yalnız öndeyken
                if sayac % 10 == 0, bulucu.taban != nil { Task { await depo.yenile() } }
                if sayac % 3 == 0, let t = bulucu.taban { Task { await WakeAlici.ortak.yokla(t) } }   // Wake: PC'den gelenler
                if sayac % 3 == 0, sekme == 5 { wake.siraYenile() }
            }
    }

    // Sekmeler + akış kapakları (yön, Göz ağının askıya alınması) + titreşim.
    private var kapakli: some View {
        sekmeler
            // Kapaklar sekme düzeyinde: sekmenin dalı değişse de akış ortasında kapanmaz.
            .fullScreenCover(item: $kapak) { k in
                Group {
                    switch k {
                    case .ikinciEkran: FluxEkrani()
                    case .kamera: OdakEkrani()
                    }
                }
                .font(F.govde)
            }
            .onChange(of: kapak, initial: true) { eski, k in
                Temsilci.yonAyarla(k?.yon ?? .portrait)
                model.akisAcik = k != nil
                depo.akis = k != nil
                if k != nil {
                    bulucu.durdur()
                } else if eski != nil, faz == .active {
                    bulucu.yeniden()
                    Task { await model.otomatik(bulucu.taban) }
                    Task { await depo.yenile() }
                }
            }
            // PC bulununca hafif titreşim (yalnız bağlanma anında); sekme değişiminde seçim titreşimi.
            .sensoryFeedback(.impact(weight: .light), trigger: bulucu.taban != nil) { _, yeni in yeni }
            .sensoryFeedback(.selection, trigger: sekme)
            .tint(T.vurgu)
            .font(F.govde)
    }

    // Sıra maketteki gibi (Bugün sekmesi henüz Göz'ün içinde). Değerler sabit: Demo kapısı, pcEtkin ve Aktarım yoklaması bunlara bağlı.
    private var sekmeler: some View {
        TabView(selection: $sekme) {
            Tab("Göz", systemImage: "eye", value: 0) {
                GozEkrani(model: model, bulucu: bulucu, bolum: $bolum).durumSeridi(aktarimaGit)
            }
            .badge(depo.yeniSayi)
            Tab("Aktarım", systemImage: "arrow.up.arrow.down", value: 5) {
                WakeEkrani(goz: bulucu.taban)
            }
            .badge(wake.sirada.count)
            Tab("PC", systemImage: "av.remote", value: 1) {
                KumandaEkrani(bulucu: bulucu, k: kumanda, araniyor: pcAraniyor).durumSeridi(aktarimaGit)
            }
            Tab("Yayın", systemImage: "display", value: 2) {
                EkranSekmesi { kapak = .ikinciEkran }.durumSeridi(aktarimaGit)
            }
            Tab("Kamera", systemImage: "camera", value: 3) {
                KameraSekmesi { kapak = .kamera }.durumSeridi(aktarimaGit)
            }
        }
    }

    private func aktarimaGit() { sekme = 5 }
}

// Uygulama öndeyken süren aktarım: sayfanın üstünde ince cam şerit (iOS öndeki uygulamanın etkinliğini
// adacıkta göstermez). Aktarım sekmesinde yok (kart orada). Dokununca Aktarım'a geçer.
private struct DurumSeridi: View {
    let ac: () -> Void
    @ObservedObject private var wake = WakeGunluk.ortak
    @Environment(\.accessibilityReduceMotion) private var az

    var body: some View {
        let c: WakeCanli? = wake.canli.first
        let gecis: AnyTransition = az ? .opacity : .move(edge: .top).combined(with: .opacity)
        let hareket: Animation? = az ? nil : H.yay
        Group {
            if let c { seritIcerik(c).transition(gecis) }
        }
        .animation(hareket, value: c?.id)
    }

    private func seritIcerik(_ c: WakeCanli) -> some View {
        let yuzde: String = c.oran.formatted(.percent.precision(.fractionLength(0)))
        let simge: String = c.yon == .giden ? "arrow.up" : "arrow.down"
        let yon: String = c.yon == .giden ? L("PC'ye gidiyor") : L("PC'den geliyor")
        return Button(action: ac) {
            HStack(spacing: 8) {
                Image(systemName: simge).font(.footnote.weight(.semibold)).foregroundStyle(T.vurguYazi)
                Text(c.ad).font(F.dip.weight(.medium)).foregroundStyle(T.murekkep)
                    .lineLimit(1).truncationMode(.middle)
                Spacer(minLength: 8)
                Text(yuzde).font(F.dip.weight(.semibold)).monospacedDigit().foregroundStyle(T.murekkep)
            }
            .padding(.horizontal, 20)
            .frame(maxWidth: .infinity, minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .background(alignment: .bottomLeading) {
            GeometryReader { g in
                T.vurgu.frame(width: g.size.width * c.oran, height: 2)
                    .frame(maxHeight: .infinity, alignment: .bottom)
            }
        }
        .background(.regularMaterial, ignoresSafeAreaEdges: .top)
        .overlay(alignment: .bottom) { Rectangle().fill(T.cizgi).frame(height: 0.5) }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(verbatim: "\(yon): \(c.ad)"))
        .accessibilityValue(Text(verbatim: yuzde))
        .accessibilityAddTraits(.isButton)
        .accessibilityAction { ac() }
    }
}

extension View {
    // Sekme içeriğinin üstüne şerit payı ekler; içerik ve gezinme çubuğu aşağı iner.
    func durumSeridi(_ ac: @escaping () -> Void) -> some View {
        safeAreaInset(edge: .top, spacing: 0) { DurumSeridi(ac: ac) }
    }
}
