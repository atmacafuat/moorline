import SwiftUI
import UIKit
import os

struct Bolum: Codable, Hashable {
    var baslik: String?, ne: String?, kanca: String?, gorsel: String?
    var anlatim: String?, neden: String?, fikir: String?
    var konu: String?, dogru: String?, yarar: String?, bicim: String?, istek: String?
}

struct Inc: Codable, Identifiable, Hashable {
    var id: String
    var tarih: String?
    var tur: String?
    var kanal: String?
    var baslik: String?
    var url: String?
    var oge: String?
    var kare: Int?
    var etiketler: [String]?
    var uzun: Bool?
    var dogrulaniyor: Bool?
    var bolum: Bolum?
    var geri: String?
    var hafif: Bool?          // veri tasarrufuyla incelendi (Tam incele anlamlı)
    var yeni: Bool?           // v10 okunmamış
    var kaynak: String?       // telefon | chrome | pc
    var parti: String?
    var sorular: [Soru]?

    // "2026-10-29T19:42:07"
    private var p: [Character] { Array(tarih ?? "") }
    var saat: String { p.count >= 16 ? String(p[11..<16]) : "" }
    var gun: String { p.count >= 16 ? "\(String(p[8..<10])).\(String(p[5..<7])) \(saat)" : "" }
    var ad: String { kanal?.isEmpty == false ? kanal! : "Göz" }
    var baslikMetni: String { baslik ?? bolum?.baslik ?? "" }
    var altSatir: String? {
        [bolum?.yarar, bolum?.fikir].compactMap { $0 }.first { !$0.isEmpty }
    }
    // Gün başlığı: Bugün / Dün / gg.aa (yerel saate göre).
    var gunBasligi: String {
        guard p.count >= 10 else { return "" }
        let f = DateFormatter(); f.dateFormat = "yyyy-MM-dd"
        let g = String(p[0..<10]), cal = Calendar.current
        if g == f.string(from: Date()) { return L("Bugün") }
        if let d = cal.date(byAdding: .day, value: -1, to: Date()), g == f.string(from: d) { return L("Dün") }
        return "\(String(p[8..<10])).\(String(p[5..<7]))"
    }
    var geriSimge: String? {
        switch geri { case "ilham": "lightbulb.fill"; case "yarar": "checkmark.seal.fill"; case "yanlis": "xmark.circle.fill"; default: nil }
    }
    var rozet: String? { tur == "Makale" || tur == "Repo" ? tur : (uzun == true ? "uzun" : nil) }
    var kareSayisi: Int { max(1, min(kare ?? 1, 10)) }
    // PC 6 kare çıkarır; telefon yalnız ilkini ve sonunu indirir/saklar.
    var telefonKareleri: [Int] { kareSayisi > 1 ? [1, kareSayisi] : [1] }
    // Arama: başlık, kanal ve tüm bölüm metinleri.
    var samanlik: String {
        let b = bolum
        return ([baslik, kanal] + [b?.baslik, b?.ne, b?.kanca, b?.gorsel, b?.anlatim, b?.neden,
                                   b?.fikir, b?.konu, b?.dogru, b?.yarar, b?.bicim]).compactMap { $0 }.joined(separator: "\n")
    }
}

struct Hata: Codable, Identifiable, Hashable {
    var id: String
    var oge: String?
    var url: String?
    var sebep: String?
    var tarih: String?
    var eylem: String?   // v9: tek cümlelik yönlendirme
    var alan: String {
        let h = URL(string: url ?? "")?.host ?? url ?? ""
        return h.hasPrefix("www.") ? String(h.dropFirst(4)) : h
    }
}

struct IncKap: Codable {
    var incelemeler: [Inc]
    var hatalar: [Hata]?
}

struct Orn: Codable, Hashable { var ad: String; var sayi: Int }
struct Gon: Codable, Hashable { var tarih: String?; var ne: String?; var id: String }
struct Profil: Codable {
    var toplam: Int?
    var oruntuler: [Orn]?
    var gonderilenler: [Gon]?
    var kanallar: [Orn]?   // v9: en çok gönderilen 5 kanal
}

