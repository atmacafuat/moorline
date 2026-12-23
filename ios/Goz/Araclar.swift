import ReplayKit
import SwiftUI

// Yayın sekmesi (maket v3 "Yayın"): Ekran / Kamera / Ses yayını segmenti; Kamera yalnız `kamera` verilince
// (GozApp Kamera'yı ayrı sekmede tutarken segmentte iki kez görünmesin). Aç / Bağlan tam ekran akışı (Ana'daki kapak)
// başlatır; oturum, kamera ve dinleyici yalnız kapak açıkken yaşar. PC yokken de açılabilir (USB kendi yolundan bağlanır).

private enum YayinBolum: Hashable { case ekran, kamera, ses }

struct EkranSekmesi: View {
    let ac: () -> Void
    var kamera: (() -> Void)? = nil
    @EnvironmentObject private var depo: Depo
    @State private var bolum: YayinBolum = .ekran
    @State private var vurus = 0

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 14) {
                    Picker("Yayın", selection: $bolum) {
                        Text("Ekran").tag(YayinBolum.ekran)
                        if kamera != nil { Text("Kamera").tag(YayinBolum.kamera) }
                        Text("Ses yayını").tag(YayinBolum.ses)
                    }
                    .pickerStyle(.segmented)
                    .controlSize(.large)
                    switch bolum {
                    case .ekran: ekranBolumu
                    case .kamera: if let kamera { KameraIcerik(ac: kamera) }
                    case .ses: SesKarti()
                    }
                }
                .padding(.horizontal, 16)
                .padding(.top, 4)
                .padding(.bottom, 24)
            }
            .zeminli()
            .navigationTitle("Yayın")
            .navigationSubtitle("USB")   // ikinci ekran, kamera ve ses yayını yalnız kabloyla
            .toolbar { AyarlarDugmesi() }
            .ayarlarYolu()
        }
        .modifier(DikeyYenile())
        .sensoryFeedback(.impact(weight: .medium), trigger: vurus)
    }

    @ViewBuilder private var ekranBolumu: some View {
        YerlesimCizimi(ad: depo.pcAd ?? "PC")
        Button {
            vurus += 1
            ac()
        } label: {
            Label("İkinci ekranı aç", systemImage: "cable.connector")
        }
        .buttonStyle(.ana)
    }
}

// Ses yayını (kod adı Conch; HelmSes uzantısı, yalnız USB): kabuk + dalga + durum kartı, altında ana düğme.
// Düğme sistem yayın seçicisini açar (seçici görünmez, düğmesi tetiklenir); akarken "Durdur" aynı seçiciyle durdurur.
// Uzantı panoya "durum|unix|seviye" yazar (Kopru.ses, 4/sn). Yalnız ön planda okunur: akarken 0,25 sn, değilse 1 sn aralıkla.
private struct SesKarti: View {
    @Environment(\.scenePhase) private var evre
    @State private var durum = "kapali"
    @State private var seviye: Double = 0
    @State private var secici = SeciciKutu()

    var body: some View {
        let hal: ConchHal = durum == "usb" ? .bagli : (durum == "bekliyor" ? .bagliyor : .kapali)
        let acik: Bool = hal != .kapali
        VStack(spacing: 14) {
            VStack(spacing: 14) {
                ConchSahne(hal: hal, boy: 88)
                ConchDalga(seviye: hal == .bagli ? seviye : 0)
                    .frame(height: 28)
                    .padding(.horizontal, 24)
                HStack(spacing: 8) {
                    Text("Ses yayını")
                        .font(F.levha)
                        .foregroundStyle(T.murekkep)
                        .lineLimit(1)
                    SesDurumu(durum: durum)
                }
            }
            .frame(maxWidth: .infinity)
            .kartli()
            .accessibilityElement(children: .combine)
            Button { secici.ac() } label: {
                Label(L(acik ? "Durdur" : "Telefon sesini PC'de çal"), systemImage: acik ? "stop.fill" : "hifispeaker")
            }
            .buttonStyle(AnaDugmeStili(ikincil: acik))
            .background { YayinSecici(v: secici.v).frame(width: 1, height: 1).opacity(0.01).accessibilityHidden(true) }
        }
        .task(id: evre) {
            guard evre == .active else { return }
            while !Task.isCancelled {
                let (yeni, sv): (String, Double) = Self.oku()
                if yeni != durum { durum = yeni }
                if sv != seviye { seviye = sv }
                try? await Task.sleep(for: .milliseconds(yeni == "usb" ? 250 : 1000))
            }
        }
    }

