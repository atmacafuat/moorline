import SwiftUI
import UIKit

struct OdakFocusMark: Identifiable {
    let id = UUID()
    let point: CGPoint
    let locked: Bool
}

/// Önizleme + ızgara + terazi + odak işareti. 16:9 kutuyu dışarıdan alır.
struct OdakPreviewPane: View {
    @ObservedObject var streamer: OdakStreamer
    let grid: Bool
    let kontrolGorunur: Bool
    let poke: () -> Void
    @State private var mark: OdakFocusMark?

    var body: some View {
        ZStack {
            Color.black
            OdakPreviewView(session: streamer.previewSession,
                            streamer: streamer,
                            onFocus: handleFocus)
            // Simülatörde kamera yok: ekran görüntüsü için sahte kare.
            if Demo.acik && streamer.previewSession == nil {
                // overlay: dolduran resim kutuyu büyütmesin (yoksa 16:9 dışına taşıyordu).
                Color.clear
                    .overlay(Image(uiImage: Demo.kare("kamera", 1)).resizable().scaledToFill())
                    .clipped()
                    .allowsHitTesting(false)
            }
            if grid {
                OdakIzgara()
                    .stroke(Color.white.opacity(0.28), lineWidth: 0.5)
                    .allowsHitTesting(false)
                OdakTeraziCizgisi(angle: streamer.angle, front: streamer.cam.front)
            }
            if let m = mark {
                OdakIsareti(locked: m.locked)
                    .id(m.id)
                    .position(m.point)
                    .transition(.opacity)
            }
        }
        .clipped()
        .onChange(of: streamer.cam.locked) { _, now in
            if !now, mark?.locked == true { mark = nil }
        }
        .onChange(of: streamer.link) { _, now in
            if now == .streaming { odakHaptic(success: true) }
        }
    }

    private func handleFocus(_ dev: CGPoint, _ pt: CGPoint, _ long: Bool) {
        // Denetimler gizliyken ilk dokunuş yalnız onları gösterir; odak değişmez.
        guard kontrolGorunur else { poke(); return }
        poke()
        let wasLocked = streamer.cam.locked
        let m = OdakFocusMark(point: pt, locked: long)
        withAnimation(.easeOut(duration: 0.2)) { mark = m }
        if wasLocked && !long { streamer.set(key: "ae", value: "auto") }
        let p: [String: Any] = ["x": NSNumber(value: Double(dev.x)), "y": NSNumber(value: Double(dev.y))]
        streamer.set(key: "focus_point", value: p)
        if long {
            odakHaptic(success: true)
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) {
                streamer.set(key: "ae", value: "manual")
                streamer.set(key: "af", value: "manual")
            }
        } else {
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) {
                if mark?.id == m.id {
                    withAnimation(.easeOut(duration: 0.3)) { mark = nil }
                }
            }
        }
    }
}

/// Vizör: görüntü kahraman. Üstte durum kapsülü ve kapat, altta dokununca beliren tek denetim şeridi.
/// Kadraj kipinde (yayın yok) solda geri düğmesi: kapat (xmark) yalnız kapağı kapatır.
struct OdakViewfinderView: View {
    @ObservedObject var streamer: OdakStreamer
    @Binding var grid: Bool
    let kontrolGorunur: Bool
    let poke: () -> Void
    let onDark: () -> Void
    @Environment(\.dismiss) private var kapat

    private var cam: OdakCamState { streamer.cam }
    private var yayin: Bool { streamer.link == .streaming }

    // Önizleme yerleşim dallarının dışında tek kopya: döndürmede yeniden yaratılmaz
    // (yeni katman + oturuma ikinci bağlantı = siyah ekran). Üstteki arayüz ayrı çizilir.
    // Görüntü tam ekran (güvenli alanı yok sayar); arayüz ayrı katmanda güvenli alana uyar
    // (yok sayan GeometryReader'ın safeAreaInsets'i sıfır geliyordu: kapsül Dynamic Island'ın altında kalıyordu).
    var body: some View {
        ZStack {
            GeometryReader { geo in
                let r = paneRect(geo.size)
                ZStack {
                    Color.black
                        .contentShape(Rectangle())
                        .onTapGesture { poke() }
                    OdakPreviewPane(streamer: streamer, grid: grid, kontrolGorunur: kontrolGorunur, poke: poke)
                        .frame(width: r.width, height: r.height)
                        .position(x: r.midX, y: r.midY)
                }
                .frame(width: geo.size.width, height: geo.size.height)
            }
            .ignoresSafeArea()
            GeometryReader { g in
                arayuz(g.size.width > g.size.height)
            }
        }
        .background(Color.black.ignoresSafeArea())
    }

