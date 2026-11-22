import SwiftUI
import UIKit

// İkinci ekran (eski Flux uygulaması). Ana'daki kapakta yatay açılır (Temsilci.yon = .landscape).
// Oturum ekranla yaşar: açılınca 5200 + Bonjour başlar, kapanınca hepsi durur.

private enum FluxTon {
    static let zemin = Color(red: 6 / 255, green: 6 / 255, blue: 8 / 255)
    static let ikincil = Color(red: 235 / 255, green: 235 / 255, blue: 245 / 255).opacity(0.62)
    static let yesil = Color(red: 52 / 255, green: 199 / 255, blue: 89 / 255)
    static let kirmizi = Color(red: 1, green: 105 / 255, blue: 97 / 255)
    static let serit = Gradient(colors: [
        Color(red: 1, green: 233 / 255, blue: 199 / 255),
        Color(red: 207 / 255, green: 224 / 255, blue: 1),
        Color(red: 230 / 255, green: 220 / 255, blue: 1),
    ])
    /// Tasarımdaki cubic-bezier(0.32, 0.72, 0, 1).
    static let kay = Animation.timingCurve(0.32, 0.72, 0, 1, duration: 0.42)
    static let yay = Animation.spring(duration: 0.5, bounce: 0.16)
}

struct FluxEkrani: View {
    @Environment(\.dismiss) private var kapat
    // Oturum kapak açılınca kurulur; init'te ağ yok, dinleyici onAppear'da başlar.
    @StateObject private var s = FluxSession()
    @Namespace private var ns
    @State private var kapsulGizli = false

    private enum Evre { case bekle, baglan, akis }
    private var evre: Evre { s.mod == nil ? .bekle : (s.goruntu ? .akis : .baglan) }

    var body: some View {
        GeometryReader { g in
            let d = s.aci != 0
            let yan = max(g.safeAreaInsets.leading, g.safeAreaInsets.trailing)
            let ust = d ? max(yan, 44) + 6 : 14
            // Dikeyde video ve arayüz yatay pencere içinde aynı animasyonla döner (PROTOKOL.md "Yön").
            ZStack {
                dondur(FluxVideoHost(view: s.video), g, d)
                // Gizli tutamak dikeyde Dynamic Island'ın altında kalmasın.
                dondur(arayuz(ust: ust, gizliUst: d ? ust - 8 : 6, sol: max(40, yan + 8), sag: d ? 16 : max(40, yan + 8)), g, d)
            }
        }
        .ignoresSafeArea()
        .background(Color.black)
        .animation(.spring(duration: 0.6, bounce: 0.14), value: evre)
        .animation(.spring(duration: 0.55, bounce: 0.1), value: s.aci)
        .onChange(of: s.mod != nil) { _, bagli in
            UIApplication.shared.isIdleTimerDisabled = bagli
        }
        .onAppear { s.basla() }
        .onDisappear {
            s.durdur()
            UIApplication.shared.isIdleTimerDisabled = false
        }
        .preferredColorScheme(.dark)
        .statusBarHidden()
        .persistentSystemOverlays(.hidden)
    }

    /// Bekleme/bağlanmada hep, akışta kapsül görünürken (videoya dokununca) görünür; panel açıkken gizli.
    private var kapatGorunur: Bool { evre != .akis || (!kapsulGizli && !s.panel) }

    private func kapatDugmesi(ust: CGFloat, sag: CGFloat) -> some View {
        ZStack {
            if kapatGorunur {
                Button {
                    s.durdur()
                    kapat()
                } label: {
                    Image(systemName: "xmark").font(.body.weight(.semibold))
                }
                .buttonStyle(.glass)
                .buttonBorderShape(.circle)
                .controlSize(.large)
                .accessibilityLabel("Kapat")
                .transition(.opacity)
            }
        }
        .animation(FluxTon.yay, value: kapatGorunur)
        .padding(.top, ust)
        .padding(.trailing, sag)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
    }

    private func dondur(_ v: some View, _ g: GeometryProxy, _ d: Bool) -> some View {
        v.frame(width: d ? g.size.height : g.size.width,
                height: d ? g.size.width : g.size.height)
            .rotationEffect(.degrees(s.aci))
            .frame(width: g.size.width, height: g.size.height)
    }

