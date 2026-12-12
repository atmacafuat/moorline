# Kumanda protokolü v1 (PC ↔ Göz iOS "PC" sekmesi)

> **v2 (2026-11-23):** çekirdek yalnız 127.0.0.1'i dinler; telefon Kumanda'ya Göz ucu üzerinden gelir (`PROTOCOL-V2.md` §6.3). Uzak eşleşme, 6 haneli kod, `/eslestir`, imzalı uzak uçlar, `/yerel/kod`, `/yerel/kaldir` ve `_kumanda._tcp` duyurusu kalktı. Her `/yerel/*` isteği `X-Yerel: <%APPDATA%\Kumanda\yerel.jeton>` ve `Host: 127.0.0.1:8790` ister (yoksa 403 `jeton`/`host`); isteğe bağlı `X-Cihaz-Ad` kayda yazılır; `POST /yerel/ses` ayrıca `{"islem":"+"|"-"|"sessiz"}` alır.

> **Moorline.exe (2026-11-23, D madde 2):** çekirdek ayrı `kumanda.exe --hub` değil, Moorline.exe'nin içinde (`masaustu/src/kumanda.rs`); uçlar, jeton dosyası ve yanıtlar aynı. Farklar: `/yerel/cik` ve `/yerel/tepsi` yalnız `{"durum":"tamam"}` der (süreç ve tepsi Moorline'ın), `eylemler.txt` artık `%APPDATA%\Kumanda\eylemler.txt` (ilk açılışta eski exe yanındaki bir kez kopyalanır). Elle açılmış eski kumanda.exe varsa (kilit `Local\KumandaCekirdek`) Moorline ona dokunmaz.

Yalnız ev ağı. HTTP/1.1 + JSON (UTF-8). Port **8790**.

## Bulma
- mDNS/Bonjour servis tipi `_kumanda._tcp`, port 8790, örnek adı = PC adı (`COMPUTERNAME`).
- PC tarafı Windows'un yerleşik `DnsServiceRegister` API'si ile yayınlar (ek süreç yok).

## Eşleşme
- PC'de ayar penceresi açıkken 6 haneli kod üretilir; 60 sn geçerli, tek kullanımlık. 5 yanlış denemede 60 sn kilit.
- `POST /eslestir` gövde `{"kod":"482913","cihaz":"iPhone · Ayşe"}`
  - 200 → `{"id":"c1a2b3","anahtar":"<base64 32 bayt>","ad":"Masaustu-PC"}`
  - 401 → `{"hata":"kod"}` · 429 → `{"hata":"kilit","sure":60}`
- Telefon `id` + `anahtar`ı Keychain'de saklar. Anahtar bir daha ağda dolaşmaz.

## İmzalı istek (eşleşme dışındaki her şey)
Başlıklar:
- `X-Cihaz`: cihaz id
- `X-Zaman`: unix saniye
- `X-Nonce`: 16 bayt rastgele, hex
- `X-Imza`: hex( HMAC-SHA256( anahtar, METHOD + "\n" + PATH + "\n" + X-Zaman + "\n" + X-Nonce + "\n" + GÖVDE ) )
  - GET'te GÖVDE boş string.
Kurallar: |şimdi − X-Zaman| > 30 sn → 401; son 60 sn'de görülen nonce → 401; bilinmeyen/iptal edilmiş cihaz → 401 `{"hata":"cihaz"}` (telefon eşleşme ekranına döner).

## Uçlar
`GET /durum` →
```json
{"ad":"Masaustu-PC","eylemler":[
  {"id":"claude","ad":"Claude","simge":"sparkle","tur":"uygulama","acik":true,"one":true},
  {"id":"anydesk","ad":"AnyDesk","simge":"display.2","tur":"uygulama","acik":false},
  {"id":"kilitle","ad":"Kilitle","simge":"lock","tur":"guc"},
  {"id":"uyku","ad":"Uyku","simge":"moon","tur":"guc"},
  {"id":"yeniden","ad":"Yeniden","simge":"arrow.clockwise","tur":"guc","onay":true},
  {"id":"kapat","ad":"Kapat","simge":"power","tur":"guc","onay":true}],
 "ses":{"seviye":42,"sessiz":false}}
```
- `simge` = SF Symbol adı. `one:true` olan uygulama büyük kart (Claude). `acik` istek anında süreç listesinden bakılır (polling yok).
- `ses.seviye` okunamazsa `null` → telefon sayıyı gizler.

`POST /calistir` `{"id":"anydesk"}` →
- uygulama/kilitle/uyku: `{"durum":"basladi"}` (uygulama zaten açıksa öne getirir, `{"durum":"zaten"}`)
- `onay:true`: `{"durum":"bekliyor","sure":5}` → PC 5 sn sonra uygular; bu arada `POST /vazgec {"id":"kapat"}` → `{"durum":"iptal"}`
- hata: `{"durum":"hata","neden":"bulunamadi"}`

`POST /ses` `{"islem":"+"|"-"|"sessiz"}` → `{"seviye":48,"sessiz":false}`

