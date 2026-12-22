import AVKit
import PhotosUI
import QuickLook
import SwiftUI
import UniformTypeIdentifiers

// Aktarım (kod adı Wake) sekmesi: PC'deki Aktarım sayfasının telefondaki karşılığı (goz/helm/wake.js).
// Günlük yalnız uygulamanın gördüğü aktarımları tutar (uzantı App Group'suz; sıradan gidenler yazılır).

enum WakeYon: String, Codable { case gelen, giden }

struct WakeKayit: Codable, Identifiable, Equatable {
    let id: String
    let ad: String
    let boy: Int64
    let zaman: Date
    let yon: WakeYon
    var sure: TimeInterval = 0
    // Gelen: Wake klasöründeki ad; "" Fotoğraflar'a geçti (varlik: PHAsset kimliği, eski kayıtlarda yok).
    var dosya: String? = nil
    var varlik: String? = nil
    // Giden (uygulamadan): kaynak dosyanın yer imi; Fotoğraflar'dan gidende varlik. Önizleme/paylaş içindir.
    var yerImi: Data? = nil
    var hiz: Double? { sure > 0.05 && boy > 0 ? Double(boy) / sure / 1_000_000 : nil }
}

struct WakeSiraOge: Identifiable, Equatable {
    let id: String
    let ad: String
    let boy: Int64
}

struct WakeCanli: Equatable {
    let id: String
    let ad: String
    let boy: Int64
    let yon: WakeYon
    var giden: Int64 = 0
    let bas = Date()
    var oran: Double { boy > 0 ? min(1, Double(giden) / Double(boy)) : 0 }
    var hiz: Double { Double(giden) / max(Date().timeIntervalSince(bas), 0.001) / 1_000_000 }
}

@MainActor
final class WakeGunluk: ObservableObject {
    static let ortak = WakeGunluk()
    @Published private(set) var kayitlar: [WakeKayit] = []
    // Aktarım sürerken ekran kilitlenmesin (kilit indirmeyi/yüklemeyi keser); liste boşalınca bırakılır.
    @Published private(set) var canli: [WakeCanli] = [] {
        didSet { if !Demo.acik { UyanikTut.ayarla("aktarim", !canli.isEmpty) } }
    }
    @Published private(set) var sirada: [WakeSiraOge] = []
    // Son /wake/kuyruk yanıtı: 200 hazır, 401/403 eşleşme yok / onay bekliyor, 503 PC'de Wake kapalı, nil ulaşılamadı.
    @Published var erisim: Int?

    private static var yer: URL {
        let k = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("Wake", isDirectory: true)
        try? FileManager.default.createDirectory(at: k, withIntermediateDirectories: true)
        return k.appendingPathComponent("gunluk.json")
    }

    private init() {
        if Demo.acik { WakeDemo.doldur(self); return }
        if let d = try? Data(contentsOf: Self.yer), let l = try? JSONDecoder().decode([WakeKayit].self, from: d) { kayitlar = l }
        WakeSira.gitti = { [weak self] id, ad, boy, sure in
            self?.ekle(WakeKayit(id: id, ad: ad, boy: boy, zaman: Date(), yon: .giden, sure: sure))
            Telefon.ortak.bildir(tur: "dosya", baslik: L("Telefondan dosya"), metin: ad)
        }
        siraYenile()
    }

    func alindi(_ id: String) -> Bool { kayitlar.contains { $0.id == id && $0.yon == .gelen } }

    func ekle(_ k: WakeKayit) {
        canli.removeAll { $0.id == k.id }
        kayitlar.removeAll { $0.id == k.id }
        kayitlar.insert(k, at: 0)
        if kayitlar.count > 300 { kayitlar.removeLast(kayitlar.count - 300) }  // ponytail: düz liste, 300 kayıt yeter
        kaydet()
        siraYenile()
    }

    func sil(_ k: WakeKayit) {
        if k.yon == .gelen, let d = k.dosya, !d.isEmpty {
            try? FileManager.default.removeItem(at: WakeAlici.klasor.appendingPathComponent(d))
        }
        kayitlar.removeAll { $0.id == k.id }
        kaydet()
    }

    func canliBas(_ id: String, _ ad: String, _ boy: Int64, _ yon: WakeYon) {
        canli.removeAll { $0.id == id }
        canli.append(WakeCanli(id: id, ad: ad, boy: boy, yon: yon))
    }
    func ilerle(_ id: String, _ n: Int64) {
        if let i = canli.firstIndex(where: { $0.id == id }) { canli[i].giden = n }
    }
    func canliBit(_ id: String) { canli.removeAll { $0.id == id } }

