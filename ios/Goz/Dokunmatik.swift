import CryptoKit
import SwiftUI
import UIKit

// PC sekmesi araç çubuğu: touchpad + tuş satırı + dikte (GET /kumanda/dokunmatik → WebSocket, imzalı;
// PC'de cihaz başına "dokunmatik" izni). İleti biçimi masaustu/src/dokunmatik.rs başında: {"t": tür, ...}.
// 1 parmak = fare, 2 parmak = kaydırma, dokun = sol tık, 2 parmakla dokun = sağ tık. Ping 5 sn'de bir (gecikme başlıkta).

@MainActor
final class DokunmatikKanal: ObservableObject {
    enum Hal: Equatable { case kapali, baglaniyor, bagli, izinYok }

    @Published private(set) var hal: Hal = .kapali
    @Published private(set) var gecikme: Int?
    @Published private(set) var modlar: Set<String> = []

    // ponytail: sabit çarpanlar; telefonda ayar gerekirse buradan
    static let hiz: CGFloat = 1.6        // nokta → piksel (Windows ivmesi üstüne)
    static let teker: CGFloat = 4        // nokta → tekerlek birimi (30 pt ≈ bir çentik)

    private var taban: URL?
    private var gorev: URLSessionWebSocketTask?
    private var nabiz: Task<Void, Never>?
    private var pingler: [Int: Date] = [:]
    private var pingNo = 0
    private var hareketBirik = CGPoint.zero
    private var kaydirBirik = CGPoint.zero
    private var sonHareket = Date.distantPast

    func ac(_ t: URL) {
        taban = t
        guard gorev == nil, !Demo.acik, let r = Self.istek(t) else { return }
        hal = .baglaniyor
        let g = Gonderici.oturum.s.webSocketTask(with: r)
        gorev = g
        g.resume()
        dinle(g)
        nabiz = Task { [weak self] in
            while !Task.isCancelled {
                self?.ping()
                try? await Task.sleep(for: .seconds(5))
            }
        }
    }

    func kapat() {
        nabiz?.cancel()
        nabiz = nil
        gorev?.cancel(with: .normalClosure, reason: nil)
        gorev = nil
        pingler = [:]
        gecikme = nil
        hal = .kapali
    }

    // Sırayı korumak için tamamlama bloklu send (ayrı Task'ler sırayı karıştırabilir). Kopuksa yeniden açar.
    private func gonder(_ j: [String: Any]) {
        if gorev == nil, hal != .izinYok, let t = taban { ac(t) }
        guard let g = gorev, let d = try? JSONSerialization.data(withJSONObject: j),
              let s = String(data: d, encoding: .utf8) else { return }
        g.send(.string(s)) { _ in }   // hata dinle()'de görülür
    }

    private func dinle(_ g: URLSessionWebSocketTask) {
        Task { [weak self] in
            while true {
                guard let m = try? await g.receive() else {
                    self?.koptu(g)
                    return
                }
                if case .string(let s) = m { self?.ileti(s) }
            }
        }
    }

    private func ileti(_ s: String) {
        guard let j = (try? JSONSerialization.jsonObject(with: Data(s.utf8))) as? [String: Any],
              j["t"] as? String == "pong", let n = j["n"] as? Int,
              let t0 = pingler.removeValue(forKey: n) else { return }
        hal = .bagli
        gecikme = Int(Date().timeIntervalSince(t0) * 1000)
    }

    private func koptu(_ g: URLSessionWebSocketTask) {
        guard gorev === g else { return }
        let kod = (g.response as? HTTPURLResponse)?.statusCode
        kapat()
        if kod == 403 { hal = .izinYok }
    }

    private func ping() {
        pingNo += 1
        pingler = pingler.filter { $0.key > pingNo - 4 }
        pingler[pingNo] = Date()
        gonder(["t": "ping", "n": pingNo])
    }

    // MARK: girdiler

    func hareket(_ d: CGPoint) {
        hareketBirik.x += d.x * Self.hiz
        hareketBirik.y += d.y * Self.hiz
        if Date().timeIntervalSince(sonHareket) >= 0.012 { bosalt() }
    }

    // Biriken hareket (jest bitişinde de çağrılır).
    func bosalt() {
        let dx = Int(hareketBirik.x.rounded()), dy = Int(hareketBirik.y.rounded())
        guard dx != 0 || dy != 0 else { return }
        hareketBirik.x -= CGFloat(dx)
        hareketBirik.y -= CGFloat(dy)
        sonHareket = Date()
        gonder(["t": "hareket", "dx": dx, "dy": dy])
    }