    // "durum|unix saniye|seviye"; 6 sn'den eski ya da yoksa kapalı.
    private static func oku() -> (String, Double) {
        guard let s = Kopru.ses.string else { return ("kapali", 0) }
        let p = s.split(separator: "|")
        guard p.count >= 2, let t = Double(p[1]), Date().timeIntervalSince1970 - t < 6 else { return ("kapali", 0) }
        let sv: Double = p.count >= 3 ? min(1, max(0, Double(p[2]) ?? 0)) : 0
        return (String(p[0]), sv)
    }
}

private struct SesDurumu: View {
    let durum: String

    var body: some View {
        let simge: String
        let ad: String
        let renk: Color
        switch durum {
        case "usb": simge = "cable.connector"; ad = "USB"; renk = T.yesilYazi
        case "bekliyor": simge = "ellipsis"; ad = "Bekliyor"; renk = T.gumus
        default: simge = "speaker.slash"; ad = "Kapalı"; renk = T.ikincil
        }
        return Label(L(ad), systemImage: simge)
            .font(F.dip)
            .foregroundStyle(renk)
            .lineLimit(1).minimumScaleFactor(0.7)
            .contentTransition(.symbolEffect(.replace))
    }
}

// Sistem yayın seçicisi; yalnız HelmSes görünür (kimlik: uygulama kimliği + ".ses", yeniden imzada önek değişse de tutar).
// Görünüm SwiftUI düğmesinin arkasında durur; ac() seçicinin kendi düğmesini tetikler (iOS'ta resmi açma yolu yok).
@MainActor
private final class SeciciKutu {
    let v: RPSystemBroadcastPickerView = {
        let v = RPSystemBroadcastPickerView(frame: CGRect(x: 0, y: 0, width: 44, height: 44))
        v.preferredExtension = (Bundle.main.bundleIdentifier ?? "\(Kimlik.onek).goz") + ".ses"
        v.showsMicrophoneButton = false
        return v
    }()

    func ac() {
        func dugme(_ g: UIView) -> UIButton? {
            if let d = g as? UIButton { return d }
            for a in g.subviews { if let d = dugme(a) { return d } }
            return nil
        }
        dugme(v)?.sendActions(for: .allTouchEvents)
    }
}

private struct YayinSecici: UIViewRepresentable {
    let v: RPSystemBroadcastPickerView
    func makeUIView(context: Context) -> RPSystemBroadcastPickerView { v }
    func updateUIView(_ uiView: RPSystemBroadcastPickerView, context: Context) {}
}

// PC + yanında telefon (yerleşimi PC seçer; burada yalnız çizim). Maket .pcard içinde.
private struct YerlesimCizimi: View {
    let ad: String

    var body: some View {
        HStack(alignment: .center, spacing: 12) {
            VStack(spacing: 0) {
                RoundedRectangle(cornerRadius: 8, style: .continuous)
                    .strokeBorder(T.murekkep, lineWidth: 1.5)
                    .frame(width: 150, height: 96)
                    .overlay {
                        Text(ad)
                            .font(F.dip)
                            .foregroundStyle(T.gumus)
                            .lineLimit(1).minimumScaleFactor(0.6)
                            .padding(.horizontal, 10)
                    }
                Rectangle().fill(T.murekkep).frame(width: 1.5, height: 16)
                Capsule().fill(T.murekkep).frame(width: 46, height: 1.5)
            }
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .strokeBorder(T.vurgu, lineWidth: 1.5)
                .background(T.vurgu.opacity(0.12), in: RoundedRectangle(cornerRadius: 8, style: .continuous))
                .frame(width: 64, height: 32)
                .overlay { Capsule().fill(T.vurgu).frame(width: 18, height: 2) }
                .padding(.bottom, 17)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 14)
        .kartli()
        .accessibilityHidden(true)
    }
}

