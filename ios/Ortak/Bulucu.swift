import Foundation
import Network

// Tanı listesi satırı: adres ("ip:port"), son deneme ("HTTP 401 · 23 ms" / "URLError -1001 · 3000 ms"), kabul.
struct Deneme: Identifiable, Equatable {
    let adres: String
    let sonuc: String
    let ok: Bool
    var id: String { adres }
}

@MainActor
final class Bulucu: ObservableObject {
    @Published var taban: URL?
    @Published var ad: String?
    // /durum "uygulama_surum": nil henüz bilinmiyor, "" alan yok (eski PC uygulaması).
    @Published private(set) var pcSurum: String?
    @Published private(set) var servisler: [String] = []
    @Published private(set) var denemeler: [Deneme] = []

    private var tarayici: NWBrowser?
    private var baglanti: NWConnection?
    private var cozucular: [Cozucu] = []
    private var gorulen: [NWEndpoint] = []
    private var nesil = 0   // durdur/yeni sonuç eski çözümü geçersiz kılar
    private let tur: String
    // Bulunan adresi doğrular, PC adını döner (nil = geçersiz). İkinci argüman Bonjour örnek adı.
    private let dogrula: (URL, String) async -> String?
    private var sonAnahtar: String { "bulucu.son." + tur }

    init(tur: String = "_goz._tcp",
         dogrula: @escaping (URL, String) async -> String? = { u, _ in await Gonderici.durum(u) }) {
        self.tur = tur
        self.dogrula = dogrula
    }

    func basla() {
        if Demo.acik { if Demo.durum != "pcyok" { taban = Demo.taban; ad = "Bilgisayar" }; return }
        guard tarayici == nil else { return }
        let b = NWBrowser(for: .bonjour(type: tur, domain: nil), using: .tcp)
        b.browseResultsChangedHandler = { [weak self] sonuclar, _ in
            let eps = sonuclar.map { $0.endpoint }.sorted { "\($0)" < "\($1)" }
            Task { @MainActor in self?.sonuc(eps) }
        }
        b.stateUpdateHandler = { [weak self] durum in
            if case .failed = durum { Task { @MainActor in self?.yeniden() } }
        }
        tarayici = b
        b.start(queue: .main)
        kayitDene()
    }

    // Bonjour duyurusu gelmese de eşleşmedeki son adresler denenir (QR'daki h listesi + son çalışan).
    private func kayitDene() {
        guard taban == nil, Kasa.kayit?.onay == true else { return }
        nesil += 1
        let n = nesil
        Task { await cozVeDene(n, [], nil) }
    }

    func durdur() {
        tarayici?.cancel(); tarayici = nil
        baglanti?.cancel(); baglanti = nil
        cozucular.forEach { $0.durdur() }; cozucular = []
        gorulen = []
        nesil += 1
    }

    func yeniden() { durdur(); basla() }

    private func sonuc(_ eps: [NWEndpoint]) {
        guard !eps.isEmpty else {
            nesil += 1
            taban = nil; ad = nil; gorulen = []; servisler = []; baglanti?.cancel()
            kayitDene()
            return
        }
        if eps == gorulen { return }
        gorulen = eps
        nesil += 1
        let n = nesil
        var adlar: [(String, String, String)] = []
        for ep in eps {
            if case let .service(isim, t, alan, _) = ep { adlar.append((isim, t, alan)) }
        }
        servisler = adlar.map { $0.0 }
        Task { await cozVeDene(n, adlar, eps[0]) }
    }

    // Tüm servislerin tüm IPv4 adresleri + eşleşmedeki adresler sırayla denenir (son çalışan önce, 169.254 en sona);
    // sabitlenmiş TLS'i geçip yanıt veren kazanır. Bonjour doğrulanmamıştır: aday yalnız sabit eşleşirse kabul edilir.
    // USB takılıyken PC 172.20.10.x'te iki adres duyurur; yanıtsız olan atlanır, tek adrese kilitlenilmez.
    private func cozVeDene(_ n: Int, _ adlar: [(String, String, String)], _ ilk: NWEndpoint?) async {
        // Onaylı eşleşme yoksa sabit de yok: hiçbir adrese istek gitmez.
        guard Demo.acik || Kasa.kayit?.onay == true else { return }
        var adaylar: [String] = []
        for (isim, t, alan) in adlar {
            let c = Cozucu(isim, t, alan)
            cozucular.append(c)
            let bulunan = await c.coz()
            for a in bulunan where !adaylar.contains(a) { adaylar.append(a) }
            guard n == nesil else { return }
        }
        cozucular = []
        if adaylar.isEmpty, let ilk, let a = await nwCoz(ilk) { adaylar = [a] }   // NetService boş döndüyse eski yol
        guard n == nesil else { return }
        for a in Kasa.kayit?.hosts ?? [] where !adaylar.contains(a) { adaylar.append(a) }
        let son = UserDefaults.standard.string(forKey: sonAnahtar)
        let yerel = { (a: String) in a.hasPrefix("169.254.") }
        let sirali = adaylar.filter { $0 == son }
            + adaylar.filter { $0 != son && !yerel($0) }
            + adaylar.filter { $0 != son && yerel($0) }
        let servis = adlar.first?.0 ?? ""
        var liste: [Deneme] = []
        denemeler = []
        for a in sirali {
            guard let u = URL(string: "https://\(a)") else { continue }
            let (yanit, metin, surum) = await dene(u)
            guard n == nesil else { return }
            var kabul = false
            if yanit, let isim = await dogrula(u, servis) {
                guard n == nesil else { return }
                taban = u; ad = isim; pcSurum = surum; kabul = true
                UserDefaults.standard.set(a, forKey: sonAnahtar)
                Kasa.adres(a)
            }
            liste.append(Deneme(adres: a, sonuc: metin, ok: kabul))
            denemeler = liste
            if kabul { return }
        }
        // Hiçbiri yanıt vermedi: eski taban da bu adreslerdense bırakılır; bir sonraki duyuru/yenilemede yeniden denenir.
        if let t = taban, sirali.contains(where: { "https://\($0)" == t.absoluteString }) { taban = nil; ad = nil }
        gorulen = []
    }

