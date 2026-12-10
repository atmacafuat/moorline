# Göz protokolü (iPhone uygulaması ↔ PC)

> **v2 (2026-11-23):** taşıma, eşleşme ve kimlik doğrulama `PROTOCOL-V2.md`'de (TLS + sabitlenmiş sertifika, QR eşleşme, Bearer jeton; `X-Cihaz`, ilk-gelen eşleşme ve Wake'in 8791 portu kalktı, yerel uçlar 127.0.0.1:8788 + `X-Yerel-Jeton`). Aşağıdaki uç gövdeleri geçerli.

IP yok: PC kendini yerel ağda Bonjour ile duyurur, telefon adıyla bulur. Aynı ağda değilse sıra telefonda bekler.

## Keşif
- Servis: `_goz._tcp`, port `8787`, örnek adı `Göz <bilgisayar adı>`.
- iOS Info.plist: `NSBonjourServices = [_goz._tcp]`, `NSLocalNetworkUsageDescription` (Türkçe kısa).

## Eşleşme (ilk gelen cihaz)
- Uygulama ilk açılışta rastgele bir UUID üretir, App Group'ta saklar; her istekte `X-Cihaz: <uuid>` başlığı.
- PC ilk gördüğü X-Cihaz değerini `eslesme.txt`'ye yazar (gitignore). Sonra yalnız o değeri kabul eder; başkasına 403.
  Yeniden eşleşmek için PC'de `eslesme.txt` silinir.

## Uçlar
- `GET /durum` → 200 `{"ad": "<bilgisayar adı>"}` (eşleşme kontrolü de yapılır; ilk istek eşleştirir).
- `POST /oge` → bir öğe gönderir. Başlıklar:
  - `X-Cihaz`: uuid
  - `X-Id`: öğenin uuid'i (aynı id ikinci kez gelirse yeniden işlenmez, yine 200)
  - `X-Tur`: `link` | `foto` | `video`
  - `X-Ad`: dosya adı, yüzde kodlanmış (link için boş olabilir)
  - `X-Not`: isteğe bağlı, kullanıcının notu, yüzde kodlanmış (ör. "danstaki geçişe bak"). İnceleme bu noktaya odaklanır,
    not.md başına `**Senin notun:**` yazılır (`bolum.istek`). Link gövdesinde URL'nin yanındaki metin de not sayılır.
  - Gövde: `link` → UTF-8 düz metin URL; `foto` → JPEG baytları (telefon HEIC'i JPEG'e çevirir, uzun kenar ≤ 2048);
    `video` → dosya baytları olduğu gibi (mov/mp4). En fazla 500 MB.
  - Yanıt: 200 `{"ok": true}`. Telefon yalnız 200 görünce öğeyi "gitti" yapar.
- `GET /incelemeler` → 200 `{"incelemeler": [...]}`, yeniden eskiye. Her öğe:
  `{"id": "20261029-194207", "tarih": "2026-10-29T19:42:07", "tur": "Reel|Short|TikTok|Gönderi|Foto|Video",
  "kanal": "tunestechtips", "baslik": "Claude + Blender MCP ile 3D sandık", "url": "..."|null,
  "oge": "<telefondaki öğe id'si>"|null, "kare": 6,
  "bolum": {"baslik","ne","kanca","gorsel","anlatim","neden","fuat","fikir"} (eksik olabilir), "not": "<not.md ham>"}`.
  `oge` telefonun gönderdiği `X-Id`; telefon "gitti" öğesini incelemesiyle bununla eşler (eski kayıtlarda null).
  `"hafif": true` ise veri tasarrufuyla incelendi: video indirilmedi, yalnız başlık/açıklama + kapak (`kare` 0 ya da 1).
- `GET /kare/<id>/<n>` → `image/jpeg`, n = 1..`kare` (480 px genişlik). İlk kare küçük resim olarak kullanılır.
- `GET /profil` → 200 `{"toplam": 3, "oruntuler": [{"ad", "sayi", "ayrinti"}], "gonderilenler": [{"tarih", "ne", "id"}],
  "metin": "<profil.md ham>"}`. `gonderilenler` yeniden eskiye; `id` inceleme id'si.
- Bu üç uç da `X-Cihaz` ister (eşleşme kontrolü). PC yalnız Göz penceresi açık ve anahtar açıkken dinler.

## Yerel istekler (aynı PC, tarayıcı eklentisi)
- 127.0.0.1 / ::1'den gelen istekler eşleşmesizdir: `X-Cihaz` gerekmez, `eslesme.txt` değişmez. Uçlar ve başlıklar aynı
  (`POST /oge` ile `X-Tur: link`, `X-Id`, gövde URL).
