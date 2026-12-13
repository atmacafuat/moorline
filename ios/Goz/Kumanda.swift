import QuickLook
import SwiftUI

// MARK: PC (Kumanda)

// PC sekmesi (tasarım v3, maket "PC"): durum satırı · öne çıkan uygulama kartı · ses kaydırıcısı · Güç · Uygulamalar/Kısayollar.
// Bulucu ve Kumanda Ana'da yaşar (Ayarlar'daki tanı her sekmeden açılır); ağ yaşamı KumandaYasami'nda.
// Araç çubuğu en çok 3 düğme: [Eşleştir] · Diğer menüsü · Ayarlar. Menü kapanınca öğesi yaşamadığı için
// sunumlar (Quick Look, Pano, Dokunmatik) ve meşgul durumları burada tutulur.
struct KumandaEkrani: View {
    @ObservedObject var bulucu: Bulucu
    @ObservedObject var k: Kumanda
    let araniyor: Bool
    @EnvironmentObject private var esles: EslesDurumu
    @State private var vurus = 0
    @State private var kareMesgul = false
    @State private var kare: URL?
    @State private var pano: PanoAdresi?
    @State private var dokunmatik: DokunmatikAcilis?
    @State private var caliyor = false
    @Environment(\.accessibilityReduceMotion) private var az
    @Environment(\.openURL) private var url

