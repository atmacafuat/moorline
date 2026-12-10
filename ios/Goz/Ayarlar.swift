import SwiftUI
import UserNotifications

// Ayarlar sekme değil: her sekmenin sağ üstündeki dişliden itilen sayfa. Mevcut değer satırda görünür;
// ok yalnız yeni sayfa açan satırda. Temizle en altta, kırmızı, oksuz, onaylı.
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
                .tint(T.kirmizi)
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

// Gruplar (PC Ayarlar ile aynı sıra): Cihazlar · Modüller · Bildirimler · Sen · Veri ve yedek · Hakkında.
// Her satır: simge + kısa ad + durum. Eşleşme yoksa ilk satır kırmızı "PC'ye bağla".
// Bildirim tercihleri UserDefaults "bildirim.*"; gönderme/yoklama Telefon.swift'te (C-PROTOKOL).
struct AyarlarEkrani: View {
    @EnvironmentObject private var depo: Depo
    @EnvironmentObject private var model: Model
    @EnvironmentObject private var esles: EslesDurumu
    @EnvironmentObject private var kumanda: Kumanda
    @ObservedObject private var wake = WakeGunluk.ortak
    @AppStorage("bildirim.telPC") private var telPC = true
    @AppStorage("bildirim.pcTel") private var pcTel = false   // varsayılan kapalı
    @AppStorage("pano.esitle") private var panoEsitle = false
    @State private var o: Yer.Olcum?
    @State private var sor = false
    @State private var kaldirSor = false
    @State private var temizlendi = 0
    @State private var conch = "kapali"

    var body: some View {
        List {
            Section("Cihazlar") {
                if esles.kayit == nil { baglaSatiri }
                pcSatiri
                if esles.kayit != nil { eslesmeSatiri }
                NavigationLink { SmbRehber() } label: { Label("PC klasörleri", systemImage: "folder") }
                NavigationLink(value: Yol.tani) {
                    LabeledContent {
                        Text(depo.taban != nil ? L("Bağlı") : L("PC yok")).font(F.sayiAlt)
                    } label: {
                        Label("Bağlantı tanısı", systemImage: "stethoscope")
                    }
                }
            }
            Section("Modüller") {
                durumSatiri("Göz", durum: gozDurum, acik: depo.taban != nil && depo.yeniSayi > 0) { Image(systemName: "eye") }
                durumSatiri("PC", durum: kumanda.bagli ? "bağlı" : "kapalı", acik: kumanda.bagli) { Image(systemName: "desktopcomputer") }
                durumSatiri("Conch", durum: conchDurum, acik: conch == "usb") {
                    ConchKabuk()
                        .stroke(style: StrokeStyle(lineWidth: 1.6, lineCap: .round, lineJoin: .round))
                        .frame(width: 20, height: 20)
                }
                durumSatiri("Wake", durum: wakeDurum, acik: !wake.sirada.isEmpty) { Image(systemName: "water.waves") }
                durumSatiri("Ekran", durum: "USB", acik: false) { Image(systemName: "rectangle.on.rectangle") }
                durumSatiri("Kamera", durum: "USB", acik: false) { Image(systemName: "camera") }
                Toggle(isOn: $panoEsitle) {
                    Label("Pano eşitleme", systemImage: "doc.on.clipboard")
                }
            }
            Section("Bildirimler") {
                Toggle(isOn: $telPC) {
                    Label("Telefon → PC", systemImage: "iphone")
                }
                if telPC {
                    BildirimTuru(anahtar: "bildirim.telPC.inceleme", ad: "İnceleme", simge: "eye")
                    BildirimTuru(anahtar: "bildirim.telPC.pil", ad: "Pil", simge: "battery.25")
                    BildirimTuru(anahtar: "bildirim.telPC.conch", ad: "Conch", simge: "hifispeaker")
                    BildirimTuru(anahtar: "bildirim.telPC.dosya", ad: "Dosya", simge: "water.waves")
                    BildirimTuru(anahtar: "bildirim.telPC.pano", ad: "Pano", simge: "doc.on.clipboard")
                }
                Toggle(isOn: $pcTel) {
                    Label("PC → telefon", systemImage: "desktopcomputer")
                }
                if pcTel {
                    BildirimTuru(anahtar: "bildirim.pcTel.inceleme", ad: "İnceleme", simge: "eye")
                    BildirimTuru(anahtar: "bildirim.pcTel.dosya", ad: "Dosya", simge: "water.waves")
                }
            }
            Section("Sen") {
                LabeledContent {
                    Text(maliyet).font(F.sayiAlt)
                } label: {
                    Label("Bu ay", systemImage: "dollarsign.circle")
                }
                LabeledContent {
                    Text("\(buAyInceleme)").font(F.sayiAlt)
                } label: {
                    Label("İnceleme", systemImage: "chart.bar")
                }
            }
            Section("Veri ve yedek") {
                Toggle(isOn: $model.tasarruf) {
                    Label("Veri tasarrufu", systemImage: "leaf")
                }
                NavigationLink(value: Yol.depolama) {
                    LabeledContent {
                        Text(o.map { Depolama.oran($0.toplam) } ?? "").font(F.sayiAlt)
                    } label: {
                        Label("Telefonda", systemImage: "internaldrive")
                    }
                }
                Button(role: .destructive) { sor = true } label: {
                    Label("Temizle", systemImage: "trash")
                        .foregroundStyle(T.kirmizi)
                }
                .disabled((o?.inceleme ?? 0) + (o?.giden ?? 0) == 0)
            }
            Section("Hakkında") {
                LabeledContent {
                    Text(surum).font(F.sayiAlt)
                } label: {
                    Label("Moorline", systemImage: "info.circle")
                }
            }
        }
        .listStyle(.insetGrouped)
        .zeminli()
        .navigationTitle("Ayarlar")
        .navigationBarTitleDisplayMode(.large)
        .toolbar(.hidden, for: .tabBar)
        .animation(.snappy, value: telPC)
        .animation(.snappy, value: pcTel)
        .onChange(of: pcTel) { _, y in
            if y { Task { _ = try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound]) } }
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

