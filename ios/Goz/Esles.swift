import AVFoundation
import Network
import Security
import SwiftUI
import UIKit

// MARK: Göç (§9): v1 eşleşmesi bir kez silinir, herkes QR ile yeniden eşleşir.

@MainActor
enum Goc {
    private(set) static var yapildi = false   // açılışta (Temsilci) yazılır

    static func v2() {
        let d = UserDefaults.standard
        guard !Demo.acik, !d.bool(forKey: "goc.v2") else { return }
        SecItemDelete([kSecClass as String: kSecClassGenericPassword,
                       kSecAttrService as String: "\(Kimlik.onek).goz.kumanda"] as CFDictionary)
        try? FileManager.default.removeItem(at: Sira.kok.appendingPathComponent("cihaz.txt"))
        UIPasteboard.remove(withName: UIPasteboard.Name("\(Kimlik.onek).goz.cihaz"))
        UIPasteboard.remove(withName: UIPasteboard.Name("\(Kimlik.onek).goz.pc"))
        d.removeObject(forKey: "bulucu.son._kumanda._tcp")
        d.set(true, forKey: "goc.v2")
        yapildi = true
    }
}

// MARK: Eşleşme durumu (PROTOCOL-V2 §3)

// Ana'da yaşar. Kasa değişince (eşleşme, onay, 401 jeton iptali, kaldırma) yenilenir; iptalde eşleşme sayfası açılır.
@MainActor
final class EslesDurumu: ObservableObject {
    @Published private(set) var kayit: PcKaydi? = Demo.acik
        ? PcKaydi(pin: "", cihaz: "demo", jeton: "", kumanda: "", ad: "Bilgisayar", hosts: [], onay: true)
        : Kasa.kayit
    @Published var acik = Goc.yapildi && Kasa.kayit == nil   // güncellemeden sonraki ilk açılış: QR
    private var gozlem: NSObjectProtocol?
    private var elle = false   // kullanıcı kaldırdı: sayfa kendiliğinden açılmaz

    init() {
        gozlem = NotificationCenter.default.addObserver(forName: Kasa.degisti, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.tazele() }
        }
    }

    // Onaylı eşleşmenin kimliği (değişince keşif yeniden başlar); yoksa nil.
    var hazir: String? { kayit?.onay == true ? kayit?.cihaz : nil }

    func tazele() {
        guard !Demo.acik else { return }
        let eski = kayit
        kayit = Kasa.kayit
        if eski != nil, kayit == nil, !elle { acik = true }   // PC eşleşmeyi kaldırdı: yeniden eşleştir
        elle = false
    }

    func kaldir() {
        guard !Demo.acik else { return }
        elle = true
        Kasa.sil()
    }
}

// MARK: QR (§3.1)

struct QRVeri: Sendable {
    let hosts: [String]   // "ip:port"
    let pin: String
    let sir: String
    let ad: String

    static func coz(_ metin: String) -> QRVeri? {
        guard let c = URLComponents(string: metin), c.scheme == "moorline", c.host == "pair" else { return nil }
        var q: [String: String] = [:]
        for i in c.queryItems ?? [] { q[i.name] = i.value }
        let hex = Set("0123456789abcdef")
        let b64 = Set("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_")
        guard q["v"] == "2",
              let p = Int(q["p"] ?? ""), (1...65535).contains(p),
              let f = q["f"], f.count == 64, f.allSatisfy({ hex.contains($0) }),
              let s = q["s"], s.count == 22, s.allSatisfy({ b64.contains($0) }),
              let h = q["h"] else { return nil }
        let ipler = h.split(separator: ",").map(String.init).filter { IPv4Address($0) != nil }
        guard !ipler.isEmpty else { return nil }
        return QRVeri(hosts: ipler.map { "\($0):\(p)" }, pin: f, sir: s, ad: String((q["n"] ?? "PC").prefix(60)))
    }
}

// MARK: Ağ (§3.2, §3.3)

enum Eslestirici {
    enum Kayit { case tamam(PcKaydi), sir, ulasilamadi }
    enum Onay { case onayli, bekliyor, reddedildi, ulasilamadi }

