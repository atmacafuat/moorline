import SwiftUI
import UIKit

// Sahte veri: ekran görüntüsü kapısı (`-demo -ekran bugun|incelemeler|detay|profil|pc|kesif|ara|ikinciekran|kamera -durum normal|bos|pcyok [-kapat 1]`; Kamera durumları için `-kamera <durum> [-yon yatay]`, bkz. OdakEkrani.demoKur).
extension Demo {
    // Doğal tonlu soyut kareler (gerçek kare yerine); kimliğe göre sabit.
    static func kare(_ id: String, _ n: Int) -> UIImage {
        let paletler: [(UInt32, UInt32, UInt32)] = [
            (0x2F4A55, 0x6E8F96, 0xD9C9A8), (0x3B3A36, 0x8A8378, 0xE8E2D6), (0x1F3B2D, 0x4F7A5A, 0xC9D6B8),
            (0x5A2E22, 0xB0623F, 0xF0C9A0), (0x1E2430, 0x48566E, 0xA9B6C9), (0x40362A, 0x9C7B52, 0xE6D2AE),
            (0x24282B, 0x5D666C, 0xC3CACF), (0x2B3F4F, 0x7FA3B8, 0xEDE6DA),
        ]
        let h = id.unicodeScalars.reduce(n &* 7919) { $0 &* 31 &+ Int($1.value) } & 0xFFFFFF
        let p = paletler[h % paletler.count]
        let boyut = CGSize(width: 360, height: 640)
        return UIGraphicsImageRenderer(size: boyut).image { c in
            let g = c.cgContext
            UIColor(hex: p.0).setFill(); g.fill(CGRect(origin: .zero, size: boyut))
            UIColor(hex: p.1).setFill()
            let ufuk = CGFloat(260 + (h / 7) % 220)
            g.fill(CGRect(x: 0, y: ufuk, width: boyut.width, height: boyut.height - ufuk))
            UIColor(hex: p.2).withAlphaComponent(0.9).setFill()
            let r = CGFloat(60 + (h / 13) % 90)
            g.fillEllipse(in: CGRect(x: CGFloat((h / 3) % 200) + 20, y: ufuk - r * 1.4, width: r * 2, height: r * 2))
            UIColor(hex: p.0).withAlphaComponent(0.55).setFill()
            g.fill(CGRect(x: CGFloat((h / 17) % 240), y: ufuk + 40, width: 120, height: boyut.height))
        }
    }