- Yalnız `Origin` başlığı olmayan ya da `chrome-extension://` kaynaklı istekler yerel sayılır; sıradan web sayfaları
  (`https://...` Origin) 403 alır, yoksa her açık site PC'ye link gönderip inceleme başlatabilirdi.
- CORS: yerel isteklere `Access-Control-Allow-Origin: *`; `OPTIONS` ön isteği 204 ve
  `Access-Control-Allow-Headers: X-Tur, X-Id, X-Ad, Content-Type`.
- Göz penceresinde de link yapıştırılabilir ya da sürükle-bırak yapılabilir (aynı sıraya girer).

## not.md bölümleri (`bolum` anahtarları)
- Yeni: `baslik`, `konu` (Ne anlatıyor), `dogru` (Doğru mu), `yarar` (İşimize yarar mı, vurgulu), `bicim` (Biçim), `fuat`.
- Eski notlar: `ne`, `kanca`, `gorsel`, `anlatim`, `neden`, `fikir` (vurgulu "Somut fikir"). İstemciler ikisini de gösterir.

## Veri tasarrufu (PC)
- Video her zaman en çok 360p + en düşük http ses akışıyla indirilir (kareler 480 px; whisper için yeter). Instagram galerisinden yalnız görseller.
- PC penceresindeki yaprak anahtarı açıkken link videosu indirilmez: `yt-dlp --skip-download --write-info-json --write-thumbnail`,
  not.md başına "_Hafif inceleme (video indirilmedi)._" yazılır. Kartta yaprak rozeti ve "Tam incele" (videoyu indirip
  yeniden inceler, yenisi eskisinin yerine geçer, profil satırı da yenilenir). Foto/video zaten telefondan geldiği için etkilenmez.
- Kendiliğinden: Windows ağı kotalıysa (NetworkCostType ≠ Unrestricted) ya da IP 172.20.10.x (iPhone erişim noktası) ise açılır;
  elle değiştirilebilir, ağ değişince elle seçim sıfırlanır.

## v7 uçları (hepsi `X-Cihaz` ister; yerel istekler eşleşmesiz)
- `/incelemeler` öğelerine `"etiketler": ["AI araçları", ...]` (1-3 konu etiketi, eski kayıtlarda da var) ve `"uzun": true|false`
  (video > 90 sn: 10 kare, "Ne anlatıyor" zaman damgalı ana noktalar) eklendi. `kare` en çok 10; `GET /kare/<id>/<n>` n = 1..10.
