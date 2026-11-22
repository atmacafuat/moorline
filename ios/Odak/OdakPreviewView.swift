import SwiftUI
import UIKit
import AVFoundation
import CoreMotion

/// AVCaptureVideoPreviewLayer taşıyan görünüm. Dokunma ve uzun basma burada yakalanır
/// çünkü katman noktayı cihaz koordinatına çevirebilir.
final class OdakPreviewUIView: UIView {
    override class var layerClass: AnyClass { AVCaptureVideoPreviewLayer.self }

    var previewLayer: AVCaptureVideoPreviewLayer { layer as! AVCaptureVideoPreviewLayer }

    /// (cihaz noktası 0...1, görünüm noktası, uzun basış mı)
    var onFocus: ((CGPoint, CGPoint, Bool) -> Void)?
    /// Yerleşim değişince (döndürme, bağlantının oluşması) yön yeniden uygulanır.
    var onLayout: (() -> Void)?

    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundColor = .black
        // Dikey yakalamada PC'ye ortadan 16:9 kesit gider; doldurma önizlemede aynı kesiti gösterir.
        previewLayer.videoGravity = .resizeAspectFill
        let tap = UITapGestureRecognizer(target: self, action: #selector(tapped(_:)))
        let press = UILongPressGestureRecognizer(target: self, action: #selector(pressed(_:)))
        press.minimumPressDuration = 0.6
        tap.require(toFail: press)
        addGestureRecognizer(tap)
        addGestureRecognizer(press)
    }

    required init?(coder: NSCoder) { fatalError("init(coder:) yok") }

    @objc private func tapped(_ g: UITapGestureRecognizer) {
        let p = g.location(in: self)
        onFocus?(previewLayer.captureDevicePointConverted(fromLayerPoint: p), p, false)
    }

    @objc private func pressed(_ g: UILongPressGestureRecognizer) {
        guard g.state == .began else { return }
        let p = g.location(in: self)
        onFocus?(previewLayer.captureDevicePointConverted(fromLayerPoint: p), p, true)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        onLayout?()
    }
}

/// Yön ve ayna OdakStreamer'daki RotationCoordinator'dan gelir. Oturuma aynı anda tek katman bağlanır.
struct OdakPreviewView: UIViewRepresentable {
    let session: AVCaptureSession?
    let streamer: OdakStreamer
    let onFocus: (CGPoint, CGPoint, Bool) -> Void

    func makeUIView(context: Context) -> OdakPreviewUIView {
        OdakPreviewUIView()
    }

    func updateUIView(_ uiView: OdakPreviewUIView, context: Context) {
        if uiView.previewLayer.session !== session { uiView.previewLayer.session = session }
        uiView.onFocus = onFocus
        // @Published yazımı görünüm güncellemesinin dışında olsun diye bir tur ertelenir.
        let s = streamer
        let l = uiView.previewLayer
        uiView.onLayout = { [weak s] in DispatchQueue.main.async { s?.syncRotation() } }
        DispatchQueue.main.async { [weak s, weak l] in
            if let s = s, let l = l { s.attachPreview(l) }
        }
    }

    static func dismantleUIView(_ uiView: OdakPreviewUIView, coordinator: ()) {
        uiView.onLayout = nil
        uiView.previewLayer.session = nil
    }
}

/// Terazi için yerçekimi vektörü, 15 Hz.
final class OdakLevelMonitor: ObservableObject {
    @Published var g = CGPoint.zero
    private let mm = CMMotionManager()

    func start() {
        guard mm.isDeviceMotionAvailable, !mm.isDeviceMotionActive else { return }
        mm.deviceMotionUpdateInterval = 1.0 / 15.0
        mm.startDeviceMotionUpdates(to: OperationQueue.main) { [weak self] motion, _ in
            guard let gr = motion?.gravity else { return }
            self?.g = CGPoint(x: gr.x, y: gr.y)
        }
    }

    func stop() {
        if mm.isDeviceMotionActive { mm.stopDeviceMotionUpdates() }
    }
}
