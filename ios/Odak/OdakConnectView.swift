import SwiftUI
import UIKit

/// Bağlan ekranı: tek çizim + tek durum satırı; Wi-Fi açıkken kod ve adres. Başlık ve kapat OdakEkrani'nde.
struct OdakConnectView: View {
    @ObservedObject var streamer: OdakStreamer

    private var cam: OdakCamState { streamer.cam }
    private var bagli: Bool { streamer.link != .waiting }

    private var durum: String {
        if bagli { return "Bağlanıyor" }
        return cam.wifi ? "PC bekleniyor" : "Kabloyu tak"
    }

    /// "Yayın 00:12:03'de kesildi. Kabloyu kontrol edin." → ilk cümle; eylemi durum satırı söyler.
    private var kesildi: String? {
        streamer.dropMsg?.components(separatedBy: ". ").first
    }

    private var kodMetni: String {
        let c = cam.code
        if c.count == 6 { return String(c.prefix(3)) + " " + String(c.suffix(3)) }
        return c.isEmpty ? "––– –––" : c
    }

    private var cizimVeDurum: some View {
        VStack(spacing: 28) {
            OdakBaglantiCizimi(wifi: cam.wifi, bagli: bagli)
            VStack(spacing: 10) {
                Text(durum)
                    .font(F.levha)
                    .foregroundStyle(OdakTema.text1)
                    .contentTransition(.opacity)
                if let k = kesildi {
                    Label(k, systemImage: "exclamationmark.triangle.fill")
                        .font(F.mono(12, .footnote, orta: true))
                        .foregroundStyle(OdakTema.warn)
                        .transition(.opacity)
                }
            }
        }
    }

    /// Yalnız Wi-Fi açıkken çağrılır.
    private var wifiBilgisi: some View {
        VStack(spacing: 6) {
            Text(verbatim: kodMetni)
                .font(F.mono(46, .largeTitle, orta: true))
                .tracking(3)
                .foregroundStyle(OdakTema.text1)
                .accessibilityLabel("Kod \(cam.code)")
            Label(cam.ip.isEmpty ? "Wi-Fi yok" : cam.ip, systemImage: "wifi")
                .font(F.mono(20, .title3, orta: true))
                .foregroundStyle(OdakTema.text2)
        }
        .lineLimit(1)
        .minimumScaleFactor(0.6)
        .textSelection(.enabled)
    }

    private var gecis: AnyTransition { .opacity.combined(with: .scale(scale: 0.96)) }

    private var dugmeler: some View {
        HStack(spacing: 12) {
            OdakSecimDugmesi(icon: "wifi", title: "Wi-Fi", on: cam.wifi) {
                streamer.set(key: "wifi_enabled", value: NSNumber(value: !cam.wifi))
            }
            .accessibilityLabel("Wi-Fi ile bağlan")
            OdakSecimDugmesi(icon: "viewfinder", title: "Kadraj") {
                streamer.setPreviewOnly(true)
            }
            .accessibilityLabel("Kadrajı ayarla")
        }
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
    }

    var body: some View {
        GeometryReader { geo in
            let yatay = geo.size.width > geo.size.height
            ScrollView {
                Group {
                    if yatay {
                        HStack(spacing: 40) {
                            cizimVeDurum.frame(maxWidth: .infinity)
                            VStack(spacing: 24) {
                                if cam.wifi { wifiBilgisi.transition(gecis) }
                                dugmeler
                            }
                            .frame(maxWidth: .infinity)
                        }
                        .padding(.top, 52)
                    } else {
                        VStack(spacing: 0) {
                            Spacer(minLength: 72)
                            cizimVeDurum
                            if cam.wifi { wifiBilgisi.padding(.top, 40).transition(gecis) }
                            Spacer(minLength: 32)
                            dugmeler
                        }
                    }
                }
                .padding(.horizontal, 24)
                .padding(.bottom, 12)
                .frame(maxWidth: .infinity, minHeight: geo.size.height)
            }
            .scrollBounceBehavior(.basedOnSize)
        }
        .animation(OdakTema.yay, value: cam.wifi)
        .animation(OdakTema.yay, value: bagli)
        .animation(OdakTema.ease(0.24), value: kesildi)
        .background(OdakTema.bg1.ignoresSafeArea())
    }
}

/// İzin yok / kamera açılamadı: tek simge, tek satır, tek eylem. Başlık ve kapat OdakEkrani'nde.
struct OdakPermissionView: View {
    @ObservedObject var streamer: OdakStreamer
    let denied: Bool

    private func openSettings() {
        if let url = URL(string: UIApplication.openSettingsURLString) {
            UIApplication.shared.open(url)
        }
    }

    var body: some View {
        VStack(spacing: 0) {
            Spacer(minLength: 64)
            Image(systemName: denied ? "video.slash" : "exclamationmark.triangle")
                .font(.system(size: 56, weight: .thin))
                .foregroundStyle(OdakTema.text2)
                .accessibilityHidden(true)
            Text(denied ? "Kamera izni kapalı" : "Kamera açılamadı")
                .font(F.levha)
                .foregroundStyle(OdakTema.text1)
                .multilineTextAlignment(.center)
                .padding(.top, 28)
            Spacer(minLength: 32)
            Button {
                if denied { openSettings() } else { streamer.retry() }
            } label: {
                Label(denied ? "Ayarlar" : "Yeniden dene", systemImage: denied ? "gear" : "arrow.clockwise")
                    .font(F.bolum)
                    .frame(maxWidth: 260, minHeight: 36)
            }
            .buttonStyle(.glassProminent)
            .tint(OdakTema.accent)
            .controlSize(.large)
        }
        .padding(.horizontal, 24)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(OdakTema.bg1.ignoresSafeArea())
    }
}