    private var eylemler: [Eylem] { k.durum?.eylemler ?? [] }
    private var one: Eylem? { eylemler.first { $0.tur == "uygulama" && $0.one == true } }
    private var uygulamalar: [Eylem] { eylemler.filter { $0.tur == "uygulama" && $0.one != true } }
    private var guc: [Eylem] { eylemler.filter { $0.tur == "guc" } }
    private var duzenIzni: Bool { Demo.acik || k.durum?.izinler?.contains("deck_duzen") == true }
    private var acikSayi: Int { eylemler.filter { $0.tur == "uygulama" && $0.acik == true }.count }
    private var kapali: Bool { k.taban == nil || Demo.acik }   // menü eylemleri PC ister

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    durumSatiri
                    if esles.hazir != nil, let t = bulucu.taban { GostergeKarti(taban: t).padding(.top, 16) }   // Gosterge.swift
                    dal
                    UyandirSatiri(taban: bulucu.taban)   // Uyandir.swift: Wake-on-LAN
                }
                .padding(.horizontal, 20)
                .padding(.bottom, 24)
            }
            .zeminli()
            .navigationTitle("PC")
            .refreshable {
                if bulucu.taban == nil {
                    bulucu.yeniden()
                    _ = await bulucu.bekle(2)
                }
                await k.yenile()
            }
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) { diger }
                AyarlarDugmesi()   // [Eşleştir] + dişli
            }
            .ayarlarYolu()
        }
        .modifier(DikeyYenile())
        .overlay(alignment: .top) {
            if let c = k.kapsul {
                kapsul(c)
                    .transition(az ? AnyTransition.opacity : .move(edge: .top).combined(with: .opacity))
            }
        }
        .animation(az ? Animation.default : H.zipla, value: k.kapsul)
        .sensoryFeedback(.impact(weight: .light), trigger: vurus)
        .quickLookPreview($kare)
        .sheet(item: $pano) { a in PanoGecmisi(taban: a.url) }
        .fullScreenCover(item: $dokunmatik) { h in DokunmatikEkrani(taban: h.adres, ad: k.durum?.ad) }
    }

    // MARK: araç çubuğu

    private var diger: some View {
        Menu {
            Button {
                Task {
                    kareMesgul = true
                    kare = await EkranKaresi.al(k)   // EkranKaresi.swift
                    kareMesgul = false
                }
            } label: {
                Label("Ekran görüntüsü", systemImage: "camera.viewfinder")
            }
            .disabled(kareMesgul || kapali)
            Button {
                if let t = k.taban { dokunmatik = DokunmatikAcilis(adres: t) }
            } label: {
                Label("Dokunmatik", systemImage: "rectangle.and.hand.point.up.left")
            }
            .disabled(kapali)
            Button {
                pano = k.taban.map(PanoAdresi.init)
            } label: {
                Label("Pano", systemImage: "list.clipboard")
            }
            .disabled(kapali)
            Button {
                Task {
                    caliyor = true
                    await PCCaldir.caldir(k)   // Caldir.swift
                    caliyor = false
                }
            } label: {
                Label("PC'yi çaldır", systemImage: "bell.and.waves.left.and.right")
            }
            .disabled(caliyor || kapali)
        } label: {
            if kareMesgul || caliyor {
                ProgressView()
            } else {
                Label("Diğer", systemImage: "ellipsis")
            }
        }
        .frame(minWidth: 44, minHeight: 44)
        .accessibilityLabel(L("Diğer"))
    }

    // MARK: gövde

    // Maket .lsub: nokta + "Ad · Wi-Fi · 12 ms" / "Bağlı değil".
    @ViewBuilder private var durumSatiri: some View {
        if esles.hazir != nil {
            HStack(spacing: 7) {
                DurumNoktasi(renk: bulucu.taban != nil ? T.yesil : T.turuncu)
                Text(altSatir).font(F.alt).foregroundStyle(T.gumus).lineLimit(1)
            }
            .padding(.top, 2)
            .accessibilityElement(children: .combine)
        }
    }

    private var altSatir: String {
        guard bulucu.taban != nil else { return araniyor ? L("Aranıyor") : L("Bağlı değil") }
        let ad: String? = k.durum?.ad ?? esles.kayit?.ad ?? bulucu.ad
        let gecikme: String? = k.gecikme.map { "\($0) ms" }
        return [ad, "Wi-Fi", gecikme].compactMap { $0 }.joined(separator: " · ")
    }

    @ViewBuilder private var dal: some View {
        if esles.hazir == nil {
            EslesYok().padding(.top, 24)
        } else if bulucu.taban == nil {
            UyariBlogu(baslik: "PC yok", araniyor: araniyor) { bulucu.yeniden() }
                .padding(.top, 16)
            NavigationLink(value: Yol.tani) {
                Label("Tanı", systemImage: "stethoscope")
            }
            .buttonStyle(.hapIkincil)
            .frame(maxWidth: .infinity)
            .padding(.top, 12)
        } else if let d = k.durum, d.eylemler.isEmpty, d.ses == nil, k.deck == nil {
            izinYok.padding(.top, 24)
        } else {
            ana
        }
    }

    // §6.3: yeni cihazda tüm izinler kapalı; PC kullanıcısı Helm'de açar.
    private var izinYok: some View {
        ContentUnavailableView {
            Label("İzin yok", systemImage: "lock")
        } description: {
            Label("PC › Cihazlar", systemImage: "desktopcomputer").font(F.kod)
        }
        .foregroundStyle(T.gumus)
    }

    @ViewBuilder private var ana: some View {
        if let o = one { kahraman(o).padding(.top, 12) }
        if let s = k.durum?.ses { SesKaydirici(s: s, k: k).padding(.top, 12) }
        if !guc.isEmpty {
            bolum("Güç")
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 10), count: 4), spacing: 14) {
                ForEach(guc) { GucDugme(e: $0, k: k) }
            }
        }
        if let dk = k.deck {
            // ızgara uygulama kutularının yerini alır (uygulamalar ızgarada tuş olarak durur)
            DeckIzgara(k: k, deck: dk, duzen: duzenIzni).padding(.top, 16)
        } else if !uygulamalar.isEmpty {
            bolum("Uygulamalar", sag: String(localized: "\(acikSayi) açık"))
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 8), count: 4), spacing: 16) {
                ForEach(uygulamalar) { uygulama($0) }
            }
        }
    }

    // Maket .sec: üstte 26, altta 10.
    private func bolum(_ metin: String, sag: String? = nil) -> some View {
        Etiket(metin: metin, sag: sag).padding(.top, 26).padding(.bottom, 10)
    }

    // Maket .feat: 56 pt renkli karo + ad + alt satır + "Aç".
    private func kahraman(_ o: Eylem) -> some View {
        let mesgul = k.calisan.contains(o.id)
        return HStack(spacing: 14) {
            RenkKaro(simge: simgeAdi(o.simge), renk: uygulamaRengi(o.id), boy: 56)
            VStack(alignment: .leading, spacing: 2) {
                Text(o.ad).font(F.govdeKalin).foregroundStyle(T.murekkep).lineLimit(1).minimumScaleFactor(0.8)
                if let alt = kahramanAlt(o) {
                    Text(alt).font(F.alt).foregroundStyle(T.gumus).lineLimit(1)
                }
            }
            Spacer(minLength: 8)
            Button {
                vurus += 1
                Task {
                    await k.calistir(o)
                    if let s = o.telefon, let u = URL(string: s) { url(u) }
                }
            } label: {
                if mesgul { ProgressView().tint(.white) } else { Text("Aç") }
            }
            .buttonStyle(.hap)
            .disabled(mesgul)
            .accessibilityLabel(o.ad)
            .accessibilityValue(o.acik == true ? L("Açık") : "")
            .accessibilityInputLabels([L("Aç"), o.ad])
        }
        .kartli()
    }

    private func kahramanAlt(_ o: Eylem) -> String? {
        let acik: Bool = o.acik == true
        if o.telefon == nil { return acik ? L("Açık") : nil }
        return acik ? L("Açık · telefondan yaz") : L("Telefondan yaz")
    }

    // Maket .app: 60 pt renkli karo, altında ad; açık olanın altında nokta.
    private func uygulama(_ e: Eylem) -> some View {
        let mesgul = k.calisan.contains(e.id)
        return Button {
            vurus += 1
            Task { await k.calistir(e) }
        } label: {
            VStack(spacing: 10) {
                RenkKaro(simge: simgeAdi(e.simge), renk: uygulamaRengi(e.id), boy: 60)
                    .overlay {
                        if mesgul {
                            RoundedRectangle(cornerRadius: 15, style: .continuous).fill(.black.opacity(0.35))
                            ProgressView().tint(.white)
                        }
                    }
                    .overlay(alignment: .bottom) {
                        if e.acik == true {
                            Circle().fill(T.gumus).frame(width: 4, height: 4).offset(y: 7)
                        }
                    }
                Text(e.ad).font(F.minik).foregroundStyle(T.gumus).lineLimit(1).minimumScaleFactor(0.8)
            }
            .frame(maxWidth: .infinity, minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(Bas(olcek: 0.94))
        .disabled(mesgul)
        .accessibilityLabel(e.ad)
        .accessibilityValue(mesgul ? L("Açılıyor") : (e.acik == true ? L("Açık") : ""))
    }

    private func kapsul(_ c: Kumanda.Kapsul) -> some View {
        HStack(spacing: 10) {
            if c.id == nil {
                Image(systemName: c.ok ? "checkmark" : "exclamationmark")
                    .font(.system(size: 11, weight: .bold))
                    .foregroundStyle(.white)
                    .frame(width: 22, height: 22)
                    .background(c.ok ? T.yesil : T.turuncu, in: Circle())
            }
            Text(c.metin).font(F.altKalin).foregroundStyle(T.murekkep).lineLimit(1)
            if c.id != nil {
                Text("\(c.kalan)")
                    .font(F.sayiAlt.weight(.semibold)).foregroundStyle(T.tehlike)
                    .contentTransition(.numericText(countsDown: true))
                Button {
                    vurus += 1
                    Task { await k.vazgec() }
                } label: {
                    Text("Vazgeç")
                }
                .buttonStyle(.hapIkincil)
            }
        }
        .padding(.leading, 16)
        .padding(.trailing, c.id == nil ? 16 : 4)
        .frame(height: c.id == nil ? 46 : 52)
        .glassEffect(.regular, in: .capsule)
        .padding(.top, 8)
        .accessibilityElement(children: .contain)
    }
}

// PC uygulama rengi yollamıyor: kimlikten sabit renk (maket paleti; her açılışta aynı, hashValue değil).
func uygulamaRengi(_ id: String) -> Color {
    let renkler: [UInt32] = [0xC96442, 0x2F7DE1, 0x1AA34A, 0x5B5BD6, 0xD99A1E, 0x1B3B6F, 0xD6455B]
    let i = id.unicodeScalars.reduce(0) { $0 + Int($1.value) } % renkler.count
    return Color(uiColor: UIColor(hex: renkler[i]))
}

// MARK: Ses kaydırıcısı (maket .cc)

// 54 pt, 18 köşe, mavi dolgu + simge + değer. PC yalnız ses tuşu bilir (+ / - / sessiz; Windows adımı 2):
// sürükleme genişliğin her %2'sinde bir tuş yollar. Simgeye dokun = sessiz. VoiceOver: yukarı/aşağı kaydır.
// ponytail: sürüklemede tuş başına bir istek; PC "seviye" kabul ederse tek isteğe iner.
struct SesKaydirici: View {
    let s: Ses
    @ObservedObject var k: Kumanda
    @State private var giden = 0   // bu sürüklemede yollanan adım
    @State private var vurus = 0
    @Environment(\.accessibilityReduceMotion) private var az

    private var oran: CGFloat { s.sessiz ? 0 : CGFloat(min(max(s.seviye ?? 0, 0), 100)) / 100 }
    private var deger: String { s.sessiz ? L("Sessiz") : (s.seviye.map { "\($0)" } ?? "–") }

    var body: some View {
        GeometryReader { g in
            ZStack(alignment: .leading) {
                T.dolgu
                T.vurgu.frame(width: g.size.width * oran)
                HStack(spacing: 0) {
                    Button { bas("sessiz") } label: {
                        Image(systemName: s.sessiz ? "speaker.slash.fill" : "speaker.wave.2.fill")
                            .font(.system(size: 18, weight: .medium))
                            .foregroundStyle(oran > 0.1 ? Color.white : T.murekkep)
                            .frame(width: 54, height: 54)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    Spacer(minLength: 8)
                    Text(deger)
                        .font(F.sayi.weight(.semibold))
                        .foregroundStyle(T.murekkep)
                        .contentTransition(.numericText())
                        .padding(.trailing, 16)
                }
            }
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 6)
                    .onChanged { v in
                        let adim = Int((v.translation.width / max(g.size.width, 1) * 50).rounded(.towardZero))
                        let fark = adim - giden
                        guard fark != 0 else { return }
                        giden = adim
                        vurus += 1
                        Task { for _ in 0..<abs(fark) { await k.ses(fark > 0 ? "+" : "-") } }
                    }
                    .onEnded { _ in giden = 0 }
            )
        }
        .frame(height: 54)
        .clipShape(RoundedRectangle(cornerRadius: 18, style: .continuous))
        .animation(az ? nil : H.yay, value: s)
        .sensoryFeedback(.selection, trigger: vurus)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(L("Ses"))
        .accessibilityValue(deger)
        .accessibilityAdjustableAction { yon in
            switch yon {
            case .increment: bas("+")
            case .decrement: bas("-")
            @unknown default: break
            }
        }
        .accessibilityAction(named: L("Sessiz")) { bas("sessiz") }
    }

    private func bas(_ islem: String) {
        vurus += 1
        Task { await k.ses(islem) }
    }
}

