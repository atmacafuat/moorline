import Foundation
import AVFoundation
import VideoToolbox
import CoreMedia
import UIKit

private func clamp<T: Comparable>(_ x: T, _ lo: T, _ hi: T) -> T { min(max(x, lo), hi) }
private func fin(_ x: Double) -> Double { x.isFinite ? x : 0 }
private func dbl(_ v: Any?) -> Double? { (v as? NSNumber)?.doubleValue }
private let startCode: [UInt8] = [0, 0, 0, 1]

private struct OdakFmt {
    let f: AVCaptureDevice.Format
    let w: Int
    let h: Int
    let fps: Double
}

/// Kamera + kodlayici + iki TCP sunucusu (5000 video, 5001 kontrol).
final class OdakStreamer: NSObject, ObservableObject, AVCaptureVideoDataOutputSampleBufferDelegate {
    // UI (yalnızca ana thread'de yazılır)
    @Published var link: OdakConnState = .waiting
    @Published var cam = OdakCamState()
    @Published var auth: OdakAuthState = .unknown
    @Published var cameraFailed = false
    @Published var interrupted = false
    @Published var previewMode = false          // "Kadrajı ayarla": video bağlantısı olmadan önizleme
    @Published var previewSession: AVCaptureSession?
    @Published var streamStart: Date?
    @Published var dropMsg: String?
    @Published var angle: Double = 0            // yakalama açısı (0/90/180/270), RotationCoordinator'dan

    // Kuyruklar: q = kontrol/oturum, videoQueue = kare + kodlayici, sendQ = soket gonderimi
    private let q = DispatchQueue(label: "odak.ctl")
    private let videoQueue = DispatchQueue(label: "odak.video")
    private let sendQ = DispatchQueue(label: "odak.sendq")

    private let videoServer = OdakTcpServer(port: 5000)
    private let controlServer = OdakTcpServer(port: 5001)
    private let connLock = NSLock()
    private var _vconn: OdakConn?
    private var _cconn: OdakConn?

    // q'da kullanilir
    private var session: AVCaptureSession?
    private var device: AVCaptureDevice?
    private var output: AVCaptureVideoDataOutput?
    private var appActive = true
    private var failed = false
    private var interruptedFlag = false
    private var previewOnly = false
    private var startedAt: Date?
    private var dropText: String?
    private var rotAngle: CGFloat = 0
    private var lensWide: String?
    private var lensUltra: String?
    private var lensFront: String?
    private var ctlBuf = Data()
    private var curW = 1920
    private var curH = 1080
    private var curFps = 60
    private var bitrate = 20_000_000
    private var awbMode = "auto"
    private var manISO: Float?
    private var manDurSec: Double?
    private var manLens: Float?
    private var kelvin: Float = 5500
    private var tint: Float = 0
    private var timer: DispatchSourceTimer?
    private var codec = "h264"
    private var blurOn = false
    private var blurStrength = 0.5
    private var autoFrameOn = false
    private var thermalReduced = false
    private var wifiOn = false
    private var usbCodec = "h264"           // Wi-Fi açılmadan önceki codec/bitrate, kapanınca geri gelir
    private var usbBitrate = 20_000_000

    // Wi-Fi eşleştirme kodu: bağlantı thread'lerinden okunur, authLock ile
    private let authLock = NSLock()
    private var wifiCode = ""
    private var authFails = 0

    // videoQueue'da kullanilir
    private var vt: VTCompressionSession?
    private var encW = 0
    private var encH = 0
    private var encFps = 0
    private var encCodec = ""
    private var wantCodec = "h264"
    private var forceKey = true
    private lazy var fx = OdakEffects(queue: videoQueue)

    // Yön: yalnız ana thread
    private var rotDevice: AVCaptureDevice?
    private weak var rotLayer: AVCaptureVideoPreviewLayer?
    private var rotCoord: AVCaptureDevice.RotationCoordinator?
    private var rotObs: [NSKeyValueObservation] = []
    private var pushedCap: CGFloat = -1

    // sendQ'da kullanilir
    private var dropping = true

    private func getV() -> OdakConn? { connLock.lock(); defer { connLock.unlock() }; return _vconn }
    private func getC() -> OdakConn? { connLock.lock(); defer { connLock.unlock() }; return _cconn }
    private func setV(_ c: OdakConn?) { connLock.lock(); _vconn = c; connLock.unlock() }
    private func setC(_ c: OdakConn?) { connLock.lock(); _cconn = c; connLock.unlock() }

    // Yaşam döngüsü: init boştur. baslat() ekran açılınca, durdur() kapanınca (ana thread).
    /// Ana thread. Ekran açıkken true; kapandıktan sonra gecikmeli işler (karartma) bir şey yapmaz.
    private(set) var calisiyor = false
    private var gozlemci: NSObjectProtocol?        // ana thread (ısı)
    private var acik = false                       // q: kapandıktan sonra kamera yeniden kurulmaz
    private var oturumGozlemcileri: [NSObjectProtocol] = []   // q

    deinit {   // emniyet: durdur() çağrılmadıysa portlar yine serbest kalsın
        videoServer.stop()
        controlServer.stop()
    }

