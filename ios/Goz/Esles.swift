import AVFoundation
import CryptoKit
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

    // İki ekranda aynı 6 haneli doğrulama kodu. PC jetonun SHA-256'sını zaten saklar (cihazlar kaydı "jeton" alanı),
    // protokol değişmeden aynı kodu oradan hesaplar: d = SHA256(jeton UTF-8), kod = BE-UInt32(d[0..<4]) % 1_000_000,
    // 6 haneye sıfırla doldurulur. Deneme vektörü: jeton "abc" → "432319".
    static func kod(_ jeton: String) -> String {
        let d = Array(SHA256.hash(data: Data(jeton.utf8)))
        let n = d.prefix(4).reduce(UInt32(0)) { $0 << 8 | UInt32($1) } % 1_000_000
        return String(format: "%06u", n)
    }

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
            let ag = j["ag"] as? [String: Any]   // Wake-on-LAN bilgisi (yoksa nil)
            let ad = (j["ad"] as? String).flatMap { $0.isEmpty ? nil : $0 } ?? q.ad
            return .tamam(PcKaydi(pin: q.pin, cihaz: cihaz, jeton: jeton, kumanda: kumanda, ad: ad,
                                  hosts: [h] + q.hosts.filter { $0 != h }, onay: false,
                                  mac: ag?["mac"] as? String, yayin: ag?["yayin"] as? String))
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
    @State private var bitis = Date()   // onay bekleme sonu (kalan süre göstergesi ile aynı saat)
    @Environment(\.accessibilityReduceMotion) private var az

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
        let ipucu = Label("PC'deki QR", systemImage: "desktopcomputer")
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
            .buttonStyle(.hap)
        }
        .foregroundStyle(T.gumus)
    }

    // Maket "Kodlar aynı mı?": PC kartının küçük çizimi, iki ekranda aynı 6 hane, kalan süre, altta İptal.
    // Onay gelince kendiliğinden geçer.
    private var onayGorunumu: some View {
        let pcAdi: String = esles.kayit?.ad ?? "PC"
        let kod = esles.kayit.map { Eslestirici.kod($0.jeton) } ?? ""
        let gorunen: String = kod.count == 6 ? "\(kod.prefix(3)) \(kod.suffix(3))" : kod
        return VStack(spacing: 0) {
            Spacer(minLength: 24)
            PcOnayCizimi(telefon: String(UIDevice.current.name.prefix(40)), pc: pcAdi)
            Text("Kodlar aynı mı?")
                .font(Font.title.weight(.bold))
                .foregroundStyle(T.murekkep)
                .lineLimit(1).minimumScaleFactor(0.6)
                .padding(.top, 36)
                .accessibilityAddTraits(.isHeader)
            Text(gorunen)
                .font(.system(size: 34, weight: .semibold).monospacedDigit())
                .tracking(34 * 0.14)
                .foregroundStyle(T.murekkep)
                .padding(.top, 14)
                .accessibilityLabel(kod.map { String($0) }.joined(separator: " "))
            Text("PC'de Onayla'ya bas")
                .font(F.alt).foregroundStyle(T.gumus)
                .lineLimit(1).minimumScaleFactor(0.8)
                .padding(.top, 6)
            HStack(spacing: 6) {
                Image(systemName: "timer").accessibilityHidden(true)
                Text(timerInterval: Date()...max(Date(), bitis), countsDown: true)
                    .font(F.sayiAlt)
            }
            .foregroundStyle(T.gumus)
            .padding(.top, 10)
            Button { yenidenTara() } label: {
                Label("Yeni QR", systemImage: "qrcode.viewfinder")
            }
            .buttonStyle(.hapIkincil)
            .padding(.top, 20)
            Spacer(minLength: 24)
            Button { iptal() } label: { Text("İptal") }
                .buttonStyle(.anaIkincil)
        }
        .padding(.horizontal, 20)
        .padding(.bottom, 16)
        .accessibilityElement(children: .contain)
    }

    // Maket .okbig: yeşil daire + onay, "Eşleşti"; zıplayarak gelir (Hareketi azalt: yalnız görünür).
    private var bittiGorunumu: some View {
        VStack(spacing: 22) {
            Image(systemName: "checkmark")
                .font(.system(size: 44, weight: .bold))
                .foregroundStyle(.white)
                .frame(width: 96, height: 96)
                .background(T.yesil, in: Circle())
            Text("Eşleşti").font(F.buyuk).foregroundStyle(T.murekkep)
        }
        .transition(az ? AnyTransition.opacity : .scale(scale: 0.6).combined(with: .opacity))
        .accessibilityElement(children: .combine)
    }

    private func hataGorunumu(_ simge: String, _ metin: String) -> some View {
        ContentUnavailableView {
            Label(L(metin), systemImage: simge).font(F.baslik)
        } description: {
            if simge == "wifi.slash" { PCIpucu() }   // PC'ye ulaşılamadı
        } actions: {
            Button { yenidenTara() } label: {
                Label("Tekrar dene", systemImage: "qrcode.viewfinder").lineLimit(1)
            }
            .buttonStyle(.hap)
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

    // §3.3: 1 sn'de bir (PC'de basılınca hemen geçsin), en çok 5 dk (bitis; ekrandaki sayaç aynı saat).
    private func bekle() async {
        bitis = Date().addingTimeInterval(300)
        while Date() < bitis {
            if Task.isCancelled || evre != .onay { return }
            let sonuc = await Eslestirici.onay()
            if Task.isCancelled || evre != .onay { return }   // İptal yoklama sürerken basıldı
            switch sonuc {
            case .onayli:
                if az { evre = .bitti } else { withAnimation(H.zipla) { evre = .bitti } }
                tamam += 1
                try? await Task.sleep(for: .seconds(1))
                kapat()
                return
            case .reddedildi:
                hata += 1
                evre = .hata("xmark.shield", "Reddedildi")
                return
            case .bekliyor, .ulasilamadi:
                try? await Task.sleep(for: .seconds(1))
            }
        }
        if evre == .onay { evre = .hata("clock", "Süre doldu") }
    }

    // İptal: bekleyen kayıt silinir (elle: sayfa kendiliğinden yeniden açılmaz), sayfa kapanır.
    private func iptal() {
        gorev?.cancel()
        evre = .bekle
        if let k = esles.kayit, !k.onay { esles.kaldir() }
        kapat()
    }

    // Onay bekleyen kayıt varsa bırakılır; yeni QR baştan.
    private func yenidenTara() {
        gorev?.cancel()
        if let k = Kasa.kayit, !k.onay { Kasa.sil() }
        deneme += 1
    }
}

// MARK: PC onay kartı çizimi

// PC'de açılan kartın küçük eşi: telefon → PC akan noktalar, ekranda cihaz adı + Reddet / Onayla (Onayla nabız atar).
struct PcOnayCizimi: View {
    let telefon: String
    let pc: String
    @Environment(\.accessibilityReduceMotion) private var az

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 30.0, paused: az)) { c in
            let t: Double = az ? 0.35 : c.date.timeIntervalSinceReferenceDate
            HStack(spacing: 10) {
                Image(systemName: "iphone")
                    .font(.system(size: 30, weight: .light))
                    .foregroundStyle(T.vurgu)
                noktalar(t)
                ekran(t)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("PC ekranındaki kartta Onayla'ya bas")
    }

    private func noktalar(_ t: Double) -> some View {
        HStack(spacing: 5) {
            ForEach(0..<3, id: \.self) { i in
                let faz: Double = (t * 1.2 - Double(i) * 0.18).truncatingRemainder(dividingBy: 1)
                let parlak: Double = max(0.2, 1 - abs(faz - 0.4) * 2.2)
                Circle().fill(T.vurgu)
                    .frame(width: 6, height: 6)
                    .opacity(parlak)
            }
        }
    }

    private func ekran(_ t: Double) -> some View {
        let nabiz: Double = (t / 1.4).truncatingRemainder(dividingBy: 1)
        let kart = VStack(spacing: 6) {
            Text(telefon)
                .font(F.minik).foregroundStyle(T.murekkep)
                .lineLimit(1).minimumScaleFactor(0.6)
            HStack(spacing: 5) {
                Capsule().fill(T.dolgu)
                    .frame(width: 34, height: 16)
                    .overlay { Text("Reddet").font(.system(size: 7, weight: .semibold)).foregroundStyle(T.gumus) }
                Capsule().fill(T.vurgu)
                    .frame(width: 48, height: 16)
                    .overlay { Text("Onayla").font(.system(size: 7, weight: .semibold)).foregroundStyle(.white) }
                    .background {
                        Capsule().stroke(T.vurgu, lineWidth: 2)
                            .scaleEffect(1 + nabiz * 0.5)
                            .opacity(az ? 0 : 1 - nabiz)
                    }
            }
        }
        .padding(10)
        .background(T.yuzey, in: RoundedRectangle(cornerRadius: 10, style: .continuous))
        .frame(width: 112)
        let govde = RoundedRectangle(cornerRadius: 12, style: .continuous)
        return VStack(spacing: 0) {
            kart
                .frame(width: 150, height: 96)
                .background(T.dolgu, in: govde)
                .overlay { govde.stroke(T.cizgi, lineWidth: 1.5) }
            Rectangle().fill(T.cizgi).frame(width: 4, height: 12)
            Capsule().fill(T.cizgi).frame(width: 46, height: 4)
        }
    }
}

// MARK: Kestirme

// Eşleşme yok / PC onayı bekleniyor: tek simge; Eşleştir eylemi araç çubuğunda (AyarlarDugmesi), her sekmede aynı yerde.
struct EslesYok: View {
    @EnvironmentObject private var esles: EslesDurumu

    var body: some View {
        let bekliyor = esles.kayit != nil
        ContentUnavailableView {
            Label(bekliyor ? L("PC'de onayla") : L("Eşleşme yok"),
                  systemImage: bekliyor ? "checkmark.shield" : "qrcode")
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
