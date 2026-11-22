import Foundation
import UIKit

struct Oge: Codable, Identifiable, Equatable {
    var id: String
    var tur: String          // link | foto | video
    var dosya: String?       // sıra klasöründeki dosya adı
    var kucuk: String?       // küçük resim dosya adı
    var url: String?
    var ad: String?
    var tarih: Date
    var durum: String        // bekliyor | gitti
    var istek: String? = nil // Fuat'ın notu: inceleme buna odaklanır (X-Not)
    var parti: String? = nil // aynı paylaşım oturumu tek parti (X-Parti); yoksa gönderim çağrısı başına
    var gonderilen: Int64? = nil // yüklenen bayt (ilerleme); nil değilse en az bir kez denendi → önce HEAD
    var arka: Date? = nil    // arka plan oturumuna verildiği an (yolda); bitince/hata olunca temizlenir
}

enum Sira {
    // Sideloadly ücretsiz hesapta grup adını hesaba göre yeniden yazar (ör. sonuna ekip kimliği);
    // gerçek adı paketteki imza profilinden (embedded.mobileprovision) okuruz, yoksa yazdığımız ad.
    private static let imza: [String: Any]? = {
        guard let u = Bundle.main.url(forResource: "embedded", withExtension: "mobileprovision"),
              let d = try? Data(contentsOf: u),
              let bas = d.range(of: Data("<?xml".utf8)),
              let son = d.range(of: Data("</plist>".utf8), in: bas.lowerBound..<d.endIndex)
        else { return nil }
        return try? PropertyListSerialization.propertyList(from: d[bas.lowerBound..<son.upperBound], format: nil) as? [String: Any]
    }()
    static let grup: String = {
        guard let e = imza?["Entitlements"] as? [String: Any],
              let g = (e["com.apple.security.application-groups"] as? [String])?.first
        else { return "group.com.atmacafuat.goz" }
        return g
    }()
    // İmza bitişi (ücretsiz hesapta 7 gün); profil yoksa nil.
    static let bitis: Date? = imza?["ExpirationDate"] as? Date

    // Grup yoksa (imza sorunu) uygulamanın kendi klasörüne düşer; o zaman uzantı ile paylaşım olmaz.
    static let grupVar = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: grup) != nil
    static let kok: URL = {
        let fm = FileManager.default
        let taban = fm.containerURL(forSecurityApplicationGroupIdentifier: grup)
            ?? fm.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        let k = taban.appendingPathComponent("Goz", isDirectory: true)
        try? fm.createDirectory(at: k, withIntermediateDirectories: true)
        return k
    }()

    static var json: URL { kok.appendingPathComponent("sira.json") }
    static func dosyaURL(_ ad: String) -> URL { kok.appendingPathComponent(ad) }

    // Uygulama ve uzantı PC'ye aynı kimlikle gitmeli; grup yoksa kimlik panoda ortak tutulur.
    static var cihaz: String {
        if !grupVar, let s = Kopru.kimlik.string, !s.isEmpty { return s }
        let u = kok.appendingPathComponent("cihaz.txt")
        var s = (try? String(contentsOf: u, encoding: .utf8)) ?? ""
        if s.isEmpty { s = UUID().uuidString; try? s.write(to: u, atomically: true, encoding: .utf8) }
        if !grupVar { Kopru.kimlik.string = s }
        return s
    }

    private static func coz(_ u: URL) -> [Oge] {
        let dec = JSONDecoder(); dec.dateDecodingStrategy = .secondsSince1970
        guard let d = try? Data(contentsOf: u) else { return [] }
        return (try? dec.decode([Oge].self, from: d)) ?? []
    }

    static func oku() -> [Oge] {
        var liste: [Oge] = []
        var hata: NSError?
        NSFileCoordinator().coordinate(readingItemAt: json, options: [], error: &hata) { liste = coz($0) }
        return liste
    }

    // Okuma-değiştirme-yazma; uygulama ve uzantı arasında dosya koordinasyonuyla.
    static func degistir(_ f: (inout [Oge]) -> Void) {
        let enc = JSONEncoder(); enc.dateEncodingStrategy = .secondsSince1970
        var hata: NSError?
        NSFileCoordinator().coordinate(writingItemAt: json, options: [], error: &hata) { u in
            var liste = coz(u)
            f(&liste)
            if let d = try? enc.encode(liste) { try? d.write(to: u, options: .atomic) }
        }
    }

    static func ekle(_ o: Oge) { degistir { $0.append(o) } }

    static func guncelle(_ id: String, _ f: (inout Oge) -> Void) {
        degistir { l in if let i = l.firstIndex(where: { $0.id == id }) { f(&l[i]) } }
    }

    // Giden öğe telefonda kalır: fotoğraf (2048 px) ve küçük resim durur, video aslı hemen silinir (küçük resmi kalır).
    // En çok 500 giden kaydı; bayt tavanı (100 MB, kareler + gidenler) uygulamada Yer.sigdir ile, en eskiden.
    static let enCokGiden = 500
    static func gitti(_ id: String) {
        var silinecek: [String] = []
        var kalan: [String] = []
        degistir { l in
            if let i = l.firstIndex(where: { $0.id == id }) {
                l[i].durum = "gitti"
                if let d = l[i].dosya {
                    if l[i].tur == "video" { silinecek.append(d); l[i].dosya = nil } else { kalan.append(d) }
                }
                if let k = l[i].kucuk { kalan.append(k) }
            }
            let fazla = l.filter { $0.durum == "gitti" }.sorted { $0.tarih > $1.tarih }.dropFirst(enCokGiden)
            for g in fazla { silinecek += [g.dosya, g.kucuk].compactMap { $0 } }
            let ids = Set(fazla.map(\.id))
            l.removeAll { ids.contains($0.id) }
        }
        silinecek.forEach { try? FileManager.default.removeItem(at: dosyaURL($0)) }
        kalan.forEach { yedeksiz(dosyaURL($0)) }
    }

    // Giden kopyası iCloud yedeğine girmez (aslı Fotoğraflar'da; PC'de de var).
    static func yedeksiz(_ u: URL) {
        var u = u, v = URLResourceValues()
        v.isExcludedFromBackup = true
        try? u.setResourceValues(v)
    }

    // Ayarlar › Temizle: giden kayıtları ve dosyaları; sıradakiler kalır.
    static func gidenleriSil() {
        var dosyalar: [String] = []
        degistir { l in
            for o in l where o.durum == "gitti" { dosyalar += [o.dosya, o.kucuk].compactMap { $0 } }
            l.removeAll { $0.durum == "gitti" }
        }
        dosyalar.forEach { try? FileManager.default.removeItem(at: dosyaURL($0)) }
    }

    static func sil(_ id: String) {
        var dosyalar: [String] = []
        degistir { l in
            if let o = l.first(where: { $0.id == id }) { dosyalar = [o.dosya, o.kucuk].compactMap { $0 } }
            l.removeAll { $0.id == id }
        }
        dosyalar.forEach { try? FileManager.default.removeItem(at: dosyaURL($0)) }
    }
}