    /// Ana thread. Ekran açılınca: 5000/5001 sunucuları, 2 sn zamanlayıcı, ısı gözlemcisi ve kamera izni
    /// (izin yalnız ilk açılışta sorulur; sonra hemen döner).
    func baslat() {
        guard !calisiyor else { return }
        calisiyor = true
        q.async { self.acik = true }
        gozlemci = NotificationCenter.default.addObserver(forName: ProcessInfo.thermalStateDidChangeNotification,
                                                          object: nil, queue: nil) { [weak self] _ in
            self?.q.async { self?.checkThermal(); self?.refreshUI(); self?.sendState() }
        }

        videoServer.onConn = { [weak self] c in
            guard let self = self else { c.close(); return }
            c.onClose = { [weak self, weak c] in
                self?.q.async {
                    guard let self = self, let c = c else { return }
                    if self.getV() === c {
                        self.setV(nil)
                        if let st = self.startedAt {
                            let m = String(localized: "Yayın \(odakFmtHMS(Int(Date().timeIntervalSince(st))))'de kesildi. Kabloyu kontrol edin.")
                            self.dropText = m
                            self.q.asyncAfter(deadline: .now() + 30) {
                                if self.dropText == m { self.dropText = nil; self.refreshUI() }
                            }
                        }
                        self.startedAt = nil
                        self.updateCapture()
                    }
                    self.refreshUI()
                }
            }
            self.setV(c)
            self.q.async { self.videoConnected() }
        }
        controlServer.onConn = { [weak self] c in
            guard let self = self else { c.close(); return }
            c.onData = { [weak self] d in self?.q.async { self?.controlData(d) } }
            c.onClose = { [weak self, weak c] in
                self?.q.async {
                    guard let self = self, let c = c else { return }
                    if self.getC() === c { self.setC(nil) }
                    self.refreshUI()
                }
            }
            self.setC(c)
            self.q.async { self.controlConnected() }
        }
        let auth: (String) -> Bool = { [weak self] line in self?.checkAuthLine(line) ?? false }
        videoServer.checkAuth = auth
        controlServer.checkAuth = auth
        videoServer.start()
        controlServer.start()

        let t = DispatchSource.makeTimerSource(queue: q)
        t.schedule(deadline: .now() + 2, repeating: 2)
        t.setEventHandler { [weak self] in
            self?.checkThermal()
            self?.sendState()
            self?.refreshUI()
        }
        t.resume()
        timer = t

        // Demo (simülatör): kamera yok, izin sorusu ekranı örtmesin; Bağlan ekranında bekler.
        if !Demo.acik {
            AVCaptureDevice.requestAccess(for: .video) { [weak self] _ in
                self?.q.async { _ = self?.ensureSetup(); self?.refreshUI() }
            }
        }
        q.async { self.refreshUI() }
    }

    /// Ana thread. Ekran kapanınca: dinleyiciler (5000/5001) ve bağlantılar kapanır, zamanlayıcı ve
    /// gözlemciler kalkar, kamera oturumu durur ve bırakılır, kodlayıcı silinir, fener söner.
    func durdur() {
        guard calisiyor else { return }
        calisiyor = false
        if let g = gozlemci { NotificationCenter.default.removeObserver(g) }
        gozlemci = nil
        timer?.cancel()
        timer = nil
        videoServer.stop()
        controlServer.stop()
        rotObs.forEach { $0.invalidate() }
        rotObs = []
        rotCoord = nil
        rotDevice = nil
        rotLayer?.session = nil
        previewSession = nil
        link = .waiting
        q.async {
            self.acik = false
            self.previewOnly = false
            self.oturumGozlemcileri.forEach { NotificationCenter.default.removeObserver($0) }
            self.oturumGozlemcileri = []
            if let d = self.device, d.torchMode == .on, (try? d.lockForConfiguration()) != nil {
                d.torchMode = .off
                d.unlockForConfiguration()
            }
            if let s = self.session, s.isRunning { s.stopRunning() }
            self.output?.setSampleBufferDelegate(nil, queue: nil)
            self.session = nil
            self.output = nil
            self.device = nil
            self.videoQueue.async { self.destroyEncoder() }
        }
    }

    /// Ana thread, sahne evresinden: arka planda yakalama durur, öne gelince sürer.
    func onPlanda(_ on: Bool) {
        q.async {
            self.appActive = on
            self.updateCapture()
            if on { self.refreshUI() }
        }
    }

    // MARK: UI

    private func thermalName() -> String {
        switch ProcessInfo.processInfo.thermalState {
        case .nominal: return "nominal"
        case .fair: return "fair"
        case .serious: return "serious"
        case .critical: return "critical"
        @unknown default: return "unknown"
        }
    }

    /// Yapılandırılmış durumu ana thread'e yayınlar (q'dan çağrılır).
    private func refreshUI() {
        let l: OdakConnState = getV() != nil ? .streaming : (getC() != nil ? .pcConnected : .waiting)
        var cs = OdakCamState()
        cs.w = curW
        cs.h = curH
        cs.fps = curFps
        cs.bitrate = bitrate
        switch ProcessInfo.processInfo.thermalState {
        case .nominal: cs.thermal = .nominal
        case .fair: cs.thermal = .fair
        case .serious: cs.thermal = .serious
        case .critical: cs.thermal = .critical
        @unknown default: cs.thermal = .nominal
        }
        cs.wideID = lensWide
        cs.ultraID = lensUltra
        cs.frontID = lensFront
        if let d = device {
            cs.cameraID = d.uniqueID
            cs.front = d.position == .front
            cs.isUltra = d.deviceType == .builtInUltraWideCamera
            cs.aeManual = d.exposureMode == .custom
            cs.afManual = d.focusMode == .locked
            cs.awbManual = d.whiteBalanceMode != .continuousAutoWhiteBalance
            cs.iso = fin(Double(d.iso))
            cs.exposureNs = Int(fin(CMTimeGetSeconds(d.exposureDuration)) * 1e9)
            cs.ev = fin(Double(d.exposureTargetBias))
            cs.lensPosition = fin(Double(d.lensPosition))
            let t = d.temperatureAndTintValues(for: safeGains(d.deviceWhiteBalanceGains, d))
            cs.kelvin = fin(Double(t.temperature))
            cs.zoom = fin(Double(d.videoZoomFactor))
            cs.torch = d.torchMode == .on
            cs.hasTorch = d.hasTorch
        }
        cs.codec = codec
        cs.blur = blurOn
        cs.autoFrame = autoFrameOn
        cs.reduced = thermalReduced
        cs.wifi = wifiOn
        if wifiOn {
            cs.ip = odakWifiIP() ?? ""
            authLock.lock()
            cs.code = wifiCode
            authLock.unlock()
        }
        let st = AVCaptureDevice.authorizationStatus(for: .video)
        let a: OdakAuthState = st == .authorized ? .ok : (st == .notDetermined ? .unknown : .denied)
        let fl = failed
        let it = interruptedFlag
        let po = previewOnly
        let ss = startedAt
        let dm = dropText
        DispatchQueue.main.async {
            if self.link != l { self.link = l }
            if self.cam != cs { self.cam = cs }
            if self.auth != a { self.auth = a }
            if self.cameraFailed != fl { self.cameraFailed = fl }
            if self.interrupted != it { self.interrupted = it }
            if self.previewMode != po { self.previewMode = po }
            if self.streamStart != ss { self.streamStart = ss }
            if self.dropMsg != dm { self.dropMsg = dm }
        }
    }

