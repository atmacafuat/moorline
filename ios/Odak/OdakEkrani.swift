import SwiftUI
import UIKit

private enum OdakScreen: Equatable {
    case permission, cameraFailed, connect, viewfinder, dark
}

/// Kamera kapağı. Durum makinesine göre tek ekran seçer (NavigationStack yok).
/// Sunucular, kamera ve ekran kilidi ekran açılınca başlar; kapanınca durur ve parlaklık geri gelir.
struct OdakEkrani: View {
    @StateObject private var streamer = OdakStreamer()   // init boş; baslat() onAppear'da
    @Environment(\.dismiss) private var kapat
    @Environment(\.scenePhase) private var faz
    @State private var dark = false
    @State private var grid = false
    @State private var lastTouch = Date()
    @State private var savedBrightness: CGFloat = 0.5
    @State private var kontrolAcik = true   // yayında: dokunuştan sonra 4 sn
    private let tick = Timer.publish(every: 1, on: .main, in: .common).autoconnect()

    private var screen: OdakScreen {
        if streamer.auth == .denied { return .permission }
        if streamer.cameraFailed { return .cameraFailed }
        if dark { return .dark }
        if streamer.link == .streaming || streamer.previewMode { return .viewfinder }
        return .connect
    }

    /// Kapağın ekranı (UIScreen.main yerine).
    private var ekran: UIScreen? {
        UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first?.screen
    }

    var body: some View {
        ZStack {
            switch screen {
            case .permission:
                OdakPermissionView(streamer: streamer, denied: true)
                    .transition(.opacity)
            case .cameraFailed:
                OdakPermissionView(streamer: streamer, denied: false)
                    .transition(.opacity)
            case .connect:
                OdakConnectView(streamer: streamer)
                    .transition(.opacity)
            case .viewfinder:
                OdakViewfinderView(streamer: streamer,
                                   grid: $grid,
                                   kontrolGorunur: kontrolAcik,
                                   poke: poke,
                                   onDark: { setDark(true) })
                    .transition(.opacity)
            case .dark:
                OdakDarkView(link: streamer.link,
                             thermal: streamer.cam.thermal,
                             onWake: { setDark(false) })
                    .transition(.opacity)
            }
        }
        // Bağlan / izin ekranlarında başlık ve kapat İkinci ekran'daki gibi: solda başlık, sağda cam kapat.
        // Vizör kendi kapatını çizer; karartmada dokununca vizöre dönülür.
        .overlay(alignment: .top) {
            if screen != .viewfinder && screen != .dark {
                HStack {
                    Text("Kamera")
                        .font(F.altKalin)
                        .foregroundStyle(OdakTema.text2)
                    Spacer()
                    OdakKapatDugmesi { kapat() }
                }
                .padding(.horizontal, 20)
                .padding(.top, 4)
            }
        }
        .background(OdakTema.bg1.ignoresSafeArea())
        .animation(OdakTema.ease(0.24), value: screen)
        .preferredColorScheme(.dark)
        .statusBarHidden(dark)
        .persistentSystemOverlays(dark ? .hidden : .automatic)
        .onAppear {
            UIApplication.shared.isIdleTimerDisabled = true
            if let d = Demo.acik ? Demo.arg("kamera") : nil { demoKur(d) } else { streamer.baslat() }
        }
        .onDisappear {
            if dark { ekran?.brightness = savedBrightness }
            UIApplication.shared.isIdleTimerDisabled = false
            streamer.durdur()
        }
        .onChange(of: faz) { _, y in
            // Açılıştaki evre geçişi demo durumunu gerçek durumla ezmesin (refreshUI); kapalı akışa da dokunmaz.
            guard streamer.calisiyor else { return }
            if y == .background { streamer.onPlanda(false) } else if y == .active { streamer.onPlanda(true) }
        }
        .onReceive(tick) { _ in
            autoDark()
            let k = streamer.link != .streaming || Date().timeIntervalSince(lastTouch) < 4
            if k != kontrolAcik { withAnimation(.easeOut(duration: 0.2)) { kontrolAcik = k } }
        }
        .onChange(of: streamer.link) { _, now in
            if now == .streaming && !Demo.acik { lastTouch = Date() }
            if dark && now != .streaming {
                // Yayın koptuysa 2 sn sonra ekran kendiliğinden uyanır (Bağlan ekranı)
                DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
                    if streamer.link != .streaming { setDark(false) }
                }
            }
        }
        .onChange(of: streamer.cam.thermal) { _, now in
            if now == .critical {
                // Isı kritik: 10 sn sonra kendiliğinden karart
                DispatchQueue.main.asyncAfter(deadline: .now() + 10) {
                    if streamer.cam.thermal == .critical && streamer.link == .streaming && !dark {
                        setDark(true)
                    }
                }
            }
        }
    }

    private func poke() {
        lastTouch = Date()
        if !kontrolAcik { withAnimation(.easeOut(duration: 0.2)) { kontrolAcik = true } }
    }

    /// 60 sn dokunuş yoksa (ısı serious/critical ise 10 sn) kararır.
    private func autoDark() {
        guard streamer.link == .streaming, !dark, screen == .viewfinder else { return }
        let hot = streamer.cam.thermal.rawValue >= OdakThermal.serious.rawValue
        let limit: TimeInterval = hot ? 10 : 60
        if Date().timeIntervalSince(lastTouch) > limit { setDark(true) }
    }

    private func setDark(_ on: Bool) {
        // Kapandıktan sonra gelen gecikmeli çağrı parlaklığa dokunmaz (onDisappear geri yükledi).
        guard on != dark, streamer.calisiyor else { return }
        if on {
            savedBrightness = ekran?.brightness ?? 0.5
            ekran?.brightness = 0
        } else {
            ekran?.brightness = savedBrightness
        }
        lastTouch = Date()
        withAnimation(.easeInOut(duration: on ? 0.35 : 0.2)) { dark = on }
    }

    /// Ekran görüntüsü kapısı (`-demo -ekran kamera -kamera <durum> [-yon yatay]`): ağ ve kamera açılmaz,
    /// yayınlanan durum elle kurulur. Durumlar: bekleme, wifi, bagli, kadraj, yayin, yayin-sade, isi, karart, izin, hata.
    private func demoKur(_ d: String) {
        var c = OdakCamState()
        c.cameraID = "demo"
        c.wideID = "genis"
        c.ultraID = "ultra"
        c.frontID = "on"
        c.hasTorch = true
        c.bitrate = 12_400_000
        switch d {
        case "wifi":
            c.wifi = true
            c.ip = "192.168.1.24"
            c.code = "174010"
        case "bagli":
            streamer.link = .pcConnected
        case "kadraj":
            streamer.previewMode = true
        case "yayin", "yayin-sade", "isi", "karart":
            streamer.link = .streaming
            streamer.streamStart = Date().addingTimeInterval(-754)
            if d == "isi" { c.thermal = .serious }
            // Gelecekteki dokunuş: denetimler açık kalır, otomatik karartma işlemez. Geçmiş: denetimler gizli.
            lastTouch = d == "yayin-sade" ? .distantPast : .distantFuture
            dark = d == "karart"
        case "izin":
            streamer.auth = .denied
        case "hata":
            streamer.cameraFailed = true
        default:
            break
        }
        streamer.cam = c
        if Demo.arg("yon") == "yatay" { Temsilci.yonAyarla(.landscape) }
    }
}
