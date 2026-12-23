import SwiftUI

// Bugün (Göz'ün ilk bölümü): gönderdiklerim ne durumda. Süren parti film şeridi, Sırada ve Gönderilen birlikte.
// PC yokken önbellekten (canli.json, incelemeler.json); alt başlık "PC yok · son 14:32". Gezinme yığını GozEkrani'nda.
struct BugunEkrani: View {
    @ObservedObject var model: Model
    @ObservedObject var bulucu: Bulucu
    @EnvironmentObject private var depo: Depo
    @Environment(\.accessibilityReduceMotion) private var az
    @State private var araniyor = false

    private var bekleyenler: [Oge] { model.ogeler.filter { $0.durum == "bekliyor" } }
    private var gidenler: [Oge] { model.ogeler.filter { $0.durum == "gitti" } }
    // İmza bitişine 2 gün ya da az kaldıysa kalan gün; 0 = bitti.
    private var imzaKalan: Int? { Sira.imzaGun.flatMap { $0 <= 2 ? $0 : nil } }
    // PC ile telefonun ana.alt sürümü farklıysa eski kalan taraf; sürüm bildirmeyen PC eskidir.
    private var guncelle: String? {
        guard bulucu.taban != nil, let pc = bulucu.pcSurum,
              let tel = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String else { return nil }
        if pc.isEmpty { return "PC uygulamasını güncelle" }
        let p: [Int] = pc.split(separator: ".").prefix(2).compactMap { Int($0) }
        let t: [Int] = tel.split(separator: ".").prefix(2).compactMap { Int($0) }
        guard p.count == 2, t.count == 2, p != t else { return nil }
        return p.lexicographicallyPrecedes(t) ? "PC uygulamasını güncelle" : "iPhone uygulamasını güncelle"
    }
    private var siradaki: String? { bekleyenler.last?.id }   // sıra en eskiden gider
    // Süren yükleme: arka plan oturumunda yolda, ya da gönderim sürerken sıradaki / yüklemesi başlamış öğe.
    private func gidiyor(_ o: Oge) -> Bool {
        o.arka != nil || (model.gonderiyor && (o.id == siradaki || o.gonderilen != nil))
    }
    private var bos: Bool { model.ogeler.isEmpty && depo.canli?.parti == nil && tumGiden.isEmpty }
    // PC'nin gönderilen listesi (eskiden Profil'deydi): kare ızgarası "Tümü" satırından açılır.
    private var tumGiden: [Gon] { depo.profil?.gonderilenler ?? [] }

    var body: some View {
        List {
            Section {
                // PC yokken "PC yok · son" uyarı bloğunda; başlıkta tekrar etmez.
                BuyukBaslik(ad: "Bugün", alt: depo.taban != nil ? depo.altBaslik : nil, canli: depo.taban != nil)
                    .baslikSatiri()
            }
            if depo.taban == nil {
                Section {
                    UyariBlogu(baslik: "PC yok", alt: sonGorulme, araniyor: araniyor) { ara() }
                        .listRowInsets(EdgeInsets())
                        .listRowBackground(Color.clear)
                }
            }
            if let k = imzaKalan {
                Section {
                    ListeSatiri(simge: "arrow.triangle.2.circlepath", renk: k <= 1 ? T.tehlike : T.turuncu,
                                baslik: k > 0 ? String(localized: "İmzayı yenile · \(k) gün") : String(localized: "İmza süresi doldu"))
                        .listRowInsets(EdgeInsets())   // kırmızı yalnız son gün
                }
            }
            if let g = guncelle {
                Section {
                    ListeSatiri(simge: "arrow.down.circle", renk: T.turuncu, baslik: g)
                        .listRowInsets(EdgeInsets())
                }
            }
            if let p = depo.canli?.parti {
                Section {
                    PartiSeridi(parti: p)
                        .listRowInsets(EdgeInsets())
                }
            }
            if !bekleyenler.isEmpty {
                Section {
                    ForEach(bekleyenler) { o in
                        Satir(oge: o, gidiyor: gidiyor(o))
                            .swipeActions { silDugmesi(o) }
                    }
                } header: {
                    siraBasligi
                }
            }
            if !gidenler.isEmpty || !tumGiden.isEmpty {
                Section {
                    ForEach(gidenler) { o in
                        gidenSatiri(o)
                    }
                    if !tumGiden.isEmpty {
                        NavigationLink { GonderilenlerEkrani(liste: tumGiden) } label: {
                            LabeledContent { Text("\(tumGiden.count)").font(F.sayi) } label: {
                                Label("Tümü", systemImage: "square.grid.3x3")
                            }
                        }
                    }
                } header: {
                    baslik("Gönderilen", gidenler.isEmpty ? nil : gidenler.count)
                }
            }
        }
        .listStyle(.insetGrouped)
        .zeminli()
        .overlay { if bos && depo.taban != nil { Bos(simge: "tray", ad: "Sıra boş") } }
        .animation(az ? nil : H.yay, value: model.ogeler)
        .animation(az ? nil : .smooth, value: model.tasarruf)
        .refreshable {
            if bulucu.taban == nil {
                bulucu.yeniden()
                _ = await bulucu.bekle(2)
            }
            await model.gonder(bulucu.taban)
            await depo.yenile()
            await depo.canliYenile()
        }
    }