    // MARK: Arayüzden çağrılan girişler

    /// Telefondan yapılan değişiklik PC panelinden gelenle aynı yoldan gider.
    func set(key: String, value: Any) {
        q.async {
            self.handleSet(key, value)
            self.sendState()
            self.refreshUI()
            self.q.asyncAfter(deadline: .now() + 0.3) {
                self.sendState()
                self.refreshUI()
            }
        }
    }

    /// Kamera açılamadıysa yeniden dener.
    func retry() {
        q.async {
            self.failed = false
            _ = self.ensureSetup()
            self.updateCapture()
            self.refreshUI()
        }
    }

    /// "Kadrajı ayarla": PC bağlanmadan önizleme için oturumu çalıştırır.
    func setPreviewOnly(_ on: Bool) {
        q.async {
            self.previewOnly = on
            self.updateCapture()
            self.refreshUI()
        }
    }

    // MARK: Yön (çıkış her zaman yatay; dikeyde OdakEffects ortadan 16:9 keser)

    /// Ana thread. Etkin kamera değişince çağrılır; koordinatör kameraya özgüdür.
    private func setRotationDevice(_ d: AVCaptureDevice) {
        if rotDevice === d && rotCoord != nil { syncRotation(); return }
        rotDevice = d
        rebuildRotation()
    }

    /// Ana thread. Oturuma bağlı tek önizleme katmanı: yenisi gelirse eskisi sökülür.
    func attachPreview(_ l: AVCaptureVideoPreviewLayer) {
        if rotLayer === l { syncRotation(); return }
        guard l.session != nil else { return }   // sökülmüş (dismantle) katman geri gelmesin
        if let old = rotLayer { old.session = nil }
        rotLayer = l
        rebuildRotation()
    }

    private func rebuildRotation() {
        rotObs.forEach { $0.invalidate() }
        rotObs = []
        rotCoord = nil
        guard let d = rotDevice else { return }
        let c = AVCaptureDevice.RotationCoordinator(device: d, previewLayer: rotLayer)
        rotCoord = c
        let kick: () -> Void = { [weak self] in DispatchQueue.main.async { self?.syncRotation() } }
        rotObs = [
            c.observe(\.videoRotationAngleForHorizonLevelCapture, options: [.new]) { _, _ in kick() },
            c.observe(\.videoRotationAngleForHorizonLevelPreview, options: [.new]) { _, _ in kick() },
        ]
        syncRotation()
    }

    /// Ana thread. Koordinatörün açılarını önizleme katmanına ve (q üzerinden) video çıkışına uygular.
    /// Katmanın bağlantısı sonradan oluşabildiği için yerleşimde de çağrılır.
    func syncRotation() {
        guard let c = rotCoord else { return }
        if let conn = rotLayer?.connection {
            if conn.isVideoMirroringSupported {
                conn.automaticallyAdjustsVideoMirroring = false
                conn.isVideoMirrored = false
            }
            let p = c.videoRotationAngleForHorizonLevelPreview
            if conn.videoRotationAngle != p && conn.isVideoRotationAngleSupported(p) { conn.videoRotationAngle = p }
        }
        let a = c.videoRotationAngleForHorizonLevelCapture
        if Double(a) != angle { angle = Double(a) }
        if a != pushedCap {
            pushedCap = a
            q.async { self.rotAngle = a; self.applyRotation() }
        }
    }

    /// q. Video çıkışının bağlantısına yön ve ayna ayarı.
    private func applyRotation() {
        guard let c = output?.connection(with: .video) else { return }
        if c.isVideoMirroringSupported {
            c.automaticallyAdjustsVideoMirroring = false
            c.isVideoMirrored = false
        }
        if c.videoRotationAngle != rotAngle && c.isVideoRotationAngleSupported(rotAngle) { c.videoRotationAngle = rotAngle }
    }

    private func discoverLenses() {
        let types: [AVCaptureDevice.DeviceType] = [.builtInWideAngleCamera, .builtInUltraWideCamera]
        let devs = AVCaptureDevice.DiscoverySession(deviceTypes: types, mediaType: .video, position: .unspecified).devices
        lensWide = devs.first(where: { $0.deviceType == .builtInWideAngleCamera && $0.position == .back })?.uniqueID
        lensUltra = devs.first(where: { $0.deviceType == .builtInUltraWideCamera && $0.position == .back })?.uniqueID
        lensFront = devs.first(where: { $0.position == .front })?.uniqueID
    }

    // MARK: Oturum

    private func usableFormats(_ d: AVCaptureDevice) -> [OdakFmt] {
        d.formats.compactMap { (f: AVCaptureDevice.Format) -> OdakFmt? in
            let sub = CMFormatDescriptionGetMediaSubType(f.formatDescription)
            guard sub == kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
                || sub == kCVPixelFormatType_420YpCbCr8BiPlanarFullRange else { return nil }
            let dim = CMVideoFormatDescriptionGetDimensions(f.formatDescription)
            let m = f.videoSupportedFrameRateRanges.map { $0.maxFrameRate }.max() ?? 0
            guard m >= 1, dim.width >= 640 else { return nil }
            return OdakFmt(f: f, w: Int(dim.width), h: Int(dim.height), fps: m)
        }
    }

