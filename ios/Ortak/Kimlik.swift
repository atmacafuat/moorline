import Foundation

// Bundle öneki Info.plist'ten (MoorlineBundlePrefix = $(MOORLINE_BUNDLE_PREFIX)); uygulama ve uzantılar aynı değeri okur.
enum Kimlik {
    static let onek = Bundle.main.object(forInfoDictionaryKey: "MoorlineBundlePrefix") as? String ?? "com.example.moorline"
    static let grup = "group.\(onek).goz"
}