    private var sonGorulme: String? {
        depo.son.map { String(localized: "son \($0.formatted(.dateTime.hour().minute()))") }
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

    @ViewBuilder private func gidenSatiri(_ o: Oge) -> some View {
        let a = depo.ogeDurum(o)
        Group {
            if let id = a.inceleme {
                NavigationLink(value: DetayId(id: id)) { Satir(oge: o, gidiyor: false) }
            } else if o.tur == "foto", let d = o.dosya {
                NavigationLink(value: FotoAc(ad: d)) { Satir(oge: o, gidiyor: false) }
            } else {
                Satir(oge: o, gidiyor: false)
            }
        }
        .swipeActions { silDugmesi(o) }
        .swipeActions(edge: .leading) { pcEylemleri(o, a) }
    }

    // Veri tasarrufu açıkken (Ayarlar) otomatik gönderim yok: Gönder sıranın başlığında.
    private var siraBasligi: some View {
        HStack(alignment: .center, spacing: 8) {
            Text("Sırada").font(F.bolum).foregroundStyle(T.murekkep)
            Text("\(bekleyenler.count)").font(F.sayiAlt).foregroundStyle(T.gumus)
            Spacer(minLength: 8)
            if model.tasarruf {
                Button { Task { await model.gonder(bulucu.taban) } } label: {
                    Label("Gönder", systemImage: "arrow.up")
                }
                .buttonStyle(.hap)
                .disabled(bulucu.taban == nil)
                .transition(.opacity)
            }
        }
        .textCase(nil)
        .padding(.top, 10)
    }

    private func baslik(_ ad: String, _ sayi: Int?) -> some View {
        // .sec: 20/700 bölüm başlığı, sayı yanında gümüş.
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(L(ad)).font(F.bolum).foregroundStyle(T.murekkep)
            if let sayi { Text("\(sayi)").font(F.sayiAlt).foregroundStyle(T.gumus) }
            Spacer()
        }
        .textCase(nil)
        .padding(.top, 10)
        .accessibilityAddTraits(.isHeader)
    }

    @ViewBuilder private func silDugmesi(_ o: Oge) -> some View {
        Button(role: .destructive) { model.sil(o.id) } label: { Label("Sil", systemImage: "trash") }
    }

    // PC'deki sıra: öne al (yalnız bekleyen), iptal (gelmiş ya da işlenen).
    @ViewBuilder private func pcEylemleri(_ o: Oge, _ a: OgeDurum) -> some View {
        if bulucu.taban != nil, a.adim == 2 || a.adim == 3 {
            if depo.canli?.bekleyenler?.contains(where: { $0.oid == o.id }) == true {
                Button { Task { _ = await depo.siraEylem(o.id, "one_al") } } label: { Label("Öne al", systemImage: "arrow.up.to.line") }
                    .tint(T.vurgu)
            }
            Button { Task { _ = await depo.siraEylem(o.id, "iptal") } } label: { Label("İptal", systemImage: "xmark") }
                .tint(T.gumus)
        }
    }
}

// MARK: Parti film şeridi

// Son parti (Flighty kartı): faz rozeti + sayaç + her öğe bir film karesi. Hazır kendi karesini gösterir,
// işlenen mavi çerçeve, hata kesik çerçeve.
struct PartiSeridi: View {
    @EnvironmentObject private var depo: Depo
    let parti: Parti
    @ScaledMetric(relativeTo: .body) private var en: CGFloat = 44

