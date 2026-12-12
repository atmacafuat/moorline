import AudioToolbox
import UserNotifications
import SwiftUI
import UIKit

// "PC'yi çaldır": POST /kumanda/caldir (imzalı; PC'de cihaz başına "caldir" izni). PC sesi açıp bip çalar. Kilit açma yok.
@MainActor
struct CaldirDugmesi: ToolbarContent {
    @ObservedObject var k: Kumanda
    @State private var mesgul = false

    var body: some ToolbarContent {
        ToolbarItem(placement: .secondaryAction) {
            Button {
                Task { await caldir() }
            } label: {
                Label("PC'yi çaldır", systemImage: "bell.and.waves.left.and.right")
            }
            .frame(minWidth: 44, minHeight: 44)
            .disabled(mesgul || k.taban == nil || Demo.acik)
        }
    }

    private func caldir() async {
        guard let taban = k.taban else { return }
        mesgul = true
        defer { mesgul = false }
        guard let (d, h) = await Kumanda.imzaliIstek(yontem: "POST", yol: "/kumanda/caldir", govde: [:], taban: taban) else {
            k.goster("PC çaldırılamadı", ok: false)
            return
        }
        struct Hata: Decodable { let hata: String }
        let hata = (try? JSONDecoder().decode(Hata.self, from: d))?.hata
        if h.statusCode == 403, hata == "izin" {
            k.goster("Çaldır izni kapalı · PC › Cihazlar", ok: false)
        } else if h.statusCode == 200 {
            UINotificationFeedbackGenerator().notificationOccurred(.success)
            k.goster("PC çalıyor")
        } else {
            k.goster("PC çaldırılamadı", ok: false)
        }
    }
}

// PC → "Telefonu çaldır": öndeyse uyarı sesi + titreşim (8 sn), değilse yerel bildirim sesi. Ayar kapalı olsa da çalışır.
@MainActor
enum TelefonCaldir {
    private static var calisiyor = false

    // PC kuyruğundaki öğe; bir dakikadan eskiyse (telefon uzaktaydı) çalmaz.
    static func calis(zaman: Int?, baslik: String, bildirimNo: Int) async {
        if let z = zaman, Date().timeIntervalSince1970 - Double(z) > 60 { return }
        if UIApplication.shared.applicationState == .active {
            guard !calisiyor else { return }
            calisiyor = true
            defer { calisiyor = false }
            for _ in 0..<8 {
                AudioServicesPlayAlertSound(SystemSoundID(1005))   // ses + titreşim
                try? await Task.sleep(for: .seconds(1))
            }
        } else {
            let ic = UNMutableNotificationContent()
            ic.title = baslik
            ic.sound = .default
            try? await UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: "caldir.\(bildirimNo)", content: ic, trigger: nil))
        }
    }
}
