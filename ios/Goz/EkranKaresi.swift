import Foundation
import UIKit

// PC sekmesi "Diğer" menüsü: PC ekran görüntüsü → telefon (GET /kumanda/ekran-karesi, imzalı; PC'de cihaz başına "ekran" izni).
// Kare Wake klasörüne gelen kaydı olarak düşer (Aktarım listesinde görünür), sonra KumandaEkrani Quick Look ile açar (Paylaş orada).
@MainActor
enum EkranKaresi {
    // Kareyi alır, kaydeder, Aktarım listesine yazar; açılacak dosyanın adresini döner. Hata kapsülde.
    static func al(_ k: Kumanda) async -> URL? {
        guard let taban = k.taban else { return nil }
        guard let (d, h) = await Kumanda.imzaliIstek(yontem: "GET", yol: "/kumanda/ekran-karesi", taban: taban) else {
            k.goster("Ekran görüntüsü alınamadı", ok: false)
            return nil
        }
        struct Hata: Decodable { let hata: String }
        if h.statusCode == 403, (try? JSONDecoder().decode(Hata.self, from: d))?.hata == "izin" {
            k.goster("Ekran izni kapalı · PC › Cihazlar", ok: false)
            return nil
        }
        guard h.statusCode == 200, d.starts(with: [0xFF, 0xD8]), let yer = kaydet(d) else {
            k.goster("Ekran görüntüsü alınamadı", ok: false)
            return nil
        }
        WakeGunluk.ortak.ekle(WakeKayit(id: UUID().uuidString, ad: yer.lastPathComponent, boy: Int64(d.count),
                                        zaman: Date(), yon: .gelen, dosya: yer.lastPathComponent))
        UINotificationFeedbackGenerator().notificationOccurred(.success)
        return yer
    }

    private static func kaydet(_ d: Data) -> URL? {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyy-MM-dd HH.mm.ss"
        let yer = WakeAlici.klasor.appendingPathComponent("PC \(f.string(from: Date())).jpg")
        do {
            try d.write(to: yer, options: .withoutOverwriting)
            return yer
        } catch {
            return nil
        }
    }
}