    // Doğal kaydırma: parmak aşağı = içerik aşağı = tekerlek yukarı.
    func kaydir(_ d: CGPoint) {
        kaydirBirik.x += d.x * Self.teker
        kaydirBirik.y += d.y * Self.teker
        let dx = Int(kaydirBirik.x), dy = Int(kaydirBirik.y)
        guard dx != 0 || dy != 0 else { return }
        kaydirBirik.x -= CGFloat(dx)
        kaydirBirik.y -= CGFloat(dy)
        gonder(["t": "kaydir", "dx": -dx, "dy": dy])
    }

    func tik(_ d: String) {
        bosalt()
        gonder(["t": "tik", "d": d])
    }

    func tus(_ ad: String) {
        gonder(["t": "tus", "ad": ad, "mod": modlar.sorted()])
        modlar = []
    }

    // Değiştirici kilitlenir, sonraki tuşa eklenir. Win tek başına kilitliyken yeniden dokunmak onu yalnız gönderir (Başlat).
    func mod(_ m: String) {
        if modlar.contains(m) {
            modlar.remove(m)
            if m == "win", modlar.isEmpty { gonder(["t": "tus", "ad": m]) }   // tek Alt menü çubuğunu açardı
        } else {
            modlar.insert(m)
        }
    }

    // Dikte/yazı. Değiştirici kilitliyse tek harf kısayol olur (Ctrl + C).
    func yaz(_ metin: String) {
        let m = metin.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !m.isEmpty else { return }
        if !modlar.isEmpty, m.count == 1, let c = m.lowercased().first, c.isASCII, c.isLetter || c.isNumber {
            tus(String(c))
        } else {
            gonder(["t": "yazi", "m": String(m.prefix(2000))])
        }
    }

    // İmzalı açılış isteği (§6.3, Kumanda.imzaliIstek ile aynı imza), https → wss.
    private static func istek(_ taban: URL) -> URLRequest? {
        guard let e = Kasa.kayit, e.onay, let anahtar = Data(base64Encoded: e.kumanda) else { return nil }
        let yol = "/kumanda/dokunmatik"
        let zaman = String(Int(Date().timeIntervalSince1970))
        let nonce = (0..<16).map { _ in String(format: "%02x", UInt8.random(in: 0...255)) }.joined()
        let imza = HMAC<SHA256>.authenticationCode(for: Data("GET\n\(yol)\n\(zaman)\n\(nonce)\n".utf8),
                                                   using: SymmetricKey(data: anahtar))
        var r = Gonderici.istek(String(yol.dropFirst()), taban)
        guard let u = r.url, var c = URLComponents(url: u, resolvingAgainstBaseURL: false) else { return nil }
        c.scheme = c.scheme == "http" ? "ws" : "wss"
        r.url = c.url
        r.timeoutInterval = 20
        r.setValue(zaman, forHTTPHeaderField: "X-Zaman")
        r.setValue(nonce, forHTTPHeaderField: "X-Nonce")
        r.setValue(imza.map { String(format: "%02x", $0) }.joined(), forHTTPHeaderField: "X-Imza")
        return r
    }
}

// MARK: araç çubuğu düğmesi

@MainActor
struct DokunmatikDugmesi: ToolbarContent {
    @ObservedObject var k: Kumanda
    @State private var hedef: Acilis?   // açılıştaki adres: k.taban keşifte nil olursa ekran boş/"/" açılmasın

    struct Acilis: Identifiable {
        let id = UUID()
        let adres: URL
    }

    var body: some ToolbarContent {
        ToolbarItem(placement: .topBarTrailing) {
            Button {
                if let t = k.taban { hedef = Acilis(adres: t) }
            } label: {
                Label("Dokunmatik", systemImage: "rectangle.and.hand.point.up.left")
            }
            .frame(minWidth: 44, minHeight: 44)
            .disabled(k.taban == nil || Demo.acik)
            .fullScreenCover(item: $hedef) { h in
                DokunmatikEkrani(taban: h.adres, ad: k.durum?.ad)
            }
        }
    }
}

// MARK: ekran

struct DokunmatikEkrani: View {
    let taban: URL
    let ad: String?
    @StateObject private var k = DokunmatikKanal()
    @State private var metin = ""
    @Environment(\.dismiss) private var kapat
    @Environment(\.scenePhase) private var faz

    private var altBaslik: String {
        switch k.hal {
        case .bagli: return k.gecikme.map { "\($0) ms" } ?? "—"
        case .baglaniyor: return "…"
        case .izinYok: return L("İzin yok")
        case .kapali: return L("Bağlı değil")
        }
    }

