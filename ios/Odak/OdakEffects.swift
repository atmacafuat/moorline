import Foundation
import CoreImage
import CoreVideo
import Metal
import Vision

private func clampf(_ x: CGFloat, _ lo: CGFloat, _ hi: CGFloat) -> CGFloat { min(max(x, lo), hi) }

/// Bulanık arka plan + otomatik kadraj + dikey karenin yataya kesilmesi, kodlayıcıdan önce.
/// process/configure yalnız videoQueue'dan çağrılır; Vision kendi kuyruğunda çalışır,
/// sonucu videoQueue'ya geri yazar. İkisi de kapalıyken kare hiç dokunulmadan geçer.
final class OdakEffects {
    static let available: Bool = MTLCreateSystemDefaultDevice() != nil

    private(set) var blur = false
    private var strength: CGFloat = 0.5
    private(set) var autoFrame = false
    private var reduced = false

    private let owner: DispatchQueue
    private let visionQ = DispatchQueue(label: "odak.vision")
    private let ctx: CIContext?
    private let segReq = VNGeneratePersonSegmentationRequest()
    private let faceReq = VNDetectFaceRectanglesRequest()
    private let rec709 = CGColorSpace(name: CGColorSpace.itur_709)

    private var busy = false
    private var frameNo = 0
    private var lastFaceRun: TimeInterval = 0
    private var mask: CVPixelBuffer?
    private var faceBox: CGRect?          // normalize, sol alt köken (Vision = Core Image)
    private var faceSeen: TimeInterval = 0

    // Kadraj: normalize merkez + boy (kaynak en-boy oranı korunur, z = 1 tam kare)
    private var tx: CGFloat = 0.5, ty: CGFloat = 0.5, tz: CGFloat = 1
    private var cx: CGFloat = 0.5, cy: CGFloat = 0.5, cz: CGFloat = 1
    private var lastT: TimeInterval = 0

    private var pool: CVPixelBufferPool?
    private var poolW = 0
    private var poolH = 0

    init(queue: DispatchQueue) {
        owner = queue
        if let dev = MTLCreateSystemDefaultDevice() {
            ctx = CIContext(mtlDevice: dev, options: [.cacheIntermediates: false])
        } else {
            ctx = nil
        }
        segReq.qualityLevel = .balanced
        segReq.outputPixelFormat = kCVPixelFormatType_OneComponent8
    }

    func configure(blur b: Bool, strength s: Double, autoFrame a: Bool, reduced r: Bool) {
        blur = b && ctx != nil
        strength = CGFloat(min(max(s, 0), 1))
        autoFrame = a && ctx != nil
        reduced = r
        if !blur { mask = nil }
        if !autoFrame {
            faceBox = nil
            tx = 0.5; ty = 0.5; tz = 1
            cx = 0.5; cy = 0.5; cz = 1
        }
        if !blur && !autoFrame { pool = nil }
    }

    /// Kodlayıcıya gidecek kareyi döndürür: her zaman yatay (uzun kenar genişlik), boyutu döndürmeyle değişmez.
    /// Dikey kare (telefon dik) ortadan çıkış en-boy oranında kesilip büyütülür.
    /// Yatay ve efekt kapalıysa ya da bir şey ters giderse kaynak kare.
    func process(_ pb: CVPixelBuffer) -> CVPixelBuffer {
        let w = CVPixelBufferGetWidth(pb), h = CVPixelBufferGetHeight(pb)
        let portrait = h > w
        guard blur || autoFrame || portrait, let ctx = ctx, w > 0, h > 0 else { return pb }
        let now = ProcessInfo.processInfo.systemUptime
        frameNo &+= 1
        schedule(pb, now)

        let src = CIImage(cvPixelBuffer: pb)
        let ext = src.extent
        guard ext.width > 0, ext.height > 0 else { return pb }
        var img = src

        // Çıkış: yatay, kaynağın kısa kenarı yükseklik. base = kaynakta bu orandaki orta bölge.
        let ow = max(w, h), oh = min(w, h)
        let outRect = CGRect(x: 0, y: 0, width: ow, height: oh)
        var base = ext
        if portrait {
            let bh = ext.width * CGFloat(oh) / CGFloat(ow)
            base = CGRect(x: ext.minX, y: ext.midY - bh / 2, width: ext.width, height: bh)
        }

        if blur, let m = mask {
            let mi = CIImage(cvPixelBuffer: m)
            if mi.extent.width > 0 && mi.extent.height > 0 {
                let maskImg = mi.transformed(by: CGAffineTransform(scaleX: ext.width / mi.extent.width,
                                                                   y: ext.height / mi.extent.height))
                // Arka plan çeyrek çözünürlükte bulanıklaştırılır (ucuz), sonra büyütülür.
                let k: CGFloat = 0.25
                let sigma = (2 + strength * 30) * CGFloat(ow) / 1920 * k
                let bg = src.clampedToExtent()
                    .transformed(by: CGAffineTransform(scaleX: k, y: k))
                    .applyingGaussianBlur(sigma: Double(max(sigma, 0.5)))
                    .transformed(by: CGAffineTransform(scaleX: 1 / k, y: 1 / k))
                    .cropped(to: ext)
                img = src.applyingFilter("CIBlendWithMask", parameters: [
                    kCIInputBackgroundImageKey: bg,
                    kCIInputMaskImageKey: maskImg,
                ])
            }
        }

        var r = base
        if autoFrame {
            updateCrop(now, base: CGRect(x: (base.minX - ext.minX) / ext.width, y: (base.minY - ext.minY) / ext.height,
                                         width: base.width / ext.width, height: base.height / ext.height))
            r = CGRect(x: base.minX + (cx - cz / 2) * base.width, y: base.minY + (cy - cz / 2) * base.height,
                       width: cz * base.width, height: cz * base.height)
        }
        if r != outRect {
            let s = CGFloat(ow) / r.width
            let t = CGAffineTransform(translationX: -r.minX, y: -r.minY)
                .concatenating(CGAffineTransform(scaleX: s, y: s))
            img = img.clampedToExtent().transformed(by: t).cropped(to: outRect)
        }

        guard let out = outBuffer(ow, oh) else { return pb }
        CVBufferPropagateAttachments(pb, out)
        ctx.render(img, to: out, bounds: outRect, colorSpace: rec709)
        return out
    }

