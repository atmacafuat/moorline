"""Flux --headless surucusu: telefon gerekmeyen kismi otomatik sinar.

python basliksiz_dene.py [Flux.exe yolu]   (varsayilan ../cikti/pc/Flux.exe)
Ayarlari degistirir ve sonda merhaba'daki ilk haline geri yazar. Cikis kodu 0 = hepsi gecti.
"""
import json, os, queue, subprocess, sys, tempfile, threading, time

EXE = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "cikti", "pc", "Flux.exe")
hatalar = []


def kontrol(ok, mesaj):
    print(("OK   " if ok else "HATA ") + mesaj, flush=True)
    if not ok:
        hatalar.append(mesaj)


class Flux:
    def __init__(self, *args):
        self.p = subprocess.Popen([EXE, *args], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                  encoding="utf-8", bufsize=1)
        self.q = queue.Queue()
        self.durumlar = []   # (zaman, satir)
        threading.Thread(target=self._oku, daemon=True).start()

    def _oku(self):
        for l in self.p.stdout:
            j = json.loads(l)
            if j.get("tur") == "durum":
                self.durumlar.append((time.monotonic(), j))
            self.q.put(j)
        self.q.put(None)

    def gonder(self, **k):
        self.p.stdin.write(json.dumps(k) + "\n")
        self.p.stdin.flush()

    def bekle(self, kosul, sn=5.0):
        """kosul(satir) dogru olan ilk satir; yoksa None."""
        son = time.monotonic() + sn
        while (kalan := son - time.monotonic()) > 0:
            try:
                j = self.q.get(timeout=kalan)
            except queue.Empty:
                return None
            if j is None:
                return None
            if kosul(j):
                return j
        return None

    def bitti_mi(self, sn):
        try:
            self.p.wait(sn)
            return True
        except subprocess.TimeoutExpired:
            return False

    def oldur(self):
        if self.p.poll() is None:
            self.p.kill()
            self.p.wait(5)


def ps(komut):
    return subprocess.run(["powershell", "-NoProfile", "-Command", komut], capture_output=True, text=True).stdout.strip()


def cocuklar(pid):
    return ps(f"(Get-CimInstance Win32_Process -Filter 'ParentProcessId={pid}').Name")


def ag(pid):
    """surecin actigi TCP/UDP uclari (bos = ag denemesi yok)."""
    return ps(f"@(Get-NetTCPConnection -OwningProcess {pid} -EA 0) + @(Get-NetUDPEndpoint -OwningProcess {pid} -EA 0) | % {{ $_.LocalAddress + ':' + $_.LocalPort }}")


def durum(j):
    return j.get("tur") == "durum"


