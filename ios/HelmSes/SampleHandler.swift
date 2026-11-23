import AVFoundation
import CoreMedia
import Network
import ReplayKit
import UIKit

// Conch ses yayını (docs/protocol-conch.md "Yol 2"): yalnız uygulama sesi, 48k/2/s16le, ~10 ms paket.
// Yalnız USB: 127.0.0.1:5310 dinler (PC usbmux ile gelir). Wi-Fi v1'de kapalı (SECURITY-DECISIONS #13): ağdan PC'ye bağlanılmaz.
// Bellek sınırı ~50 MB: tüm tamponlar başta ayrılır; paketler sabit halkadan kopyasız gider.
// Kopma ya da sessizlikte yayın açık kalır; yalnız kullanıcı bitirir.
final class SampleHandler: RPBroadcastSampleHandler, @unchecked Sendable {
    // Tüm durum bu kuyrukta (örnek işleme q.sync ile, ağ geri çağrıları da burada).
    private let q = DispatchQueue(label: "conch.ses")

    private static let kare = 480                    // 10 ms @ 48 kHz
    private static let pcmBayt = kare * 4            // 2 kanal × s16
    private static let paketBayt = 12 + pcmBayt      // u32 uzunluk + u64 pts + PCM
    private static let yuva = 64                     // halka: 640 ms
    private static let enCokYolda = 48               // bunu aşınca paket düşer (PC yavaş / ağ tıkalı)

    private let cikisBicim: AVAudioFormat
    private var donusturucu: AVAudioConverter?
    private var sonAsbd: AudioStreamBasicDescription?   // ham gelen biçim (AVAudioFormat bayrakları düzeltebilir; karşılaştırma bununla)
    private var giris: AVAudioPCMBuffer?
    private var takas = false                        // gelen örnek big-endian
    private let cikis: AVAudioPCMBuffer

    // Bekleyen PCM (10 ms'ye tamamlanmamış artık) ve paket halkası.
    private let fifoKare = 16384
    private let fifo: UnsafeMutablePointer<Int16>
    private var fifoDolu = 0
    private var fifoPts: UInt64 = 0
    private let halka: UnsafeMutableRawPointer
    private var siradaki = 0
    private var yolda = 0
    private var dusen = 0
    private var tepe: Int32 = 0                      // son durum yazımından beri en büyük örnek (seviye)
    private var tikSay = 0

    private var dinleyici: NWListener?
    private var usb: NWConnection?
    private var usbHazir = false
    private var calisiyor = false
    private var zaman: DispatchSourceTimer?
    private var baslik = Data()

