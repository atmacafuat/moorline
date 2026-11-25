import SwiftUI

// v10 canlı durum (`GET /canli`) ve PC yönetim uçları.

struct PartiOge: Codable, Hashable {
    var oid: String
    var tur: String?
    var ad: String?
    var kaynak: String?
    var durum: String?
    var inceleme: String?
    var sebep: String?
}

struct PartiSay: Codable, Hashable {
    var geldi: Int?, isleniyor: Int?, hazir: Int?, tekrar: Int?, hata: Int?, iptal: Int?
}

struct Parti: Codable, Hashable, Identifiable {
    var id: String
    var basla: Double?
    var son: Double?
    var toplam: Int?
    var kaynak: String?
    var bitti: Bool?
    var ogeler: [PartiOge]?
    var say: PartiSay?
    var kalan_sn: Double?
    var maliyet: Double?

    // Biten öğe sayısı (hazır + tekrar + hata + iptal) / toplam: "7/15".
    var biten: Int { (say?.hazir ?? 0) + (say?.tekrar ?? 0) + (say?.hata ?? 0) + (say?.iptal ?? 0) }
    var sayac: String { "\(biten)/\(max(toplam ?? 0, biten))" }
}

struct Islenen: Codable, Hashable { var oid: String?; var ad: String?; var tur: String?; var durum: String?; var adim_bilgi: String? }
struct PcBekleyen: Codable, Hashable { var oid: String; var ad: String?; var tur: String?; var kaynak: String?; var istek: String? }

struct Canli: Codable, Equatable {
    var acik: Bool?
    var parti: Parti?
    var partiler: [Parti]?
    var islenenler: [Islenen]?
    var bekleyenler: [PcBekleyen]?
    var duraklatildi: Bool?
    var ay_maliyet: Double?
    var yeni: Int?
}

// Sıra satırındaki aşama: 0 telefonda, 1 Gönderildi, 2 PC aldı, 3 İnceleniyor (v10 adıyla), 4 Hazır; -1 hata/iptal.
struct OgeDurum: Equatable {
    var adim: Int
    var ad: String
    var canli = false        // vurgu yalnız sürerken
    var inceleme: String? = nil
}

enum Durum {
    static let adlar = ["geldi": "Geldi", "indiriliyor": "İndiriliyor", "dinleniyor": "Dinleniyor", "inceleniyor": "İnceleniyor",
                        "hazir": "Hazır", "tekrar": "Tekrar", "hata": "Hata", "iptal": "İptal", "bekliyor": "Bekliyor"]
    static func ad(_ d: String?) -> String { L(adlar[d ?? ""] ?? "İnceleniyor") }
}

extension Depo {
    // 2 sn'de bir (yalnız öndeyken) çağrılır; üst üste binmez. Parti ilerlediyse incelemeleri de tazeler.
    func canliYenile() async {
        guard let taban, !canliSuruyor else { return }
        canliSuruyor = true
        defer { canliSuruyor = false }
        guard let d = await Gonderici.al("canli", taban), let c = try? JSONDecoder().decode(Canli.self, from: d) else { return }
        let eski = canli
        guard c != eski else { return }
        // Biten öğelerin durumu kimlikle saklanır: sonraki parti gelince "Tekrar" ve inceleme bağlantısı kaybolmaz.
        let bitenler = (c.parti?.ogeler ?? []).filter { ["hazir", "tekrar", "hata", "iptal"].contains($0.durum ?? "") }
        if !bitenler.isEmpty {
            let ids = Set(Sira.oku().map(\.id))   // yalnız telefondaki sırada duranlar (tavan: Sira.enCokGiden)
            var s = ogeSon.filter { ids.contains($0.key) }
            for p in bitenler where ids.contains(p.oid) { s[p.oid] = p }
            if s != ogeSon { ogeSon = s; Self.yaz(s, "ogeson.json") }
        }
        canli = c
        Self.yaz(c, "canli.json")
        if let eski, eski.parti?.say?.hazir != c.parti?.say?.hazir || eski.yeni != c.yeni || eski.parti?.id != c.parti?.id {
            await yenile()
        }
    }