    func siraYenile() {
        guard !Demo.acik else { return }
        let l = WakeSira.liste().map { WakeSiraOge(id: $0.id, ad: $0.ad, boy: $0.boy) }
        if l != sirada { sirada = l }
    }
    func siradanCikar(_ id: String) {
        WakeSira.sil(id)
        sirada.removeAll { $0.id == id }
    }

    private func kaydet() {
        guard !Demo.acik, let d = try? JSONEncoder().encode(kayitlar) else { return }
        try? d.write(to: Self.yer, options: .atomic)
    }
}

// Uygulamadan gönderme (Fotoğraflar / Dosyalar seçimi). Uzantıyla aynı uç ve X-Id kuralı; PC yoksa WakeSira'ya.
@MainActor
enum WakeGonderici {
    static func gonder(_ dosyalar: [(url: URL, varlik: String?)], _ goz: URL?) async {
        for (u, varlik) in dosyalar {
            let acik = u.startAccessingSecurityScopedResource()
            defer { if acik { u.stopAccessingSecurityScopedResource() } }
            let id = UUID().uuidString, ad = u.lastPathComponent
            let yerImi: Data? = varlik == nil ? try? u.bookmarkData() : nil
            let boy = Int64((try? u.resourceValues(forKeys: [.fileSizeKey]))?.fileSize ?? 0)
            let g = WakeGunluk.ortak
            guard let goz, let t = Wake.taban(goz) else { sirala(id, ad, u); continue }
            g.canliBas(id, ad, boy, .giden)
            let bas = Date()
            let r = Wake.alIstegi(t, id: id, ad: ad, klasor: nil)
            let y = try? await Gonderici.oturum.upload(for: r, fromFile: u, delegate: WakeIlerleme { g.ilerle(id, $0) })
            if (y?.1 as? HTTPURLResponse)?.statusCode == 200 {
                g.ekle(WakeKayit(id: id, ad: ad, boy: boy, zaman: Date(), yon: .giden, sure: Date().timeIntervalSince(bas),
                                 varlik: varlik, yerImi: yerImi))
                UINotificationFeedbackGenerator().notificationOccurred(.success)
            } else {
                g.canliBit(id)
                sirala(id, ad, u)
            }
        }
    }

    private static func sirala(_ id: String, _ ad: String, _ u: URL) {
        if !WakeSira.ekle(id, ad, nil, u) { UINotificationFeedbackGenerator().notificationOccurred(.error) }
        WakeGunluk.ortak.siraYenile()
    }
}

// Fotoğraflar'dan özgün dosya (dönüştürmeden) geçici klasöre.
struct WakeFoto: Transferable {
    let url: URL
    static var transferRepresentation: some TransferRepresentation {
        FileRepresentation(importedContentType: .item) { f in
            let k = FileManager.default.temporaryDirectory.appendingPathComponent("wake-" + UUID().uuidString, isDirectory: true)
            try FileManager.default.createDirectory(at: k, withIntermediateDirectories: true)
            let h = k.appendingPathComponent(f.file.lastPathComponent)
            try FileManager.default.copyItem(at: f.file, to: h)
            return WakeFoto(url: h)
        }
    }
}

// Aktarım sekmesi (maket v3 "Aktarım"): süren aktarım faz kartı, Gelen/Giden segmenti, gruplu liste,
// altta "PC'ye gönder". Durdur/Duraklat yok: yükleme ve indirme iptal edilemiyor (WakeGonderici/WakeAlici).
struct WakeEkrani: View {
    let goz: URL?
    @EnvironmentObject private var depo: Depo
    @ObservedObject private var g = WakeGunluk.ortak
    @State private var yon: WakeYon = .giden
    @State private var dosyaSec = false
    @State private var fotolar: [PhotosPickerItem] = []
    @State private var fotoSec = false
    @State private var onizle: WakeAcik?
    @State private var paylas: WakeAcik?
    @State private var silinecek: WakeKayit?
    @Environment(\.openURL) private var dis
    @Environment(\.accessibilityReduceMotion) private var az

