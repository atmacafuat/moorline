import SwiftUI

// İncelemeler (Göz'ün ikinci bölümü): ne öğrendim. Süzgeç çipleri, açık işler, öne çıkan 3, günlere bölünmüş kare ızgara.
// Nadir eylemler karenin bağlam menüsünde. Gezinme yığını GozEkrani'nda; ızgaradan detay yakınlaşarak açılır.
struct IncelemelerEkrani: View {
    @EnvironmentObject private var depo: Depo
    let ns: Namespace.ID
    @ObservedObject var bulucu: Bulucu
    @State private var araniyor = false
    @State private var deniyor = false
    @State private var etiket: String?
    @State private var kayitli = false
    @State private var kesif = Demo.acik && Demo.ekran == "kesif"
    @State private var silinecek: Inc?
    @AppStorage(Koleksiyon.anahtar) private var kol = ""
    @ScaledMetric(relativeTo: .body) private var isEn: CGFloat = 240

    // En sık kullanılan etiket önde (sayısıyla).
    private var etiketler: [(String, Int)] {
        let say = depo.incelemeler.flatMap { $0.etiketler ?? [] }.reduce(into: [String: Int]()) { $0[$1, default: 0] += 1 }
        return say.sorted { $0.value != $1.value ? $0.value > $1.value : $0.key < $1.key }.map { ($0.key, $0.value) }
    }
    private var suzgecli: Bool { etiket != nil || kayitli }
    private var acikIsler: [Is] { depo.isler.filter { $0.yapildi != true } }

    private var liste: [Inc] {
        let k = Koleksiyon.kume(kol)
        return depo.incelemeler.filter { i in
            (!kayitli || k.contains(i.id)) && (etiket == nil || i.etiketler?.contains(etiket!) == true)
        }
    }

    // Sıra korunur; ardışık aynı gün başlığı altında toplanır.
    private var gunler: [(String, [Inc])] {
        liste.reduce(into: [(String, [Inc])]()) { r, i in
            let g = i.gunBasligi
            if let s = r.indices.last, r[s].0 == g { r[s].1.append(i) } else { r.append((g, [i])) }
        }
    }