// MARK: Kumanda ağ yaşamı

// Ana'ya bağlı: PC sekmesi görünürken ya da tanı açıkken (ve uygulama öndeyken, akış kapalıyken) arar; değilse durur.
struct KumandaYasami: ViewModifier {
    @ObservedObject var bulucu: Bulucu
    @ObservedObject var k: Kumanda
    let etkin: Bool
    @Binding var araniyor: Bool
    @State private var sonKesif = Date.distantPast

    func body(content: Content) -> some View {
        content
            .task(id: etkin) {
                // Görünmezken istek atılmaz. Bulucu Göz'le ortak (v2: tek uç), burada durdurulmaz.
                guard etkin else { return }
                k.taban = bulucu.taban
                if bulucu.taban != nil { await k.yenile() }
                araniyor = true
                _ = await bulucu.bekle(3)
                araniyor = false
            }
            .onChange(of: bulucu.taban) { _, t in
                k.taban = t
                if t != nil, etkin { Task { await k.yenile() } }
            }
            // İstek ağdan düştü: adres bayatlamış olabilir (USB takıldı/çıktı), yeniden keşfet.
            .onChange(of: k.kopma) { _, _ in
                guard etkin, Date().timeIntervalSince(sonKesif) > 5 else { return }   // döngüye girmesin
                sonKesif = Date()
                bulucu.yeniden()
            }
    }
}