    @discardableResult
    private func applyFormat(_ w: Int, _ h: Int, _ fps: Int) -> Bool {
        guard let d = device else { return false }
        let all = usableFormats(d)
        var pick = all.first { $0.w == w && $0.h == h && Int($0.fps) >= fps }
        if pick == nil { pick = all.filter { $0.w == w && $0.h == h }.max { $0.fps < $1.fps } }
        if pick == nil {
            pick = all.filter { $0.w * $0.h <= 1920 * 1080 && $0.fps >= 30 }.max { $0.w * $0.h < $1.w * $1.h }
        }
        guard let p = pick else { return false }
        // 4K60 yalnız HEVC ile (A14 donanım kodlayıcısı kaldırır); ısınırsa thermal yolu 30'a indirir
        let useFps = max(1, min(fps, Int(p.fps)))
        do { try d.lockForConfiguration() } catch { return false }
        d.activeFormat = p.f
        let dur = CMTime(value: 1, timescale: CMTimeScale(useFps))
        d.activeVideoMinFrameDuration = dur
        d.activeVideoMaxFrameDuration = dur
        d.unlockForConfiguration()
        curW = p.w
        curH = p.h
        curFps = useFps
        return true
    }

    @discardableResult
    private func ensureSetup() -> Bool {
        if session != nil { return true }
        guard acik, AVCaptureDevice.authorizationStatus(for: .video) == .authorized else { return false }
        guard let dev = AVCaptureDevice.default(.builtInWideAngleCamera, for: .video, position: .back)
                ?? AVCaptureDevice.default(for: .video),
              let inp = try? AVCaptureDeviceInput(device: dev) else {
            failed = true
            return false
        }
        let s = AVCaptureSession()
        s.sessionPreset = .inputPriority
        s.automaticallyConfiguresCaptureDeviceForWideColor = false
        let out = AVCaptureVideoDataOutput()
        out.videoSettings = [kCVPixelBufferPixelFormatTypeKey as String:
                                NSNumber(value: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange)]
        out.alwaysDiscardsLateVideoFrames = true
        out.setSampleBufferDelegate(self, queue: videoQueue)
        s.beginConfiguration()
        guard s.canAddInput(inp), s.canAddOutput(out) else {
            s.commitConfiguration()
            failed = true
            return false
        }
        s.addInput(inp)
        s.addOutput(out)
        s.commitConfiguration()
        session = s
        output = out
        device = dev
        failed = false
        discoverLenses()
        applyRotation()
        applyFormat(1920, 1080, 60)
        DispatchQueue.main.async {
            guard self.calisiyor else { return }
            self.previewSession = s
            self.setRotationDevice(dev)
        }

        let nc = NotificationCenter.default
        oturumGozlemcileri = [
            nc.addObserver(forName: AVCaptureSession.wasInterruptedNotification, object: s, queue: nil) { [weak self] _ in
                self?.q.async { self?.interruptedFlag = true; self?.refreshUI() }
            },
            nc.addObserver(forName: AVCaptureSession.interruptionEndedNotification, object: s, queue: nil) { [weak self] _ in
                self?.q.async { self?.interruptedFlag = false; self?.updateCapture(); self?.refreshUI() }
            },
            nc.addObserver(forName: AVCaptureSession.runtimeErrorNotification, object: s, queue: nil) { [weak self] _ in
                self?.q.async {
                    guard let self = self, let s = self.session else { return }
                    if self.getV() != nil && self.appActive && !s.isRunning { s.startRunning() }
                }
            },
        ]
        return true
    }

    private func switchCamera(_ nd: AVCaptureDevice) {
        guard ensureSetup(), let s = session else { sendError("kamera hazır değil"); return }
        guard let inp = try? AVCaptureDeviceInput(device: nd) else { sendError("kamera açılamadı"); return }
        s.beginConfiguration()
        let old = s.inputs
        for i in old { s.removeInput(i) }
        if s.canAddInput(inp) {
            s.addInput(inp)
            device = nd
        } else {
            for i in old where s.canAddInput(i) { s.addInput(i) }
            sendError("kamera eklenemedi")
        }
        s.commitConfiguration()
        applyRotation()
        if let d = device { DispatchQueue.main.async { if self.calisiyor { self.setRotationDevice(d) } } }
        manISO = nil
        manDurSec = nil
        manLens = nil
        awbMode = "auto"
        applyFormat(curW, curH, curFps)
        videoQueue.async { self.forceKey = true }
    }

    /// Yayin yalnizca video istemcisi bagliyken ve uygulama on plandayken calisir.
    private func updateCapture() {
        let want = (getV() != nil || previewOnly) && appActive
        if want && session == nil { ensureSetup() }
        guard let s = session else { return }
        if want && !s.isRunning {
            videoQueue.async { self.forceKey = true }
            s.startRunning()
        } else if !want && s.isRunning {
            s.stopRunning()
            videoQueue.async { self.destroyEncoder() }
        }
    }

    private func videoConnected() {
        startedAt = Date()
        dropText = nil
        previewOnly = false
        sendQ.async { self.dropping = true }
        videoQueue.async { self.forceKey = true }
        updateCapture()
        refreshUI()
        sendState()
    }

    // MARK: Codec, efektler, ısı, Wi-Fi (q)

    private func setCodec(_ c: String) {
        codec = c
        if c != "hevc" && curW * curH > 1920 * 1080 { applyFormat(1920, 1080, curFps) }
        videoQueue.async { self.wantCodec = c; self.forceKey = true }
    }

    private func pushFx() {
        let b = blurOn, s = blurStrength, a = autoFrameOn, r = thermalReduced
        videoQueue.async { self.fx.configure(blur: b, strength: s, autoFrame: a, reduced: r) }
    }

    /// Isı serious/critical ve efekt açıkken: 30 fps'e iner, Vision seyrekleşir ve hızlı kaliteye geçer.
    private func checkThermal() {
        let hot = ProcessInfo.processInfo.thermalState.rawValue >= ProcessInfo.ThermalState.serious.rawValue
        let r = hot && (blurOn || autoFrameOn)
        if r && curFps > 30 {
            applyFormat(curW, curH, 30)
            videoQueue.async { self.forceKey = true }
        }
        if r != thermalReduced {
            thermalReduced = r
            pushFx()
        }
    }

    private static func makeCode() -> String { String(format: "%06ld", Int.random(in: 0...999_999)) }

