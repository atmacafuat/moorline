import UIKit
import UniformTypeIdentifiers

// Paylaş › Wake: seçilenleri olduğu gibi (dönüştürmeden) PC'nin İndirilenler\Wake klasörüne yollar.
// PC adresi eşleşmedeki (Keychain, app group) son Göz adresi, sabitlenmiş TLS 8787. Dosyadan akışla gider (belleğe alınmaz).
// Klasör paylaşılırsa içindeki dosyalar yapısıyla (X-Klasor) gider. PC'ye ulaşılamazsa WakeSira'ya bırakır ("Sırada"),
// uygulama PC'yi bulunca aynı X-Id ile yollar; 60 MB üstü sıraya sığmaz → "PC yok".
// Dosyasız web bağlantısı (Safari) PC'nin tarayıcısında açılır: POST /telefon/ac, PC'de "ac" izni.
final class ShareViewController: UIViewController {
    private let simge = UIImageView()
    private let donen = UIActivityIndicatorView(style: .large)
    private let cubuk = UIProgressView(progressViewStyle: .default)
    private let baslik = UILabel()
    private let alt = UILabel()
    private let azHareket = UIAccessibility.isReduceMotionEnabled

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .systemBackground
        simge.isHidden = true
        simge.contentMode = .scaleAspectFit
        donen.startAnimating()
        baslik.text = "Wake"
        baslik.font = .systemFont(ofSize: UIFont.preferredFont(forTextStyle: .title2).pointSize, weight: .bold)
        alt.font = .monospacedDigitSystemFont(ofSize: UIFont.preferredFont(forTextStyle: .subheadline).pointSize, weight: .regular)
        alt.textColor = .secondaryLabel
        cubuk.isHidden = true
        cubuk.tintColor = .label
        let yigin = UIStackView(arrangedSubviews: [donen, simge, baslik, alt, cubuk])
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
            cubuk.widthAnchor.constraint(equalToConstant: 220),
        ])
        Task { await isle() }
    }

    private func isle() async {
        let saglayicilar = (extensionContext?.inputItems as? [NSExtensionItem])?.flatMap { $0.attachments ?? [] } ?? []
        if let link = await webLinki(saglayicilar) { return await pcdeAc(link) }
        let fm = FileManager.default
        let kok = fm.temporaryDirectory.appendingPathComponent("wake-" + UUID().uuidString, isDirectory: true)
        defer { try? fm.removeItem(at: kok) }
        var parcalar: [WakeParca] = []
        for (i, p) in saglayicilar.enumerated() {
            if let u = await kopyala(p, kok.appendingPathComponent(String(i), isDirectory: true)) { parcalar += Self.parcala(u) }
        }
        guard !parcalar.isEmpty else { return await bitir("exclamationmark.triangle.fill", .systemOrange, "Dosya yok") }

        guard Kasa.kayit?.onay == true else { return await bitir("lock.fill", .systemOrange, "Eşleşme yok") }
        guard let goz = Kasa.pcURL, let taban = Wake.taban(goz) else {
            return await sirala(parcalar)
        }
        switch await Wake.durum(taban) {
        case 200?: break
        case 401?, 403?: return await bitir("lock.fill", .systemOrange, "Eşleşme yok")
        default: return await sirala(parcalar)
        }

        let toplam: Int64 = max(parcalar.reduce(Int64(0)) { $0 + $1.boy }, 1)
        let bas = Date()
        var giden: Int64 = 0
        donen.stopAnimating(); donen.isHidden = true
        cubuk.isHidden = false
        for (i, pr) in parcalar.enumerated() {
            let onceki = giden
            let kod: Int? = await yolla(pr, taban) { [weak self] n in
                guard let self else { return }
                let g = onceki + n
                self.cubuk.setProgress(Float(Double(g) / Double(toplam)), animated: true)
                self.alt.text = "\(Int(Double(g) * 100 / Double(toplam)))% · \(Self.hiz(g, bas))"
            }
            guard let kod else { return await sirala(Array(parcalar[i...])) }  // ağ koptu: kalanlar sıraya
            guard kod == 200 else { return await bitir("exclamationmark.triangle.fill", .systemRed, "Gönderilemedi") }
            giden += pr.boy
        }
        alt.text = (parcalar.count > 1 ? String(localized: "\(parcalar.count) dosya · ") : "") + Self.hiz(toplam, bas)
        await bitir("checkmark.circle.fill", .systemGreen, "Gitti")
    }

    // Yalnız gerçek dosya yoksa. Tarayıcı bağlantının yanına özellik listesi ya da düz metin koyar; onlar dosya sayılmaz.
    private func webLinki(_ l: [NSItemProvider]) async -> URL? {
        for p in l {
            if p.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier) { return nil }
            let turler: [UTType] = p.registeredTypeIdentifiers.compactMap { UTType($0) }
            for t in turler where !t.conforms(to: .url) && !t.conforms(to: .propertyList) && !t.conforms(to: .plainText) {
                if t.conforms(to: .data) || t.conforms(to: .directory) { return nil }
            }
        }
        for p in l where p.hasItemConformingToTypeIdentifier(UTType.url.identifier) {
            if let u = (try? await p.loadItem(forTypeIdentifier: UTType.url.identifier)) as? URL,
               let s = u.scheme?.lowercased(), s == "http" || s == "https" { return u }
        }
        return nil
    }

    // Tek deneme, sıraya alınmaz: saatler sonra PC'de sekme açılmasın.
    private func pcdeAc(_ u: URL) async {
        guard Kasa.kayit?.onay == true else { return await bitir("lock.fill", .systemOrange, "Eşleşme yok") }
        guard let taban = Kasa.pcURL,
              let govde = try? JSONSerialization.data(withJSONObject: ["url": u.absoluteString]) else {
            return await bitir("wifi.slash", .systemOrange, "PC yok")
        }
        var r = Gonderici.istek("telefon/ac", taban)
        r.httpMethod = "POST"
        r.timeoutInterval = 8
        r.setValue("application/json", forHTTPHeaderField: "Content-Type")
        guard let (d, y) = try? await Gonderici.oturum.upload(for: r, from: govde) else {
            return await bitir("wifi.slash", .systemOrange, "PC yok")
        }
        let j = (try? JSONSerialization.jsonObject(with: d)) as? [String: Any]
        let izinYok: Bool = (j?["hata"] as? String) == "izin"
        switch (y as? HTTPURLResponse)?.statusCode {
        case 200?: await bitir("checkmark.circle.fill", .systemGreen, "PC'de açıldı")
        case 403? where izinYok: await bitir("lock.fill", .systemOrange, "İzin kapalı")
        case 401?, 403?: await bitir("lock.fill", .systemOrange, "Eşleşme yok")
        default: await bitir("exclamationmark.triangle.fill", .systemRed, "Gönderilemedi")
        }
    }

    // PC yok: sığanlar WakeSira'ya (uygulama PC'yi bulunca yollar). Biri sığmadıysa dürüstçe "PC yok".
    private func sirala(_ l: [WakeParca]) async {
        var hepsi = true
        for p in l where !WakeSira.ekle(p.id, p.url.lastPathComponent, p.klasor, p.url) { hepsi = false }
        if hepsi {
            await bitir("tray.full.fill", .systemBlue, "Sırada")
        } else {
            await bitir("wifi.slash", .systemOrange, "PC yok")
        }
    }

    private static func hiz(_ bayt: Int64, _ bas: Date) -> String {
        String(format: "%.0f MB/s", Double(bayt) / max(Date().timeIntervalSince(bas), 0.001) / 1_000_000)
    }

    // Dosya → tek parça; klasör → içindeki her dosya, X-Klasor = "Klasör/alt/yol" (gizliler atlanır).
    private nonisolated static func parcala(_ u: URL) -> [WakeParca] {
        guard (try? u.resourceValues(forKeys: [.isDirectoryKey]))?.isDirectory == true else {
            return [WakeParca(url: u, klasor: nil)]
        }
        let kokSayi: Int = u.resolvingSymlinksInPath().pathComponents.count
        let ad: String = u.lastPathComponent
        let e = FileManager.default.enumerator(at: u, includingPropertiesForKeys: [.isRegularFileKey, .fileSizeKey],
                                               options: [.skipsHiddenFiles])
        var l: [WakeParca] = []
        while let f = e?.nextObject() as? URL {
            guard (try? f.resourceValues(forKeys: [.isRegularFileKey]))?.isRegularFile == true else { continue }
            let tum: [String] = f.resolvingSymlinksInPath().pathComponents
            let ara: [String] = Array(tum.dropFirst(kokSayi).dropLast())
            let yol: String = ([ad] + ara).joined(separator: "/")
            l.append(WakeParca(url: f, klasor: yol))
        }
        return l
    }

    // Sağlayıcının asıl dosyası (foto HEIC, video mov, belge kendi türü) ya da klasörü geçici klasöre kopyalanır.
    private func kopyala(_ p: NSItemProvider, _ dizin: URL) async -> URL? {
        let turler = p.registeredTypeIdentifiers.compactMap { UTType($0) }
        guard let tur = turler.first(where: { $0.conforms(to: .movie) })
                ?? turler.first(where: { $0.conforms(to: .image) })
                ?? turler.first(where: { $0.conforms(to: .data) && !$0.conforms(to: .url) })
                ?? turler.first(where: { $0.conforms(to: .directory) }) else { return nil }
        let oneri = p.suggestedName
        let sonuc: URL? = await withCheckedContinuation { (c: CheckedContinuation<URL?, Never>) in
            _ = p.loadFileRepresentation(forTypeIdentifier: tur.identifier) { u, _ in
                c.resume(returning: u.flatMap { Self.tasi($0, dizin, oneri) })
            }
        }
        guard sonuc == nil, tur.conforms(to: .directory),
              p.hasItemConformingToTypeIdentifier(UTType.fileURL.identifier) else { return sonuc }
        // Klasör kopyası gelmediyse: Dosyalar'ın verdiği yerinde URL (güvenlik kapsamıyla).
        return await withCheckedContinuation { (c: CheckedContinuation<URL?, Never>) in
            p.loadItem(forTypeIdentifier: UTType.fileURL.identifier, options: nil) { o, _ in
                guard let k = o as? URL else { c.resume(returning: nil); return }
                let izin = k.startAccessingSecurityScopedResource()
                defer { if izin { k.stopAccessingSecurityScopedResource() } }
                c.resume(returning: Self.tasi(k, dizin, oneri))
            }
        }
    }

    private nonisolated static func tasi(_ u: URL, _ dizin: URL, _ oneri: String?) -> URL? {
        var ad = u.lastPathComponent
        if let o = oneri, !o.isEmpty {
            ad = (o as NSString).pathExtension.isEmpty && !u.pathExtension.isEmpty ? o + "." + u.pathExtension : o
        }
        let hedef = dizin.appendingPathComponent(ad.replacingOccurrences(of: "/", with: "_"))
        do {
            try FileManager.default.createDirectory(at: dizin, withIntermediateDirectories: true)
            try FileManager.default.copyItem(at: u, to: hedef)
            return hedef
        } catch {
            return nil
        }
    }

    // nil: ağ hatası (sıraya alınır); değilse HTTP kodu.
    private func yolla(_ p: WakeParca, _ taban: URL, _ ilerle: @escaping @MainActor (Int64) -> Void) async -> Int? {
        let r = Wake.alIstegi(taban, id: p.id, ad: p.url.lastPathComponent, klasor: p.klasor)
        guard let (_, y) = try? await Gonderici.oturum.upload(for: r, fromFile: p.url, delegate: WakeIlerleme(ilerle)) else { return nil }
        return (y as? HTTPURLResponse)?.statusCode ?? 0
    }

    private func bitir(_ ad: String, _ renk: UIColor, _ metin: String) async {
        let metin = L(metin)
        donen.stopAnimating(); donen.isHidden = true
        cubuk.isHidden = true
        simge.image = UIImage(systemName: ad, withConfiguration: UIImage.SymbolConfiguration(pointSize: 56, weight: .semibold))
        simge.tintColor = renk
        simge.isHidden = false
        if !azHareket { simge.addSymbolEffect(.bounce) }
        baslik.text = metin
        view.accessibilityLabel = metin
        UIAccessibility.post(notification: .announcement, argument: metin)
        UINotificationFeedbackGenerator().notificationOccurred(renk == .systemGreen ? .success : .warning)
        try? await Task.sleep(nanoseconds: 900_000_000)  // pıt: sonucu görecek kadar
        extensionContext?.completeRequest(returningItems: nil)
    }
}

// Gönderilecek tek dosya; X-Id baştan sabit (sıradan yeniden gönderimde PC çift kaydetmez).
private struct WakeParca {
    let id = UUID().uuidString
    let url: URL
    let klasor: String?
    var boy: Int64 { Int64((try? url.resourceValues(forKeys: [.fileSizeKey]))?.fileSize ?? 0) }
}
