import SwiftUI

// MARK: Kısayol ızgarası (Stream Deck benzeri)

// 3×4 sayfalı ızgara. Dokun = kısa eylem; basılı tut = uzun eylem (yoksa ve düzenleme izni varsa düzenle).
// Kalem düğmesi düzenleme kipini açar: o kipte her dokunuş düzenler, sonda boş bir sayfa belirir.
struct DeckIzgara: View {
    @ObservedObject var k: Kumanda
    let deck: Deck
    let duzen: Bool   // "deck_duzen" izni
    @State private var sayfa = 0
    @State private var duzenKipi = false
    @State private var secili: DeckYer?
    @State private var vurus = 0
    @State private var uzunVurus = 0
    @Environment(\.accessibilityReduceMotion) private var az

    struct DeckYer: Identifiable {
        let sayfa: Int
        let konum: Int
        var id: Int { sayfa * 100 + konum }
    }

    static let boy: CGFloat = 80
    static let aralik: CGFloat = 10
    private var sayfaSayisi: Int { deck.sayfalar.count + (duzenKipi && deck.sayfalar.count < 20 ? 1 : 0) }

    var body: some View {
        let yukseklik: CGFloat = Self.boy * 4 + Self.aralik * 3
        VStack(spacing: 8) {
            HStack {
                Etiket(metin: "Kısayollar")
                if duzen { kalem }
            }
            .padding(.top, 10)
            TabView(selection: $sayfa) {
                ForEach(0..<sayfaSayisi, id: \.self) { s in
                    izgara(s).tag(s)
                }
            }
            .tabViewStyle(.page(indexDisplayMode: .never))
            .frame(height: yukseklik)
            if sayfaSayisi > 1 { noktalar }
        }
        .onChange(of: sayfaSayisi) { _, n in
            if sayfa >= n { sayfa = max(n - 1, 0) }
        }
        .onChange(of: duzen) { _, d in
            if !d { duzenKipi = false }   // izin kapanınca kalem gizlenir; kip açık kalırsa dokunuşlar kilitlenir
        }
        .sensoryFeedback(.impact(weight: .light), trigger: vurus)
        .sensoryFeedback(.impact(weight: .medium), trigger: uzunVurus)
        .sheet(item: $secili) { y in
            DeckDuzen(tus: tus(y.sayfa, y.konum), uygulamalar: deck.uygulamalar, sayfaSayisi: max(deck.sayfalar.count, y.sayfa + 1)) { yeni in
                Task { _ = await k.deckYaz(y.sayfa, y.konum, yeni) }
            }
        }
    }

    private var kalem: some View {
        Button {
            vurus += 1
            withAnimation(az ? nil : .snappy) { duzenKipi.toggle() }
        } label: {
            Image(systemName: duzenKipi ? "checkmark" : "pencil")
                .font(.system(size: 16, weight: .semibold))
                .foregroundStyle(duzenKipi ? Color.white : T.vurguYazi)
                .frame(width: 44, height: 44)
                .background(duzenKipi ? T.vurgu : T.dolgu, in: Circle())
                .contentShape(Circle())
        }
        .buttonStyle(Bas(olcek: 0.9))
        .accessibilityLabel(duzenKipi ? L("Bitti") : L("Düzenle"))
    }

    private var noktalar: some View {
        HStack(spacing: 6) {
            ForEach(0..<sayfaSayisi, id: \.self) { s in
                Circle()
                    .fill(s == sayfa ? T.murekkep : T.dolgu)
                    .frame(width: 6, height: 6)
            }
        }
        .frame(maxWidth: .infinity)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(L("Sayfa"))
        .accessibilityValue("\(sayfa + 1) / \(sayfaSayisi)")
        .accessibilityAdjustableAction { yon in
            switch yon {
            case .increment: sayfa = min(sayfa + 1, sayfaSayisi - 1)
            case .decrement: sayfa = max(sayfa - 1, 0)
            @unknown default: break
            }
        }
    }

    private func tus(_ s: Int, _ i: Int) -> DeckTus? {
        guard s < deck.sayfalar.count, i < deck.sayfalar[s].tuslar.count else { return nil }
        return deck.sayfalar[s].tuslar[i]
    }

    private func izgara(_ s: Int) -> some View {
        let sutun: [GridItem] = Array(repeating: GridItem(.flexible(), spacing: Self.aralik), count: 3)
        return LazyVGrid(columns: sutun, spacing: Self.aralik) {
            ForEach(0..<12, id: \.self) { i in
                hucre(s, i, tus(s, i))
            }
        }
        .padding(.horizontal, 1)
    }