    @ViewBuilder private func arayuz(ust: CGFloat, gizliUst: CGFloat, sol: CGFloat, sag: CGFloat) -> some View {
        ZStack(alignment: .top) {
            if evre != .akis {
                FluxSerit(tam: evre == .bekle ? 0 : 1)
                    .transition(.opacity)
            }
            if evre == .akis && s.panel {
                Rectangle()
                    .fill(.ultraThinMaterial)
                    .opacity(0.45)
                    .overlay(Color.black.opacity(0.22))
                    .contentShape(Rectangle())
                    .onTapGesture { s.panel = false }
                    .transition(.opacity)
            }
            if evre == .bekle {
                Text("İkinci ekran")
                    .font(F.geist(15, .semibold))
                    .foregroundStyle(Color.white.opacity(0.62))
                    .padding(.leading, sol)
                    .padding(.top, 28)
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                    .transition(.opacity)
                if s.izinYok {
                    Text("Wi-Fi için yerel ağ izni gerekli: Ayarlar › Helm")
                        .font(F.geist(13, .regular, .subheadline))
                        .foregroundStyle(FluxTon.ikincil)
                        .padding(.bottom, 24)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .bottom)
                        .transition(.opacity)
                }
            }
            GlassEffectContainer(spacing: 24) {
                switch evre {
                case .bekle:
                    FluxBeklePill(kod: s.kod)
                        .glassEffect(.regular, in: .capsule)
                        .glassEffectID("kapsul", in: ns)
                        .padding(.leading, 140)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                case .baglan:
                    Text("Bağlanıyor")
                        .font(F.geist(17, .semibold, .headline))
                        .foregroundStyle(.white)
                        .padding(.horizontal, 22)
                        .padding(.vertical, 14)
                        .glassEffect(.regular, in: .capsule)
                        .glassEffectID("kapsul", in: ns)
                        .padding(.top, ust + 38)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                case .akis:
                    FluxKapsul(s: s, o: s.olcum, ns: ns, ust: ust, gizliUst: gizliUst, gizli: $kapsulGizli)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
                }
            }
            kapatDugmesi(ust: ust, sag: sag)
        }
    }
}

struct FluxVideoHost: UIViewRepresentable {
    let view: FluxVideoView
    func makeUIView(context: Context) -> FluxVideoView { view }
    func updateUIView(_ uiView: FluxVideoView, context: Context) {}
}

// MARK: Şerit (video dışı her ekranın zemini)

/// PlayStation menüsü gibi yavaşça akan ışık şeridi: yarı saydam bant, keskin parlak üst kenar,
/// daha soluk alt kenar ve iki ince çizgi. Dalgalar 422 pt periyotlu; kaydırma dikişsiz döner.
struct FluxSerit: View {
    /// 0: bekleme (sağa doğru söner), 1: iki uçta söner.
    var tam: Double
    @Environment(\.accessibilityReduceMotion) private var sabit

    var body: some View {
        TimelineView(.animation(minimumInterval: 1.0 / 30, paused: sabit)) { tl in
            let z = sabit ? 0 : tl.date.timeIntervalSinceReferenceDate
            Canvas { ctx, size in FluxSerit.ciz(ctx, size, z) }
        }
        .mask(FluxSolma(t: tam))
        .background(FluxTon.zemin)
        .ignoresSafeArea()
        .accessibilityHidden(true)
    }

    private static let periyot: CGFloat = 422
    private static let bas: CGFloat = -844

    /// Tasarımdaki "q 106 -a 211 0 t 211 0 ..." dalgası: her yarım periyotta kontrol noktası yön değiştirir.
    private static func dalga(_ p: inout Path, _ y: CGFloat, _ a: CGFloat, _ n: Int, geri: Bool = false) {
        let yarim = periyot / 2
        let sira = geri ? Array((0..<n).reversed()) : Array(0..<n)
        for i in sira {
            let x = bas + CGFloat(i) * yarim
            p.addQuadCurve(to: CGPoint(x: geri ? x : x + yarim, y: y),
                           control: CGPoint(x: x + yarim / 2, y: y + (i % 2 == 0 ? -a : a)))
        }
    }

    private static func cizgi(_ y: CGFloat, _ a: CGFloat, _ n: Int) -> Path {
        var p = Path()
        p.move(to: CGPoint(x: bas, y: y))
        dalga(&p, y, a, n)
        return p
    }