    // QR'daki sabitle POST /eslestir; ilk yanıt veren adres kazanır. Sır yalnız bu istekte kullanılır, saklanmaz.
    static func kaydol(_ q: QRVeri, cihazAdi: String) async -> Kayit {
        let o = Oturum(s: Sabitleyici.oturum(.ephemeral, Sabitleyici(pin: q.pin)))
        defer { o.s.finishTasksAndInvalidate() }
        guard let govde = try? JSONSerialization.data(withJSONObject: ["sir": q.sir, "ad": cihazAdi]) else { return .ulasilamadi }
        for h in q.hosts {
            guard let u = URL(string: "https://\(h)/eslestir") else { continue }
            var r = URLRequest(url: u)
            r.httpMethod = "POST"
            r.timeoutInterval = 10
            r.setValue("application/json", forHTTPHeaderField: "Content-Type")
            guard let (d, y) = try? await o.upload(for: r, from: govde),
                  let kod = (y as? HTTPURLResponse)?.statusCode else { continue }
            if kod == 401 { return .sir }
            guard kod == 200,
                  let j = (try? JSONSerialization.jsonObject(with: d)) as? [String: Any],
                  let cihaz = j["cihaz"] as? String,
                  let jeton = j["jeton"] as? String, !jeton.isEmpty,
                  let kumanda = j["kumanda"] as? String, Data(base64Encoded: kumanda)?.count == 32
            else { return .ulasilamadi }
            let ad = (j["ad"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? q.ad
            return .tamam(PcKaydi(pin: q.pin, cihaz: cihaz, jeton: jeton, kumanda: kumanda, ad: ad,
                                  hosts: [h] + q.hosts.filter { $0 != h }, onay: false))
        }
        return .ulasilamadi
    }

    // GET /durum: 200 onaylı, 403 onay bekliyor, 401 PC reddetti (kayıt silinir).
    static func onay() async -> Onay {
        guard let k = Kasa.kayit else { return .reddedildi }
        for h in k.hosts {
            guard let u = URL(string: "https://\(h)") else { continue }
            var r = Gonderici.istek("durum", u)
            r.timeoutInterval = 5
            guard let (_, y) = try? await Gonderici.oturum.data(for: r),
                  let kod = (y as? HTTPURLResponse)?.statusCode else { continue }
            switch kod {
            case 200:
                Kasa.guncelle { $0.onay = true }
                Kasa.adres(h)
                return .onayli
            case 401:
                Kasa.sil()
                return .reddedildi
            default:
                return .bekliyor
            }
        }
        return .ulasilamadi
    }
}

// MARK: Eşleşme sayfası

// Yalnız uygulamanın kendi tarayıcısından; moorline:// bağlantısı kaydedilmez (§3.1).
struct EslesSayfasi: View {
    @ObservedObject var esles: EslesDurumu
    @Environment(\.dismiss) private var kapat
    @Environment(\.openURL) private var url
    @State private var evre: Evre = .bekle
    @State private var deneme = 0
    @State private var tamam = 0
    @State private var hata = 0
    @State private var gorev: Task<Void, Never>?

    enum Evre: Equatable {
        case tara, izin, gonder, onay, bitti
        case bekle   // açılış: kamera izni soruluyor
        case hata(String, String)
    }

    var body: some View {
        NavigationStack {
            icerik
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background { T.zemin.ignoresSafeArea() }
                .navigationTitle("Eşleştir")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button { kapat() } label: { Image(systemName: "xmark") }
                            .accessibilityLabel("Kapat")
                    }
                }
        }
        .task(id: deneme) { await basla() }
        .onDisappear { gorev?.cancel() }
        .sensoryFeedback(.success, trigger: tamam)
        .sensoryFeedback(.error, trigger: hata)
    }

    @ViewBuilder private var icerik: some View {
        switch evre {
        case .tara: taraGorunumu
        case .izin: izinGorunumu
        case .gonder, .bekle: Halka()
        case .onay: onayGorunumu
        case .bitti: bittiGorunumu
        case let .hata(simge, metin): hataGorunumu(simge, metin)
        }
    }

