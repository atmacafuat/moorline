# Moorline Rust telefon sunucusu güvenlik raporu

> **Not (2026-12):** Python PC arka ucu (`pc/goz.py`, `pc/guven.py`, `pc/helm.py`, `pc/surec.py`, `pc/helm/*.py`)
> silindi; yerini Moorline.exe (`masaustu/`, Rust/Tauri) aldı. Aşağıdaki `goz.py`/`guven.py` satır atıfları incelenen
> commit'e aittir; güncel karşılıkları `masaustu/src/sunucu.rs`, `goz.rs`, `goz_is.rs`, `wake.rs`.

**Sonuç: 1 yüksek, 3 orta önem bulgu.** İnceleme kaynak üzerinden yapıldı; canlı saldırı, derleme veya test çalıştırılmadı. Salt okunur sandbox nedeniyle rapor dosyaya yazılamadı. Hiçbir dosya değiştirilmedi, commit atılmadı.

İncelenen HEAD: `75446a4`; önceki commitler `e6685d1`, `fbfe45c`. Grafik kapsam sorguları izin politikasıyla engellendi; doğrudan kaynak okundu. `SECURITY-DECISIONS.md`, taslak tasarım belgesindeki çelişkilerin üzerinde tutuldu.

## Güvenlik kararları ve karşılıkları

1. **Tek sabitlenmiş HTTPS ucu; Kumanda yalnız kimlikli loopback:** Rust TLS dinleyicisi ve Kumanda vekili mevcut (`sunucu.rs:687`, `493`). Kumanda çekirdeği `127.0.0.1` dinliyor (`kumanda/pc/src/cekirdek.rs:36`).
2. **Kalıcı, öz imzalı EC P-256; tüm DER SHA-256; HTTP fallback yok:** Karşılığı mevcut (`sunucu.rs:153–205`, `690–695`). `cryptography` yerine Rust üretimi kullanılmış; güvenlik algoritması korunmuş. iOS DER sabitlemesiyle uyumlu (`Guven.swift:150–162`).
3. **PC’den açılan QR; tek kullanım, 120 saniye, sınırlı yanlış, PC onayı; bağımsız anahtarlar:** Mevcut (`sunucu.rs:314–379`). Beş yanlışta kapanıyor; yeni cihaz onaysız.
4. **Cihaz iptali jeton ve Kumanda anahtarını geçersiz kılar, oturumları kapatır:** Kayıt silme ve soket kapatma mevcut (`sunucu.rs:446–450`); kalıcılık hatası aşağıdaki B2.
5. **Eski TOFU ve uzak Kumanda eşleşmesi kaldırılır:** Bearer doğrulaması var; `X-Cihaz` kimlik sağlamıyor. Eski Göz kaydı siliniyor (`sunucu.rs:109–112`); eski Kumanda kaydı çekirdekte siliniyor (`cekirdek.rs:113`).
6. **Kumanda varsayılan ret:** Yeni cihazda `izinler: []`; listeleme ve çalıştırma sunucuda filtreleniyor (`sunucu.rs:370`, `875–906`).
7. **Flux/Odak Wi-Fi kapalı, USB:** Bu sunucu modülünün dışında; uçtan uca doğrulanmadı.
8. **Yerel uçta jeton ve beklenen Host; Origin’siz bypass yok:** Mevcut (`sunucu.rs:785–800`). Ayrı Origin reddi yok; Origin’in yokluğu jeton kontrolünü atlatmıyor.
9. **Zaman aşımı, bağlantı ve yükleme sınırları:** Kısmen mevcut; B3/B4’e bakınız. Dinleyici başına 64 bağlantı; Kumanda 8 KiB. Python’da `/oge` 500 MiB ve büyük yüklemeler için ortak dört slot korunmuş (`goz.py:2356–2364`, `2487–2494`).
10. **Odak paylaşımlı bellek kullanıcı ACL’si:** Rust telefon sunucusunun dışında; doğrulanmadı.
11. **CSP ve eklenen metinlerin kaçışlanması:** Protokol yanıtına CSP ekleniyor (`main.rs:190–194`). Arayüz/XSS denetimi kapsam dışında.
12. **Firewall yalnız Private + LocalSubnet:** Yardımcı betik bu kuralları içeriyor (`pc/tools/guvenlik_duvari.ps1:9–10`). Çalışan makinedeki etkin kurallar doğrulanmadı.
13. **Conch Wi-Fi kapalı:** İstek gereği kapsam dışında; doğrulanmadı.