// MARK: Güç düğmesi

struct GucDugme: View {
    let e: Eylem
    @ObservedObject var k: Kumanda
    @State private var dolum: CGFloat = 0
    @State private var basili = false
    @State private var vurus = 0
    @State private var tamam = 0
    @State private var soru = false
    @Environment(\.accessibilityReduceMotion) private var az

    private var onay: Bool { e.onay == true }

    var body: some View {
        Group {
            if onay {
                govde
                    .onLongPressGesture(minimumDuration: 1.2, perform: {
                        tamam += 1
                        calistir()
                    }, onPressingChanged: { p in
                        basili = p
                        if p {
                            vurus += 1
                            withAnimation(.linear(duration: 1.2)) { dolum = 1 }
                        } else {
                            withAnimation(.easeOut(duration: 0.3)) { dolum = 0 }
                        }
                    })
                    .accessibilityElement(children: .combine)
                    .accessibilityAddTraits(.isButton)
                    .accessibilityHint("Basılı tut")
                    .accessibilityAction { soru = true }   // VoiceOver basılı tutamaz: onay sorulur
                    .confirmationDialog(e.ad, isPresented: $soru, titleVisibility: .visible) {
                        Button(e.ad, role: .destructive) {
                            tamam += 1
                            calistir()
                        }
                        Button("Vazgeç", role: .cancel) {}
                    }
            } else {
                Button {
                    vurus += 1
                    calistir()
                } label: { govde }
                .buttonStyle(Bas(olcek: 0.94))
                .accessibilityElement(children: .combine)
            }
        }
        .sensoryFeedback(.impact(weight: .light), trigger: vurus)
        .sensoryFeedback(.impact(weight: .heavy), trigger: tamam)
    }