    // Herhangi bir HTTP yanıtı (401 dahil) = adres erişilebilir; sabit uyuşmazsa TLS kesilir (URLError -999 → "kimlik").
    private func dene(_ u: URL) async -> (Bool, String, String?) {
        var r = Gonderici.istek("durum", u)
        r.timeoutInterval = 3
        let t0 = Date()
        var yanit = false
        var metin = L("hata")
        var surum: String?
        do {
            let (d, y) = try await Gonderici.oturum.data(for: r)
            let kod = (y as? HTTPURLResponse)?.statusCode ?? 0
            yanit = kod > 0
            metin = "HTTP \(kod)"
            if kod == 200 {
                let j = (try? JSONSerialization.jsonObject(with: d)) as? [String: Any]
                surum = j?["uygulama_surum"] as? String ?? ""
            }
        } catch let e as URLError {
            metin = e.code == .cancelled ? L("TLS kimlik") : "URLError \(e.code.rawValue)"
        } catch {
            metin = L("hata")
        }
        return (yanit, "\(metin) · \(Int(Date().timeIntervalSince(t0) * 1000)) ms", surum)
    }

    // Eski yol: Bonjour endpoint'ine bağlanıp karşı IPv4 adresini alır (3 sn sınır).
    private func nwCoz(_ ep: NWEndpoint) async -> String? {
        baglanti?.cancel()
        let p = NWParameters.tcp
        (p.defaultProtocolStack.internetProtocol as? NWProtocolIP.Options)?.version = .v4
        let c = NWConnection(to: ep, using: p)
        baglanti = c
        let bayrak = Bayrak()
        return await withCheckedContinuation { (dv: CheckedContinuation<String?, Never>) in
            let bitir: (String?) -> Void = { s in
                guard !bayrak.bitti else { return }
                bayrak.bitti = true
                c.stateUpdateHandler = nil
                c.cancel()
                dv.resume(returning: s)
            }
            c.stateUpdateHandler = { durum in
                switch durum {
                case .ready:
                    if case let .hostPort(.ipv4(a), port)? = c.currentPath?.remoteEndpoint {
                        bitir("\("\(a)".components(separatedBy: "%")[0]):\(port.rawValue)")
                    } else {
                        bitir(nil)
                    }
                case .failed, .cancelled: bitir(nil)
                default: break
                }
            }
            c.start(queue: .main)
            DispatchQueue.main.asyncAfter(deadline: .now() + 3) { bitir(nil) }
        }
    }

    // Uzantı için: en çok sn kadar bekler.
    func bekle(_ sn: Double) async -> URL? {
        let bitis = Date().addingTimeInterval(sn)
        while taban == nil, Date() < bitis, !Task.isCancelled {
            try? await Task.sleep(nanoseconds: 100_000_000)
        }
        return taban
    }
}

private final class Bayrak { var bitti = false }

// Bonjour servisinin tüm IPv4 adreslerini "ip:port" olarak verir (NWConnection yalnız birini seçiyordu).
// Ana iş parçacığında kurulur; NetService o döngüde çalışır.
private final class Cozucu: NSObject, NetServiceDelegate {
    private let s: NetService
    private var devam: CheckedContinuation<[String], Never>?

    init(_ ad: String, _ tur: String, _ alan: String) {
        s = NetService(domain: alan, type: tur, name: ad)
        super.init()
        s.delegate = self
    }

    @MainActor func coz() async -> [String] {
        await withCheckedContinuation { c in
            devam = c
            s.resolve(withTimeout: 3)
        }
    }

    func durdur() { bitir() }

    private func bitir() {
        guard let d = devam else { return }
        devam = nil
        let a = Self.ipv4(s.addresses ?? [])
        s.stop()
        d.resume(returning: a)
    }

    // Adresler parça parça gelebilir: ilk çözümden kısa süre sonra toplanır.
    func netServiceDidResolveAddress(_ sender: NetService) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { [weak self] in self?.bitir() }
    }

    func netService(_ sender: NetService, didNotResolve errorDict: [String: NSNumber]) { bitir() }

    func netServiceDidStop(_ sender: NetService) { bitir() }

    static func ipv4(_ veri: [Data]) -> [String] {
        var sonuc: [String] = []
        for d in veri {
            guard d.count >= MemoryLayout<sockaddr_in>.size else { continue }
            let a = d.withUnsafeBytes { $0.loadUnaligned(as: sockaddr_in.self) }
            guard Int32(a.sin_family) == AF_INET else { continue }
            var ip = a.sin_addr
            var b = [CChar](repeating: 0, count: Int(INET_ADDRSTRLEN))
            guard inet_ntop(AF_INET, &ip, &b, socklen_t(INET_ADDRSTRLEN)) != nil else { continue }
            let h = "\(String(cString: b)):\(UInt16(bigEndian: a.sin_port))"
            if !sonuc.contains(h) { sonuc.append(h) }
        }
        return sonuc
    }
}
