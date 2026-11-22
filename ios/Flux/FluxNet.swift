import CryptoKit
import Foundation
import Network
import UIKit

// Çerçeve: [u32 uzunluk BE][u8 tür][yük], uzunluk = 1 + yük (PROTOKOL.md).
func fluxCerceve(_ tur: UInt8, _ yuk: Data = Data()) -> Data {
    var d = Data(capacity: 5 + yuk.count)
    withUnsafeBytes(of: UInt32(1 + yuk.count).bigEndian) { d.append(contentsOf: $0) }
    d.append(tur)
    d.append(yuk)
    return d
}

/// AES-256-GCM tek yön (PROTOKOL.md "Şifreleme"): nonce = yön (u32 BE) + sayaç (u64 BE), her çerçevede +1.
/// Şifreli çerçeve: [u32 uzunluk BE][GCM(tür+yük)][etiket 16], uzunluk = 1 + yük + 16, AAD = uzunluk baytları.
final class FluxKanal {
    private let anahtar: SymmetricKey
    private let yon: UInt32
    private var sayac: UInt64 = 0

    init(_ anahtar: SymmetricKey, yon: UInt32) {
        self.anahtar = anahtar
        self.yon = yon
    }

    private func nonce() throws -> AES.GCM.Nonce {
        var n = Data(capacity: 12)
        withUnsafeBytes(of: yon.bigEndian) { n.append(contentsOf: $0) }
        withUnsafeBytes(of: sayac.bigEndian) { n.append(contentsOf: $0) }
        sayac += 1
        return try AES.GCM.Nonce(data: n)
    }

    func kapat(_ tur: UInt8, _ yuk: Data) -> Data? {
        var duz = Data(capacity: 1 + yuk.count)
        duz.append(tur)
        duz.append(yuk)
        var d = Data(capacity: 4 + duz.count + 16)
        withUnsafeBytes(of: UInt32(duz.count + 16).bigEndian) { d.append(contentsOf: $0) }
        guard let n = try? nonce(),
              let k = try? AES.GCM.seal(duz, using: anahtar, nonce: n, authenticating: d) else { return nil }
        d.append(k.ciphertext)
        d.append(k.tag)
        return d
    }

    /// basl: 4 bayt uzunluk; govde: şifreli + etiket. Açılmış tür+yük, bozuksa nil.
    func ac(_ basl: Data, _ govde: Data) -> Data? {
        guard govde.count >= 17, let n = try? nonce(),
              let k = try? AES.GCM.SealedBox(nonce: n, ciphertext: govde.dropLast(16), tag: govde.suffix(16))
        else { return nil }
        return try? AES.GCM.open(k, using: anahtar, authenticating: basl)
    }
}

/// Kapsüldeki canlı ölçüler; yalnız kapsül izler, ana görünüm her saniye yeniden çizilmez.
final class FluxOlcum: ObservableObject {
    @Published var fps = 0          // telefonda ölçülen
    @Published var gecikme: Int?    // STATS ms
    @Published var pcFps: Int?      // STATS fps
}

/// PC'nin uyguladığı ayarlar (CONFIG ile gelir, SETTINGS ile istenir).
struct FluxAyar: Equatable {
    var res = 0   // 0 Retina, 1 Dengeli, 2 Büyük yazı
    var rate = 60 // Mbps
    var rot = 0   // 0 yatay, 1 dikey
}

private func fluxYeniKod() -> String { String(format: "%06d", Int.random(in: 0...999_999)) }

/// Ağ oturumu: 5200'de dinler, Bonjour yayınlar, tek istemci kabul eder.
/// Ağ ve video aynı seri kuyrukta işlenir: kare bitmeden sonraki okunmaz, arada tampon yok.
final class FluxSession: ObservableObject {
    enum Mod {
        case usb, wifi
        var ad: String { self == .usb ? "USB" : "Wi-Fi" }
    }

    @Published var mod: Mod?        // nil: bağlı istemci yok
    @Published var goruntu = false  // ilk kare hatasız çözüldü
    @Published var panel = false
    @Published var ayar = FluxAyar()
    @Published var aci: Double = 0  // arayüz ve video dönüşü (derece); dikeyde ±90
    @Published var kod: String      // ekrandaki eşleşme kodu; açılışta ve her kodlu eşleşmede yenilenir
    @Published var izinYok = false  // yerel ağ izni yok (dinleyici bekliyor)
    @Published var kapsulDokun = 0  // videoya her dokunuşta artar; kapsül gizle/göster
    let olcum = FluxOlcum()
    let dogal: CGSize               // telefonun yatay piksel boyu
    let video: FluxVideoView