struct Soru: Codable, Hashable { var soru: String?; var cevap: String?; var tarih: String? }

struct Is: Codable, Identifiable, Hashable {
    var id: String
    var proje: String
    var tarih: String?
    var metin: String
    var inceleme: String?
    var yapildi: Bool?
}
struct IsKap: Codable { var projeler: [String]?; var isler: [Is]? }
struct Ozet: Codable, Equatable { var tarih: String?; var metin: String? }

struct DetayId: Hashable { let id: String }

// PC'den gelen veriler; son başarılı yanıt Application Support/GozVeri'de durur (Yer).
// Telefonda tüm arşiv çevrimdışı kalır: tüm incelemeler + tüm kareleri; bayt tavanı Yer.tavan (gidenlerle ortak).
@MainActor
final class Depo: ObservableObject {
    static let enCokInceleme = 5000    // yalnız güvenlik sınırı (metin); asıl tavan bayt
    static let enCokIs = 1000
    static let sabitProjeler = ["Shorts fabrikası", "Eskiler", "Göz", "MineDesk", "Flux", "TelKam", "SleeveWide", "Genel"]

    @Published var incelemeler: [Inc] = [] { didSet { eslesme = Dictionary(incelemeler.compactMap { i in i.oge.map { ($0, i) } }, uniquingKeysWith: { a, _ in a }) } }
    @Published var hatalar: [Hata] = []
    @Published var profil: Profil?
    @Published var isler: [Is] = []
    @Published var projeler: [String] = Depo.sabitProjeler
    @Published var ozet: Ozet?
    @Published var son: Date?   // önbelleğin son tazelendiği an (bayat işareti için)
    @Published var taban: URL?
    @Published var pcAd: String?
    @Published private(set) var eslesme: [String: Inc] = [:]
    @Published var canli: Canli?   // v10 /canli; PC yokken son kayıtlı hal
    var canliSuruyor = false
    // Öğenin son bilinen bitmiş durumu (hazır/tekrar/hata/iptal); /canli yalnız son partinin öğelerini verir.
    var ogeSon: [String: PartiOge] = [:]
    var akis = false          // İkinci ekran / Kamera açık: arşiv indirme durur
    private var indiriyor = false

    static func dosya(_ ad: String) -> URL { Yer.goz.appendingPathComponent(ad) }
    static func yaz<V: Encodable>(_ v: V, _ ad: String) {
        if let d = try? JSONEncoder().encode(v) { try? d.write(to: dosya(ad), options: .atomic) }
    }

    init() {
        let dec = JSONDecoder()
        let yol = Self.dosya("incelemeler.json")
        if let d = try? Data(contentsOf: yol), let k = try? dec.decode(IncKap.self, from: d) {
            incelemeler = k.incelemeler
            hatalar = k.hatalar ?? []
            eslesme = Dictionary(k.incelemeler.compactMap { i in i.oge.map { ($0, i) } }, uniquingKeysWith: { a, _ in a })
            son = (try? FileManager.default.attributesOfItem(atPath: yol.path))?[.modificationDate] as? Date
        }
        if let d = try? Data(contentsOf: Self.dosya("profil.json")) { profil = try? dec.decode(Profil.self, from: d) }
        if let d = try? Data(contentsOf: Self.dosya("isler.json")), let k = try? dec.decode(IsKap.self, from: d) {
            isler = k.isler ?? []
            if let p = k.projeler, !p.isEmpty { projeler = p }
        }
        if let d = try? Data(contentsOf: Self.dosya("ozet.json")) { ozet = try? dec.decode(Ozet.self, from: d) }
        if let d = try? Data(contentsOf: Self.dosya("canli.json")) { canli = try? dec.decode(Canli.self, from: d) }
        if let d = try? Data(contentsOf: Self.dosya("ogeson.json")) { ogeSon = (try? dec.decode([String: PartiOge].self, from: d)) ?? [:] }
    }