struct KameraSekmesi: View {
    let ac: () -> Void

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 14) { KameraIcerik(ac: ac) }
                    .padding(.horizontal, 16)
                    .padding(.top, 4)
                    .padding(.bottom, 24)
            }
            .zeminli()
            .navigationTitle("Kamera")
            .navigationSubtitle("USB")   // kamera yayını yalnız kabloyla
            .toolbar { AyarlarDugmesi() }
            .ayarlarYolu()
        }
        .modifier(DikeyYenile())
    }
}

// Kamera: vizör + "Webcam olarak aç" (Kamera sekmesi ve Yayın segmenti aynı içerik).
private struct KameraIcerik: View {
    let ac: () -> Void
    @State private var vurus = 0

    var body: some View {
        Vizor()
        Button {
            vurus += 1
            ac()
        } label: {
            Label("Webcam olarak aç", systemImage: "web.camera")
        }
        .buttonStyle(.ana)
        .sensoryFeedback(.impact(weight: .medium), trigger: vurus)
    }
}

// Vizör yeri: canlı görüntü kapakta (kamera yalnız orada açılır); burada üçte bir ızgaralı boş kadraj (4:3).
private struct Vizor: View {
    var body: some View {
        let sekil = RoundedRectangle(cornerRadius: 22, style: .continuous)
        let izgara = Canvas { c, s in
            var p = Path()
            for i in 1...2 {
                let x = s.width * CGFloat(i) / 3
                let y = s.height * CGFloat(i) / 3
                p.move(to: CGPoint(x: x, y: 0))
                p.addLine(to: CGPoint(x: x, y: s.height))
                p.move(to: CGPoint(x: 0, y: y))
                p.addLine(to: CGPoint(x: s.width, y: y))
            }
            c.stroke(p, with: .color(.white.opacity(0.07)), lineWidth: 1)
        }
        let simge = Image(systemName: "camera")
            .font(.system(size: 44, weight: .light))
            .foregroundStyle(.white.opacity(0.8))
        return sekil
            .fill(T.film)
            .aspectRatio(4.0 / 3.0, contentMode: .fit)
            .overlay { izgara }
            .overlay { simge }
            .clipShape(sekil)
            .accessibilityHidden(true)
    }
}

// PC sekmesinin boş durumu: yeniden ara + tanı (eşleşme yoksa EslesYok).
struct PCYok: View {
    let ara: () -> Void
    @EnvironmentObject private var esles: EslesDurumu

    var body: some View {
        if esles.hazir == nil {
            EslesYok()
        } else {
            bos
        }
    }

    private var bos: some View {
        VStack(spacing: 12) {
            UyariBlogu(baslik: "PC yok", eylem: ara)
            NavigationLink(value: Yol.tani) {
                Label("Tanı", systemImage: "stethoscope")
            }
            .buttonStyle(.hapIkincil)
        }
    }
}

// Yatay kapak (İkinci ekran) kapanınca dikeye dönen yığın büyük başlığı küçük, kaydırmayı kaymış bırakıyordu:
// yataydan dikeye geçişte gezinme yığını yeniden kurulur (dışarıdaki durum yerinde kalır).
struct DikeyYenile: ViewModifier {
    @State private var yigin = 0

    func body(content: Content) -> some View {
        content
            .id(yigin)
            .onGeometryChange(for: Bool.self) { $0.size.width > $0.size.height } action: { eski, yeni in
                if eski && !yeni { yigin += 1 }
            }
    }
}
