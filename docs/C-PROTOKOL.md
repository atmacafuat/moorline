# Moorline C paketi — telefon uçları (iPhone ↔ PC)

`PROTOCOL-V2.md` üstüne ek. Taşıma, sabitleme, eşleşme, hata kodları (§7) aynen geçerli. iOS tarafı yazıldı
(`ios/Goz/Telefon.swift`, `ios/Goz/Niyetler.swift`, `ios/Goz/KumandaAg.swift`); bu dosyadaki uçlar PC'de
(`masaustu/`) henüz yok, ayrı uygulanacak.

## 0. Ortak kurallar

- Hepsi `https://<pc>:8787`, `Authorization: Bearer <jeton>`, **onaylı** cihaz. Onaysız → `403 {"hata":"onay"}`,
  bilinmeyen jeton → `401 {"hata":"jeton"}`.
- `/telefon/*` uçları HMAC istemez (komut çalıştırmaz, yalnız veri; tek istisna §6, kendi izniyle). Kumanda eylemleri (§5) her zamanki gibi
  `X-Zaman` / `X-Nonce` / `X-Imza` ile `/kumanda/calistir`'dan gider.
- Gövde `Content-Type: application/json`, UTF-8. Gövde sınırı: `/telefon/pano` 256 KB, diğerleri 8 KB → üstü `413`.
- Bozuk JSON / eksik alan → `400 {"hata":"govde"}`.
- Her şey **cihaz başına** tutulur (birden çok telefon eşleşebilir). PC tarafı `cihaz` kimliğini jetondan bilir.
- Telefon uygulaması iOS'ta yalnız ön plandayken (ve arka plana geçtikten sonraki birkaç saniye) istek atar;
  ücretsiz Apple hesabıyla APNs yok. PC "telefon sustu" durumunu zaman damgasıyla anlar, hata saymaz.

## 1. Pano eşitleme

Telefonda ayar `pano.esitle` (UserDefaults Bool, **varsayılan kapalı**). Kapalıyken telefon bu uçlara hiç gitmez.
PC'de de ayrı bir aç/kapa olmalı (cihaz ayarında `pano`); PC tarafı kapalıysa iki uç da `403 {"hata":"izin"}` döner,
telefon bunu sessizce "kapalı" sayar. Yalnız düz metin (v1); resim/dosya yok.

### 1.1 Telefon → PC
```
POST /telefon/pano
{"metin": "<en çok 256 KB UTF-8>"}
```
- `200 {"surum": <int>}` — PC panosuna yazıldı. `surum` PC'nin pano sayacıdır (bkz. 1.2); PC bu sürümü
  `kaynak: "telefon"` diye işaretler ki telefona geri yansıtmasın.
- Telefon ne zaman yollar: uygulama öne geldiğinde ve öndeyken 2 sn'de bir `UIPasteboard.general.changeCount`
  değiştiyse ve panoda metin varsa. (iOS okumada "Yapıştırmaya izin ver" sorar; kullanıcı Ayarlar › Moorline'dan
  kalıcı izin verebilir.) Aynı metni üst üste yollamaz.
- `bildirim.telPC` ve `bildirim.telPC.pano` açıksa telefon ayrıca `POST /telefon/bildirim {"tur":"pano",...}` yollar.

### 1.2 PC → telefon
```
GET /telefon/pano
```
- `200 {"surum": <int>, "metin": "<metin>" | null, "kaynak": "pc" | "telefon"}`
- `surum`: PC panosundaki metin her değiştiğinde 1 artar (PC açılışında 0'dan başlayabilir; telefon sayı
  küçülünce sıfırlanmış sayar). `metin` null: PC panosunda metin yok.
- Telefon her 2 sn'de bir (yalnız öndeyken) sorar; `surum` son gördüğünden farklı **ve** `kaynak == "pc"` ise
  `UIPasteboard.general.string = metin` yapar. İlk sorguda yalnız `surum`'u kaydeder, panoya yazmaz
  (açılışta eski PC panosu telefonu ezmesin).