    private var bitti: Bool { parti.bitti == true }
    // PC yokken son bilinen hal: canlı sayılmaz (vurgu yok).
    private var canli: Bool { !bitti && depo.taban != nil }
    // Görünür olması gereken kare: ilk işlenen, yoksa ilk bitmemiş.
    private var odak: String? {
        let l = parti.ogeler ?? []
        return (l.first { Self.suren.contains($0.durum ?? "") } ?? l.first { $0.inceleme == nil })?.oid
    }
    static let suren: Set<String> = ["indiriliyor", "dinleniyor", "inceleniyor"]

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(alignment: .firstTextBaseline) {
                VStack(alignment: .leading, spacing: 6) {
                    FazRozeti(metin: faz.metin, tur: faz.tur, simge: faz.simge)
                    Text(parti.sayac)
                        .font(.system(size: 34, weight: .semibold).monospacedDigit())
                        .lineLimit(1)
                        .minimumScaleFactor(0.6)
                        .contentTransition(.numericText())
                        .foregroundStyle(T.murekkep)
                }
                Spacer(minLength: 8)
                VStack(alignment: .trailing, spacing: 2) {
                    if canli, let k = parti.kalan_sn, k > 0 { Text(sure(k)) }
                    if let m = parti.maliyet, m > 0 { Text(String(format: "$%.2f", m)) }
                }
                .font(F.sayiAlt).foregroundStyle(T.gumus)
            }
            .padding(.horizontal, 16)
            .accessibilityElement(children: .combine)
            .accessibilityLabel("\(parti.biten) / \(max(parti.toplam ?? 0, parti.biten)) hazır")

            let ogeler = parti.ogeler ?? []
            if !ogeler.isEmpty {
                ScrollViewReader { kaydir in
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 3) {
                            ForEach(ogeler, id: \.oid) { kare($0).id($0.oid) }
                        }
                        .padding(4)
                        .background(T.film, in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                    }
                    .contentMargins(.horizontal, 16, for: .scrollContent)
                    .onAppear { if let o = odak { kaydir.scrollTo(o, anchor: .center) } }
                    .onChange(of: odak) { _, o in if let o { withAnimation(H.yay) { kaydir.scrollTo(o, anchor: .center) } } }
                }
            }
        }
        .padding(.vertical, 14)
        .animation(H.yay, value: parti)
    }

    // Faz: Bitti / Son durum / Duraklatıldı / İnceleniyor.
    private var faz: (metin: String, tur: FazRozeti.Tur, simge: String?) {
        if bitti { return ("Parti bitti", .tamam, "checkmark") }
        if !canli { return ("Son durum", .duz, nil) }
        if depo.canli?.duraklatildi == true { return ("Duraklatıldı", .uyari, "pause.fill") }
        return ("İnceleniyor", .gidiyor, nil)
    }

    @ViewBuilder private func kare(_ o: PartiOge) -> some View {
        let sekil = RoundedRectangle(cornerRadius: 5, style: .continuous)
        let suruyor = canli && Self.suren.contains(o.durum ?? "")
        let bozuk = o.durum == "hata" || o.durum == "iptal"
        Group {
            if let id = o.inceleme, depo.bul(id) != nil {
                NavigationLink(value: DetayId(id: id)) { Kare(id: id, n: 1) }.buttonStyle(.plain)
            } else {
                ZStack {
                    Color.white.opacity(0.08)
                    if bozuk {
                        Image(systemName: "xmark").font(.caption.weight(.semibold)).foregroundStyle(.white.opacity(0.8))
                    } else if suruyor {
                        ProgressView().controlSize(.mini).tint(.white)
                    }
                }
            }
        }
        .frame(width: en, height: en * 1.6)
        .clipShape(sekil)
        .overlay {
            if suruyor { sekil.strokeBorder(T.vurgu, lineWidth: 2) }
            else if bozuk { sekil.strokeBorder(.white.opacity(0.5), style: StrokeStyle(lineWidth: 1, dash: [3, 3])) }
        }
        .accessibilityElement()
        .accessibilityLabel("\(o.ad ?? L("Öğe")), \(Durum.ad(o.durum))")
    }

    private func sure(_ sn: Double) -> String {
        sn < 60 ? String(localized: "~\(Int(sn)) sn") : String(localized: "~\(Int((sn / 60).rounded(.up))) dk")
    }
}