    @ViewBuilder private func hucre(_ s: Int, _ i: Int, _ t: DeckTus?) -> some View {
        let mesgul: Bool = k.calisan.contains("deck:\(s):\(i)")
        let sekil = RoundedRectangle(cornerRadius: 20, style: .continuous)
        if let t {
            DeckHucre(t: t, mesgul: mesgul, duzenKipi: duzenKipi)
                .contentShape(sekil)
                .onTapGesture { dokun(s, i, t) }
                .onLongPressGesture(minimumDuration: 0.45) { uzunBas(s, i, t) }
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(t.ad)
                .accessibilityValue(mesgul ? L("Çalışıyor") : "")
                .accessibilityAddTraits(.isButton)
                .accessibilityAction { dokun(s, i, t) }
                .accessibilityActions {
                    if let u = t.uzun { Button(L("Uzun bas")) { calistir(s, i, t, u, uzun: true) } }
                    if duzen { Button(L("Düzenle")) { secili = DeckYer(sayfa: s, konum: i) } }
                }
        } else if duzen {
            Button {
                vurus += 1
                secili = DeckYer(sayfa: s, konum: i)
            } label: {
                sekil
                    .strokeBorder(T.cizgi, style: StrokeStyle(lineWidth: 1, dash: [4, 4]))
                    .frame(height: Self.boy)
                    .overlay { Image(systemName: "plus").font(.system(size: 18)).foregroundStyle(T.ikincil) }
                    .contentShape(sekil)
            }
            .buttonStyle(Bas())
            .opacity(duzenKipi ? 1 : 0.5)
            .accessibilityLabel(L("Tuş ekle"))
        } else {
            Color.clear.frame(height: Self.boy).accessibilityHidden(true)
        }
    }

    private func dokun(_ s: Int, _ i: Int, _ t: DeckTus) {
        vurus += 1
        if duzenKipi {
            if duzen { secili = DeckYer(sayfa: s, konum: i) }
            return
        }
        calistir(s, i, t, t.kisa, uzun: false)
    }

    private func uzunBas(_ s: Int, _ i: Int, _ t: DeckTus) {
        uzunVurus += 1
        if !duzenKipi, let u = t.uzun {
            calistir(s, i, t, u, uzun: true)
        } else if duzen {
            secili = DeckYer(sayfa: s, konum: i)
        }
    }

    private func calistir(_ s: Int, _ i: Int, _ t: DeckTus, _ e: DeckEylem, uzun: Bool) {
        if e.tur == "sayfa" {
            let hedef: Int = e.sayfa ?? 0
            guard hedef < deck.sayfalar.count else { return }
            withAnimation(az ? nil : .snappy) { sayfa = hedef }
            return
        }
        Task { await k.deckBas(s, i, uzun: uzun, ad: t.ad) }
    }
}

// Tek tuşun görünüşü: simge + ad; uzun eylemi olan tuşta köşede küçük nokta.
struct DeckHucre: View {
    let t: DeckTus
    let mesgul: Bool
    let duzenKipi: Bool

    var body: some View {
        let sekil = RoundedRectangle(cornerRadius: 20, style: .continuous)
        VStack(spacing: 8) {
            Image(systemName: simgeAdi(t.simge)).font(.system(size: 22, weight: .regular))
            Text(t.ad).font(F.dip.weight(.medium)).lineLimit(1).minimumScaleFactor(0.7)
        }
        .foregroundStyle(T.murekkep)
        .padding(.horizontal, 6)
        .frame(maxWidth: .infinity)
        .frame(height: DeckIzgara.boy)
        .kagit(20)
        .overlay(alignment: .topTrailing) {
            if duzenKipi {
                Image(systemName: "pencil").font(.system(size: 10, weight: .bold)).foregroundStyle(T.vurguYazi).padding(9)
            } else if t.uzun != nil {
                Circle().fill(T.gumus).frame(width: 5, height: 5).padding(10)
            }
        }
        .overlay {
            if mesgul {
                sekil.fill(T.yuzey.opacity(0.8))
                Halka()
            }
        }
    }
}

// MARK: Tuş düzenleyici