    private static func ciz(_ ctx: GraphicsContext, _ size: CGSize, _ z: Double) {
        let n = Int(((size.width - bas + periyot) / (periyot / 2)).rounded(.up))
        let dy = size.height / 2 - 195 // tasarım 390 pt yükseklikte

        func kay(_ sure: Double, _ ters: Bool) -> CGFloat {
            let f = (z / sure).truncatingRemainder(dividingBy: 1)
            return CGFloat(ters ? 1 - f : f) * periyot
        }
        func sal(_ sure: Double) -> CGFloat { CGFloat(-6 * cos(2 * Double.pi * z / sure)) }
        func boya(_ p: Path, _ x: CGFloat, _ y: CGFloat, _ op: Double, _ kalinlik: CGFloat?) {
            var c = ctx
            c.translateBy(x: x, y: y)
            c.opacity = op
            // Renk ekrana sabit; şekil altından akar.
            let s = GraphicsContext.Shading.linearGradient(
                FluxTon.serit, startPoint: CGPoint(x: -x, y: 0), endPoint: CGPoint(x: size.width - x, y: 0))
            if let k = kalinlik { c.stroke(p, with: s, lineWidth: k) } else { c.fill(p, with: s) }
        }

        // Bant: üst kenar 200 (a 46), alt kenar 236 (a 34); 22 sn akış, 9 sn salınım.
        var bant = Path()
        bant.move(to: CGPoint(x: bas, y: 200))
        dalga(&bant, 200, 46, n)
        bant.addLine(to: CGPoint(x: bas + CGFloat(n) * periyot / 2, y: 236))
        dalga(&bant, 236, 34, n, geri: true)
        bant.closeSubpath()
        let ax = kay(22, false), ay = dy + sal(9)
        boya(bant, ax, ay, 0.16, nil)
        boya(cizgi(200, 46, n), ax, ay, 0.95, 1.4)
        boya(cizgi(236, 34, n), ax, ay, 0.6, 0.8)
        // İnce çizgiler: 31 sn ters ve 44 sn akış, 13 sn salınım.
        boya(cizgi(232, 34, n), kay(31, true), dy + sal(13), 0.55, 1)
        boya(cizgi(244, 24, n), kay(44, false), dy + sal(13), 0.4, 0.8)
    }
}

/// Yatay solma maskesi; bekleme -> bağlanma geçişinde yumuşakça değişir.
struct FluxSolma: View, Animatable {
    var t: Double
    var animatableData: Double {
        get { t }
        set { t = newValue }
    }

    private func k(_ a: Double, _ b: Double) -> Double { a + (b - a) * t }

    var body: some View {
        LinearGradient(stops: [
            .init(color: .white.opacity(k(1, 0)), location: 0),
            .init(color: .white.opacity(k(0.85, 1)), location: k(0.3, 0.15)),
            .init(color: .white.opacity(k(0, 1)), location: k(0.6, 0.85)),
            .init(color: .white.opacity(0), location: 1),
        ], startPoint: .leading, endPoint: .trailing)
    }
}

// MARK: Bekleme

/// Fiş ikonu (tasarımdaki 64'lük SVG yolu).
struct FluxFis: Shape {
    func path(in r: CGRect) -> Path {
        let s = r.width / 64
        func n(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: r.minX + x * s, y: r.minY + y * s) }
        var p = Path()
        p.move(to: n(24, 8)); p.addLine(to: n(24, 22))
        p.move(to: n(40, 8)); p.addLine(to: n(40, 22))
        p.move(to: n(18, 22)); p.addLine(to: n(46, 22)); p.addLine(to: n(46, 32))
        p.addRelativeArc(center: n(32, 32), radius: 14 * s, startAngle: .zero, delta: .degrees(180))
        p.closeSubpath()
        p.move(to: n(32, 46)); p.addLine(to: n(32, 56))
        return p
    }
}

struct FluxFisIkon: View {
    var renk: Color = .white
    var kalinlik: CGFloat = 1.25
    var body: some View {
        FluxFis()
            .stroke(renk, style: StrokeStyle(lineWidth: kalinlik, lineCap: .round, lineJoin: .round))
            .frame(width: 16, height: 16)
            .accessibilityHidden(true)
    }
}

struct FluxBeklePill: View {
    let kod: String

