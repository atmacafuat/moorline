# Moorline PC arayüz dili (tasarım v3)

Kaynak: `kabuk.css` (belirteçler + ortak bileşenler) ve `kabuk.js` (ray, geçiş, adacık). Sayfalar yeni renk ya da yazı tipi tanımlamaz; buradaki adları kullanır.

## İlkeler

- Ekranda yalnız şu an süren iş görünür. Paragraf ya da ipucu yazılmaz; anlamı simge ve sayı taşır.
- Tek vurgu rengi mavidir (`--vurgu-z`). Yeşil bağlı ya da açık, turuncu dikkat, kırmızı yalnız tehlike demektir.
- Sayfa düzeni: başlık (30 px) → altında telefon satırı → kartlar. Kart ızgarası yoktur. Sağda çerçevesiz liste olabilir.
- Hareket tek yay motorundan gelir: `--yay` / `--yay-s` yumuşaktır, `--sicra` / `--sicra-s` sıçramalıdır. `kabuk.js` bunları CSS `linear()` olarak üretir. Animasyon yalnız bir şey değişince oynar; yeniden çizimde oynamaz. `prefers-reduced-motion` genel kuralla kapanır.
- Erişilebilirlik:
  - Her düğme gerçek bir `<button>` olur.
  - Simge düğmenin `aria-label`'ı vardır.
  - Tıklanabilir alan en az 36 px'tir; ray ve satırlarda 44 px ve üstüdür.
  - Odak halkası `:focus-visible` ile mavidir.
  - Tüm metin `dil-tr.js` / `dil-en.js` içinden gelir.

## Belirteçler

| Ad | Anlamı |
|---|---|
| `--pencere` | Ray ve pencere zemini (açık `#f4f4f6`, koyu `#0a0a0b`) |
| `--icerik` | Sayfa zemini (açık beyaz, koyu siyah) |
| `--kart` | Kart (açık `#f4f4f6`, koyu `#1c1c1e`) |
| `--yuzey-u` | Kalkık yüzey: seçili ray öğesi |
| `--sec-z` | Seçili bölme parçası |
| `--dolgu`, `--dolgu2` | Saydam dolgu: düğme, kutucuk, çizgi zemini |
| `--etiket`, `--etiket2`, `--etiket3` | Metin: birincil, ikincil, üçüncül |
| `--ayrac` | 0.5 px ara çizgi |
| `--vurgu`, `--vurgu-z` | Mavi: metin/simge ve zemin |
| `--yesil(-n)`, `--turuncu(-n)`, `--kirmizi` | Durum renkleri (`-n` = nokta/zemin tonu) |
| `--golge-u` | Kalkık gölge |
| `--cam`, `--cam-cizgi` | Bildirim ve seçim çubuğu camı |
| `--f`, `--fd` | Sistem yazı tipi (Segoe UI Variable Text/Display). Lisans gereği depoya gömülmez; Windows 11'de yerelde vardır. |

Eski adlar (`--zemin`, `--yuzey*`, `--murekkep`, `--gumus`, `--cizgi`, `--kir`, `--serif`, `--sans`) yeni paletle eşlenmiştir. Yeni kodda kullanılmaz. `--mono` (gömülü Geist Mono) yalnız gerçekten kod olan metinde kullanılır; IP ya da sayı için kullanılmaz, sayılar `tabular-nums` ile yazılır.

## Kabuk (kabuk.js)

