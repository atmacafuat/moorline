import Network
import SwiftUI
import UIKit

// MARK: Wake-on-LAN (PC kapalıyken uyandır)
// PC, eşleşmede (POST /eslestir "ag") ve bağlıyken (GET /kumanda/ag) MAC + yayın adresini verir; Kasa'da saklanır.
// PC kapalıyken bu bilgiyle UDP 9'a sihirli paket gider (6x FF + MAC x16, 102 bayt).

enum Uyandir {
    // 12 hex hane (iki nokta/tire serbest) → 6 bayt. Başka her şey nil.
    static func macBayt(_ s: String) -> [UInt8]? {
        let h = s.filter { $0 != ":" && $0 != "-" }
        guard h.count == 12, h.allSatisfy({ $0.isHexDigit }) else { return nil }
        var o: [UInt8] = []
        var i = h.startIndex
        while i < h.endIndex {
            let j = h.index(i, offsetBy: 2)
            guard let b = UInt8(h[i..<j], radix: 16) else { return nil }
            o.append(b)
            i = j
        }
        return o
    }

    static func paket(mac: String) -> Data? {
        guard let m = macBayt(mac) else { return nil }
        var d = Data(repeating: 0xFF, count: 6)
        for _ in 0..<16 { d.append(contentsOf: m) }
        return d
    }

    // Yayın adresine, 255.255.255.255'e ve PC'nin son bilinen IP'sine (tekli) gönderir; biri gittiyse true.
    // iOS yayın göndermeye com.apple.developer.networking.multicast yetkisi ister; yetki yokken yayın düşer,
    // tekli paket yine gider (uyuyan ağ kartı ARP yanıtlıyorsa ya da telefonun ARP önbelleğinde PC varsa uyanır).
    static func uyandir(mac: String, yayin: String?, ip: String? = nil) async -> Bool {
        guard let veri = paket(mac: mac) else { return false }
        var hedefler = ["255.255.255.255"]
        if let y = yayin, IPv4Address(y) != nil, y != hedefler[0] { hedefler.insert(y, at: 0) }
        if let i = ip, IPv4Address(i) != nil, !hedefler.contains(i) { hedefler.append(i) }
        var gitti = false
        for h in hedefler {
            if await yolla(veri, host: h) { gitti = true }
        }
        return gitti
    }

    private final class Bir: @unchecked Sendable {
        private let kilit = NSLock()
        private var devam: CheckedContinuation<Bool, Never>?
        init(_ d: CheckedContinuation<Bool, Never>) { devam = d }
        func bitir(_ ok: Bool) {
            kilit.lock()
            let d = devam
            devam = nil
            kilit.unlock()
            d?.resume(returning: ok)
        }
    }

    private static func yolla(_ veri: Data, host: String) async -> Bool {
        await withCheckedContinuation { (devam: CheckedContinuation<Bool, Never>) in
            let bir = Bir(devam)
            let c = NWConnection(host: NWEndpoint.Host(host), port: 9, using: .udp)
            c.stateUpdateHandler = { durum in
                switch durum {
                case .ready:
                    c.send(content: veri, completion: .contentProcessed { hata in
                        c.cancel()
                        bir.bitir(hata == nil)
                    })
                case .failed:
                    c.cancel()
                    bir.bitir(false)
                default:
                    break   // .waiting: yerel ağ izni sorulurken olur; süre sınırı bitirir
                }
            }
            c.start(queue: .global())
            DispatchQueue.global().asyncAfter(deadline: .now() + 3) {
                c.cancel()
                bir.bitir(false)
            }
        }
    }

    // GET /kumanda/ag: bağlıyken MAC/yayın değişmişse Kasa'yı günceller (eski eşleşmeler de böyle doldurulur).
    static func tazele(taban: URL) async {
        guard let (d, h) = await Kumanda.imzaliIstek(yontem: "GET", yol: "/kumanda/ag", taban: taban), h.statusCode == 200,
              let j = (try? JSONSerialization.jsonObject(with: d)) as? [String: Any] else { return }
        kaydet(j)
    }

    // PC'nin {"mac","yayin"} yanıtını Kasa'ya yazar; geçersiz mac yazılmaz.
    static func kaydet(_ j: [String: Any]) {
        guard let m = j["mac"] as? String, macBayt(m) != nil else { return }
        let y = (j["yayin"] as? String).flatMap { IPv4Address($0) != nil ? $0 : nil }
        Kasa.guncelle { $0.mac = m; $0.yayin = y }
    }
}

// PC sekmesi: PC bağlı değilken (kapalı/uykuda) "Uyandır"; bağlıyken yalnız MAC bilgisini tazeler.
struct UyandirSatiri: View {
    let taban: URL?
    @EnvironmentObject private var esles: EslesDurumu
    @State private var durum: Durum = .bos
    @State private var vurus = 0

    enum Durum { case bos, gidiyor, tamam, olmadi }

    private var mac: String? { esles.kayit?.mac.flatMap { Uyandir.macBayt($0) != nil ? $0 : nil } }

    var body: some View {
        Group {
            if taban == nil, esles.hazir != nil, let mac {
                satir(mac)
            } else {
                Color.clear.frame(height: 0)   // .task boş Group'ta tetiklenmez: PC bağlıyken de MAC tazelensin
            }
        }
        .task(id: taban) {
            if let t = taban, !Demo.acik { await Uyandir.tazele(taban: t) }
        }
    }

    private var simge: String {
        switch durum {
        case .tamam: return "checkmark"
        case .olmadi: return "exclamationmark.triangle"
        default: return "power"
        }
    }

    private var daire: some View {
        ZStack {
            Circle().fill(T.yuzey)
            Circle().strokeBorder(T.cizgi, lineWidth: 1)
            if durum == .gidiyor {
                Halka()
            } else {
                Image(systemName: simge).font(.system(size: 22)).foregroundStyle(durum == .olmadi ? T.kirmizi : T.murekkep)
            }
        }
        .frame(width: 64, height: 64)
    }

    private var govde: some View {
        VStack(spacing: 8) {
            daire
            Text("Uyandır").font(F.geist(11.5, .regular, .caption)).foregroundStyle(T.gumus).lineLimit(1).minimumScaleFactor(0.8)
        }
        .frame(maxWidth: .infinity, minHeight: 44)
        .contentShape(Rectangle())
    }

    private func satir(_ mac: String) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Etiket(metin: "Güç").padding(.horizontal, 4).padding(.top, 18).padding(.bottom, 8)
            Button {
                vurus += 1
                gonder(mac)
            } label: { govde }
            .buttonStyle(Bas(olcek: 0.94))
            .disabled(durum == .gidiyor)
            .accessibilityLabel(L("Uyandır"))
            .sensoryFeedback(.impact(weight: .light), trigger: vurus)
        }
    }

    private func gonder(_ mac: String) {
        let yayin = esles.kayit?.yayin
        let ip = esles.kayit?.hosts.first.flatMap { $0.split(separator: ":").first.map(String.init) }   // "ip:port"
        durum = .gidiyor
        Task {
            let ok = Demo.acik ? true : await Uyandir.uyandir(mac: mac, yayin: yayin, ip: ip)
            durum = ok ? .tamam : .olmadi
            UIAccessibility.post(notification: .announcement, argument: L(ok ? "Uyandırma paketi gönderildi" : "Gönderilemedi"))
            try? await Task.sleep(for: .seconds(2))
            durum = .bos
        }
    }
}