    /// Wi-Fi el sıkışması: HANDSHAKE yanıtı gitti, PC'nin AUTH kanıtı bekleniyor.
    private struct El {
        let tr: Data            // pcPub + telPub (x963, 65+65)
        let onay: SymmetricKey  // onay anahtarı + kod
        let kod: String
        let r: Data             // Ctel'in gizli rastgelesi; PC kanıtı doğrulanınca açılır
        let pcTel: SymmetricKey
        let telPc: SymmetricKey
    }

    private final class Peer {
        let c: NWConnection
        var mod: Mod?
        var el: El?
        var tx: FluxKanal?          // nil: şifresiz (USB ya da el sıkışma öncesi)
        var rx: FluxKanal?
        var sonAlim = CACurrentMediaTime()
        var ilkKare = false
        init(_ c: NWConnection) { self.c = c }
    }

    private let decoder: FluxDecoder
    private let hello: Data         // HELLO yükü (JSON)
    private let q = DispatchQueue(label: "flux.ag", qos: .userInteractive)
    // Aşağıdakiler yalnız q üzerinde.
    private var listener: NWListener?
    private var aktif: Peer?
    private var timer: DispatchSourceTimer?
    private var kareSay = 0
    private var pencere = CACurrentMediaTime()
    private var kodQ: String
    private var hata = 0            // art arda yanlış AUTH
    private var kilit = 0.0         // bu ana kadar kodlu AUTH reddedilir
    private var reddet = 0.0        // "Ayır" sonrası bu ana kadar yeni bağlantı reddedilir
    private var calisiyor = false   // basla ile durdur arası
    private var nesil = 0           // her basla/durdur'da artar; eski gecikmeli işler (yeniden deneme) düşer
    private var baglantilar: [Peer] = []  // doğrulanmamışlar dahil; durdur hepsini kapatır

    /// Önceki ekranın dinleyicisi iptal olana kadar yenisi 5200'ü açmaz (bind / Bonjour ad çakışması olmasın).
    private static let serbest = DispatchGroup()

    @MainActor init() {
        let k = fluxYeniKod()
        kod = k
        kodQ = k

        let v = FluxVideoView()
        video = v
        decoder = FluxDecoder(layer: v.goruntu)

        let ekran = UIScreen.main
        let n = ekran.nativeBounds.size
        dogal = CGSize(width: max(n.width, n.height), height: min(n.width, n.height))
        let j: [String: Any] = [
            "name": UIDevice.current.name,
            "w": Int(max(n.width, n.height)),
            "h": Int(min(n.width, n.height)),
            "scale": Double(ekran.nativeScale),
            "hz": ekran.maximumFramesPerSecond,
            "ver": 2,
        ]
        hello = (try? JSONSerialization.data(withJSONObject: j)) ?? Data()

        v.aciDegisti = { [weak self] a in self?.aci = a }
        v.dokundu = { [weak self] in
            guard let self, self.goruntu else { return }
            self.kapsulDokun &+= 1
        }
    }

    // MARK: Arayüzden (ana thread)

    /// Ekran açılınca: 5200'de dinler, Bonjour yayınlar, canlılık zamanlayıcısını kurar.
    func basla() {
        q.async { [self] in
            guard !calisiyor else { return }
            calisiyor = true
            nesil &+= 1
            let n = nesil
            FluxSession.serbest.notify(queue: q) { [weak self] in
                guard let self, self.nesil == n else { return }
                self.baslat()
                self.zamanlayici()
            }
        }
    }

    /// Ekran kapanınca: dinleyici (port + Bonjour), zamanlayıcı ve tüm bağlantılar kapanır.
    /// Bağlı PC'ye önce "Ayır" gider; PC sanal ekranı ayırır ve yeniden bağlanmayı denemez.
    func durdur() {
        q.async { [self] in
            guard calisiyor else { return }
            calisiyor = false
            nesil &+= 1
            timer?.cancel()
            timer = nil
            if let l = listener {
                listener = nil
                let g = FluxSession.serbest
                g.enter()
                var bekliyor = true
                let birak = {
                    guard bekliyor else { return }
                    bekliyor = false
                    g.leave()
                }
                l.stateUpdateHandler = { st in
                    if case .cancelled = st { birak() }
                }
                l.cancel()
                // ponytail: iptal haberi gelmezse 2 sn sonra yine serbest; sonraki açılış bind hatasında 1 sn'de yeniden dener.
                q.asyncAfter(deadline: .now() + 2, execute: birak)
            }
            for p in baglantilar where p !== aktif { p.c.cancel() }
            if let p = aktif {
                let d = (try? JSONSerialization.data(withJSONObject: ["ayir": 1])) ?? Data()
                yolla(p, 0x30, d, .contentProcessed { _ in p.c.cancel() })
                q.asyncAfter(deadline: .now() + 1) { p.c.cancel() }
            }
        }
    }

