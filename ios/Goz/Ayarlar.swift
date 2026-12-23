import AVFoundation
import SwiftUI
import UIKit
import UserNotifications

// Ayarlar sekme değil: her sekmenin sağ üstündeki dişliden itilen sayfa. Mevcut değer satırda görünür;
// ok yalnız yeni sayfa açan satırda. Temizle Genel grubunun sonunda, kırmızı, oksuz, onaylı.
enum Yol: Hashable { case ayarlar, depolama, tani, ara }

// Tanı her sekmeden açılabilir: kumanda bulucusu Ana'da yaşar; tanı açıkken (acik > 0) PC sekmesi görünmese de arar.
struct PCTani {
    let bulucu: Bulucu
    let acik: Binding<Int>
}

private struct PCTaniAnahtar: EnvironmentKey {
    static let defaultValue: PCTani? = nil
}

extension EnvironmentValues {
    var pcTani: PCTani? {
        get { self[PCTaniAnahtar.self] }
        set { self[PCTaniAnahtar.self] = newValue }
    }
}

// Her sekmenin sağ üstündeki aynı dişli; eşleşme yokken yanında her sekmede aynı "Eşleştir" (sayfa kapatılsa da bulunur).
struct AyarlarDugmesi: ToolbarContent {
    @EnvironmentObject private var esles: EslesDurumu

    var body: some ToolbarContent {
        if esles.hazir == nil {
            ToolbarItem(placement: .topBarTrailing) {
                Button { esles.acik = true } label: {
                    Label("Eşleştir", systemImage: "qrcode.viewfinder")
                }
                .buttonStyle(.glassProminent)
                .tint(T.vurgu)
            }
            ToolbarSpacer(.fixed, placement: .topBarTrailing)
        }
        ToolbarItem(placement: .topBarTrailing) {
            NavigationLink(value: Yol.ayarlar) {
                Image(systemName: "gearshape")
            }
            .accessibilityLabel("Ayarlar")
        }
    }
}

extension View {
    // Ayarlar, Depolama ve Tanı her sekmenin yığınına itilir.
    func ayarlarYolu() -> some View {
        navigationDestination(for: Yol.self) { y in
            switch y {
            case .ayarlar: AyarlarEkrani()
            case .depolama: DepolamaEkrani()
            case .tani: TaniSayfasi()
            case .ara: AramaEkrani(yigin: false)
            }
        }
    }
}

// Tasarım v3 (maket iPhone Ayarlar): büyük başlık, 20/700 bölüm başlıkları, gruplu liste, renkli karolu satırlar.
// Gruplar: PC · Modüller · Bildirimler · İzinler · Genel · Hakkında. Her satır: karo + kısa ad + durum.
// Eşleşme yoksa ilk satır mavi "PC'ye bağla". Anahtarlar yeşil; kırmızı yalnız Unut / Temizle.
// Bildirim tercihleri UserDefaults "bildirim.*"; gönderme/yoklama Telefon.swift'te (C-PROTOKOL).
struct AyarlarEkrani: View {
    @EnvironmentObject private var depo: Depo
    @EnvironmentObject private var model: Model
    @EnvironmentObject private var esles: EslesDurumu
    @EnvironmentObject private var kumanda: Kumanda
    @ObservedObject private var wake = WakeGunluk.ortak
    @Environment(\.scenePhase) private var evre
    @Environment(\.openURL) private var url
    @AppStorage("bildirim.telPC") private var telPC = true
    @AppStorage("bildirim.pcTel") private var pcTel = false   // varsayılan kapalı
    @AppStorage("pano.esitle") private var panoEsitle = false
    @State private var o: Yer.Olcum?
    @State private var sor = false
    @State private var kaldirSor = false
    @State private var temizlendi = 0
    @State private var conch = "kapali"
    @State private var kamera = AVCaptureDevice.authorizationStatus(for: .video)

    // Karo renkleri (maket .tile): mavi bağlantı, gri sistem, mor kamera, koyu Göz.
    private static let gri = Color(uiColor: .systemGray)
    private static let mor = Color(uiColor: .systemIndigo)
    private static let koyu = dyn(0x1D1D1F, 0x3A3A3C)   // koyu temada grup zemininden ayrılsın

