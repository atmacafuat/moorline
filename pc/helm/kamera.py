"""Kamera (Odak) sayfası arka ucu (B4): window.pywebview.api.kamera.<metot>().

Odak.exe --headless alt süreci yalnız sayfada "Aç" ile başlar (helm.alt_surec, stdin/stdout borusu); stdout ayrı iş
parçacığında sürekli okunur. Kapat ve Helm kapanışı: {"komut":"cik"}, en çok 2.5 sn, sonra öldür. Odak'ın kendi Job
Object'i ffmpeg ve telkam-host'u götürür. Sözleşme: telefon-kamera/panel/Headless.cs.
Deneme: GOZ_DENEME + HELM_KAMERA_ORNEK=1 iken bağlanınca örnek caps/state beslenir (gerçek kipte sahte veri yok).
"""
import copy, json, os, subprocess, threading, time
from pathlib import Path

import goz
import helm

EXE = Path(os.environ.get("ODAK_EXE")  # ODAK_EXE ezer; yoksa depodaki derleme çıktısı
           or Path(__file__).resolve().parents[2] / "odak" / "panel" / "bin" / "Release" / "net10.0-windows" / "Odak.exe")
ORNEK = goz.DENEME and os.environ.get("HELM_KAMERA_ORNEK") == "1"
KOMUTLAR = {"set", "goruntu", "ayna", "baglanti", "set_listele", "set_kaydet", "set_yukle", "set_sil", "onizleme"}

# iPhone 15 Pro benzeri örnek (telefon-kamera/ios/TelKam/Streamer.swift sendCaps/sendState biçimi)
ORNEK_CAPS = {
    "type": "caps", "camera": "arka-genis", "codecs": ["h264", "hevc"],
    "cameras": [{"id": "arka-genis", "position": "back", "device_type": "AVCaptureDeviceTypeBuiltInWideAngleCamera", "name": "Back Camera"},
                {"id": "arka-ultra", "position": "back", "device_type": "AVCaptureDeviceTypeBuiltInUltraWideCamera", "name": "Back Ultra Wide Camera"},
                {"id": "arka-tele", "position": "back", "device_type": "AVCaptureDeviceTypeBuiltInTelephotoCamera", "name": "Back Telephoto Camera"},
                {"id": "on", "position": "front", "device_type": "AVCaptureDeviceTypeBuiltInWideAngleCamera", "name": "Front Camera"}],
    "formats": [{"w": 3840, "h": 2160, "max_fps": 60}, {"w": 1920, "h": 1080, "max_fps": 60}, {"w": 1280, "h": 720, "max_fps": 60}],
    "iso_min": 32, "iso_max": 3072, "exp_min_ns": 14000, "exp_max_ns": 33333333, "max_wb_gain": 4.0,
    "zoom_min": 1.0, "zoom_max": 10.0, "ev_min": -8.0, "ev_max": 8.0, "af_lock": True, "af_lens_position": True,
    "ae_custom": True, "wb_gains": True, "focus_point": True, "torch": True, "portrait_blur": True, "auto_frame": True,
    "wifi": {"enabled": False, "ip": "192.168.1.38", "port_video": 5000, "port_control": 5001},
}
ORNEK_STATE = {
    "type": "state", "w": 1920, "h": 1080, "fps": 30, "bitrate": 12000000, "thermal": "nominal", "streaming": True,
    "camera": "arka-genis", "ae": "auto", "iso": 125, "exposure_ns": 16666666, "ev": 0.0, "af": "auto",
    "lens_position": 0.62, "awb": "auto", "kelvin": 5200, "tint": 4, "zoom": 1.0, "torch": False, "codec": "h264",
    "portrait_blur": False, "blur_strength": 0.5, "auto_frame": False, "wifi_enabled": False, "ip": "192.168.1.38",
    "effects_reduced": False,
}