struct DeckDuzen: View {
    let uygulamalar: [DeckUygulama]
    let sayfaSayisi: Int
    let yeni: Bool
    let kaydet: (DeckTus?) -> Void
    @State private var t: DeckTus
    @State private var uzunVar: Bool
    @State private var silSor = false
    @Environment(\.dismiss) private var kapat

    init(tus: DeckTus?, uygulamalar: [DeckUygulama], sayfaSayisi: Int, kaydet: @escaping (DeckTus?) -> Void) {
        self.uygulamalar = uygulamalar
        self.sayfaSayisi = sayfaSayisi
        self.kaydet = kaydet
        self.yeni = tus == nil
        let bos = DeckTus(ad: "", simge: "star", kisa: DeckEylem.varsayilan("tus", uygulamalar), uzun: nil)
        _t = State(initialValue: tus ?? bos)
        _uzunVar = State(initialValue: tus?.uzun != nil)
    }

    static let simgeler: [String] = [
        "star", "bolt", "globe", "play", "playpause", "mic.slash", "camera", "record.circle", "music.note",
        "speaker.wave.2", "moon", "sun.max", "keyboard", "command", "text.cursor", "doc", "folder", "terminal",
        "gamecontroller", "house", "bell", "lightbulb", "display", "lock", "sparkle", "chevron.right", "chevron.left",
    ]

    private var uzunBag: Binding<DeckEylem> {
        Binding(get: { t.uzun ?? DeckEylem.varsayilan("medya", uygulamalar) }, set: { t.uzun = $0 })
    }

    private var gecerli: Bool {
        let adVar: Bool = !t.ad.trimmingCharacters(in: .whitespaces).isEmpty
        let uzunOk: Bool = !uzunVar || uzunBag.wrappedValue.gecerli
        return adVar && t.kisa.gecerli && uzunOk
    }

    var body: some View {
        NavigationStack {
            Form {
                Section { kimlik; simgeSecici }
                Section {
                    EylemDuzen(e: $t.kisa, uygulamalar: uygulamalar, sayfaSayisi: sayfaSayisi, ic: false)
                } header: {
                    Label("Dokun", systemImage: "hand.tap")
                }
                Section {
                    Toggle(isOn: $uzunVar) { Label("Basılı tut", systemImage: "hand.point.up") }
                        .tint(T.yesil)
                    if uzunVar {
                        EylemDuzen(e: uzunBag, uygulamalar: uygulamalar, sayfaSayisi: sayfaSayisi, ic: false)
                    }
                }
                if !yeni {
                    Section {
                        Button(role: .destructive) { silSor = true } label: { Label("Sil", systemImage: "trash") }
                    }
                }
            }
            .zeminli()
            .navigationTitle(t.ad.isEmpty ? L("Tuş") : t.ad)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { araclar }
            .confirmationDialog(t.ad, isPresented: $silSor, titleVisibility: .visible) {
                Button(L("Sil"), role: .destructive) {
                    kaydet(nil)
                    kapat()
                }
                Button(L("Vazgeç"), role: .cancel) {}
            }
        }
    }

    @ToolbarContentBuilder private var araclar: some ToolbarContent {
        ToolbarItem(placement: .cancellationAction) {
            Button { kapat() } label: { Image(systemName: "xmark") }
                .accessibilityLabel(L("Vazgeç"))
        }
        ToolbarItem(placement: .confirmationAction) {
            Button {
                var son = t
                son.ad = son.ad.trimmingCharacters(in: .whitespaces)
                if !uzunVar { son.uzun = nil } else { son.uzun = uzunBag.wrappedValue }
                kaydet(son)
                kapat()
            } label: { Image(systemName: "checkmark") }
                .disabled(!gecerli)
                .accessibilityLabel(L("Kaydet"))
        }
    }

    private var kimlik: some View {
        HStack(spacing: 12) {
            Image(systemName: simgeAdi(t.simge))
                .font(.system(size: 22, weight: .light))
                .foregroundStyle(T.murekkep)
                .frame(width: 44, height: 44)
                .background(T.dolgu, in: RoundedRectangle(cornerRadius: 11, style: .continuous))
                .accessibilityHidden(true)
            TextField(L("Ad"), text: $t.ad)
                .font(F.govdeKalin)
                .onChange(of: t.ad) { _, a in
                    if a.count > 40 { t.ad = String(a.prefix(40)) }
                }
        }
    }

