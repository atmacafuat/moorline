import QuickLook
import SwiftUI
import UIKit

// PC sekmesi araç çubuğu: PC ekran görüntüsü → telefon (GET /kumanda/ekran-karesi, imzalı; PC'de cihaz başına "ekran" izni).
// Kare Wake klasörüne gelen kaydı olarak düşer (Wake listesinde görünür), sonra Quick Look ile açılır (Paylaş orada).
@MainActor
struct EkranKaresiDugmesi: ToolbarContent {
    @ObservedObject var k: Kumanda
    @State private var mesgul = false
    @State private var onizle: URL?

    var body: some ToolbarContent {
        ToolbarItem(placement: .topBarTrailing) {
            Button {
                Task { await al() }
            } label: {
                if mesgul {
                    ProgressView()
                } else {
                    Label("Ekran görüntüsü", systemImage: "camera.viewfinder")
                }
            }
            .frame(minWidth: 44, minHeight: 44)
            .disabled(mesgul || k.taban == nil || Demo.acik)
            .quickLookPreview($onizle)
        }
    }

    private func al() async {
        guard let taban = k.taban else { return }
        if let iz = k.durum?.izinler, !iz.contains("ekran") {
            k.goster("Ekran izni kapalı · PC › Cihazlar", ok: false)
            return
        }
        mesgul = true
        defer { mesgul = false }
        guard let (d, h) = await Kumanda.imzaliIstek(yontem: "GET", yol: "/kumanda/ekran-karesi", taban: taban) else {
            k.goster("Ekran görüntüsü alınamadı", ok: false)
            return
        }
        if h.statusCode == 403 {
            k.goster("Ekran izni kapalı · PC › Cihazlar", ok: false)
            return
        }
        guard h.statusCode == 200, d.starts(with: [0xFF, 0xD8]), let yer = Self.kaydet(d) else {
            k.goster("Ekran görüntüsü alınamadı", ok: false)
            return
        }
        WakeGunluk.ortak.ekle(WakeKayit(id: UUID().uuidString, ad: yer.lastPathComponent, boy: Int64(d.count),
                                        zaman: Date(), yon: .gelen, dosya: yer.lastPathComponent))
        UINotificationFeedbackGenerator().notificationOccurred(.success)
        onizle = yer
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