    private var altSatir: String {
        let n = depo.incelemeler.count
        let y = depo.incelemeler.filter { $0.yeni == true }.count
        return y > 0 ? String(localized: "\(n) inceleme · \(y) yeni") : String(localized: "\(n) inceleme")
    }

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                BuyukBaslik(ad: "İncelemeler", alt: altSatir)
                    .padding(.horizontal, 20).padding(.bottom, 12)
                if depo.taban == nil {
                    UyariBlogu(baslik: "PC yok", alt: depo.son.map { String(localized: "son \($0.formatted(.dateTime.hour().minute()))") },
                               araniyor: araniyor) { ara() }
                        .padding(.horizontal, 16).padding(.bottom, 14)
                }
                if !depo.incelemeler.isEmpty {
                    aramaAlani.padding(.horizontal, 16).padding(.bottom, 12)
                    suzgec.padding(.bottom, 20)
                }
                if !suzgecli { ust }
                ForEach(gunler, id: \.0) { gun, ogeler in
                    Etiket(metin: gun)
                        .padding(.horizontal, 20).padding(.top, 6).padding(.bottom, 10)
                    izgara(ogeler).padding(.bottom, 20)
                }
            }
            .padding(.top, 8)
        }
        .background { T.zemin.ignoresSafeArea() }
        .overlay {
            if liste.isEmpty {
                // PC yokken üstte uyarı bloğu var; boş durum onu örtmesin.
                if suzgecli { Bos(simge: "line.3.horizontal.decrease", ad: "Eşleşme yok") } else if depo.taban != nil { Bos(simge: "square.grid.3x3", ad: "Henüz inceleme yok") }
            }
        }
        .refreshable { await depo.yenile() }
        .fullScreenCover(isPresented: $kesif) { KesifEkrani() }
        .confirmationDialog("İnceleme silinsin mi?", isPresented: Binding(get: { silinecek != nil }, set: { if !$0 { silinecek = nil } }),
                            titleVisibility: .visible, presenting: silinecek) { i in
            Button("Sil", role: .destructive) { Task { _ = await depo.incelemeEylem(i.id, "sil") } }
        } message: { _ in
            Text("PC'den de silinir.")
        }
    }

    // Tekrar ara: Bonjour'u yeniden başlatır; blok en çok 4 sn "Aranıyor" der.
    private func ara() {
        guard !araniyor else { return }
        araniyor = true
        bulucu.yeniden()
        Task {
            _ = await bulucu.bekle(4)
            araniyor = false
        }
    }

    // Arama alanı (.srch): dokununca arama ekranı itilir (alanın kendisi yazılmaz).
    private var aramaAlani: some View {
        NavigationLink(value: Yol.ara) {
            HStack(spacing: 8) {
                Image(systemName: "magnifyingglass").accessibilityHidden(true)
                Text("Ara")
                Spacer(minLength: 0)
            }
            .font(F.govde)
            .foregroundStyle(T.gumus)
            .padding(.horizontal, 12)
            .frame(minHeight: 44)
            .background(T.dolgu2, in: RoundedRectangle(cornerRadius: 12, style: .continuous))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }

    // Süzgeç: Keşfet, Tümü, Kayıtlı ve etiketler; seçili çip dolu.
    private var suzgec: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 8) {
                Cip(ad: "Keşfet", simge: "rectangle.stack", secili: false) { kesif = true }
                Cip(ad: "Tümü", sayi: depo.incelemeler.count, secili: !suzgecli) {
                    etiket = nil
                    kayitli = false
                }
                if !kol.isEmpty {
                    Cip(ad: "Kayıtlı", simge: "bookmark", secili: kayitli) { kayitli.toggle() }
                }
                ForEach(etiketler, id: \.0) { e, n in
                    Cip(ad: e, sayi: n, secili: etiket == e) { etiket = etiket == e ? nil : e }
                }
            }
        }
        .contentMargins(.horizontal, 16, for: .scrollContent)
        .animation(H.yay, value: etiket)
        .animation(H.yay, value: kayitli)
        .sensoryFeedback(.selection, trigger: etiket)
    }

    // Süzgeçsizken: açık işler, öne çıkan, indirilemeyenler.
    @ViewBuilder private var ust: some View {
        islerSeridi
        let uc = depo.enYarar
        if !uc.isEmpty { OneCikan(liste: uc).padding(.bottom, 20) }
        if !depo.hatalar.isEmpty { hataKarti.padding(.horizontal, 16).padding(.bottom, 20) }
    }

    // İndirilemeyenler (.fail): turuncu simge + başlık + ilk hata; satır listeyi açar, "Tekrar dene" hepsini sıraya koyar.
    private var hataKarti: some View {
        let ilk = depo.hatalar.first
        let alt: String = [ilk?.alan, ilk?.sebep].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " · ")
        return HStack(spacing: 12) {
            NavigationLink { HataListesi() } label: {
                HStack(spacing: 12) {
                    Image(systemName: "exclamationmark.circle.fill")
                        .font(.title3).foregroundStyle(T.turuncu)
                        .accessibilityHidden(true)
                    VStack(alignment: .leading, spacing: 2) {
                        HStack(spacing: 6) {
                            Text("İndirilemedi").font(F.levha).foregroundStyle(T.murekkep)
                            Text("\(depo.hatalar.count)").font(F.sayiAlt).foregroundStyle(T.gumus)
                        }
                        if !alt.isEmpty { Text(alt).font(F.dip).foregroundStyle(T.gumus).lineLimit(1) }
                    }
                    Spacer(minLength: 0)
                }
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityElement(children: .combine)
            if depo.taban != nil {
                Button {
                    deniyor = true
                    Task {
                        for h in depo.hatalar { _ = await depo.hataEylem(h.id, "tekrar") }
                        deniyor = false
                    }
                } label: {
                    if deniyor { ProgressView() } else { Text("Tekrar dene") }
                }
                .buttonStyle(.hapIkincil)
                .disabled(deniyor)
            }
        }
        .padding(.vertical, 14).padding(.horizontal, 16)
        .kagit(22)
    }

    // Açık işler (eskiden Profil'de): yatay kartlar; başlık tam listeyi açar. Salt okunur.
    @ViewBuilder private var islerSeridi: some View {
        let l = acikIsler
        if !l.isEmpty {
            VStack(alignment: .leading, spacing: 8) {
                NavigationLink { IslerEkrani() } label: {
                    HStack(spacing: 6) {
                        Text("İşler").font(F.bolum)
                        Text("\(l.count)").font(F.kod).foregroundStyle(T.gumus)
                        Image(systemName: "chevron.right").font(.footnote.weight(.semibold)).foregroundStyle(T.ikincil)
                    }
                    .foregroundStyle(T.murekkep)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .padding(.horizontal, 16)
                .accessibilityAddTraits(.isHeader)
                ScrollView(.horizontal, showsIndicators: false) {
                    LazyHStack(spacing: 10) {
                        ForEach(l) { isKarti($0) }
                    }
                    .scrollTargetLayout()
                }
                .contentMargins(.horizontal, 16, for: .scrollContent)
                .scrollTargetBehavior(.viewAligned)
            }
            .padding(.bottom, 20)
        }
    }

    @ViewBuilder private func isKarti(_ i: Is) -> some View {
        if let id = i.inceleme, depo.bul(id) != nil {
            NavigationLink(value: DetayId(id: id)) { isGovde(i) }
                .buttonStyle(Bas(olcek: 0.97))
        } else {
            isGovde(i)
        }
    }

    private func isGovde(_ i: Is) -> some View {
        HStack(spacing: 11) {
            if let id = i.inceleme {
                Kare(id: id, n: 1)
                    .frame(width: 44, height: 44)
                    .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(i.proje).font(F.minik).textCase(.uppercase).foregroundStyle(T.gumus).lineLimit(1)
                Text(i.metin).font(F.alt.weight(.medium)).foregroundStyle(T.murekkep)
                    .lineLimit(2).multilineTextAlignment(.leading)
            }
            Spacer(minLength: 0)
        }
        .padding(12)
        .frame(width: isEn, alignment: .leading)
        .frame(minHeight: 68)
        .kagit(18)
        .accessibilityElement(children: .combine)
    }

    private func izgara(_ ogeler: [Inc]) -> some View {
        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 2), count: 3), spacing: 2) {
            ForEach(ogeler) { i in
                NavigationLink(value: DetayZoom(id: i.id)) {
                    Karo(inc: i, kayitli: Koleksiyon.kume(kol).contains(i.id))
                        .matchedTransitionSource(id: i.id, in: ns)
                }
                .buttonStyle(.plain)
                .banyo(i.yeni == true)
                .contextMenu { menu(i) } preview: { Onizleme(inc: i) }
            }
        }
    }

    // Bağlam menüsü: kaydet, geri bildirim, paylaş/aç, PC yönetimi.
    @ViewBuilder private func menu(_ i: Inc) -> some View {
        let kayitli = Koleksiyon.kume(kol).contains(i.id)
        Button { kol = Koleksiyon.degistir(kol, i.id) } label: {
            Label(kayitli ? "Kayıttan çıkar" : "Kaydet", systemImage: kayitli ? "bookmark.slash" : "bookmark")
        }
        if depo.taban != nil {
            ForEach(Geri.hepsi, id: \.tur) { g in
                Button { Task { await depo.geriVer(i.id, i.geri == g.tur ? "" : g.tur) } } label: {
                    Label(L(g.ad), systemImage: i.geri == g.tur ? g.simge + ".fill" : g.simge)
                }
            }
        }
        if let u = i.url.flatMap({ URL(string: $0) }) {
            Divider()
            ShareLink(item: u) { Label("Paylaş", systemImage: "square.and.arrow.up") }
            Link(destination: u) { Label("Aç", systemImage: "safari") }
        }
        if depo.taban != nil {
            Divider()
            if i.hafif == true {
                Button { Task { _ = await depo.incelemeEylem(i.id, "tam") } } label: { Label("Tam incele", systemImage: "arrow.down.circle") }
            }
            Button { Task { _ = await depo.incelemeEylem(i.id, "yeniden") } } label: { Label("Yeniden incele", systemImage: "arrow.clockwise") }
            Button { Task { _ = await depo.incelemeEylem(i.id, "gizle") } } label: { Label("Gizle", systemImage: "eye.slash") }
            Button(role: .destructive) { silinecek = i } label: { Label("Sil", systemImage: "trash") }
        }
    }
}