// MARK: Satır

struct Satir: View {
    @EnvironmentObject private var depo: Depo
    let oge: Oge
    let gidiyor: Bool
    @ScaledMetric(relativeTo: .body) private var kenar: CGFloat = 44

    private var gitti: Bool { oge.durum == "gitti" }
    private var asama: OgeDurum { depo.ogeDurum(oge) }
    private var inc: Inc? {
        guard gitti else { return nil }
        return depo.eslesme[oge.id] ?? asama.inceleme.flatMap { depo.bul($0) }
    }
    private var hata: Hata? { gitti && inc == nil ? depo.hata(oge.id) : nil }
    private var not: String? { oge.istek?.isEmpty == false ? oge.istek : nil }

    var body: some View {
        HStack(spacing: 12) {
            kucuk
                .frame(width: kenar, height: kenar)
                .clipShape(RoundedRectangle(cornerRadius: 8, style: .continuous))
            VStack(alignment: .leading, spacing: 3) {
                Text(baslik).font(F.govde).foregroundStyle(T.murekkep).lineLimit(1)
                alt
                if let n = not, inc != nil || gitti {
                    Text(n).font(F.dip).italic().foregroundStyle(T.gumus).lineLimit(2)
                }
            }
            Spacer(minLength: 8)
            durum
        }
        .padding(.vertical, 2)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(erisim)
    }

    private var erisim: String {
        if gitti { return "\(baslik), \(asama.ad)" }
        let s = "\(baslik), \(gidiyor ? L("gönderiliyor") : L("bekliyor"))"
        guard let k = kesir else { return s }
        return s + String(localized: ", yüzde \(Int(k * 100))")
    }

    // Başlık: incelemenin başlığı; yoksa not; yoksa tür + ayırt edici kimlik ("Reel · DQx81kLm").
    private var baslik: String {
        if let inc, !inc.baslikMetni.isEmpty { return inc.baslikMetni }
        if let n = not, inc == nil, !gitti { return n }
        if oge.tur != "link" { return tur }
        return kimlik.isEmpty ? tur : "\(tur) · \(kimlik)"
    }

    @ViewBuilder private var alt: some View {
        if gitti {
            let a = asama
            HStack(spacing: 6) {
                Serit(durum: a)
                Group {
                    if let inc { Text("\(inc.ad) · \(inc.saat)") }
                    else if let hata { Text(hata.sebep ?? L("Hata")) }
                    else { Text(a.ad) }
                }
                .foregroundStyle(a.canli ? T.murekkep : T.gumus)
                .contentTransition(.opacity)
            }
            .font(F.alt)
            .lineLimit(1)
            .animation(H.yay, value: a)
        } else {
            HStack(spacing: 6) {
                if let k = kesir { Cizgi(oran: k, suruyor: gidiyor) }
                TimelineView(.periodic(from: .now, by: 30)) { c in
                    Text(not != nil ? "\(tur) · \(yas(c.date))" : yas(c.date))
                }
            }
            .font(F.alt).foregroundStyle(T.gumus).lineLimit(1)
        }
    }

    // Yüklenen oran (yalnız dosya, başlamışsa); boyut her çizimde diskten (ucuz stat).
    private var kesir: Double? {
        guard let g = oge.gonderilen, g > 0, let d = oge.dosya,
              let b = (try? Sira.dosyaURL(d).resourceValues(forKeys: [.fileSizeKey]))?.fileSize, b > 0 else { return nil }
        return min(Double(g) / Double(b), 1)
    }

    @ViewBuilder private var durum: some View {
        Group {
            if hata != nil || (gitti && asama.adim < 0) {
                Image(systemName: "exclamationmark.circle.fill").foregroundStyle(T.turuncu)
                    .accessibilityLabel("Hata")
            } else if gitti {
                if asama.adim == 4 { Image(systemName: "checkmark.circle.fill").foregroundStyle(T.yesil) }
            } else if gidiyor {
                Halka()
            } else {
                Image(systemName: "clock").foregroundStyle(T.ikincil)
            }
        }
        .font(.body)
    }

