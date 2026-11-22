# Flux protokolü (PC ↔ iPhone) — sözleşme, iki taraf buna uyar

Telefon TCP **5200**'de dinler. PC bağlanır: USB'de usbmux üstünden (TelKam `Mux.Connect`), Wi-Fi'da IP:5200.
Telefon Bonjour ile `_flux._tcp` yayınlar (Wi-Fi'da PC kendisi bulur). Socket'lerde TCP_NODELAY açık.

## Çerçeve
`[u32 uzunluk, big-endian][u8 tür][yük]` — uzunluk = 1 + yük boyu. Tüm sayılar big-endian (f32 dahil, IEEE754).

| Tür | Yön | Yük |
|---|---|---|
| 0x00 AUTH | iki yön | USB: PC→Tel UTF-8 JSON `{"code":"usb"}` (yalnız yerel döngüden kabul, şifresiz). Wi-Fi: el sıkışmanın kanıt çerçeveleri (aşağıda "Şifreleme"). Açık kod (`{"code":"123456"}`) artık kabul edilmez. AUTH öncesi çerçeve en çok 1024 bayt. |
| 0x03 HANDSHAKE | iki yön | Yalnız Wi-Fi. PC→Tel: PC açık anahtarı (65 bayt). Tel→PC: tel açık anahtarı (65) + Ctel (32). |
| 0x01 HELLO | Tel→PC | JSON `{"name":"iPhone","w":2532,"h":1170,"scale":3,"hz":60,"ver":2}` — w,h: telefonun yatay piksel çözünürlüğü (w>h). AUTH kabul edilince gönderilir (Wi-Fi'da ilk şifreli çerçeve). ver 2 = Wi-Fi şifreli. |
| 0x02 CONFIG | PC→Tel | JSON `{"w":1688,"h":780,"codec":"hevc"}` — gelecek videonun boyutu. Telefon görüntüyü ekrana tam oturtur (aspect-fit). |
| 0x10 VIDEO | PC→Tel | `u64 pcZamanUs` + tek erişim birimi (Annex-B HEVC, başlangıç kodlu; anahtar karede VPS/SPS/PPS önde). |
| 0x11 ACK | Tel→PC | `u64 pcZamanUs` — kare çözücüye verilince (ya da çözücü dolu olduğu için atlanınca) geri yollanır. PC gecikme = şimdi − pcZamanUs, uçuştaki kare sayısı buna göre. |
| 0x30 SETTINGS | Tel→PC | JSON, yalnız değişen alanlar: `{"res":0-2,"rate":60,"rot":0|1}` — res: 0 Retina (yerel), 1 Dengeli (2/3), 2 Büyük yazı (1/2); rate: Mbps; rot: 0 yatay, 1 dikey. PC uygular, yeni CONFIG yollar. `{"ayir":1}`: kullanıcı "Ayır"a bastı; telefon ardından bağlantıyı kapatır ve 10 sn yeni bağlantı kabul etmez, PC yeniden bağlanmayı denememeli. |
| 0x31 STATS | PC→Tel | JSON `{"ms":8,"fps":60,"mbps":38}` saniyede bir; telefon kapsülde gösterir. |
| 0x7F PING | iki yön | boş; 2 sn'de bir. 6 sn ses yoksa bağlantı ölü sayılır. |

## Şifreleme (Wi-Fi, ver 2)
USB şifresizdir (usbmux kablosu). Wi-Fi'da TCP bağlanınca:

1. PC→Tel `HANDSHAKE`: `pcPub` — geçici P-256 ECDH anahtarı, x963 (sıkıştırmasız `04||X||Y`, 65 bayt; .NET `ECParameters.Q`, CryptoKit `x963Representation`).
2. Telefon kendi geçici anahtarını üretir. `tr = pcPub || telPub` (130 bayt).
   `z` = ECDH paylaşılan sır (x koordinatı, 32 bayt). `HKDF-SHA256(ikm=z, salt=tr, info="flux v1", 96 bayt)` →
   `kPcTel = [0,32)`, `kTelPc = [32,64)`, `kOnay = [64,96)`. `mk = kOnay || kod` (kod: ekrandaki 6 hane, ASCII).
   `r` = 32 rastgele bayt (gizli). `Ctel = HMAC-SHA256(mk, "tel" || tr || r)`.
   Tel→PC `HANDSHAKE`: `telPub || Ctel`.
3. PC→Tel `AUTH`: `Ppc = HMAC-SHA256(mk, "pc" || tr)` (32).
4. Telefon `Ppc`'yi sabit zamanlı doğrular. Yanlışsa bağlantıyı kapatır, yanlış sayacı artar (5 yanlış → 30 sn kilit; kilitteyken her kanıt reddedilir). Doğruysa kod yenilenir ve Tel→PC `AUTH`: `r` (32, açık).
5. PC `Ctel == HMAC(mk, "tel"||tr||r)` sabit zamanlı kontrol eder; tutmazsa "telefon kimliği doğrulanamadı".
6. Bundan sonra **her çerçeve** (HELLO dahil, iki yön) şifreli.

Neden `r`: telefon kanıtını (`Ctel`) PC'den önce yollar ama `r` gizli olduğundan sahte PC ondan kodu çevrimdışı deneyemez; tek bir çevrimiçi tahmin hakkı olur (kilit sayacına girer). Sahte telefon ise `Ctel`'e kodu bilmeden bağlanmak zorunda olduğundan PC oturumu tamamlanmaz.
Bilinen sınır (PAKE yok): PC'yi kendine bağlatan sahte telefon `Ppc`'den 6 haneyi çevrimdışı çözebilir; o oturum yine reddedilir ama kod, telefonda yenilenene kadar ifşa olmuş sayılmalıdır.

**Şifreli çerçeve:** `[u32 n BE][GCM(tür || yük)][etiket 16]`, `n = 1 + yük + 16`, AAD = 4 uzunluk baytı. Tür de şifreli.
AES-256-GCM; PC→Tel `kPcTel`, Tel→PC `kTelPc`. Nonce (12) = `yön u32 BE` (1: PC→Tel, 2: Tel→PC) `|| sayaç u64 BE`; her yönde 0'dan başlar, her çerçevede +1, gönderilmez (TCP sıralı). Doğrulanmayan çerçeve → bağlantı kapanır.

**Eski sürüm:** ver 1 telefon HANDSHAKE'i reddedip kapatır → PC "telefondaki Flux eski (şifreleme yok), güncelleyin". ver 1 PC'nin açık AUTH'u Wi-Fi'da reddedilir.

CONFIG ayrıca şu anki ayarları taşır: `{"w","h","codec","res","rate","rot","link":"usb"|"wifi"}`. Telefonun kapsülü bunları gösterir; PC panelinde değişen ayar da CONFIG ile telefona yansır.

## Yön (dikey)
- rot=1'de PC sanal ekranı dikey moda alır (genişlik<yükseklik; ör. 1170x2532) ve videoyu o boyutta kodlar.
- Telefon uygulaması her zaman yatay açılır (Info.plist yalnız yatay). Dikeyde video ve arayüz 90° döndürülmüş çizilir; kullanıcı telefonu dik tutar.

## Konum
- PC paneli sanal ekranı birincil ekranın soluna / üstüne / sağına yerleştirir (ChangeDisplaySettingsEx DM_POSITION). Telefona bildirilmez.

## Dokunma (telefon)
- Telefon fareyi yönetmez; PC'ye dokunma olayı gitmez. Videoya dokunmak yalnız kapsülü gizler/gösterir; panel kapsüle dokununca açılır.

## Gecikme kuralları (PC)
- Uçuşta (ACK'i gelmemiş) 3'ten fazla kare varsa yeni kare gönderilmez, atlanır; kodlayıcı intra-refresh kullandığı için görüntü kendini toparlar.
