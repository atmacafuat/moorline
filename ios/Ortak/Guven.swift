import Foundation
import CryptoKit
import Security

// Protokol v2 güvenliği (docs/PROTOCOL-V2.md): eşleşme kaydı (Keychain), sertifika sabitleme, yanıt denetimi.
// Uygulama ve iki paylaşım uzantısı aynı dosyayı derler; Keychain kaydı app group erişim grubunda ortak.

// §3.2: QR eşleşmesinin sonucu. Jeton ve Kumanda anahtarı yalnız burada, ekrana/günlüğe/panoya çıkmaz.
struct PcKaydi: Codable, Equatable, Sendable {
    var pin: String        // DER sertifikanın SHA-256'sı, 64 küçük hex
    var cihaz: String
    var jeton: String
    var kumanda: String    // base64, 32 bayt
    var ad: String
    var hosts: [String]    // "ip:port", son çalışan önde
    var onay: Bool         // PC'de onaylandı (GET /durum 200)
    var mac: String? = nil     // Wake-on-LAN: PC ağ kartı, 12 küçük hex (PC kapalıyken uyandırmak için son bilinen)
    var yayin: String? = nil   // Wake-on-LAN: yayın adresi
}

enum Kasa {
    static let degisti = Notification.Name("moorline.kasa.degisti")

    private final class Kutu: @unchecked Sendable {
        let kilit = NSLock()
        var yuklendi = false
        var kayit: PcKaydi?
    }
    private static let kutu = Kutu()

    // Erişim grubu sorguya yazılmaz: okuma/silme uygulamanın görebildiği tüm gruplarda arar.
    private static var temel: [String: Any] { [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: "\(Kimlik.onek).moorline.pc",
        kSecAttrAccount as String: "v2",
    ] }

    static var kayit: PcKaydi? {
        kutu.kilit.lock(); defer { kutu.kilit.unlock() }
        if !kutu.yuklendi { kutu.kayit = oku(); kutu.yuklendi = true }
        return kutu.kayit
    }

    // Onaylı kaydın son çalışan adresi (uzantılar ve Siri niyetleri aramadan buna yollar).
    static var pcURL: URL? {
        guard let k = kayit, k.onay, let h = k.hosts.first else { return nil }
        return URL(string: "https://\(h)")
    }

    // Başka süreç (uygulama/uzantı) değiştirmiş olabilir: bir sonraki okuma Keychain'den.
    static func tazele() {
        kutu.kilit.lock(); kutu.yuklendi = false; kutu.kilit.unlock()
    }

    private static func oku() -> PcKaydi? {
        var q = temel
        q[kSecReturnData as String] = true
        q[kSecMatchLimit as String] = kSecMatchLimitOne
        var sonuc: CFTypeRef?
        guard SecItemCopyMatching(q as CFDictionary, &sonuc) == errSecSuccess, let d = sonuc as? Data else { return nil }
        return try? JSONDecoder().decode(PcKaydi.self, from: d)
    }

    static func yaz(_ k: PcKaydi) {
        guard let d = try? JSONEncoder().encode(k) else { return }
        SecItemDelete(temel as CFDictionary)
        var q = temel
        q[kSecValueData as String] = d
        q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        if Sira.grupVar { q[kSecAttrAccessGroup as String] = Sira.grup }
        // App group erişim grubu olarak kabul edilmezse (imza) yalnız uygulamaya yazılır; uzantılar o zaman gönderemez.
        if SecItemAdd(q as CFDictionary, nil) == errSecMissingEntitlement {
            q.removeValue(forKey: kSecAttrAccessGroup as String)
            SecItemAdd(q as CFDictionary, nil)
        }
        kutu.kilit.lock(); kutu.kayit = k; kutu.yuklendi = true; kutu.kilit.unlock()
        NotificationCenter.default.post(name: degisti, object: nil)
    }

    static func sil() {
        SecItemDelete(temel as CFDictionary)
        kutu.kilit.lock(); kutu.kayit = nil; kutu.yuklendi = true; kutu.kilit.unlock()
        NotificationCenter.default.post(name: degisti, object: nil)
    }

    static func guncelle(_ f: (inout PcKaydi) -> Void) {
        guard let eski = kayit else { return }
        var k = eski
        f(&k)
        if k != eski { yaz(k) }
    }

    // Çalışan adres öne (en çok 5).
    static func adres(_ a: String) {
        guard let k = kayit, k.hosts.first != a else { return }
        guncelle { $0.hosts = Array(([a] + $0.hosts.filter { $0 != a }).prefix(5)) }
    }

    // §7: 401 {"hata":"jeton"} → jeton iptal: kayıt silinir, arayüz eşleşmeye döner.
    static func denetle(_ y: URLResponse?, _ govde: Data?) {
        guard (y as? HTTPURLResponse)?.statusCode == 401, let govde,
              let j = (try? JSONSerialization.jsonObject(with: govde)) as? [String: Any],
              j["hata"] as? String == "jeton", kayit != nil else { return }
        sil()
    }
}