## Yalnız 127.0.0.1 (ayar penceresi / Helm ↔ çekirdek)
- Uzak adresten gelirse 404. `X-Yerel: 1` başlığı yoksa ya da `Host` 127.0.0.1/localhost değilse 403 `{"hata":"baslik"}`
  (tarayıcı sayfası bu başlığı ön istek olmadan gönderemez; Host denetimi DNS rebinding'e karşı). Gövde 8192 baytı aşarsa 413 `{"hata":"buyuk","sinir":8192}`.
- `GET /yerel/durum` → `{"kod":"482913","kalan":48,"ad":"Masaustu-PC","ip":"192.168.1.20","cihazlar":[{"id","cihaz","son":"kilitle · 2 dk"}],"cpu":0.0,"ram_mb":2.8,"uyanma_dk":0}`
  - Kod **üretmez**: geçerli kod yoksa `"kod":"","kalan":0`.
- `POST /yerel/kod` → yeni kod `{"kod":"482913","kalan":60}` (60 sn, tek kullanımlık; eskisi geçersiz olur).
- `GET /yerel/eylemler` → `{"eylemler":[...]}`: imzalı `/durum` ile aynı liste; uygulamalarda ayrıca ham `exe`, `arg`, `surec`.
- `POST /yerel/eylemler {"eylemler":[{"id","ad","simge","exe","arg","surec","one"}]}` → `deck.json` uygulama kataloğunu baştan yazar (Dalga 2: `eylemler.txt` yerine `deck.json`, ilk açılışta bir kez içe aktarılır; ızgara uçları `GET /yerel/deck`, `POST /yerel/deck/bas`, `POST /yerel/deck/tus`, bkz. PROTOCOL-V2 §6.3)
  (yalnız uygulamalar; `#` ile kapalı satırlar ve yorumlar gider) → `{"durum":"tamam","sayi":n}`.
  Boş id/ad/exe, `|` ya da kontrol karakteri, yinelenen id, güç id'si → 400 `{"hata":"gecersiz","sira":i}`, dosya değişmez.
- `POST /yerel/calistir {"id","kuru":true|false}` (varsayılan kuru):
  - kuru → hiçbir şey çalışmaz: `{"durum":"kuru","tur":"uygulama","id","exe","arg","var","acik"}` ya da
    `{"durum":"kuru","tur":"guc","id","onay"}`; yoksa `{"durum":"hata","neden":"bulunamadi"}`.
  - `kuru:false` → imzalı `/calistir` ile aynı yanıt; kayda `| PC` yazılır. Eşleşmiş cihaz gerekmez.
  - `yeniden`/`kapat` → `{"durum":"bekliyor","sure":5}`: tek sayaç Kumanda'nınki (Helm ayrıca beklemez), 5 sn içinde
    `POST /yerel/vazgec` → `{"durum":"iptal","id"}` (bekleyen yoksa `{"durum":"hata","neden":"bekleyen yok"}`).
- `GET /yerel/ses` → `{"seviye":0-100,"sessiz"}` (durumda da `"ses"`) · `POST /yerel/ses {"seviye"?,"sessiz"?}` → aynı biçim;
  ikisi de yoksa 400 `{"hata":"alan"}`.
- `GET /yerel/parlaklik` → `{"seviye":0-100}` ya da desteklenmiyorsa `{"seviye":null,"neden":"yok"}` (önce WMI, sonra DDC/CI;
  birincil ekran) · `POST /yerel/parlaklik {"seviye"}` → aynı biçim.
- `POST /yerel/medya {"islem":"oynat"|"ileri"|"geri"}` → `{"durum":"tamam"}` (medya tuşu).
- `GET /yerel/medya` → `{"baslik","sanatci","oynuyor","uygulama"}`; çalan yoksa `{"baslik":null,"oynuyor":false}` (WinRT GSMTC).
- Kuru kipte ses/parlaklık/medya değişmez, yalnız kayda yazılır.
- `GET /yerel/kayit` → `{"satirlar":[...]}` (`kayit.txt` son 200 satır).
- `POST /yerel/kaldir {"id"}` · `POST /yerel/tepsi {"acik":true|false}` (hub kipinde yok sayılır) · `POST /yerel/cik`

## Hub kipi (`kumanda.exe --hub`, Helm alt süreci)
- Çekirdek zaten çalışıyorsa (mutex) pencere açmadan hemen çıkar (kod 0).
- Tepsi simgesi hiç gösterilmez; `ayar` içindeki `kapanis=tepsi` yok sayılır.
- stdin EOF/hata → süreç biter. Helm `stdin=PIPE` ile başlatmalı (stdin'siz başlatılırsa hemen çıkar).
- Çekirdeğin açtığı uygulamalar `CREATE_BREAKAWAY_FROM_JOB` ile Helm'in iş nesnesinden ayrılır (iş izin vermezse
  bayraksız açılır); stdin/stdout/stderr bağlanmaz.

## Eylem dosyası `eylemler.txt` (exe yanında, `#` yorum)
```
# id|ad|simge|exe|argüman|süreç adı|one
claude|Claude|sparkle|%LOCALAPPDATA%\AnthropicClaude\claude.exe||claude.exe|1
anydesk|AnyDesk|display.2|C:\Program Files (x86)\AnyDesk\AnyDesk.exe||AnyDesk.exe|
```
Güç eylemleri (kilitle, uyku, yeniden, kapat) ve ses yerleşiktir, dosyada yazmaz.