// Süzgeç çipi: seçiliyken vurgu mavi, değilse yüzey.
private struct Cip: View {
    let ad: String
    var simge: String? = nil
    var sayi: Int? = nil
    let secili: Bool
    let bas: () -> Void

    var body: some View {
        Button(action: bas) {
            HStack(spacing: 5) {
                if let simge { Image(systemName: simge) }
                Text(L(ad)).lineLimit(1)
                if let sayi { Text("\(sayi)").font(F.minik.monospacedDigit()).opacity(0.7) }
            }
            .font(F.dip.weight(.semibold))
            .foregroundStyle(secili ? Color.white : T.murekkep)
            .padding(.horizontal, 12)
            .frame(minHeight: 34)
            .background(secili ? T.vurgu : T.yuzey, in: Capsule())
            .padding(.vertical, 5)   // görünür 34, dokunma 44
            .contentShape(Rectangle())
        }
        .buttonStyle(Bas())
        .accessibilityAddTraits(secili ? .isSelected : [])
    }
}

// Geri bildirim türleri (Detay araç çubuğu ve bağlam menüsü).
enum Geri {
    struct Tur { let tur: String; let simge: String; let ad: String }
    static let hepsi = [Tur(tur: "ilham", simge: "lightbulb", ad: "İlham verdi"),
                        Tur(tur: "yarar", simge: "checkmark.seal", ad: "İşe yarar"),
                        Tur(tur: "yanlis", simge: "xmark.circle", ad: "Yanlış anlamış")]
}