    @MainActor static func doldur(_ depo: Depo) {
        Sira.degistir { $0.removeAll() }
        guard durum != "bos" else { return }
        let simdi = Date()
        let f = DateFormatter(); f.dateFormat = "yyyy-MM-dd'T'HH:mm:ss"
        func t(_ dk: Double) -> String { f.string(from: simdi.addingTimeInterval(-dk * 60)) }

        let veri: [(String, String, String, [String], String, String)] = [
            ("Elle çekilen kahve reklamı, tek plan", "Reel", "lokma.studio", ["reklam", "tek plan"],
             "Ürün ilk saniyede elde, kamera hiç kesmiyor.", "Shorts fabrikası için tek planlık ürün açılışı dene."),
            ("Godot'da 60 FPS'e inen gölge hilesi", "Short", "devlog.tr", ["godot", "performans"],
             "Gölge kaskadını mesafeye göre düşürüyor.", "Keskin'de C3 gölge ayarını buna göre dene."),
            ("Eski fotoğrafları canlandırma akışı", "Reel", "arsiv.hikaye", ["eskiler", "animasyon"],
             "Parallax + yavaş zoom, yüz oynatma yok.", "Eskiler serisinde yüzü oynatmadan derinlik ver."),
            ("Tek kişilik stüdyoda ışık kurulumu", "Video", "ışık.ve.gölge", ["ışık", "çekim"],
             "Pencere ışığı + tek siyah bayrak.", "TelKam çekimlerinde bayrakla kontrast al."),
            ("Swift 6 eşzamanlılık özeti", "Makale", "swift.org", ["swift", "ios"],
             "Varsayılan ana aktör, @concurrent açıkça.", "Göz iOS'ta ana aktör varsayılanına geç."),
            ("Yerel TTS ile seslendirme", "Repo", "github.com", ["tts", "yerel"],
             "CPU'da gerçek zamanlı, Türkçe destekli.", "Shorts anlatımını yerelde üret."),
            ("Kısa filmde ses ile geçiş", "Reel", "kurgu.notlari", ["kurgu", "ses"],
             "J-cut ile sahneler birbirine akıyor.", "Kurguda sesi görüntüden önce başlat."),
            ("Mekanik klavye ses tasarımı", "Short", "tuş.atölye", ["ses", "ürün"],
             "Yakın mikrofon, oda sesi kesik.", ""),
            ("Blender'sız 3D sahne: Three.js", "Reel", "kod.sanat", ["3d", "three.js"],
             "Sahne tamamen kodla, ışık bake yok.", "Karakter turunda Three.js ışığını sabitle."),
            ("Sokak röportajında kanca cümlesi", "Reel", "sokak.mikrofon", ["kanca", "röportaj"],
             "Soru ekranda yazıyla, cevap sesle.", "Kancayı soru olarak yaz."),
            ("Minimal masaüstü kurulumu", "Short", "masa.düzeni", ["masaüstü"],
             "Tek ekran, kablo görünmüyor.", ""),
            ("Renk derecelendirme: sıcak gölge", "Reel", "renk.odası", ["renk", "kurgu"],
             "Gölgeler turuncuya, ışıklar nötr.", "Eskiler'de gölgeyi ısıt, ışığı bırak."),
        ]
        let dakika: [Double] = [3, 9, 14, 26, 48, 75, 130, 1500, 1540, 1610, 3000, 4500]
        var incler: [Inc] = []
        for (k, v) in veri.enumerated() {
            var b = Bolum()
            if k % 2 == 0 {
                b.kanca = v.4; b.gorsel = "Doğal ışık, el kamerası, sıcak tonlar."; b.anlatim = "Sessiz açılış, ikinci saniyede metin."
                b.neden = "İlk karede merak sorusu var, kapanış döngüye bağlanıyor."; b.fikir = v.5.isEmpty ? nil : v.5
            } else {
                b.konu = v.4; b.dogru = "Ana iddia doğru; süre ölçümü tek örnekten."; b.bicim = "Ekran kaydı + yüz kamerası, 38 sn."
                b.yarar = v.5.isEmpty ? nil : v.5
            }
            if k == 0 { b.istek = "Kamera hareketine bak" }
            var i = Inc(id: "i\(k)", tarih: t(dakika[k]), tur: v.1, kanal: v.2, baslik: v.0, url: "https://www.instagram.com/reel/demo\(k)/",
                        oge: k < 7 ? "o\(k)" : nil, kare: k == 0 ? 6 : 1 + k % 3, etiketler: v.3, uzun: k == 3,
                        dogrulaniyor: k == 1, bolum: b, geri: k == 2 ? "yarar" : (k == 6 ? "ilham" : nil),
                        hafif: k == 4, yeni: k < 4, kaynak: k % 4 == 0 ? "chrome" : "telefon", parti: k < 7 ? "p1" : nil)
            if k == 1 { i.url = "https://www.youtube.com/shorts/demo1" }
            if k == 0 { i.sorular = [Soru(soru: "Kamera ne zaman hızlanıyor?", cevap: "[0:04] civarında; ürün ele geçince ritim ikiye katlanıyor.", tarih: nil)] }
            incler.append(i)
        }
        depo.incelemeler = incler
        depo.hatalar = [Hata(id: "h1", oge: "o9", url: "https://www.tiktok.com/@kurgu/video/1", sebep: "Özel hesap", tarih: t(20),
                             eylem: "Hesap açılınca yeniden dene")]
        depo.profil = Profil(toplam: 128,
                             oruntuler: [Orn(ad: "Tek planlık ürün açılışı", sayi: 5), Orn(ad: "Sessiz ilk saniye", sayi: 4),
                                         Orn(ad: "Sıcak gölgeli renk", sayi: 3), Orn(ad: "Kodla 3D sahne", sayi: 2)],
                             gonderilenler: incler.map { Gon(tarih: $0.tarih, ne: $0.baslik, id: $0.id) },
                             kanallar: [Orn(ad: "lokma.studio", sayi: 14), Orn(ad: "devlog.tr", sayi: 11), Orn(ad: "kurgu.notlari", sayi: 9),
                                        Orn(ad: "renk.odası", sayi: 6), Orn(ad: "kod.sanat", sayi: 4)])
        depo.isler = [
            Is(id: "s1", proje: "Shorts fabrikası", tarih: t(30), metin: "Tek planlık ürün açılışı dene", inceleme: "i0"),
            Is(id: "s2", proje: "Shorts fabrikası", tarih: t(300), metin: "Kancayı soru olarak yaz", inceleme: "i9", yapildi: true),
            Is(id: "s3", proje: "Eskiler", tarih: t(900), metin: "Gölgeyi ısıt, ışığı bırak", inceleme: "i11"),
            Is(id: "s4", proje: "Keskin", tarih: t(1200), metin: "C3 gölge kaskadını mesafeye bağla", inceleme: "i1"),
        ]
        depo.ozet = Ozet(tarih: "10.11", metin: "Bu hafta **tek planlık ürün açılışları** öne çıktı; kurguda sesin görüntüden önce başladığı örnekler arttı.")
        depo.son = simdi.addingTimeInterval(-38 * 60)

        // Son parti: 15 öğe — 7 hazır, 2 işleniyor, 1 hata, 5 sırada.
        let durumlar = ["hazir", "hazir", "hazir", "hazir", "hazir", "hazir", "hazir", "inceleniyor", "indiriliyor", "hata",
                        "geldi", "geldi", "geldi", "geldi", "geldi"]
        let parti = Parti(id: "p1", basla: simdi.timeIntervalSince1970 - 600, son: nil, toplam: 15, kaynak: "telefon", bitti: false,
                          ogeler: durumlar.enumerated().map { k, d in
                              PartiOge(oid: "o\(k)", tur: k == 8 ? "video" : "link", ad: k < veri.count ? veri[k].2 : "instagram Reel",
                                       kaynak: "telefon", durum: d, inceleme: d == "hazir" ? "i\(k)" : nil, sebep: d == "hata" ? "Özel hesap" : nil)
                          },
                          say: PartiSay(geldi: 5, isleniyor: 2, hazir: 7, tekrar: 0, hata: 1, iptal: 0), kalan_sn: 260, maliyet: 0.18)
        depo.canli = Canli(acik: true, parti: parti, partiler: [parti],
                           islenenler: [Islenen(oid: "o7", ad: "kurgu.notlari", tur: "link", durum: "inceleniyor", adim_bilgi: nil),
                                        Islenen(oid: "o8", ad: "Video", tur: "video", durum: "indiriliyor", adim_bilgi: nil)],
                           bekleyenler: (10..<15).map { PcBekleyen(oid: "o\($0)", ad: "instagram Reel", tur: "link") },
                           duraklatildi: false, ay_maliyet: 3.42, yeni: 4)

        // Telefondaki sıra: 3 bekliyor (biri yükleniyor), partinin öğeleri gitti.
        let urller = ["DQx81kLm", "shorts/Hk2pQ", "DQz7mPa1", "DRa02bXq", "DRb5tYw", "DRc9uIo", "DRd1pLk", "DRe4qMn",
                      "", "DRg8wEr", "DRh2xTy", "DRj6zUi", "DRk0aOp", "DRl3bAs", "DRm7cDf"]
        Sira.degistir { l in
            for k in 0..<15 {
                let video = k == 8
                l.append(Oge(id: "o\(k)", tur: video ? "video" : "link", url: video ? nil : "https://www.instagram.com/reel/\(urller[k])/",
                             ad: nil, tarih: simdi.addingTimeInterval(-Double(15 - k) * 40 - 300), durum: "gitti",
                             istek: k == 0 ? "Kamera hareketine bak" : nil, parti: "p1"))
            }
            let foto = Data(repeating: 0, count: 400_000)
            try? foto.write(to: Sira.dosyaURL("b0.jpg"))
            if let j = kare("b0", 1).jpegData(compressionQuality: 0.6) { try? j.write(to: Sira.dosyaURL("b0_k.jpg")) }
            l.append(Oge(id: "b0", tur: "foto", dosya: "b0.jpg", kucuk: "b0_k.jpg", ad: "foto.jpg", tarih: simdi.addingTimeInterval(-50),
                         durum: "bekliyor", gonderilen: 260_000, arka: Date()))
            l.append(Oge(id: "b1", tur: "link", url: "https://www.youtube.com/shorts/Zq81", ad: nil, tarih: simdi.addingTimeInterval(-40),
                         durum: "bekliyor", istek: "Ses geçişine dikkat"))
            l.append(Oge(id: "b2", tur: "link", url: "https://www.instagram.com/reel/DSa1/", ad: nil, tarih: simdi.addingTimeInterval(-20),
                         durum: "bekliyor"))
        }
    }

