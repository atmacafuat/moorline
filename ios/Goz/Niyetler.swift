import AppIntents
import Foundation
import UniformTypeIdentifiers

// Kestirmeler eylemleri: uygulamanın kendi sürecinde arka planda çalışır (büyük paylaşım sayfası yok,
// App Group gerekmez). Kestirme paylaşım menüsünde: Kestirme Girdisi -> Göz'e Ekle.

struct GozeEkle: AppIntent {
    static let title: LocalizedStringResource = "Göz'e Ekle"
    static let description = IntentDescription("Linki Göz sırasına ekler; bilgisayar yakındaysa hemen gönderir.")
    static let openAppWhenRun = false

    @Parameter(title: "Link") var metin: String

    // Sessiz: sonuç penceresi yok (kullanıcı "Tamam"a basmak istemiyor); durum uygulamadaki listede.
    // Linkin yanında yazı varsa (ör. "Metin Birleştir") o da not olarak gider.
    func perform() async throws -> some IntentResult {
        await Niyet.ekle(metin, not: nil)
        return .result()
    }
}

// Notlu ekleme: kestirme notu sorar ("bu reelda dansa bak"); PC incelemeyi o noktaya odaklar.
struct GozeNotlaEkle: AppIntent {
    static let title: LocalizedStringResource = "Göz'e Notla Ekle"
    static let description = IntentDescription("Linki bir notla Göz'e ekler; inceleme nota odaklanır.")
    static let openAppWhenRun = false

    @Parameter(title: "Link") var metin: String
    @Parameter(title: "Not", requestValueDialog: "Neye dikkat edilsin?") var not: String

    func perform() async throws -> some IntentResult {
        await Niyet.ekle(metin, not: not)
        return .result()
    }
}

struct GozeFotoEkle: AppIntent {
    static let title: LocalizedStringResource = "Göz'e Fotoğraf Ekle"
    static let description = IntentDescription("Fotoğraf ya da videoyu Göz sırasına ekler.")
    static let openAppWhenRun = false

    @Parameter(title: "Fotoğraf", supportedContentTypes: [.image, .movie]) var dosyalar: [IntentFile]

    func perform() async throws -> some IntentResult {
        let parti = UUID().uuidString
        for f in dosyalar {
            let id = UUID().uuidString
            var o = Oge(id: id, tur: "foto", dosya: nil, kucuk: nil, url: nil, ad: f.filename,
                        tarih: Date(), durum: "bekliyor", parti: parti)
            if f.type?.conforms(to: .movie) == true {
                let uz = (f.filename as NSString).pathExtension
                o.tur = "video"
                o.dosya = id + "." + (uz.isEmpty ? "mov" : uz)
                try? f.data.write(to: Sira.dosyaURL(o.dosya!))
            } else {
                guard let j = Gorsel.jpeg(f.data, 2048, 0.85) else { continue }
                o.dosya = id + ".jpg"; o.ad = "foto.jpg"
                try? j.write(to: Sira.dosyaURL(o.dosya!))
                if let k = Gorsel.jpeg(f.data, 300, 0.7) { o.kucuk = id + "_k.jpg"; try? k.write(to: Sira.dosyaURL(o.kucuk!)) }
            }
            Sira.ekle(o)
        }
        await Niyet.gonder()
        return .result()
    }
}

enum Niyet {
    static func ekle(_ metin: String, not: String?) async {
        guard let m = try? NSDataDetector(types: NSTextCheckingResult.CheckingType.link.rawValue)
            .firstMatch(in: metin, range: NSRange(metin.startIndex..., in: metin)), let u = m.url,
              let r = Range(m.range, in: metin) else { return }
        let kalan = metin.replacingCharacters(in: r, with: " ").trimmingCharacters(in: .whitespacesAndNewlines)
        let n = [kalan, not ?? ""].map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }.joined(separator: " · ")
        Sira.ekle(Oge(id: UUID().uuidString, tur: "link", dosya: nil, kucuk: nil, url: u.absoluteString,
                      ad: nil, tarih: Date(), durum: "bekliyor", istek: n.isEmpty ? nil : String(n.prefix(500))))
        await gonder()
    }

    // Aramadan, uygulamanın hatırladığı PC adresine en çok 8 sn dener; gidemeyen sırada kalır.
    static func gonder() async {
        guard !Kopru.tasarruf, let s = Kopru.pc.string, let t = URL(string: s) else { return }
        await withTaskGroup(of: Void.self) { g in
            g.addTask { await Gonderici.gonder(taban: t, videoDahil: true) }
            g.addTask { try? await Task.sleep(nanoseconds: 8_000_000_000) }
            await g.next()
            g.cancelAll()
        }
    }
}

struct GozKestirmeleri: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: GozeEkle(), phrases: ["\(.applicationName) ekle"],
                    shortTitle: "Göz'e Ekle", systemImageName: "eye")
        AppShortcut(intent: GozeNotlaEkle(), phrases: ["\(.applicationName) notla ekle"],
                    shortTitle: "Göz'e Notla Ekle", systemImageName: "square.and.pencil")
    }
}
