import Foundation
import Darwin

/// Tek bir TCP istemcisi. Gonderim ayri seri kuyrukta, okuma ayri thread'de.
final class OdakConn {
    let fd: Int32
    /// 127.0.0.1'den mi (USB/iproxy). Değilse Wi-Fi'dan gelmiş ve AUTH geçmiştir.
    let loopback: Bool
    var onData: ((Data) -> Void)?
    var onClose: (() -> Void)?
    var onFinish: (() -> Void)?
    private let q = DispatchQueue(label: "odak.send")
    private let lock = NSLock()
    private var pending = 0
    private var closed = false

    init(fd: Int32, loopback: Bool = true) {
        self.fd = fd
        self.loopback = loopback
        var one: Int32 = 1
        setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &one, socklen_t(MemoryLayout<Int32>.size))
        setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, socklen_t(MemoryLayout<Int32>.size))
        var tv = timeval(tv_sec: 3, tv_usec: 0)
        setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
    }

    /// Henuz gonderilmemis bayt sayisi.
    var backlog: Int {
        lock.lock()
        defer { lock.unlock() }
        return pending
    }

    func send(_ d: Data) {
        lock.lock()
        if closed { lock.unlock(); return }
        pending += d.count
        lock.unlock()
        q.async { [self] in
            lock.lock()
            let dead = closed
            lock.unlock()
            var ok = !dead
            if ok {
                d.withUnsafeBytes { (p: UnsafeRawBufferPointer) in
                    var off = 0
                    while off < p.count {
                        let n = Darwin.send(fd, p.baseAddress! + off, p.count - off, 0)
                        if n < 0 && errno == EINTR { continue }
                        if n <= 0 { ok = false; break }
                        off += n
                    }
                }
            }
            lock.lock()
            pending -= d.count
            lock.unlock()
            if !ok { close() }
        }
    }

    /// fd'yi kapatmaz; yalnizca okuma dongusunu bitirir (fd run() sonunda kapanir).
    func close() {
        lock.lock()
        let was = closed
        closed = true
        lock.unlock()
        if !was { shutdown(fd, SHUT_RDWR) }
    }

    /// prefix: kimlik satırından sonra aynı pakette gelmiş baytlar.
    func run(prefix: Data = Data()) {
        if !prefix.isEmpty { onData?(prefix) }
        var buf = [UInt8](repeating: 0, count: 8192)
        while true {
            let n = buf.withUnsafeMutableBytes { recv(fd, $0.baseAddress, $0.count, 0) }
            if n > 0 {
                onData?(Data(buf[0..<n]))
            } else if n < 0 && errno == EINTR {
                continue
            } else {
                break
            }
        }
        close()
        q.sync {}
        Darwin.close(fd)
        onClose?()
        onFinish?()
    }
}

/// Varsayılan yalnız 127.0.0.1 dinler; listenAll açıkken tüm arayüzlerde (Wi-Fi).
/// Aynı anda tek istemci: yeni istemci gelirse eskisi kapatılır. Loopback dışı istemci
/// önce ilk satırda "AUTH <kod>" yollamalı; geçmezse eskisine dokunulmadan kapatılır.
final class OdakTcpServer {
    let port: UInt16
    var onConn: ((OdakConn) -> Void)?
    /// Loopback dışı bağlantının ilk satırını doğrular (herhangi bir thread'den çağrılır).
    var checkAuth: ((String) -> Bool)?
    private var current: OdakConn?
    private let lock = NSLock()
    private var _all = false
    private var _stopped = false
    // Döngüyü uyandıran boru (mod değişimi, stop). Uçlar yalnız döngü bitince kapanır.
    private var wakeR: Int32 = -1
    private var wakeW: Int32 = -1
    private var running = false            // start/stop yalnız ana thread
    private let done = DispatchSemaphore(value: 0)

    init(port: UInt16) { self.port = port }

    var listenAll: Bool {
        get { lock.lock(); defer { lock.unlock() }; return _all }
        set {
            lock.lock()
            _all = newValue
            let c = current
            lock.unlock()
            wake()
            if !newValue, let c = c, !c.loopback { c.close() }
        }
    }

    private var stopped: Bool { lock.lock(); defer { lock.unlock() }; return _stopped }