    /// PC'ye ayrılma isteği yollar, bağlantıyı keser; 10 sn yeni bağlantı kabul edilmez.
    func kes() {
        q.async { [weak self] in
            guard let self, let p = self.aktif else { return }
            self.reddet = CACurrentMediaTime() + 10
            let d = (try? JSONSerialization.data(withJSONObject: ["ayir": 1])) ?? Data()
            self.yolla(p, 0x30, d, .contentProcessed { _ in p.c.cancel() })
        }
    }

    /// SETTINGS: yalnız değişen alanlar. Seçim hemen görünür; PC'nin CONFIG'i son sözü söyler.
    func ayarla(res: Int? = nil, rate: Int? = nil, rot: Int? = nil) {
        var j: [String: Int] = [:]
        if let res { j["res"] = res; ayar.res = res }
        if let rate { j["rate"] = rate; ayar.rate = rate }
        if let rot { j["rot"] = rot; ayar.rot = rot }
        guard !j.isEmpty, let d = try? JSONSerialization.data(withJSONObject: j) else { return }
        gonder(0x30, d)
    }

    /// Seçili çözünürlüğün piksel boyu (HELLO'daki yerel boydan).
    func piksel(_ r: Int) -> String {
        let f = [1.0, 2.0 / 3.0, 0.5][min(max(r, 0), 2)]
        var w = Int((dogal.width * f).rounded()), h = Int((dogal.height * f).rounded())
        if ayar.rot == 1 { swap(&w, &h) }
        return "\(w) × \(h)"
    }

    private func config(_ v: [String: Int]) {
        if let r = v["res"] { ayar.res = r }
        if let r = v["rate"] { ayar.rate = r }
        if let r = v["rot"] { ayar.rot = r; video.dikey = r == 1 }
    }

    private func gonder(_ tur: UInt8, _ yuk: Data) {
        q.async { [weak self] in
            guard let self, let p = self.aktif else { return }
            self.yolla(p, tur, yuk)
        }
    }

    /// Tek gönderim yolu (q): şifreli kanalda mühürler; sayaç sırası = gönderim sırası.
    private func yolla(_ p: Peer, _ tur: UInt8, _ yuk: Data = Data(),
                       _ bitince: NWConnection.SendCompletion = .idempotent) {
        guard let tx = p.tx else {
            p.c.send(content: fluxCerceve(tur, yuk), completion: bitince)
            return
        }
        guard let d = tx.kapat(tur, yuk) else { p.c.cancel(); return }
        p.c.send(content: d, completion: bitince)
    }

    // MARK: Ağ (q)

    /// 1 sn sonra yeniden dener; arada durdur/basla olduysa düşer.
    private func yenidenDene() {
        let n = nesil
        q.asyncAfter(deadline: .now() + 1) { [weak self] in
            guard let self, self.calisiyor, self.nesil == n else { return }
            self.baslat()
        }
    }

    private func baslat() {
        let tcp = NWProtocolTCP.Options()
        tcp.noDelay = true
        let p = NWParameters(tls: nil, tcp: tcp)
        p.allowLocalEndpointReuse = true
        // v1 güvenlik: Wi-Fi kapalı (SECURITY-DECISIONS 7). Yalnız yerel döngü (USB/usbmux), Bonjour yayını yok.
        p.requiredLocalEndpoint = .hostPort(host: .ipv4(.loopback), port: 5200)
        guard let l = try? NWListener(using: p) else {
            yenidenDene()
            return
        }
        l.newConnectionHandler = { [weak self] c in self?.yeni(c) }
        l.stateUpdateHandler = { [weak self, weak l] st in
            switch st {
            case .waiting:
                // Yerel ağ izni reddedilince dinleyici burada bekler (USB yine çalışır).
                DispatchQueue.main.async { self?.izinYok = true }
            case .ready:
                DispatchQueue.main.async { self?.izinYok = false }
            case .failed:
                l?.cancel()
                guard let self else { return }
                if self.listener === l { self.listener = nil }  // durdur artık bekleyeceği bir iptal görmesin
                self.yenidenDene()
            default:
                break
            }
        }
        listener = l
        l.start(queue: q)
    }

    private func zamanlayici() {
        let t = DispatchSource.makeTimerSource(queue: q)
        t.schedule(deadline: .now() + 2, repeating: 2)
        t.setEventHandler { [weak self] in
            guard let self, let p = self.aktif else { return }
            if CACurrentMediaTime() - p.sonAlim > 6 {
                p.c.cancel()
                return
            }
            self.yolla(p, 0x7F)
        }
        t.resume()
        timer = t
    }

