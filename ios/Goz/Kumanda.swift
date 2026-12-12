import SwiftUI

// MARK: PC (Kumanda)

// PC sekmesi: kumanda. Bulucu ve Kumanda Ana'da yaşar (Ayarlar'daki tanı her sekmeden açılır); ağ yaşamı KumandaYasami'nda.
struct KumandaEkrani: View {
    @ObservedObject var bulucu: Bulucu
    @ObservedObject var k: Kumanda
    let araniyor: Bool
    @EnvironmentObject private var esles: EslesDurumu
    @State private var vurus = 0
    @Environment(\.accessibilityReduceMotion) private var az
    @Environment(\.openURL) private var url

    private var eylemler: [Eylem] { k.durum?.eylemler ?? [] }
    private var one: Eylem? { eylemler.first { $0.tur == "uygulama" && $0.one == true } }
    private var uygulamalar: [Eylem] { eylemler.filter { $0.tur == "uygulama" && $0.one != true } }
    private var guc: [Eylem] { eylemler.filter { $0.tur == "guc" } }
    private var duzenIzni: Bool { Demo.acik || k.durum?.izinler?.contains("deck_duzen") == true }
    private var acikSayi: Int { eylemler.filter { $0.tur == "uygulama" && $0.acik == true }.count }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    if esles.hazir != nil, let t = bulucu.taban { GostergeKarti(taban: t).padding(.top, 10) }   // Gosterge.swift
                    dal
                    UyandirSatiri(taban: bulucu.taban)   // Uyandir.swift: Wake-on-LAN
                }
                .padding(.horizontal, 20)
                .padding(.bottom, 24)
            }
            .zeminli()
            .navigationTitle(bulucu.taban == nil ? "PC" : (k.durum?.ad ?? esles.kayit?.ad ?? bulucu.ad ?? "PC"))
            .navigationSubtitle(bulucu.taban == nil ? L("Bağlı değil") : (k.gecikme.map { "Wi-Fi · \($0) ms" } ?? "Wi-Fi"))
            .refreshable {
                if bulucu.taban == nil {
                    bulucu.yeniden()
                    _ = await bulucu.bekle(2)
                }
                await k.yenile()
            }
            .toolbar {   // tek blok: Ayarlar en sonda; Çaldır taşma menüsünde (.secondaryAction)
                EkranKaresiDugmesi(k: k)
                DokunmatikDugmesi(k: k)
                PanoDugmesi(k: k)
                CaldirDugmesi(k: k)
                AyarlarDugmesi()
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
        .animation(az ? Animation.default : .spring(duration: 0.45, bounce: 0.3), value: k.kapsul)
        .sensoryFeedback(.impact(weight: .light), trigger: vurus)
    }

    @ViewBuilder private var dal: some View {
        if esles.hazir == nil {
            EslesYok().padding(.top, 24)
        } else if bulucu.taban == nil {
            if araniyor {
                Halka().frame(maxWidth: .infinity).padding(.vertical, 40)
            } else {
                PCYok { bulucu.yeniden() }.padding(.top, 24)
            }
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
        if let o = one { kahraman(o).padding(.top, 10) }
        if let dk = k.deck {
            // ızgara "Aç" kutularının yerini alır (uygulamalar ızgarada tuş olarak durur)
            DeckIzgara(k: k, deck: dk, duzen: duzenIzni).padding(.top, 18)
        } else if !uygulamalar.isEmpty {
            Etiket(metin: "Aç", sag: String(localized: "\(acikSayi) açık"))
                .padding(.horizontal, 4).padding(.top, 18).padding(.bottom, 8)
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 10), count: 3), spacing: 10) {
                ForEach(uygulamalar) { kutu($0) }
            }
        }
        if let s = k.durum?.ses {
            Etiket(metin: "Ses")
                .padding(.horizontal, 4).padding(.top, 18).padding(.bottom, 8)
            sesSatiri(s)
        }
        if !guc.isEmpty {
            Etiket(metin: "Güç")
                .padding(.horizontal, 4).padding(.top, 18).padding(.bottom, 8)
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), spacing: 10), count: 4), spacing: 10) {
                ForEach(guc) { GucDugme(e: $0, k: k) }
            }
        }
    }

    private func kahraman(_ o: Eylem) -> some View {
        let mesgul = k.calisan.contains(o.id)
        return Button {
            vurus += 1
            Task {
                await k.calistir(o)
                if let s = o.telefon, let u = URL(string: s) { url(u) }
            }
        } label: {
            HStack(spacing: 14) {
                Image(systemName: simgeAdi(o.simge))
                    .font(.system(size: 24))
                    .foregroundStyle(T.kartYazi)
                    .frame(width: 48, height: 48)
                    .background(T.kartYazi.opacity(0.12), in: RoundedRectangle(cornerRadius: 14, style: .continuous))
                VStack(alignment: .leading, spacing: 6) {
                    Text(o.ad).font(F.levha).lineLimit(1).minimumScaleFactor(0.7)
                    if let alt = kahramanAlt(o) {
                        Text(alt)
                            .font(F.dip)
                            .opacity(0.6)
                    }
                }
                Spacer(minLength: 8)
                ZStack {
                    Circle().fill(T.kirmizi)
                    if mesgul {
                        ProgressView().tint(.white)
                    } else {
                        Image(systemName: "arrow.up.right").font(.system(size: 17, weight: .semibold))
                    }
                }
                .foregroundStyle(.white)
                .frame(width: 40, height: 40)
            }
            .foregroundStyle(T.kartYazi)
            .padding(.horizontal, 18).padding(.vertical, 16)
            .background(T.kart, in: RoundedRectangle(cornerRadius: 24, style: .continuous))
        }
        .buttonStyle(Bas(olcek: 0.98))
        .disabled(mesgul)
        .accessibilityLabel(o.ad)
        .accessibilityValue(o.acik == true ? L("Açık") : "")
    }

    private func kahramanAlt(_ o: Eylem) -> String? {
        let acik: Bool = o.acik == true
        if o.telefon == nil { return acik ? L("Açık") : nil }
        return acik ? L("Açık · telefondan yaz") : L("Telefondan yaz")
    }

    private func kutu(_ e: Eylem) -> some View {
        let mesgul = k.calisan.contains(e.id)
        return Button {
            vurus += 1
            Task { await k.calistir(e) }
        } label: {
            Color.clear
                .aspectRatio(1.25, contentMode: .fit)
                .overlay {
                    VStack(spacing: 10) {
                        Image(systemName: simgeAdi(e.simge)).font(.system(size: 26, weight: .light))
                        Text(e.ad).font(F.altKalin).lineLimit(1).minimumScaleFactor(0.8)
                    }
                    .foregroundStyle(T.murekkep)
                    .padding(.horizontal, 6)
                }
                .overlay(alignment: .topTrailing) {
                    if e.acik == true {
                        Circle().fill(T.murekkep).frame(width: 6, height: 6).padding(11)
                    }
                }
                .kagit(20)
                .overlay {
                    if mesgul {
                        RoundedRectangle(cornerRadius: 20, style: .continuous).fill(T.yuzey.opacity(0.8))
                        Halka()
                    }
                }
        }
        .buttonStyle(Bas())
        .disabled(mesgul)
        .accessibilityLabel(e.ad)
        .accessibilityValue(mesgul ? L("Açılıyor") : (e.acik == true ? L("Açık") : ""))
    }

    private func sesSatiri(_ s: Ses) -> some View {
        HStack(spacing: 6) {
            sesDugme("minus", "-", "Sesi azalt")
            Button {
                vurus += 1
                Task { await k.ses("sessiz") }
            } label: {
                GeometryReader { g in
                    ZStack(alignment: .leading) {
                        T.yuzey2
                        T.murekkep.opacity(0.12)
                            .frame(width: s.sessiz ? 0 : g.size.width * CGFloat(min(max(s.seviye ?? 0, 0), 100)) / 100)
                        HStack(spacing: 8) {
                            Image(systemName: s.sessiz ? "speaker.slash" : "speaker.wave.2").font(.system(size: 14))
                            if s.sessiz {
                                Text("Sessiz")
                            } else if let v = s.seviye {
                                Text("\(v)").contentTransition(.numericText())
                            }
                        }
                        .font(F.mono(13, .subheadline, orta: true))
                        .foregroundStyle(T.murekkep)
                        .frame(maxWidth: .infinity)
                    }
                }
                .frame(height: 48)
                .clipShape(RoundedRectangle(cornerRadius: 16, style: .continuous))
            }
            .buttonStyle(.plain)
            .animation(az ? nil : .smooth(duration: 0.25), value: s)
            .accessibilityLabel("Sessiz")
            .accessibilityValue(s.sessiz ? L("Açık") : (s.seviye.map { String(localized: "Ses \($0)") } ?? ""))
            sesDugme("plus", "+", "Sesi artır")
        }
        .padding(6)
        .kagit(22)
    }

    private func sesDugme(_ simge: String, _ islem: String, _ etiket: String) -> some View {
        Button {
            vurus += 1
            Task { await k.ses(islem) }
        } label: {
            Image(systemName: simge)
                .font(.system(size: 18, weight: .medium))
                .foregroundStyle(T.murekkep)
                .frame(width: 48, height: 48)
                .contentShape(Rectangle())
        }
        .buttonStyle(Bas(olcek: 0.9))
        .accessibilityLabel(L(etiket))
    }

    private func kapsul(_ c: Kumanda.Kapsul) -> some View {
        HStack(spacing: 10) {
            if c.id == nil {
                Image(systemName: c.ok ? "checkmark" : "exclamationmark")
                    .font(.system(size: 11, weight: .bold))
                    .foregroundStyle(.white)
                    .frame(width: 22, height: 22)
                    .background(c.ok ? T.murekkep : T.gumus, in: Circle())
            }
            Text(c.metin).font(F.altKalin).foregroundStyle(T.murekkep).lineLimit(1)
            if c.id != nil {
                Text("\(c.kalan)")
                    .font(F.mono(13, .subheadline, orta: true)).foregroundStyle(T.kirmizi)
                    .contentTransition(.numericText(countsDown: true))
                Button {
                    vurus += 1
                    Task { await k.vazgec() }
                } label: {
                    Text("Vazgeç")
                        .font(F.altKalin)
                        .foregroundStyle(T.zemin)
                        .padding(.horizontal, 14)
                        .frame(height: 44)
                        .background(T.murekkep, in: Capsule())
                }
                .buttonStyle(Bas())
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

    private var govde: some View {
        VStack(spacing: 8) {
            ZStack {
                Circle().fill(T.yuzey)
                Circle().strokeBorder(T.cizgi, lineWidth: 1)
                if onay {
                    Circle().trim(from: 0, to: dolum)
                        .stroke(T.kirmizi, style: StrokeStyle(lineWidth: 3, lineCap: .round))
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
            .frame(width: 64, height: 64)
            .scaleEffect(basili && !az ? 0.94 : 1)
            .animation(.easeOut(duration: 0.15), value: basili)
            Text(e.ad)
                .font(F.geist(11.5, .regular, .caption))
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
                            .foregroundStyle(d.ok ? T.murekkep : T.kirmizi)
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