    func start() {
        guard !running else { return }
        var p: [Int32] = [-1, -1]
        guard pipe(&p) == 0 else { return }
        _ = fcntl(p[0], F_SETFL, O_NONBLOCK)
        _ = fcntl(p[1], F_SETFL, O_NONBLOCK)
        lock.lock(); _stopped = false; wakeR = p[0]; wakeW = p[1]; lock.unlock()   // stop sonrası yeniden başlatılabilsin
        running = true
        Thread.detachNewThread { [self] in loop(); done.signal() }
    }

    /// Dinleyiciyi ve bağlı istemciyi kapatır; döngü bitip port serbest kalana kadar bekler (en çok 1 sn).
    func stop() {
        guard running else { return }
        running = false
        lock.lock()
        _stopped = true
        let c = current
        current = nil
        lock.unlock()
        c?.close()
        wake()
        guard done.wait(timeout: .now() + 1) == .success else { return }
        lock.lock()
        Darwin.close(wakeR); Darwin.close(wakeW)
        wakeR = -1; wakeW = -1
        lock.unlock()
    }

    private func wake() {
        lock.lock()
        if wakeW >= 0 { var b: UInt8 = 1; _ = Darwin.write(wakeW, &b, 1) }
        lock.unlock()
    }

    private func drain() {
        var b = [UInt8](repeating: 0, count: 64)
        while Darwin.read(wakeR, &b, 64) > 0 {}
    }

    /// Thread.sleep yerine: stop gelirse hemen döner.
    private func pause(_ ms: Int32) {
        var p = pollfd(fd: wakeR, events: Int16(POLLIN), revents: 0)
        _ = poll(&p, 1, ms)
        drain()
    }

    private func listenSocket(all: Bool) -> Int32 {
        let s = socket(AF_INET, SOCK_STREAM, 0)
        if s < 0 { return -1 }
        var one: Int32 = 1
        setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &one, socklen_t(MemoryLayout<Int32>.size))
        var addr = sockaddr_in()
        addr.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
        addr.sin_family = sa_family_t(AF_INET)
        addr.sin_port = port.bigEndian
        addr.sin_addr = in_addr(s_addr: all ? UInt32(0) : UInt32(0x7F000001).bigEndian)
        let rc = withUnsafePointer(to: &addr) {
            $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                Darwin.bind(s, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
            }
        }
        if rc != 0 || Darwin.listen(s, 4) != 0 {
            Darwin.close(s)
            return -1
        }
        return s
    }

    private func loop() {
        while !stopped {
            let all = listenAll
            let ls = listenSocket(all: all)
            if ls < 0 {
                pause(1000)
                continue
            }
            // Boru uyandırınca mod değişikliğine ve stop'a bakılır; mod değişince soket yeniden açılır.
            while listenAll == all && !stopped {
                var pfd = [pollfd(fd: ls, events: Int16(POLLIN), revents: 0),
                           pollfd(fd: wakeR, events: Int16(POLLIN), revents: 0)]
                let pr = poll(&pfd, 2, -1)
                if pr < 0 {
                    if errno == EINTR { continue }
                    break
                }
                if pfd[1].revents != 0 { drain(); continue }
                if pfd[0].revents == 0 { continue }
                var ss = sockaddr_storage()
                var len = socklen_t(MemoryLayout<sockaddr_storage>.size)
                let fd = withUnsafeMutablePointer(to: &ss) {
                    $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { Darwin.accept(ls, $0, &len) }
                }
                if fd < 0 {
                    if errno == EINTR || errno == ECONNABORTED || errno == EAGAIN || errno == EWOULDBLOCK { continue }
                    break
                }
                if OdakTcpServer.isLoopback(&ss) {
                    register(OdakConn(fd: fd), prefix: Data())
                } else if all {
                    Thread.detachNewThread { [self] in authenticate(fd) }
                } else {
                    Darwin.close(fd)
                }
            }
            Darwin.close(ls)
            if listenAll == all && !stopped { pause(1000) }
        }
    }

    private static func isLoopback(_ ss: inout sockaddr_storage) -> Bool {
        guard Int32(ss.ss_family) == AF_INET else { return false }
        return withUnsafePointer(to: &ss) {
            $0.withMemoryRebound(to: sockaddr_in.self, capacity: 1) {
                (UInt32(bigEndian: $0.pointee.sin_addr.s_addr) >> 24) == 127
            }
        }
    }

    /// Kendi thread'inde: 5 sn içinde "AUTH <kod>\n" bekler.
    private func authenticate(_ fd: Int32) {
        var one: Int32 = 1
        setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &one, socklen_t(MemoryLayout<Int32>.size))
        var tv = timeval(tv_sec: 5, tv_usec: 0)
        setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, socklen_t(MemoryLayout<timeval>.size))
        var got = Data()
        var b = [UInt8](repeating: 0, count: 256)
        while got.firstIndex(of: 10) == nil && got.count < 64 {
            let n = b.withUnsafeMutableBytes { recv(fd, $0.baseAddress, $0.count, 0) }
            if n < 0 && errno == EINTR { continue }
            if n <= 0 { break }
            got.append(contentsOf: b[0..<n])
        }
        var ok = false
        var rest = Data()
        if let i = got.firstIndex(of: 10), listenAll,
           let line = String(data: got[got.startIndex..<i], encoding: .utf8) {
            ok = checkAuth?(line.trimmingCharacters(in: .whitespacesAndNewlines)) ?? false
            rest = Data(got[got.index(after: i)...])
        }
        guard ok && listenAll else {
            Darwin.close(fd)
            return
        }
        var zero = timeval(tv_sec: 0, tv_usec: 0)
        setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &zero, socklen_t(MemoryLayout<timeval>.size))
        register(OdakConn(fd: fd, loopback: false), prefix: rest)
    }

    private func register(_ c: OdakConn, prefix: Data) {
        lock.lock()
        if _stopped {   // stop'tan sonra gelen (ör. AUTH bekleyen) bağlantı açılmaz
            lock.unlock()
            Darwin.close(c.fd)
            return
        }
        let old = current
        current = c
        lock.unlock()
        old?.close()
        c.onFinish = { [weak self, weak c] in
            guard let self = self, let c = c else { return }
            self.lock.lock()
            if self.current === c { self.current = nil }
            self.lock.unlock()
        }
        onConn?(c)
        Thread.detachNewThread { c.run(prefix: prefix) }
    }
}