    var body: some View {
        NavigationStack {
            VStack(spacing: 10) {
                yuzey
                TusSatiri(k: k)
                yaziSatiri
            }
            .padding(.horizontal, 12)
            .padding(.bottom, 8)
            .zeminli()
            .navigationTitle(ad ?? "PC")
            .navigationBarTitleDisplayMode(.inline)
            .navigationSubtitle(altBaslik)
            .toolbar {
                ToolbarItem(placement: .topBarLeading) {
                    Button {
                        kapat()
                    } label: {
                        Label("Kapat", systemImage: "xmark")
                    }
                    .frame(minWidth: 44, minHeight: 44)
                }
            }
        }
        .onAppear { k.ac(taban) }
        .onDisappear { k.kapat() }
        .onChange(of: faz) { _, f in
            if f == .active { k.ac(taban) } else { k.kapat() }
        }
    }

    private var yuzey: some View {
        let sekil = RoundedRectangle(cornerRadius: 22, style: .continuous)
        return DokunmatikYuzey(k: k)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(T.yuzey, in: sekil)
            .overlay { sekil.strokeBorder(T.cizgi, lineWidth: 1) }
            .overlay {
                if k.hal == .izinYok {
                    ContentUnavailableView {
                        Label("İzin yok", systemImage: "lock")
                    } description: {
                        Label("PC › Cihazlar", systemImage: "desktopcomputer").font(F.kod)
                    }
                    .foregroundStyle(T.gumus)
                }
            }
    }

    private var yaziAlani: some View {
        TextField("Yaz", text: $metin, axis: .vertical)
            .lineLimit(1...4)
            .font(F.govde)
            .padding(.horizontal, 14)
            .padding(.vertical, 11)
            .frame(minHeight: 44)
            .background(T.yuzey2, in: RoundedRectangle(cornerRadius: 14, style: .continuous))
    }

    private var yaziSatiri: some View {
        HStack(spacing: 8) {
            yaziAlani
            Button {
                k.yaz(metin)
                metin = ""
            } label: {
                Image(systemName: "paperplane.fill")
                    .font(.system(size: 18, weight: .semibold))
                    .frame(width: 44, height: 44)
            }
            .tint(T.kirmizi)
            .disabled(metin.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            .accessibilityLabel("Gönder")
        }
    }
}

// MARK: tuş satırı

struct TusSatiri: View {
    @ObservedObject var k: DokunmatikKanal

    struct Tus: Identifiable {
        let ad: String          // dokunmatik.rs beyaz listesindeki ad
        let yazi: String?       // görünen kısa ad (yoksa simge)
        let simge: String?
        let ses: String         // VoiceOver
        var id: String { ad }
    }

    static let modlar: [Tus] = [
        Tus(ad: "ctrl", yazi: "Ctrl", simge: nil, ses: "Control"),
        Tus(ad: "alt", yazi: "Alt", simge: nil, ses: "Alt"),
        Tus(ad: "shift", yazi: nil, simge: "shift", ses: "Shift"),
        Tus(ad: "win", yazi: nil, simge: "squareshape.split.2x2", ses: "Windows"),
    ]
    static let ana: [Tus] = [
        Tus(ad: "esc", yazi: "Esc", simge: nil, ses: "Escape"),
        Tus(ad: "tab", yazi: nil, simge: "arrow.right.to.line", ses: "Sekme"),
        Tus(ad: "geri", yazi: nil, simge: "delete.left", ses: "Geri sil"),
        Tus(ad: "enter", yazi: nil, simge: "return", ses: "Enter"),
    ]
    static let diger: [Tus] = [
        Tus(ad: "sol", yazi: nil, simge: "arrow.left", ses: "Sol ok"),
        Tus(ad: "yukari", yazi: nil, simge: "arrow.up", ses: "Yukarı ok"),
        Tus(ad: "asagi", yazi: nil, simge: "arrow.down", ses: "Aşağı ok"),
        Tus(ad: "sag", yazi: nil, simge: "arrow.right", ses: "Sağ ok"),
        Tus(ad: "sil", yazi: nil, simge: "delete.right", ses: "Sil"),
        Tus(ad: "home", yazi: "Home", simge: nil, ses: "Home"),
        Tus(ad: "end", yazi: "End", simge: nil, ses: "End"),
        Tus(ad: "pgup", yazi: "PgUp", simge: nil, ses: "Page Up"),
        Tus(ad: "pgdn", yazi: "PgDn", simge: nil, ses: "Page Down"),
    ] + (1...12).map { Tus(ad: "f\($0)", yazi: "F\($0)", simge: nil, ses: "F\($0)") }