// Izgara karesi: yalnız görüntü; köşede küçük işaretler (yeni, tür, geri bildirim, kayıt).
struct Karo: View {
    let inc: Inc
    var kayitli = false

    private var turSimge: String? {
        switch inc.rozet { case "Makale": "doc.text"; case "Repo": "chevron.left.forwardslash.chevron.right"; case "uzun": "clock"; default: nil }
    }

    var body: some View {
        Color.clear
            .aspectRatio(3 / 4, contentMode: .fit)
            .overlay { Kare(id: inc.id, n: 1) }
            .clipped()
            .overlay(alignment: .bottomLeading) {
                HStack(spacing: 5) {
                    if let s = turSimge { Image(systemName: s) }
                    if let g = inc.geriSimge { Image(systemName: g) }
                    if kayitli { Image(systemName: "bookmark.fill") }
                }
                .font(.caption2.weight(.semibold))
                .foregroundStyle(.white)
                .shadow(color: .black.opacity(0.5), radius: 2)
                .padding(6)
            }
            .overlay(alignment: .topTrailing) {
                if inc.yeni == true {
                    Circle().fill(T.vurgu).frame(width: 10, height: 10)
                        .overlay(Circle().stroke(.white, lineWidth: 1.5))
                        .padding(7)
                }
            }
            .contentShape(Rectangle())
            .accessibilityElement(children: .ignore)
            .accessibilityLabel([inc.yeni == true ? L("Yeni") : nil, inc.baslikMetni, inc.ad].compactMap { $0 }.joined(separator: ", "))
            .accessibilityAddTraits(.isButton)
    }
}

// Bağlam menüsü önizlemesi: kare + başlık.
private struct Onizleme: View {
    let inc: Inc
    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Kare(id: inc.id, n: 1).frame(width: 300, height: 300).clipped()
            VStack(alignment: .leading, spacing: 4) {
                Text(inc.baslikMetni).font(F.levha).lineLimit(2)
                Text([inc.ad, inc.saat].joined(separator: " · ")).font(F.alt).foregroundStyle(T.gumus)
                if let s = inc.altSatir { Text(s).font(F.alt).lineLimit(3).padding(.top, 2) }
            }
            .padding(14)
        }
        .frame(width: 300)
    }
}

// Öne çıkan: en işe yarar 3, yatay sayfalı geniş kartlar.
private struct OneCikan: View {
    let liste: [Inc]
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Etiket(metin: "Öne çıkan")
                .padding(.horizontal, 20).padding(.bottom, 2)
            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(alignment: .top, spacing: 10) {
                    ForEach(liste) { i in
                        NavigationLink(value: DetayId(id: i.id)) { kart(i) }
                            .buttonStyle(Bas(olcek: 0.98))
                            .containerRelativeFrame(.horizontal) { w, _ in w - 48 }
                            .banyo(i.yeni == true)
                    }
                }
                .scrollTargetLayout()
            }
            .contentMargins(.horizontal, 16, for: .scrollContent)
            .scrollTargetBehavior(.viewAligned)
        }
    }

    // Göz kartı (.pcard + .pcover): kapak, tür çipi + kanal, büyük başlık, işe yarar satırı.
    private func kart(_ i: Inc) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Color.clear
                .frame(height: 190)
                .overlay { Kare(id: i.id, n: 1) }
                .clipped()
            VStack(alignment: .leading, spacing: 6) {
                HStack(spacing: 8) {
                    if let t = i.rozet ?? i.tur, !t.isEmpty { FazRozeti(metin: t) }
                    Text(i.ad).font(F.dip).foregroundStyle(T.gumus).lineLimit(1)
                }
                Text(i.baslikMetni).font(F.baslik).foregroundStyle(T.murekkep)
                    .lineLimit(2, reservesSpace: true).multilineTextAlignment(.leading)
                if let s = i.altSatir {
                    Text(s).font(F.alt).foregroundStyle(T.gumus).lineLimit(2).multilineTextAlignment(.leading)
                }
            }
            .padding(18)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .kagit(22)
        .clipShape(RoundedRectangle(cornerRadius: 22, style: .continuous))
        .accessibilityElement(children: .combine)
    }
}

// İndirilemeyenler: kaydırınca yeniden dene / onaylı sil.
struct HataListesi: View {
    @EnvironmentObject private var depo: Depo
    @State private var silinecek: Hata?

