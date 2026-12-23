import Foundation
import UIKit
import UserNotifications

// Telefon uçları (docs/C-PROTOKOL.md): pil, pano eşitleme, telefon → PC bildirimi, PC → telefon yoklama.
// Yalnız uygulama öndeyken çalışır (GozApp saati çağırır); APNs yok. Ağ hatası/429/403 sessiz.
@MainActor
final class Telefon: NSObject, UNUserNotificationCenterDelegate {
    static let ortak = Telefon()

    private struct PanoYaniti: Decodable { let surum: Int; let metin: String?; let kaynak: String? }
    private struct Ogeler: Decodable {
        struct Oge: Decodable { let id: Int; let tur: String; let baslik: String; let metin: String; let zaman: Int? }
        let son: Int
        let ogeler: [Oge]
    }

    // Pil
    private var pilSon: (seviye: Int, sarj: Bool, dolu: Bool)?
    private var pilZaman = Date.distantPast
    private var pilOnceki: Int?
    private var pilEsikler: Set<Int> = []   // bu şarjsız dönemde uyarılan eşikler

    // Pano
    private var panoMesgul = false
    private var panoSusma = Date.distantPast        // 403 izin sonrası bir süre sorma
    private var telefonSayac: Int?                   // son işlenen UIPasteboard.changeCount
    private var panoBekleyen: (sayac: Int, metin: String, deneme: Int)?   // PC'nin henüz almadığı kopya
    private var sonMetin: String?                    // son yollanan / PC'den yazılan metin
    private var pcSurum: Int?                        // PC panosunun son görülen sürümü (nil: ilk GET)

    private var yoklaMesgul = false

    // Uygulama başında bir kez: pil izleme + öndeyken bildirim görünsün.
    func basla() {
        UIDevice.current.isBatteryMonitoringEnabled = true
        UNUserNotificationCenter.current().delegate = self
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification) async -> UNNotificationPresentationOptions {
        [.banner, .sound]
    }

    // MARK: Ayar yardımcıları

    private static func acik(_ anahtar: String, varsayilan: Bool = true) -> Bool {
        UserDefaults.standard.object(forKey: anahtar) as? Bool ?? varsayilan
    }

    // MARK: İstek

    // Bearer'lı JSON istek, 4 sn; (durum kodu, gövde) ya da ağ hatasında nil.
    private func istek(_ yontem: String, _ yol: String, _ taban: URL, _ govde: [String: Any]? = nil) async -> (Int, Data)? {
        guard !Demo.acik else { return nil }
        var r = Gonderici.istek(yol, taban)
        r.httpMethod = yontem
        r.timeoutInterval = 4
        do {
            let c: (Data, URLResponse)
            if let govde {
                r.setValue("application/json", forHTTPHeaderField: "Content-Type")
                let j = try JSONSerialization.data(withJSONObject: govde)
                c = try await Gonderici.oturum.upload(for: r, from: j)
            } else {
                c = try await Gonderici.oturum.data(for: r)
            }
            guard let h = c.1 as? HTTPURLResponse else { return nil }
            return (h.statusCode, c.0)
        } catch {
            return nil
        }
    }

    // MARK: Pil (§2)

    // Değişince (en sık 30 sn'de bir), 5 dk'da bir sabit de, `zorla` ile hemen. Şarjsızken %20/%10 aşağı geçişte PC'ye uyarı.
    func pil(taban: URL, zorla: Bool = false) async {
        guard !Demo.acik else { return }
        let d = UIDevice.current
        guard d.batteryLevel >= 0 else { return }   // iOS -1: bilinmiyor
        let seviye = Int((d.batteryLevel * 100).rounded())
        let sarj = d.batteryState == .charging || d.batteryState == .full
        let dolu = d.batteryState == .full

        if sarj {
            pilEsikler = []
        } else if let o = pilOnceki {
            let gecilen = [20, 10].filter { o > $0 && seviye <= $0 && !pilEsikler.contains($0) }
            if !gecilen.isEmpty {
                pilEsikler.formUnion(gecilen)
                bildir(tur: "pil", baslik: L("Telefon pili düşük"),
                       metin: (Double(seviye) / 100).formatted(.percent.precision(.fractionLength(0))))
            }
        }
        pilOnceki = seviye

        let simdi = Date()
        let degisti = pilSon.map { $0.seviye != seviye || $0.sarj != sarj || $0.dolu != dolu } ?? true
        let gecen = simdi.timeIntervalSince(pilZaman)
        guard zorla || (degisti && gecen >= 30) || gecen >= 300 else { return }
        pilZaman = simdi
        if let (kod, _) = await istek("POST", "telefon/pil", taban, ["seviye": seviye, "sarj": sarj, "dolu": dolu]), kod == 200 {
            pilSon = (seviye, sarj, dolu)
        }
    }

    // MARK: Pano (§1)