    var body: some View {
        VStack(spacing: 8) {
            HStack(spacing: 6) {
                ForEach(Self.modlar) { t in dugme(t, mod: true) }
                Spacer(minLength: 6)
                ForEach(Self.ana) { t in dugme(t, mod: false) }
            }
            ScrollView(.horizontal, showsIndicators: false) {
                HStack(spacing: 6) {
                    ForEach(Self.diger) { t in dugme(t, mod: false) }
                }
            }
        }
    }

    private func dugme(_ t: Tus, mod: Bool) -> some View {
        let secili = mod && k.modlar.contains(t.ad)
        let zemin: Color = secili ? T.kirmizi : T.yuzey2
        let renk: Color = secili ? .white : T.murekkep
        return Button {
            if mod { k.mod(t.ad) } else { k.tus(t.ad) }
        } label: {
            etiket(t)
                .foregroundStyle(renk)
                .frame(minWidth: 44, minHeight: 44)
                .padding(.horizontal, t.yazi == nil ? 0 : 6)
                .background(zemin, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
        }
        .buttonStyle(.plain)
        .sensoryFeedback(.impact(weight: .light), trigger: secili)
        .accessibilityLabel(Text(LocalizedStringKey(t.ses)))
        .accessibilityAddTraits(secili ? .isSelected : [])
    }

    @ViewBuilder private func etiket(_ t: Tus) -> some View {
        if let y = t.yazi {
            Text(verbatim: y).font(F.altKalin)
        } else {
            Image(systemName: t.simge ?? "questionmark").font(.system(size: 16, weight: .semibold))
        }
    }
}

// MARK: dokunma yüzeyi (UIKit jestleri: SwiftUI'da 1/2 parmak ayrımı yok)

struct DokunmatikYuzey: UIViewRepresentable {
    let k: DokunmatikKanal

    func makeCoordinator() -> Koordinator { Koordinator(k) }

    func makeUIView(context: Context) -> UIView {
        let v = UIView()
        v.backgroundColor = .clear
        v.isMultipleTouchEnabled = true
        let c = context.coordinator

        let tek = UIPanGestureRecognizer(target: c, action: #selector(Koordinator.tek(_:)))
        tek.minimumNumberOfTouches = 1
        tek.maximumNumberOfTouches = 1
        let iki = UIPanGestureRecognizer(target: c, action: #selector(Koordinator.iki(_:)))
        iki.minimumNumberOfTouches = 2
        iki.maximumNumberOfTouches = 2
        let dokun = UITapGestureRecognizer(target: c, action: #selector(Koordinator.sol))
        let dokun2 = UITapGestureRecognizer(target: c, action: #selector(Koordinator.sag))
        dokun2.numberOfTouchesRequired = 2
        for g: UIGestureRecognizer in [tek, iki, dokun, dokun2] { v.addGestureRecognizer(g) }

        v.isAccessibilityElement = true
        v.accessibilityLabel = L("Dokunmatik yüzey")
        v.accessibilityTraits = .allowsDirectInteraction
        v.accessibilityCustomActions = [
            UIAccessibilityCustomAction(name: L("Sol tık"), target: c, selector: #selector(Koordinator.solErisim)),
            UIAccessibilityCustomAction(name: L("Sağ tık"), target: c, selector: #selector(Koordinator.sagErisim)),
        ]
        return v
    }

    func updateUIView(_ v: UIView, context: Context) {}

    @MainActor
    final class Koordinator: NSObject {
        let k: DokunmatikKanal
        private let titresim = UIImpactFeedbackGenerator(style: .light)

        init(_ k: DokunmatikKanal) { self.k = k }

        @objc func tek(_ g: UIPanGestureRecognizer) {
            let t = g.translation(in: g.view)
            g.setTranslation(.zero, in: g.view)
            k.hareket(t)
            if g.state == .ended || g.state == .cancelled { k.bosalt() }
        }

        @objc func iki(_ g: UIPanGestureRecognizer) {
            let t = g.translation(in: g.view)
            g.setTranslation(.zero, in: g.view)
            k.kaydir(t)
        }

        @objc func sol() {
            titresim.impactOccurred()
            k.tik("sol")
        }

        @objc func sag() {
            titresim.impactOccurred(intensity: 0.8)
            k.tik("sag")
        }

        // VoiceOver özel eylemleri (seçici Bool döner)
        @objc func solErisim() -> Bool { sol(); return true }
        @objc func sagErisim() -> Bool { sag(); return true }
    }
}