    // Yerel değişiklikten sonra inceleme önbelleğini yeniden yazar (tavanlı).
    func incelemeleriYaz() {
        Self.yaz(IncKap(incelemeler: Array(incelemeler.sorted { ($0.tarih ?? "") > ($1.tarih ?? "") }.prefix(Self.enCokInceleme)),
                        hatalar: hatalar.isEmpty ? nil : Array(hatalar.prefix(Self.enCokInceleme))), "incelemeler.json")
    }

    func yenile() async {
        guard let taban else { return }
        let dec = JSONDecoder()
        var tut = Set<String>()   // diskte kalacak kareler ("id_n": ilk ve son)
        var tam = false           // inceleme listesi geldi: listede olmayan kare silinebilir
        if let d = await Gonderici.al("incelemeler", taban), let k = try? dec.decode(IncKap.self, from: d) {
            if k.incelemeler != incelemeler { incelemeler = k.incelemeler }
            hatalar = k.hatalar ?? []
            for i in k.incelemeler { for n in i.telefonKareleri { tut.insert("\(i.id)_\(n)") } }
            tam = true
            incelemeleriYaz()
            son = Date()
        }
        if let d = await Gonderici.al("profil", taban), let p = try? dec.decode(Profil.self, from: d) {
            profil = p
            var kes = p
            kes.gonderilenler = p.gonderilenler.map { Array($0.prefix(Self.enCokInceleme)) }
            Self.yaz(kes, "profil.json")
            tut.formUnion((kes.gonderilenler ?? []).map { "\($0.id)_1" })
        }
        await yenileIsler()
        if let d = await Gonderici.al("ozet", taban), let o = try? dec.decode(Ozet.self, from: d) {
            ozet = (o.metin ?? "").isEmpty ? nil : o
            if ozet != nil { Self.yaz(o, "ozet.json") } else { try? FileManager.default.removeItem(at: Self.dosya("ozet.json")) }
        }
        if tam {
            let t = tut
            await Task.detached(priority: .utility) { Kareler.ayikla(t); Yer.sigdir() }.value
        }
        Task { await arsiviIndir() }
    }

    // Arşivi çevrimdışı tutar: eksik kareleri yeniden eskiye 4'erli partilerle indirir.
    // Yalnız uygulama açıkken (yenile'den), PC bağlıyken, akış yokken; tavanın %90'ına gelince durur.
    func arsiviIndir() async {
        guard !indiriyor, !Demo.acik, taban != nil else { return }
        indiriyor = true
        defer { indiriyor = false }
        let sira = incelemeler.sorted { ($0.tarih ?? "") > ($1.tarih ?? "") }
            .flatMap { i in i.telefonKareleri.map { "\(i.id)_\($0)" } }
        let eksik: [String] = await Task.detached(priority: .utility) { () -> [String] in
            let var_ = Kareler.diskte()
            return sira.filter { !var_.contains($0) && !Kareler.olmayan($0) }
        }.value
        var indi = 0
        for bas in stride(from: 0, to: eksik.count, by: 4) {
            guard let t = taban, !akis, !Task.isCancelled else { break }
            if bas % 40 == 0, await Task.detached(priority: .utility, operation: { Yer.kullanilan() }).value > Yer.tavan * 9 / 10 { break }
            let parti = Array(eksik[bas..<min(bas + 4, eksik.count)])
            let sonuc: [(String, Bool)] = await withTaskGroup(of: (String, Bool).self) { g in
                for a in parti {
                    g.addTask {
                        let ok = await Kareler.indir(a, t)
                        return (a, ok)
                    }
                }
                return await g.reduce(into: [(String, Bool)]()) { $0.append($1) }
            }
            let olmadi: [String] = sonuc.filter { !$0.1 }.map(\.0)
            // Hepsi düştüyse PC'yi yokla: yoksa dur (sonra yeniden), varsa düşenler PC'de yok sayılır.
            if olmadi.count == sonuc.count, await Gonderici.durum(t) == nil { break }
            Kareler.yokSay(olmadi)
            indi += sonuc.count - olmadi.count
        }
        if indi > 0 { await Task.detached(priority: .utility) { Yer.sigdir() }.value }
    }