## Bulgular

### B1 — Yüksek: Kimliksiz başlık tüm release sürecini çökertebilir

**Kaynak:** `masaustu/src/sunucu.rs:559,811`; `masaustu/Cargo.toml:42`.

Başlık baytları Latin-1 karakterlerine dönüştürülüyor; ardından `auth[..7]` UTF-8 bayt sınırından denetimsiz dilimleniyor. Örneğin `Authorization` değerindeki altı ASCII karakterini izleyen ham `0xE9`, dönüştürülen metinde 7. baytı karakter ortasına getirir. Uzunluk kontrolü geçer, dilimleme panikler.

**Senaryo:** LAN saldırganı, eşleşmeden TLS bağlantısı açıp bu başlıkla `/durum` isteği gönderir. `panic = "abort"` release yapılandırmasında tüm Moorline süreci sonlanır. Python’un karakter dilimlemesinde bu çökme yolu yoktur.

**Düzeltme:** Başlık önekini güvenli bayt dilimi veya `get(..7)` ile doğrulayın; geçersiz başlığı reddedin.

### B2 — Orta: İptal ve izin kaldırma, kayıt yazılamadığı halde başarılı bildiriliyor

**Kaynak:** `masaustu/src/sunucu.rs:230–237,407–418,446–454`; `masaustu/src/main.rs:132–138`.

`yaz()` dosya yazma/yeniden adlandırma hatalarını yutuyor. `degistir()` yine `true` döndürüyor; iptal sonrası mevcut kayıt diskte kalabiliyor.

**Senaryo:** Disk doluyken veya kayıt dosyasının değiştirilmesi engellenmişken kullanıcı cihazı kaldırır. Açık soketler kapansa da eski jeton ve anahtar diskte kaldığından cihaz yeniden bağlanabilir. İzin kaldırma da aynı şekilde etkisiz kalabilir. Python `_yaz()` hatayı yukarı taşıyordu (`pc/guven.py:140–144`).

**Düzeltme:** Yazmayı `Result` ile taşıyın; kalıcı kayıt başarısızsa başarı bildirmeyin. İptali bellekte de hemen uygulayın.

### B3 — Orta: Vekil, kimliksiz büyük gövdeyi erken ret yanıtından önce okumayı sürdürüyor

**Kaynak:** `masaustu/src/sunucu.rs:838–843,925,938–942`; `pc/goz.py:2281–2286,2307–2316`.

Kumanda dışındaki kimliksiz istekler Python’a aktarılıyor. Rust, Python’un yanıtını okumadan önce bildirilen `Content-Length` kadar gövdeyi kopyalamaya çalışıyor. Python büyük kimliksiz gövdeyi tüketmeden 401 verebilse de Rust bu yanıtı henüz okumuyor.

**Senaryo:** Saldırgan büyük uzunluk bildiren kimliksiz `/oge` isteklerinde gövdeyi yavaş gönderir. Rust erken 401’e rağmen istemciden okumada bekleyebilir; 64 bağlantı telefon erişimini tüketir. Önceki doğrudan Python yolu büyük reddedilen gövdeyi okumuyordu.

**Düzeltme:** Kimliksiz/onaysız istekleri Rust’ta gövde aktarımından önce reddedin. Aktarımda erken arka uç yanıtını izleyin ve uç bazlı boyut sınırlarını uygulayın.

### B4 — Orta: TLS el sıkışmasındaki 10 saniye toplam süre sınırı değil