    private var pcVar: Bool { Demo.acik ? Demo.durum != "pcyok" : goz != nil }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 0) {
                    ForEach(g.canli, id: \.id) { c in
                        WakeFazKarti(c: c, pc: depo.pcAd ?? "PC")
                            .padding(.top, 14)
                            .transition(az ? AnyTransition.opacity : .move(edge: .top).combined(with: .opacity))
                    }
                    Picker("Aktarım", selection: $yon) {
                        Text("Gelen").tag(WakeYon.gelen)
                        Text("Giden").tag(WakeYon.giden)
                    }
                    .pickerStyle(.segmented)
                    .controlSize(.large)
                    .padding(.top, 14)
                    Group {
                        if yon == .giden { gidenGrubu } else { gelenGrubu }
                    }
                    .padding(.top, 12)
                }
                .padding(.horizontal, 16)
                .padding(.top, 4)
                .padding(.bottom, 24)
                .animation(az ? nil : H.yay, value: g.kayitlar)
                .animation(az ? nil : H.zipla, value: g.canli.map(\.id))
            }
            .defaultScrollAnchor(Demo.acik && Demo.arg("kaydir") != nil ? .bottom : .top)   // ekran kapısı: listeler
            .safeAreaInset(edge: .bottom, spacing: 0) { gonderDugmesi }
            .zeminli()
            .navigationTitle("Aktarım")
            .navigationSubtitle(durumYazi)
            .toolbar { AyarlarDugmesi() }
            .ayarlarYolu()
        }
        .fileImporter(isPresented: $dosyaSec, allowedContentTypes: [.item], allowsMultipleSelection: true) { s in
            guard case .success(let l) = s else { return }
            Task { await WakeGonderici.gonder(l.map { (url: $0, varlik: nil as String?) }, goz) }
        }
        .photosPicker(isPresented: $fotoSec, selection: $fotolar, maxSelectionCount: 20, selectionBehavior: .ordered,
                      matching: nil, preferredItemEncoding: .current, photoLibrary: .shared())   // kimlik: Giden önizlemesi
        .onChange(of: fotolar) { _, l in
            guard !l.isEmpty else { return }
            fotolar = []
            Task {
                var u: [(url: URL, varlik: String?)] = []
                for p in l { if let f = try? await p.loadTransferable(type: WakeFoto.self) { u.append((url: f.url, varlik: p.itemIdentifier)) } }
                await WakeGonderici.gonder(u, goz)
                for x in u { try? FileManager.default.removeItem(at: x.url.deletingLastPathComponent()) }
            }
        }
        .fullScreenCover(item: $onizle) { o in
            WakeOnizleme(acik: o,
                         kaynak: kaynakVar(o.kayit) ? Optional({ kaynakAc(o.kayit) }) : nil,
                         son: {
                             onizle = nil
                             if o.sira { g.siradanCikar(o.kayit.id); return }
                             if o.kayit.yon == .giden { g.sil(o.kayit); return }   // yalnız listeden; kaynak kalır
                             Task {
                                 try? await Task.sleep(for: .milliseconds(450))  // kapak kapanınca soru
                                 silIste(o.kayit)
                             }
                         })
        }
        .sheet(item: $paylas) { o in
            if let u = o.url { WakePaylasSayfa(url: u).presentationDetents([.medium, .large]).ignoresSafeArea() }
        }
        .confirmationDialog(silinecek.map { String(localized: "\($0.ad) silinsin mi?") } ?? "", isPresented: Binding(
            get: { silinecek != nil }, set: { if !$0 { silinecek = nil } }), titleVisibility: .visible) {
            Button("Sil", role: .destructive) { if let k = silinecek { g.sil(k) } }
        }
        .task { g.siraYenile() }
        .modifier(DikeyYenile())
    }

    // Ana eylem (.pbtn): Fotoğraflar / Dosyalar seçimi. Liste uzasa da başparmak altında kalır.
    private var gonderDugmesi: some View {
        Menu {
            Button("Fotoğraflar", systemImage: "photo.on.rectangle") { fotoSec = true }
            Button("Dosyalar", systemImage: "folder") { dosyaSec = true }
        } label: {
            Label("PC'ye gönder", systemImage: "arrow.up")
        }
        .menuStyle(.button)
        .buttonStyle(.ana)
        .accessibilityHint(Text("Gönderilecekleri seç"))
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
    }

    // Önce uygulamada önizleme. Fotoğraflar'daki öğe geçici dosyaya çıkarılır. Gelen fotoğraf çıkarılamazsa
    // (izin yok, silinmiş, kimliksiz eski kayıt) Fotoğraflar açılır; diğerlerinde önizleme "Bulunamadı" der.
    private func onizleAc(_ k: WakeKayit) async {
        let dosyada = k.yon == .gelen && k.dosya != ""
        if !dosyada { onizle = WakeAcik(kayit: k, url: nil, bekliyor: true) }  // iCloud'dan inebilir: dokunuş hemen karşılık bulsun
        let u = await WakeKaynak.url(k)
        if u == nil, k.yon == .gelen, k.dosya == "" {
            onizle = nil
            try? await Task.sleep(for: .milliseconds(350))
            kaynakAc(k)
            return
        }
        guard dosyada || onizle?.id == k.id else { return }  // beklerken kapatıldıysa yeniden açma
        onizle = WakeAcik(kayit: k, url: u)
    }

    private func paylasAc(_ k: WakeKayit) async {
        if let u = await WakeKaynak.url(k) { paylas = WakeAcik(kayit: k, url: u) }
    }

    // Sıradaki (PC yokken bekleyen) öğe: veri panoda, geçici dosyaya yazılıp önizlenir.
    private func siraKayit(_ s: WakeSiraOge) -> WakeKayit { WakeKayit(id: s.id, ad: s.ad, boy: s.boy, zaman: Date(), yon: .giden) }
    private func siraAc(_ s: WakeSiraOge, paylasim: Bool = false) {
        let a = WakeAcik(kayit: siraKayit(s), url: WakeKaynak.siraURL(s), sira: true)
        if paylasim { if a.url != nil { paylas = a } } else { onizle = a }
    }

    private func kaynakVar(_ k: WakeKayit) -> Bool { k.yon == .gelen || k.varlik != nil }

    // Fotoğraflar'da aç (belirli öğeye herkese açık yol yok: uygulama açılır) / Dosyalar'da göster (klasör).
    private func kaynakAc(_ k: WakeKayit) {
        if k.dosya == "" || k.yon == .giden {
            if let f = URL(string: "photos-redirect://") { dis(f) }
        } else if let f = WakeKaynak.dosyalarURL() {
            dis(f)
        }
    }

    // Dosya: onaylı silme. Fotoğraflar'daki öğe: iOS kendi onayını sorar; vazgeçilirse kayıt kalır.
    private func silIste(_ k: WakeKayit) {
        guard k.dosya == "" else { silinecek = k; return }
        Task { if await WakeAlici.fotoSil(k.varlik) { g.sil(k) } }
    }

    // Alt başlık: PC yok / eşleşme yok / ağ kapalı / bağlı · son hız.
    private var durumYazi: String {
        if !pcVar { return L("PC yok") }
        let e = Demo.acik ? 200 : g.erisim
        if e == 401 || e == 403 { return L("eşleşme yok") }
        if e == 503 { return L("ağ kapalı") }
        let ad = depo.pcAd ?? L("bağlı")
        let h = g.canli.first?.hiz ?? g.kayitlar.first(where: { $0.hiz != nil })?.hiz
        return h.map { ad + " · " + WakeBicim.hiz($0) } ?? ad
    }

    // Giden: sıradakiler (PC yokken) + gidenler. Süren aktarım üstteki kartta.
    @ViewBuilder private var gidenGrubu: some View {
        let gitti = g.kayitlar.filter { $0.yon == .giden }
        if g.sirada.isEmpty && gitti.isEmpty {
            Bos(simge: "arrow.up.circle", ad: "Giden yok").padding(.top, 24)
        } else {
            ListeGrubu {
                ForEach(g.sirada) { s in
                    Button { siraAc(s) } label: {
                        WakeSatir(ad: s.ad, alt: WakeBicim.boyut(s.boy), sag: .sirada)
                    }
                    .buttonStyle(Bas(olcek: 0.98))
                    .contextMenu {
                        Button("Önizle", systemImage: "eye") { siraAc(s) }
                        Button("Paylaş", systemImage: "square.and.arrow.up") { siraAc(s, paylasim: true) }
                        Divider()
                        Button("Vazgeç", systemImage: "xmark", role: .destructive) { g.siradanCikar(s.id) }
                    }
                }
                ForEach(gitti.prefix(20)) { k in
                    Button { Task { await onizleAc(k) } } label: {
                        WakeSatir(ad: k.ad, alt: WakeBicim.kayit(k), sag: .dosya)
                    }
                    .buttonStyle(Bas(olcek: 0.98))
                    .contextMenu {
                        Button("Önizle", systemImage: "eye") { Task { await onizleAc(k) } }
                        if k.varlik != nil {
                            Button("Fotoğraflar'da aç", systemImage: "photo.on.rectangle") { kaynakAc(k) }
                        }
                        Button("Paylaş", systemImage: "square.and.arrow.up") { Task { await paylasAc(k) } }
                        Divider()
                        Button("Listeden kaldır", systemImage: "minus.circle") { g.sil(k) }
                    }
                }
            }
        }
    }

    // Gelen: Dosyalar'dakine dokununca önizleme; Fotoğraflar'a geçenin sağında foto simgesi.
    @ViewBuilder private var gelenGrubu: some View {
        let gelen = g.kayitlar.filter { $0.yon == .gelen }
        if gelen.isEmpty {
            Bos(simge: "arrow.down.circle", ad: "Gelen yok").padding(.top, 24)
        } else {
            ListeGrubu {
                ForEach(gelen.prefix(30)) { k in
                    let foto = k.dosya == ""
                    Button {
                        Task { await onizleAc(k) }
                    } label: {
                        WakeSatir(ad: k.ad, alt: WakeBicim.kayit(k), sag: foto ? .foto : .dosya)
                    }
                    .buttonStyle(Bas(olcek: 0.98))
                    .contextMenu {
                        Button("Önizle", systemImage: "eye") { Task { await onizleAc(k) } }
                        Button(foto ? L("Fotoğraflar'da aç") : L("Dosyalar'da göster"),
                               systemImage: foto ? "photo.on.rectangle" : "folder") { kaynakAc(k) }
                        Button("Paylaş", systemImage: "square.and.arrow.up") { Task { await paylasAc(k) } }
                        Divider()
                        Button("Sil", systemImage: "trash", role: .destructive) { silIste(k) }
                    }
                }
            }
        }
    }
}