- PC panosunu izlerken (ör. `AddClipboardFormatListener`) parola yöneticilerinin
  `ExcludeClipboardContentFromMonitorProcessing` / `CanIncludeInClipboardHistory = 0` biçimini taşıyan içeriği
  **saymamalı** (surum artmaz, metin verilmez).

### 1.3 PC pano geçmişi
```
GET /telefon/pano/gecmis
```
- `200 {"ogeler": [{"id": <int>, "metin": "<metin>", "zaman": <unix sn>, "kaynak": "pc" | "telefon", "cihaz": "<ad>"}]}` — en yeni başta, en çok 20.
- Telefon PC'nin kopyalarını ve kendi yolladıklarını alır (`cihaz` PC'ninkinde boş). Başka telefonun metni verilmez; PC'de
  Pano sayfasından geri kopyalansa da (1.2'de de `metin` null). PC'nin kendi sayfası hepsini gösterir.
- PC `AddClipboardFormatListener` ile dinler; liste yalnız bellekte, diske yazılmaz, PC kapanınca gider.
- Parola yöneticisi biçimleri (1.2) listeye girmez. iPhone'da böyle bir işaret okunamaz: telefondan gelen her metin girer.
  Aynı metin yeniden kopyalanırsa başa geçer. Boş/256 KB üstü metin girmez.
- İzin 1. bölümdeki `pano` izni; kapalıysa `403 {"hata":"izin"}`. Telefon dokunulan öğeyi kendi panosuna yazar.

## 2. Pil / şarj

```
POST /telefon/pil
{"seviye": 0-100, "sarj": true|false, "dolu": true|false}
```
- `200 {}`. PC bu cihazın son değerini zamanıyla saklar; sağ üst telefon çipinde gösterir.
  Son değer 10 dk'dan eskiyse çip "bilinmiyor" (gri) olur.
- `seviye`: `UIDevice.batteryLevel * 100` yuvarlanmış; iOS -1 verirse telefon yollamaz.
  `sarj`: `.charging` ya da `.full`; `dolu`: `.full`.
- Telefon ne zaman yollar: öne gelince, seviye ya da durum değişince (iOS %5 adımla haber verir), en sık 30 sn'de bir.
- **Düşük pil uyarısı PC'de**: telefon seviye şarjsızken %20'yi ya da %10'u aşağı geçtiğinde (her eşik şarja
  takılana kadar bir kez) `bildirim.telPC` ve `bildirim.telPC.pil` açıksa
  `POST /telefon/bildirim {"tur":"pil","baslik":"Telefon pili düşük","metin":"%18"}` yollar. PC kendi başına eşik
  hesaplamaz; çipi kırmızıya çevirmek için `seviye <= 20 && !sarj` yeter.

## 3. Bildirim: telefon → PC

```
POST /telefon/bildirim
{"tur": "pil" | "pano" | "dosya" | "inceleme" | "conch", "baslik": "<≤ 60 karakter>", "metin": "<≤ 200 karakter>"}
```
- `200 {}`. PC bir Windows bildirimi gösterir (başlık + metin, uygulama adı Moorline). Uzunu PC keser.
- Hangi türün yollanacağına **telefon** karar verir (ayar anahtarları aşağıda); PC filtrelemez, yalnız hız sınırı
  koyar: cihaz başına dakikada en çok 10 → fazlası `429 {"hata":"cok"}`, telefon atar, yeniden denemez.
