import AVFoundation
import CoreMedia
import UIKit

/// Annex-B HEVC erişim birimini AVSampleBufferDisplayLayer'a doğrudan verir (tampon yok).
/// Yalnız ağ kuyruğundan çağrılır.
final class FluxDecoder {
    private let layer: AVSampleBufferDisplayLayer
    private var format: CMVideoFormatDescription?
    private var sets: [[UInt8]] = []
    private var anahtarBekle = true
    private var bekleyen = false
    /// Verilen bir kare sonraki kareye kadar hata vermedi: görüntü gerçekten ekranda.
    private(set) var gosterildi = false

    init(layer: AVSampleBufferDisplayLayer) { self.layer = layer }

    func sifirla(sil: Bool) {
        format = nil
        sets = []
        anahtarBekle = true
        bekleyen = false
        gosterildi = false
        if sil {
            // Son görüntüyü silmek CALayer'a dokunur; ana thread'de.
            DispatchQueue.main.async { [layer] in layer.flushAndRemoveImage() }
        } else {
            layer.flush()
        }
    }

    /// true: kare katmana verildi.
    func kare(_ d: Data, from bas: Int) -> Bool {
        if bekleyen {
            bekleyen = false
            if layer.status != .failed { gosterildi = true }
        }
        // Hata ya da arka plandan dönüş: katman flush'sız çözmez. Sonraki VPS/SPS/PPS ile toparlanır.
        if layer.status == .failed || layer.requiresFlushToResumeDecoding {
            layer.flush()
            anahtarBekle = true
        }
        let ok = d.withUnsafeBytes { (raw: UnsafeRawBufferPointer) -> Bool in
            self.coz(raw.bindMemory(to: UInt8.self), bas)
        }
        if ok { bekleyen = true }
        return ok
    }

    private func coz(_ b: UnsafeBufferPointer<UInt8>, _ bas: Int) -> Bool {
        guard let taban = b.baseAddress else { return false }
        var vps: [UInt8]?, sps: [UInt8]?, pps: [UInt8]?
        var irap = false
        var dilimler: [Range<Int>] = []
        var toplam = 0
        for r in FluxDecoder.nalAraliklari(b, bas) {
            let tur = (b[r.lowerBound] >> 1) & 0x3F
            switch tur {
            case 32: vps = Array(b[r])
            case 33: sps = Array(b[r])
            case 34: pps = Array(b[r])
            case 35: continue // AUD
            default:
                if tur >= 16 && tur <= 23 { irap = true }
                dilimler.append(r)
                toplam += 4 + r.count
            }
        }

        if let v = vps, let s = sps, let p = pps, [v, s, p] != sets,
           let f = FluxDecoder.formatYap([v, s, p]) {
            format = f
            sets = [v, s, p]
        }
        // Parametre kümeleri anahtar kareyle gelir; intra-refresh akışında ilk kare IRAP olmayabilir.
        if anahtarBekle {
            guard irap || vps != nil else { return false }
            anahtarBekle = false
        }
        guard let f = format, toplam > 0 else { return false }
        // Çözücü yetişemiyorsa kareyi at; katmanın iç kuyruğu büyümesin (ACK yine gider).
        guard layer.isReadyForMoreMediaData else { return false }

        // NAL'ler doğrudan blok tampona yazılır (4 bayt uzunluk + gövde); ara kopya yok.
        var bb: CMBlockBuffer?
        guard CMBlockBufferCreateWithMemoryBlock(
            allocator: kCFAllocatorDefault, memoryBlock: nil, blockLength: toplam,
            blockAllocator: kCFAllocatorDefault, customBlockSource: nil, offsetToData: 0,
            dataLength: toplam, flags: kCMBlockBufferAssureMemoryNowFlag, blockBufferOut: &bb) == kCMBlockBufferNoErr,
              let bb else { return false }
        var ofs = 0
        for r in dilimler {
            var n = UInt32(r.count).bigEndian
            guard CMBlockBufferReplaceDataBytes(with: &n, blockBuffer: bb,
                                                offsetIntoDestination: ofs, dataLength: 4) == kCMBlockBufferNoErr,
                  CMBlockBufferReplaceDataBytes(with: UnsafeRawPointer(taban + r.lowerBound), blockBuffer: bb,
                                                offsetIntoDestination: ofs + 4, dataLength: r.count) == kCMBlockBufferNoErr
            else { return false }
            ofs += 4 + r.count
        }

        var sb: CMSampleBuffer?
        var boy = toplam
        guard CMSampleBufferCreateReady(
            allocator: kCFAllocatorDefault, dataBuffer: bb, formatDescription: f,
            sampleCount: 1, sampleTimingEntryCount: 0, sampleTimingArray: nil,
            sampleSizeEntryCount: 1, sampleSizeArray: &boy, sampleBufferOut: &sb) == noErr,
              let sb else { return false }

        if let arr = CMSampleBufferGetSampleAttachmentsArray(sb, createIfNecessary: true),
           CFArrayGetCount(arr) > 0 {
            let dict = unsafeBitCast(CFArrayGetValueAtIndex(arr, 0), to: CFMutableDictionary.self)
            CFDictionarySetValue(dict,
                                 Unmanaged.passUnretained(kCMSampleAttachmentKey_DisplayImmediately).toOpaque(),
                                 Unmanaged.passUnretained(kCFBooleanTrue).toOpaque())
        }
        layer.enqueue(sb)
        return true
    }