// Açık öğe: kayıt + önizlenecek yerel dosya (Fotoğraflar'dakinde / gidende geçici kopya; nil: bulunamadı).
struct WakeAcik: Identifiable {
    let kayit: WakeKayit
    let url: URL?
    var sira = false
    var bekliyor = false
    var id: String { kayit.id }
}

enum WakeKaynak {
    // Dosyalar'daki öğe kendisi; Fotoğraflar'daki geçici kopya; yoksa nil.
    @MainActor static func url(_ k: WakeKayit) async -> URL? {
        if k.yon == .giden {
            if let v = k.varlik { return await WakeAlici.disaAktar(v) }
            var eski = false
            guard let b = k.yerImi, let u = try? URL(resolvingBookmarkData: b, bookmarkDataIsStale: &eski) else { return nil }
            let acik = u.startAccessingSecurityScopedResource()
            defer { if acik { u.stopAccessingSecurityScopedResource() } }
            return geciciKopya(u.lastPathComponent) { try FileManager.default.copyItem(at: u, to: $0) }
        }
        if let d = k.dosya, !d.isEmpty {
            let u = WakeAlici.klasor.appendingPathComponent(d)
            return FileManager.default.fileExists(atPath: u.path) ? u : nil
        }
        return await WakeAlici.disaAktar(k.varlik)
    }