    private func yeni(_ c: NWConnection) {
        if !calisiyor || CACurrentMediaTime() < reddet || !FluxSession.loopback(c.endpoint) {
            c.cancel()
            return
        }
        let p = Peer(c)
        baglantilar.append(p)
        c.stateUpdateHandler = { [weak self] st in
            switch st {
            case .failed, .cancelled: self?.bitti(p)
            default: break
            }
        }
        c.start(queue: q)
        oku(p)
        // AUTH 5 sn içinde gelmezse kapat.
        q.asyncAfter(deadline: .now() + 5) { [weak p] in
            if let p, p.mod == nil { p.c.cancel() }
        }
    }

    private func oku(_ p: Peer) {
        let bas = p.rx == nil ? 5 : 4   // şifreli çerçevede tür baytı da şifreli gövdede
        p.c.receive(minimumIncompleteLength: bas, maximumLength: bas) { [weak self] d, _, _, err in
            guard let self else { return }
            guard err == nil, let d, d.count == bas else { p.c.cancel(); return }
            let b = [UInt8](d)
            let n = Int(b[0]) << 24 | Int(b[1]) << 16 | Int(b[2]) << 8 | Int(b[3])
            if let rx = p.rx {
                guard n >= 17, n <= 32 << 20 else { p.c.cancel(); return }
                p.c.receive(minimumIncompleteLength: n, maximumLength: n) { d2, _, _, err2 in
                    guard err2 == nil, let d2, d2.count == n,
                          let duz = rx.ac(d, d2), let tur = duz.first else { p.c.cancel(); return }
                    if self.isle(p, tur, duz.dropFirst()) { self.oku(p) }
                }
                return
            }
            let tur = b[4]
            // AUTH öncesi yalnız küçük çerçeve: doğrulanmamış bağlantı bellek dolduramasın.
            guard n >= 1, n <= (p.mod == nil ? 1024 : 32 << 20) else { p.c.cancel(); return }
            if n == 1 {
                if self.isle(p, tur, Data()) { self.oku(p) }
                return
            }
            p.c.receive(minimumIncompleteLength: n - 1, maximumLength: n - 1) { d2, _, _, err2 in
                guard err2 == nil, let d2, d2.count == n - 1 else { p.c.cancel(); return }
                if self.isle(p, tur, d2) { self.oku(p) }
            }
        }
    }

    /// USB (usbmux) bağlantıları cihaza yerel döngüden gelir; Wi-Fi hiçbir zaman.
    private static func loopback(_ e: NWEndpoint) -> Bool {
        guard case let .hostPort(host, _) = e else { return false }
        switch host {
        case .ipv4(let a): return a.isLoopback
        case .ipv6(let a): return a.isLoopback || (a.asIPv4?.isLoopback ?? false)
        default: return false
        }
    }

    /// Açık AUTH {"code":"usb"}: yalnız yerel döngüden (USB, şifresiz). Açık kod artık kabul edilmez.
    private func usbMu(_ p: Peer, _ y: Data) -> Bool {
        guard FluxSession.loopback(p.c.endpoint),
              let j = try? JSONSerialization.jsonObject(with: y) as? [String: Any],
              j["code"] as? String == "usb" else { return false }
        p.mod = .usb
        return true
    }

    /// HANDSHAKE: PC'nin x963 açık anahtarı. Yanıt: telPub + Ctel = HMAC(onay+kod, "tel"+tr+r).
    /// r gizli kalır: kodu bilmeyen sahte PC, Ctel'den kodu çevrimdışı deneyemez.
    private func elSikis(_ p: Peer, _ pcPub: Data) -> Bool {
        guard pcPub.count == 65,
              let pc = try? P256.KeyAgreement.PublicKey(x963Representation: pcPub) else { return false }
        let ben = P256.KeyAgreement.PrivateKey()
        let telPub = ben.publicKey.x963Representation
        guard let z = try? ben.sharedSecretFromKeyAgreement(with: pc) else { return false }
        let tr = Data(pcPub) + telPub
        let k = z.hkdfDerivedSymmetricKey(using: SHA256.self, salt: tr,
                                          sharedInfo: Data("flux v1".utf8), outputByteCount: 96)
        let b = k.withUnsafeBytes { Data($0) }
        let kod = kodQ
        let onay = SymmetricKey(data: b.subdata(in: 64..<96) + Data(kod.utf8))
        let r = Data((0..<32).map { _ in UInt8.random(in: .min ... .max) })
        let ctel = Data(HMAC<SHA256>.authenticationCode(for: Data("tel".utf8) + tr + r, using: onay))
        p.el = El(tr: tr, onay: onay, kod: kod, r: r,
                  pcTel: SymmetricKey(data: b.subdata(in: 0..<32)),
                  telPc: SymmetricKey(data: b.subdata(in: 32..<64)))
        yolla(p, 0x03, telPub + ctel)
        return true
    }