    func ogeDurum(_ o: Oge) -> OgeDurum {
        if o.durum == "bekliyor" { return OgeDurum(adim: 0, ad: L("Bekliyor")) }
        if let i = eslesme[o.id] { return OgeDurum(adim: 4, ad: L("Hazır"), inceleme: i.id) }
        if let i = canli?.islenenler?.first(where: { $0.oid == o.id }) {
            return OgeDurum(adim: 3, ad: Durum.ad(i.durum), canli: true)
        }
        if canli?.bekleyenler?.contains(where: { $0.oid == o.id }) == true { return OgeDurum(adim: 2, ad: L("PC aldı")) }
        if let p = canli?.parti?.ogeler?.first(where: { $0.oid == o.id }) ?? ogeSon[o.id] {
            switch p.durum ?? "" {
            case "geldi", "bekliyor": return OgeDurum(adim: 2, ad: p.durum == "geldi" ? L("PC aldı") : L("Bekliyor"))
            case "indiriliyor", "dinleniyor", "inceleniyor": return OgeDurum(adim: 3, ad: Durum.ad(p.durum), canli: true)
            case "hazir", "tekrar": return OgeDurum(adim: 4, ad: Durum.ad(p.durum), inceleme: p.inceleme)
            case "hata", "iptal": return OgeDurum(adim: -1, ad: Durum.ad(p.durum))
            default: break
            }
        }
        if hata(o.id) != nil { return OgeDurum(adim: -1, ad: L("Hata")) }
        return OgeDurum(adim: 1, ad: L("Gönderildi"))
    }

    // PC sırası: one_al | iptal.
    func siraEylem(_ oid: String, _ eylem: String) async -> Bool {
        guard let taban else { return false }
        let ok = await Gonderici.postJson("sira", taban, ["eylem": eylem, "oid": oid])
        await canliYenile()
        return ok
    }

    // sil | gizle | tam | yeniden. Sil/gizle yerelde hemen düşer.
    func incelemeEylem(_ id: String, _ eylem: String) async -> Bool {
        guard let taban else { return false }
        let ok = await Gonderici.postJson("inceleme", taban, ["eylem": eylem, "id": id])
        if ok, eylem == "sil" || eylem == "gizle" {
            incelemeler.removeAll { $0.id == id }
            incelemeleriYaz()
        }
        if ok { await yenile() }
        return ok
    }

    // tekrar | sil.
    func hataEylem(_ id: String, _ eylem: String) async -> Bool {
        guard let taban else { return false }
        let ok = await Gonderici.postJson("hata", taban, ["eylem": eylem, "id": id])
        if ok {
            hatalar.removeAll { $0.id == id }
            incelemeleriYaz()
            await yenile()
        }
        return ok
    }

    // Detay açılınca: yeni ise görüldü say (iyimser).
    func goruldu(_ id: String) {
        guard let taban, let k = incelemeler.firstIndex(where: { $0.id == id }), incelemeler[k].yeni == true else { return }
        incelemeler[k].yeni = false
        if let y = canli?.yeni, y > 0 { canli?.yeni = y - 1 }
        Task { _ = await Gonderici.postYanit("goruldu", taban, ["idler": [id]]) }
    }

    // Soru sor: (cevap, maliyet $) ya da hata metni.
    func sor(_ id: String, _ soru: String) async -> Result<(String, Double), SoruHatasi> {
        guard let taban else { return .failure(SoruHatasi(metin: L("PC yok"))) }
        guard let j = await Gonderici.postYanit("soru", taban, ["id": id, "soru": soru], sure: 90) else {
            return .failure(SoruHatasi(metin: L("Gitmedi")))
        }
        guard j["ok"] as? Bool == true, let cevap = j["cevap"] as? String else {
            return .failure(SoruHatasi(metin: (j["hata"] as? String) ?? L("Olmadı")))
        }
        let dolar = (j["maliyet"] as? Double) ?? (j["maliyet"] as? NSNumber)?.doubleValue ?? 0
        if let k = incelemeler.firstIndex(where: { $0.id == id }) {
            incelemeler[k].sorular = (incelemeler[k].sorular ?? []) + [Soru(soru: soru, cevap: cevap, tarih: nil)]
            incelemeleriYaz()
        }
        return .success((cevap, dolar))
    }

    // Bugün: en işe yarar 3 — geri bildirim, yenilik ve "yarar" metni puanı; eşitlikte yeni olan.
    // ponytail: basit puan; PC bir "önem" alanı verirse ona geç.
    var enYarar: [Inc] {
        func puan(_ i: Inc) -> Int {
            var p = 0
            if i.geri == "yarar" { p += 4 } else if i.geri == "ilham" { p += 3 } else if i.geri == "yanlis" { p -= 9 }
            if i.yeni == true { p += 2 }
            if !(i.bolum?.yarar ?? i.bolum?.fikir ?? "").isEmpty { p += 1 }
            return p
        }
        return Array(incelemeler.prefix(30).sorted {
            let a = puan($0), b = puan($1)
            return a != b ? a > b : ($0.tarih ?? "") > ($1.tarih ?? "")
        }.prefix(3))
    }