    @MainActor static func siraURL(_ s: WakeSiraOge) -> URL? {
        guard let v = WakeSira.ogeVerisi(s.id) else { return nil }
        return geciciKopya(s.ad) { try v.write(to: $0) }
    }

    // Önizleme kopyası tek klasörde (her açılışta yenilenir).
    private static func geciciKopya(_ ad: String, _ yaz: (URL) throws -> Void) -> URL? {
        let fm = FileManager.default
        let k = fm.temporaryDirectory.appendingPathComponent("wake-giden", isDirectory: true)
        try? fm.removeItem(at: k)
        try? fm.createDirectory(at: k, withIntermediateDirectories: true)
        let h = k.appendingPathComponent(ad.isEmpty ? "dosya" : ad)
        do { try yaz(h); return h } catch { return nil }
    }

    // Dosyalar uygulamasında Helm › Wake klasörü.
    @MainActor static func dosyalarURL() -> URL? {
        let yol = WakeAlici.klasor.path.addingPercentEncoding(withAllowedCharacters: .urlPathAllowed) ?? ""
        return URL(string: "shareddocuments://" + yol)
    }
}

// Önizleme: tam ekran Quick Look + altta seçenekler. Gelen: kaynağında aç, paylaş, sil.
// Giden: (Fotoğraflar'dansa) Fotoğraflar'da aç, paylaş, listeden kaldır — kaynak silinmez.
private struct WakeOnizleme: View {
    let acik: WakeAcik
    let kaynak: (() -> Void)?
    let son: () -> Void
    @Environment(\.dismiss) private var kapat

    var body: some View {
        let giden = acik.kayit.yon == .giden
        let foto = acik.kayit.dosya == "" || giden
        NavigationStack {
            Group {
                if acik.bekliyor {
                    ProgressView().controlSize(.large).frame(maxWidth: .infinity, maxHeight: .infinity)
                } else if let u = acik.url {
                    WakeGorunum(url: u)
                } else {
                    ContentUnavailableView {
                        Label("Bulunamadı", systemImage: "questionmark.folder")
                    } description: {
                        Text(acik.kayit.ad).font(F.kod)
                    }
                    .foregroundStyle(T.gumus)
                }
            }
                .ignoresSafeArea(edges: .bottom)
                .navigationTitle(acik.kayit.ad)
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarLeading) {
                        Button("Kapat", systemImage: "xmark") { kapat() }
                    }
                    ToolbarItemGroup(placement: .bottomBar) {
                        if let kaynak {
                            Button(foto ? L("Fotoğraflar'da aç") : L("Dosyalar'da göster"),
                                   systemImage: foto ? "photo.on.rectangle" : "folder", action: kaynak)
                            Spacer()
                        }
                        if let u = acik.url {
                            ShareLink(item: u) { Label("Paylaş", systemImage: "square.and.arrow.up") }
                            Spacer()
                        }
                        if giden {
                            Button(acik.sira ? L("Vazgeç") : L("Listeden kaldır"), systemImage: "minus.circle", action: son)
                        } else {
                            Button("Sil", systemImage: "trash", role: .destructive, action: son)
                                .tint(T.tehlike)
                        }
                    }
                }
        }
    }
}