    // Eşleşme yok: ilk bakışta görülen kırmızı çağrı (QR tarayıcıyı açar).
    private var baglaSatiri: some View {
        Button { esles.acik = true } label: {
            HStack(spacing: 14) {
                Image(systemName: "qrcode.viewfinder")
                    .font(.title3.weight(.semibold))
                    .foregroundStyle(.white)
                    .frame(width: 42, height: 42)
                    .background(T.kirmizi, in: RoundedRectangle(cornerRadius: 11, style: .continuous))
                Text("PC'ye bağla")
                    .font(.headline)
                    .foregroundStyle(T.kirmizi)
                Spacer(minLength: 8)
                Image(systemName: "chevron.right")
                    .font(.footnote.weight(.semibold))
                    .foregroundStyle(T.ikincil)
            }
            .padding(.vertical, 4)
        }
    }

    // Modül satırı: simge + ad, sağda durum ve nokta (açık/canlı kırmızı, değilse soluk).
    private func durumSatiri<I: View>(_ ad: String, durum: String, acik: Bool, @ViewBuilder simge: () -> I) -> some View {
        LabeledContent {
            HStack(spacing: 8) {
                Text(L(durum)).font(F.sayiAlt).foregroundStyle(T.gumus).lineLimit(1)
                Circle().fill(acik ? T.kirmizi : T.ikincil).frame(width: 7, height: 7)
            }
        } label: {
            Label { Text(L(ad)) } icon: { simge() }
        }
        .accessibilityElement(children: .combine)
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

    // Conch uzantısının panoya yazdığı "durum|unix|seviye"; 6 sn'den eskiyse kapalı (Araclar SesKarti ile aynı kural).
    private static func conchOku() -> String {
        guard let s = Kopru.ses.string else { return "kapali" }
        let p = s.split(separator: "|")
        guard p.count >= 2, let t = Double(p[1]), Date().timeIntervalSince1970 - t < 6 else { return "kapali" }
        return String(p[0])
    }

    // Eşleşme var: PC adı (onay bekliyorsa o) + kaldır.
    private var eslesmeSatiri: some View {
        Button(role: .destructive) { kaldirSor = true } label: {
            LabeledContent {
                Text(esles.kayit.map { $0.onay ? $0.ad : L("Onay bekliyor") } ?? "").lineLimit(1)
            } label: {
                Label("Eşleşmeyi kaldır", systemImage: "key.slash")
                    .foregroundStyle(T.kirmizi)
            }
        }
        .disabled(Demo.acik)
    }

    // Bağlı PC: ad + adres; yokken son görülme. Bağlıyken yeşil nokta (kırmızı yalnız hata).
    private var pcSatiri: some View {
        let bagli = depo.taban != nil
        return HStack(spacing: 12) {
            Label {
                VStack(alignment: .leading, spacing: 2) {
                    Text(bagli ? (depo.pcAd ?? "PC") : L("PC yok")).lineLimit(1)
                    if !adres.isEmpty {
                        Text(adres).font(F.kod).foregroundStyle(T.gumus).lineLimit(1)
                    }
                }
            } icon: {
                Image(systemName: "desktopcomputer")
            }
            Spacer(minLength: 8)
            if bagli {
                Circle().fill(T.yesil).frame(width: 7, height: 7)
                    .accessibilityLabel("Bağlı")
            } else {
                Image(systemName: "exclamationmark.circle").foregroundStyle(T.kirmizi)
                    .accessibilityLabel("Bağlı değil")
            }
        }
        .accessibilityElement(children: .combine)
    }

    private var adres: String {
        if let t = depo.taban {
            let h = t.host() ?? t.absoluteString
            return t.port.map { "\(h):\($0)" } ?? h
        }
        if let s = depo.son { return String(localized: "son \(s.formatted(.dateTime.hour().minute()))") }
        return ""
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
                .foregroundStyle(T.gumus)
        }
        .padding(.leading, 12)
    }
}