    var body: some View {
        HStack(spacing: 18) {
            HStack(spacing: 8) {
                FluxFisIkon()
                Text("Kablo").font(F.geist(14, .semibold, .subheadline))
            }
            Rectangle()
                .fill(Color.white.opacity(0.25))
                .frame(width: 0.5, height: 18)
            HStack(spacing: 8) {
                Image(systemName: "wifi").font(.system(size: 13, weight: .semibold))
                Text(verbatim: "\(kod.prefix(3)) \(kod.suffix(3))")
                    .font(F.mono(15, orta: true))
                    .tracking(1.2)
                    .accessibilityLabel("Bağlantı kodu \(kod)")
            }
        }
        .foregroundStyle(.white)
        .padding(.horizontal, 20)
        .frame(height: 44)
    }
}

// MARK: Yayında kapsülü

/// Üstte küçük cam kapsül; dokununca panele dönüşür, bir süre dokunulmazsa ince tutamağa çekilir.
struct FluxKapsul: View {
    @ObservedObject var s: FluxSession
    @ObservedObject var o: FluxOlcum
    let ns: Namespace.ID
    let ust: CGFloat
    let gizliUst: CGFloat
    /// Kapat düğmesi kapsülle birlikte görünsün diye durum ekranda tutulur.
    @Binding var gizli: Bool

    @State private var dokunus = 0
    @State private var hiz = 60.0
    @State private var suruyor = false

    private var acik: Bool { s.panel && !gizli }
    private var kose: CGFloat { gizli ? 3 : (acik ? 28 : 24) }

    var body: some View {
        VStack(spacing: 0) {
            Button {
                dokun()
                s.panel.toggle()
            } label: {
                baslik
            }
            .buttonStyle(.plain)
            .opacity(gizli ? 0 : 1)
            .accessibilityLabel("Panel")

            if acik {
                govde.transition(AnyTransition.asymmetric(
                    insertion: AnyTransition.opacity.combined(with: AnyTransition.offset(y: -8))
                        .animation(FluxTon.kay.delay(0.14)),
                    removal: AnyTransition.opacity.animation(.easeOut(duration: 0.12))))
            }
        }
        .frame(width: gizli ? 44 : (acik ? 340 : 200), height: gizli ? 6 : nil, alignment: .top)
        .clipShape(.rect(cornerRadius: kose, style: .continuous))
        .glassEffect(.regular.tint(Color.black.opacity(0.18)).interactive(),
                     in: .rect(cornerRadius: kose, style: .continuous))
        .glassEffectID("kapsul", in: ns)
        .overlay(alignment: .top) {
            if gizli {
                Capsule()
                    .fill(Color.white.opacity(0.45))
                    .frame(width: 44, height: 5)
                    .frame(width: 160, height: 40, alignment: .top)
                    .contentShape(Rectangle())
                    .onTapGesture {
                        gizli = false
                        dokun()
                    }
                    .accessibilityLabel("Kapsülü göster")
                    .accessibilityAddTraits(.isButton)
            }
        }
        .padding(.top, gizli ? gizliUst : ust)
        .animation(FluxTon.yay, value: acik)
        .animation(FluxTon.yay, value: gizli)
        .task(id: dokunus) {
            try? await Task.sleep(for: .seconds(4))
            guard !Task.isCancelled, !s.panel, !suruyor else { return }
            gizli = true
        }
        .onChange(of: s.panel) { _, _ in
            gizli = false
            dokun()
        }
        // Videoya dokunuş yalnız kapsülü gizler/gösterir; panel kapsüle dokununca açılır.
        .onChange(of: s.kapsulDokun) { _, _ in
            guard !s.panel else { return }
            gizli.toggle()
            if !gizli { dokun() }
        }
        .onChange(of: s.ayar.rate) { _, r in
            if !suruyor { hiz = Double(r) }
        }
        .onAppear {
            gizli = false   // her yeni akışta kapsül görünür başlar (eskiden @State ile sıfırlanırdı)
            hiz = Double(s.ayar.rate)
        }
    }

    private func dokun() { dokunus &+= 1 }