    private var taraGorunumu: some View {
        let cerceve = RoundedRectangle(cornerRadius: 28, style: .continuous)
        let ipucu = Label("Moorline › Göz › Ayarlar", systemImage: "desktopcomputer")
            .font(F.altKalin)
            .foregroundStyle(.white)
            .padding(.horizontal, 16)
            .frame(minHeight: 40)
            .glassEffect(.regular, in: .capsule)
        return ZStack {
            QRTarayici { metin in okundu(metin) }
                .ignoresSafeArea()
            cerceve
                .strokeBorder(.white.opacity(0.9), lineWidth: 3)
                .frame(width: 240, height: 240)
                .accessibilityHidden(true)
            VStack {
                Spacer()
                ipucu.padding(.bottom, 32)
            }
        }
    }

    private var izinGorunumu: some View {
        ContentUnavailableView {
            Label("Kamera", systemImage: "camera.fill").font(F.baslik)
        } description: {
            EmptyView()
        } actions: {
            Button {
                if let u = URL(string: UIApplication.openSettingsURLString) { url(u) }
            } label: {
                Label("Ayarlar", systemImage: "gearshape").lineLimit(1)
            }
            .buttonStyle(.glass)
            .foregroundStyle(T.murekkep)
        }
        .foregroundStyle(T.gumus)
    }

    private var onayGorunumu: some View {
        let simge = Image(systemName: "desktopcomputer")
            .font(.system(size: 40, weight: .light))
            .foregroundStyle(T.murekkep)
            .frame(width: 96, height: 96)
            .background(T.yuzey, in: RoundedRectangle(cornerRadius: 28, style: .continuous))
        let ad = Text(esles.kayit?.ad ?? "PC")
            .font(F.baslik).foregroundStyle(T.murekkep)
            .lineLimit(1).minimumScaleFactor(0.5)
        let yeniden = Button { yenidenTara() } label: {
            Label("Yeni QR", systemImage: "qrcode.viewfinder").lineLimit(1)
        }
        .buttonStyle(.glass)
        .foregroundStyle(T.murekkep)
        return VStack(spacing: 0) {
            simge
            ad.padding(.top, 24).padding(.horizontal, 20)
            Label("PC'de onayla", systemImage: "checkmark.shield")
                .font(F.alt).foregroundStyle(T.gumus)
                .padding(.top, 8)
            Halka().padding(.top, 28)
            yeniden.padding(.top, 36)
        }
        .accessibilityElement(children: .contain)
    }

    private var bittiGorunumu: some View {
        Image(systemName: "checkmark.circle.fill")
            .font(.system(size: 64, weight: .light))
            .foregroundStyle(T.murekkep)
            .accessibilityLabel("Eşleşti")
    }

    private func hataGorunumu(_ simge: String, _ metin: String) -> some View {
        ContentUnavailableView {
            Label(metin, systemImage: simge).font(F.baslik)
        } description: {
            EmptyView()
        } actions: {
            Button { yenidenTara() } label: {
                Label("Tekrar", systemImage: "qrcode.viewfinder").lineLimit(1)
            }
            .buttonStyle(.glass)
            .foregroundStyle(T.murekkep)
        }
        .foregroundStyle(T.gumus)
    }

    // MARK: Akış

    private func basla() async {
        if let k = Kasa.kayit, !k.onay {
            evre = .onay
            await bekle()
            return
        }
        evre = .bekle
        var izin = AVCaptureDevice.authorizationStatus(for: .video)
        if izin == .notDetermined {
            izin = await AVCaptureDevice.requestAccess(for: .video) ? .authorized : .denied
        }
        evre = izin == .authorized ? .tara : .izin
    }

    private func okundu(_ metin: String) {
        guard evre == .tara else { return }
        guard let q = QRVeri.coz(metin) else {
            hata += 1
            evre = .hata("qrcode", "QR geçersiz")
            return
        }
        evre = .gonder
        let ad = String(UIDevice.current.name.prefix(40))
        gorev?.cancel()
        gorev = Task {
            switch await Eslestirici.kaydol(q, cihazAdi: ad) {
            case let .tamam(k):
                Kasa.yaz(k)
                evre = .onay
                await bekle()
            case .sir:
                hata += 1
                evre = .hata("clock.badge.xmark", "QR eskidi")
            case .ulasilamadi:
                hata += 1
                evre = .hata("wifi.slash", "PC yok")
            }
        }
    }

