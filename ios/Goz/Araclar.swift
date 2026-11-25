import ReplayKit
import SwiftUI

// Ekran ve Kamera sekmeleri: hazırlık görünümü. Aç / Bağlan tam ekran akışı (Ana'daki kapak) başlatır;
// oturum, kamera ve dinleyici yalnız kapak açıkken yaşar. PC yokken de açılabilir (USB kendi yolundan bağlanır).

struct EkranSekmesi: View {
    let ac: () -> Void
    @EnvironmentObject private var depo: Depo
    @State private var vurus = 0

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 24) {
                    YerlesimCizimi(ad: depo.pcAd ?? "PC")
                    Button {
                        vurus += 1
                        ac()
                    } label: {
                        VStack(spacing: 10) {
                            Image(systemName: "power")
                                .font(.system(size: 30, weight: .medium))
                                .frame(width: 88, height: 88)
                                .background(T.yuzey, in: Circle())
                                .overlay(Circle().strokeBorder(T.cizgi, lineWidth: 1))
                            Text("Aç")
                                .font(F.bolum)
                                .lineLimit(1).minimumScaleFactor(0.7)
                        }
                        .foregroundStyle(T.murekkep)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(Bas(olcek: 0.94))
                    .accessibilityLabel("İkinci ekranı aç")
                    SesKarti()
                    if depo.taban == nil { PCYokSerit() }
                }
                .padding(.horizontal, 20)
                .padding(.top, 8)
                .padding(.bottom, 24)
            }
            .zeminli()
            .navigationTitle("Ekran")
            .navigationSubtitle(depo.taban == nil ? L("PC yok") : (depo.pcAd ?? L("Bağlı")))
            .toolbar { AyarlarDugmesi() }
            .ayarlarYolu()
        }
        .modifier(DikeyYenile())
        .sensoryFeedback(.impact(weight: .medium), trigger: vurus)
    }
}

// Conch ses yayını (HelmSes uzantısı, yalnız USB): kabuk + dalga + durum + sistem seçici. Uzantı panoya
// "durum|unix|seviye" yazar (Kopru.ses, 4/sn). Yalnız ön planda okunur: akarken 0,25 sn, değilse 1 sn aralıkla.
private struct SesKarti: View {
    @Environment(\.scenePhase) private var evre
    @State private var durum = "kapali"
    @State private var seviye: Double = 0

    var body: some View {
        let hal: ConchHal = durum == "usb" ? .bagli : (durum == "bekliyor" ? .bagliyor : .kapali)
        HStack(spacing: 14) {
            ConchSahne(hal: hal, boy: 56)
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 10) {
                    Text("Conch")
                        .font(F.levha)
                        .foregroundStyle(T.murekkep)
                        .lineLimit(1)
                    ConchDalga(seviye: hal == .bagli ? seviye : 0)
                        .frame(height: 18)
                }
                SesDurumu(durum: durum)
            }
            Spacer(minLength: 8)
            YayinSecici()
                .frame(width: 52, height: 52)
                .background(T.yuzey2, in: Circle())
                .accessibilityLabel("Ses yayını")
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 12)
        .kagit(20)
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
        case "usb": simge = "cable.connector"; ad = "USB"; renk = T.murekkep
        case "bekliyor": simge = "ellipsis"; ad = "Bekliyor"; renk = T.gumus
        default: simge = "speaker.slash"; ad = "Kapalı"; renk = T.ikincil
        }
        return Label(L(ad), systemImage: simge)
            .font(F.kod)
            .foregroundStyle(renk)
            .lineLimit(1).minimumScaleFactor(0.7)
            .contentTransition(.symbolEffect(.replace))
    }
}

// Sistem yayın seçicisi; yalnız HelmSes görünür (kimlik: uygulama kimliği + ".ses", yeniden imzada önek değişse de tutar).
private struct YayinSecici: UIViewRepresentable {
    func makeUIView(context: Context) -> RPSystemBroadcastPickerView {
        let v = RPSystemBroadcastPickerView(frame: CGRect(x: 0, y: 0, width: 52, height: 52))
        v.preferredExtension = (Bundle.main.bundleIdentifier ?? "\(Kimlik.onek).goz") + ".ses"
        v.showsMicrophoneButton = false
        return v
    }

    func updateUIView(_ uiView: RPSystemBroadcastPickerView, context: Context) {}
}