    /// Bağlantı thread'lerinden: "AUTH <kod>". 5 yanlışta kod yenilenir.
    private func checkAuthLine(_ line: String) -> Bool {
        authLock.lock()
        let ok = !wifiCode.isEmpty && line == "AUTH " + wifiCode
        if ok {
            authFails = 0
        } else {
            authFails += 1
            if authFails >= 5 {
                wifiCode = OdakStreamer.makeCode()
                authFails = 0
            }
        }
        authLock.unlock()
        if !ok { q.async { self.refreshUI() } }
        return ok
    }

    private func setWifi(_ on: Bool) {
        guard on != wifiOn else { return }
        wifiOn = on
        if on {
            authLock.lock()
            wifiCode = OdakStreamer.makeCode()
            authFails = 0
            authLock.unlock()
            usbCodec = codec
            usbBitrate = bitrate
            setCodec("hevc")
            bitrate = 10_000_000
            if let ip = odakWifiIP() { DispatchQueue.global().async { odakPokeLocalNetwork(ip) } }
        } else {
            setCodec(usbCodec)
            bitrate = usbBitrate
        }
        videoQueue.async { self.applyBitrate() }
        videoServer.listenAll = on
        controlServer.listenAll = on
        sendCaps()
    }

    // MARK: Kodlayici (videoQueue)

    private func destroyEncoder() {
        if let s = vt {
            VTCompressionSessionInvalidate(s)
            vt = nil
        }
        encW = 0
    }

    @discardableResult
    private func prop(_ s: VTCompressionSession, _ k: CFString, _ v: CFTypeRef) -> OSStatus {
        VTSessionSetProperty(s, key: k, value: v)
    }

    private func applyBitrate() {
        guard let s = vt else { return }
        prop(s, kVTCompressionPropertyKey_AverageBitRate, NSNumber(value: bitrate))
        prop(s, kVTCompressionPropertyKey_DataRateLimits,
             [NSNumber(value: bitrate * 3 / 16), NSNumber(value: 1)] as CFArray)
    }

    private func makeEncoder(w: Int, h: Int) {
        destroyEncoder()
        let hevc = wantCodec == "hevc"
        encCodec = wantCodec
        encW = w
        encH = h
        encFps = max(1, curFps)
        var s: VTCompressionSession?
        let st = VTCompressionSessionCreate(allocator: nil, width: Int32(w), height: Int32(h),
                                            codecType: hevc ? kCMVideoCodecType_HEVC : kCMVideoCodecType_H264,
                                            encoderSpecification: nil, imageBufferAttributes: nil,
                                            compressedDataAllocator: nil, outputCallback: nil,
                                            refcon: nil, compressionSessionOut: &s)
        // Başarısızsa enc* yine de yazıldı: her karede yeniden denenmez, ayar değişince denenir.
        guard st == noErr, let enc = s else { return }
        let fps = encFps
        prop(enc, kVTCompressionPropertyKey_RealTime, NSNumber(value: true))
        prop(enc, kVTCompressionPropertyKey_ProfileLevel,
             hevc ? kVTProfileLevel_HEVC_Main_AutoLevel : kVTProfileLevel_H264_High_AutoLevel)
        prop(enc, kVTCompressionPropertyKey_AllowFrameReordering, NSNumber(value: false))
        prop(enc, kVTCompressionPropertyKey_ExpectedFrameRate, NSNumber(value: fps))
        prop(enc, kVTCompressionPropertyKey_MaxKeyFrameInterval, NSNumber(value: fps))
        prop(enc, kVTCompressionPropertyKey_MaxKeyFrameIntervalDuration, NSNumber(value: 1))
        vt = enc
        applyBitrate()
        VTCompressionSessionPrepareToEncodeFrames(enc)
        forceKey = true
    }

    func captureOutput(_ output: AVCaptureOutput, didOutput sampleBuffer: CMSampleBuffer, from connection: AVCaptureConnection) {
        guard getV() != nil, let cam = CMSampleBufferGetImageBuffer(sampleBuffer) else { return }
        let pb = fx.process(cam)   // her zaman yatay; efekt yoksa ve yataysa aynı tampon
        let w = CVPixelBufferGetWidth(pb)
        let h = CVPixelBufferGetHeight(pb)
        let changed = w != encW || h != encH || max(1, curFps) != encFps || wantCodec != encCodec
        if (vt == nil && encW == 0) || changed { makeEncoder(w: w, h: h) }
        guard let enc = vt else { return }
        var props: CFDictionary?
        if forceKey {
            props = [kVTEncodeFrameOptionKey_ForceKeyFrame as String: true] as CFDictionary
            forceKey = false
        }
        let pts = CMSampleBufferGetPresentationTimeStamp(sampleBuffer)
        let dur = CMSampleBufferGetDuration(sampleBuffer)
        _ = VTCompressionSessionEncodeFrame(enc, imageBuffer: pb, presentationTimeStamp: pts, duration: dur,
                                            frameProperties: props, infoFlagsOut: nil,
                                            outputHandler: { [weak self] status, _, sbuf in
            guard status == noErr, let sbuf = sbuf else { return }
            self?.handleEncoded(sbuf)
        })
    }

