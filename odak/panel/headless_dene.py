"""Odak --headless surucu betigi (yalniz stdlib).

python headless_dene.py [--exe Odak.exe] [--dosya test.h264]

Telefon olmadan: merhaba, baglan oncesi alt surec yok, komutlar -> settings.json / presets.json, onizleme uclari,
ikinci ornek, cik / stdin EOF suresi, zorla oldurmede alt surec kalmamasi.
--dosya: ODAK_H264 ile telefon yerine dosya oynatilir (ffmpeg + kare + onizleme karesi de sinanir).
Kullanicinin settings.json / presets.json dosyalari once yedeklenir, sonda bayt bayt geri yazilir.
"""
import argparse, json, os, queue, socket, subprocess, sys, threading, time, urllib.error, urllib.request

KOK = os.path.dirname(os.path.abspath(__file__))
AYAR_DIR = os.path.join(os.environ["APPDATA"], "Odak")
AYAR, SETLER = os.path.join(AYAR_DIR, "settings.json"), os.path.join(AYAR_DIR, "presets.json")
sonuc = []


def kontrol(ad, ok, ek=""):
    sonuc.append((ad, ok))
    print(("GECTI " if ok else "KALDI ") + ad + (f"  ({ek})" if ek else ""), flush=True)


def pids(ad):
    out = subprocess.run(["tasklist", "/FI", f"IMAGENAME eq {ad}", "/FO", "CSV", "/NH"], capture_output=True, text=True).stdout
    return {int(l.split('","')[1]) for l in out.splitlines() if l.startswith('"')}


def cocuklar(pid):
    out = subprocess.run(["powershell", "-NoProfile", "-Command",
                          f"Get-CimInstance Win32_Process -Filter 'ParentProcessId={pid}' | % {{ \"$($_.ProcessId) $($_.Name)\" }}"],
                         capture_output=True, text=True).stdout
    return {int(a): b for a, b in (l.split(" ", 1) for l in out.strip().splitlines())}


def yasiyor(pid):
    return str(pid) in subprocess.run(["tasklist", "/FI", f"PID eq {pid}", "/FO", "CSV", "/NH"], capture_output=True, text=True).stdout


def baglantilar(pid):
    out = subprocess.run(["netstat", "-ano", "-p", "tcp"], capture_output=True, text=True).stdout
    return [l.split() for l in out.splitlines() if l.strip().endswith(" " + str(pid))]