def ana():
    f = Flux("--headless")
    try:
        m = f.bekle(lambda j: True)
        kontrol(m is not None and m.get("tur") == "merhaba" and m.get("surum") == 1, f"ilk satir merhaba: {m}")
        ilk = (m or {}).get("ayar", {})

        # ikinci ornek (basliksiz + basliksiz)
        f2 = Flux("--headless")
        h = f2.bekle(lambda j: True, 5)
        kontrol(h == {"tur": "hata", "mesaj": "zaten acik"}, f"ikinci basliksiz ornek: {h}")
        kontrol(f2.bitti_mi(3), "ikinci ornek 3 sn icinde cikti")
        f2.oldur()
        # basliksiz acikken pencere kipi
        w = subprocess.Popen([EXE])
        try:
            w.wait(5)
            kontrol(w.returncode == 1, f"basliksiz acikken pencere kipi acilmadi (kod {w.returncode})")
        except subprocess.TimeoutExpired:
            kontrol(False, "basliksiz acikken pencere kipi ACILDI")
            w.kill()
        # basliksiz acikken --ayir canli ekrani bozmamali
        a = subprocess.run([EXE, "--ayir"], timeout=10)
        kontrol(a.returncode == 1, f"basliksiz acikken --ayir dokunmadan cikti (kod {a.returncode})")

        f.gonder(komut="ucur")
        h = f.bekle(lambda j: j.get("tur") == "hata")
        kontrol(h is not None and "bilinmeyen" in h["mesaj"], f"bilinmeyen komut hata satiri: {h}")
        f.p.stdin.write("{bozuk json\n"); f.p.stdin.flush()
        h = f.bekle(lambda j: j.get("tur") == "hata")
        kontrol(h is not None, f"bozuk JSON hata satiri: {h}")
        f.gonder(komut="ayar", code="12")
        h = f.bekle(lambda j: j.get("tur") == "hata")
        kontrol(h is not None, f"gecersiz ayar reddedildi: {h}")
        kontrol(f.p.poll() is None, "hatalardan sonra surec ayakta")

        f.gonder(komut="ayar", res=1, pos=0, rot=0, mbps=40)   # mbps ilk kipte: geri yazma birebir olsun
        o = f.bekle(lambda j: j.get("tur") == "olay" and j.get("ad") == "ayar")
        kontrol(o is not None and o["ayar"]["res"] == 1 and o["ayar"]["pos"] == 0 and o["ayar"]["mbps"] == 40, f"ayar olayi: {o}")
        f.gonder(komut="ayar", mode="wifi", ip="")
        o = f.bekle(lambda j: j.get("tur") == "olay" and j.get("ad") == "ayar")
        kontrol(o is not None and o["ayar"]["mode"] == "wifi", f"ayar olayi (wifi): {o}")
        d = f.bekle(lambda j: durum(j) and j["link"] == "wifi" and j["cozunurluk"] == "1688x780", 3)
        kontrol(d is not None, f"ayar durumda gorunuyor: {d}")

        time.sleep(1.5)
        c, n = cocuklar(f.p.pid), ag(f.p.pid)
        kontrol(c == "", f"baglan oncesi alt surec yok: '{c}'")
        kontrol(n == "", f"baglan oncesi ag ucu yok: '{n}'")

        f.gonder(komut="baglan")
        d = f.bekle(lambda j: durum(j) and "aran" in j["durum"], 4)
        kontrol(d is not None, f"baglan sonrasi wifi durumu: {d}")
        f.gonder(komut="ayar", mode="usb")
        usb = ("iPhone bekleniyor", "Flux iPhone'da açık değil", "usbmuxd yok")   # Link.cs USB dali
        d = f.bekle(lambda j: durum(j) and j["link"] == "usb" and j["durum"].startswith(usb), 8)
        kontrol(d is not None, f"baglan sonrasi usb durumu: {d}")
        kontrol(cocuklar(f.p.pid) == "", "telefonsuz baglanti denemesinde ffmpeg yok")
        f.gonder(komut="kes")
        d = f.bekle(lambda j: durum(j) and j["durum"] == "Kapalı", 3)
        kontrol(d is not None, f"kes: {d}")
        f.gonder(komut="ayir")
        d = f.bekle(lambda j: durum(j) and j["durum"] == "Ayrıldı", 3)
        kontrol(d is not None, f"ayir: {d}")

        araliklar = [b[0] - a[0] for a, b in zip(f.durumlar, f.durumlar[1:])]
        kontrol(len(f.durumlar) > 2 and min(araliklar) > 0.4, f"durum en cok 2/sn ({len(f.durumlar)} satir, en kisa aralik {min(araliklar, default=0):.2f} sn)")

        if ilk:
            f.gonder(komut="ayar", **ilk)
            o = f.bekle(lambda j: j.get("tur") == "olay" and j.get("ad") == "ayar")
            kontrol(o is not None and o["ayar"] == ilk, "ilk ayarlar geri yazildi")
        t = time.monotonic()
        f.gonder(komut="cik")
        kontrol(f.bitti_mi(3), f"cik: {time.monotonic() - t:.2f} sn icinde kapandi (kod {f.p.returncode})")
    finally:
        f.oldur()

    # stdin EOF = duzgun kapanis
    f = Flux("--headless")
    try:
        f.bekle(lambda j: j.get("tur") == "merhaba")
        t = time.monotonic()
        f.p.stdin.close()
        kontrol(f.bitti_mi(3), f"stdin kapaninca {time.monotonic() - t:.2f} sn icinde kapandi (kod {f.p.returncode})")
    finally:
        f.oldur()

    # --ayir: tek atimlik, isaret dosyasini temizler
    iz = os.path.join(tempfile.gettempdir(), "flux.canli")
    open(iz, "w").close()
    a = subprocess.run([EXE, "--ayir"], timeout=15)
    kontrol(a.returncode == 0 and not os.path.exists(iz), f"--ayir kod {a.returncode}, isaret dosyasi silindi: {not os.path.exists(iz)}")

    print("SONUC: gecti" if not hatalar else f"SONUC: {len(hatalar)} hata")
    return 1 if hatalar else 0


if __name__ == "__main__":
    sys.exit(ana())
