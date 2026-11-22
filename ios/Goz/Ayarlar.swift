import SwiftUI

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

// Her sekmenin sağ üstündeki aynı dişli.
struct AyarlarDugmesi: ToolbarContent {
    var body: some ToolbarContent {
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

struct AyarlarEkrani: View {
    @EnvironmentObject private var depo: Depo
    @EnvironmentObject private var model: Model
    @EnvironmentObject private var esles: EslesDurumu
    @State private var o: Yer.Olcum?
    @State private var sor = false
    @State private var kaldirSor = false
    @State private var temizlendi = 0

    var body: some View {
        List {
            Section("PC ve eşleşme") {
                pcSatiri
                eslesmeSatiri
                Toggle(isOn: $model.tasarruf) {
                    Label("Veri tasarrufu", systemImage: "leaf")
                }
            }
            Section("Bağlantı") {
                NavigationLink(value: Yol.tani) {
                    LabeledContent {
                        Text(depo.taban != nil ? "Bağlı" : "PC yok")
                    } label: {
                        Label("Bağlantı tanısı", systemImage: "stethoscope")
                    }
                }
            }
            Section("Depolama") {
                NavigationLink(value: Yol.depolama) {
                    LabeledContent {
                        Text(o.map { Depolama.oran($0.toplam) } ?? "").font(F.sayiAlt)
                    } label: {
                        Label("Telefonda", systemImage: "internaldrive")
                    }
                }
            }
            Section("Bu ay") {
                LabeledContent {
                    Text(maliyet).font(F.sayiAlt)
                } label: {
                    Label("Maliyet", systemImage: "dollarsign.circle")
                }
                LabeledContent {
                    Text("\(buAyInceleme)").font(F.sayiAlt)
                } label: {
                    Label("İnceleme", systemImage: "chart.bar")
                }
            }
            Section("Hakkında") {
                LabeledContent {
                    Text(surum).font(F.sayiAlt)
                } label: {
                    Label("Sürüm", systemImage: "info.circle")
                }
            }
            Section {
                Button(role: .destructive) { sor = true } label: {
                    Text("Temizle")
                        .foregroundStyle(T.kirmizi)
                        .frame(maxWidth: .infinity)
                }
                .disabled((o?.inceleme ?? 0) + (o?.giden ?? 0) == 0)
            }
        }
        .listStyle(.insetGrouped)
        .zeminli()
        .navigationTitle("Ayarlar")
        .navigationBarTitleDisplayMode(.large)
        .toolbar(.hidden, for: .tabBar)
        .task(id: temizlendi) { o = await Depolama.olc() }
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

    // Eşleşme: yoksa QR, varsa PC adı + kaldır.
    @ViewBuilder private var eslesmeSatiri: some View {
        if let e = esles.kayit {
            Button(role: .destructive) { kaldirSor = true } label: {
                LabeledContent {
                    Text(e.onay ? e.ad : "Onay bekliyor").lineLimit(1)
                } label: {
                    Label("Eşleşmeyi kaldır", systemImage: "key.slash")
                        .foregroundStyle(T.kirmizi)
                }
            }
            .disabled(Demo.acik)
        } else {
            Button { esles.acik = true } label: {
                Label("Eşleştir", systemImage: "qrcode.viewfinder")
            }
        }
    }

    // Bağlı PC: ad + adres; yokken son görülme. Canlı bağlantı tek kırmızı nokta.
    private var pcSatiri: some View {
        let bagli = depo.taban != nil
        return HStack(spacing: 12) {
            Label {
                VStack(alignment: .leading, spacing: 2) {
                    Text(bagli ? (depo.pcAd ?? "PC") : "PC yok").lineLimit(1)
                    if !adres.isEmpty {
                        Text(adres).font(F.kod).foregroundStyle(T.gumus).lineLimit(1)
                    }
                }
            } icon: {
                Image(systemName: "desktopcomputer")
            }
            Spacer(minLength: 8)
            if bagli {
                Circle().fill(T.kirmizi).frame(width: 7, height: 7)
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
        if let s = depo.son { return "son \(s.formatted(.dateTime.hour().minute()))" }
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
