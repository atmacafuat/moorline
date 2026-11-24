import AppIntents
import Foundation
import Photos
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

    // Aramadan, eşleşmedeki son PC adresine en çok 8 sn dener; gidemeyen sırada kalır.
    static func gonder() async {
        guard !Kopru.tasarruf, let t = Kasa.pcURL else { return }
        await withTaskGroup(of: Void.self) { g in
            g.addTask { await Gonderici.gonder(taban: t, videoDahil: true) }
            g.addTask { try? await Task.sleep(nanoseconds: 8_000_000_000) }
            await g.next()
            g.cancelAll()
        }
    }
}

// Siri / Kestirmeler (C-PROTOKOL §5): uygulamayı açmadan, kısa Türkçe cümleyle yanıt.
struct ConchuAc: AppIntent {
    static let title: LocalizedStringResource = "Conch'u Aç"
    static let description = IntentDescription("Bilgisayarda Conch'u açar.")
    static let openAppWhenRun = false

    func perform() async throws -> some IntentResult & ProvidesDialog {
        let s = await Niyet.kumanda("conch")
        return .result(dialog: Niyet.soyle(s))
    }
}

struct PCKilitle: AppIntent {
    static let title: LocalizedStringResource = "PC'yi Kilitle"
    static let description = IntentDescription("Bilgisayar ekranını kilitler.")
    static let openAppWhenRun = false

    func perform() async throws -> some IntentResult & ProvidesDialog {
        let s = await Niyet.kumanda("kilitle")
        return .result(dialog: Niyet.soyle(s))
    }
}

struct SonFotoGonder: AppIntent {
    static let title: LocalizedStringResource = "Son Fotoğrafı Gönder"
    static let description = IntentDescription("Fotoğraflar'daki en yeni fotoğrafı bilgisayara gönderir.")
    static let openAppWhenRun = false

    func perform() async throws -> some IntentResult & ProvidesDialog {
        let s = await Niyet.sonFoto()
        return .result(dialog: Niyet.soyle(s))
    }
}

extension Niyet {
    enum Sonuc {
        case conch, kilit, izin, yok, eslesmedi, olmadi    // Kumanda
        case gitti, sirada, fotoIzin                       // Son foto
    }

    static func soyle(_ s: Sonuc) -> IntentDialog {
        switch s {
        case .conch: return "Conch açıldı"
        case .kilit: return "Kilitlendi"
        case .izin: return "İzin yok — PC'de aç"
        case .yok: return "PC bulunamadı"
        case .eslesmedi: return "PC eşleşmedi"
        case .olmadi: return "Olmadı"
        case .gitti: return "Gönderildi"
        case .sirada: return "Sırada, PC bulunca gider"
        case .fotoIzin: return "Fotoğraf izni yok"
        }
    }

    // POST /kumanda/calistir (HMAC'li, KumandaAg.imzaliIstek).
    static func kumanda(_ id: String) async -> Sonuc {
        guard let taban = Kasa.pcURL else { return .eslesmedi }
        guard let (d, h) = await Kumanda.imzaliIstek(yontem: "POST", yol: "/kumanda/calistir", govde: ["id": id], taban: taban) else { return .yok }
        let j = (try? JSONSerialization.jsonObject(with: d)) as? [String: Any]
        if h.statusCode == 403, j?["hata"] as? String == "izin" { return .izin }
        guard h.statusCode == 200, j?["durum"] as? String != "hata" else { return .olmadi }
        return id == "conch" ? .conch : .kilit
    }

    // En yeni fotoğraf → Wake sırası → PC (8 sn); gidemezse sırada kalır, uygulama açılınca gider.
    @MainActor
    static func sonFoto() async -> Sonuc {
        guard let pc = Kasa.pcURL, let taban = Wake.taban(pc) else { return .eslesmedi }
        let izin = await PHPhotoLibrary.requestAuthorization(for: .readWrite)
        guard izin == .authorized || izin == .limited else { return .fotoIzin }

        let secenek = PHFetchOptions()
        secenek.sortDescriptors = [NSSortDescriptor(key: "creationDate", ascending: false)]
        secenek.fetchLimit = 1
        guard let varlik = PHAsset.fetchAssets(with: .image, options: secenek).firstObject else { return .olmadi }
        let ad = PHAssetResource.assetResources(for: varlik).first?.originalFilename ?? "foto.jpg"

        let veri: Data? = await withCheckedContinuation { c in
            let o = PHImageRequestOptions()
            o.isNetworkAccessAllowed = true
            o.deliveryMode = .highQualityFormat
            PHImageManager.default().requestImageDataAndOrientation(for: varlik, options: o) { d, _, _, _ in c.resume(returning: d) }
        }
        guard let veri else { return .olmadi }

        let id = UUID().uuidString
        let dosya = FileManager.default.temporaryDirectory.appendingPathComponent(id + "-" + ad)
        defer { try? FileManager.default.removeItem(at: dosya) }
        guard (try? veri.write(to: dosya)) != nil, WakeSira.ekle(id, ad, nil, dosya) else { return .olmadi }

        _ = WakeGunluk.ortak   // gitti geri çağrısı kurulsun (günlük + "dosya" bildirimi)
        await withTaskGroup(of: Void.self) { g in
            g.addTask { await WakeSira.gonder(taban) }
            g.addTask { try? await Task.sleep(nanoseconds: 8_000_000_000) }
            await g.next()
            g.cancelAll()
        }
        return WakeSira.liste().contains { $0.id == id } ? .sirada : .gitti
    }
}

struct GozKestirmeleri: AppShortcutsProvider {
    static var appShortcuts: [AppShortcut] {
        AppShortcut(intent: GozeEkle(), phrases: ["\(.applicationName) ekle"],
                    shortTitle: "Göz'e Ekle", systemImageName: "eye")
        AppShortcut(intent: GozeNotlaEkle(), phrases: ["\(.applicationName) notla ekle"],
                    shortTitle: "Göz'e Notla Ekle", systemImageName: "square.and.pencil")
        AppShortcut(intent: ConchuAc(), phrases: ["\(.applicationName) Conch'u aç"],
                    shortTitle: "Conch'u Aç", systemImageName: "hifispeaker")
        AppShortcut(intent: PCKilitle(), phrases: ["\(.applicationName) PC'yi kilitle"],
                    shortTitle: "PC'yi Kilitle", systemImageName: "lock")
        AppShortcut(intent: SonFotoGonder(), phrases: ["\(.applicationName) son fotoğrafı gönder"],
                    shortTitle: "Son Fotoğrafı Gönder", systemImageName: "photo")
    }
}
