import UIKit
import UniformTypeIdentifiers
import ImageIO
import AVFoundation

final class ShareViewController: UIViewController {
    // iOS paylaşım uzantısını her zaman büyük sayfada açar (overFullScreen/şeffaf zemin yok sayılıyor);
    // boş bırakmak yerine sayfayı ortada büyük bir durum ekranı olarak kullanırız.
    private let simge = UIImageView()
    private let donen = UIActivityIndicatorView(style: .large)
    private let baslik = UILabel()
    private let alt = UILabel()
    private let azHareket = UIAccessibility.isReduceMotionEnabled

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground

        simge.isHidden = true
        simge.contentMode = .scaleAspectFit
        donen.startAnimating()
        baslik.text = L("Gönderiliyor")
        baslik.font = .preferredFont(forTextStyle: .title2).withTraits(.traitBold)
        baslik.adjustsFontForContentSizeCategory = true
        alt.font = .preferredFont(forTextStyle: .subheadline)
        alt.adjustsFontForContentSizeCategory = true
        alt.textColor = .secondaryLabel
        let yigin = UIStackView(arrangedSubviews: [donen, simge, baslik, alt])
        yigin.axis = .vertical
        yigin.alignment = .center
        yigin.spacing = 12
        yigin.setCustomSpacing(4, after: baslik)
        yigin.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(yigin)
        NSLayoutConstraint.activate([
            yigin.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            yigin.centerYAnchor.constraint(equalTo: view.safeAreaLayoutGuide.centerYAnchor, constant: -40),
            simge.heightAnchor.constraint(equalToConstant: 64),
            simge.widthAnchor.constraint(equalToConstant: 64),
        ])
        Task { await isle() }
    }

    private func sonuc(_ ad: String, _ renk: UIColor, _ metin: String) {
        let metin = L(metin)
        donen.stopAnimating(); donen.isHidden = true
        simge.image = UIImage(systemName: ad, withConfiguration: UIImage.SymbolConfiguration(pointSize: 56, weight: .semibold))
        simge.tintColor = renk
        simge.isHidden = false
        if !azHareket { simge.addSymbolEffect(.bounce) }
        baslik.text = metin
        view.accessibilityLabel = metin
        UIAccessibility.post(notification: .announcement, argument: metin)
    }

    // Altta neyin gittiği: alan adı ya da tür; yazı en az.
    private func ozet(_ ogeler: [Oge]) -> String {
        guard let o = ogeler.first else { return "" }
        let ilk: String
        switch o.tur {
        case "link": ilk = URL(string: o.url ?? "")?.host()?.replacingOccurrences(of: "www.", with: "") ?? "link"
        case "foto": ilk = L("fotoğraf")
        default: ilk = "video"
        }
        return ogeler.count > 1 ? "\(ilk) +\(ogeler.count - 1)" : ilk
    }

    private func isle() async {
        let sagliklar = (extensionContext?.inputItems as? [NSExtensionItem])?.flatMap { $0.attachments ?? [] } ?? []
        var gorulen = Set<String>()
        var eklenen: [Oge] = []
        let parti = UUID().uuidString  // bu paylaşımın hepsi PC'de tek parti (X-Parti)
        for p in sagliklar {
            if var o = await ogeAl(p) {
                if let u = o.url { if !gorulen.insert(u).inserted { continue } }
                o.parti = parti
                Sira.ekle(o)
                eklenen.append(o)
            }
        }
        alt.text = ozet(eklenen)

        // Arama yok: eşleşmedeki (Keychain, app group) son PC adresine en çok ~2 sn dene; gidemeyen sırada kalır,
        // uygulama açılınca gider. Video App Group varsa arka plan oturumuna verilir (eklenti kapanınca iOS bitirir),
        // yoksa uygulamaya kalır.
        if !Kopru.tasarruf, let t = Kasa.pcURL {
            await withTaskGroup(of: Void.self) { g in
                g.addTask { await Gonderici.gonder(taban: t, videoDahil: Arka.acik) }
                g.addTask { try? await Task.sleep(nanoseconds: 2_000_000_000) }
                await g.next()
                g.cancelAll()
            }
        }
        let kalan = Sira.oku().filter { $0.durum == "bekliyor" }
        if kalan.isEmpty {
            sonuc("checkmark.circle.fill", .systemGreen, "Gitti")
            UINotificationFeedbackGenerator().notificationOccurred(.success)
        } else if kalan.allSatisfy({ $0.arka != nil }) {
            sonuc("arrow.up.circle.fill", .systemGreen, "Gidiyor")
            UINotificationFeedbackGenerator().notificationOccurred(.success)
        } else {
            sonuc("tray.and.arrow.down.fill", .systemOrange, "Sırada")
            UINotificationFeedbackGenerator().notificationOccurred(.warning)
        }
        if !Sira.grupVar { Kopru.birak() }  // uygulama listesinde görünsün, gidemeyenleri o yollasın

        try? await Task.sleep(nanoseconds: 1_400_000_000)  // sonucu okuyacak kadar
        extensionContext?.completeRequest(returningItems: nil)
    }

    private func yeni(_ tur: String) -> Oge {
        Oge(id: UUID().uuidString, tur: tur, dosya: nil, kucuk: nil, url: nil, ad: nil,
            tarih: Date(), durum: "bekliyor")
    }

    private func ogeAl(_ p: NSItemProvider) async -> Oge? {
        if p.hasItemConformingToTypeIdentifier(UTType.movie.identifier) { return await video(p) }
        if p.hasItemConformingToTypeIdentifier(UTType.image.identifier) { return await foto(p) }
        if p.hasItemConformingToTypeIdentifier(UTType.url.identifier) {
            if let u = (try? await p.loadItem(forTypeIdentifier: UTType.url.identifier)) as? URL, !u.isFileURL {
                var o = yeni("link"); o.url = u.absoluteString; return o
            }
            return nil
        }
        if p.hasItemConformingToTypeIdentifier(UTType.plainText.identifier),
           let s = (try? await p.loadItem(forTypeIdentifier: UTType.plainText.identifier)) as? String,
           let l = try? NSDataDetector(types: NSTextCheckingResult.CheckingType.link.rawValue)
                .firstMatch(in: s, range: NSRange(s.startIndex..., in: s))?.url {
            var o = yeni("link"); o.url = l.absoluteString; return o
        }
        return nil
    }

    private func foto(_ p: NSItemProvider) async -> Oge? {
        let veri: Data? = await withCheckedContinuation { c in
            p.loadDataRepresentation(forTypeIdentifier: UTType.image.identifier) { d, _ in c.resume(returning: d) }
        }
        guard let veri, let j = jpeg(veri, 2048, 0.85) else { return nil }
        var o = yeni("foto")
        o.dosya = o.id + ".jpg"; o.kucuk = o.id + "_k.jpg"; o.ad = "foto.jpg"
        try? j.write(to: Sira.dosyaURL(o.dosya!))
        if let k = jpeg(veri, 300, 0.7) { try? k.write(to: Sira.dosyaURL(o.kucuk!)) }
        return o
    }

    private func video(_ p: NSItemProvider) async -> Oge? {
        var o = yeni("video")
        let id = o.id
        let kaynak: (URL, String)? = await withCheckedContinuation { c in
            p.loadFileRepresentation(forTypeIdentifier: UTType.movie.identifier) { u, _ in
                guard let u else { c.resume(returning: nil); return }
                let hedef = Sira.dosyaURL(id + "." + (u.pathExtension.isEmpty ? "mov" : u.pathExtension))
                try? FileManager.default.removeItem(at: hedef)
                do { try FileManager.default.copyItem(at: u, to: hedef); c.resume(returning: (hedef, u.lastPathComponent)) }
                catch { c.resume(returning: nil) }
            }
        }
        guard let (hedef, ad) = kaynak else { return nil }
        o.dosya = hedef.lastPathComponent; o.ad = ad
        let g = AVAssetImageGenerator(asset: AVURLAsset(url: hedef))
        g.appliesPreferredTrackTransform = true
        g.maximumSize = CGSize(width: 300, height: 300)
        if let im = try? await g.image(at: .zero).image,
           let d = UIImage(cgImage: im).jpegData(compressionQuality: 0.7) {
            o.kucuk = id + "_k.jpg"
            try? d.write(to: Sira.dosyaURL(o.kucuk!))
        }
        return o
    }

    private func jpeg(_ veri: Data, _ en: Int, _ kalite: Double) -> Data? { Gorsel.jpeg(veri, en, kalite) }
}

private extension UIFont {
    func withTraits(_ t: UIFontDescriptor.SymbolicTraits) -> UIFont {
        guard let d = fontDescriptor.withSymbolicTraits(t) else { return self }
        return UIFont(descriptor: d, size: 0)
    }
}
