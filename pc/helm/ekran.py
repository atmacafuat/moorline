"""İkinci ekran (Flux) sayfası arka ucu (B3): window.pywebview.api.ekran.<metot>().

Flux.exe --headless alt süreci yalnız sayfada "Aç" ile başlar (helm.alt_surec, kendi Job Object'i: Helm ölünce ölür).
stdout'u ayrı iş parçacığı sürekli boşaltır, son durum bellekte; JS yalnız görünürken `durum()` sorar.
Sözleşme (Flux A1): giriş {"komut":"baglan|kes|ayir|ayar|cik"}, çıkış satırları tur=merhaba|durum|olay|hata.
Kapalıyken ayarlar %APPDATA%\\Flux\\settings.json'dan okunur, değişiklik bekletilir ve "Aç"ta ilk komutla gider.
Flux canlıyken %TEMP%\\flux.canli durur; Helm açılışta onu görürse tek atımlık `Flux.exe --ayir` çalışır.
Deneme kipi (goz.DENEME): `deneme(ad)` ekran görüntüsü için sahte durum besler; gerçek kipte kapalıdır.
"""
import json, os, shutil, subprocess, threading, time
from pathlib import Path

import helm

FLUX = Path(os.environ.get("FLUX_EXE")  # FLUX_EXE ezer; yoksa depodaki derleme çıktısı
            or Path(__file__).resolve().parents[2] / "flux" / "pc" / "bin" / "Release" / "net10.0-windows" / "Flux.exe")
FFMPEG_YEDEK = Path(os.environ.get("LOCALAPPDATA", "")) / r"Microsoft\WinGet\Packages\Gyan.FFmpeg_Microsoft.Winget.Source_8wekyb3d8bbwe\ffmpeg-9.0-full_build\bin\ffmpeg.exe"  # Flux Capture.cs ile aynı
ISARET = Path(os.environ.get("TEMP", ".")) / "flux.canli"
AYAR_DOSYA = Path(os.environ.get("APPDATA", "")) / "Flux" / "settings.json"
RES = ("retina", "dengeli", "buyuk")
HATA_ON = ("Bağlantı hatası", "Kod yanlış", "usbmuxd yok")  # Flux bunlarda yeniden denese de kullanıcı bir şey yapmalı

SAHTE = {  # yalnız deneme kipi (ekran görüntüsü): telefonsuz görülemeyen durumlar
    "canli": {"asama": "canli", "metin": "Canlı", "telefon": "iPhone 15 Pro", "ms": 7, "fps": 60, "mbps": 42, "guvenli": True, "cozunurluk": "2532x1170", "surec": True},
    "usb": {"asama": "bekliyor", "metin": "iPhone bekleniyor", "link": "usb", "surec": True},
    "wifi": {"asama": "bekliyor", "metin": "Wi-Fi: telefon aranıyor", "link": "wifi", "surec": True},
    "basliyor": {"asama": "basliyor", "metin": "", "surec": True},
    "hata": {"asama": "hata", "metin": "Bağlantı hatası: Uzak ana bilgisayar bağlantıyı kapattı", "surec": True},
    "zaten": {"asama": "zaten", "metin": "zaten acik"},
    "eksik": {"asama": "eksik", "eksik": [".NET 10", "ffmpeg"]},
}


def _eksik() -> list:
    e = []
    if not FLUX.exists():
        e.append("Flux.exe")
    dn = Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "dotnet" / "shared" / "Microsoft.WindowsDesktop.App"
    if not any(d.name.startswith("10.") for d in dn.glob("*")):
        e.append(".NET 10")
    if not (shutil.which("ffmpeg") or FFMPEG_YEDEK.exists()):
        e.append("ffmpeg")
    return e


def _dosya_ayar() -> dict:
    """Flux kapalıyken gösterilecek ayar (Settings.cs alanlarından sözleşme biçimine)."""
    try:
        c = json.loads(AYAR_DOSYA.read_text(encoding="utf-8-sig"))
    except (OSError, ValueError):
        c = {}
    mode = c.get("Mode") if c.get("Mode") in ("usb", "wifi") else "usb"
    return {"mode": mode, "ip": c.get("Ip") or "", "code": c.get("Code") or "",
            "res": RES.index(c["Res"]) if c.get("Res") in RES else 0,
            "mbps": int(c.get("WifiMbps" if mode == "wifi" else "UsbMbps") or (25 if mode == "wifi" else 60)),
            "rot": 1 if c.get("Rot") == 1 else 0, "pos": c.get("Pos") if c.get("Pos") in (0, 1, 2) else 2}


