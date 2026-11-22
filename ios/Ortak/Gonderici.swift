import Foundation

enum Gonderici {
    // Sabitlenmiş TLS (Sabitleyici); yanıtlar Kasa.denetle'den geçer.
    static let oturum: Oturum = {
        let c = URLSessionConfiguration.ephemeral
        c.timeoutIntervalForRequest = 60
        c.timeoutIntervalForResource = 3600
        c.urlCache = nil  // telefonda ağ önbelleği yok; kareler Kareler.dizin'e yazılır
        c.requestCachePolicy = .reloadIgnoringLocalCacheData
        return Oturum(s: Sabitleyici.oturum(c))
    }()

    // Her istek eşleşme jetonuyla (PROTOCOL-V2 §5). Kayıt yoksa başlıksız; sabit de yok, bağlantı kurulmaz.
    static func istek(_ yol: String, _ taban: URL) -> URLRequest {
        var r = URLRequest(url: taban.appendingPathComponent(yol))
        if let j = Kasa.kayit?.jeton { r.setValue("Bearer \(j)", forHTTPHeaderField: "Authorization") }
        return r
    }

    // PC adını döner; 200 değilse nil.
    static func durum(_ taban: URL) async -> String? {
        if Demo.acik { return Demo.durum == "pcyok" ? nil : "Bilgisayar" }
        var r = istek("durum", taban)
        r.timeoutInterval = 5
        guard let (d, y) = try? await oturum.data(for: r),
              (y as? HTTPURLResponse)?.statusCode == 200,
              let j = try? JSONSerialization.jsonObject(with: d) as? [String: Any] else { return nil }
        return j["ad"] as? String ?? ""
    }

    // GET yardımcısı; 200 değilse nil.
    static func al(_ yol: String, _ taban: URL) async -> Data? {
        if Demo.acik { return nil }
        var r = istek(yol, taban)
        r.timeoutInterval = 8
        guard let (d, y) = try? await oturum.data(for: r),
              (y as? HTTPURLResponse)?.statusCode == 200 else { return nil }
        return d
    }

    // JSON POST; 200 ise true.
    static func postJson(_ yol: String, _ taban: URL, _ govde: [String: String]) async -> Bool {
        if Demo.acik { return true }
        var r = istek(yol, taban)
        r.httpMethod = "POST"
        r.timeoutInterval = 10
        r.setValue("application/json", forHTTPHeaderField: "Content-Type")
        guard let d = try? JSONSerialization.data(withJSONObject: govde),
              let (_, y) = try? await oturum.upload(for: r, from: d) else { return false }
        return (y as? HTTPURLResponse)?.statusCode == 200
    }

    // JSON POST, yanıt gövdesiyle (v10: /soru, /goruldu); ağ hatasında nil. 400 gövdesi de döner (ok: false).
    static func postYanit(_ yol: String, _ taban: URL, _ govde: [String: Any], sure: TimeInterval = 10) async -> [String: Any]? {
        if Demo.acik { return ["ok": true, "cevap": "Kancayı ilk saniyede veriyor: el yakın plan, ses yok, yazı yok. [0:03] civarı kesme ritmi hızlanıyor.", "maliyet": 0.0021] }
        var r = istek(yol, taban)
        r.httpMethod = "POST"
        r.timeoutInterval = sure
        r.setValue("application/json", forHTTPHeaderField: "Content-Type")
        guard let d = try? JSONSerialization.data(withJSONObject: govde),
              let (cev, _) = try? await oturum.upload(for: r, from: d) else { return nil }
        return (try? JSONSerialization.jsonObject(with: cev)) as? [String: Any] ?? [:]
    }