    private var simgeSecici: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 4) {
                ForEach(Self.simgeler, id: \.self) { s in
                    simgeDugme(s)
                }
            }
        }
        .accessibilityLabel(L("Simge"))
    }

    private func simgeDugme(_ s: String) -> some View {
        let secik: Bool = t.simge == s
        return Button { t.simge = s } label: {
            Image(systemName: s)
                .font(.system(size: 18))
                .foregroundStyle(secik ? Color.white : T.murekkep)
                .frame(width: 44, height: 44)
                .background(secik ? T.vurgu : Color.clear, in: RoundedRectangle(cornerRadius: 11, style: .continuous))
        }
        .buttonStyle(.plain)
        .accessibilityLabel(s)
        .accessibilityAddTraits(secik ? .isSelected : [])
    }
}

// Tür seçici + türün alanı. `ic`: çoklu eylemin adımı (çoklu/sayfa yok, bekle var).
struct EylemDuzen: View {
    @Binding var e: DeckEylem
    let uygulamalar: [DeckUygulama]
    let sayfaSayisi: Int
    let ic: Bool

    private var turler: [Secenek] {
        var l: [Secenek] = []
        if !uygulamalar.isEmpty { l.append(Secenek("uygulama", "Uygulama", "app")) }
        l.append(Secenek("tus", "Kısayol", "command"))
        l.append(Secenek("metin", "Metin", "text.cursor"))
        l.append(Secenek("medya", "Medya", "playpause"))
        l.append(Secenek("ac", "Bağlantı", "link"))
        if ic {
            l.append(Secenek("bekle", "Bekle", "timer"))
        } else {
            l.append(Secenek("coklu", "Sıralı", "list.number"))
            l.append(Secenek("sayfa", "Sayfa", "rectangle.stack"))
        }
        return l
    }

    private var turBag: Binding<String> {
        Binding(get: { e.tur }, set: { yeni in
            if yeni != e.tur { e = DeckEylem.varsayilan(yeni, uygulamalar) }
        })
    }

    var body: some View {
        Picker(selection: turBag) {
            ForEach(turler, id: \.kod) { tur in
                Label(L(tur.ad), systemImage: tur.simge).tag(tur.kod)
            }
        } label: {
            Image(systemName: "square.grid.3x3")
        }
        .pickerStyle(.menu)
        .accessibilityLabel(L("Eylem"))
        alan
    }

    @ViewBuilder private var alan: some View {
        switch e.tur {
        case "uygulama":
            Picker(selection: metinBag(\.id)) {
                ForEach(uygulamalar) { u in
                    Label(u.ad, systemImage: simgeAdi(u.simge)).tag(u.id)
                }
            } label: {
                Image(systemName: "app")
            }
            .accessibilityLabel(L("Uygulama"))
        case "tus":
            TextField("ctrl+shift+esc", text: metinBag(\.tuslar))
                .font(F.kod)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .accessibilityLabel(L("Kısayol"))
        case "metin":
            TextField(L("Metin"), text: metinBag(\.metin), axis: .vertical)
                .lineLimit(1...5)
                .onChange(of: e.metin ?? "") { _, m in
                    if m.count > 500 { e.metin = String(m.prefix(500)) }
                }
        case "medya":
            Picker(selection: metinBag(\.islem)) {
                ForEach(DeckEylem.medya, id: \.kod) { m in
                    Label(L(m.ad), systemImage: m.simge).tag(m.kod)
                }
            } label: {
                Image(systemName: "playpause")
            }
            .accessibilityLabel(L("Medya"))
        case "ac":
            TextField("https://", text: metinBag(\.hedef))
                .keyboardType(.URL)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .accessibilityLabel(L("Bağlantı"))
        case "bekle":
            Stepper(value: sayiBag(\.ms, 300), in: 100...10_000, step: 100) {
                Label("\(e.ms ?? 300) ms", systemImage: "timer")
            }
        case "sayfa":
            Stepper(value: sayiBag(\.sayfa, 0), in: 0...max(sayfaSayisi - 1, 0)) {
                Label("\((e.sayfa ?? 0) + 1)", systemImage: "rectangle.stack")
            }
            .accessibilityLabel(L("Sayfa"))
        case "coklu":
            AdimListesi(adimlar: adimBag, uygulamalar: uygulamalar, sayfaSayisi: sayfaSayisi)
        default:
            EmptyView()
        }
    }

    private func metinBag(_ yol: WritableKeyPath<DeckEylem, String?>) -> Binding<String> {
        Binding(get: { e[keyPath: yol] ?? "" }, set: { e[keyPath: yol] = $0 })
    }