    func pano(taban: URL) async {
        guard !Demo.acik, Self.acik("pano.esitle", varsayilan: false), !panoMesgul, Date() >= panoSusma else { return }
        panoMesgul = true
        defer { panoMesgul = false }
        let pb = UIPasteboard.general

        // Telefon → PC: sayaç değiştiyse ve metin varsa (kendi yazdığımız değişiklik sayılmaz).
        let sayac = pb.changeCount
        if sayac != telefonSayac {
            // Metin bir kez okunur: her denemede iOS'un yapıştırma sorusu çıkmasın.
            if panoBekleyen?.sayac != sayac {
                panoBekleyen = nil
                if pb.hasStrings, let m = pb.string, !m.isEmpty, m != sonMetin, m.utf8.count <= 256 * 1024 {
                    panoBekleyen = (sayac, m, 0)
                }
            }
            if let b = panoBekleyen {
                guard let (kod, d) = await istek("POST", "telefon/pano", taban, ["metin": b.metin]) else { return }   // ağ yok: sonra yeniden
                if kod == 403 { panoSusma = Date().addingTimeInterval(30); return }
                if kod == 503, b.deneme < 4 {   // PC panosu meşgul: sonraki yoklamada, toplam 5 kez
                    panoBekleyen = (b.sayac, b.metin, b.deneme + 1)
                    return
                }
                if kod == 200 {
                    sonMetin = b.metin
                    if let s = (try? JSONDecoder().decode([String: Int].self, from: d))?["surum"] { pcSurum = s }
                    bildir(tur: "pano", baslik: L("Pano PC'ye gitti"), metin: L("Telefondan kopyalanan metin"))
                }
            }
            panoBekleyen = nil
            telefonSayac = sayac
        }
        await pcPano(taban)
    }

    // PC → telefon: sürüm değiştiyse ve kaynak PC ise panoya yaz. İlk GET'te yalnız sürümü kaydeder.
    private func pcPano(_ taban: URL) async {
        guard let (kod, d) = await istek("GET", "telefon/pano", taban) else { return }
        if kod == 403 { panoSusma = Date().addingTimeInterval(30); return }
        guard kod == 200, let y = try? JSONDecoder().decode(PanoYaniti.self, from: d) else { return }
        defer { pcSurum = y.surum }
        guard let onceki = pcSurum, y.surum > onceki, y.kaynak == "pc", let m = y.metin, !m.isEmpty else { return }   // sayı küçüldüyse PC sıfırlanmış: yalnız kaydet
        panoyaYaz(m)
    }

    /// Uygulamanın kendi pano yazması (PC'den gelen ya da pano geçmişinden seçilen): eşitleme bunu PC'ye geri yollamaz.
    func panoyaYaz(_ m: String) {
        UIPasteboard.general.string = m
        telefonSayac = UIPasteboard.general.changeCount
        sonMetin = m
    }

    // MARK: Bildirim telefon → PC (§3)

    func bildir(tur: String, baslik: String, metin: String) {
        guard !Demo.acik, Self.acik("bildirim.telPC"), Self.acik("bildirim.telPC.\(tur)"), let taban = Kasa.pcURL else { return }
        let govde: [String: Any] = ["tur": tur, "baslik": String(baslik.prefix(60)), "metin": String(metin.prefix(200))]
        Task { _ = await istek("POST", "telefon/bildirim", taban, govde) }   // 429/ağ hatası: sessiz, yeniden yok
    }

    // MARK: Bildirim PC → telefon (§4)

    func bildirimleriYokla(taban: URL) async {
        guard !Demo.acik, !yoklaMesgul else { return }
        yoklaMesgul = true
        defer { yoklaMesgul = false }
        let ud = UserDefaults.standard
        let son = ud.integer(forKey: "bildirim.pcTel.son")
        guard let (kod, d) = await istek("GET", "telefon/bildirimler/\(son)", taban), kod == 200,
              let y = try? JSONDecoder().decode(Ogeler.self, from: d) else { return }
        if y.son < son { ud.set(y.son, forKey: "bildirim.pcTel.son"); return }   // PC yeniden başladı: imleci eşitle
        for o in y.ogeler where o.id > son {
            if o.tur == "caldir" {   // PC düğmesi: bildirim ayarından bağımsız
                Task { await TelefonCaldir.calis(zaman: o.zaman, baslik: o.baslik, bildirimNo: o.id) }
                continue
            }
            guard Self.acik("bildirim.pcTel", varsayilan: false), Self.acik("bildirim.pcTel.\(o.tur)") else { continue }
            let ic = UNMutableNotificationContent()
            ic.title = o.baslik
            ic.body = o.metin
            ic.sound = .default
            try? await UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: "pctel.\(o.id)", content: ic, trigger: nil))
        }
        ud.set(y.son, forKey: "bildirim.pcTel.son")
    }
}