// Resim ve video yerel görünümle (güvenilir, hızlı); diğerleri Quick Look. Resim çözülemezse Quick Look'a düşer.
private struct WakeGorunum: View {
    let url: URL
    @State private var resim: UIImage?
    @State private var oynatici: AVPlayer?
    @State private var ql = false

    private var tur: UTType? { UTType(filenameExtension: url.pathExtension) }

    var body: some View {
        ZStack {
            if let oynatici {
                VideoPlayer(player: oynatici)
            } else if let resim {
                Image(uiImage: resim).resizable().scaledToFit()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                    .background(T.film)
            } else if ql || (tur?.conforms(to: .image) != true && tur?.conforms(to: .audiovisualContent) != true) {
                WakeQL(url: url)
            } else {
                ProgressView().controlSize(.large)
            }
        }
        .task(id: url) {
            if tur?.conforms(to: .audiovisualContent) == true {
                oynatici = AVPlayer(url: url)
            } else if tur?.conforms(to: .image) == true {
                let u = url
                let im = await Task.detached(priority: .userInitiated) { UIImage(contentsOfFile: u.path)?.preparingForDisplay() }.value
                if let im { resim = im } else { ql = true }
            }
        }
        .onDisappear { oynatici?.pause() }
    }
}

// Quick Look gömülü: kap denetleyicinin çocuğu olarak (doğrudan gömülünce boş kalabiliyor).
private struct WakeQL: UIViewControllerRepresentable {
    let url: URL
    func makeCoordinator() -> Kaynak { Kaynak(url) }
    func makeUIViewController(context: Context) -> UIViewController {
        let kap = UIViewController()
        let q = QLPreviewController()
        q.dataSource = context.coordinator
        kap.addChild(q)
        q.view.frame = kap.view.bounds
        q.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        kap.view.addSubview(q.view)
        q.didMove(toParent: kap)
        return kap
    }
    func updateUIViewController(_ c: UIViewController, context: Context) {}

    final class Kaynak: NSObject, QLPreviewControllerDataSource {
        let url: URL
        init(_ u: URL) { url = u }
        func numberOfPreviewItems(in controller: QLPreviewController) -> Int { 1 }
        func previewController(_ controller: QLPreviewController, previewItemAt index: Int) -> QLPreviewItem { url as NSURL }
    }
}

private struct WakePaylasSayfa: UIViewControllerRepresentable {
    let url: URL
    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: [url], applicationActivities: nil)
    }
    func updateUIViewController(_ c: UIActivityViewController, context: Context) {}
}

// Süren aktarım kartı (maket .pcard + Flighty fazı): başlık satırı + faz, dosya adı, iPhone ——●—— PC rotası,
// dev yüzde + MB + kalan süre. Gelen indirmenin ilerlemesi bilinmez: yüzde yerine dönen gösterge.
private struct WakeFazKarti: View {
    let c: WakeCanli
    let pc: String