    private func calistir() {
        Task { await k.calistir(e) }
    }

    // Maket .pw: 60 pt dolgu daire, altında 12 pt ad; onaylı eylemde basılı tutma halkası kırmızı.
    private var govde: some View {
        VStack(spacing: 8) {
            ZStack {
                Circle().fill(T.dolgu)
                if onay {
                    Circle().trim(from: 0, to: dolum)
                        .stroke(T.tehlike, style: StrokeStyle(lineWidth: 3, lineCap: .round))
                        .rotationEffect(.degrees(-90))
                        .padding(-4)
                }
                if k.calisan.contains(e.id) {
                    Halka()
                } else {
                    Image(systemName: simgeAdi(e.simge))
                        .font(.system(size: 22))
                        .foregroundStyle(T.murekkep)
                }
            }
            .frame(width: 60, height: 60)
            .scaleEffect(basili && !az ? 0.93 : 1)
            .animation(H.yay, value: basili)
            Text(e.ad)
                .font(F.minik)
                .foregroundStyle(T.gumus).lineLimit(1).minimumScaleFactor(0.8)
        }
        .frame(maxWidth: .infinity)
        .contentShape(Rectangle())
    }
}

// MARK: Tanı (bağlantı)

// Ayarlar › Bağlantı tanısı (ve PC yokken sekmelerdeki kestirme) bu sayfayı iter.
struct TaniEkrani: View {
    @ObservedObject var bulucu: Bulucu
    @ObservedObject var k: Kumanda

    var body: some View {
        List {
            Section("Bonjour") {
                if bulucu.servisler.isEmpty { bos }
                ForEach(Array(bulucu.servisler.enumerated()), id: \.offset) { _, s in
                    Text(s).font(F.sayiAlt)
                }
            }
            Section("Adres") {
                if bulucu.denemeler.isEmpty { bos }
                ForEach(bulucu.denemeler) { d in
                    HStack(spacing: 10) {
                        Image(systemName: d.ok ? "checkmark.circle.fill" : "xmark.circle")
                            .foregroundStyle(d.ok ? T.yesil : T.tehlike)
                        Text(d.adres).font(F.sayiAlt)
                        Spacer(minLength: 8)
                        Text(d.sonuc).font(F.kod).foregroundStyle(T.gumus)
                    }
                }
            }
            Section("Kullanılan") {
                Text(bulucu.taban?.absoluteString ?? "—").font(F.sayiAlt)
            }
            Section("Son istek") {
                Text(k.sonIstek ?? "—").font(F.kod)
            }
            Section("TLS") {
                Label(Sabitleyici.uyumsuz ?? "—", systemImage: "lock.trianglebadge.exclamationmark")
                    .font(F.kod)
                    .accessibilityLabel("Kimlik uyuşmayan adres")
            }
        }
        .zeminli()
        .navigationTitle("Tanı")
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .topBarTrailing) {
                Button { bulucu.yeniden() } label: { Image(systemName: "arrow.clockwise") }
                    .accessibilityLabel("Yeniden ara")
            }
        }
    }

    private var bos: some View { Text("—").foregroundStyle(T.gumus) }
}

// PC bilinmeyen SF Symbol adı yollarsa boş kalmasın.
func simgeAdi(_ s: String) -> String {
    UIImage(systemName: s) == nil ? "app" : s
}