**Kaynak:** `masaustu/src/sunucu.rs:757–767`; sözleşme `docs/PROTOCOL-V2.md §10`.

Kod soket okuma/yazma zaman aşımı koyuyor; el sıkışma döngüsünde toplam geçen süre kontrolü yok. Her okuma süresi içinde ilerleme sağlayan istemci el sıkışmayı 10 saniyenin ötesine uzatabilir.

**Senaryo:** Kimliksiz saldırgan TLS verisini küçük parçalarla göndererek 64 el sıkışma slotunu tutar ve meşru telefon bağlantılarını engeller.

**Düzeltme:** `Instant` ile mutlak 10 saniyelik son süre uygulayın; her I/O için kalan süreyi kullanın.

## Diğer kontroller ve doğrulanmayanlar

- **Sabit zamanlı karşılaştırma:** `sunucu.rs:62–63` erken çıkışsız XOR topluyor; ancak derlenmiş kodun sabit zamanlı olduğu **doğrulanmadı**. Python `hmac.compare_digest` kullanıyor. HMAC için `ring::hmac::verify`, diğer sırlar için denetlenmiş sabit zamanlı karşılaştırma tercih edilmeli. Ölçülmüş zamanlama saldırısı bulgusu değildir.
- **Sırların saklanması:** Bearer’ın yalnız SHA-256’sı kaydediliyor; Kumanda anahtarı HMAC için ayrı tutuluyor (`sunucu.rs:363–370,387–389`). HMAC yöntem/yol/zaman/nonce/ham gövdeyi kapsıyor; ±30 saniye ve kilitli tekrar önbelleği mevcut (`470–488`).
- **Rust→Python güven sınırı:** İç sunucu rastgele 256 bit jetonla yalnız `127.0.0.1` üzerinde açılıyor (`goz.py:2665–2667`). Rust dışarıdan gelen bütün `X-Ic-*` başlıklarını kaldırıp kendisininkileri ekliyor (`sunucu.rs:927–934`); Python jetonu kontrol ediyor (`goz.py:2227–2232`). İncelenen normal akışta kimlik sahtelenmesi bulunmadı.
- **Deneme kapıları:** `/deneme/kopru`, doğru yerel jeton/Host ve `a.deneme` gerektiriyor (`sunucu.rs:791`). `goz.deneme_sir_bitir`, `kabuk::deneme()` ile korunuyor (`main.rs:140`). Gerçek kipte Python’a düşen isim için karşılık bulunmadı. Paketli dağıtımın ortam değişkenleri **doğrulanmadı**.
- **Dosya izinleri:** ACL yalnız klasör ilk oluşturulduğunda uygulanıyor; `icacls` sonucu yok sayılıyor (`sunucu.rs:94–107`). Önceden geniş izinli klasör veya ACL kurulum hatası halinde başka kullanıcıların sır okuyabilmesi koşullu risktir. **Mevcut ACL’nin geniş olduğu doğrulanmadı.** Mevcut klasörü de denetleyip başarısız ACL kurulumunda sır üretimini durdurun.
- **Yol gezinme:** `moorline://` ilham yolu `..`, ters bölü, `%`, `:` ve boş bileşenleri reddediyor (`main.rs:183–186`); telefon kare yolu dar regex kullanıyor (`goz.py:2437–2438`). Doğrudan kaçış bulunmadı. Windows junction/reparse ve özel yol normalleştirmeleri **doğrulanmadı**.
- **İptal sırasında yarışlar:** Soket kapatma mevcut; doğrulama–oturum kaydı arasındaki yarış ve Python’a aktarılmış işlemin anında durması **doğrulanmadı**. “Bütün devam eden işlemler hemen durur” kabulü verilmedi.

**Doğrulama sınırı:** Bulgular kaynak akışına dayanır; çalışan release ikilisinde yeniden üretim yapılmadı. Öncelik B1, ardından B2 ve kimliksiz kaynak tüketimi yollarıdır.