// Ücretsiz Apple ID'de App Group yok: uzantı öğelerini adlandırılmış panoya bırakır, uygulama oradan toplar.
// Adlandırılmış pano aynı ekip kimliğiyle imzalı uygulamalar arasında paylaşılır, izin sormaz.
enum Kopru {
    static let sira = UIPasteboard(name: UIPasteboard.Name("com.atmacafuat.goz.sira"), create: true)!
    static let kimlik = UIPasteboard(name: UIPasteboard.Name("com.atmacafuat.goz.cihaz"), create: true)!
    // Uygulamanın son bulduğu PC adresi; uzantı aramadan doğrudan buna yollar.
    static let pc = UIPasteboard(name: UIPasteboard.Name("com.atmacafuat.goz.pc"), create: true)!
    // Veri tasarrufu: açıkken hiçbir şey kendiliğinden gitmez, yalnız Gönder'e basınca.
    private static let ayar = UIPasteboard(name: UIPasteboard.Name("com.atmacafuat.goz.ayar"), create: true)!
    static var tasarruf: Bool {
        get { ayar.string == "tasarruf" }
        set { ayar.string = newValue ? "tasarruf" : "normal" }
    }
    private static let meta = "com.atmacafuat.goz.meta", veri = "com.atmacafuat.goz.veri",
                        kucuk = "com.atmacafuat.goz.kucuk"
    // ponytail: uzantı belleği sınırlı; büyük video panoya sığmaz, kaybolur. Gerekirse App Group'lu imza (AltStore/ücretli hesap).
    static let enCokVeri = 60 * 1024 * 1024

    // Uzantı: kendi sırasındaki her şeyi (bekleyen + giden kaydı) panoya ekler, yerelden siler.
    static func birak() {
        let liste = Sira.oku()
        guard !liste.isEmpty else { return }
        let enc = JSONEncoder(); enc.dateEncodingStrategy = .secondsSince1970
        var ogeler = sira.items
        for o in liste {
            guard let m = try? enc.encode(o) else { continue }
            var it: [String: Any] = [meta: m]
            if let d = o.dosya, let v = try? Data(contentsOf: Sira.dosyaURL(d)), v.count <= enCokVeri { it[veri] = v }
            if let k = o.kucuk, let v = try? Data(contentsOf: Sira.dosyaURL(k)) { it[kucuk] = v }
            ogeler.append(it)
        }
        sira.items = ogeler
        liste.forEach { Sira.sil($0.id) }
    }

    // Uygulama: panodakileri kendi sırasına alır, panoyu boşaltır.
    static func topla() {
        let ogeler = sira.items
        guard !ogeler.isEmpty else { return }
        let dec = JSONDecoder(); dec.dateDecodingStrategy = .secondsSince1970
        let mevcut = Set(Sira.oku().map(\.id))
        for it in ogeler {
            guard let m = it[meta] as? Data, var o = try? dec.decode(Oge.self, from: m), !mevcut.contains(o.id) else { continue }
            if let d = o.dosya {
                guard let v = it[veri] as? Data else { continue }  // veri sığmamış: gönderilemez
                try? v.write(to: Sira.dosyaURL(d))
            }
            if let k = o.kucuk, let v = it[kucuk] as? Data { try? v.write(to: Sira.dosyaURL(k)) } else { o.kucuk = nil }
            Sira.ekle(o)
        }
        sira.items = []
    }
}
