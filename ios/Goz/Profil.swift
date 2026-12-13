import SwiftUI
import Charts

// Profil (Göz'ün üçüncü bölümü): yalnız zevk profili. Sayı, bu hafta, özet, örüntüler, kanallar, konular.
// İşler İncelemeler'e, Gönderilenler Bugün'e, Bu ay ve Depolama Ayarlar'a taşındı.
struct ProfilEkrani: View {
    @EnvironmentObject private var depo: Depo
    @Environment(\.accessibilityReduceMotion) private var az
    let aktif: Bool
    @State private var dolu = false

    private var bos: Bool {
        (depo.profil?.toplam ?? 0) == 0 && (depo.profil?.oruntuler ?? []).isEmpty && depo.ozet == nil
            && depo.incelemeler.isEmpty
    }

    var body: some View {
        List {
            Section {
                BuyukBaslik(ad: "Profil")
                    .baslikSatiri()
            }
            if !bos {
                Section { ust }
                if !depo.incelemeler.isEmpty { Section { haftalik } header: { BolumBasligi(metin: "Bu hafta") } }
                if let o = depo.ozet, let m = o.metin, !m.isEmpty {
                    Section { Text(md(m)).fixedSize(horizontal: false, vertical: true) } header: {
                        BolumBasligi(metin: "Haftalık özet", sag: o.tarih)
                    }
                }
                if let orn = depo.profil?.oruntuler, !orn.isEmpty {
                    Section { ForEach(Array(orn.enumerated()), id: \.offset) { i, o in oruntu(o, i) } } header: { BolumBasligi(metin: "Örüntüler") }
                }
                if let k = depo.profil?.kanallar, !k.isEmpty { Section { cubuklar(k) } header: { BolumBasligi(metin: "Kanallar") } }
                let konu = konular
                if !konu.isEmpty { Section { cubuklar(konu) } header: { BolumBasligi(metin: "Konular") } }
            }
        }
        .listStyle(.insetGrouped)
        .zeminli()
        .overlay { if bos { Bos(simge: "chart.bar", ad: "Henüz profil yok") } }
        .refreshable { await depo.yenile() }
        // Bölüm her öne geldiğinde çubuklar yeniden dolar (üç bölüm birlikte yaşar; onAppear tek başına yetmez).
        .onAppear { if aktif { ciz() } }
        .onChange(of: aktif) { _, a in if a { ciz() } }
    }

    private func ciz() {
        if az { dolu = true } else { dolu = false; withAnimation(.easeOut(duration: 0.6).delay(0.1)) { dolu = true } }
    }