    /// AUTH (el sıkışmadan sonra): PC kanıtı HMAC(onay+kod, "pc"+tr), sabit zamanlı.
    /// 5 yanlış denemede kodlu giriş 30 sn kilitlenir; her kodlu eşleşmede kod yenilenir.
    private func onayla(_ p: Peer, _ e: El, _ y: Data) -> Bool {
        let simdi = CACurrentMediaTime()
        guard simdi >= kilit, e.kod == kodQ, y.count == 32,
              HMAC<SHA256>.isValidAuthenticationCode(y, authenticating: Data("pc".utf8) + e.tr, using: e.onay)
        else {
            hata += 1
            if hata >= 5 { hata = 0; kilit = simdi + 30 }
            return false
        }
        hata = 0
        let yk = fluxYeniKod()
        kodQ = yk
        DispatchQueue.main.async { self.kod = yk }
        p.mod = FluxSession.loopback(p.c.endpoint) ? .usb : .wifi
        return true
    }

    /// Doğrulanmış bağlantıyı etkin yap, HELLO yolla.
    private func baglandi(_ p: Peer) {
        guard let m = p.mod else { return }
        let eski = aktif
        aktif = p
        eski?.c.cancel()
        decoder.sifirla(sil: false)
        kareSay = 0; pencere = CACurrentMediaTime()
        yolla(p, 0x01, hello)
        DispatchQueue.main.async {
            self.mod = m
            self.goruntu = false
        }
    }

    /// false: bağlantı kapatıldı, okumaya devam etme.
    private func isle(_ p: Peer, _ tur: UInt8, _ y: Data) -> Bool {
        p.sonAlim = CACurrentMediaTime()

        guard p.mod != nil else {
            if tur == 0x03, p.el == nil {
                if elSikis(p, y) { return true }
            } else if tur == 0x00, let e = p.el {
                if onayla(p, e, y) {
                    yolla(p, 0x00, e.r)   // açık; bundan sonra her çerçeve şifreli
                    p.tx = FluxKanal(e.telPc, yon: 2)
                    p.rx = FluxKanal(e.pcTel, yon: 1)
                    p.el = nil
                    baglandi(p)
                    return true
                }
            } else if tur == 0x00, usbMu(p, y) {
                baglandi(p)
                return true
            }
            p.c.cancel()
            return false
        }

        switch tur {
        case 0x02, 0x31: // CONFIG, STATS: sayısal alanlar
            guard let j = try? JSONSerialization.jsonObject(with: y) as? [String: Any] else { break }
            var v: [String: Int] = [:]
            for (k, x) in j { if let n = x as? NSNumber { v[k] = n.intValue } }
            DispatchQueue.main.async {
                if tur == 0x02 {
                    self.config(v)
                } else {
                    self.olcum.gecikme = v["ms"]
                    self.olcum.pcFps = v["fps"]
                }
            }
        case 0x10:
            guard y.count > 8 else { return true }
            let ok = decoder.kare(y, from: 8)
            let t1 = CACurrentMediaTime()
            // Atlanan kare de onaylanır; yoksa PC'nin uçuştaki kare sayacı takılır.
            yolla(p, 0x11, Data(y.prefix(8)))
            if ok { kareSay += 1 }
            if !p.ilkKare && decoder.gosterildi {
                p.ilkKare = true
                DispatchQueue.main.async { self.goruntu = true }
            }
            if t1 - pencere >= 1 {
                let fps = Int((Double(kareSay) / (t1 - pencere)).rounded())
                kareSay = 0; pencere = t1
                DispatchQueue.main.async { self.olcum.fps = fps }
            }
        default:
            break // PING ve bilinmeyenler: yalnız canlılık
        }
        return true
    }

    private func bitti(_ p: Peer) {
        baglantilar.removeAll { $0 === p }
        guard aktif === p else { return }
        aktif = nil
        decoder.sifirla(sil: true)
        DispatchQueue.main.async {
            self.mod = nil
            self.goruntu = false
            self.panel = false
            self.ayar.rot = 0
            self.video.dikey = false
            self.olcum.gecikme = nil
            self.olcum.pcFps = nil
        }
    }
}