    func yenileIsler() async {
        guard let taban, let d = await Gonderici.al("isler", taban),
              let k = try? JSONDecoder().decode(IsKap.self, from: d) else { return }
        isler = k.isler ?? []
        if let p = k.projeler, !p.isEmpty { projeler = p }
        Self.yaz(IsKap(projeler: projeler, isler: Array(isler.prefix(Self.enCokIs))), "isler.json")
    }

    // İyimser geri bildirim; başarısızsa geri alır. Önbelleği de günceller.
    func geriVer(_ id: String, _ tur: String) async {
        guard let taban, let k = incelemeler.firstIndex(where: { $0.id == id }) else { return }
        let eski = incelemeler[k].geri
        func koy(_ v: String?) {
            guard let j = incelemeler.firstIndex(where: { $0.id == id }) else { return }
            incelemeler[j].geri = v
            incelemeleriYaz()
        }
        koy(tur)
        if !(await Gonderici.postJson("geri", taban, ["id": id, "tur": tur])) { koy(eski) }
    }

    func bul(_ id: String) -> Inc? { incelemeler.first { $0.id == id } }
    func hata(_ oge: String) -> Hata? { hatalar.first { $0.oge == oge } }
}

// Kareler: bellek + disk (GozVeri/kare/<id>_<n>.jpg). Telefon yalnız ilk ve son kareyi tutar (Inc.telefonKareleri);
// tüm arşivinki iner (Depo.arsiviIndir), tavan Yer.sigdir.
enum Kareler {
    private static let bellek: NSCache<NSString, UIImage> = {
        let c = NSCache<NSString, UIImage>()
        c.countLimit = 40
        return c
    }()
    static let dizin: URL = {
        let d = Yer.goz.appendingPathComponent("kare", isDirectory: true)
        try? FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        return d
    }()
    // Bu oturumda PC'nin 404 verdiği kareler: yeniden istenmez.
    private static let kilit = NSLock()
    private static var yok = Set<String>()
    static func olmayan(_ a: String) -> Bool { kilit.lock(); defer { kilit.unlock() }; return yok.contains(a) }

    static func yukle(_ id: String, _ n: Int, _ taban: URL?) async -> UIImage? {
        let anahtar = "\(id)_\(n)"
        if let im = bellek.object(forKey: anahtar as NSString) { return im }
        if Demo.acik { let im = Demo.kare(id, n); bellek.setObject(im, forKey: anahtar as NSString); return im }
        let yol = dizin.appendingPathComponent(anahtar + ".jpg")
        if let d = try? Data(contentsOf: yol), let im = UIImage(data: d) {
            bellek.setObject(im, forKey: anahtar as NSString)
            return im
        }
        guard let taban, let d = await Gonderici.al("kare/\(id)/\(n)", taban), let im = UIImage(data: d) else { return nil }
        try? d.write(to: yol, options: .atomic)
        bellek.setObject(im, forKey: anahtar as NSString)
        return im
    }

    // Arşiv indirme: çözmeden diske yazar (görüntü kodlama/çözme yok).
    static func indir(_ anahtar: String, _ taban: URL) async -> Bool {
        guard let s = anahtar.lastIndex(of: "_") else { return false }
        let yol = "kare/\(anahtar[..<s])/\(anahtar[anahtar.index(after: s)...])"
        guard let d = await Gonderici.al(yol, taban), !d.isEmpty else { return false }
        return (try? d.write(to: dizin.appendingPathComponent(anahtar + ".jpg"), options: .atomic)) != nil
    }
    static func yokSay(_ l: [String]) { kilit.lock(); yok.formUnion(l); kilit.unlock() }

    // Diskteki kare anahtarları ("id_n").
    static func diskte() -> Set<String> {
        let l = (try? FileManager.default.contentsOfDirectory(atPath: dizin.path)) ?? []
        return Set(l.filter { $0.hasSuffix(".jpg") }.map { String($0.dropLast(4)) })
    }