def _temiz(d: dict) -> dict:
    """JS'den gelen ayar: yalnız bilinen alanlar, doğru türde (Flux ayrıca doğrular)."""
    o = {}
    for k in ("mode", "ip", "code"):
        if isinstance(d.get(k), str):
            o[k] = d[k].strip()[:40]
    for k in ("res", "mbps", "rot", "pos"):
        if isinstance(d.get(k), (int, float)) and not isinstance(d.get(k), bool):
            o[k] = int(d[k])
    if "mbps" in o:
        o["mbps"] = max(10, min(150, o["mbps"]))
    return o


class Sayfa:
    """Helm açılışında bir kez kurulur. Genel metotlar köprüye açılır; öznitelikler `_` ile başlar."""

    def __init__(self):
        self._k = threading.Lock()
        self._olay_cv = threading.Condition(self._k)
        self._p = None            # Flux alt süreci (yalnız "Aç" sonrası)
        self._s = {}              # son {"tur":"durum"} satırı
        self._ayar = None         # Flux'tan gelen ayar (merhaba / olay ayar)
        self._bekleyen = {}       # Flux kapalıyken yapılan ayar değişikliği
        self._merhaba = False
        self._zaten = False
        self._cikis = ""          # beklenmeyen çıkışta okunur hata
        self._hata = ""           # Flux'un son {"tur":"hata"} mesajı
        self._ham = ""            # JSON olmayan son çıktı satırı (.NET hatası vb.)
        self._olay = 0            # gelen "ayar" olayı sayısı (deneme betiği okur)
        self._sahte = None
        self._deneme = bool(getattr(getattr(helm, "goz", None), "DENEME", False))
        if ISARET.exists():
            threading.Thread(target=self._ayir_tek, daemon=True).start()

    # ---------- köprü ----------

    def durum(self) -> dict:
        with self._k:
            calisiyor = self._p is not None and self._p.poll() is None
            s = self._s
            ayar = dict(self._ayar) if calisiyor and self._ayar else {**_dosya_ayar(), **self._bekleyen}
            d = {"asama": "kapali", "metin": "", "telefon": "", "ms": 0, "fps": 0, "mbps": 0, "guvenli": False,
                 "link": ayar["mode"], "cozunurluk": "", "ayar": ayar, "eksik": [], "olay": self._olay,
                 "deneme": self._deneme, "surec": calisiyor}  # surec: Kapat/yoklama buna bakar (ölü süreç hatası → Aç)
            if calisiyor:
                metin = s.get("durum", "")
                d.update({k: s[k] for k in ("telefon", "ms", "fps", "mbps", "guvenli", "link", "cozunurluk") if k in s})
                d["metin"] = metin
                d["asama"] = ("basliyor" if not self._merhaba or not s or metin == "Kapalı" else "canli" if s.get("canli")
                              else "hata" if metin.startswith(HATA_ON) else "bekliyor")
            elif self._zaten:
                d.update(asama="zaten", metin="zaten acik")
            elif self._cikis:
                d.update(asama="hata", metin=self._cikis)
            else:
                d["eksik"] = _eksik()
                if d["eksik"]:
                    d["asama"] = "eksik"
            if self._sahte:
                d.update(self._sahte)
            return d

    def ac(self) -> dict:
        with self._k:
            if self._p is not None and self._p.poll() is None:
                return self._durum_disari()
            if _eksik():
                self._zaten = False; self._cikis = ""
                return self._durum_disari()
            self._s, self._ayar, self._merhaba, self._zaten, self._cikis, self._hata, self._ham = {}, None, False, False, "", "", ""
            try:
                p = helm.alt_surec([str(FLUX), "--headless"], cwd=str(FLUX.parent), stdin=subprocess.PIPE,
                                   stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
            except OSError as e:
                self._cikis = f"Flux başlamadı: {e.strerror or e}"
                return self._durum_disari()
            self._p = p
            threading.Thread(target=self._oku, args=(p,), daemon=True, name="ekran-flux").start()
            if self._bekleyen:
                self._yaz(p, {"komut": "ayar", **self._bekleyen})
                self._bekleyen = {}
            self._yaz(p, {"komut": "baglan"})
            helm.kayit("ekran: Flux açıldı, pid", p.pid)
        return self.durum()

    def durdur(self) -> dict:
        """Arayüzdeki "Kapat": cik → en çok 3 sn → öldür."""
        self._bitir()
        return self.durum()

    def ayar(self, degisim: dict) -> dict:
        """Ayar değişimi. Flux açıksa komut gider ve olay (ya da hata) en çok 1,5 sn beklenir; kapalıysa bekletilir."""
        d = _temiz(degisim or {})
        if not d:
            return {**self.durum(), "ok": False, "hata": "geçersiz"}
        with self._k:
            p = self._p if self._p is not None and self._p.poll() is None else None
            if p is None:
                if "mode" in d and "mbps" not in d:
                    self._bekleyen.pop("mbps", None)  # Flux bağlantı türü başına ayrı bit hızı tutar
                self._bekleyen.update(d)
                ok, hata = True, ""
            else:
                n, h0 = self._olay, self._hata
                self._hata = ""
                self._yaz(p, {"komut": "ayar", **d})
                son = time.time() + 1.5
                while self._olay == n and not self._hata and time.time() < son:
                    self._olay_cv.wait(son - time.time())
                ok, hata = self._olay != n, self._hata
                if not hata:
                    self._hata = h0
        return {**self.durum(), "ok": ok, "hata": hata}

    def ayir(self) -> bool:
        """Telefonu ayırır (10 sn yeniden bağlanmaz)."""
        with self._k:
            return self._p is not None and self._p.poll() is None and self._yaz(self._p, {"komut": "ayir"})

    def deneme(self, ad: str = "") -> bool:
        """Yalnız deneme kipi: ekran görüntüsü için sahte durum ("" kaldırır)."""
        if not self._deneme:
            return False
        self._sahte = SAHTE.get(ad)
        return True

    def mesgul(self) -> int:
        with self._k:
            return 1 if self._p is not None and self._p.poll() is None else 0  # açık (kapanış kutusu: "İkinci ekran açık")

    def kapat(self):  # Helm kapanırken (kabuk en çok 3 sn bekler)
        self._bitir(2.6)

    # ---------- iç ----------

    def _durum_disari(self):  # kilit tutulurken durum(): kilidi bırakıp sor
        self._k.release()
        try:
            return self.durum()
        finally:
            self._k.acquire()

    @staticmethod
    def _yaz(p, o) -> bool:
        try:
            p.stdin.write((json.dumps(o, ensure_ascii=False) + "\n").encode("utf-8"))
            p.stdin.flush()
            return True
        except (OSError, ValueError):
            return False

    def _oku(self, p):
        """stdout sürekli boşaltılır (sayfa görünmezken de): Flux'un yazıcısı tıkanmasın, son durum bellekte."""
        for satir in iter(p.stdout.readline, b""):
            try:
                j = json.loads(satir)
            except ValueError:
                t = satir.decode("utf-8", "replace").strip()
                if t:
                    self._ham = t[:240]
                continue
            with self._k:
                tur = j.get("tur")
                if tur == "merhaba":
                    self._merhaba, self._ayar = True, j.get("ayar") or self._ayar
                elif tur == "durum":
                    self._s = j
                elif tur == "olay" and j.get("ad") == "ayar":
                    self._ayar = j.get("ayar") or self._ayar
                    self._olay += 1
                    self._olay_cv.notify_all()
                elif tur == "olay":
                    helm.kayit("ekran:", j.get("ad"))
                elif tur == "hata":
                    m = str(j.get("mesaj", ""))
                    if m == "zaten acik":
                        self._zaten = True
                    self._hata = m
                    self._olay_cv.notify_all()
                    helm.kayit("ekran: Flux hata:", m)
        kod = p.wait()
        with self._k:
            if self._p is p:  # durdur() değil, kendiliğinden bitti
                self._p, self._s = None, {}
                if not self._zaten:
                    self._cikis = self._ham or self._hata or f"Flux kapandı (kod {kod})"
                helm.kayit("ekran: Flux beklenmedik çıktı, kod", kod, self._cikis)

    def _bitir(self, sn: float = 3.0):
        with self._k:
            p, self._p = self._p, None
            self._s, self._zaten, self._cikis = {}, False, ""
        if p is None or p.poll() is not None:
            return
        self._yaz(p, {"komut": "cik"})
        try:
            p.stdin.close()  # EOF da cik demek
        except OSError:
            pass
        try:
            p.wait(sn)
        except subprocess.TimeoutExpired:
            p.kill()
            helm.kayit("ekran: Flux", sn, "sn'de çıkmadı, öldürüldü")
            return
        helm.kayit("ekran: Flux kapandı, kod", p.returncode)

    def _ayir_tek(self):
        """Önceki oturum çökmüş: sanal ekran takılı kalmasın. Başka Flux açıksa Flux kod 1 ile çıkar, dokunmaz."""
        if not FLUX.exists():
            return helm.kayit("ekran: flux.canli var ama Flux.exe yok")
        try:
            p = helm.alt_surec([str(FLUX), "--ayir"], cwd=str(FLUX.parent), stdin=subprocess.DEVNULL,
                               stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            kod = p.wait(15)
        except (OSError, subprocess.TimeoutExpired) as e:
            return helm.kayit("ekran: --ayir olmadı:", e)
        helm.kayit("ekran: flux.canli vardı, --ayir kod", kod, "işaret", "kaldı" if ISARET.exists() else "silindi")