    var yeniSayi: Int { taban != nil ? (canli?.yeni ?? incelemeler.filter { $0.yeni == true }.count) : incelemeler.filter { $0.yeni == true }.count }
}

struct SoruHatasi: Error { let metin: String }

// Notta "[1:07]" / "[1:02:03]" zamanları: YouTube linkiyse dokununca o saniyeden açılır.
enum Zaman {
    private static let desen = try! NSRegularExpression(pattern: #"\[(\d{1,2}):(\d{2})(?::(\d{2}))?\]"#)

    static func youtube(_ u: String?) -> URL? {
        guard let u, let url = URL(string: u), let h = url.host?.lowercased(),
              h.contains("youtube.com") || h.contains("youtu.be") else { return nil }
        return url
    }

    static func baglanti(_ url: URL, _ sn: Int) -> URL {
        guard var c = URLComponents(url: url, resolvingAgainstBaseURL: false) else { return url }
        var q = (c.queryItems ?? []).filter { $0.name != "t" }
        q.append(URLQueryItem(name: "t", value: "\(sn)s"))
        c.queryItems = q
        return c.url ?? url
    }

    static func metin(_ s: String, _ url: String?) -> AttributedString {
        guard let yt = youtube(url) else { return AttributedString(s) }
        let ns = s as NSString
        var sonuc = AttributedString()
        var bas = 0
        for m in desen.matches(in: s, range: NSRange(location: 0, length: ns.length)) {
            func sayi(_ i: Int) -> Int? {
                let r = m.range(at: i)
                return r.location == NSNotFound ? nil : Int(ns.substring(with: r))
            }
            guard let a = sayi(1), let b = sayi(2) else { continue }
            let sn = sayi(3).map { a * 3600 + b * 60 + $0 } ?? a * 60 + b
            sonuc += AttributedString(ns.substring(with: NSRange(location: bas, length: m.range.location - bas)))
            var z = AttributedString(ns.substring(with: m.range))
            z.link = baglanti(yt, sn)
            z[AttributeScopes.SwiftUIAttributes.UnderlineStyleAttribute.self] = .single
            sonuc += z
            bas = m.range.location + m.range.length
        }
        sonuc += AttributedString(ns.substring(from: bas))
        return sonuc
    }
}

// Koleksiyon / yer imi: yalnız bu telefonda (UserDefaults, virgüllü id listesi).
enum Koleksiyon {
    static let anahtar = "koleksiyon"
    static func kume(_ s: String) -> Set<String> { Set(s.split(separator: ",").map(String.init)) }
    static func degistir(_ s: String, _ id: String) -> String {
        var k = kume(s)
        if !k.insert(id).inserted { k.remove(id) }
        return k.sorted().joined(separator: ",")
    }
}

// Yükleme ilerlemesi: şeritle aynı en (4 kare) ve köşe, ince; kırmızı yalnız süren yüklemede, duraksayan mürekkep.
struct Cizgi: View {
    let oran: Double
    let suruyor: Bool
    var body: some View {
        ZStack(alignment: .leading) {
            RoundedRectangle(cornerRadius: 1.5, style: .continuous).fill(T.cizgi)
            RoundedRectangle(cornerRadius: 1.5, style: .continuous)
                .fill(suruyor ? T.kirmizi : T.murekkep)
                .frame(width: 42 * oran)
        }
        .frame(width: 42, height: 3)
        .animation(H.yay, value: oran)
        .accessibilityHidden(true)
    }
}

// Aşama film şeridi: 4 kare (Gönderildi, PC aldı, İnceleniyor, Hazır) dolar; sürenin karesi vurgulu.
struct Serit: View {
    let durum: OgeDurum
    var body: some View {
        HStack(spacing: 2) {
            ForEach(1...4, id: \.self) { k in
                RoundedRectangle(cornerRadius: 1.5, style: .continuous)
                    .fill(renk(k))
                    .frame(width: 9, height: 6)
            }
        }
        .animation(H.yay, value: durum)
        .accessibilityHidden(true)
    }
    private func renk(_ k: Int) -> Color {
        if durum.adim < 0 { return T.cizgi }
        if durum.canli && k == durum.adim { return T.kirmizi }
        return k <= durum.adim ? T.murekkep : T.cizgi
    }
}