    override init() {
        let b = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 48000, channels: 2, interleaved: true)!
        cikisBicim = b
        cikis = AVAudioPCMBuffer(pcmFormat: b, frameCapacity: 8192)!
        fifo = .allocate(capacity: fifoKare * 2)
        halka = .allocate(byteCount: Self.yuva * Self.paketBayt, alignment: 8)
        super.init()
    }

    deinit {
        fifo.deallocate()
        halka.deallocate()
    }

    // MARK: Yayın yaşam döngüsü

    override func broadcastStarted(withSetupInfo setupInfo: [String: NSObject]?) {
        let json = "{\"v\":1,\"sr\":48000,\"ch\":2,\"fmt\":\"s16le\"}\n"
        q.sync {
            baslik = Data(json.utf8)
            calisiyor = true
            dinle()
            let t = DispatchSource.makeTimerSource(queue: q)
            t.schedule(deadline: .now() + 0.25, repeating: 0.25)   // seviye 4/sn; dinleyici düşerse 2 sn'de bir yeniden
            t.setEventHandler { [weak self] in self?.tik() }
            t.resume()
            zaman = t
        }
        durumYaz("bekliyor")
    }

    override func broadcastFinished() {
        q.sync {
            calisiyor = false
            zaman?.cancel(); zaman = nil
            dinleyici?.cancel(); dinleyici = nil
            usb?.cancel(); usb = nil
        }
        durumYaz("kapali")
    }

    override func processSampleBuffer(_ sampleBuffer: CMSampleBuffer, with sampleBufferType: RPSampleBufferType) {
        // Video ve mikrofon örnekleri hemen bırakılır (bellek).
        guard sampleBufferType == .audioApp else { return }
        q.sync { isle(sampleBuffer) }
    }

    // MARK: Ses

    private func isle(_ sb: CMSampleBuffer) {
        guard calisiyor, usbHazir,
              let fd = CMSampleBufferGetFormatDescription(sb),
              let asbdP = CMAudioFormatDescriptionGetStreamBasicDescription(fd) else { return }
        let n = CMSampleBufferGetNumSamples(sb)
        guard n > 0 else { return }
        var asbd = asbdP.pointee
        let be = asbd.mFormatFlags & kAudioFormatFlagIsBigEndian != 0
        asbd.mFormatFlags &= ~kAudioFormatFlagIsBigEndian

        // Biçim değişince (ya da tampon küçük kalınca) yeniden kur; normal akışta ayırma yok.
        let ayni = sonAsbd.map {
            $0.mSampleRate == asbd.mSampleRate && $0.mChannelsPerFrame == asbd.mChannelsPerFrame
                && $0.mFormatFlags == asbd.mFormatFlags && $0.mBitsPerChannel == asbd.mBitsPerChannel
                && $0.mFormatID == asbd.mFormatID
        } ?? false
        if !ayni || (giris?.frameCapacity ?? 0) < AVAudioFrameCount(n) {
            guard let b = AVAudioFormat(streamDescription: &asbd),
                  let g = AVAudioPCMBuffer(pcmFormat: b, frameCapacity: AVAudioFrameCount(max(n, 4096))) else { return }
            sonAsbd = asbd
            giris = g
            donusturucu = b == cikisBicim ? nil : AVAudioConverter(from: b, to: cikisBicim)
        }
        takas = be
        guard let giris else { return }
        giris.frameLength = AVAudioFrameCount(n)
        guard CMSampleBufferCopyPCMDataIntoAudioBufferList(sb, at: 0, frameCount: Int32(n),
                                                           into: giris.mutableAudioBufferList) == noErr else { return }
        if takas { ters(giris) }

        let pts = CMSampleBufferGetPresentationTimeStamp(sb)
        let ns = pts.isValid ? UInt64(max(0, CMTimeGetSeconds(pts)) * 1_000_000_000) : 0
        if fifoDolu == 0 { fifoPts = ns }

        if let d = donusturucu {
            var verildi = false
            var hata: NSError?
            cikis.frameLength = 0
            let durum = d.convert(to: cikis, error: &hata) { _, st in
                if verildi { st.pointee = .noDataNow; return nil }
                verildi = true
                st.pointee = .haveData
                return giris
            }
            guard durum != .error else { return }
            ekle(cikis)
        } else {
            ekle(giris)
        }
    }

    // Big-endian örneği yerinde çevirir (ReplayKit uygulama sesi bazen BE gelir).
    private func ters(_ b: AVAudioPCMBuffer) {
        let liste = UnsafeMutableAudioBufferListPointer(b.mutableAudioBufferList)
        let genislik = Int(b.format.streamDescription.pointee.mBitsPerChannel / 8)
        for buf in liste {
            guard let p = buf.mData else { continue }
            if genislik == 2 {
                let s = p.assumingMemoryBound(to: UInt16.self)
                for i in 0..<Int(buf.mDataByteSize) / 2 { s[i] = s[i].byteSwapped }
            } else if genislik == 4 {
                let s = p.assumingMemoryBound(to: UInt32.self)
                for i in 0..<Int(buf.mDataByteSize) / 4 { s[i] = s[i].byteSwapped }
            }
        }
    }

    // 48k/2/s16 serpiştirilmiş tamponu FIFO'ya ekler, dolan her 480 kareyi paketler.
    private func ekle(_ b: AVAudioPCMBuffer) {
        guard let kaynak = b.int16ChannelData?[0] else { return }
        var kalan = Int(b.frameLength)
        var ofs = 0
        while kalan > 0 {
            let al = min(kalan, Self.kare - fifoDolu)
            (fifo + fifoDolu * 2).update(from: kaynak + ofs * 2, count: al * 2)
            fifoDolu += al; ofs += al; kalan -= al
            if fifoDolu == Self.kare {
                for i in 0..<(Self.kare * 2) { let v: Int32 = abs(Int32(fifo[i])); if v > tepe { tepe = v } }
                paketle()
                fifoDolu = 0
                fifoPts &+= 10_000_000
            }
        }
    }

    private func paketle() {
        guard usbHazir, let c = usb else { return }
        guard yolda < Self.enCokYolda else { dusen += 1; return }
        let p = halka + siradaki * Self.paketBayt
        siradaki = (siradaki + 1) % Self.yuva
        p.storeBytes(of: UInt32(8 + Self.pcmBayt).littleEndian, as: UInt32.self)
        p.storeBytes(of: fifoPts.littleEndian, toByteOffset: 4, as: UInt64.self)
        (p + 12).copyMemory(from: fifo, byteCount: Self.pcmBayt)
        // Kopyasız: yuva, yolda < yuva olduğu sürece tamamlanmadan yeniden yazılmaz.
        let veri = Data(bytesNoCopy: p, count: Self.paketBayt, deallocator: .none)
        yolda += 1
        c.send(content: veri, completion: .contentProcessed { [weak self] _ in
            self?.yolda -= 1   // geri çağrı q'da
        })
    }

    // MARK: Ağ

    private func parametre() -> NWParameters {
        let tcp = NWProtocolTCP.Options()
        tcp.noDelay = true
        let p = NWParameters(tls: nil, tcp: tcp)
        p.allowLocalEndpointReuse = true
        return p
    }

    // USB: tek istemci; yenisi gelince eskisi kapanır (yarı açık kalmış eski bağlantı yeniden bağlanmayı engellemesin).
    private func dinle() {
        guard calisiyor, dinleyici == nil else { return }
        let p = parametre()
        p.requiredLocalEndpoint = .hostPort(host: "127.0.0.1", port: 5310)
        guard let l = try? NWListener(using: p) else {
            q.asyncAfter(deadline: .now() + 2) { [weak self] in self?.dinle() }
            return
        }
        l.newConnectionHandler = { [weak self] c in self?.usbGeldi(c) }
        l.stateUpdateHandler = { [weak self, weak l] st in
            guard case .failed = st, let self else { return }
            l?.cancel()
            if self.dinleyici === l { self.dinleyici = nil }
            self.q.asyncAfter(deadline: .now() + 2) { [weak self] in self?.dinle() }
        }
        dinleyici = l
        l.start(queue: q)
    }

    private func usbGeldi(_ c: NWConnection) {
        guard calisiyor else { c.cancel(); return }
        usb?.cancel()
        usbHazir = false
        usb = c
        c.stateUpdateHandler = { [weak self, weak c] st in
            guard let self, let c, self.usb === c else { return }
            switch st {
            case .ready:
                c.send(content: self.baslik, completion: .idempotent)
                self.usbHazir = true
                self.izle(c)
                self.durumGuncelle()
            case .failed, .cancelled:
                self.usb = nil
                self.usbHazir = false
                self.durumGuncelle()
            default: break
            }
        }
        c.start(queue: q)
    }

    // PC kapatınca ya da koparsa bağlantıyı bırak (gelen veri yok sayılır).
    private func izle(_ c: NWConnection) {
        c.receive(minimumIncompleteLength: 1, maximumLength: 256) { [weak self, weak c] _, _, bitti, hata in
            guard let c else { return }
            if bitti || hata != nil { c.cancel(); return }
            self?.izle(c)
        }
    }

    private func tik() {
        guard calisiyor else { return }
        tikSay += 1
        if tikSay % 8 == 0 {
            if dinleyici == nil { dinle() }
        }
        durumGuncelle()
    }

    private func durumGuncelle() {
        let akiyor: Bool = usbHazir
        // tepe → 0..1 (−48 dB … 0 dB); akmıyorsa 0
        let t: Double = Double(tepe) / 32767
        let seviye: Double = akiyor && t > 0 ? max(0, min(1, (20 * log10(t) + 48) / 48)) : 0
        tepe = 0
        durumYaz(usbHazir ? "usb" : "bekliyor", seviye: seviye)
    }

    // Uygulama Ekran sekmesinde okur: "durum|unix saniye|seviye 0..1" (eskiyse kapalı sayılır).
    private func durumYaz(_ d: String, seviye: Double = 0) {
        let s = "\(d)|\(Int(Date().timeIntervalSince1970))|\(String(format: "%.2f", seviye))"
        DispatchQueue.main.async { Kopru.ses.string = s }
    }
}