    private func paneRect(_ s: CGSize) -> CGRect {
        let w = s.width
        let h = s.height
        if w > h {
            let pw = min(h * 16 / 9, w)
            let ph = pw * 9 / 16
            return CGRect(x: (w - pw) / 2, y: (h - ph) / 2, width: pw, height: ph)
        }
        let ph = w * 9 / 16
        return CGRect(x: 0, y: (h - ph) / 2, width: w, height: ph)
    }

    // MARK: Arayüz

    private func arayuz(_ land: Bool) -> some View {
        VStack(spacing: 12) {
            HStack(spacing: 10) {
                if streamer.previewMode && !yayin {
                    OdakCamDugme(icon: "chevron.backward", label: "Kadrajı kapat") {
                        streamer.setPreviewOnly(false)
                    }
                }
                OdakDurumKapsulu(link: streamer.link, cam: cam, start: streamer.streamStart)
                Spacer(minLength: 8)
                if kontrolGorunur {
                    OdakKapatDugmesi { kapat() }
                        .transition(.opacity)
                }
            }
            .frame(minHeight: 48)   // kapat gizlenince kapsül zıplamasın
            if streamer.interrupted {
                OdakUyari(icon: "exclamationmark.triangle.fill", text: "Kamera başka uygulamada")
                    .transition(.opacity)
            } else if cam.thermal.rawValue >= OdakThermal.serious.rawValue {
                OdakUyari(icon: "thermometer.high",
                          text: cam.thermal == .critical ? "Isı kritik" : "Telefon ısındı",
                          eylem: yayin ? "Karart" : nil,
                          yap: onDark)
                    .transition(.opacity)
            }
            Spacer(minLength: 0)
            if kontrolGorunur {
                serit
                    .transition(.opacity.combined(with: .offset(y: 12)))
            }
        }
        .padding(.top, land ? 12 : 6)
        .padding(.bottom, land ? 4 : 8)
        .padding(.horizontal, land ? 0 : 12)
        .animation(OdakTema.ease(0.25), value: kontrolGorunur)
        .animation(OdakTema.ease(0.25), value: streamer.interrupted)
        .animation(OdakTema.ease(0.25), value: cam.thermal)
    }

    // MARK: Denetimler

    private var serit: some View {
        HStack(spacing: 8) {
            if cam.hasLensChoice {
                OdakLensSecici(cam: cam, pick: pickLens)
            }
            OdakCamDugme(icon: "arrow.triangle.2.circlepath.camera",
                         label: cam.front ? "Arka kameraya geç" : "Ön kameraya geç") {
                poke()
                let target = cam.front ? cam.wideID : cam.frontID
                if let id = target { streamer.set(key: "camera", value: id) }
            }
            if cam.hasTorch && !cam.front {
                OdakCamDugme(icon: cam.torch ? "flashlight.on.fill" : "flashlight.off.fill",
                             active: cam.torch, label: "Fener") {
                    poke()
                    streamer.set(key: "torch", value: NSNumber(value: !cam.torch))
                }
            }
            OdakCamDugme(icon: cam.locked ? "lock.fill" : "lock.open",
                         active: cam.locked, label: "AE ve AF kilidi") {
                toggleLock()
            }
            OdakCamDugme(icon: "grid", active: grid, label: "Izgara ve terazi") {
                poke()
                grid.toggle()
            }
            if yayin {
                OdakCamDugme(icon: "moon.fill", vurgu: true, label: "Karart") { onDark() }
            }
        }
        .dynamicTypeSize(...DynamicTypeSize.xxLarge)
    }

    private func pickLens(_ one: Bool) {
        poke()
        if one {
            if cam.isUltra || cam.front {
                if let id = cam.wideID { streamer.set(key: "camera", value: id) }
            } else if abs(cam.zoom - 1) > 0.05 {
                streamer.set(key: "zoom", value: NSNumber(value: 1.0))
            }
        } else if let id = cam.ultraID, !cam.isUltra {
            streamer.set(key: "camera", value: id)
        }
    }

    private func toggleLock() {
        poke()
        let v = cam.locked ? "auto" : "manual"
        streamer.set(key: "ae", value: v)
        streamer.set(key: "af", value: v)
    }
}