    private func md(_ m: String) -> AttributedString {
        (try? AttributedString(markdown: m, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace))) ?? AttributedString(m)
    }

    // Büyük sayı: toplam gönderi + örüntü sayısı.
    private var ust: some View {
        let p = depo.profil
        let orn = p?.oruntuler?.count ?? 0
        return HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text("\(p?.toplam ?? depo.incelemeler.count)")
                .font(F.dev)
                .lineLimit(1)
                .minimumScaleFactor(0.5)
                .foregroundStyle(T.murekkep)
            Text("gönderi").font(F.baslik.weight(.medium)).foregroundStyle(T.gumus)
            Spacer()
            if orn > 0 { FazRozeti(metin: String(localized: "\(orn) örüntü"), tur: .gidiyor) }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .combine)
    }

    // Son 7 gün: günlük inceleme sayısı (incelemelerin tarihinden).
    private var gunler: [(ad: String, sayi: Int, bugun: Bool)] {
        let cal = Calendar.current
        let f = DateFormatter(); f.dateFormat = "yyyy-MM-dd"
        let g = DateFormatter(); g.locale = Locale.current; g.dateFormat = "EEE"
        let say = depo.incelemeler.reduce(into: [String: Int]()) { $0[String(($1.tarih ?? "").prefix(10)), default: 0] += 1 }
        return (0..<7).reversed().compactMap { k in
            guard let d = cal.date(byAdding: .day, value: -k, to: Date()) else { return nil }
            return (ad: g.string(from: d), sayi: say[f.string(from: d)] ?? 0, bugun: k == 0)
        }
    }

    private var haftalik: some View {
        let l = gunler
        return VStack(alignment: .leading, spacing: 8) {
            Text("\(l.reduce(0) { $0 + $1.sayi }) inceleme").font(F.sayiAlt).foregroundStyle(T.gumus)
            Chart(Array(l.enumerated()), id: \.offset) { _, gun in
                BarMark(x: .value("Gün", gun.ad), y: .value("Sayı", dolu ? gun.sayi : 0))
                    .foregroundStyle(gun.bugun ? T.vurgu : T.dolgu)
                    .cornerRadius(4)
            }
            .chartYAxis { AxisMarks(position: .trailing) { _ in
                    AxisGridLine()
                    AxisValueLabel()
                } }
            .frame(height: 140)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(l.map { "\($0.ad) \($0.sayi)" }.joined(separator: ", "))
        }
        .padding(.vertical, 6)
    }

    // Örüntü: ad + 5 parçalı güç.
    private func oruntu(_ o: Orn, _ i: Int) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Text(o.ad).foregroundStyle(o.sayi > 1 ? T.murekkep : T.gumus)
                Spacer()
                Text("\(o.sayi)").font(F.sayiAlt).foregroundStyle(T.gumus)
            }
            HStack(spacing: 3) {
                ForEach(0..<5, id: \.self) { k in
                    Capsule().fill(T.dolgu).frame(height: 6)
                        .overlay {
                            Capsule().fill(T.vurgu)
                                .scaleEffect(x: dolu && k < o.sayi ? 1 : 0, y: 1, anchor: .leading)
                                .animation(az ? nil : .easeOut(duration: 0.4).delay(0.08 * Double(i) + 0.05 * Double(k)), value: dolu)
                        }
                }
            }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(o.ad), \(o.sayi)")
    }

    // Konu dağılımı: etiketlerin sıklığı (en çok 6).
    private var konular: [Orn] {
        let say = depo.incelemeler.flatMap { $0.etiketler ?? [] }.reduce(into: [String: Int]()) { $0[$1, default: 0] += 1 }
        return say.map { Orn(ad: $0.key, sayi: $0.value) }
            .sorted { $0.sayi != $1.sayi ? $0.sayi > $1.sayi : $0.ad < $1.ad }
            .prefix(6).map { $0 }
    }

    private func cubuklar(_ l: [Orn]) -> some View {
        let enCok = max(l.map(\.sayi).max() ?? 0, 1)
        return ForEach(l, id: \.self) { o in
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Text(o.ad).foregroundStyle(T.murekkep).lineLimit(1)
                    Spacer()
                    Text("\(o.sayi)").font(F.sayiAlt).foregroundStyle(T.gumus)
                }
                Capsule().fill(T.dolgu).frame(height: 6)
                    .overlay(alignment: .leading) {
                        GeometryReader { g in
                            Capsule().fill(T.vurgu)
                                .frame(width: g.size.width * CGFloat(o.sayi) / CGFloat(enCok))
                                .scaleEffect(x: dolu ? 1 : 0, y: 1, anchor: .leading)
                                .animation(az ? nil : H.yay, value: dolu)
                        }
                    }
            }
            .padding(.vertical, 4)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("\(o.ad), \(o.sayi)")
        }
    }
}

// Depolama: Göz'ün telefonda sakladığı (Yer.tavan kapsamı) "kullanılan / 100 MB" ve kırılım. Ayarlar'dan itilir;
// Temizle Ayarlar'ın en altında.
enum Depolama {
    static func olc() async -> Yer.Olcum { await Task.detached(priority: .utility) { Yer.olc() }.value }
    // İkili taban (1 MB = 1024*1024 bayt); 1 MB altı KB, boş "0 KB" (ByteCountFormatter "Sıfır KB" yazıyordu).
    static func mb(_ b: Int) -> String {
        let mb = Double(b) / 1_048_576
        if mb >= 1 { return "\(mb.formatted(.number.precision(.fractionLength(0...1)))) MB" }
        return "\((Double(b) / 1024).formatted(.number.precision(.fractionLength(0)))) KB"
    }
    static func oran(_ b: Int) -> String { "\(mb(b)) / \(mb(Yer.tavan))" }
}

