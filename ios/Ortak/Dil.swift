import Foundation

/// Çalışma anında verilen sabit metinler için: anahtar (Türkçe metin) en.lproj/Localizable.strings'te varsa o, yoksa aynen döner.
/// SwiftUI `Text("...")` gibi doğrudan literal'ler zaten kendiliğinden çevrilir; bu yalnız String taşıyan yollar içindir.
func L(_ anahtar: String) -> String {
    anahtar.isEmpty ? anahtar : NSLocalizedString(anahtar, comment: "")
}