    var body: some View {
        List {
            ForEach(depo.hatalar) { h in
                VStack(alignment: .leading, spacing: 3) {
                    Text(h.alan.isEmpty ? L("Bağlantı") : h.alan).font(F.govde).foregroundStyle(T.murekkep)
                    if let s = h.sebep, !s.isEmpty { Text(s).font(F.alt).foregroundStyle(T.gumus) }
                    if let e = h.eylem, !e.isEmpty { Text(e).font(F.dip).foregroundStyle(T.gumus) }
                }
                .padding(.vertical, 2)
                .swipeActions {
                    Button(role: .destructive) { silinecek = h } label: { Label("Sil", systemImage: "trash") }
                }
                .swipeActions(edge: .leading) {
                    Button { Task { _ = await depo.hataEylem(h.id, "tekrar") } } label: { Label("Yeniden dene", systemImage: "arrow.clockwise") }
                        .tint(T.vurgu)
                }
                .contextMenu {
                    Button { Task { _ = await depo.hataEylem(h.id, "tekrar") } } label: { Label("Yeniden dene", systemImage: "arrow.clockwise") }
                    Button(role: .destructive) { silinecek = h } label: { Label("Sil", systemImage: "trash") }
                }
            }
        }
        .zeminli()
        .overlay { if depo.hatalar.isEmpty { Bos(simge: "checkmark.circle", ad: "Hata yok") } }
        .navigationTitle("İndirilemedi")
        .navigationBarTitleDisplayMode(.inline)
        .confirmationDialog("Hata silinsin mi?", isPresented: Binding(get: { silinecek != nil }, set: { if !$0 { silinecek = nil } }),
                            titleVisibility: .visible, presenting: silinecek) { h in
            Button("Sil", role: .destructive) { Task { _ = await depo.hataEylem(h.id, "sil") } }
        }
    }
}

// Arama sekmesi (iOS 26 arama rolü): boşken konular öneri listesi, yazınca sonuç ızgarası.
// Arama Göz'ün içeriğini arar: Göz sekmesinin büyütecinden itilir (yigin: false). Sekme çubuğundaki yer Aktarım'ın.
struct AramaEkrani: View {
    var yigin = true
    @EnvironmentObject private var depo: Depo
    @State private var ara = Demo.acik ? (Demo.arg("ara") ?? "") : ""

    private var q: String { ara.trimmingCharacters(in: .whitespaces) }
    private var sonuc: [Inc] { depo.incelemeler.filter { $0.samanlik.localizedCaseInsensitiveContains(q) || ($0.etiketler ?? []).contains { $0.localizedCaseInsensitiveContains(q) } } }
    private var konular: [(String, Int)] {
        let say = depo.incelemeler.flatMap { $0.etiketler ?? [] }.reduce(into: [String: Int]()) { $0[$1, default: 0] += 1 }
        return say.sorted { $0.value != $1.value ? $0.value > $1.value : $0.key < $1.key }.map { ($0.key, $0.value) }
    }

    var body: some View {
        if yigin {
            NavigationStack {
                icerik
                    .navigationDestination(for: DetayId.self) { Detay(id: $0.id) }
                    .toolbar { AyarlarDugmesi() }
                    .ayarlarYolu()
            }
            .searchable(text: $ara, prompt: "Başlık, kanal, not")
        } else {
            icerik
                .searchable(text: $ara, placement: .navigationBarDrawer(displayMode: .always), prompt: "Başlık, kanal, not")
        }
    }

    private var icerik: some View {
            Group {
                if q.isEmpty {
                    List {
                        if !konular.isEmpty {
                            Section("Konular") {
                                ForEach(konular, id: \.0) { k, n in
                                    Button { ara = k } label: {
                                        LabeledContent { Text("\(n)").font(F.sayi) } label: {
                                            Label(k, systemImage: "number").foregroundStyle(T.murekkep)
                                        }
                                    }
                                }
                            }
                        }
                    }
                    .zeminli()
                    .overlay { if konular.isEmpty { Bos(simge: "magnifyingglass", ad: "Ara") } }
                } else {
                    ScrollView {
                        LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 2), count: 3), spacing: 2) {
                            ForEach(sonuc) { i in
                                NavigationLink(value: DetayId(id: i.id)) { Karo(inc: i) }.buttonStyle(.plain)
                            }
                        }
                    }
                    .background { T.zemin.ignoresSafeArea() }
                    .overlay { if sonuc.isEmpty { ContentUnavailableView.search(text: q) } }
                }
            }
            .navigationTitle("Ara")
    }
}