    private var tur: String {
        if oge.tur == "video" { return "Video" }
        if oge.tur == "foto" { return L("Fotoğraf") }
        let u = (oge.url ?? "").lowercased()
        if u.contains("reel") { return "Reel" }
        if u.contains("shorts") { return "Short" }
        if u.contains("tiktok") { return "TikTok" }
        if u.contains("youtu") { return "Video" }
        return alan
    }

    // Yolun sonu (video kimliği) — aynı kaynaktan gelen satırlar ayırt edilsin.
    private var kimlik: String {
        guard let u = URL(string: oge.url ?? "") else { return "" }
        if let v = URLComponents(url: u, resolvingAgainstBaseURL: false)?.queryItems?.first(where: { $0.name == "v" })?.value { return v }
        let s = u.pathComponents.filter { $0 != "/" }.last ?? ""
        return s == alan ? "" : s
    }

    private func yas(_ now: Date) -> String {
        let s = Int(now.timeIntervalSince(oge.tarih))
        if s < 60 { return L("şimdi") }
        if s < 3600 { return String(localized: "\(s / 60) dk") }
        if s < 86400 { return String(localized: "\(s / 3600) sa") }
        return String(localized: "\(s / 86400) g")
    }

    private var alan: String {
        let h = URL(string: oge.url ?? "")?.host ?? oge.url ?? ""
        let a = h.hasPrefix("www.") ? String(h.dropFirst(4)) : h
        return a.isEmpty ? L("Bağlantı") : a
    }

    @ViewBuilder private var kucuk: some View {
        if let inc {
            Kare(id: inc.id, n: 1)
        } else if let k = oge.kucuk, let im = Kucukler.al(k) {
            Image(uiImage: im).resizable().scaledToFill()
        } else {
            ZStack {
                T.dolgu2
                Image(systemName: oge.tur == "link" ? "link" : (oge.tur == "video" ? "video" : "photo"))
                    .font(.subheadline).foregroundStyle(T.gumus)
            }
        }
    }
}

// Sıra küçük resimleri (300 px): giden listesi uzadı, her çizimde diskten çözülmesin.
enum Kucukler {
    private static let bellek: NSCache<NSString, UIImage> = {
        let c = NSCache<NSString, UIImage>()
        c.countLimit = 120
        return c
    }()
    static func al(_ ad: String) -> UIImage? {
        if let im = bellek.object(forKey: ad as NSString) { return im }
        guard let im = UIImage(contentsOfFile: Sira.dosyaURL(ad).path)?.preparingForDisplay() else { return nil }
        bellek.setObject(im, forKey: ad as NSString)
        return im
    }
}

// Giden fotoğraf (incelemesi henüz yokken): telefondaki kopya, tam ekran.
struct FotoAc: Hashable { let ad: String }

struct FotoEkrani: View {
    let ad: String
    @State private var im: UIImage?
    @State private var yok = false

    var body: some View {
        ZStack {
            T.zemin.ignoresSafeArea()
            if let im {
                Image(uiImage: im).resizable().scaledToFit()
                    .accessibilityLabel("Fotoğraf")
            } else if yok {
                Bos(simge: "photo", ad: "Silinmiş")
            }
        }
        .navigationBarTitleDisplayMode(.inline)
        .toolbar(.hidden, for: .tabBar)
        .task {
            let u = Sira.dosyaURL(ad)
            let y: UIImage? = await Task.detached(priority: .userInitiated) { UIImage(contentsOfFile: u.path)?.preparingForDisplay() }.value
            im = y
            yok = y == nil
        }
    }
}

// Dönen yükleme halkası (vurgu mavi: süren yükleme canlı durumdur). Reduce Motion'da sistem göstergesi.
struct Halka: View {
    @Environment(\.accessibilityReduceMotion) private var az
    var body: some View {
        if az {
            ProgressView().controlSize(.small)
        } else {
            TimelineView(.animation) { c in
                let a = c.date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1) * 360
                Circle().trim(from: 0, to: 0.72)
                    .stroke(T.vurgu, style: StrokeStyle(lineWidth: 2.5, lineCap: .round))
                    .rotationEffect(.degrees(a))
                    .frame(width: 18, height: 18)
            }
            .accessibilityLabel("Gönderiliyor")
        }
    }
}