class Sayfa:
    """Helm açılışında bir kez kurulur. Genel metotlar köprüye açılır; öznitelikler `_` ile başlamalı."""

    def __init__(self):
        self._p = None
        self._yaz = threading.Lock()
        self._kapaniyor = False
        self._sifirla("kapali")

    def _sifirla(self, asama, hata=""):
        self._d = {"asama": asama, "durum": "", "bagli": False, "fps": 0, "mbps": 0, "onizleme": "", "ayar": {},
                   "caps": None, "state": None, "setler": [], "hata": hata, "olay": [], "no": 0}

    def _olay(self, metin):  # arayüzün bir kez göstereceği kısa iletiler (set hatası vb.)
        self._d["no"] += 1
        self._d["olay"] = (self._d["olay"] + [[self._d["no"], metin]])[-4:]

    # ---------- köprü ----------
    def durum(self) -> dict:
        d = dict(self._d)
        d["eksik"] = not EXE.exists()
        return d

    def mesgul(self) -> int:
        return 1 if self._p and self._p.poll() is None else 0  # açık (kapanış kutusu: "Kamera açık")

    def ac(self) -> dict:
        if self._p and self._p.poll() is None:
            return self.durum()
        if not EXE.exists():
            self._sifirla("eksik")
            return self.durum()
        self._sifirla("basliyor")
        self._kapaniyor = False
        try:
            self._p = helm.alt_surec([str(EXE), "--headless"], cwd=str(EXE.parent), stdin=subprocess.PIPE,
                                     stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, close_fds=True)
        except OSError as e:
            self._sifirla("hata", f"başlamadı: {e}")
            return self.durum()
        threading.Thread(target=self._oku, args=(self._p,), daemon=True).start()
        helm.kayit("kamera: Odak başlatıldı", self._p.pid)
        return self.durum()

    def kapat(self) -> dict:  # Kapat düğmesi ve Helm kapanışı (en çok 3 sn)
        p, self._kapaniyor = self._p, True
        if p and p.poll() is None:
            self._gonder({"komut": "cik"})
            try:
                p.wait(2.5)
            except subprocess.TimeoutExpired:
                p.kill()
                helm.kayit("kamera: Odak cik'e uymadı, öldürüldü")
                try:
                    p.wait(0.4)
                except subprocess.TimeoutExpired:
                    pass
            try:
                p.stdin.close()  # boru kapalıysa çöp toplayıcıda EINVAL uyarısı çıkmasın
            except OSError:
                pass
        self._p = None
        self._sifirla("kapali")
        return self.durum()

    def komut(self, d: dict) -> bool:
        if not isinstance(d, dict) or d.get("komut") not in KOMUTLAR:
            return False
        if self._d["caps"] is ORNEK_CAPS and d["komut"] == "set":  # deneme örneği: telefon yok, durumu yerelde değiştir
            return self._ornek_set(d.get("key"), d.get("value"))
        return self._gonder(d)

    def lut_sec(self) -> str:
        import webview
        try:
            tur = webview.FileDialog.OPEN if hasattr(webview, "FileDialog") else webview.OPEN_DIALOG  # pywebview 5 / 4
            r = helm.P["p"].create_file_dialog(tur, file_types=("LUT (*.cube)",))
        except Exception as e:
            helm.kayit("kamera: dosya seçici:", e)
            return ""
        return r[0] if r else ""

    # ---------- Odak borusu ----------
    def _gonder(self, d: dict) -> bool:
        p = self._p
        if not p or p.poll() is not None:
            return False
        try:
            with self._yaz:
                p.stdin.write((json.dumps(d, ensure_ascii=False) + "\n").encode("utf-8"))
                p.stdin.flush()
            return True
        except OSError:
            return False

    def _oku(self, p):
        d = self._d
        for satir in p.stdout:  # durmadan boşalt: Odak'ın yazıcısı hiç tıkanmasın
            if p is not self._p:
                break
            try:
                self._isle(d, json.loads(satir))
            except Exception as e:  # tek bozuk satır okuyucuyu düşürmesin (düşerse boru dolar, durum takılır)
                helm.kayit("kamera: satır:", e)
        kod = p.wait()
        if p is self._p and not self._kapaniyor and d["asama"] != "zaten":
            helm.kayit("kamera: Odak beklenmedik çıktı, kod", kod)
            self._sifirla("hata", f"kod {kod}")

    def _isle(self, d, m):
        t = m.get("tur")
        if t == "merhaba":
            d.update(asama="acik", onizleme=m.get("onizleme", ""), ayar=m.get("ayar") or {})
            self._gonder({"komut": "set_listele"})
            self._gonder({"komut": "baglan"})
        elif t == "durum":
            d.update(durum=m.get("durum", ""), bagli=bool(m.get("bagli")), fps=m.get("fps", 0), mbps=m.get("mbps", 0))
            if not d["bagli"]:
                d["caps"] = d["state"] = None
            elif ORNEK and d["caps"] is None:
                d["caps"], d["state"] = ORNEK_CAPS, copy.deepcopy(ORNEK_STATE)
        elif t == "olay":
            ad, v = m.get("ad"), m.get("veri")
            if ad in ("caps", "state"):
                d[ad] = v
            elif ad == "ayar":
                d["ayar"] = v or {}
            elif ad == "setler":
                d["setler"] = v or []
        elif t == "hata":
            msg = m.get("mesaj", "")
            if msg == "zaten acik":
                d.update(asama="zaten", hata=msg)
            else:
                self._olay(msg)

    def _ornek_set(self, k, v) -> bool:
        s = self._d["state"]
        if k == "format" and isinstance(v, dict):
            s.update(w=v.get("w"), h=v.get("h"), fps=v.get("fps"))
        elif k == "focus_point":
            s["af"] = "auto"
        elif k in s or k == "camera":
            s[k] = v
        else:
            return False
        if k in ("iso", "exposure_ns"):
            s["ae"] = "manual"
        if k in ("kelvin", "tint"):
            s["awb"] = "manual"
        if k == "lens_position":
            s["af"] = "manual"
        return True