    // Link/foto üçerli, hata olan turdan sonra durur, kalanlar bekliyor kalır.
    // Video: arka plan oturumu varsa ona verilir, beklenmez (iOS kilitliyken/eklenti kapanınca da bitirir);
    // yoksa (App Group'suz imza) eski yol: en sonda, ön planda, tek tek.
    static func gonder(taban: URL, videoDahil: Bool) async {
        if Demo.acik { return }
        var isler: [Oge] = []
        for o in Sira.oku().filter({ $0.durum == "bekliyor" && (videoDahil || $0.tur != "video") })
            .sorted(by: { $0.tarih < $1.tarih }) {
            if o.tur != "link" {
                guard let d = o.dosya, FileManager.default.fileExists(atPath: Sira.dosyaURL(d).path) else {
                    Sira.sil(o.id); continue
                }
            }
            isler.append(o)
        }
        // Parti: öğede kayıtlı (paylaşım oturumu) yoksa bu çağrı tek parti; toplam = partideki tüm öğeler (gidenler dahil).
        let cagri = UUID().uuidString
        let hepsi = Sira.oku()
        let partiler = Dictionary(grouping: isler, by: { $0.parti ?? cagri }).mapValues { grup in
            max(grup.count, grup[0].parti.map { p in hepsi.filter { $0.parti == p }.count } ?? 0)
        }
        if Arka.acik {
            for o in isler where o.tur == "video" {
                if Task.isCancelled { return }
                // ponytail: 2 sa sonra "yolda" sayılmaz; görev gerçekten sürüyorsa PC 409 verir, çift yükleme olmaz.
                if let a = o.arka, Date().timeIntervalSince(a) < 2 * 3600 { continue }
                let p = o.parti ?? cagri
                await arkayaVer(o, taban, parti: p, toplam: partiler[p] ?? 1)
            }
        }
        let hafif = isler.filter { $0.tur != "video" }
        for bas in stride(from: 0, to: hafif.count, by: 3) {
            if Task.isCancelled { return }
            let tur = hafif[bas..<min(bas + 3, hafif.count)]
            let sonuclar = await withTaskGroup(of: (String, Bool).self) { g in
                for o in tur {
                    let p = o.parti ?? cagri, n = partiler[p] ?? 1
                    g.addTask { (o.id, await yolla(o, taban, parti: p, toplam: n)) }
                }
                return await g.reduce(into: [(String, Bool)]()) { $0.append($1) }
            }
            // Sira dosyası tek yerden yazılsın diye işaretleme burada, sırayla.
            for (id, ok) in sonuclar where ok { Sira.gitti(id) }
            if sonuclar.contains(where: { !$0.1 }) { return }
        }
        guard !Arka.acik else { return }
        for o in isler where o.tur == "video" {
            if Task.isCancelled { return }
            let p = o.parti ?? cagri
            if await yolla(o, taban, parti: p, toplam: partiler[p] ?? 1) { Sira.gitti(o.id) } else { return }
        }
    }

    static func ogeIstegi(_ o: Oge, _ taban: URL, parti: String, toplam: Int, baslangic: Int64 = 0) -> URLRequest {
        var r = istek("oge", taban)
        r.httpMethod = "POST"
        r.setValue(o.id, forHTTPHeaderField: "X-Id")
        r.setValue(parti, forHTTPHeaderField: "X-Parti")
        r.setValue(String(toplam), forHTTPHeaderField: "X-Toplam")
        r.setValue("telefon", forHTTPHeaderField: "X-Kaynak")
        r.setValue(o.tur, forHTTPHeaderField: "X-Tur")
        // Yalnız ASCII: .alphanumerics Türkçe harfleri de sayar, başlığa ham "ş" girerdi.
        let izin = CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.-_")
        r.setValue((o.ad ?? "").addingPercentEncoding(withAllowedCharacters: izin) ?? "", forHTTPHeaderField: "X-Ad")
        if let n = o.istek, !n.isEmpty {
            r.setValue(n.addingPercentEncoding(withAllowedCharacters: izin) ?? "", forHTTPHeaderField: "X-Not")
        }
        if baslangic > 0 { r.setValue(String(baslangic), forHTTPHeaderField: "X-Baslangic") }
        r.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type")
        return r
    }

    // v10 HEAD /oge/<id> → X-Alinan: PC'deki yarım dosyanın boyu; -1 öğe tamam, 0 yok.
    // Ağ hatasında nil; ucu bilmeyen (eski) PC'de 0 (baştan yollanır).
    static func alinan(_ id: String, _ taban: URL) async -> Int64? {
        var r = istek("oge/\(id)", taban)
        r.httpMethod = "HEAD"
        r.timeoutInterval = 8
        guard let (_, y) = try? await oturum.data(for: r) else { return nil }
        guard let h = y as? HTTPURLResponse, h.statusCode == 200,
              let s = h.value(forHTTPHeaderField: "X-Alinan"), let n = Int64(s) else { return 0 }
        return n
    }