    private static func formatYap(_ s: [[UInt8]]) -> CMVideoFormatDescription? {
        let ptrs = s.map { a -> UnsafeMutablePointer<UInt8> in
            let p = UnsafeMutablePointer<UInt8>.allocate(capacity: a.count)
            p.initialize(from: a, count: a.count)
            return p
        }
        defer { ptrs.forEach { $0.deallocate() } }
        let cp = ptrs.map { UnsafePointer($0) }
        let boy = s.map { $0.count }
        var f: CMFormatDescription?
        let st = CMVideoFormatDescriptionCreateFromHEVCParameterSets(
            allocator: kCFAllocatorDefault, parameterSetCount: s.count,
            parameterSetPointers: cp, parameterSetSizes: boy,
            nalUnitHeaderLength: 4, extensions: nil, formatDescriptionOut: &f)
        return st == noErr ? f : nil
    }

    /// Başlangıç kodlarıyla (00 00 01 / 00 00 00 01) ayrılmış NAL aralıkları.
    static func nalAraliklari(_ b: UnsafeBufferPointer<UInt8>, _ bas: Int) -> [Range<Int>] {
        var out: [Range<Int>] = []
        var i = bas
        var start = -1
        let n = b.count
        while i + 2 < n {
            if b[i + 2] > 1 { i += 3; continue }
            if b[i] == 0 && b[i + 1] == 0 && b[i + 2] == 1 {
                if start >= 0 {
                    var e = i
                    while e > start && b[e - 1] == 0 { e -= 1 }
                    if e > start { out.append(start..<e) }
                }
                i += 3
                start = i
            } else {
                i += 1
            }
        }
        if start >= 0 && start < n { out.append(start..<n) }
        return out
    }
}

/// Videoyu gösterir; dokunuş yalnız kapsülü gizler/gösterir (telefon fareyi yönetmez).
/// Dikeyde (rot=1) dönüşü SwiftUI yapar (FluxEkrani); burada yalnız açı hesaplanır.
final class FluxVideoView: UIView {
    /// Cihazda dik tutulunca içerik baş aşağı çıkarsa -1 yap.
    static let donusIsareti: CGFloat = 1

    let goruntu = AVSampleBufferDisplayLayer()

    var dikey = false { didSet { if dikey != oldValue { yonGuncelle() } } }
    var dokundu: (() -> Void)?
    var aciDegisti: ((Double) -> Void)?   // derece; video ve arayüz aynı açıyla döner
    private var aci: CGFloat = 0

    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundColor = .black
        goruntu.videoGravity = .resizeAspect
        // Masaüstü HDR'de SDR beyazları da yüksek seviyede gelir; tam HDR ekranı göz alacak kadar parlatır.
        // constrainedHigh: gerçek parlak noktalar korunur, genel parlaklık normal kalır.
        goruntu.preferredDynamicRange = .constrainedHigh
        goruntu.backgroundColor = UIColor.black.cgColor
        layer.addSublayer(goruntu)
        addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(dokunuldu)))
    }

    required init?(coder: NSCoder) { fatalError() }

    override func layoutSubviews() {
        super.layoutSubviews()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        goruntu.frame = bounds
        CATransaction.commit()
        // Kapak dikeyden yataya dönünce boyut değişir; atlanan yön hesabı burada tamamlanır.
        if dikey { DispatchQueue.main.async { [weak self] in self?.yonGuncelle() } }
    }

    /// Yön bildirimleri yalnız görünüm penceredeyken (kapak açıkken) dinlenir.
    private var izliyor = false
    private func izle(_ ac: Bool) {
        guard ac != izliyor else { return }
        izliyor = ac
        let nc = NotificationCenter.default
        if ac {
            UIDevice.current.beginGeneratingDeviceOrientationNotifications()
            nc.addObserver(self, selector: #selector(cevrildi),
                           name: UIDevice.orientationDidChangeNotification, object: nil)
        } else {
            nc.removeObserver(self, name: UIDevice.orientationDidChangeNotification, object: nil)
            UIDevice.current.endGeneratingDeviceOrientationNotifications()
        }
    }

    /// Pencere hep yatay. landscapeRight'ta (ev tuşu sağda) cihazın üstü pencerenin solundadır:
    /// içeriğin üstünü oraya getirmek y-aşağı eksende saat yönü tersine, yani -90°.
    /// landscapeLeft'te üst sağdadır: +90°.
    private func yonGuncelle() {
        let io = window?.windowScene?.effectiveGeometry.interfaceOrientation ?? .landscapeRight
        // Helm'de kapak dikeyden açılır; pencere henüz yataya dönmediyse hesap yapılmaz (layoutSubviews tamamlar).
        guard io.isLandscape else { return }
        let yeni: CGFloat = dikey ? FluxVideoView.donusIsareti * (io == .landscapeLeft ? .pi / 2 : -.pi / 2) : 0
        guard yeni != aci else { return }
        aci = yeni
        aciDegisti?(Double(yeni) * 180 / .pi)
    }

    @objc private func cevrildi() {
        // Pencere yönü cihaz bildiriminden biraz sonra oturur.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.4) { [weak self] in self?.yonGuncelle() }
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        izle(window != nil)
        yonGuncelle()
    }

    @objc private func dokunuldu() { dokundu?() }
}