- `Helm.sayfa(ad, {baslat, gorunur})`, `Helm.git(ad)`, `Helm.api(ad)`. Bunlarda değişiklik yok.
- Sayfa iskeleti: `.sayfa > .ust > .sbas > b` (başlık) + `small` (alt satır, nokta + metin) + `.rozet` (telefon satırı, kabuk ekler) ve `.sarac` (sağdaki eylemler), `.govde`.
- Ray sırası: Bugün, Göz, Aktarım, Pano, Kumanda, Ekran, Kamera, Ses … Ayarlar (en altta). Kısayollar Ctrl+1..8 ve Ctrl+,.
- `Helm.rz(ad, n)`: ray rozeti (mavi sayı).
- Canlı adacık:
  - `Helm.ada(kimlik, v)` ekler, `Helm.ada(kimlik, null)` kaldırır. `v` alanları:
    - `sayfa`: zorunlu. O sayfa açıkken adacık görünmez.
    - `ikon`: `kabuk.js` simge adı, `#sembol` adı ya da svg.
    - `deger`: kısa değer, ör. `%42`.
    - `p`: 0–1 arası; verilirse halka ve çizgi çizilir.
    - `baslik`, `alt`, `alt2`, `hiz`: açık görünümün satırları.
    - `ton`: `g` / `o` / `n`.
    - `dugme: {ad, f}`: tek düğme.
  - Kurallar:
    - Tek kapsül; birden çok iş varsa 4 sn'de bir döner.
    - Açık içerik boşalınca kapanır.
    - Pencere gizliyken görünmez ve zamanlayıcı durur.
  - Durumu `kabuk.js` tutar; sayfa yalnız değer değişince `Helm.ada` çağırır.
- `Helm.adaFlas(v)`: en çok 2 sn açık gösterir (ör. "Bağlandı").

## Ortak sınıflar

| Sınıf | Rol |
|---|---|
| `.kutu` | Kart: `--kart`, 18 px köşe, 22×24 iç boşluk |
| `.kb` | Kart başlığı (15 px, 600); `.sagda` sağ uç |
| `.ust-bas` | Kart üst satırı: simge + küçük ikincil metin + `.sagda` (ör. "› Aktarım  Gidiyor … 31,5 MB/sn") |
| `.cip` (`.mavi` `.yesil` `.turuncu`) | Küçük durum hapı (22 px) |
| `.dev` | Büyük sayı (28 px); yanındaki `span` ikincil |
| `.grup-bas` | Bölüm başlığı (15 px, 600) |
| `.grup` > `.satir` (`.metin` > `.m1` `.m2`, `.ikon`, `.deger`) | Gruplu liste, en az 48 px satır, 0.5 px girintili ara çizgi |
| `.satirlar > li` | Çerçevesiz liste (Son işler): 36 px `.ikon` + metin + sağda değer |
| `.hapd` / `.btn` | Dolgu hap düğme (36 px). `.kir` / `.ana` = mavi ana eylem, `.koyu` = ters, `.sade` = mavi metin, `.yuv` = yuvarlak, `.buyuk` = 44 px |
| `.yd` | 36 px yuvarlak simge düğmesi |
| `.seg` (+ `Helm.seg(el, cb)`) | Bölmeli seçici; seçili parça kayar. `.kucuk` = 30 px |
| `.anh` (`.on` ya da `aria-checked=true`) | Anahtar, açıkken yeşil |
| `.cizgi-b > i` (`--p`) | İnce ilerleme çizgisi |
| `.rota` (`.uc`, `.hat > i + em`, `--p`) | iPhone ——●—— PC rotası |
| `.surgu > i + .ic` (`--v` 0–100) | Ses/parlaklık sürgüsü |
| `.uyg > i` | 52 px renkli uygulama kutucuğu + ad |
| `.uyari` | Turuncu blok (Telefon yok): `b` + `span` + sonda tek düğme |
| `.nokta` (`.o` `.sonuk`) | 8 px durum noktası: yeşil / turuncu / gri |
| `.bosd`, `Helm.bos(ciz, metin)` | Boş durum: çizim + tek satır |
| `.giris` | Yeni gelen kartın tek seferlik sıçramalı girişi |
| `.kapanis` | Bulanık örtü + ortada kart (onay soruları) |
| `.tost`, `.secbar` | Cam bildirim ve seçim çubuğu |