    // Dosyanın n. bayttan sonrası geçici dosyaya, 1 MB parçalarla (500 MB video belleğe alınmaz). n <= 0: dosyanın kendisi.
    static func parca(_ kaynak: URL, _ n: Int64, _ ad: String) -> URL? {
        guard n > 0 else { return kaynak }
        let fm = FileManager.default
        let hedef = Sira.dosyaURL(ad)
        try? fm.removeItem(at: hedef)
        guard fm.createFile(atPath: hedef.path, contents: nil),
              let oku = try? FileHandle(forReadingFrom: kaynak),
              let yaz = try? FileHandle(forWritingTo: hedef) else { return nil }
        defer { try? oku.close(); try? yaz.close() }
        do {
            try oku.seek(toOffset: UInt64(n))
            while true {
                let bitti: Bool = try autoreleasepool {
                    guard let d = try oku.read(upToCount: 1 << 20), !d.isEmpty else { return true }
                    try yaz.write(contentsOf: d)
                    return false
                }
                if bitti { break }
            }
        } catch {
            try? fm.removeItem(at: hedef)
            return nil
        }
        return hedef
    }

    private enum Sonuc { case tamam, cakisma(Int64), hata }

    private static func yolla(_ o: Oge, _ taban: URL, parti: String, toplam: Int) async -> Bool {
        if o.tur == "link" {
            let r = ogeIstegi(o, taban, parti: parti, toplam: toplam)
            guard let (_, y) = try? await oturum.upload(for: r, from: Data((o.url ?? "").utf8)) else { return false }
            return (y as? HTTPURLResponse)?.statusCode == 200
        }
        // Daha önce denendiyse PC'de yarım kalmış olabilir: önce sor.
        var bas: Int64 = 0
        if o.gonderilen != nil || o.arka != nil {
            guard let n = await alinan(o.id, taban) else { return false }
            bas = n
        }
        // İlk deneme; koparsa HEAD'le kaldığı yerden; 409 gelirse dönen "alinan" ile bir kez daha.
        for _ in 0..<3 {
            if bas < 0 { return true }
            switch await dosyaYolla(o, taban, parti: parti, toplam: toplam, bas: bas) {
            case .tamam: return true
            case .cakisma(let n): bas = n
            case .hata:
                guard let n = await alinan(o.id, taban) else { return false }
                bas = n
            }
        }
        return false
    }

    private static func dosyaYolla(_ o: Oge, _ taban: URL, parti: String, toplam: Int, bas: Int64) async -> Sonuc {
        let kaynak = Sira.dosyaURL(o.dosya ?? "")
        guard let govde = parca(kaynak, bas, o.id + ".parca") else { return .hata }
        defer { if govde != kaynak { try? FileManager.default.removeItem(at: govde) } }
        Sira.guncelle(o.id) { $0.gonderilen = bas }
        let r = ogeIstegi(o, taban, parti: parti, toplam: toplam, baslangic: bas)
        guard let (d, y) = try? await oturum.upload(for: r, fromFile: govde, delegate: Ilerleme(o.id, bas)) else { return .hata }
        switch (y as? HTTPURLResponse)?.statusCode {
        case 200: return .tamam
        case 409:
            let j = (try? JSONSerialization.jsonObject(with: d)) as? [String: Any]
            if let n = (j?["alinan"] as? NSNumber)?.int64Value { return .cakisma(n) }
            return .hata
        default: return .hata
        }
    }

    // Video arka plan oturumuna: daha önce denendiyse HEAD; -1 ise gitti, değilse kalan kısım.
    private static func arkayaVer(_ o: Oge, _ taban: URL, parti: String, toplam: Int) async {
        var bas: Int64 = 0
        if o.gonderilen != nil || o.arka != nil {
            guard let n = await alinan(o.id, taban) else { return }
            if n < 0 { Sira.gitti(o.id); return }
            bas = n
        }
        guard let govde = parca(Sira.dosyaURL(o.dosya ?? ""), bas, o.id + ".arka") else { return }
        Arka.ortak.ver(ogeIstegi(o, taban, parti: parti, toplam: toplam, baslangic: bas), govde, o.id, bas)
    }
}

// Ön plan yüklemesinde ilerleme: en çok yarım saniyede bir sıraya yazılır.
private final class Ilerleme: Sabitleyici {
    let id: String, bas: Int64
    private var son = Date()
    init(_ id: String, _ bas: Int64) {
        self.id = id; self.bas = bas
        super.init(pin: nil)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didSendBodyData _: Int64,
                    totalBytesSent: Int64, totalBytesExpectedToSend _: Int64) {
        guard Date().timeIntervalSince(son) >= 0.5 else { return }
        son = Date()
        Sira.guncelle(id) { $0.gonderilen = bas + totalBytesSent }
    }
}