    @MainActor static func deck() -> Deck {
        let uyg: [DeckUygulama] = [
            DeckUygulama(id: "claude", ad: "Claude", simge: "sparkle"),
            DeckUygulama(id: "obs", ad: "OBS", simge: "record.circle"),
        ]
        let t: (String, String, DeckEylem, DeckEylem?) -> DeckTus = { ad, simge, kisa, uzun in
            DeckTus(ad: ad, simge: simge, kisa: kisa, uzun: uzun)
        }
        var ilk: [DeckTus?] = [
            t("Claude", "sparkle", DeckEylem(tur: "uygulama", id: "claude"), nil),
            t("OBS", "record.circle", DeckEylem(tur: "uygulama", id: "obs"), DeckEylem(tur: "tus", tuslar: "ctrl+shift+r")),
            t("Mikrofon", "mic.slash", DeckEylem(tur: "tus", tuslar: "ctrl+shift+m"), nil),
            t("Oynat", "playpause", DeckEylem(tur: "medya", islem: "oynat"), DeckEylem(tur: "medya", islem: "ileri")),
            t("Görev", "list.bullet.rectangle", DeckEylem(tur: "tus", tuslar: "ctrl+shift+esc"), nil),
            t("Masaüstü", "display", DeckEylem(tur: "tus", tuslar: "win+d"), nil),
            t("İmza", "text.cursor", DeckEylem(tur: "metin", metin: "Sevgiler"), nil),
            t("Sabah", "sun.max", DeckEylem(tur: "coklu", adimlar: [DeckEylem(tur: "uygulama", id: "claude"), DeckEylem(tur: "bekle", ms: 500),
                                                                      DeckEylem(tur: "medya", islem: "oynat")]), nil),
        ]
        ilk += [DeckTus?](repeating: nil, count: 3)
        ilk.append(t("2", "chevron.right", DeckEylem(tur: "sayfa", sayfa: 1), nil))
        var iki: [DeckTus?] = [t("1", "chevron.left", DeckEylem(tur: "sayfa", sayfa: 0), nil)]
        iki += [DeckTus?](repeating: nil, count: 11)
        return Deck(uygulamalar: uyg, sayfalar: [DeckSayfa(ad: nil, tuslar: ilk), DeckSayfa(ad: nil, tuslar: iki)])
    }