class Odak:
    def __init__(self, exe, env=None):
        self.p = subprocess.Popen([exe, "--headless"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=env)
        self.q, self.hatali, self.goruldu = queue.Queue(), [], []
        threading.Thread(target=self._oku, daemon=True).start()

    def _oku(self):
        for b in self.p.stdout:
            try:
                self.q.put(json.loads(b.decode("utf-8")))
            except Exception:
                self.hatali.append(b)
        self.q.put(None)

    def yolla(self, **k):
        self.p.stdin.write((json.dumps(k, ensure_ascii=False) + "\n").encode("utf-8"))
        self.p.stdin.flush()

    def bekle(self, kosul, sn=5.0):
        """kosula uyan ilk satir (aradaki satirlar self.goruldu'ye)."""
        son = time.time() + sn
        while time.time() < son:
            try:
                m = self.q.get(timeout=max(0.01, son - time.time()))
            except queue.Empty:
                break
            if m is None:
                return None
            self.goruldu.append(m)
            if kosul(m):
                return m
        return None

    def bosalt(self):
        """birikmis satirlari okur (goruldu'ye ekler)."""
        while True:
            try:
                m = self.q.get_nowait()
            except queue.Empty:
                return
            if m is not None:
                self.goruldu.append(m)

    def kapanis(self, sn=3.0):
        t = time.time()
        try:
            self.p.wait(sn)
        except subprocess.TimeoutExpired:
            self.p.kill()
            return None
        return time.time() - t


def ayar():
    with open(AYAR, encoding="utf-8") as f:
        return json.load(f)


def http(url):
    try:
        with urllib.request.urlopen(url, timeout=3) as r:
            return r.status, r.headers.get("Content-Type"), r
    except urllib.error.HTTPError as e:
        return e.code, e.headers.get("Content-Type"), None


def kare_say(url, sn):
    """sn saniye boyunca gelen JPEG parca sayisi (ham soket)."""
    host, rest = url[len("http://"):].split("/", 1)
    h, port = host.split(":")
    s = socket.create_connection((h, int(port)), timeout=sn + 2)
    s.sendall(f"GET /{rest} HTTP/1.1\r\nHost: {host}\r\n\r\n".encode())
    s.settimeout(0.2)
    veri, son = b"", time.time() + sn
    while time.time() < son:
        try:
            b = s.recv(65536)
            if not b:
                break
            veri += b
        except socket.timeout:
            pass
    s.close()
    return veri.count(b"Content-Type: image/jpeg"), veri.count(b"\xff\xd8\xff"), veri[:200]


def calistir(exe, dosya):
    os.makedirs(AYAR_DIR, exist_ok=True)
    print("ayar dosyasi:", AYAR)
    on_host, on_ff = pids("telkam-host.exe"), pids("ffmpeg.exe")
    if on_host:
        print("not: Odak'tan once calisan telkam-host var:", on_host)

    env = dict(os.environ)
    if dosya:
        env["ODAK_H264"] = os.path.abspath(dosya)
    od = Odak(exe, env)
    m = od.bekle(lambda m: True)
    kontrol("merhaba ilk satir, surum 1", bool(m) and m.get("tur") == "merhaba" and m.get("surum") == 1, json.dumps(m, ensure_ascii=False)[:160])
    url = (m or {}).get("onizleme", "")
    d = od.bekle(lambda m: m.get("tur") == "durum", 2)
    kontrol("ilk durum: kapali, bagli degil", bool(d) and d.get("bagli") is False, json.dumps(d, ensure_ascii=False))

    # baglan oncesi: alt surec ve ag denemesi yok
    time.sleep(1.5)
    ch = cocuklar(od.p.pid)
    ag = []
    for _ in range(3):
        ag += [b for b in baglantilar(od.p.pid) if b[3] != "LISTENING"]
        time.sleep(0.3)
    kontrol("baglan oncesi alt surec yok", not ch, str(ch))
    kontrol("baglan oncesi telkam-host yok (yeni)", not (pids("telkam-host.exe") - on_host))
    kontrol("baglan oncesi ag baglantisi yok (yalniz dinleyen onizleme portu)", not ag, str(ag))

    # ikinci ornek
    t = time.time()
    r = subprocess.run([exe, "--headless"], stdin=subprocess.DEVNULL, capture_output=True, timeout=10)
    satir = r.stdout.decode("utf-8").strip()
    kontrol("ikinci ornek hemen cikiyor, 'zaten acik'", json.loads(satir or "{}") == {"tur": "hata", "mesaj": "zaten acik"} and time.time() - t < 3, f"{satir} kod={r.returncode} {time.time()-t:.2f}s")

    # bilinmeyen komut / bozuk json: hata satiri, surec ayakta
    od.yolla(komut="uc")
    h = od.bekle(lambda m: m.get("tur") == "hata")
    od.p.stdin.write(b"{bozuk\n"); od.p.stdin.flush()
    h2 = od.bekle(lambda m: m.get("tur") == "hata")
    kontrol("bilinmeyen komut ve bozuk json -> hata, surec ayakta", bool(h and h2) and od.p.poll() is None, f"{h} {h2}")

    # baglanti
    od.yolla(komut="baglanti", mode="wifi")
    kontrol("wifi v1'de kapali -> hata", (od.bekle(lambda m: m.get("tur") == "hata") or {}).get("mesaj") == "wifi disabled")
    od.yolla(komut="baglanti", mode="usb", ip="10.9.8.7", code="123 456")
    a = od.bekle(lambda m: m.get("tur") == "olay" and m.get("ad") == "ayar")
    s = ayar()
    kontrol("baglanti -> settings.json Mode/Ip/Code", (s["Mode"], s["Ip"], s["Code"]) == ("usb", "10.9.8.7", "123 456") and bool(a), f"{s['Mode']} {s['Ip']} {s['Code']}")
    od.yolla(komut="baglanti", mode="bluetooth")
    kontrol("baglanti gecersiz mode -> hata", bool(od.bekle(lambda m: m.get("tur") == "hata")))
    od.yolla(komut="baglanti", mode="usb")
    od.bekle(lambda m: m.get("ad") == "ayar")
    kontrol("baglanti usb", ayar()["Mode"] == "usb")

    # goruntu
    od.yolla(komut="goruntu", netlik=40, kontrast=-20, parlaklik=10, doygunluk=150, sicaklik=-5, lut="")
    od.bekle(lambda m: m.get("ad") == "ayar")
    s = ayar()
    kontrol("goruntu -> settings.json (doygunluk 100'e kirpildi)", (s["Sharp"], s["Contrast"], s["Bright"], s["Sat"], s["Warm"], s["Lut"]) == (40, -20, 10, 100, -5, ""),
            f"{s['Sharp']} {s['Contrast']} {s['Bright']} {s['Sat']} {s['Warm']} '{s['Lut']}'")
    od.yolla(komut="goruntu", lut=r"C:\yok\yok.cube")
    kontrol("goruntu olmayan lut -> hata", bool(od.bekle(lambda m: m.get("tur") == "hata")))

    # ayna
    od.yolla(komut="ayna", acik=True)
    od.bekle(lambda m: m.get("ad") == "ayar")
    kontrol("ayna -> settings.json Mirror", ayar()["Mirror"] is True)

    # setler (telefonsuz: telefon durumu gerektirmeyen kisim; set onceden diske yazilir)
    od.yolla(komut="set_kaydet", ad="x")
    kontrol("set_kaydet telefon durumu yokken -> hata", bool(od.bekle(lambda m: m.get("tur") == "hata")))
    with open(SETLER, "w", encoding="utf-8") as f:
        json.dump({"deneme": {"format": {"w": 1920, "h": 1080, "fps": 30}, "mirror": False,
                              "img": {"sharp": 7, "contrast": 8, "bright": 9, "sat": 10, "warm": 11, "lut": "", "lut_strength": 55}}}, f)
    od.yolla(komut="set_listele")
    l = od.bekle(lambda m: m.get("ad") == "setler")
    kontrol("set_listele", bool(l) and l["veri"] == ["deneme"], str(l))
    od.yolla(komut="set_yukle", ad="deneme")
    a = od.bekle(lambda m: m.get("ad") == "ayar" or m.get("tur") == "hata", 4)
    s = ayar()
    kontrol("set_yukle -> settings.json goruntu/ayna/set", bool(a) and a.get("tur") == "olay" and (s["Sharp"], s["Sat"], s["LutStrength"], s["Mirror"], s["Preset"]) == (7, 10, 55, False, "deneme"),
            f"{s['Sharp']} {s['Sat']} {s['LutStrength']} {s['Mirror']} {s['Preset']}")
    od.yolla(komut="set_yukle", ad="yok")
    kontrol("set_yukle olmayan -> hata", bool(od.bekle(lambda m: m.get("tur") == "hata", 3)))
    od.yolla(komut="set_sil", ad="deneme")
    l = od.bekle(lambda m: m.get("ad") == "setler")
    with open(SETLER, encoding="utf-8") as f:
        kalan = json.load(f)
    kontrol("set_sil -> presets.json", bool(l) and l["veri"] == [] and kalan == {}, str(kalan))
    od.yolla(komut="set", key="ev", value=1.0)
    kontrol("set baglan oncesi -> hata", bool(od.bekle(lambda m: m.get("tur") == "hata")))

    # onizleme uclari
    kok = url.rsplit("/", 1)[0]
    kontrol("onizleme adresi 127.0.0.1 ve 32 haneli jeton", url.startswith("http://127.0.0.1:") and len(url.rsplit("/", 1)[1]) == 32, url)
    kontrol("jetonsuz -> 404", http(kok + "/")[0] == 404)
    kontrol("yanlis jeton -> 404", http(kok + "/" + "0" * 32)[0] == 404)
    st, ct, resp = http(url)
    if resp: resp.close()
    kontrol("dogru jeton -> 200 multipart/x-mixed-replace", st == 200 and (ct or "").startswith("multipart/x-mixed-replace"), f"{st} {ct}")
    n, _, _ = kare_say(url, 1.5)
    kontrol("onizleme kapali, baglan oncesi: kare yok", n == 0)

    # baglan
    od.goruldu = []
    od.yolla(komut="baglan")
    d = od.bekle(lambda m: m.get("tur") == "durum" and m.get("durum") != "kapali", 4)
    kontrol("baglan sonrasi durum akiyor", bool(d), json.dumps(d, ensure_ascii=False))
    time.sleep(1.0)
    host_yeni = pids("telkam-host.exe") - on_host
    ch = cocuklar(od.p.pid)
    kontrol("baglan sonrasi telkam-host basladi" + (" (yabanci host vardi, dokunulmadi)" if on_host else ""), bool(host_yeni) or bool(on_host), str(ch))
    if dosya:
        d = od.bekle(lambda m: m.get("tur") == "durum" and m.get("bagli") and m.get("fps", 0) > 0, 8)
        kontrol("dosya oynatma: bagli ve fps > 0", bool(d), json.dumps(d, ensure_ascii=False))
        ch = cocuklar(od.p.pid)
        kontrol("ffmpeg alt sureci var", "ffmpeg.exe" in ch.values(), str(ch))
        n, _, _ = kare_say(url, 3)
        kontrol("onizleme kapali + istemci var: kare yok", n == 0)
        od.yolla(komut="onizleme", acik=True)
        n, soi, bas = kare_say(url, 4)
        kontrol("onizleme acik + istemci: JPEG kare geliyor", n > 0 and soi > 0, f"{n} kare")
        od.yolla(komut="onizleme", acik=False)
        time.sleep(0.3)
        n, _, _ = kare_say(url, 3)
        kontrol("onizleme yeniden kapali: kare yok", n == 0)
    # durum hizi (birikmis satirlar once bosaltilir)
    od.bosalt()
    od.goruldu = []
    od.bekle(lambda m: False, 4)
    dn = sum(1 for m in od.goruldu if m.get("tur") == "durum")
    kontrol("durum en cok 2/sn", dn <= 9, f"4 sn'de {dn} durum")

    # kes: alt surecler kapanir
    od.yolla(komut="kes")
    time.sleep(1.5)
    ch = cocuklar(od.p.pid)
    kontrol("kes -> alt surec yok", not ch, str(ch))

    # cik
    od.yolla(komut="baglan"); time.sleep(1.0)
    alt = cocuklar(od.p.pid)
    od.yolla(komut="cik")
    sure = od.kapanis(3)
    time.sleep(0.5)
    kontrol("cik <= 3 sn, alt surec kalmadi", sure is not None and not [p for p in alt if yasiyor(p)], f"{sure}s, {alt}")
    kontrol("tum stdout satirlari gecerli JSON", not od.hatali, str(od.hatali[:3]))

    # stdin EOF
    od = Odak(exe, env)
    od.bekle(lambda m: m.get("tur") == "merhaba")
    od.yolla(komut="baglan"); time.sleep(1.0)
    alt = cocuklar(od.p.pid)
    od.p.stdin.close()
    sure = od.kapanis(3)
    time.sleep(0.5)
    kontrol("stdin EOF <= 3 sn, alt surec kalmadi", sure is not None and not [p for p in alt if yasiyor(p)], f"{sure}s, {alt}")

    # zorla oldurme: Job Object alt surecleri de kapatir
    od = Odak(exe, env)
    od.bekle(lambda m: m.get("tur") == "merhaba")
    od.yolla(komut="baglan")
    if dosya:
        od.bekle(lambda m: m.get("tur") == "durum" and m.get("bagli"), 6)
    time.sleep(1.0)
    alt = cocuklar(od.p.pid)
    subprocess.run(["taskkill", "/F", "/PID", str(od.p.pid)], capture_output=True)
    time.sleep(1.5)
    kalan = [p for p in alt if yasiyor(p)]
    kontrol("zorla oldurulunce alt surec kalmadi (Job Object)", bool(alt) and not kalan, f"oncesi {alt}, kalan {kalan}")
    kontrol("sonda yeni telkam-host/ffmpeg yok", not (pids("telkam-host.exe") - on_host) and not (pids("ffmpeg.exe") - on_ff))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe", default=os.path.join(KOK, "bin", "Release", "net10.0-windows", "Odak.exe"))
    ap.add_argument("--dosya", help="ODAK_H264: telefon yerine oynatilacak Annex-B H.264 dosyasi")
    a = ap.parse_args()
    yedek = {}
    for f in (AYAR, SETLER):
        yedek[f] = open(f, "rb").read() if os.path.exists(f) else None
    try:
        calistir(a.exe, a.dosya)
    finally:
        for f, b in yedek.items():
            if b is None:
                if os.path.exists(f): os.remove(f)
            else:
                with open(f, "wb") as h: h.write(b)
        print("ayar dosyalari geri yazildi")
    kalan = [ad for ad, ok in sonuc if not ok]
    print(f"\n{len(sonuc) - len(kalan)}/{len(sonuc)} gecti" + (": KALAN " + ", ".join(kalan) if kalan else ""))
    sys.exit(1 if kalan else 0)


if __name__ == "__main__":
    main()