    // İnceleme listesinde olmayan ya da ara kare (ilk/son değil) dosyalarını siler.
    static func ayikla(_ tut: Set<String>) {
        let fm = FileManager.default
        for ad in (try? fm.contentsOfDirectory(atPath: dizin.path)) ?? [] where !tut.contains((ad as NSString).deletingPathExtension) {
            try? fm.removeItem(at: dizin.appendingPathComponent(ad))
        }
    }

    // Ayarlar › Temizle.
    static func bosalt() {
        bellek.removeAllObjects()
        let fm = FileManager.default
        for ad in (try? fm.contentsOfDirectory(atPath: dizin.path)) ?? [] { try? fm.removeItem(at: dizin.appendingPathComponent(ad)) }
    }
}

// Göz'ün telefonda sakladığı her şey: inceleme önbelleği (GozVeri: json + kare) + Sira dosyaları (giden + sıradaki).
// Tavan 100 MB yalnız bunları kapsar (paket ve diğer modüller hariç); aşılınca en eskiden silinir, sıradaki öğeye dokunulmaz.
enum Yer {
    static let tavan = 100 * 1024 * 1024
    private static let log = Logger(subsystem: "\(Kimlik.onek).goz", category: "yer")

    // Application Support/GozVeri: iOS disk daralınca kendiliğinden silmez (Caches siler); iCloud yedeğine girmez (PC'den yeniden iner).
    static let goz: URL = {
        let fm = FileManager.default
        var d = fm.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("GozVeri", isDirectory: true)
        do { try fm.createDirectory(at: d, withIntermediateDirectories: true) } catch { log.error("GozVeri kurulamadı: \(error.localizedDescription, privacy: .public)") }
        var v = URLResourceValues()
        v.isExcludedFromBackup = true
        do { try d.setResourceValues(v) } catch { log.error("yedek dışı işaretlenemedi: \(error.localizedDescription, privacy: .public)") }
        tasi(fm.urls(for: .cachesDirectory, in: .userDomainMask)[0].appendingPathComponent("Goz", isDirectory: true), d)
        return d
    }()

    // Eski Caches/Goz → GozVeri, öğe öğe yeniden adlandırma (aynı birim, kopya yok). Hedefte varsa hedef yenidir, eski atılır;
    // taşınamayan yerinde kalır, günlüğe yazılır ve sonraki açılışta yeniden denenir. Eski klasör yalnız boşalınca silinir.
    static func tasi(_ eski: URL, _ yeni: URL) {
        let fm = FileManager.default
        guard fm.fileExists(atPath: eski.path) else { return }
        let l: [URL]
        do { l = try fm.contentsOfDirectory(at: eski, includingPropertiesForKeys: [.isDirectoryKey]) }
        catch { log.error("eski önbellek okunamadı: \(error.localizedDescription, privacy: .public)"); return }
        for u in l {
            let h = yeni.appendingPathComponent(u.lastPathComponent)
            let klasor = (try? u.resourceValues(forKeys: [.isDirectoryKey]))?.isDirectory == true
            if fm.fileExists(atPath: h.path) {
                if klasor { tasi(u, h) } else { try? fm.removeItem(at: u) }
                continue
            }
            do { try fm.moveItem(at: u, to: h) }
            catch { log.error("taşınamadı \(u.lastPathComponent, privacy: .public): \(error.localizedDescription, privacy: .public)") }
        }
        if (try? fm.contentsOfDirectory(atPath: eski.path))?.isEmpty == true { try? fm.removeItem(at: eski) }
    }

    static func boyut(_ u: URL) -> Int {
        (try? u.resourceValues(forKeys: [.fileSizeKey]))?.fileSize ?? 0
    }

