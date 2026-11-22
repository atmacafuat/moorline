import Foundation
import CryptoKit
import UIKit

// Kumanda istemcisi, PROTOCOL-V2 §6.3: Göz ucundan (/kumanda/...), jeton + eşleşmedeki Kumanda anahtarıyla HMAC.

struct Eylem: Decodable, Identifiable, Equatable {
    let id: String
    let ad: String
    let simge: String
    let tur: String
    var acik: Bool?
    var one: Bool?
    var onay: Bool?
}

struct Ses: Decodable, Equatable {
    var seviye: Int?
    var sessiz: Bool
}

struct PcDurum: Decodable, Equatable {
    var ad: String
    var eylemler: [Eylem]
    var ses: Ses?
    var izinler: [String]?
}

@MainActor
final class Kumanda: ObservableObject {
    struct Kapsul: Equatable {
        var metin: String
        var ok = true
        var id: String? = nil   // dolu = onaylı eylem geri sayımı (Vazgeç)
        var kalan = 0
    }

    @Published var taban: URL?
    @Published private(set) var durum: PcDurum?
    @Published private(set) var bagli = false
    @Published private(set) var gecikme: Int?
    @Published private(set) var calisan: Set<String> = []
    @Published private(set) var kapsul: Kapsul?
    @Published private(set) var sonIstek: String?   // tanı
    @Published private(set) var kopma = 0           // ağ hatası sayacı: ekran yeniden keşif başlatır
    private var zamanlayici: Task<Void, Never>?

    private static let bitti = ["kilitle": "Kilitlendi", "uyku": "Uyuyor"]
    private static let bekleyen = ["kapat": "Kapanıyor", "yeniden": "Yeniden başlıyor"]

    private struct Cevap: Decodable { let durum: String; let sure: Int? }
    private struct HataYaniti: Decodable { let hata: String }

    func yenile() async {
        if Demo.acik { durum = Demo.kumanda(); bagli = true; gecikme = 4; return }
        if let d: PcDurum = await istek("GET", "durum") { durum = d }
    }

    func calistir(_ e: Eylem) async {
        guard !calisan.contains(e.id) else { return }
        calisan.insert(e.id)
        defer { calisan.remove(e.id) }
        guard let c: Cevap = await istek("POST", "calistir", ["id": e.id]), c.durum != "hata" else {
            if kapsul == nil { goster(e.ad, ok: false) }   // izin/kapalı kapsülü kalsın
            return
        }
        if c.durum == "bekliyor" {
            geriSay(e, c.sure ?? 5)
        } else if e.tur == "uygulama" {
            if let i = durum?.eylemler.firstIndex(where: { $0.id == e.id }) { durum?.eylemler[i].acik = true }
            goster("\(e.ad) açıldı")
        } else {
            goster(Self.bitti[e.id] ?? e.ad)
        }
    }

    func vazgec() async {
        guard kapsul?.id != nil else { return }
        zamanlayici?.cancel()
        kapsul = nil
        let c: Cevap? = await istek("POST", "vazgec", [:])
        goster("Vazgeçildi", ok: c?.durum == "iptal")
    }

    func ses(_ islem: String) async {
        if let s: Ses = await istek("POST", "ses", ["islem": islem]) { durum?.ses = s }
    }