struct DepolamaEkrani: View {
    @State private var o: Yer.Olcum?

    var body: some View {
        List {
            if let o {
                Section {
                    VStack(alignment: .leading, spacing: 12) {
                        ViewThatFits(in: .horizontal) {
                            HStack(alignment: .firstTextBaseline, spacing: 6) { buyuk(o); sinir }
                            VStack(alignment: .leading, spacing: 2) { buyuk(o); sinir }
                        }
                        ProgressView(value: min(Double(o.toplam) / Double(Yer.tavan), 1))
                            .tint(T.vurgu)
                    }
                    .padding(.vertical, 6)
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(Depolama.oran(o.toplam))
                }
                Section {
                    satir("İncelemeler", "square.grid.3x3", T.vurgu, o.inceleme)
                    satir("Gönderilenler", "tray.full", T.yesil, o.giden)
                    if o.sira > 0 { satir("Sırada", "clock", T.turuncu, o.sira) }
                } header: {
                    BolumBasligi(metin: "Kırılım")
                }
            }
        }
        .listStyle(.insetGrouped)
        .zeminli()
        .navigationTitle("Depolama")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.hidden, for: .tabBar)
        .task { o = await Depolama.olc() }
    }

    private func buyuk(_ o: Yer.Olcum) -> some View {
        Text(Depolama.mb(o.toplam))
            .font(F.dev)
            .lineLimit(1)
            .minimumScaleFactor(0.5)
            .foregroundStyle(T.murekkep)
    }

    private var sinir: some View {
        Text("/ \(Depolama.mb(Yer.tavan))")
            .font(F.sayiAlt)
            .foregroundStyle(T.gumus)
            .lineLimit(1)
    }

    // .cell: renkli karo + ad + sağda boyut.
    private func satir(_ ad: String, _ simge: String, _ renk: Color, _ b: Int) -> some View {
        ListeSatiri(simge: simge, renk: renk, baslik: ad) { Text(Depolama.mb(b)).font(F.sayi) }
            .listRowInsets(EdgeInsets())
            .accessibilityElement(children: .combine)
    }
}

// İşler: salt okunur, projeye göre; yapılanlar soluk ve üstü çizili.
struct IslerEkrani: View {
    @EnvironmentObject private var depo: Depo
    var body: some View {
        let grup = Dictionary(grouping: depo.isler, by: \.proje)
        let sira = depo.projeler + grup.keys.filter { !depo.projeler.contains($0) }.sorted()
        List {
            ForEach(sira.filter { grup[$0] != nil }, id: \.self) { p in
                Section(p) {
                    ForEach(grup[p] ?? []) { i in
                        let bitti = i.yapildi == true
                        Label {
                            Text(i.metin).strikethrough(bitti).foregroundStyle(bitti ? T.gumus : T.murekkep)
                        } icon: {
                            Image(systemName: bitti ? "checkmark.circle.fill" : "circle").foregroundStyle(bitti ? T.yesil : T.ikincil)
                        }
                        .accessibilityValue(bitti ? L("Yapıldı") : "")
                    }
                }
            }
        }
        .zeminli()
        .navigationTitle("İşler")
    }
}

// Gönderilenler: kare ızgara.
struct GonderilenlerEkrani: View {
    let liste: [Gon]
    var body: some View {
        ScrollView {
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 2), count: 3), spacing: 2) {
                ForEach(liste, id: \.id) { g in
                    NavigationLink(value: DetayId(id: g.id)) {
                        Color.clear.aspectRatio(3 / 4, contentMode: .fit)
                            .overlay { Kare(id: g.id, n: 1) }
                            .clipped()
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(g.ne ?? L("Gönderi"))
                }
            }
        }
        .background { T.zemin.ignoresSafeArea() }
        .navigationTitle("Gönderilenler")
        .navigationBarTitleDisplayMode(.inline)
    }
}

// Liste bölüm başlığı (.sec 20/700): sistem başlığının büyük harfini kapatır, Etiket'i liste içine taşır.
struct BolumBasligi: View {
    let metin: String
    var sag: String? = nil
    var body: some View {
        Etiket(metin: metin, sag: sag)
            .textCase(nil)
            .padding(.top, 10)
            .padding(.leading, -4)
    }
}
