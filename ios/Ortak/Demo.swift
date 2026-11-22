import Foundation

// Sahte kip (`-demo` açılış argümanı): ağ yok, veri Goz/DemoVeri.swift'ten. Yalnız ekran görüntüsü kapısı için.
enum Demo {
    static let acik = ProcessInfo.processInfo.arguments.contains("-demo")
    static func arg(_ ad: String) -> String? {
        let a = ProcessInfo.processInfo.arguments
        guard let i = a.firstIndex(of: "-" + ad), i + 1 < a.count else { return nil }
        return a[i + 1]
    }
    static var ekran: String { arg("ekran") ?? "bugun" }
    static var durum: String { arg("durum") ?? "normal" }   // normal | bos | pcyok
    static let taban = URL(string: "https://demo.invalid")!
}