    // İmzalı istek (§6.3); 200 değilse nil. İmza/saat/nonce reddi bir kez yeni nonce'la yeniden denenir.
    // 401 jeton → Kasa.denetle kaydı siler (yeniden eşleştir); 403 izin / 503 kapalı → kapsül.
    private func istek<C: Decodable>(_ yontem: String, _ yol: String, _ govde: [String: String]? = nil) async -> C? {
        guard let taban, let e = Kasa.kayit, e.onay, let anahtar = Data(base64Encoded: e.kumanda) else { return nil }
        let veri = govde.flatMap { try? JSONSerialization.data(withJSONObject: $0) } ?? Data()
        let tamYol = "/kumanda/\(yol)"
        for deneme in 0..<2 {
            let zaman = String(Int(Date().timeIntervalSince1970))
            let nonce = (0..<16).map { _ in String(format: "%02x", UInt8.random(in: 0...255)) }.joined()   // sistem CSPRNG
            var imzali = Data("\(yontem)\n\(tamYol)\n\(zaman)\n\(nonce)\n".utf8)
            imzali.append(veri)
            let imza = HMAC<SHA256>.authenticationCode(for: imzali, using: SymmetricKey(data: anahtar))

            var r = Gonderici.istek("kumanda/\(yol)", taban)
            r.httpMethod = yontem
            r.timeoutInterval = 5
            r.setValue(zaman, forHTTPHeaderField: "X-Zaman")
            r.setValue(nonce, forHTTPHeaderField: "X-Nonce")
            r.setValue(imza.map { String(format: "%02x", $0) }.joined(), forHTTPHeaderField: "X-Imza")
            if !veri.isEmpty {
                r.setValue("application/json", forHTTPHeaderField: "Content-Type")
                r.httpBody = veri
            }

            let t0 = Date()
            guard let (d, h) = await yolla(r, "\(yontem) \(tamYol)") else {
                bagli = false; kopma += 1; return nil
            }
            gecikme = Int(Date().timeIntervalSince(t0) * 1000)
            bagli = true
            let hata = (try? JSONDecoder().decode(HataYaniti.self, from: d))?.hata
            if h.statusCode == 401, deneme == 0, ["zaman", "nonce", "imza", "tekrar"].contains(hata ?? "") { continue }
            if h.statusCode == 403, hata == "izin" { goster("İzin yok", ok: false) }
            if h.statusCode == 503, hata == "kapali" { goster("Kapalı", ok: false) }
            guard h.statusCode == 200 else { return nil }
            return try? JSONDecoder().decode(C.self, from: d)
        }
        return nil
    }

    // İstek + tanı satırı ("GET /durum · HTTP 401 zaman · 23 ms"); ağ hatasında nil.
    private func yolla(_ r: URLRequest, _ ne: String) async -> (Data, HTTPURLResponse)? {
        let t0 = Date()
        let ms = { Int(Date().timeIntervalSince(t0) * 1000) }
        do {
            let (d, y) = try await Gonderici.oturum.data(for: r)
            guard let h = y as? HTTPURLResponse else { sonIstek = "\(ne) · yanıt yok · \(ms()) ms"; return nil }
            let neden = h.statusCode == 200 ? "" : ((try? JSONDecoder().decode(HataYaniti.self, from: d)).map { " \($0.hata)" } ?? "")
            sonIstek = "\(ne) · HTTP \(h.statusCode)\(neden) · \(ms()) ms"
            return (d, h)
        } catch let e as URLError {
            sonIstek = "\(ne) · URLError \(e.code.rawValue) · \(ms()) ms"
        } catch {
            sonIstek = "\(ne) · hata · \(ms()) ms"
        }
        return nil
    }

    func goster(_ metin: String, ok: Bool = true) {
        zamanlayici?.cancel()
        kapsul = Kapsul(metin: metin, ok: ok)
        UIAccessibility.post(notification: .announcement, argument: metin)
        zamanlayici = Task {
            try? await Task.sleep(for: .seconds(1.8))
            if !Task.isCancelled { kapsul = nil }
        }
    }

    private func geriSay(_ e: Eylem, _ sure: Int) {
        zamanlayici?.cancel()
        kapsul = Kapsul(metin: Self.bekleyen[e.id] ?? e.ad, id: e.id, kalan: sure)
        zamanlayici = Task {
            for k in stride(from: sure - 1, through: 0, by: -1) {
                try? await Task.sleep(for: .seconds(1))
                if Task.isCancelled { return }
                kapsul?.kalan = k
            }
            kapsul = nil
        }
    }
}