// Arka plan oturumu (video). iOS yüklemeyi uygulama askıya alınsa, kilitlense, eklenti kapansa da sürdürür;
// bitince delege öğeyi "gitti" yapar. Eklenti bittiğinde olaylar uygulamaya gelir (GozApp: handleEventsForBackgroundURLSession).
// App Group yoksa (ücretsiz imza; eklenti ortak klasörü göremez) hiç kullanılmaz: video ön planda eski yoldan gider.
final class Arka: Sabitleyici {
    static let acik = Sira.grupVar
    // Uygulama ile eklenti aynı kimliği aynı anda açmasın diye ayrı kimlik.
    static let kimlik = "\(Kimlik.onek).goz.arka" + (Bundle.main.bundlePath.hasSuffix(".appex") ? ".paylas" : "")
    static let ortak = Arka()

    private let kilit = NSLock()
    private var oturumlar: [String: URLSession] = [:]
    private var bitince: [String: () -> Void] = [:]
    private var sonYazim: [Int: Date] = [:]

    func oturum(_ id: String = Arka.kimlik) -> URLSession {
        kilit.lock(); defer { kilit.unlock() }
        if let s = oturumlar[id] { return s }
        let c = URLSessionConfiguration.background(withIdentifier: id)
        c.sharedContainerIdentifier = Sira.grup
        c.sessionSendsLaunchEvents = true
        c.isDiscretionary = false
        c.httpMaximumConnectionsPerHost = 1   // video tek akış
        c.timeoutIntervalForResource = 6 * 3600
        let s = Sabitleyici.oturum(c, self)   // arka plan oturumunda da sabit doğrulanır
        oturumlar[id] = s
        return s
    }

    func ver(_ r: URLRequest, _ govde: URL, _ id: String, _ bas: Int64) {
        let t = oturum().uploadTask(with: r, fromFile: govde)
        t.taskDescription = "\(id)|\(bas)|\(govde.lastPathComponent)"
        Sira.guncelle(id) { $0.arka = Date(); $0.gonderilen = bas }
        t.resume()
    }

    // Akış (İkinci ekran / Kamera) boyunca süren video yüklemeleri bekletilir, kapanınca sürer.
    func askiya(_ dur: Bool) {
        oturum().getAllTasks { $0.forEach { dur ? $0.suspend() : $0.resume() } }
    }

    // Uygulama: iOS bu oturumun olaylarını teslim edince çağırır; delege bitirince tamamlayıcı çağrılır.
    func olaylar(_ id: String, _ f: @escaping () -> Void) {
        kilit.lock(); bitince[id] = f; kilit.unlock()
        _ = oturum(id)
    }

    private static func coz(_ t: URLSessionTask) -> (id: String, bas: Int64, govde: String)? {
        let p = (t.taskDescription ?? "").split(separator: "|", omittingEmptySubsequences: false).map(String.init)
        guard p.count == 3, let b = Int64(p[1]) else { return nil }
        return (p[0], b, p[2])
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didSendBodyData _: Int64,
                    totalBytesSent: Int64, totalBytesExpectedToSend _: Int64) {
        guard let g = Self.coz(task) else { return }
        kilit.lock()
        let yaz = Date().timeIntervalSince(sonYazim[task.taskIdentifier] ?? .distantPast) >= 0.5
        if yaz { sonYazim[task.taskIdentifier] = Date() }
        kilit.unlock()
        if yaz { Sira.guncelle(g.id) { $0.gonderilen = g.bas + totalBytesSent } }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: Error?) {
        kilit.lock(); sonYazim[task.taskIdentifier] = nil; kilit.unlock()
        guard let g = Self.coz(task) else { return }
        if g.govde.hasSuffix(".arka") { try? FileManager.default.removeItem(at: Sira.dosyaURL(g.govde)) }
        if error == nil, (task.response as? HTTPURLResponse)?.statusCode == 200 {
            Sira.gitti(g.id)
        } else {
            Sira.guncelle(g.id) { $0.arka = nil }   // ön plan HEAD'le kaldığı yerden sürdürür
        }
    }

    func urlSessionDidFinishEvents(forBackgroundURLSession session: URLSession) {
        guard let id = session.configuration.identifier else { return }
        kilit.lock(); let f = bitince.removeValue(forKey: id); kilit.unlock()
        DispatchQueue.main.async { f?() }
    }
}