- Telefonun yolladığı olaylar: `pil` (§2), `pano` (§1.1), `dosya` (Wake ile telefondan PC'ye dosya gitti),
  `inceleme` (Göz'e öğe gitti). `conch` şimdilik telefondan yollanmıyor (Conch durumu yayın uzantısında).

Ayar anahtarları (UserDefaults, telefon):

| anahtar | varsayılan |
|---|---|
| `bildirim.telPC` | açık |
| `bildirim.telPC.inceleme` / `.pil` / `.conch` / `.dosya` / `.pano` | açık |
| `bildirim.pcTel` | **kapalı** |
| `bildirim.pcTel.inceleme` / `.dosya` | açık (ana anahtar kapalıyken etkisiz) |
| `pano.esitle` | **kapalı** |

## 4. Bildirim: PC → telefon (yalnız ayarla, varsayılan kapalı)

```
GET /telefon/bildirimler/<son>
```
- `<son>`: telefonun gördüğü son bildirim kimliği (tamsayı). `0` = "yalnız imleci ver": PC boş liste ve güncel
  `son` döner (ilk açılışta eski bildirimler yağmasın).
- `200 {"son": <int>, "ogeler": [{"id": <int>, "tur": "inceleme" | "dosya", "baslik": "...", "metin": "...", "zaman": <unix sn>}]}`
  — yalnız `id > son` olanlar, artan sırada, en çok 20.
- PC cihaz başına son 50 bildirimi bellekte tutar (kalıcı olması gerekmez; PC yeniden başlayınca kimlik sıfırlanırsa
  telefon `son` küçüldü diye kendi imlecini PC'ninkine eşitler).
- PC ne zaman kuyruğa koyar: `inceleme` — telefondan gelen öğenin incelemesi bitti; `dosya` — PC'den telefona Wake
  dosyası sıraya kondu. Hangilerini göstereceğine telefon karar verir (`bildirim.pcTel.<tur>`), PC hepsini koyar.
- Telefon yalnız `bildirim.pcTel` açıkken, uygulama öndeyken 10 sn'de bir sorar; gelenleri yerel bildirim
  (`UNUserNotificationCenter`) olarak gösterir. Ayar ilk açıldığında bildirim izni istenir.
  **Sınır:** APNs yok → uygulama kapalı/askıdayken PC → telefon bildirimi gelmez.

## 5. Siri / Kısayollar

| niyet | ne yapar | PC'de gereken |
|---|---|---|
| "Conch'u aç" (`ConchuAc`) | `POST /kumanda/calistir {"id":"conch"}` (HMAC'li) | **yeni** eylem `conch`: Conch modülünü açıp Bluetooth alıcıyı başlatır. Yanıt `{"durum":"basladi"}` ya da `{"durum":"zaten"}`. Yeni izin `conch` (varsayılan kapalı, `IZINLER`'e eklenir); izinsiz → `403 {"hata":"izin"}`. `/kumanda/durum` eylem listesinde `{"id":"conch","ad":"Conch","simge":"hifispeaker","tur":"uygulama"}` |
| "PC'yi kilitle" (`PCKilitle`) | `POST /kumanda/calistir {"id":"kilitle"}` (HMAC'li) | yok, var olan `kilitle` eylemi + izni |
| "Son fotoğrafı PC'ye gönder" (`SonFotoGonder`) | Fotoğraflar'daki en yeni foto → Wake sırası → `POST /wake/al` | yok, var olan Wake ucu |

- Niyetler uygulamayı açmaz; sonucu Siri kısa bir cümleyle söyler ("Kilitlendi", "İzin yok — PC'de aç", "PC bulunamadı").
- PC adresi aranmaz: eşleşmedeki son çalışan adres (`Kasa.pcURL`). PC'ye 8 sn'de ulaşılamazsa "PC bulunamadı".
- Son fotoğraf PC'ye gidemezse Wake sırasında kalır, uygulama açılınca gider.

## 6. PC'de aç

```
POST /telefon/ac
{"url": "https://..."}
```
- `ac` izni (varsayılan kapalı); kapalıysa `403 {"hata":"izin"}`.
- PC adresi çözer ve yeniden yazar, varsayılan tarayıcıya yalnız bunu verir. `http`/`https` dışı, kullanıcı adı/parola
  ya da denetim karakteri taşıyan, 2048 baytı aşan → `400 {"hata":"url"}`.
- `200 {}` açıldı · `429 {"hata":"cok"}` cihaz başına dakikada 10 (bildirimden ayrı sayılır) · `503 {"hata":"ac"}` açılamadı.
- Telefon: Paylaş › Aktarım, yalnız dosyasız web bağlantısında. Tek deneme; PC yoksa sıraya alınmaz.