    var body: some View {
        let giden = c.yon == .giden
        let ilerliyor = giden && c.giden > 0
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 8) {
                Label("Aktarım", systemImage: giden ? "arrow.up" : "arrow.down")
                    .font(F.dip.weight(.semibold))
                    .foregroundStyle(T.gumus)
                FazRozeti(metin: giden ? "Gidiyor" : "Geliyor", tur: .gidiyor)
                Spacer(minLength: 8)
                if ilerliyor { Text(WakeBicim.hiz(c.hiz)).font(F.kod).foregroundStyle(T.gumus) }
            }
            Text(c.ad)
                .font(F.levha)
                .foregroundStyle(T.murekkep)
                .lineLimit(1).truncationMode(.middle)
                .padding(.top, 12)
            WakeRota(sol: giden ? "iPhone" : pc, sag: giden ? pc : "iPhone", oran: giden ? c.oran : nil)
                .padding(.top, 14)
            HStack(alignment: .firstTextBaseline, spacing: 8) {
                if giden {
                    Text(c.oran.formatted(.percent.precision(.fractionLength(0))))
                        .font(.system(size: 44, weight: .semibold).monospacedDigit())
                        .foregroundStyle(T.murekkep)
                        .contentTransition(.numericText(value: c.oran))
                    Text(WakeBicim.boyut(c.giden) + " / " + WakeBicim.boyut(c.boy))
                        .font(F.sayiAlt).foregroundStyle(T.gumus)
                    Spacer(minLength: 8)
                    if let k = kalan { Text(k).font(F.sayiAlt).foregroundStyle(T.gumus) }
                } else {
                    ProgressView().controlSize(.regular).tint(T.vurguYazi)
                    Text(WakeBicim.boyut(c.boy)).font(F.sayiAlt).foregroundStyle(T.gumus)
                    Spacer(minLength: 0)
                }
            }
            .lineLimit(1)
            .padding(.top, 12)
        }
        .kartli()
        .accessibilityElement(children: .combine)
    }

    // "~12 sn": hız bilinince; sistem birim biçimi (dil kendiliğinden).
    private var kalan: String? {
        let h = c.hiz * 1_000_000
        guard c.giden > 0, h > 1 else { return nil }
        let s = Int((Double(c.boy - c.giden) / h).rounded(.up))
        return "~" + Duration.seconds(s).formatted(.units(allowed: [.hours, .minutes, .seconds], width: .narrow, maximumUnitCount: 1))
    }
}

// Rota (.route): iki uç + ince yol; dolu kısım vurgu, ucunda nokta. oran nil: belirsiz (yalnız uçlar).
private struct WakeRota: View {
    let sol: String
    let sag: String
    let oran: Double?

    var body: some View {
        HStack(spacing: 12) {
            Text(sol).font(F.altKalin).foregroundStyle(T.murekkep).lineLimit(1)
            GeometryReader { geo in
                let w = geo.size.width
                let o = CGFloat(oran ?? 0)
                ZStack(alignment: .leading) {
                    Capsule().fill(T.dolgu).frame(height: 3)
                    Capsule().fill(T.vurgu).frame(width: w * o, height: 3)
                    Circle().fill(T.vurgu).frame(width: 10, height: 10)
                        .offset(x: max(0, min(w - 10, w * o - 5)))
                        .opacity(oran == nil ? 0 : 1)
                }
                .frame(maxHeight: .infinity)
                .animation(.linear(duration: 0.2), value: o)
            }
            .frame(height: 12)
            Text(sag).font(F.altKalin).foregroundStyle(T.murekkep).lineLimit(1)
        }
        .accessibilityHidden(true)
    }
}

// Liste satırı (.cell): renkli karo + ad (ortadan kısalır) + alt satır + sağ öğe; en az 58 pt.
private struct WakeSatir: View {
    enum Sag { case sirada, dosya, foto }
    let ad: String
    let alt: String
    let sag: Sag