    private func sayiBag(_ yol: WritableKeyPath<DeckEylem, Int?>, _ v: Int) -> Binding<Int> {
        Binding(get: { e[keyPath: yol] ?? v }, set: { e[keyPath: yol] = $0 })
    }

    private var adimBag: Binding<[DeckEylem]> {
        Binding(get: { e.adimlar ?? [] }, set: { e.adimlar = $0 })
    }
}

// Çoklu eylemin adımları: sırayla, en çok 10.
struct AdimListesi: View {
    @Binding var adimlar: [DeckEylem]
    let uygulamalar: [DeckUygulama]
    let sayfaSayisi: Int

    var body: some View {
        ForEach(Array(adimlar.indices), id: \.self) { i in
            HStack(alignment: .top, spacing: 8) {
                Text("\(i + 1)").font(F.kod).foregroundStyle(T.gumus).frame(width: 18, alignment: .leading).padding(.top, 12)
                VStack(alignment: .leading, spacing: 6) {
                    EylemDuzen(e: adim(i), uygulamalar: uygulamalar, sayfaSayisi: sayfaSayisi, ic: true)
                }
                Button(role: .destructive) {
                    adimlar.remove(at: i)
                } label: {
                    Image(systemName: "minus.circle").frame(width: 44, height: 44)
                }
                .buttonStyle(.plain)
                .foregroundStyle(T.tehlike)
                .accessibilityLabel(L("Adımı sil"))
            }
        }
        if adimlar.count < 10 {
            Button {
                adimlar.append(DeckEylem.varsayilan("tus", uygulamalar))
            } label: {
                Label("Adım", systemImage: "plus")
            }
            .frame(minHeight: 44)
        }
    }

    private func adim(_ i: Int) -> Binding<DeckEylem> {
        Binding(get: { i < adimlar.count ? adimlar[i] : DeckEylem(tur: "tus") },
                set: { if i < adimlar.count { adimlar[i] = $0 } })
    }
}

extension DeckEylem {
    static let medya: [Secenek] = [
        Secenek("oynat", "Oynat/Duraklat", "playpause"),
        Secenek("ileri", "Sonraki", "forward"),
        Secenek("geri", "Önceki", "backward"),
        Secenek("ses+", "Sesi artır", "speaker.plus"),
        Secenek("ses-", "Sesi azalt", "speaker.minus"),
        Secenek("sessiz", "Sessiz", "speaker.slash"),
    ]

    static func varsayilan(_ tur: String, _ uygulamalar: [DeckUygulama]) -> DeckEylem {
        switch tur {
        case "uygulama": return DeckEylem(tur: tur, id: uygulamalar.first?.id)
        case "tus": return DeckEylem(tur: tur, tuslar: "")
        case "metin": return DeckEylem(tur: tur, metin: "")
        case "medya": return DeckEylem(tur: tur, islem: "oynat")
        case "ac": return DeckEylem(tur: tur, hedef: "https://")
        case "coklu": return DeckEylem(tur: tur, adimlar: [DeckEylem(tur: "tus", tuslar: "")])
        case "bekle": return DeckEylem(tur: tur, ms: 300)
        case "sayfa": return DeckEylem(tur: tur, sayfa: 0)
        default: return DeckEylem(tur: tur)
        }
    }

    // Kaba ön denetim (asıl doğrulama PC'de); geçersizken onay düğmesi kapalı.
    var gecerli: Bool {
        let dolu: (String?) -> Bool = { !($0 ?? "").trimmingCharacters(in: .whitespaces).isEmpty }
        switch tur {
        case "uygulama": return dolu(id)
        case "tus": return dolu(tuslar)
        case "metin": return !(metin ?? "").isEmpty
        case "medya": return dolu(islem)
        case "ac":
            let h: String = (hedef ?? "").lowercased()
            return (h.hasPrefix("https://") && h.count > 8) || (h.hasPrefix("http://") && h.count > 7)
        case "coklu":
            let l: [DeckEylem] = adimlar ?? []
            return !l.isEmpty && l.allSatisfy { $0.gecerli }
        case "bekle", "sayfa": return true
        default: return false
        }
    }
}

// Seçici öğesi: kod (JSON değeri), görünen ad, SF Symbol.
struct Secenek: Hashable {
    let kod: String
    let ad: String
    let simge: String
    init(_ kod: String, _ ad: String, _ simge: String) {
        self.kod = kod
        self.ad = ad
        self.simge = simge
    }
}
