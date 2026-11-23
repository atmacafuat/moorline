# Conch — telefon sesini PC'ye aktarma (sözleşme, iki taraf buna uyar)

Moorline'da "Conch" modülü (PC sayfası `pc/helm/ses.*`, alt süreç `pc/ses` → `ses.exe --headless`, stdin/stdout JSON;
Flux/Odak kalıbı). İki yol: Bluetooth ve USB yayın. **Wi-Fi yolu v1'de kapalı** (SECURITY-DECISIONS #7, #13):
PC hiçbir portu dinlemez, iOS uzantısı PC'ye ağdan bağlanmaz.

## Yol 1 — Bluetooth (varsayılan)
- PC, Windows `AudioPlaybackConnection` (Windows.Media.Audio, build 19041+) ile Bluetooth A2DP alıcısı olur. iPhone PC'yi hoparlör olarak görür; tüm ses gelir; telefonda uygulama gerekmez.
- Eşleşmiş cihaz listesi (`AudioPlaybackConnection.GetDeviceSelector()` + DeviceWatcher), seçili cihaz için `TryCreateFromId` → `StartAsync` → `OpenAsync`. Durum: kapalı / bekliyor / bağlı / hata. Kopunca cihaz yeniden görününce kendiliğinden açılır.
- Seviye/sessiz/denge yalnız Conch'un kendi ses oturumuna uygulanır; başka uygulama ya da Windows ana/uç nokta seviyesine dokunulmaz.

## Yol 2 — USB yayın (düşük gecikme; kopya korumalı içerik yok)
iOS: Broadcast Upload Extension (`HelmSes`, görünen adı "Moorline Conch"), `RPSampleBufferType.audioApp` örneklerini alır.
- Biçim: 48000 Hz, 2 kanal, s16le, sıkıştırmasız (~1,5 Mbit/s). Farklı oran/biçim AVAudioConverter ile çevrilir.
- Uzantı `127.0.0.1:5310`'u dinler (Network framework, yalnız geri döngü); PC usbmux ile (Flux'taki `Mux.cs` yolu) aygıtın 5310 portuna bağlanır, 2 sn'de bir dener.
- Bağlantının ilk satırı JSON + `\n`: `{"v":1,"sr":48000,"ch":2,"fmt":"s16le"}`; PC biçimi doğrular, uymazsa kapatır. Başlık 5 sn içinde gelmeli.
- Paket: `[u32 LE uzunluk][u64 LE pts_ns][PCM baytları]`; uzunluk = 8 + PCM bayt sayısı (≤ 65536, 4'ün katı). ~10 ms parçalar (480 kare).
- PC oynatıcı: AudioGraph → AudioFrameInputNode, düşük gecikme kuantumu. Titreşim tamponu hedefi 20/40/80 ms (ayar); sapınca küçük oranlı yeniden örnekleme (saat kayması), boşalırsa sessizlik, taşarsa fazlası atılır.
- Deneme: `SES_USB_DENE_PORT=<port>` verilirse PC usbmux yerine `127.0.0.1:<port>`'a bağlanır (`pc/tests/ses_dene.py`).

## Arka plan gerçekleri (Yol 2)
- Yayın kontrol merkezinden ya da uygulamadaki RPSystemBroadcastPickerView'dan başlar; kırmızı kayıt işareti görünür.
- Uzantının bellek sınırı ~50 MB: tampon küçük, döngüde ayırma yok.
- Kilitte, aramada ya da kopya korumalı içerikte iOS sesi keser; uzantı yayını açık tutar, PC sessizlik çalar.
- PC kopunca uzantı yeniden bağlanmayı bekler; yayını kendisi bitirmez.