- `GET /isler` → `{"projeler": ["Shorts fabrikası","Eskiler","Göz","MineDesk","Flux","TelKam","SleeveWide","Genel"],
  "isler": [{"id": "a1b2c3d4", "proje": "Eskiler", "tarih": "2026-10-29", "metin": "...", "inceleme": "20261029-194207"|"",
  "yapildi": false}]}`. Kaynak `goz/isler.md` (PC'de düzenlenebilir).
- `POST /is` gövde JSON `{"proje": "...", "metin": "...", "inceleme": "<id>"}` → 200 `{"ok": true, "id": "..."}`;
  proje listede değilse 400. (Telefondaki "İşe dönüştür".)
- `GET /ozet` → son haftalık özet `{"tarih": "2026-10-29", "metin": "<markdown>"}`; yoksa `{}`.
  Özet `goz/ozet/<tarih>.md`; Göz açılınca son özet 7 günden eskiyse ve o hafta gönderi varsa tek API çağrısıyla üretilir.

## v8 (hız + kaynaklar)
- `/incelemeler` yanıtına üst düzey `"hatalar": [{"id", "oge", "url", "sebep", "tarih"}]` eklendi: kalıcı olarak indirilemeyen
  gönderiler (sebep Türkçe kısa: "erişilemez" | "giriş istiyor" | "desteklenmiyor"). Bunlar yeniden denenmez; `oge` telefondaki öğe id'si.
- İnceleme öğelerinde `"dogrulaniyor": true` = "Doğru mu" web doğrulaması arka planda sürüyor; bitince metin güncellenir.
- `tur` artık `Makale` ya da `Repo` da olabilir: video olmayan linkler sayfa modunda (okunabilir metin + og:image kapak) incelenir.

## v9
- "<ad> neden paylaşmış" bölümü kaldırıldı (`bolum.fuat` artık gelmez; eski notlarda da gösterilmez).
- İnceleme öğesine `"geri": "" | "ilham" | "yarar" | "yanlis"` (tek dokunuş geri bildirim) ve `"gizli": bool` eklendi.
  `/incelemeler` gizlenenleri döndürmez. Örüntü güncellemesi `ilham`/`yarar`'ı ağırlıklı kullanır, `yanlis`'i profile katmaz.
- `POST /geri` gövde `{"id": "<inceleme id>", "tur": "ilham|yarar|yanlis"}` → 200 `{"ok": true}`. Aynı türü yeniden göndermek
  ya da `"tur": ""` geri bildirimi kaldırır.
- `/incelemeler` `hatalar[]` öğelerine `"eylem"`: tek cümlelik Türkçe yönlendirme (ör. "Giriş istiyor: ekran görüntüsünü fotoğraf olarak gönder").
- `/profil` yanıtına `"kanallar": [{"ad", "sayi"}]` (en çok gönderilen 5 kanal).
- Silme, gizleme, yeniden inceleme, iptal yalnız PC penceresinden (telefon salt okunur).

## v10 (yenileme, 2026-11-11)

Durum dili her yüzeyde aynı: `geldi` → `indiriliyor` → `dinleniyor` → `inceleniyor` → `hazir`; ayrıca `tekrar` (daha önce
incelenmiş, yeni inceleme yok), `hata` (kalıcı), `iptal`, `bekliyor` (geçici hata, Göz yeniden açılınca denenir).
Görünen adlar: Geldi, İndiriliyor, Dinleniyor, İnceleniyor, Hazır, Tekrar, Hata, İptal, Bekliyor.

### Parti
- Son gelişten sonra 30 sn içinde gelen öğe aynı partiye girer; yoksa yeni parti açılır. Kaynak fark etmez.
- `POST /oge` isteğe bağlı başlıklar: `X-Parti: <uuid>` (telefonun toplu gönderim kimliği; aynı değer = aynı parti, 30 sn kuralı
  yerine geçer), `X-Toplam: <n>` (telefonda bu partide kaç öğe var; sayaç baştan `0/15` başlar), `X-Kaynak: telefon|chrome|pc`
  (yoksa: yerel olmayan istek `telefon`, `chrome-extension://` Origin'li yerel `chrome`, pencere `pc`).
- Kayıt `partiler.json` (yerel, gitignore): son 30 parti. Parti:
  `{"id", "basla": epoch, "son": epoch, "toplam": n, "kaynak": "telefon|chrome|pc|karisik", "bitti": bool,
  "ogeler": [{"oid", "tur", "ad", "kaynak", "durum", "inceleme": "<ilham id>"|null, "sebep": ""}],
  "say": {"geldi", "isleniyor", "hazir", "tekrar", "hata", "iptal"}, "kalan_sn": n|null, "maliyet": $}`.
  `toplam` = max(X-Toplam, öğe sayısı). `bitti` = hiçbir öğe geldi/indiriliyor/dinleniyor/inceleniyor değil.
- `tekrar`: `onceden_incelendi` artık sessiz değil; öğe `tekrar` olur ve `inceleme` mevcut incelemenin id'si.
- `kalan_sn`: kalan öğe × son 20 öğenin ortalama süresi ÷ işçi sayısı (veri yoksa 90 sn/öğe).
- `maliyet`: partideki incelemelerin `kaynak.json` `maliyet.toplam` toplamı.

### Okunmamış
- Yeni incelemenin `kaynak.json`'ına `"goruldu": false` yazılır; alan yoksa görülmüş sayılır (eski kayıtlar yeni görünmesin).
- `/incelemeler` öğelerine `"yeni": bool`, `"kaynak": "telefon|chrome|pc"`, `"parti": "<parti id>"|null` eklendi.
- `POST /goruldu` gövde `{"idler": ["<ilham id>", ...]}` ya da `{"hepsi": true}` → `{"ok": true}`.

### Canlı durum
- `GET /canli` → `{"acik": bool, "parti": <son parti>|null, "partiler": [<son 5 parti, özet: ogeler hariç>],
  "islenenler": [{"oid", "ad", "tur", "durum", "adim_bilgi"}], "bekleyenler": [{"oid", "ad", "tur", "kaynak", "istek"}],
  "duraklatildi": bool, "ay_maliyet": $, "yeni": n, "eklenti": {"bagli": bool, "zaman": epoch|null}}`.
  Telefon bunu 2 sn'de bir sorar (yalnız uygulama öndeyken).
- Ay maliyeti: bu ay oluşturulan incelemelerin `maliyet.toplam` toplamı.

### Sıra yönetimi (telefon ve pencere; hepsi `X-Cihaz`, yerel eşleşmesiz)
- `POST /sira` gövde `{"eylem": "one_al"|"iptal"|"duraklat"|"devam"|"hepsini_iptal", "oid": "<öğe id>"}` → `{"ok": bool}`.
  `one_al`: bekleyen öğe sıranın başına geçer. `duraklat`: işçiler yeni öğe almaz (sürmekte olan biter). `hepsini_iptal`:
  bekleyenlerin hepsi iptal (işlenen dahil).
- `POST /inceleme` gövde `{"eylem": "sil"|"gizle"|"goster"|"tam"|"yeniden", "id": "<ilham id>"}` → `{"ok": bool}`
  (v9'daki "telefon salt okunur" kuralı kalktı).
- `POST /hata` gövde `{"eylem": "tekrar"|"sil", "id": "<hata id>"}` → `{"ok": bool}`. Hata listesi `/incelemeler` `hatalar[]`.
- `POST /soru` gövde `{"id": "<ilham id>", "soru": "..."}` → `{"ok": true, "cevap": "...", "maliyet": $}`. Not, döküm ve kare
  açıklamalarıyla tek Haiku çağrısı; cevap `ilham/<id>/sorular.json`'a eklenir. `/incelemeler` öğesinde `"sorular": [{"soru","cevap","tarih"}]`.

### Eklenti kalp atışı
- `POST /kalp` (yerel, eklenti) gövde boş → `{"ok": true, "acik": bool}`. Eklenti açıkken dakikada bir ve menü açılınca gönderir.
  `bagli` = son 3 dk içinde kalp geldi.

### Kapanış
- Pencere kapatılırken iş sürüyorsa arayüz uyarı gösterir: "Bitince kapat" (sıra boşalınca kendisi kapanır) | "Şimdi kapat" | Vazgeç.
- Açılışta `gelen/` ve `ilham/` içinde `not.md`'siz yarım klasörler temizlenir; kalan öğe sayısı arayüzde "N gönderi kaldığı yerden".

### Kaldığı yerden yükleme (TRANSFER-PLAN, v10)
- `HEAD /oge/<öğe id>` → 200, başlık `X-Alinan: <bayt>`: PC'de duran yarım dosyanın boyu (`gelen/<id>/veri.yarim`); öğe tamamsa `-1`,
  hiç yoksa `0`. `X-Cihaz` ister (yerel eşleşmesiz).
- `POST /oge` isteğe bağlı `X-Baslangic: <bayt>`: gövde bu bayttan sonrası. PC yarım dosyayı o noktada keser ve üstüne yazar
  (geride başlamak serbest). `X-Baslangic` > alınan bayt → 409 `{"ok": false, "alinan": n}` (boşluk kalmasın). Aynı öğe başka
  bağlantıda yükleniyorsa 409. Bitince `veri.yarim` → `veri`, `meta.json` yazılır (tamam işareti değişmedi).
- Bağlantı koparsa yarım dosya kalır; Göz açılışında 24 saatten genç yarım yüklemeler silinmez.
- Telefon kopan yüklemede: `HEAD` → `X-Alinan`; `-1` ise "gitti"; değilse dosyanın o bayttan sonrasını `X-Baslangic` ile yollar.

## Wake (ham dosya aktarımı, Helm; ayrıntı `masaustu/src/wake.rs`)
- Ayrı port `8791`, aynı PC adresi (Göz Bonjour'u). Göz ağ anahtarı kapalıysa 503; özel IP dışı 403; yalnız `eslesme.txt`'deki
  `X-Cihaz` (eşleşme burada kurulmaz). Göz'ün inceleme sırasına hiç girmez.
- `GET /wake/durum` → `{"ad"}`. `POST /wake/al` (`X-Id`, `X-Ad` yüzde kodlu, gövde ham dosya) → `İndirilenler\Wake`, ad çakışırsa
  `ad (2).uz`, kopan aktarımın yarımı silinir; yanıt `{"ok", "ad"}`, aynı `X-Id` yeniden → aynı yanıt.
- PC→telefon: `GET /wake/kuyruk` → `{"ogeler": [{"id", "ad", "boy"}]}`, `GET /wake/dosya/<id>`, kaydedince `POST /wake/aldim/<id>`.
  "aldım" gelmezse öğe 2 dk sonra yeniden sunulur. Akış koparsa öğe "hata" olur, PC'de Yeniden dene'ye dek sunulmaz.
- Klasör: PC→telefon tek dosya `<ad>.zip` (sıkıştırmasız, anında üretilir, `Transfer-Encoding: chunked`, `boy` yaklaşık);
  telefon→PC zip'siz, dosya başına `POST /wake/al` + `X-Klasor` (yüzde kodlu göreli yol, `Tatil/Gün 1`; `..` atılır).
- Gelen klasör: Al penceresinde seçilen > tür kuralı (`wake.json` `kural`) > `İndirilenler\Wake`.
- Sağ tık (HKCU `*\shell\Wake`) yolu `wake-giden.txt`'ye yazar; açık Helm'e `Local\moorline.goz.wake` olayı, kapalıysa
  `Moorline.exe --wake` (gizli ana pencere, iş bitince kapanır). Gönder penceresi kuyruğa yalnız Gönder'e basılınca alır.