/// Wi-Fi (en0) IPv4 adresi.
func odakWifiIP() -> String? {
    var ifaddr: UnsafeMutablePointer<ifaddrs>?
    guard getifaddrs(&ifaddr) == 0 else { return nil }
    defer { freeifaddrs(ifaddr) }
    var ptr = ifaddr
    while let p = ptr {
        let ifa = p.pointee
        ptr = ifa.ifa_next
        guard let sa = ifa.ifa_addr, sa.pointee.sa_family == sa_family_t(AF_INET),
              String(cString: ifa.ifa_name) == "en0" else { continue }
        var host = [CChar](repeating: 0, count: 64)
        let r = getnameinfo(sa, socklen_t(sa.pointee.sa_len), &host, socklen_t(host.count), nil, 0, NI_NUMERICHOST)
        if r == 0 {
            return host.withUnsafeBufferPointer { String(cString: $0.baseAddress!) }
        }
    }
    return nil
}

/// Yerel ağ izni penceresini tetiklemek için ağ geçidine (x.x.x.1) 1 baytlık UDP.
// ponytail: geçidin .1 olduğu varsayılır; pencere çıkmazsa Ayarlar > Helm > Yerel Ağ elle açılır
func odakPokeLocalNetwork(_ ip: String) {
    var parts = ip.split(separator: ".").map(String.init)
    guard parts.count == 4 else { return }
    parts[3] = "1"
    let s = socket(AF_INET, SOCK_DGRAM, 0)
    if s < 0 { return }
    defer { Darwin.close(s) }
    var addr = sockaddr_in()
    addr.sin_len = UInt8(MemoryLayout<sockaddr_in>.size)
    addr.sin_family = sa_family_t(AF_INET)
    addr.sin_port = UInt16(9).bigEndian
    guard inet_pton(AF_INET, parts.joined(separator: "."), &addr.sin_addr) == 1 else { return }
    var byte: UInt8 = 0
    _ = withUnsafePointer(to: &addr) {
        $0.withMemoryRebound(to: sockaddr.self, capacity: 1) {
            sendto(s, &byte, 1, 0, $0, socklen_t(MemoryLayout<sockaddr_in>.size))
        }
    }
}