    var body: some View {
        HStack(spacing: 14) {
            RenkKaro(simge: WakeBicim.simge(ad), renk: WakeBicim.renk(ad))
            VStack(alignment: .leading, spacing: 2) {
                Text(ad).font(F.govde).foregroundStyle(T.murekkep).lineLimit(1).truncationMode(.middle)
                Text(alt).font(F.dip).foregroundStyle(T.gumus).lineLimit(1)
                    .contentTransition(.numericText())
            }
            .padding(.vertical, 10)
            Spacer(minLength: 8)
            switch sag {
            case .sirada:
                FazRozeti(metin: "Sırada", simge: "clock")
            case .dosya:
                Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(T.ikincil)
            case .foto:
                Image(systemName: "photo.on.rectangle").font(.system(size: 14)).foregroundStyle(T.gumus)
            }
        }
        .padding(.horizontal, 16)
        .frame(minHeight: 58)
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}

enum WakeBicim {
    static func boyut(_ b: Int64) -> String {
        let d = Double(b)
        if b < 1_000 { return "\(b) B" }
        if b < 1_000_000 { return String(format: "%.0f KB", d / 1e3) }
        if b < 1_000_000_000 { return String(format: b < 10_000_000 ? "%.1f MB" : "%.0f MB", d / 1e6) }
        return String(format: "%.2f GB", d / 1e9)
    }
    static func hiz(_ h: Double) -> String { h >= 100 ? "\(Int(h)) MB/s" : String(format: "%.1f MB/s", h) }
    static func once(_ z: Date) -> String {
        let s = (Demo.acik ? WakeDemo.simdi : Date()).timeIntervalSince(z)
        if s < 60 { return L("şimdi") }
        if s < 3600 { return String(localized: "\(Int(s / 60)) dk") }
        if s < 86400 { return String(localized: "\(Int(s / 3600)) sa") }
        if s < 172_800 { return L("dün") }
        return z.formatted(.dateTime.day().month(.abbreviated).locale(Locale.current))
    }
    static func kayit(_ k: WakeKayit) -> String {
        boyut(k.boy) + " · " + once(k.zaman) + (k.hiz.map { " · " + hiz($0) } ?? "")
    }
    static func canli(_ c: WakeCanli) -> String {
        hiz(c.hiz) + " · " + boyut(c.giden) + " / " + boyut(c.boy)
    }
    static func simge(_ ad: String) -> String {
        guard let t = UTType(filenameExtension: (ad as NSString).pathExtension) else { return "doc" }
        if t.conforms(to: .movie) { return "play.rectangle" }
        if t.conforms(to: .image) { return "photo" }
        if t.conforms(to: .audio) { return "waveform" }
        if t.conforms(to: .archive) { return "doc.zipper" }
        if t.conforms(to: .pdf) { return "doc.richtext" }
        return "doc"
    }
    // Karo rengi (maket: foto mor, video kırmızımsı, ses turuncu, diğer gri).
    static func renk(_ ad: String) -> Color {
        let t = UTType(filenameExtension: (ad as NSString).pathExtension)
        if t?.conforms(to: .movie) == true { return Color(uiColor: UIColor(hex: 0xD6455B)) }
        if t?.conforms(to: .image) == true { return Color(uiColor: UIColor(hex: 0x5B5BD6)) }
        if t?.conforms(to: .audio) == true { return T.turuncu }
        return Color(uiColor: UIColor(hex: 0x8A8A8E))
    }
}

// Ekran görüntüsü kapısı (-ekran wake): ağ yok, sabit saat; -durum bos boş listeler.
enum WakeDemo {
    static let simdi = Calendar.current.date(bySettingHour: 9, minute: 41, second: 0, of: Date())!
    @MainActor static func doldur(_ g: WakeGunluk) {
        guard Demo.durum != "bos" else { return }
        let gun: (Int, Int) -> Date = { geri, dk in simdi.addingTimeInterval(-Double(geri) * 86400 - Double(dk) * 60) }
        let l: [WakeKayit] = [
            WakeKayit(id: "g1", ad: "sunum-final.pdf", boy: 18_400_000, zaman: gun(0, 3), yon: .gelen, sure: 0.6, dosya: "sunum-final.pdf"),
            WakeKayit(id: "g2", ad: "ekran-0412.png", boy: 2_300_000, zaman: gun(0, 48), yon: .gelen, sure: 0.1, dosya: ""),
            WakeKayit(id: "d1", ad: "IMG_2231.HEIC", boy: 3_100_000, zaman: gun(0, 12), yon: .giden, sure: 0.12),
            WakeKayit(id: "d2", ad: "tatil-gun1.mov", boy: 412_000_000, zaman: gun(1, 30), yon: .giden, sure: 11),
            WakeKayit(id: "g3", ad: "kurgu-v3.mp4", boy: 260_000_000, zaman: gun(1, 90), yon: .gelen, sure: 7, dosya: ""),
            WakeKayit(id: "g4", ad: "notlar.txt", boy: 4_200, zaman: gun(2, 10), yon: .gelen, dosya: "notlar.txt"),
            WakeKayit(id: "d3", ad: "kayit-0311.m4a", boy: 9_800_000, zaman: gun(3, 5), yon: .giden, sure: 0.4),
            WakeKayit(id: "g5", ad: "proje.zip", boy: 310_000_000, zaman: gun(3, 50), yon: .gelen, sure: 8.5, dosya: "proje.zip"),
            WakeKayit(id: "g6", ad: "afis.jpg", boy: 140_000_000, zaman: gun(4, 20), yon: .gelen, dosya: ""),
            WakeKayit(id: "d4", ad: "IMG_2190.MOV", boy: 40_000_000, zaman: gun(4, 40), yon: .giden, sure: 1.1),
            WakeKayit(id: "g7", ad: "rapor.docx", boy: 60_000_000, zaman: gun(5, 15), yon: .gelen, dosya: "rapor.docx"),
            WakeKayit(id: "d5", ad: "ses-notu.m4a", boy: 230_000_000, zaman: gun(6, 25), yon: .giden, sure: 6),
        ]
        for k in l.sorted(by: { $0.zaman < $1.zaman }) { g.ekle(k) }
        if Demo.durum != "pcyok" {
            g.canliBas("c1", "klip-4k.mov", 820_000_000, .giden)
            g.ilerle("c1", 508_000_000)
            g.canliBas("c2", "tasarim.fig", 54_000_000, .gelen)
        }
        g.erisim = 200
    }
}
