import Foundation
import UIKit

// Wake (ham dosya aktarımı) uygulama ile Wake uzantısının ortak parçası. PC tarafı goz/helm/wake.py:
// Göz'ün bulduğu adresin 8791 portu, kimlik Göz eşleşmesi (X-Cihaz). Göz'ün inceleme sırasıyla hiç karışmaz.
enum Wake {
    static let port = 8791

    // Göz tabanı (http://ip:8787) → Wake tabanı (http://ip:8791/).
    static func taban(_ goz: URL) -> URL? {
        guard var c = URLComponents(url: goz, resolvingAgainstBaseURL: false) else { return nil }
        c.port = port
        c.path = "/"
        c.query = nil
        return c.url
    }

    // Yalnız ASCII: başlığa ham "ş" girmesin (Gonderici.ogeIstegi ile aynı kural).
    static func adKodla(_ ad: String) -> String {
        let izin = CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.-_")
        return ad.addingPercentEncoding(withAllowedCharacters: izin) ?? "dosya"
    }

    // PC Wake'e açık mı: 200 hazır, 403 eşleşme yok, 503 PC ağı kapalı, nil ulaşılamıyor.
    static func durum(_ taban: URL) async -> Int? {
        var r = Gonderici.istek("wake/durum", taban)
        r.timeoutInterval = 3
        guard let (_, y) = try? await Gonderici.oturum.data(for: r) else { return nil }
        return (y as? HTTPURLResponse)?.statusCode
    }

    // POST /wake/al başlıkları. Aynı X-Id yeniden gelirse PC ilk yanıtı döner (çift kayıt yok).
    static func alIstegi(_ taban: URL, id: String, ad: String, klasor: String?) -> URLRequest {
        var r = Gonderici.istek("wake/al", taban)
        r.httpMethod = "POST"
        r.timeoutInterval = 60
        r.setValue(id, forHTTPHeaderField: "X-Id")
        r.setValue(adKodla(ad), forHTTPHeaderField: "X-Ad")
        if let klasor { r.setValue(adKodla(klasor), forHTTPHeaderField: "X-Klasor") }
        r.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type")
        return r
    }
}

// PC yokken uzantının bıraktığı Wake öğeleri (App Group yok: adlandırılmış pano, Kopru.sira'dan ayrı).
// Her öğe: meta (id, ad, klasor) + veri. Uygulama PC'yi bulunca yollar, giden silinir.
@MainActor
enum WakeSira {
    static let pano = UIPasteboard(name: UIPasteboard.Name("\(Kimlik.onek).goz.wake"), create: true)!
    private static let meta = "\(Kimlik.onek).goz.wake.meta", veri = "\(Kimlik.onek).goz.wake.veri"
    // Uygulama sıradan gideni günlüğe yazar (uzantıda nil).
    static var gitti: (@MainActor (String, String, Int64, TimeInterval) -> Void)?

    // Uzantı: dosyayı panoya ekler (var olanları okumadan). Kopru.enCokVeri'yi aşan sığmaz → false.
    static func ekle(_ id: String, _ ad: String, _ klasor: String?, _ dosya: URL) -> Bool {
        let boy: Int = (try? dosya.resourceValues(forKeys: [.fileSizeKey]))?.fileSize ?? Int.max
        guard !Demo.acik, boy <= Kopru.enCokVeri,
              let v = try? Data(contentsOf: dosya, options: .mappedIfSafe) else { return false }
        var m: [String: String] = ["id": id, "ad": ad, "boy": String(v.count)]
        if let klasor { m["klasor"] = klasor }
        guard let md = try? JSONSerialization.data(withJSONObject: m) else { return false }
        let oge: [String: Any] = [meta: md, veri: v]
        pano.addItems([oge])
        return true
    }

    // Uygulama (Wake ekranı): sıradakilerin yalnız metası; veri okunmaz.
    static func liste() -> [(id: String, ad: String, boy: Int64)] {
        (0..<pano.numberOfItems).compactMap { i in
            guard let md = pano.data(forPasteboardType: meta, inItemSet: IndexSet(integer: i))?.first,
                  let m = (try? JSONSerialization.jsonObject(with: md)) as? [String: String],
                  let id = m["id"], let ad = m["ad"] else { return nil }
            return (id, ad, Int64(m["boy"] ?? "") ?? 0)
        }
    }

    // Önizleme / paylaş: sıradaki öğenin verisi.
    static func ogeVerisi(_ id: String) -> Data? {
        for i in 0..<pano.numberOfItems {
            let tek = IndexSet(integer: i)
            guard let md = pano.data(forPasteboardType: meta, inItemSet: tek)?.first,
                  let m = (try? JSONSerialization.jsonObject(with: md)) as? [String: String], m["id"] == id else { continue }
            return pano.data(forPasteboardType: veri, inItemSet: tek)?.first
        }
        return nil
    }

    // Vazgeç: tek öğe sıradan çıkar.
    static func sil(_ id: String) {
        pano.items = pano.items.filter { it in
            guard let md = it[meta] as? Data,
                  let m = (try? JSONSerialization.jsonObject(with: md)) as? [String: String] else { return false }
            return m["id"] != id
        }
    }

    // Uygulama: sıradakileri sırayla yollar; ilk hatada durur (sonraki yoklamada yeniden).
    static func gonder(_ taban: URL) async {
        let n = pano.numberOfItems
        guard !Demo.acik, n > 0 else { return }
        let bas = pano.changeCount
        var giden = Set<String>()
        for i in 0..<n {
            let tek = IndexSet(integer: i)
            guard let md = pano.data(forPasteboardType: meta, inItemSet: tek)?.first,
                  let m = (try? JSONSerialization.jsonObject(with: md)) as? [String: String],
                  let id = m["id"], let ad = m["ad"] else { continue }
            guard let v = pano.data(forPasteboardType: veri, inItemSet: tek)?.first else { giden.insert(id); continue }  // verisiz: at
            let r = Wake.alIstegi(taban, id: id, ad: ad, klasor: m["klasor"])
            let bas = Date()
            guard let (_, y) = try? await Gonderici.oturum.upload(for: r, from: v),
                  (y as? HTTPURLResponse)?.statusCode == 200 else { break }
            giden.insert(id)
            gitti?(id, ad, Int64(v.count), Date().timeIntervalSince(bas))
        }
        guard !giden.isEmpty else { return }
        if giden.count == n, pano.changeCount == bas { pano.items = []; return }
        let kalan: [[String: Any]] = pano.items.filter { it in
            guard let md = it[meta] as? Data,
                  let m = (try? JSONSerialization.jsonObject(with: md)) as? [String: String],
                  let id = m["id"] else { return false }
            return !giden.contains(id)
        }
        pano.items = kalan
    }
}

// Yükleme ilerlemesi ana iş parçacığına (en çok 10 kez/sn). Uzantı ve Wake ekranı ortak.
final class WakeIlerleme: NSObject, URLSessionTaskDelegate, @unchecked Sendable {
    private let f: @MainActor (Int64) -> Void
    private var son = Date.distantPast
    init(_ f: @escaping @MainActor (Int64) -> Void) { self.f = f }

    func urlSession(_ session: URLSession, task: URLSessionTask, didSendBodyData _: Int64,
                    totalBytesSent: Int64, totalBytesExpectedToSend: Int64) {
        guard Date().timeIntervalSince(son) >= 0.1 || totalBytesSent == totalBytesExpectedToSend else { return }
        son = Date()
        let f = self.f
        Task { @MainActor in f(totalBytesSent) }
    }
}