    // §3.3: 2 sn'de bir, en çok ~5 dk.
    private func bekle() async {
        for _ in 0..<150 {
            if Task.isCancelled || evre != .onay { return }
            switch await Eslestirici.onay() {
            case .onayli:
                evre = .bitti
                tamam += 1
                try? await Task.sleep(for: .seconds(1))
                kapat()
                return
            case .reddedildi:
                hata += 1
                evre = .hata("xmark.shield", "Reddedildi")
                return
            case .bekliyor, .ulasilamadi:
                try? await Task.sleep(for: .seconds(2))
            }
        }
        if evre == .onay { evre = .hata("clock", "Süre doldu") }
    }

    // Onay bekleyen kayıt varsa bırakılır; yeni QR baştan.
    private func yenidenTara() {
        gorev?.cancel()
        if let k = Kasa.kayit, !k.onay { Kasa.sil() }
        deneme += 1
    }
}

// MARK: Kestirme

// PC sekmesi / PC yok durumları / Ayarlar: eşleşme sayfasını açar.
struct EslesDugmesi: View {
    @EnvironmentObject private var esles: EslesDurumu

    var body: some View {
        Button { esles.acik = true } label: {
            Label("Eşleştir", systemImage: "qrcode.viewfinder")
                .lineLimit(1)
        }
        .buttonStyle(.glass)
        .foregroundStyle(T.murekkep)
    }
}

// Eşleşme yok / PC onayı bekleniyor: tek simge + tek düğme.
struct EslesYok: View {
    @EnvironmentObject private var esles: EslesDurumu

    var body: some View {
        let bekliyor = esles.kayit != nil
        ContentUnavailableView {
            Label(bekliyor ? "PC'de onayla" : "Eşleşme yok",
                  systemImage: bekliyor ? "checkmark.shield" : "qrcode")
        } description: {
            EmptyView()
        } actions: {
            EslesDugmesi()
        }
        .foregroundStyle(T.gumus)
    }
}

// MARK: Kamera

struct QRTarayici: UIViewControllerRepresentable {
    let okundu: (String) -> Void

    func makeUIViewController(context: Context) -> TarayiciVC {
        let v = TarayiciVC()
        v.okundu = okundu
        return v
    }

    func updateUIViewController(_ v: TarayiciVC, context: Context) {
        v.okundu = okundu
    }
}

final class TarayiciVC: UIViewController, AVCaptureMetadataOutputObjectsDelegate {
    var okundu: ((String) -> Void)?

    // AVCaptureSession start/stop ana iş parçacığında olmasın.
    private final class Kutu: @unchecked Sendable { let s = AVCaptureSession() }
    private let kutu = Kutu()
    private let kuyruk = DispatchQueue(label: "moorline.qr")
    private var katman: AVCaptureVideoPreviewLayer?

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        let s = kutu.s
        guard let cihaz = AVCaptureDevice.default(for: .video),
              let giris = try? AVCaptureDeviceInput(device: cihaz), s.canAddInput(giris) else { return }
        s.addInput(giris)
        let cikis = AVCaptureMetadataOutput()
        guard s.canAddOutput(cikis) else { return }
        s.addOutput(cikis)
        cikis.setMetadataObjectsDelegate(self, queue: .main)
        cikis.metadataObjectTypes = [.qr]
        let k = AVCaptureVideoPreviewLayer(session: s)
        k.videoGravity = .resizeAspectFill
        view.layer.addSublayer(k)
        katman = k
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        katman?.frame = view.bounds
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        let k = kutu
        kuyruk.async { if !k.s.isRunning { k.s.startRunning() } }
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        let k = kutu
        kuyruk.async { if k.s.isRunning { k.s.stopRunning() } }
    }

    nonisolated func metadataOutput(_ output: AVCaptureMetadataOutput, didOutput metadataObjects: [AVMetadataObject],
                                    from connection: AVCaptureConnection) {
        guard let metin = (metadataObjects.first as? AVMetadataMachineReadableCodeObject)?.stringValue else { return }
        MainActor.assumeIsolated { self.okundu?(metin) }   // kuyruk: .main
    }
}
