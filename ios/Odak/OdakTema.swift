import SwiftUI
import UIKit

extension Color {
    init(odakHex hex: UInt32, opacity: Double = 1) {
        self.init(.sRGB,
                  red: Double((hex >> 16) & 0xFF) / 255,
                  green: Double((hex >> 8) & 0xFF) / 255,
                  blue: Double(hex & 0xFF) / 255,
                  opacity: opacity)
    }
}

/// Kamera belirteçleri: Göz'ün iOS 26 dili (tasarim/ios/YON.md). Nötr grafit, açık yazı, sistem yazı tipi.
/// Tek vurgu emniyet kırmızısı: yalnız ana eylem ve "canlı". Cam yalnız kontrollerde.
enum OdakTema {
    static let bg1 = Color(odakHex: 0x0B0C0E)
    static let text1 = Color(odakHex: 0xF2F3F5)
    static let text2 = Color(odakHex: 0xF2F3F5, opacity: 0.62)
    static let text3 = Color(odakHex: 0xF2F3F5, opacity: 0.32)
    static let accent = Color(odakHex: 0xE0452A)
    static let warn = Color(odakHex: 0xFF9F0A)

    static let yay = Animation.spring(duration: 0.45, bounce: 0.14)
    static func ease(_ duration: Double) -> Animation {
        Animation.timingCurve(0.2, 0, 0, 1, duration: duration)
    }
}

/// Türkçe biçimler: ondalık virgül, × işareti.
enum OdakBicim {
    static let tr = Locale(identifier: "tr_TR")

    static func num(_ x: Double, _ digits: Int) -> String {
        String(format: "%.\(digits)f", locale: tr, x)
    }

    static func mbps(_ bps: Int) -> String { num(Double(bps) / 1_000_000, 1) }

    static func zoom(_ z: Double) -> String {
        abs(z - 1) < 0.05 ? "1×" : num(z, 1) + "×"
    }

    static func thermalWord(_ t: OdakThermal) -> String {
        switch t {
        case .nominal: return L("Isı normal")
        case .fair: return L("Ilık")
        case .serious: return L("Isındı")
        case .critical: return L("Kritik")
        }
    }
}

func odakThermalColor(_ t: OdakThermal) -> Color {
    t.rawValue >= OdakThermal.serious.rawValue ? OdakTema.warn : OdakTema.text2
}

func odakHaptic(success: Bool) {
    if success {
        UINotificationFeedbackGenerator().notificationOccurred(.success)
    } else {
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
    }
}