// Masaüstü + yanında telefon (yerleşimi PC seçer; burada yalnız çizim).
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
                            .font(F.kod)
                            .foregroundStyle(T.gumus)
                            .lineLimit(1).minimumScaleFactor(0.6)
                            .padding(.horizontal, 10)
                    }
                Rectangle().fill(T.murekkep).frame(width: 1.5, height: 16)
                Capsule().fill(T.murekkep).frame(width: 46, height: 1.5)
            }
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .strokeBorder(T.murekkep, lineWidth: 1.5)
                .frame(width: 64, height: 32)
                .overlay { Capsule().fill(T.murekkep).frame(width: 18, height: 2) }
                .padding(.bottom, 17)
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 32)
        .kagit(24)
        .accessibilityHidden(true)
    }
}

struct KameraSekmesi: View {
    let ac: () -> Void
    @EnvironmentObject private var depo: Depo
    @State private var vurus = 0

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 16) {
                    Vizor()
                    Button {
                        vurus += 1
                        ac()
                    } label: {
                        Label("Bağlan", systemImage: "dot.radiowaves.left.and.right")
                            .font(F.geist(16, .semibold, .headline))
                            .lineLimit(1).minimumScaleFactor(0.7)
                            .frame(maxWidth: .infinity)
                            .frame(minHeight: 44)
                    }
                    .buttonStyle(.glassProminent)
                    .tint(T.kirmizi)
                    .controlSize(.large)
                    if depo.taban == nil { PCYokSerit().padding(.top, 8) }
                }
                .padding(.horizontal, 20)
                .padding(.top, 8)
                .padding(.bottom, 24)
            }
            .zeminli()
            .navigationTitle("Kamera")
            .navigationSubtitle(depo.taban == nil ? L("PC yok") : (depo.pcAd ?? L("Bağlı")))
            .toolbar { AyarlarDugmesi() }
            .ayarlarYolu()
        }
        .modifier(DikeyYenile())
        .sensoryFeedback(.impact(weight: .medium), trigger: vurus)
    }
}

// Vizör yeri: canlı görüntü kapakta (kamera yalnız orada açılır); burada üçte bir ızgaralı boş kadraj (4:3, Ekran kartıyla aynı dil).
private struct Vizor: View {
    var body: some View {
        let sekil = RoundedRectangle(cornerRadius: 24, style: .continuous)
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
            .overlay { sekil.strokeBorder(T.cizgi, lineWidth: 1) }
            .accessibilityHidden(true)
    }
}

// PC yokken tek dokunuşla Bağlantı tanısı (Ekran ve Kamera sekmeleri); eşleşme yoksa QR.
struct PCYokSerit: View {
    @EnvironmentObject private var esles: EslesDurumu

    var body: some View {
        if esles.hazir == nil {
            EslesDugmesi()
        } else {
            tani
        }
    }

    private var tani: some View {
        NavigationLink(value: Yol.tani) {
            HStack(spacing: 8) {
                Image(systemName: "exclamationmark.circle").foregroundStyle(T.kirmizi)
                Text("PC yok").foregroundStyle(T.murekkep)
                    .lineLimit(1).minimumScaleFactor(0.7)
                Image(systemName: "stethoscope").foregroundStyle(T.gumus)
            }
            .font(F.altKalin)
            .padding(.horizontal, 16)
            .frame(minHeight: 40)
            .background(T.yuzey, in: Capsule())
        }
        .buttonStyle(Bas())
        .accessibilityLabel("PC yok")
        .accessibilityHint("Bağlantı tanısı")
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
        ContentUnavailableView {
            Label("PC yok", systemImage: "desktopcomputer")
        } description: {
            EmptyView()
        } actions: {
            ViewThatFits {
                HStack(spacing: 10) { dugmeler }
                VStack(spacing: 10) { dugmeler }
            }
        }
        .foregroundStyle(T.gumus)
    }

    @ViewBuilder private var dugmeler: some View {
        Button(action: ara) {
            Label("Tekrar ara", systemImage: "arrow.clockwise")
                .lineLimit(1)
        }
        .buttonStyle(.glass)
        .foregroundStyle(T.murekkep)
        NavigationLink(value: Yol.tani) {
            Label("Tanı", systemImage: "stethoscope")
                .lineLimit(1)
        }
        .buttonStyle(.glass)
        .foregroundStyle(T.murekkep)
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