    @MainActor static func kumanda() -> PcDurum {
        PcDurum(ad: "Bilgisayar", eylemler: [
            Eylem(id: "claude", ad: "Claude", simge: "sparkle", tur: "uygulama", acik: true, one: true),
            Eylem(id: "chrome", ad: "Chrome", simge: "globe", tur: "uygulama", acik: true),
            Eylem(id: "kod", ad: "VS Code", simge: "chevron.left.forwardslash.chevron.right", tur: "uygulama"),
            Eylem(id: "goz", ad: "Göz", simge: "eye", tur: "uygulama", acik: true),
            Eylem(id: "obs", ad: "OBS", simge: "record.circle", tur: "uygulama"),
            Eylem(id: "spotify", ad: "Spotify", simge: "music.note", tur: "uygulama"),
            Eylem(id: "klasor", ad: "Dosyalar", simge: "folder", tur: "uygulama"),
            Eylem(id: "kilitle", ad: "Kilitle", simge: "lock", tur: "guc"),
            Eylem(id: "uyku", ad: "Uyku", simge: "moon", tur: "guc"),
            Eylem(id: "yeniden", ad: "Yeniden", simge: "arrow.clockwise", tur: "guc", onay: true),
            Eylem(id: "kapat", ad: "Kapat", simge: "power", tur: "guc", onay: true),
        ], ses: Ses(seviye: 42, sessiz: false))
    }
}
