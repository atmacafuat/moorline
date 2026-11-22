import Foundation
import ImageIO
import UniformTypeIdentifiers

enum Gorsel {
    // Uzun kenarı en çok `en` piksel olan JPEG üretir (yön düzeltilmiş).
    static func jpeg(_ veri: Data, _ en: Int, _ kalite: Double) -> Data? {
        guard let kaynak = CGImageSourceCreateWithData(veri as CFData, nil) else { return nil }
        let sec: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: en,
        ]
        guard let im = CGImageSourceCreateThumbnailAtIndex(kaynak, 0, sec as CFDictionary) else { return nil }
        let cikti = NSMutableData()
        guard let hedef = CGImageDestinationCreateWithData(cikti, UTType.jpeg.identifier as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(hedef, im, [kCGImageDestinationLossyCompressionQuality: kalite] as CFDictionary)
        return CGImageDestinationFinalize(hedef) ? cikti as Data : nil
    }
}
