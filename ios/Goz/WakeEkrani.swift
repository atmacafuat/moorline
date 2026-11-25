import AVKit
import PhotosUI
import QuickLook
import SwiftUI
import UniformTypeIdentifiers

// Wake sekmesi: PC'deki Wake sayfasının telefondaki karşılığı (goz/helm/wake.js).
// Sıra aynı: Gönder kartı (tekne + V izi), PC kartı (durum, Gelen/Giden, bu hafta), Giden, Gelen.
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
    @Published private(set) var canli: [WakeCanli] = []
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
            Telefon.ortak.bildir(tur: "dosya", baslik: "Telefondan dosya", metin: ad)
        }
        siraYenile()
    }

    func ekle(_ k: WakeKayit) {
        canli.removeAll { $0.id == k.id }
        kayitlar.removeAll { $0.id == k.id }
        kayitlar.insert(k, at: 0)
        if kayitlar.count > 300 { kayitlar.removeLast(kayitlar.count - 300) }  // ponytail: düz liste, haftalık grafik için yeter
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

    // Son 7 gün (bugün sonda): gün başına gelen ve giden bayt.
    var hafta: [(gun: Date, gelen: Int64, giden: Int64)] {
        let tk = Calendar.current
        let bugun = tk.startOfDay(for: Demo.acik ? WakeDemo.simdi : Date())
        return (0..<7).reversed().map { geri in
            let g = tk.date(byAdding: .day, value: -geri, to: bugun)!
            let o = kayitlar.filter { tk.isDate($0.zaman, inSameDayAs: g) }
            return (g, o.filter { $0.yon == .gelen }.reduce(0) { $0 + $1.boy },
                    o.filter { $0.yon == .giden }.reduce(0) { $0 + $1.boy })
        }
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

struct WakeEkrani: View {
    let goz: URL?
    @EnvironmentObject private var depo: Depo
    @ObservedObject private var g = WakeGunluk.ortak
    @State private var dosyaSec = false
    @State private var fotolar: [PhotosPickerItem] = []
    @State private var fotoSec = false
    @State private var onizle: WakeAcik?
    @State private var paylas: WakeAcik?
    @State private var silinecek: WakeKayit?
    @Environment(\.openURL) private var dis

    private var pcVar: Bool { Demo.acik ? Demo.durum != "pcyok" : goz != nil }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 16) {
                    WakeKahraman(dosya: { dosyaSec = true }, foto: { fotoSec = true })
                    WakePCKarti(pcAd: depo.pcAd ?? "PC", durum: durumMetni, gelen: sayi(.gelen), giden: sayi(.giden),
                                hafta: g.hafta, bos: g.kayitlar.isEmpty)
                    gidenKutusu
                    gelenKutusu
                }
                .padding(.horizontal, 20)
                .padding(.top, 8)
                .padding(.bottom, 24)
                .animation(H.yay, value: g.kayitlar)
                .animation(H.yay, value: g.canli.map(\.id))
            }
            .defaultScrollAnchor(Demo.acik && Demo.arg("kaydir") != nil ? .bottom : .top)   // ekran kapısı: listeler
            .zeminli()
            .navigationTitle("Wake")
            .navigationSubtitle(pcVar ? (depo.pcAd ?? L("Bağlı")) : L("PC yok"))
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

    private func sayi(_ y: WakeYon) -> Int { g.kayitlar.filter { $0.yon == y }.count }

    private var durumMetni: String {
        if !pcVar { return "PC yok" }
        let e = Demo.acik ? 200 : g.erisim
        if e == 401 || e == 403 { return "eşleşme yok" }
        if e == 503 { return "ağ kapalı" }
        let h = g.canli.first?.hiz ?? g.kayitlar.first(where: { $0.hiz != nil })?.hiz
        return h.map { "bağlı · " + WakeBicim.hiz($0) } ?? "bağlı"
    }

    // Giden: sürenler (ilerleme), sıradakiler (PC yokken), gidenler.
    private var gidenKutusu: some View {
        let canli = g.canli.filter { $0.yon == .giden }
        let gitti = g.kayitlar.filter { $0.yon == .giden }
        let n = canli.count + g.sirada.count + gitti.count
        return WakeKutu(ad: "Giden", sayi: n) {
            if n == 0 {
                WakeBos(gelen: false)
            } else {
                ForEach(canli, id: \.id) { c in WakeSatir(ad: c.ad, alt: WakeBicim.canli(c), oran: c.oran, sag: .halka) }
                ForEach(g.sirada) { s in
                    Button { siraAc(s) } label: {
                        WakeSatir(ad: s.ad, alt: WakeBicim.boyut(s.boy) + " · " + L("sırada"), oran: 0, sag: .sirada)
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
                        WakeSatir(ad: k.ad, alt: WakeBicim.kayit(k), oran: 1, sag: .tamam)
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

    // Gelen: inenler (üstte) + gelenler. Dosyalar'dakine dokununca önizleme.
    private var gelenKutusu: some View {
        let canli = g.canli.filter { $0.yon == .gelen }
        let gelen = g.kayitlar.filter { $0.yon == .gelen }
        return WakeKutu(ad: "Gelen", sayi: canli.count + gelen.count) {
            if canli.isEmpty && gelen.isEmpty {
                WakeBos(gelen: true)
            } else {
                ForEach(canli, id: \.id) { c in WakeSatir(ad: c.ad, alt: WakeBicim.boyut(c.boy), oran: 0, sag: .iniyor) }
                ForEach(gelen.prefix(30)) { k in
                    let foto = k.dosya == ""
                    Button {
                        Task { await onizleAc(k) }
                    } label: {
                        WakeSatir(ad: k.ad, alt: WakeBicim.kayit(k), oran: 1, sag: foto ? .foto : .dosya)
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
                                .tint(T.kirmizi)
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

// Gönder kartı: PC'deki Bırak kartının tekne + V izi çizimi; altında serif ad ve seçim.
private struct WakeKahraman: View {
    let dosya: () -> Void
    let foto: () -> Void
    @Environment(\.accessibilityReduceMotion) private var az
    @State private var girdi = false

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            ZStack {
                WakeIz()
                    .stroke(T.kartYazi.opacity(0.5), style: StrokeStyle(lineWidth: 1.4, lineCap: .round))
                    .scaleEffect(x: girdi ? 1 : 0.001, y: 1, anchor: UnitPoint(x: WakeGeo.kq / 640, y: 0.5))   // iz tekneden açılır
                    .opacity(girdi ? 1 : 0)
                WakeTekne()
                    .offset(x: girdi ? 0 : -40)
                    .opacity(girdi ? 1 : 0)
            }
            .aspectRatio(640.0 / 156.0, contentMode: .fit)
            .padding(.top, 18)
            .accessibilityHidden(true)
            HStack(alignment: .lastTextBaseline) {
                Text("Gönder").font(F.serif(34, .title))
                Spacer()
                Menu {
                    Button("Fotoğraflar", systemImage: "photo.on.rectangle", action: foto)
                    Button("Dosyalar", systemImage: "folder", action: dosya)
                } label: {
                    Label("Seç", systemImage: "plus")
                        .font(F.altKalin)
                        .padding(.horizontal, 14)
                        .frame(minHeight: 40)
                        .background(T.kartYazi.opacity(0.14), in: Capsule())
                }
                .accessibilityLabel("Gönderilecekleri seç")
            }
        }
        .foregroundStyle(T.kartYazi)
        .padding(.horizontal, 20)
        .padding(.bottom, 18)
        .background(T.kart, in: RoundedRectangle(cornerRadius: 24, style: .continuous))
        .onAppear {
            guard !girdi else { return }
            if az { girdi = true } else { withAnimation(.timingCurve(0.2, 0.9, 0.2, 1, duration: 0.8).delay(0.12)) { girdi = true } }
        }
    }
}

// PC'deki TEKNE çiziminin aynı geometrisi (viewBox 640×156, kq=404, cy=78, uc=140).
private enum WakeGeo {
    static let kq: CGFloat = 404, cy: CGFloat = 78, uc: CGFloat = 140
    static func olcek(_ r: CGRect) -> CGAffineTransform {
        let s = min(r.width / 640, r.height / 156)
        return CGAffineTransform(translationX: r.midX - 320 * s, y: r.midY - 78 * s).scaledBy(x: s, y: s)
    }
}

private struct WakeIz: Shape {
    func path(in r: CGRect) -> Path {
        let (kq, cy, uc) = (WakeGeo.kq, WakeGeo.cy, WakeGeo.uc)
        var p = Path()
        for (dy, yay) in [(46.0, 0.0), (58.0, 8.0), (30.0, -4.0)] as [(CGFloat, CGFloat)] {
            p.move(to: CGPoint(x: kq, y: cy - 14))
            p.addQuadCurve(to: CGPoint(x: uc, y: cy - 14 - dy), control: CGPoint(x: (kq + uc) / 2, y: cy - 14 - dy * 0.42 - yay))
            p.move(to: CGPoint(x: kq, y: cy + 14))
            p.addQuadCurve(to: CGPoint(x: uc, y: cy + 14 + dy), control: CGPoint(x: (kq + uc) / 2, y: cy + 14 + dy * 0.42 + yay))
        }
        p.move(to: CGPoint(x: kq - 6, y: cy)); p.addLine(to: CGPoint(x: uc + 60, y: cy))
        p.move(to: CGPoint(x: kq - 10, y: cy - 5)); p.addLine(to: CGPoint(x: uc + 110, y: cy - 9))
        p.move(to: CGPoint(x: kq - 10, y: cy + 5)); p.addLine(to: CGPoint(x: uc + 110, y: cy + 9))
        return p.applying(WakeGeo.olcek(r))
    }
}

private struct WakeTekne: View {
    var body: some View {
        Canvas { c, s in
            let t = WakeGeo.olcek(CGRect(origin: .zero, size: s))
            let (kq, cy) = (WakeGeo.kq, WakeGeo.cy)
            var govde = Path()
            govde.move(to: CGPoint(x: kq, y: cy - 20))
            govde.addLine(to: CGPoint(x: kq + 58, y: cy - 20))
            govde.addCurve(to: CGPoint(x: kq + 100, y: cy), control1: CGPoint(x: kq + 80, y: cy - 20), control2: CGPoint(x: kq + 94, y: cy - 9))
            govde.addCurve(to: CGPoint(x: kq + 58, y: cy + 20), control1: CGPoint(x: kq + 94, y: cy + 9), control2: CGPoint(x: kq + 80, y: cy + 20))
            govde.addLine(to: CGPoint(x: kq, y: cy + 20))
            govde.addQuadCurve(to: CGPoint(x: kq, y: cy - 20), control: CGPoint(x: kq - 4, y: cy))
            govde.closeSubpath()
            var guverte = Path()
            guverte.move(to: CGPoint(x: kq + 8, y: cy - 12))
            guverte.addLine(to: CGPoint(x: kq + 56, y: cy - 12))
            guverte.addCurve(to: CGPoint(x: kq + 84, y: cy), control1: CGPoint(x: kq + 70, y: cy - 12), control2: CGPoint(x: kq + 80, y: cy - 6))
            guverte.addCurve(to: CGPoint(x: kq + 56, y: cy + 12), control1: CGPoint(x: kq + 80, y: cy + 6), control2: CGPoint(x: kq + 70, y: cy + 12))
            guverte.addLine(to: CGPoint(x: kq + 8, y: cy + 12))
            let kamara = Path(roundedRect: CGRect(x: kq + 18, y: cy - 8, width: 30, height: 16), cornerRadius: 5)
            let cizgi = StrokeStyle(lineWidth: 1.6, lineCap: .round, lineJoin: .round)
            c.fill(govde.applying(t), with: .color(T.kartYazi.opacity(0.08)))
            c.stroke(govde.applying(t), with: .color(T.kartYazi), style: cizgi)
            c.stroke(guverte.applying(t), with: .color(T.kartYazi.opacity(0.55)), style: cizgi)
            c.fill(kamara.applying(t), with: .color(T.kirmizi))
        }
    }
}

// PC kartı: PC'deki telefon kartının aynası (ad, durum, Gelen/Giden) + bu hafta (gelen mürekkep, giden kırmızı).
private struct WakePCKarti: View {
    let pcAd: String
    let durum: String
    let gelen: Int
    let giden: Int
    let hafta: [(gun: Date, gelen: Int64, giden: Int64)]
    let bos: Bool
    @Environment(\.accessibilityReduceMotion) private var az
    @State private var boy = false

    // durum ham Türkçe gelir (hasPrefix mantığı için); gösterimde çevrilir.
    private var durumYazi: String {
        durum.hasPrefix("bağlı · ") ? L("bağlı") + String(durum.dropFirst("bağlı".count)) : L(durum)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 18) {
            HStack(alignment: .center, spacing: 16) {
                Image(systemName: "desktopcomputer")
                    .font(.system(size: 34, weight: .light))
                    .foregroundStyle(T.murekkep)
                    .frame(width: 64, height: 64)
                    .background(T.yuzey2, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                VStack(alignment: .leading, spacing: 3) {
                    Text(pcAd).font(F.levha).foregroundStyle(T.murekkep).lineLimit(1)
                    HStack(spacing: 6) {
                        Circle().fill(durum.hasPrefix("bağlı") ? T.kirmizi : T.ikincil).frame(width: 6, height: 6)
                        Text(durumYazi).font(F.kod).foregroundStyle(T.gumus).lineLimit(1)
                    }
                }
                Spacer(minLength: 0)
            }
            HStack(alignment: .bottom, spacing: 0) {
                sayac(gelen, "Gelen")
                sayac(giden, "Giden")
                Spacer(minLength: 8)
                VStack(alignment: .trailing, spacing: 0) {
                    HStack(alignment: .firstTextBaseline, spacing: 4) {
                        Text(toplam.0).font(F.serif(46, .largeTitle)).foregroundStyle(T.murekkep)
                        Text(toplam.1).font(F.serif(17, .title3)).foregroundStyle(T.gumus)
                    }
                    Text("bu hafta").font(F.minik).foregroundStyle(T.gumus)
                }
            }
            grafik
        }
        .padding(20)
        .kagit(24)
        .onAppear {
            guard !boy else { return }
            if az { boy = true } else { withAnimation(.timingCurve(0.2, 0.9, 0.2, 1, duration: 0.7).delay(0.2)) { boy = true } }
        }
    }

    private func sayac(_ n: Int, _ ad: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text("\(n)").font(F.mono(22, .title2, orta: true)).foregroundStyle(T.murekkep)
                .contentTransition(.numericText(value: Double(n)))
            Text(L(ad)).font(F.minik).foregroundStyle(T.gumus)
        }
        .frame(minWidth: 64, alignment: .leading)
    }

    private var toplam: (String, String) {
        let t = hafta.reduce(Int64(0)) { $0 + $1.gelen + $1.giden }
        let s = WakeBicim.boyut(t)
        let p = s.split(separator: " ")
        return p.count == 2 ? (String(p[0]), String(p[1])) : (s, "")
    }

    private var grafik: some View {
        let m = Double(max(hafta.map { $0.gelen + $0.giden }.max() ?? 0, 1))
        let gun = DateFormatter()
        gun.locale = Locale.current
        gun.dateFormat = "EEEEE"
        return HStack(alignment: .bottom, spacing: 8) {
            ForEach(Array(hafta.enumerated()), id: \.offset) { i, h in
                VStack(spacing: 6) {
                    GeometryReader { geo in
                        let yuk = geo.size.height
                        VStack(spacing: 3) {
                            Spacer(minLength: 0)
                            if h.giden > 0 { cubuk(T.kirmizi, max(3, yuk * Double(h.giden) / m)) }
                            cubuk(i == 6 ? T.murekkep : T.murekkep.opacity(0.35),
                                  bos ? 3 : max(3, yuk * Double(h.gelen) / m))
                        }
                        .scaleEffect(x: 1, y: boy ? 1 : 0.02, anchor: .bottom)
                        .animation(az ? nil : .timingCurve(0.2, 0.9, 0.2, 1, duration: 0.7).delay(Double(i) * 0.045), value: boy)
                    }
                    Text(gun.string(from: h.gun)).font(F.kod).foregroundStyle(i == 6 ? T.murekkep : T.gumus)
                }
            }
        }
        .frame(height: 120)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Bu hafta \(toplam.0) \(toplam.1)")
    }

    private func cubuk(_ c: Color, _ h: CGFloat) -> some View {
        RoundedRectangle(cornerRadius: 5, style: .continuous).fill(c).frame(height: h)
    }
}

// Liste kutusu: başlık + sayı, satırlar kağıt yüzeyde.
private struct WakeKutu<Icerik: View>: View {
    let ad: String
    let sayi: Int
    @ViewBuilder let icerik: Icerik

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Etiket(metin: ad, sag: "\(sayi)")
                .padding(.horizontal, 4)
                .padding(.bottom, 6)
            VStack(spacing: 0) { icerik }
                .padding(.vertical, 4)
                .kagit(20)
        }
    }
}

private struct WakeSatir: View {
    enum Sag { case halka, sirada, tamam, iniyor, dosya, foto }
    let ad: String
    let alt: String
    let oran: Double
    let sag: Sag

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: WakeBicim.simge(ad))
                .font(.system(size: 17, weight: .regular))
                .foregroundStyle(T.murekkep)
                .frame(width: 40, height: 40)
                .background(T.yuzey2, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            VStack(alignment: .leading, spacing: 3) {
                Text(ad).font(F.mono(14, .body)).foregroundStyle(T.murekkep).lineLimit(1).truncationMode(.middle)
                Text(alt).font(F.kod).foregroundStyle(T.gumus).lineLimit(1)
                    .contentTransition(.numericText())
            }
            Spacer(minLength: 8)
            sagTaraf
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 10)
        .contentShape(Rectangle())
        .transition(.asymmetric(insertion: .move(edge: .top).combined(with: .opacity), removal: .opacity))
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder private var sagTaraf: some View {
        switch sag {
        case .halka:
            ZStack {
                Circle().stroke(T.yuzey2, lineWidth: 2.5)
                Circle().trim(from: 0, to: oran).stroke(T.murekkep, style: StrokeStyle(lineWidth: 2.5, lineCap: .round))
                    .rotationEffect(.degrees(-90))
                    .animation(.linear(duration: 0.2), value: oran)
            }
            .frame(width: 26, height: 26)
        case .iniyor:
            ProgressView().controlSize(.small).tint(T.murekkep).frame(width: 26, height: 26)
        case .sirada:
            Image(systemName: "clock").foregroundStyle(T.gumus).frame(width: 26, height: 26)
        case .tamam:
            Image(systemName: "checkmark").font(.system(size: 14, weight: .semibold)).foregroundStyle(T.murekkep)
                .frame(width: 26, height: 26)
        case .dosya:
            Image(systemName: "chevron.right").font(.system(size: 13, weight: .semibold)).foregroundStyle(T.ikincil)
                .frame(width: 26, height: 26)
        case .foto:
            Image(systemName: "photo.on.rectangle").font(.system(size: 14)).foregroundStyle(T.gumus)
                .frame(width: 26, height: 26)
        }
    }
}

// Boş durum: PC'deki ince çizgi diliyle tek çizim + tek kelime.
private struct WakeBos: View {
    let gelen: Bool
    var body: some View {
        VStack(spacing: 10) {
            Canvas { c, s in
                let k = min(s.width / 190, s.height / 120)
                let t = CGAffineTransform(translationX: (s.width - 190 * k) / 2, y: 0).scaledBy(x: k, y: k)
                var p = Path(), kesik = Path()
                if gelen {
                    p.move(to: CGPoint(x: 150, y: 60)); p.addLine(to: CGPoint(x: 30, y: 22))
                    p.move(to: CGPoint(x: 150, y: 60)); p.addLine(to: CGPoint(x: 30, y: 98))
                    kesik.move(to: CGPoint(x: 150, y: 60)); kesik.addLine(to: CGPoint(x: 70, y: 44))
                    kesik.move(to: CGPoint(x: 150, y: 60)); kesik.addLine(to: CGPoint(x: 70, y: 76))
                } else {
                    p.move(to: CGPoint(x: 40, y: 60)); p.addLine(to: CGPoint(x: 150, y: 30))
                    p.move(to: CGPoint(x: 40, y: 60)); p.addLine(to: CGPoint(x: 150, y: 90))
                    kesik.move(to: CGPoint(x: 40, y: 60)); kesik.addLine(to: CGPoint(x: 122, y: 47))
                    kesik.move(to: CGPoint(x: 40, y: 60)); kesik.addLine(to: CGPoint(x: 122, y: 73))
                }
                var oz = Path()
                let x: CGFloat = gelen ? 174 : 26, yon: CGFloat = gelen ? -1 : 1
                oz.move(to: CGPoint(x: x, y: 60))
                oz.addCurve(to: CGPoint(x: x + yon * 28, y: 70), control1: CGPoint(x: x + yon * 6, y: 68), control2: CGPoint(x: x + yon * 16, y: 70))
                oz.addLine(to: CGPoint(x: x + yon * 28, y: 50))
                oz.addCurve(to: CGPoint(x: x, y: 60), control1: CGPoint(x: x + yon * 16, y: 50), control2: CGPoint(x: x + yon * 6, y: 52))
                c.stroke(p.applying(t), with: .color(T.ikincil), lineWidth: 1.2)
                c.stroke(kesik.applying(t), with: .color(T.ikincil), style: StrokeStyle(lineWidth: 1.2, dash: [2, 5]))
                c.fill(oz.applying(t), with: .color(gelen ? T.ikincil : T.kirmizi))
            }
            .frame(height: 84)
            .accessibilityHidden(true)
            Text(gelen ? L("Gelen yok") : L("Giden yok")).font(F.altKalin).foregroundStyle(T.gumus)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 20)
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
