import Foundation

/// Bağlantı aşaması (arayüz seçimi buna göre yapılır).
enum OdakConnState {
    case waiting      // kontrol ve video bağlantısı yok
    case pcConnected  // kontrol (5001) bağlı, video yok
    case streaming    // video (5000) bağlı
}

enum OdakAuthState {
    case unknown  // henüz sorulmadı
    case ok
    case denied
}

enum OdakThermal: Int {
    case nominal = 0, fair, serious, critical
}

/// OdakStreamer'ın arayüze yayınladığı kamera durumu.
struct OdakCamState: Equatable {
    var w = 1920
    var h = 1080
    var fps = 60
    var bitrate = 20_000_000
    var thermal: OdakThermal = .nominal

    var cameraID = ""
    var front = false
    var isUltra = false
    var wideID: String?
    var ultraID: String?
    var frontID: String?

    var aeManual = false
    var afManual = false
    var awbManual = false
    var iso: Double = 0
    var exposureNs = 0
    var ev: Double = 0
    var lensPosition: Double = 0
    var kelvin: Double = 5500
    var zoom: Double = 1
    var torch = false
    var hasTorch = false

    var codec = "h264"
    var blur = false
    var autoFrame = false
    var reduced = false     // ısı yüzünden efektler hafifletildi
    var wifi = false
    var ip = ""
    var code = ""           // Wi-Fi eşleştirme kodu (6 hane)

    var hasData: Bool { !cameraID.isEmpty }
    var locked: Bool { aeManual && afManual }
    /// 0,5 / 1× seçici: ön kamerada veya ultra geniş yoksa gizli.
    var hasLensChoice: Bool { !front && ultraID != nil }
}

func odakFmtHMS(_ seconds: Int) -> String {
    let s = max(0, seconds)
    return String(format: "%02ld:%02ld:%02ld", s / 3600, (s / 60) % 60, s % 60)
}