    // Ayarlar satırı ve tavan için: (incelemeler: json + kare, gidenler, sıradakiler) bayt.
    struct Olcum { var inceleme = 0, giden = 0, sira = 0; var toplam: Int { inceleme + giden + sira } }
    static func olc() -> Olcum {
        var o = Olcum()
        let fm = FileManager.default
        for ad in (try? fm.contentsOfDirectory(atPath: goz.path)) ?? [] where ad.hasSuffix(".json") { o.inceleme += boyut(goz.appendingPathComponent(ad)) }
        for ad in (try? fm.contentsOfDirectory(atPath: Kareler.dizin.path)) ?? [] { o.inceleme += boyut(Kareler.dizin.appendingPathComponent(ad)) }
        for g in Sira.oku() {
            let b = [g.dosya, g.kucuk].compactMap { $0 }.reduce(0) { $0 + boyut(Sira.dosyaURL($1)) }
            if g.durum == "gitti" { o.giden += b } else { o.sira += b }
        }
        return o
    }
    static func kullanilan() -> Int { olc().toplam }

    // Tavanı aşınca en eskiden siler: kareler (kimlik = inceleme anı, yyyyMMdd-HHmmss) ve gidenlerin fotoğraf aslı,
    // sonra küçük resmi, tek zaman çizgisinde. Kayıt (metin) kalır; sıradakiler hiç silinmez.
    static func sigdir() {
        var toplam = kullanilan()
        guard toplam > tavan else { return }
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX"); f.dateFormat = "yyyyMMdd-HHmmss"
        enum Aday { case kare(URL), giden(String, String) }   // giden: öğe id, dosya adı
        var adaylar: [(t: Date, b: Int, a: Aday)] = []
        for ad in (try? FileManager.default.contentsOfDirectory(atPath: Kareler.dizin.path)) ?? [] {
            let u = Kareler.dizin.appendingPathComponent(ad)
            let t = f.date(from: String(ad.prefix(15))) ?? .distantPast
            adaylar.append((t: t, b: boyut(u), a: Aday.kare(u)))
        }
        for g in Sira.oku() where g.durum == "gitti" {
            // aynı andaki asıl, küçükten önce gider
            if let d = g.dosya { adaylar.append((t: g.tarih, b: boyut(Sira.dosyaURL(d)), a: Aday.giden(g.id, d))) }
            if let k = g.kucuk { adaylar.append((t: g.tarih.addingTimeInterval(0.001), b: boyut(Sira.dosyaURL(k)), a: Aday.giden(g.id, k))) }
        }
        var giden: [String: Set<String>] = [:]
        for a in adaylar.sorted(by: { $0.t < $1.t }) {
            guard toplam > tavan else { break }
            switch a.a {
            case .kare(let u): try? FileManager.default.removeItem(at: u)
            case .giden(let id, let ad): giden[id, default: []].insert(ad)
            }
            toplam -= a.b
        }
        guard !giden.isEmpty else { return }
        Sira.degistir { l in
            for i in l.indices {
                guard l[i].durum == "gitti", let s = giden[l[i].id] else { continue }
                if let d = l[i].dosya, s.contains(d) { l[i].dosya = nil }
                if let k = l[i].kucuk, s.contains(k) { l[i].kucuk = nil }
            }
        }
        giden.values.joined().forEach { try? FileManager.default.removeItem(at: Sira.dosyaURL($0)) }
    }
}

struct Kare: View {
    @EnvironmentObject private var depo: Depo
    let id: String
    var n: Int = 1
    var doldur = true
    var fon: Color = T.yuzey2
    @State private var im: UIImage?

    var body: some View {
        ZStack {
            fon
            if let im {
                Image(uiImage: im).resizable()
                    .aspectRatio(contentMode: doldur ? .fill : .fit)
                    .clipShape(RoundedRectangle(cornerRadius: doldur ? 0 : 12, style: .continuous))
                    .transition(.opacity)
            }
        }
        .animation(.easeOut(duration: 0.2), value: im == nil)
        .task(id: "\(id)_\(n)_\(depo.taban != nil)") {
            if let y = await Kareler.yukle(id, n, depo.taban) { im = y }
        }
        .accessibilityHidden(true)
    }
}
