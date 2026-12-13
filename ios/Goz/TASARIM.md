# iOS tasarım v3 — bileşenler (ekran ajanları için)

Kaynak: `moorline-notlar/tasarim-v3/claude2/index.html` (iPhone bölümü). Hepsi `Goz/Tema.swift` içinde.
Dil: sistem iOS. SF Pro, gruplu listeler, büyük başlık, tek mavi vurgu. Paragraf/ipucu yok, simge anlatır.

## Renk (`T`)
| Ad | Kullanım |
|---|---|
| `zemin` | sayfa (#F2F2F7 / #000) — `.zeminli()` |
| `yuzey` | grup, kart (#FFF / #1C1C1E) |
| `murekkep`, `gumus`, `ikincil` | yazı 1., 2., 3. |
| `cizgi` | 0,5 pt ayraç |
| `dolgu`, `dolgu2` | ikincil düğme, kaydırıcı yolu, çip / arama alanı |
| `vurgu`, `vurguYazi` | ana düğme zemini, ilerleme / mavi metin |
| `yesil`, `yesilYazi` | bağlı noktası, bitti / puan, "İzinli" |
| `turuncu`, `turuncuYazi` | kopuk noktası, uyarı zemini / uyarı metni |
| `tehlike` | Kapat, Unut, hata |
| `kart` + `kartYazi` | koyu blok (adacık dili); ikisi birlikte |

Eski adlar duruyor: `kirmizi` = `vurgu`, `yuzey2` = `dolgu`. Ekranı yenilerken gerçek anlamına geç.
`T.kirmizi` hata anlamında kullanılan yerler (→ `T.tehlike`): Ayarlar:291, Uyandir:140, Kumanda:434, Bugun:37.
Toggle maketteki gibi yeşil: `.tint(T.yesil)` (kök tint mavi).

## Yazı (`F`)
`buyuk` 34/700 sayfa başlığı · `baslik` 22/700 · `bolum` 20/700 bölüm (`Etiket`, üstte 26 altta 10 boşluk) ·
`levha` 17/600 kart başlığı · `govde` 17 · `alt` 15 · `dip` 13 · `minik` 12 · `sayi`/`sayiAlt`/`kod` eşit genişlikli rakam.
`F.geist/mono/serif` eski adlar, artık sistem yazısı. Özel yazı tipi yok (Geist, Instrument Serif kaldırıldı).

## Hareket (`H`)
`yay` (.5 sn, sakin): sayfa, düğme basışı. `zipla` (.6 sn, hafif taşma): kart girişi, uyarı bloğu. Her animasyonda
`accessibilityReduceMotion` kontrolü (yalnız solma).

## Bileşenler
| Bileşen | Maket | Not |
|---|---|---|
| `.kartli()` / `.kagit(r)` | `.pcard` | 18 iç boşluk, 22 köşe |
| `ListeGrubu { … }` | `.grp` | 20 köşe; satır arası ayraç 62'den başlar (`ayracGirinti:`) |
| `ListeSatiri(simge:renk:baslik:alt:) { sağ }` | `.cell` | ≥58 pt, karo 32 pt; sağ öğe 15 pt gümüş |
| `RenkKaro(simge:renk:)` | `.tile` | beyaz simge, renkli zemin |
| `.buttonStyle(.ana)` / `.anaIkincil` | `.pbtn` | 50 pt tam genişlik kapsül; ikincil = Durdur/İptal |
| `.buttonStyle(.hap)` / `.hapIkincil` | `.btn` | 44 pt satır içi düğme (Aç, Tekrar dene) |
| `FazRozeti(metin:tur:)` | `.phase` | `.duz` Sırada, `.gidiyor`, `.tamam` Bitti, `.uyari` Koptu |
| `DurumNoktasi(renk:)` | `.dot` | 8 pt |
| `UyariBlogu(baslik:alt:araniyor:eylem:)` | `.palert` | "PC yok" + "Tekrar ara"; sayfanın tepesinde |
| `Etiket("…")` | `.sec` | bölüm başlığı |
| `Bos(simge:ad:)` | `.empty` | tek simge + tek kelime |
| Durum şeridi | `.strip` | GozApp'te, kendiliğinden; ekranlar bir şey yapmaz |

Segment: sistem `Picker(.segmented)`. Kaydırıcı (`.cc`, 54 pt, 18 köşe, mavi dolgu + simge + değer) henüz yok:
PC ve Ses ekranı gerekince ekler, `accessibilityAdjustableAction` ile.

## Sözlük (yalnız görünen metin; tür, dosya, uç adları değişmez)
Wake → **Aktarım** · Conch → **Ses** (İngilizce anahtar çakışması: `"Ses"` = Volume; yayın için `"Ses yayını"` kullan) ·
Masaüstü → **PC** · iPhone "Ekran > Ekran" → **Yayın**. "Masaüstü" (DemoVeri, Windows masaüstünü göster) ve
"Uyandır" (Wake-on-LAN) bu kurala girmez.
Kalan eski metinler: Araclar:66 `Text("Conch")`, Ayarlar:99/104/118, WakeEkrani:204 `navigationTitle("Wake")`,
Niyetler:97-98/137/202-203 (Siri ifadesi değişirse AppShortcuts'ı da güncelle), WakePaylas/ShareViewController:22.
Yeni Türkçe anahtarın İngilizcesi `Ortak/en.lproj/Localizable.strings` dosyasına.

## Kabuk (GozApp)
Sekmeler: Göz · Aktarım · PC · Yayın · Kamera (değerler 0, 5, 1, 2, 3 sabit). Maketteki ayrı Bugün sekmesi ve
Kamera'nın Yayın içinde segment olması ekran işi: Yayın ekranı Ekran/Kamera/Ses seçicisini kendi taşır.