    private func paramSet(_ fd: CMFormatDescription, _ hevc: Bool, _ i: Int,
                          _ ptr: UnsafeMutablePointer<UnsafePointer<UInt8>?>, _ size: UnsafeMutablePointer<Int>,
                          _ count: UnsafeMutablePointer<Int>?, _ hl: UnsafeMutablePointer<Int32>?) -> OSStatus {
        if hevc {
            return CMVideoFormatDescriptionGetHEVCParameterSetAtIndex(
                fd, parameterSetIndex: i, parameterSetPointerOut: ptr, parameterSetSizeOut: size,
                parameterSetCountOut: count, nalUnitHeaderLengthOut: hl)
        }
        return CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
            fd, parameterSetIndex: i, parameterSetPointerOut: ptr, parameterSetSizeOut: size,
            parameterSetCountOut: count, nalUnitHeaderLengthOut: hl)
    }

    /// AVCC/HVCC -> Annex-B; anahtar karede once parametre setleri (H.264: SPS+PPS, HEVC: VPS+SPS+PPS).
    private func handleEncoded(_ sbuf: CMSampleBuffer) {
        guard CMSampleBufferDataIsReady(sbuf), let bb = CMSampleBufferGetDataBuffer(sbuf) else { return }
        var isKey = true
        if let arr = CMSampleBufferGetSampleAttachmentsArray(sbuf, createIfNecessary: false) as? [[CFString: Any]],
           let a = arr.first {
            isKey = !((a[kCMSampleAttachmentKey_NotSync] as? Bool) ?? false)
        }
        var out = Data()
        var nalLen = 4
        if let fd = CMSampleBufferGetFormatDescription(sbuf) {
            let hevc = CMFormatDescriptionGetMediaSubType(fd) == kCMVideoCodecType_HEVC
            var count = 0
            var ptr: UnsafePointer<UInt8>?
            var size = 0
            var hl: Int32 = 4
            let st = paramSet(fd, hevc, 0, &ptr, &size, &count, &hl)
            if st == noErr {
                nalLen = Int(hl)
                if isKey {
                    for i in 0..<count {
                        var p: UnsafePointer<UInt8>?
                        var sz = 0
                        let r = paramSet(fd, hevc, i, &p, &sz, nil, nil)
                        if r == noErr, let p = p {
                            out.append(contentsOf: startCode)
                            out.append(p, count: sz)
                        }
                    }
                }
            }
        }
        var total = 0
        var avail = 0
        var raw: UnsafeMutablePointer<Int8>?
        let r = CMBlockBufferGetDataPointer(bb, atOffset: 0, lengthAtOffsetOut: &avail,
                                            totalLengthOut: &total, dataPointerOut: &raw)
        // ponytail: parcali (contiguous olmayan) blok tampon atlanir; VT cikisi normalde tek parca
        guard r == kCMBlockBufferNoErr, let base = raw, avail == total, nalLen >= 1, nalLen <= 4 else { return }
        let p = UnsafeRawPointer(base).assumingMemoryBound(to: UInt8.self)
        var off = 0
        while off + nalLen <= total {
            var n = 0
            for i in 0..<nalLen { n = (n << 8) | Int(p[off + i]) }
            off += nalLen
            if n <= 0 || off + n > total { break }
            out.append(contentsOf: startCode)
            out.append(p + off, count: n)
            off += n
        }
        let frame = out
        sendQ.async {
            guard let c = self.getV() else { return }
            let b = c.backlog
            if isKey {
                if b > 1_000_000 { return }
                self.dropping = false
            } else if self.dropping || b > 1_000_000 {
                self.dropping = true
                return
            }
            c.send(frame)
        }
    }

    // MARK: Kontrol

    private func controlConnected() {
        ensureSetup()
        ctlBuf = Data()
        sendCaps()
        sendState()
        refreshUI()
    }

    private func controlData(_ d: Data) {
        ctlBuf.append(d)
        if ctlBuf.count > 1_000_000 { ctlBuf = Data(); getC()?.close(); return }
        while let i = ctlBuf.firstIndex(of: 10) {
            let line = Data(ctlBuf[ctlBuf.startIndex..<i])
            ctlBuf.removeSubrange(ctlBuf.startIndex...i)
            if !line.isEmpty { handleLine(line) }
        }
    }

    private func handleLine(_ line: Data) {
        let any = try? JSONSerialization.jsonObject(with: line)
        guard let o = any as? [String: Any], let type = o["type"] as? String else {
            sendError("geçersiz JSON")
            return
        }
        switch type {
        case "set":
            guard let key = o["key"] as? String else { sendError("anahtar yok"); return }
            handleSet(key, o["value"])
            sendState()
            refreshUI()
            q.asyncAfter(deadline: .now() + 0.3) { self.sendState(); self.refreshUI() }
        case "get":
            sendCaps()
            sendState()
        default:
            break
        }
    }

    private func sendJSON(_ o: [String: Any]) {
        guard let c = getC(), c.backlog < 1_000_000, JSONSerialization.isValidJSONObject(o),
              var d = try? JSONSerialization.data(withJSONObject: o) else { return }
        d.append(10)
        c.send(d)
    }

    private func sendError(_ m: String) { sendJSON(["type": "error", "msg": L(m)]) }

    private func posName(_ p: AVCaptureDevice.Position) -> String {
        switch p {
        case .back: return "back"
        case .front: return "front"
        default: return "unspecified"
        }
    }

    private func sendCaps() {
        let types: [AVCaptureDevice.DeviceType] = [.builtInWideAngleCamera, .builtInUltraWideCamera, .builtInTelephotoCamera]
        let devs = AVCaptureDevice.DiscoverySession(deviceTypes: types, mediaType: .video, position: .unspecified).devices
        var caps: [String: Any] = ["type": "caps"]
        caps["cameras"] = devs.map { (d: AVCaptureDevice) -> [String: Any] in
            ["id": d.uniqueID, "position": posName(d.position), "device_type": d.deviceType.rawValue, "name": d.localizedName]
        }
        if let d = device {
            var best: [String: Double] = [:]
            for f in usableFormats(d) {
                let k = "\(f.w)x\(f.h)"
                best[k] = max(best[k] ?? 0, f.fps)
            }
            let fmts = best.map { (k: String, v: Double) -> [String: Any] in
                let p = k.split(separator: "x")
                let w = Int(p[0]) ?? 0, h = Int(p[1]) ?? 0
                return ["w": w, "h": h, "max_fps": Int(v)]
            }.sorted { (a: [String: Any], b: [String: Any]) -> Bool in
                let aw = a["w"] as? Int ?? 0, bw = b["w"] as? Int ?? 0
                if aw != bw { return aw > bw }
                return (a["max_fps"] as? Int ?? 0) > (b["max_fps"] as? Int ?? 0)
            }
            let f = d.activeFormat
            caps["camera"] = d.uniqueID
            caps["formats"] = fmts
            caps["iso_min"] = fin(Double(f.minISO))
            caps["iso_max"] = fin(Double(f.maxISO))
            caps["exp_min_ns"] = Int(fin(CMTimeGetSeconds(f.minExposureDuration)) * 1e9)
            caps["exp_max_ns"] = Int(fin(CMTimeGetSeconds(f.maxExposureDuration)) * 1e9)
            caps["max_wb_gain"] = fin(Double(d.maxWhiteBalanceGain))
            caps["zoom_min"] = fin(Double(d.minAvailableVideoZoomFactor))
            caps["zoom_max"] = fin(min(Double(d.maxAvailableVideoZoomFactor), 10))
            caps["ev_min"] = fin(Double(d.minExposureTargetBias))
            caps["ev_max"] = fin(Double(d.maxExposureTargetBias))
            caps["af_lock"] = d.isFocusModeSupported(.locked)
            caps["af_lens_position"] = d.isLockingFocusWithCustomLensPositionSupported
            caps["ae_custom"] = d.isExposureModeSupported(.custom)
            caps["wb_gains"] = d.isLockingWhiteBalanceWithCustomDeviceGainsSupported
            caps["focus_point"] = d.isFocusPointOfInterestSupported
            caps["torch"] = d.hasTorch
        }
        caps["codecs"] = ["h264", "hevc"]
        caps["portrait_blur"] = OdakEffects.available
        caps["auto_frame"] = OdakEffects.available
        caps["wifi"] = ["enabled": wifiOn, "ip": odakWifiIP() ?? "", "port_video": 5000, "port_control": 5001] as [String: Any]
        sendJSON(caps)
    }

    private func safeGains(_ g: AVCaptureDevice.WhiteBalanceGains, _ d: AVCaptureDevice) -> AVCaptureDevice.WhiteBalanceGains {
        let m = d.maxWhiteBalanceGain
        var r = g
        r.redGain = clamp(g.redGain.isFinite ? g.redGain : 1, 1, m)
        r.greenGain = clamp(g.greenGain.isFinite ? g.greenGain : 1, 1, m)
        r.blueGain = clamp(g.blueGain.isFinite ? g.blueGain : 1, 1, m)
        return r
    }

    private func sendState() {
        var s: [String: Any] = [
            "type": "state",
            "w": curW, "h": curH, "fps": curFps, "bitrate": bitrate,
            "thermal": thermalName(),
            "streaming": getV() != nil,
        ]
        if let d = device {
            s["camera"] = d.uniqueID
            s["ae"] = d.exposureMode == .custom ? "manual" : "auto"
            s["iso"] = fin(Double(d.iso))
            s["exposure_ns"] = Int(fin(CMTimeGetSeconds(d.exposureDuration)) * 1e9)
            s["ev"] = fin(Double(d.exposureTargetBias))
            s["af"] = d.focusMode == .locked ? "manual" : "auto"
            s["lens_position"] = fin(Double(d.lensPosition))
            s["awb"] = d.whiteBalanceMode == .continuousAutoWhiteBalance ? "auto" : (awbMode == "lock" ? "lock" : "manual")
            let t = d.temperatureAndTintValues(for: safeGains(d.deviceWhiteBalanceGains, d))
            s["kelvin"] = fin(Double(t.temperature))
            s["tint"] = fin(Double(t.tint))
            s["zoom"] = fin(Double(d.videoZoomFactor))
            s["torch"] = d.torchMode == .on
        }
        s["codec"] = codec
        s["portrait_blur"] = blurOn
        s["blur_strength"] = blurStrength
        s["auto_frame"] = autoFrameOn
        s["wifi_enabled"] = wifiOn
        s["ip"] = odakWifiIP() ?? ""
        s["effects_reduced"] = thermalReduced
        sendJSON(s)
    }

    private func configure(_ body: (AVCaptureDevice) -> Void) {
        guard let d = device else { sendError("kamera yok"); return }
        do { try d.lockForConfiguration() } catch { sendError("kamera ayarı kilitlenemedi"); return }
        body(d)
        d.unlockForConfiguration()
    }

    private func applyManualExposure(_ d: AVCaptureDevice) {
        guard d.isExposureModeSupported(.custom) else { sendError("manuel pozlama desteklenmiyor"); return }
        let f = d.activeFormat
        let iso = clamp(manISO ?? d.iso, f.minISO, f.maxISO)
        let lo = fin(CMTimeGetSeconds(f.minExposureDuration))
        let hi = fin(CMTimeGetSeconds(f.maxExposureDuration))
        let cur = manDurSec ?? fin(CMTimeGetSeconds(d.exposureDuration))
        let sec = clamp(cur, lo, max(lo, hi))
        d.setExposureModeCustom(duration: CMTimeMakeWithSeconds(sec, preferredTimescale: 1_000_000_000),
                                iso: iso, completionHandler: nil)
    }

    private func applyManualWB(_ d: AVCaptureDevice) {
        guard d.isLockingWhiteBalanceWithCustomDeviceGainsSupported else { sendError("manuel beyaz dengesi desteklenmiyor"); return }
        let tt = AVCaptureDevice.WhiteBalanceTemperatureAndTintValues(temperature: kelvin, tint: tint)
        let g = safeGains(d.deviceWhiteBalanceGains(for: tt), d)
        d.setWhiteBalanceModeLocked(with: g, completionHandler: nil)
        awbMode = "manual"
    }

    private func handleSet(_ key: String, _ v: Any?) {
        switch key {
        case "camera":
            guard let id = v as? String, let nd = AVCaptureDevice(uniqueID: id) else { sendError("bilinmeyen kamera"); return }
            switchCamera(nd)
            sendCaps()
        case "format":
            guard let o = v as? [String: Any], let w = dbl(o["w"]), let h = dbl(o["h"]) else { sendError("format: w,h,fps gerekli"); return }
            let fps = dbl(o["fps"]) ?? 30
            if w * h > 1920 * 1080 && codec != "hevc" { sendError("4K yalnız HEVC ile: önce codec hevc seçin"); return }
            if !applyFormat(Int(w), Int(h), Int(fps)) { sendError("format desteklenmiyor") }
            checkThermal()
            videoQueue.async { self.forceKey = true }
            sendCaps()
        case "bitrate":
            guard let b = dbl(v) else { sendError("bitrate sayı olmalı"); return }
            bitrate = Int(clamp(b, 500_000, 100_000_000))
            videoQueue.async { self.applyBitrate() }
        case "ae":
            guard let m = v as? String else { sendError("ae: auto|manual"); return }
            configure { d in
                if m == "auto" {
                    if d.isExposureModeSupported(.continuousAutoExposure) { d.exposureMode = .continuousAutoExposure }
                } else if m == "manual" {
                    applyManualExposure(d)
                } else {
                    sendError("ae: auto|manual")
                }
            }
        case "iso":
            guard let x = dbl(v) else { sendError("iso sayı olmalı"); return }
            manISO = Float(x)
            configure { d in applyManualExposure(d) }
        case "exposure_ns":
            guard let x = dbl(v) else { sendError("exposure_ns sayı olmalı"); return }
            manDurSec = x / 1e9
            configure { d in applyManualExposure(d) }
        case "ev":
            guard let x = dbl(v) else { sendError("ev sayı olmalı"); return }
            configure { d in
                d.setExposureTargetBias(clamp(Float(x), d.minExposureTargetBias, d.maxExposureTargetBias), completionHandler: nil)
            }
        case "af":
            guard let m = v as? String else { sendError("af: auto|manual"); return }
            configure { d in
                if m == "auto" {
                    if d.isFocusModeSupported(.continuousAutoFocus) { d.focusMode = .continuousAutoFocus }
                } else if m == "manual" {
                    if d.isLockingFocusWithCustomLensPositionSupported {
                        d.setFocusModeLocked(lensPosition: clamp(manLens ?? d.lensPosition, 0, 1), completionHandler: nil)
                    } else if d.isFocusModeSupported(.locked) {
                        d.focusMode = .locked
                    } else {
                        sendError("manuel odak desteklenmiyor")
                    }
                } else {
                    sendError("af: auto|manual")
                }
            }
        case "lens_position":
            guard let x = dbl(v) else { sendError("lens_position sayı olmalı"); return }
            manLens = clamp(Float(x), 0, 1)
            configure { d in
                if d.isLockingFocusWithCustomLensPositionSupported {
                    d.setFocusModeLocked(lensPosition: manLens ?? 0, completionHandler: nil)
                } else {
                    sendError("lens_position desteklenmiyor")
                }
            }
        case "focus_point":
            guard let o = v as? [String: Any], let x = dbl(o["x"]), let y = dbl(o["y"]) else { sendError("focus_point: x,y gerekli"); return }
            let p = CGPoint(x: clamp(x, 0, 1), y: clamp(y, 0, 1))
            configure { d in
                if d.isFocusPointOfInterestSupported { d.focusPointOfInterest = p }
                if d.isExposurePointOfInterestSupported { d.exposurePointOfInterest = p }
                if d.isFocusModeSupported(.autoFocus) { d.focusMode = .autoFocus }
                if d.exposureMode != .custom && d.isExposureModeSupported(.continuousAutoExposure) {
                    d.exposureMode = .continuousAutoExposure
                }
            }
        case "awb":
            guard let m = v as? String else { sendError("awb: auto|manual|lock"); return }
            configure { d in
                switch m {
                case "auto":
                    if d.isWhiteBalanceModeSupported(.continuousAutoWhiteBalance) { d.whiteBalanceMode = .continuousAutoWhiteBalance }
                    awbMode = "auto"
                case "manual":
                    applyManualWB(d)
                case "lock":
                    if d.isWhiteBalanceModeSupported(.locked) { d.whiteBalanceMode = .locked; awbMode = "lock" }
                    else { sendError("beyaz dengesi kilidi desteklenmiyor") }
                default:
                    sendError("awb: auto|manual|lock")
                }
            }
        case "kelvin":
            guard let x = dbl(v) else { sendError("kelvin sayı olmalı"); return }
            kelvin = clamp(Float(x), 2000, 10000)
            configure { d in applyManualWB(d) }
        case "tint":
            guard let x = dbl(v) else { sendError("tint sayı olmalı"); return }
            tint = clamp(Float(x), -150, 150)
            configure { d in applyManualWB(d) }
        case "zoom":
            guard let x = dbl(v) else { sendError("zoom sayı olmalı"); return }
            configure { d in
                let hi = min(d.maxAvailableVideoZoomFactor, 10)
                d.videoZoomFactor = clamp(CGFloat(x), d.minAvailableVideoZoomFactor, max(d.minAvailableVideoZoomFactor, hi))
            }
        case "torch":
            guard let on = (v as? NSNumber)?.boolValue else { sendError("torch: bool"); return }
            configure { d in
                if d.hasTorch && d.isTorchAvailable { d.torchMode = on ? .on : .off }
                else { sendError("fener yok") }
            }
        case "codec":
            guard let c = v as? String, c == "h264" || c == "hevc" else { sendError("codec: h264|hevc"); return }
            setCodec(c)
            sendCaps()
        case "portrait_blur":
            guard let on = (v as? NSNumber)?.boolValue else { sendError("portrait_blur: bool"); return }
            if on && !OdakEffects.available { sendError("bulanık arka plan desteklenmiyor"); return }
            blurOn = on
            pushFx()
            checkThermal()
        case "blur_strength":
            guard let x = dbl(v) else { sendError("blur_strength sayı olmalı"); return }
            blurStrength = clamp(x, 0, 1)
            pushFx()
        case "auto_frame":
            guard let on = (v as? NSNumber)?.boolValue else { sendError("auto_frame: bool"); return }
            if on && !OdakEffects.available { sendError("otomatik kadraj desteklenmiyor"); return }
            autoFrameOn = on
            pushFx()
            checkThermal()
        case "wifi_enabled":
            // v1 güvenlik: Wi-Fi kapalı (SECURITY-DECISIONS 7), yalnız USB; açma isteği reddedilir.
            guard let on = (v as? NSNumber)?.boolValue else { sendError("wifi_enabled: bool"); return }
            if on { sendError("wifi kapalı"); return }
            setWifi(false)
        default:
            sendError(L("bilinmeyen anahtar") + ": \(key)")
        }
    }
}