    // MARK: Vision

    private func schedule(_ pb: CVPixelBuffer, _ now: TimeInterval) {
        if busy { return }
        let doSeg = blur && frameNo % (reduced ? 4 : 2) == 0
        let doFace = autoFrame && now - lastFaceRun >= (reduced ? 0.2 : 0.1)
        if !doSeg && !doFace { return }
        busy = true
        if doFace { lastFaceRun = now }
        let fast = reduced
        visionQ.async { [weak self] in
            guard let self = self else { return }
            var reqs: [VNRequest] = []
            if doSeg {
                self.segReq.qualityLevel = fast ? .fast : .balanced
                reqs.append(self.segReq)
            }
            if doFace { reqs.append(self.faceReq) }
            var m: CVPixelBuffer?
            var box: CGRect?
            let handler = VNImageRequestHandler(cvPixelBuffer: pb, orientation: .up, options: [:])
            do {
                try handler.perform(reqs)
                if doSeg { m = self.segReq.results?.first?.pixelBuffer }
                if doFace, let faces = self.faceReq.results, let f0 = faces.first {
                    box = faces.dropFirst().reduce(f0.boundingBox) { $0.union($1.boundingBox) }
                }
            } catch {
                // kare atlanır, son maske/kadraj kullanılmaya devam eder
            }
            self.owner.async {
                self.busy = false
                if let m = m, self.blur { self.mask = m }
                if let b = box, self.autoFrame {
                    self.faceBox = b
                    self.faceSeen = ProcessInfo.processInfo.systemUptime
                }
            }
        }
    }

    // MARK: Otomatik kadraj

    /// nb: kesilebilir bölge (kaynağa göre normalize). Kadraj değerleri bu bölgeye göredir.
    private func updateCrop(_ now: TimeInterval, base nb: CGRect) {
        var nz: CGFloat = 1, nx: CGFloat = 0.5, ny: CGFloat = 0.5
        if let f0 = faceBox, now - faceSeen < 2 {
            let f = CGRect(x: (f0.minX - nb.minX) / nb.width, y: (f0.minY - nb.minY) / nb.height,
                           width: f0.width / nb.width, height: f0.height / nb.height)
            // Yüz kadraj yüksekliğinin ~1/3,5'i; en fazla 2× yakınlaşma.
            nz = clampf(max(f.height * 3.5, f.width * 1.6), 0.5, 1)
            nx = f.midX
            ny = f.midY - 0.1 * nz   // baş boşluğu: yüz merkezi üstten %40'ta
        }
        nx = clampf(nx, nz / 2, 1 - nz / 2)
        ny = clampf(ny, nz / 2, 1 - nz / 2)
        // Ölü bölge: küçük oynamalarda hedef değişmez (titreme yok).
        if abs(nx - tx) > 0.04 || abs(ny - ty) > 0.04 || abs(nz - tz) > 0.06 {
            tx = nx; ty = ny; tz = nz
        }
        let dt = min(max(now - lastT, 0), 0.1)
        lastT = now
        let a = CGFloat(1 - exp(-dt / 0.4))   // ~0,4 sn zaman sabiti, üstel yumuşatma
        cz += (tz - cz) * a
        cx += (tx - cx) * a
        cy += (ty - cy) * a
        cx = clampf(cx, cz / 2, 1 - cz / 2)
        cy = clampf(cy, cz / 2, 1 - cz / 2)
    }

    // MARK: Çıkış tamponu

    private func outBuffer(_ w: Int, _ h: Int) -> CVPixelBuffer? {
        if pool == nil || w != poolW || h != poolH {
            let attrs: [String: Any] = [
                kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
                kCVPixelBufferWidthKey as String: w,
                kCVPixelBufferHeightKey as String: h,
                kCVPixelBufferIOSurfacePropertiesKey as String: [String: Any](),
                kCVPixelBufferMetalCompatibilityKey as String: true,
            ]
            var p: CVPixelBufferPool?
            CVPixelBufferPoolCreate(nil, nil, attrs as CFDictionary, &p)
            pool = p
            poolW = w
            poolH = h
        }
        guard let p = pool else { return nil }
        var out: CVPixelBuffer?
        let st = CVPixelBufferPoolCreatePixelBuffer(nil, p, &out)
        return st == kCVReturnSuccess ? out : nil
    }
}