    private var baslik: some View {
        HStack(spacing: 14) {
            if s.mod == .usb {
                FluxFisIkon(renk: FluxTon.yesil, kalinlik: 1.5)
            } else {
                Image(systemName: "wifi").font(.system(size: 13, weight: .semibold))
            }
            Text(verbatim: o.gecikme.map { "\($0) ms" } ?? "– ms")
                .font(F.mono(15, orta: true))
            Text(verbatim: "\(o.pcFps ?? o.fps) Hz")
                .font(F.mono(15))
                .foregroundStyle(Color.white.opacity(0.7))
            Image(systemName: "chevron.down")
                .font(.system(size: 11, weight: .semibold))
                .foregroundStyle(Color.white.opacity(0.7))
                .rotationEffect(.degrees(acik ? 180 : 0))
                .animation(FluxTon.kay, value: acik)
        }
        .foregroundStyle(.white)
        .frame(maxWidth: .infinity)
        .frame(height: 48)
        .contentShape(Rectangle())
    }

    private var govde: some View {
        VStack(spacing: 16) {
            HStack {
                FluxEtiket(metin: "Yön")
                Spacer()
                FluxSecim(sayi: 2, genislik: 120, yukseklik: 32, secili: s.ayar.rot, sec: { i in
                    dokun()
                    s.ayarla(rot: i)
                }) { i in
                    RoundedRectangle(cornerRadius: 2.5, style: .continuous)
                        .stroke(Color.white, lineWidth: 1.3)
                        .frame(width: i == 0 ? 18 : 10, height: i == 0 ? 10 : 18)
                        .accessibilityLabel(i == 0 ? "Yatay" : "Dikey")
                }
            }
            VStack(spacing: 8) {
                HStack {
                    FluxEtiket(metin: "Çözünürlük")
                    Spacer()
                    Text(verbatim: s.piksel(s.ayar.res))
                        .font(F.mono(13, .subheadline))
                        .contentTransition(.numericText())
                        .animation(FluxTon.kay, value: s.ayar.res)
                }
                FluxSecim(sayi: 3, genislik: 296, yukseklik: 34, secili: s.ayar.res, sec: { i in
                    dokun()
                    s.ayarla(res: i)
                }) { i in
                    Text("Aa")
                        .font(F.geist([12, 15, 19][i], .semibold))
                        .accessibilityLabel(["Retina", "Dengeli", "Büyük yazı"][i])
                }
            }
            VStack(spacing: 6) {
                HStack {
                    FluxEtiket(metin: "Bit hızı")
                    Spacer()
                    Text(verbatim: "\(Int(hiz)) Mbps")
                        .font(F.mono(13, .subheadline))
                }
                Slider(value: $hiz, in: 10...150, step: 5, onEditingChanged: { surukleniyor in
                    suruyor = surukleniyor
                    dokun()
                    if !surukleniyor { s.ayarla(rate: Int(hiz)) }
                })
                .tint(.white)
                .accessibilityLabel("Bit hızı")
            }
            Button("Ayır") { s.kes() }
                .buttonStyle(.plain)
                .font(F.geist(14, .semibold, .subheadline))
                .foregroundStyle(FluxTon.kirmizi)
                .padding(.horizontal, 12)
                .padding(.vertical, 4)
        }
        .foregroundStyle(.white)
        .padding(.horizontal, 22)
        .padding(.top, 4)
        .padding(.bottom, 18)
    }
}

struct FluxEtiket: View {
    let metin: String
    var body: some View {
        Text(metin)
            .font(F.geist(13, .regular, .subheadline))
            .foregroundStyle(FluxTon.ikincil)
    }
}

/// Küçük bölmeli seçici; seçim hapı bölmeler arasında kayar.
struct FluxSecim<Icerik: View>: View {
    let sayi: Int
    let genislik: CGFloat
    let yukseklik: CGFloat
    let secili: Int
    let sec: (Int) -> Void
    @ViewBuilder let icerik: (Int) -> Icerik

    var body: some View {
        let w = (genislik - 6) / CGFloat(sayi)
        ZStack(alignment: .leading) {
            RoundedRectangle(cornerRadius: 9, style: .continuous)
                .fill(Color.white.opacity(0.2))
                .frame(width: w, height: yukseklik)
                .offset(x: CGFloat(min(max(secili, 0), sayi - 1)) * w)
            HStack(spacing: 0) {
                ForEach(0..<sayi, id: \.self) { i in
                    Button { sec(i) } label: {
                        icerik(i)
                            .frame(width: w, height: yukseklik)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(i == secili ? .isSelected : [])
                }
            }
        }
        .padding(3)
        .background(Color.white.opacity(0.07), in: .rect(cornerRadius: 12, style: .continuous))
        .animation(FluxTon.kay, value: secili)
    }
}