    var body: some View {
        List {
            Section {
                if esles.kayit == nil { baglaSatiri } else { pcSatiri }
                NavigationLink { SmbRehber() } label: { satir("PC klasörleri", "folder.fill", T.vurgu) }
                NavigationLink(value: Yol.tani) {
                    LabeledContent {
                        Text(depo.taban != nil ? L("Bağlı") : L("PC yok")).font(F.sayiAlt)
                    } label: {
                        satir("Bağlantı tanısı", "stethoscope", Self.gri)
                    }
                }
            } header: { baslik("PC") }
            Section {
                durumSatiri("Göz", "eye.fill", Self.koyu, durum: gozDurum, acik: depo.taban != nil && depo.yeniSayi > 0)
                durumSatiri("PC", "av.remote.fill", T.vurgu, durum: kumanda.bagli ? "bağlı" : "kapalı", acik: kumanda.bagli)
                durumSatiri("Ses yayını", "hifispeaker.fill", Self.gri, durum: conchDurum, acik: conch == "usb")
                durumSatiri("Aktarım", "arrow.up.arrow.down", T.vurgu, durum: wakeDurum, acik: !wake.sirada.isEmpty)
                durumSatiri("Yayın", "display", T.vurgu, durum: "USB", acik: false)
                durumSatiri("Kamera", "camera.fill", Self.mor, durum: "USB", acik: false)
                Toggle(isOn: $panoEsitle) { satir("Pano eşitleme", "doc.on.clipboard.fill", Self.gri) }.tint(T.yesil)
            } header: { baslik("Modüller") }
            Section {
                Toggle(isOn: $telPC) { satir("Telefon → PC", "iphone", T.vurgu) }.tint(T.yesil)
                if telPC {
                    BildirimTuru(anahtar: "bildirim.telPC.pil", ad: "Pil", simge: "battery.25")
                    BildirimTuru(anahtar: "bildirim.telPC.dosya", ad: "Dosya", simge: "arrow.up.arrow.down")
                    BildirimTuru(anahtar: "bildirim.telPC.pano", ad: "Pano", simge: "doc.on.clipboard")
                }
                Toggle(isOn: $pcTel) { satir("PC → telefon", "desktopcomputer", T.vurgu) }.tint(T.yesil)
                if pcTel {
                    BildirimTuru(anahtar: "bildirim.pcTel.inceleme", ad: "İnceleme", simge: "eye")
                    BildirimTuru(anahtar: "bildirim.pcTel.dosya", ad: "Dosya", simge: "arrow.up.arrow.down")
                }
            } header: { baslik("Bildirimler") }
            Section {
                kameraSatiri
            } header: { baslik("İzinler") }
            Section {
                LabeledContent {
                    Text(maliyet).font(F.sayiAlt)
                } label: {
                    satir("Bu ay", "dollarsign", Self.koyu)
                }
                LabeledContent {
                    Text("\(buAyInceleme)").font(F.sayiAlt)
                } label: {
                    satir("İnceleme", "chart.bar.fill", Self.koyu)
                }
                Toggle(isOn: $model.tasarruf) { satir("Veri tasarrufu", "leaf.fill", T.yesil) }.tint(T.yesil)
                NavigationLink(value: Yol.depolama) {
                    LabeledContent {
                        Text(o.map { Depolama.oran($0.toplam) } ?? "").font(F.sayiAlt)
                    } label: {
                        satir("Telefonda", "internaldrive.fill", Self.gri)
                    }
                }
                Button(role: .destructive) { sor = true } label: {
                    Text("Temizle").font(F.govde).foregroundStyle(T.tehlike)
                        .frame(maxWidth: .infinity, minHeight: 44)
                }
                .disabled((o?.inceleme ?? 0) + (o?.giden ?? 0) == 0)
            } header: { baslik("Genel") }
            Section {
                LabeledContent {
                    Text(surum).font(F.sayiAlt)
                } label: {
                    satir("Moorline", "info", Self.gri)
                }
                imzaSatiri
            } header: { baslik("Hakkında") }
        }
        .listStyle(.insetGrouped)
        .zeminli()
        .navigationTitle("Ayarlar")
        .navigationBarTitleDisplayMode(.large)
        .toolbar(.hidden, for: .tabBar)
        .animation(H.yay, value: telPC)
        .animation(H.yay, value: pcTel)
        .onChange(of: pcTel) { _, y in
            if y { Task { _ = try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound]) } }
        }
        .onChange(of: evre) { _, e in
            if e == .active { kamera = AVCaptureDevice.authorizationStatus(for: .video) }
        }
        .task(id: temizlendi) { o = await Depolama.olc() }
        .task { conch = Self.conchOku() }
        .confirmationDialog("Kareler ve gönderilenler silinsin mi?", isPresented: $sor, titleVisibility: .visible) {
            Button("Temizle", role: .destructive) {
                Task {
                    await Task.detached(priority: .userInitiated) { Kareler.bosalt(); Sira.gidenleriSil() }.value
                    temizlendi += 1
                }
            }
        } message: {
            Text("Sıradakiler kalır. PC bağlıyken kareler yeniden iner.")
        }
        .sensoryFeedback(.success, trigger: temizlendi)
        .confirmationDialog("Eşleşme kaldırılsın mı?", isPresented: $kaldirSor, titleVisibility: .visible) {
            Button("Kaldır", role: .destructive) { esles.kaldir() }
        } message: {
            Text("Yeniden eşleşmek için PC'deki QR.")
        }
    }

    // Bölüm başlığı (.sec): 20/700, büyük harfe çevrilmez.
    private func baslik(_ metin: String) -> some View {
        Etiket(metin: metin).textCase(nil)
    }

    // Satır etiketi: renkli karo + ad (maket .cell). Karo VoiceOver'dan gizli; ad okunur.
    private func satir(_ ad: String, _ simge: String, _ renk: Color) -> some View {
        Label {
            Text(L(ad)).font(F.govde).foregroundStyle(T.murekkep)
        } icon: {
            RenkKaro(simge: simge, renk: renk, boy: 30)
        }
    }

    // Eşleşme yok: ilk bakışta görülen mavi çağrı (QR tarayıcıyı açar).
    private var baglaSatiri: some View {
        Button { esles.acik = true } label: {
            HStack(spacing: 14) {
                RenkKaro(simge: "qrcode.viewfinder", renk: T.vurgu, boy: 42)
                Text("PC'ye bağla")
                    .font(F.levha)
                    .foregroundStyle(T.vurguYazi)
                Spacer(minLength: 8)
                Image(systemName: "chevron.right")
                    .font(.footnote.weight(.semibold))
                    .foregroundStyle(T.ikincil)
                    .accessibilityHidden(true)
            }
            .padding(.vertical, 4)
        }
    }

    // Modül satırı: karo + ad, sağda durum ve nokta (canlı yeşil, değilse sönük).
    private func durumSatiri(_ ad: String, _ simge: String, _ renk: Color, durum: String, acik: Bool) -> some View {
        LabeledContent {
            HStack(spacing: 8) {
                Text(L(durum)).font(F.sayiAlt).foregroundStyle(T.gumus).lineLimit(1)
                DurumNoktasi(renk: acik ? T.yesil : T.ikincil)
            }
        } label: {
            satir(ad, simge, renk)
        }
        .accessibilityElement(children: .combine)
    }

    // Kamera izni (QR ve webcam): verildiyse yeşil "İzinli"; değilse "İzin ver" (ilk kez sorar, sonra iOS Ayarları).
    private var kameraSatiri: some View {
        LabeledContent {
            if kamera == .authorized {
                Text("İzinli").font(F.altKalin).foregroundStyle(T.yesilYazi)
            } else {
                Button("İzin ver") { kameraIzni() }
                    .buttonStyle(.hap)
            }
        } label: {
            satir("Kamera", "camera.fill", Self.mor)
        }
    }

    private func kameraIzni() {
        if kamera == .notDetermined {
            Task {
                _ = await AVCaptureDevice.requestAccess(for: .video)
                kamera = AVCaptureDevice.authorizationStatus(for: .video)
            }
        } else if let u = URL(string: UIApplication.openSettingsURLString) {
            url(u)
        }
    }

    private var gozDurum: String {
        if depo.taban == nil { return "PC yok" }
        let n = depo.yeniSayi
        return n > 0 ? String(localized: "\(n) yeni") : "hazır"
    }

    private var conchDurum: String {
        switch conch {
        case "usb": return "çalıyor"
        case "bekliyor": return "bekliyor"
        default: return "kapalı"
        }
    }

    private var wakeDurum: String {
        if !wake.sirada.isEmpty { return String(localized: "\(wake.sirada.count) sırada") }
        if wake.erisim == 503 { return "PC'de kapalı" }
        return depo.taban != nil ? "hazır" : "PC yok"
    }

    // Ses uzantısının panoya yazdığı "durum|unix|seviye"; 6 sn'den eskiyse kapalı (Araclar SesKarti ile aynı kural).
    private static func conchOku() -> String {
        guard let s = Kopru.ses.string else { return "kapali" }
        let p = s.split(separator: "|")
        guard p.count >= 2, let t = Double(p[1]), Date().timeIntervalSince1970 - t < 6 else { return "kapali" }
        return String(p[0])
    }

    // Eşleşmiş PC (maket PC hücresi): ad + "Bağlı · adres" / "PC yok · son 14:32" / "Onay bekliyor"; sağda Unut.
    private var pcSatiri: some View {
        let bagli = depo.taban != nil
        let onayli = esles.kayit?.onay ?? false
        let ad: String = bagli ? (depo.pcAd ?? esles.kayit?.ad ?? "PC") : (esles.kayit?.ad ?? "PC")
        let alt: String = !onayli ? L("Onay bekliyor") : bagli ? (adres.isEmpty ? L("Bağlı") : "\(L("Bağlı")) · \(adres)") : depo.altBaslik
        return HStack(spacing: 12) {
            HStack(spacing: 14) {
                RenkKaro(simge: "desktopcomputer", renk: T.vurgu, boy: 30)
                VStack(alignment: .leading, spacing: 2) {
                    Text(ad).font(F.govde).foregroundStyle(T.murekkep).lineLimit(1)
                    HStack(spacing: 6) {
                        DurumNoktasi(renk: onayli && bagli ? T.yesil : T.turuncu)
                        Text(alt).font(F.dip).foregroundStyle(T.gumus).lineLimit(1)
                    }
                }
            }
            .accessibilityElement(children: .combine)
            Spacer(minLength: 8)
            Button("Unut", role: .destructive) { kaldirSor = true }
                .buttonStyle(.borderless)
                .font(F.govde)
                .foregroundStyle(T.tehlike)
                .frame(minWidth: 44, minHeight: 44)
                .contentShape(Rectangle())
                .accessibilityLabel("Eşleşmeyi kaldır")
                .disabled(Demo.acik)
        }
    }

    private var adres: String {
        guard let t = depo.taban else { return "" }
        let h = t.host() ?? t.absoluteString
        return t.port.map { "\(h):\($0)" } ?? h
    }

    private var maliyet: String {
        guard let m = depo.canli?.ay_maliyet else { return "—" }
        return String(format: "$%.2f", m)
    }

    // Bu ayın incelemeleri (tarih "yyyy-MM-dd…").
    private var buAyInceleme: Int {
        let f = DateFormatter()
        f.dateFormat = "yyyy-MM"
        let ay = f.string(from: Date())
        return depo.incelemeler.filter { ($0.tarih ?? "").hasPrefix(ay) }.count
    }

    // Yan yükleme imzasına kalan süre ("6 gün"); imza profili yoksa satır görünmez.
    @ViewBuilder private var imzaSatiri: some View {
        if let g = Sira.imzaGun {
            let kalan: String = g == 0 ? L("İmza süresi doldu")
                : Duration.seconds(g * 86400).formatted(.units(allowed: [.days], width: .wide))
            LabeledContent {
                Text(kalan).font(F.sayiAlt)
            } label: {
                satir("İmza", "signature", Self.gri)
            }
        }
    }

    private var surum: String {
        let b = Bundle.main.infoDictionary
        let s = b?["CFBundleShortVersionString"] as? String ?? "—"
        let n = b?["CFBundleVersion"] as? String ?? ""
        return n.isEmpty ? s : "\(s) (\(n))"
    }
}

