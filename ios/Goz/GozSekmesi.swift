import SwiftUI

// Göz sekmesi: Bugün / İncelemeler / Profil tek gezinme yığınında. Üstte bölüm seçici; bölümler yatay yayla kayar,
// üçü de canlı kalır (kaydırma yeri ve süzgeç korunur). Detay, Ayarlar ve fotoğraf bu yığına itilir.
struct GozEkrani: View {
    @ObservedObject var model: Model
    @ObservedObject var bulucu: Bulucu
    @Binding var bolum: Int
    @State private var yol: NavigationPath = GozEkrani.demoYol()
    @State private var genislik: CGFloat = 0
    @Namespace private var ns
    @Environment(\.accessibilityReduceMotion) private var az
    @Environment(\.dynamicTypeSize) private var yazi

    static let adlar = ["Bugün", "İncelemeler", "Profil"]
    private static let simgeler = ["tray.full", "square.grid.3x3", "chart.bar"]

    // Ekran görüntüsü kapısı: -ekran detay | ayarlar | depolama | tani
    static func demoYol() -> NavigationPath {
        var p = NavigationPath()
        guard Demo.acik else { return p }
        switch Demo.ekran {
        case "detay":
            p.append(DetayId(id: "i0"))
        case "ayarlar":
            p.append(Yol.ayarlar)
        case "depolama":
            p.append(Yol.ayarlar)
            p.append(Yol.depolama)
        case "ara":
            p.append(Yol.ara)
        case "tani":
            p.append(Yol.ayarlar)
            p.append(Yol.tani)
        default:
            break
        }
        return p
    }

    var body: some View {
        NavigationStack(path: $yol) {
            bolumler
                .navigationTitle(L(Self.adlar[bolum]))
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    // İncelemeler kendi arama alanını taşır (.srch); diğer bölümlerde büyüteç.
                    if bolum != 1 {
                        ToolbarItem(placement: .topBarLeading) {
                            NavigationLink(value: Yol.ara) { Image(systemName: "magnifyingglass") }
                                .accessibilityLabel("Ara")
                        }
                    }
                    ToolbarItem(placement: .principal) { secici }
                    AyarlarDugmesi()
                }
                .navigationDestination(for: DetayId.self) { d in
                    Detay(id: d.id)
                }
                .navigationDestination(for: DetayZoom.self) { d in
                    Detay(id: d.id).navigationTransition(.zoom(sourceID: d.id, in: ns))
                }
                .navigationDestination(for: FotoAc.self) { f in
                    FotoEkrani(ad: f.ad)
                }
                .ayarlarYolu()
        }
        .sensoryFeedback(.selection, trigger: bolum)
    }

    private var bolumler: some View {
        ZStack {
            yerlesik(0) { BugunEkrani(model: model, bulucu: bulucu) }
            yerlesik(1) { IncelemelerEkrani(ns: ns, bulucu: bulucu) }
            yerlesik(2) { ProfilEkrani(aktif: bolum == 2) }
        }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { genislik = $0 }
        .animation(az ? .easeInOut(duration: 0.2) : .spring(duration: 0.3, bounce: 0.12), value: bolum)
    }

    // Seçili bölüm ortada; diğerleri yanlarda bekler (Hareketi Azalt'ta yalnız solma).
    private func yerlesik<V: View>(_ i: Int, @ViewBuilder _ icerik: () -> V) -> some View {
        let fark = CGFloat(i - bolum)
        let secili = i == bolum
        return icerik()
            .offset(x: az ? 0 : fark * genislik)
            .opacity(secili ? 1 : 0)
            .allowsHitTesting(secili)
            .accessibilityHidden(!secili)
    }

    // Büyük yazıda adlar simgeye döner (bölmeler kırılmasın).
    private var secici: some View {
        Picker("Bölüm", selection: $bolum) {
            ForEach(0..<3, id: \.self) { i in
                bolumEtiketi(i).tag(i)
            }
        }
        .pickerStyle(.segmented)
        .frame(maxWidth: 300)
    }

    @ViewBuilder private func bolumEtiketi(_ i: Int) -> some View {
        if yazi.isAccessibilitySize {
            Image(systemName: Self.simgeler[i]).accessibilityLabel(L(Self.adlar[i]))
        } else {
            Text(L(Self.adlar[i])).lineLimit(1).minimumScaleFactor(0.7)
        }
    }
}

// İnceleme ızgarasından açılan detay: kareden yakınlaşarak açılır.
struct DetayZoom: Hashable { let id: String }

// Bölümün büyük başlığı (.lt 34/700 + .lsub 15): içerikle kayar; gezinme çubuğunda bölüm seçici durur.
struct BuyukBaslik: View {
    let ad: String
    var alt: String? = nil
    var canli = false

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(L(ad))
                .font(F.buyuk)
                .foregroundStyle(T.murekkep)
                .lineLimit(1).minimumScaleFactor(0.6)
                .accessibilityAddTraits(.isHeader)
            if let alt, !alt.isEmpty {
                HStack(spacing: 7) {
                    if canli { DurumNoktasi(renk: T.yesil) }
                    Text(alt)
                        .font(F.sayiAlt)
                        .foregroundStyle(T.gumus)
                        .lineLimit(1)
                }
                .accessibilityElement(children: .combine)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.top, 14)
    }
}

extension View {
    // Liste içinde başlık satırı: zeminsiz, çizgisiz.
    func baslikSatiri() -> some View {
        listRowBackground(Color.clear)
            .listRowInsets(EdgeInsets(top: 0, leading: 4, bottom: 4, trailing: 4))
            .listRowSeparator(.hidden)
    }
}