// §4: tek sabitleme doğrulayıcısı. Tüm URLSession'lar (ön plan, arka plan, keşif, Wake, Kumanda, uzantılar) bunu
// ya da alt sınıfını delege alır. Yaprak sertifikanın DER SHA-256'sı sabitle eşit değilse ya da sabit yoksa bağlantı
// kesilir; varsayılan değerlendirme yok, ana bilgisayar adı denetlenmez. Yönlendirme reddedilir.
class Sabitleyici: NSObject, URLSessionTaskDelegate, @unchecked Sendable {
    private let sabit: String?   // nil: Keychain kaydındaki sabit (eşleşmede QR'daki verilir)

    init(pin: String? = nil) {
        sabit = pin
        super.init()
    }

    // Tüm oturumlar buradan kurulur (TLS 1.2+).
    static func oturum(_ c: URLSessionConfiguration = .default, _ d: Sabitleyici = Sabitleyici()) -> URLSession {
        c.tlsMinimumSupportedProtocolVersion = .TLSv12
        c.httpShouldSetCookies = false
        c.httpCookieAcceptPolicy = .never
        return URLSession(configuration: c, delegate: d, delegateQueue: nil)
    }

    // Son sabit uyuşmazlığı yaşanan adres (tanı + "PC kimliği değişti").
    private static let kilit = NSLock()
    nonisolated(unsafe) private static var _uyumsuz: String?
    static var uyumsuz: String? {
        get { kilit.lock(); defer { kilit.unlock() }; return _uyumsuz }
        set { kilit.lock(); _uyumsuz = newValue; kilit.unlock() }
    }

    func urlSession(_ session: URLSession, didReceive challenge: URLAuthenticationChallenge,
                    completionHandler: @escaping @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        let (d, c) = Self.karar(challenge, sabit ?? Kasa.kayit?.pin)
        completionHandler(d, c)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didReceive challenge: URLAuthenticationChallenge,
                    completionHandler: @escaping @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        let (d, c) = Self.karar(challenge, sabit ?? Kasa.kayit?.pin)
        completionHandler(d, c)
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest, completionHandler: @escaping @Sendable (URLRequest?) -> Void) {
        completionHandler(nil)
    }

    static func karar(_ ch: URLAuthenticationChallenge, _ pin: String?) -> (URLSession.AuthChallengeDisposition, URLCredential?) {
        guard ch.protectionSpace.authenticationMethod == NSURLAuthenticationMethodServerTrust,
              let trust = ch.protectionSpace.serverTrust,
              let pin, pin.count == 64,
              let zincir = SecTrustCopyCertificateChain(trust) as? [SecCertificate],
              let yaprak = zincir.first
        else { return (.cancelAuthenticationChallenge, nil) }
        let ozet = SHA256.hash(data: SecCertificateCopyData(yaprak) as Data).map { String(format: "%02x", $0) }.joined()
        guard esit(ozet, pin.lowercased()) else {
            uyumsuz = ch.protectionSpace.host
            return (.cancelAuthenticationChallenge, nil)
        }
        return (.useCredential, URLCredential(trust: trust))
    }

    // Sabit zamanlı karşılaştırma.
    static func esit(_ a: String, _ b: String) -> Bool {
        let x = Array(a.utf8), y = Array(b.utf8)
        guard x.count == y.count else { return false }
        var f: UInt8 = 0
        for i in 0..<x.count { f |= x[i] ^ y[i] }
        return f == 0
    }
}

// Ön plan oturumu: her yanıt Kasa.denetle'den geçer (401 jeton → yeniden eşleştir).
struct Oturum: Sendable {
    let s: URLSession

    func data(for r: URLRequest, delegate: (any URLSessionTaskDelegate)? = nil) async throws -> (Data, URLResponse) {
        let c = try await s.data(for: r, delegate: delegate)
        Kasa.denetle(c.1, c.0)
        return c
    }

    func upload(for r: URLRequest, from d: Data, delegate: (any URLSessionTaskDelegate)? = nil) async throws -> (Data, URLResponse) {
        let c = try await s.upload(for: r, from: d, delegate: delegate)
        Kasa.denetle(c.1, c.0)
        return c
    }

    func upload(for r: URLRequest, fromFile u: URL, delegate: (any URLSessionTaskDelegate)? = nil) async throws -> (Data, URLResponse) {
        let c = try await s.upload(for: r, fromFile: u, delegate: delegate)
        Kasa.denetle(c.1, c.0)
        return c
    }

    func download(for r: URLRequest, delegate: (any URLSessionTaskDelegate)? = nil) async throws -> (URL, URLResponse) {
        let c = try await s.download(for: r, delegate: delegate)
        if (c.1 as? HTTPURLResponse)?.statusCode == 401 { Kasa.denetle(c.1, try? Data(contentsOf: c.0)) }
        return c
    }
}
