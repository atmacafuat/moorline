import SwiftUI

/// Karart: saf siyah, önizleme yok. Tek işaret küçük halka; OLED için dakikada bir yer değiştirir.
struct OdakDarkView: View {
    let link: OdakConnState
    let thermal: OdakThermal
    let onWake: () -> Void

    @State private var slot = 0
    @State private var offset = CGSize.zero
    @State private var showHint = true
    private let moveTimer = Timer.publish(every: 60, on: .main, in: .common).autoconnect()

    private var tone: Color {
        thermal.rawValue >= OdakThermal.serious.rawValue ? OdakTema.warn : OdakTema.accent   // kırmızı: canlı
    }

    var body: some View {
        GeometryReader { geo in
            ZStack {
                Color.black
                if link == .streaming {
                    ZStack {
                        Circle().strokeBorder(tone, lineWidth: 0.75)
                        Circle().fill(tone).frame(width: 3, height: 3)
                    }
                    .frame(width: 10, height: 10)
                    .opacity(0.4)
                    .id(slot)
                    .transition(.opacity)
                    // Ortada: üstte (y 44) Dynamic Island'ın arkasında kalıyordu.
                    .position(x: geo.size.width / 2 + offset.width, y: geo.size.height / 2 + offset.height)
                }
                if showHint {
                    Text("Uyandırmak için dokunun")
                        .font(F.dip)
                        .foregroundColor(OdakTema.text3)
                        .position(x: geo.size.width / 2, y: geo.size.height - 44)
                        .transition(.opacity)
                }
            }
            .frame(width: geo.size.width, height: geo.size.height)
        }
        .ignoresSafeArea()
        .background(Color.black.ignoresSafeArea())
        .contentShape(Rectangle())
        .onTapGesture { onWake() }
        .onReceive(moveTimer) { _ in
            let dx = CGFloat.random(in: -80...80)
            let dy = CGFloat.random(in: -30...30)
            withAnimation(.easeInOut(duration: 0.6)) {
                slot += 1
                offset = CGSize(width: dx, height: dy)
            }
        }
        .onAppear {
            DispatchQueue.main.asyncAfter(deadline: .now() + 3) {
                withAnimation(.easeOut(duration: 0.4)) { showHint = false }
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Ekran karartıldı, yayın sürüyor. Uyandırmak için çift dokunun.")
        .accessibilityAddTraits(.isButton)
    }
}
