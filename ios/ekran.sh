#!/bin/bash
# Görsel kapı: simülatörde sahte veriyle (-demo, ağ yok) ana ekranların görüntüsü. Koyu + açık + büyük yazı.
set -u
BID="${MOORLINE_BUNDLE_PREFIX:-com.example.moorline}.goz"
APP=simbuild/Build/Products/Debug-iphonesimulator/Goz.app
UDID=$(xcrun simctl list devices available -j | python3 -c '
import json, sys
d = json.load(sys.stdin)["devices"]
c = [x for k, v in d.items() if "iOS" in k for x in v if x["name"].startswith("iPhone")]
p = [x for x in c if x["name"].endswith(" Pro")] or c
print(p[-1]["udid"]); print(p[-1]["name"], file=sys.stderr)')
xcrun simctl boot "$UDID" || true
xcrun simctl bootstatus "$UDID" -b
xcrun simctl install "$UDID" "$APP"
xcrun simctl status_bar "$UDID" override --time 9:41 --batteryState charged --batteryLevel 100 --wifiBars 3 --cellularBars 4 || true
mkdir -p ekran

cek() { # dosya ekran durum [ek argümanlar]
  xcrun simctl terminate "$UDID" $BID 2>/dev/null || true
  xcrun simctl launch "$UDID" $BID -demo -ekran "$2" -durum "$3" -AppleLanguages "(tr)" -AppleLocale tr_TR "${@:4}" >/dev/null
  sleep 5
  xcrun simctl io "$UDID" screenshot "ekran/$1.png" >/dev/null 2>&1 && echo "ok $1"
}

# Yalnız Wake (bash ekran.sh wake): kısa tur, kota az.
if [ "${1:-}" = wake ]; then
  for tema in dark light; do
    xcrun simctl ui "$UDID" appearance "$tema"
    cek "wake-$tema" wake normal
    cek "wake-liste-$tema" wake normal -kaydir 1
    cek "wake-bos-$tema" wake bos
    cek "wake-pcyok-$tema" wake pcyok
    cek "bugun-$tema" bugun normal
    cek "arasonuc-$tema" ara normal -ara kurgu
  done
  xcrun simctl ui "$UDID" content_size extra-extra-extra-large
  cek "buyuk-wake" wake normal
  cek "buyuk-wake-liste" wake normal -kaydir 1
  xcrun simctl ui "$UDID" content_size large
  exit 0
fi

for tema in dark light; do
  xcrun simctl ui "$UDID" appearance "$tema"
  for e in bugun incelemeler detay profil pc ekran kamerasekme ayarlar depolama tani kesif; do cek "$e-$tema" "$e" normal; done
  cek "bos-$tema" bugun bos
  cek "bosinc-$tema" incelemeler bos
  cek "pcyok-$tema" bugun pcyok
  cek "pcyok-pc-$tema" pc pcyok
  cek "pcyok-ekran-$tema" ekran pcyok
  cek "pcyok-kamerasekme-$tema" kamerasekme pcyok
  cek "pcyok-ayarlar-$tema" ayarlar pcyok
  cek "ara-$tema" ara normal
  cek "arasonuc-$tema" ara normal -ara kurgu
done
# Ekran / Kamera sekmesinden açılan kapak: açık, sonra kendiliğinden kapanmış (-kapat: 2 sn sonra kapanır, dikeye döner).
for k in ikinciekran kamera; do
  cek "$k" "$k" normal
  cek "$k-kapandi" "$k" normal -kapat 1
done
# Kamera durumları (-kamera: ağ ve kamera açılmaz, durum elle kurulur; -yon yatay: yatay pencere).
for d in bekleme wifi bagli kadraj yayin yayin-sade isi karart izin hata; do cek "kamera-$d" kamera normal -kamera "$d"; done
for d in bekleme wifi yayin; do cek "kamera-$d-yatay" kamera normal -kamera "$d" -yon yatay; done
xcrun simctl ui "$UDID" appearance light
xcrun simctl ui "$UDID" content_size extra-extra-extra-large
for e in bugun incelemeler detay profil pc ekran kamerasekme ayarlar; do cek "buyuk-$e" "$e" normal; done
xcrun simctl ui "$UDID" content_size large
