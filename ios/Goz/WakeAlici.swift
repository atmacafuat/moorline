import Foundation
import Photos
import UIKit
import UniformTypeIdentifiers

// Wake, PC → telefon: uygulama öndeyken PC'nin Wake kuyruğu birkaç saniyede bir sorulur (Ana, saat).
// PC yanıt verince önce WakeSira'dakiler (PC yokken uzantının bıraktıkları) PC'ye gider.
// Gelen foto/video Fotoğraflar'a, diğerleri Dosyalar › Helm › Wake'e; Fotoğraflar izni yoksa ya da kabul etmezse
// o da Dosyalar'da kalır. Kaydedince PC'ye "aldım" denir; denmezse PC iki dakika sonra yeniden sunar.
@MainActor
final class WakeAlici {
    static let ortak = WakeAlici()
    private var mesgul = false
    private var siraTakildi = false   // son denemede sıradan hiçbir şey gitmedi (uygulama yeniden öne gelince unutulur)

    private init() {
        NotificationCenter.default.addObserver(forName: UIApplication.didBecomeActiveNotification, object: nil, queue: .main) { _ in
            MainActor.assumeIsolated { WakeAlici.ortak.siraTakildi = false }
        }
    }

    static var klasor: URL {
        let k = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0].appendingPathComponent("Wake", isDirectory: true)
        try? FileManager.default.createDirectory(at: k, withIntermediateDirectories: true)
        return k
    }

    func yokla(_ goz: URL) async {
        guard !mesgul, !Demo.acik, let t = Wake.taban(goz) else { return }
        mesgul = true
        defer { mesgul = false }
        var r = Gonderici.istek("wake/kuyruk", t)
        r.timeoutInterval = 4
        let cevap = try? await Gonderici.oturum.data(for: r)
        let kod = (cevap?.1 as? HTTPURLResponse)?.statusCode
        WakeGunluk.ortak.erisim = kod
        guard let (d, _) = cevap, kod == 200 else { return }
        let sirada = WakeSira.pano.numberOfItems
        if sirada > 0 {   // PC yokken uzantının sıraya aldıkları
            // Takılan sıra her yoklamada ekranı uyanık tutup bırakmaz (kilit sayacı hep baştan başlardı); biri gidince yine tutar.
            if !siraTakildi { UyanikTut.ayarla("aktarimSira", true) }
            await WakeSira.gonder(t)
            UyanikTut.ayarla("aktarimSira", false)
            siraTakildi = WakeSira.pano.numberOfItems >= sirada
        }
        guard let j = (try? JSONSerialization.jsonObject(with: d)) as? [String: Any],
              let l = j["ogeler"] as? [[String: Any]] else { return }
        for o in l {
            guard let id = o["id"] as? String, let ad = o["ad"] as? String else { continue }
            // Daha önce indi ama "aldım" PC'ye ulaşmadı: yeniden indirme, yalnız onayla.
            if WakeGunluk.ortak.alindi(id) { await aldim(id, t); continue }
            let boy = (o["boy"] as? NSNumber)?.int64Value ?? 0
            WakeGunluk.ortak.canliBas(id, ad, boy, .gelen)
            let bas = Date()
            guard let yer = await al(id, ad, t) else { WakeGunluk.ortak.canliBit(id); return }
            WakeGunluk.ortak.ekle(WakeKayit(id: id, ad: ad, boy: boy, zaman: Date(), yon: .gelen,
                                            sure: Date().timeIntervalSince(bas), dosya: yer.dosya, varlik: yer.varlik))
            UINotificationFeedbackGenerator().notificationOccurred(.success)
            await aldim(id, t)   // kayıttan sonra: onay kaybolsa da öğe tanınır
        }
    }

    // Kaydedilen dosyanın Wake klasöründeki adı (Fotoğraflar'a geçtiyse "" + PHAsset kimliği); olmadıysa nil.
    private func al(_ id: String, _ ad: String, _ t: URL) async -> (dosya: String, varlik: String?)? {
        var r = Gonderici.istek("wake/dosya/\(id)", t)
        r.timeoutInterval = 60
        guard let (gecici, y) = try? await Gonderici.oturum.download(for: r),
              (y as? HTTPURLResponse)?.statusCode == 200 else { return nil }
        guard let dosya = Self.tasi(gecici, ad) else { return nil }
        let varlik = await Self.fotograflara(dosya)
        if let varlik { return ("", varlik.isEmpty ? nil : varlik) }
        return (dosya.lastPathComponent, nil)
    }

    // PC'ye "aldım"; kaybolursa birkaç kez yeniden (404: PC öğeyi zaten silmiş).
    private func aldim(_ id: String, _ t: URL) async {
        var a = Gonderici.istek("wake/aldim/\(id)", t)
        a.httpMethod = "POST"
        a.timeoutInterval = 5
        for deneme in 0..<3 {
            if deneme > 0 { try? await Task.sleep(for: .seconds(deneme)) }
            guard let (_, y) = try? await Gonderici.oturum.upload(for: a, from: Data()),
                  let kod = (y as? HTTPURLResponse)?.statusCode else { continue }
            if kod == 200 || kod == 404 { return }
        }
    }

    // İndirilen geçici dosya Wake klasörüne, PC'deki adıyla; ad varsa "ad (2).uz".
    private static func tasi(_ gecici: URL, _ ad: String) -> URL? {
        var temiz = ad.replacingOccurrences(of: "/", with: "_").replacingOccurrences(of: ":", with: "_")
        while temiz.hasPrefix(".") { temiz.removeFirst() }
        if temiz.isEmpty { temiz = "dosya" }
        let kok = (temiz as NSString).deletingPathExtension, uz = (temiz as NSString).pathExtension
        let fm = FileManager.default
        for n in 1...9999 {
            let isim = n == 1 ? temiz : "\(kok) (\(n))" + (uz.isEmpty ? "" : "." + uz)
            let h = klasor.appendingPathComponent(isim)
            if fm.fileExists(atPath: h.path) { continue }
            do { try fm.moveItem(at: gecici, to: h); return h } catch { return nil }
        }
        return nil
    }

    // Foto/video: Fotoğraflar'a taşınır (okuma-yazma izni: Wake ekranı sonra önizler). Dönen: PHAsset kimliği
    // ("" kimlik alınamadı); nil ise taşınmadı, dosya Wake klasöründe kalır.
    private static func fotograflara(_ dosya: URL) async -> String? {
        guard let tur = UTType(filenameExtension: dosya.pathExtension) else { return nil }
        let video = tur.conforms(to: .movie)
        guard video || tur.conforms(to: .image) else { return nil }
        let izin = await PHPhotoLibrary.requestAuthorization(for: .readWrite)
        guard izin == .authorized || izin == .limited else { return nil }
        let kutu = Kimlik()
        do {
            try await PHPhotoLibrary.shared().performChanges {
                let s = PHAssetResourceCreationOptions()
                s.shouldMoveFile = true
                let istek = PHAssetCreationRequest.forAsset()
                istek.addResource(with: video ? .video : .photo, fileURL: dosya, options: s)
                kutu.id = istek.placeholderForCreatedAsset?.localIdentifier
            }
        } catch {
            return nil  // biçimi Fotoğraflar almadı: Dosyalar'da kalır
        }
        return kutu.id ?? ""
    }

    private final class Kimlik: @unchecked Sendable { var id: String? }

    // Fotoğraflar'daki öğeyi siler (iOS kendi onayını sorar). Kimlik yok / bulunamadı: true (yalnız kayıt gider);
    // vazgeçilirse false.
    static func fotoSil(_ kimlik: String?) async -> Bool {
        guard let kimlik, !Demo.acik else { return true }
        let l = PHAsset.fetchAssets(withLocalIdentifiers: [kimlik], options: nil)
        guard l.count > 0 else { return true }
        do {
            try await PHPhotoLibrary.shared().performChanges { PHAssetChangeRequest.deleteAssets(l) }
            return true
        } catch {
            return false
        }
    }

    // Fotoğraflar'daki Wake öğesini önizleme için geçici dosyaya çıkarır. İzin yok / silinmiş / kimlik yok → nil.
    static func disaAktar(_ kimlik: String?) async -> URL? {
        guard let kimlik, !Demo.acik else { return nil }
        var izin = PHPhotoLibrary.authorizationStatus(for: .readWrite)
        if izin == .notDetermined { izin = await PHPhotoLibrary.requestAuthorization(for: .readWrite) }
        guard izin == .authorized || izin == .limited,
              let a = PHAsset.fetchAssets(withLocalIdentifiers: [kimlik], options: nil).firstObject else { return nil }
        let l = PHAssetResource.assetResources(for: a)
        guard let r = l.first(where: { $0.type == .photo || $0.type == .video }) ?? l.first else { return nil }
        let fm = FileManager.default
        let k = fm.temporaryDirectory.appendingPathComponent("wake-onizle", isDirectory: true)
        try? fm.removeItem(at: k)
        try? fm.createDirectory(at: k, withIntermediateDirectories: true)
        let h = k.appendingPathComponent(r.originalFilename)
        let o = PHAssetResourceRequestOptions()
        o.isNetworkAccessAllowed = true  // iCloud'daysa indirir
        let tamam: Bool = await withCheckedContinuation { c in
            PHAssetResourceManager.default().writeData(for: r, toFile: h, options: o) { c.resume(returning: $0 == nil) }
        }
        return tamam ? h : nil
    }
}