// Tanı sayfası: açıkken kumanda bulucusu çalışır (Ana sayacı tutar).
struct TaniSayfasi: View {
    @Environment(\.pcTani) private var pc
    @EnvironmentObject private var k: Kumanda

    var body: some View {
        Group {
            if let pc {
                TaniEkrani(bulucu: pc.bulucu, k: k)
            }
        }
        .toolbar(.hidden, for: .tabBar)
        .onAppear {
            guard let pc else { return }
            let b = pc.acik
            b.wrappedValue += 1
        }
        .onDisappear {
            guard let pc else { return }
            let b = pc.acik
            b.wrappedValue = max(0, b.wrappedValue - 1)
        }
    }
}

// Bildirim türü anahtarı: her tür kendi UserDefaults anahtarında, varsayılan açık (yön anahtarı kapalıysa satır görünmez).
private struct BildirimTuru: View {
    let ad: String
    let simge: String
    @AppStorage private var acik: Bool

    init(anahtar: String, ad: String, simge: String) {
        self.ad = ad
        self.simge = simge
        _acik = AppStorage(wrappedValue: true, anahtar)
    }

    var body: some View {
        Toggle(isOn: $acik) {
            Label(L(ad), systemImage: simge)
                .font(F.alt)
                .foregroundStyle(T.gumus)
        }
        .tint(T.yesil)
        .padding(.leading, 12)
    }
}
