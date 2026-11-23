"""Conch (ses) sayfası arka ucu: window.pywebview.api.ses.<metot>(). Telefon sesi PC'de (docs/protocol-conch.md).

ses.exe --headless alt süreci (helm.alt_surec, stdin/stdout JSON) yalnız yol seçilince açılır; "kapalı"da süreç biter
(kısayollar bırakılır, işlemci 0). Yollar: Bluetooth ve USB yayın; Wi-Fi v1'de kapalı (SECURITY-DECISIONS #7, #13).
Ayar VERI'deki `ayar.json` "ses" anahtarında: yol, bt_id, oto, seviye, sessiz, denge, tampon, kisayol, kisayol_mod, medya_tus.
Conch yalnız kendi sesini (BT'de Bluetooth oturumunu) değiştirir: başka uygulama ya da Windows ana/uç nokta seviyesine dokunmaz.
Telefonun şimdi çalanı ve kapağı (BT, Windows medya oturumu varsa) durumda; kapak ayrı: kapak(). Sözleşme: ses/Program.cs başı.
"""
import json, os, subprocess, threading
from pathlib import Path

import goz
import helm

EXE = Path(os.environ.get("SES_EXE") or goz.KOK / r"ses\bin\Release\net10.0-windows10.0.19041.0\ses.exe")
VARSAYILAN = {"yol": "kapali", "bt_id": "", "oto": True, "seviye": 1.0, "sessiz": False, "denge": 0.0, "tampon": 40, "kisayol": True,
              "kisayol_mod": "ctrl+alt", "medya_tus": True}
MODLAR = ("ctrl+alt", "ctrl+alt+shift", "ctrl+shift", "alt+shift", "win+alt")  # ses/Kisayol.cs MODLAR ile aynı
EYLEMLER = ("oynat", "gec", "geri")


def _ayar() -> dict:
    a = goz.ayar_oku().get("ses")
    return {**VARSAYILAN, **(a if isinstance(a, dict) else {})}


class Sayfa:
    def __init__(self):
        self._p = None
        self._yaz = threading.Lock()
        self._s = {}
        self._hata = ""
        self._kapaniyor = False
        self._kesildi = False  # X ile kesildi: bu oturumda kendiliğinden bağlanma yok (cihaz seçilince kalkar)
        self._kapak = {"no": 0, "url": ""}
        # Moorline açılınca Conch kendiliğinden başlamaz (kural: hiçbir şey otomatik başlamaz); kullanıcı açar.
        if _ayar()["yol"] != "kapali":
            goz.ayar_yaz(ses={**_ayar(), "yol": "kapali"})

    # ---------- köprü ----------
    def durum(self) -> dict:
        return {"surec": self._acik(), "eksik": not EXE.exists(), "ayar": _ayar(), "s": self._s, "hata": self._hata}

    def mesgul(self) -> int:  # kapanış kutusu: ses akıyorsa
        s = self._s
        return 1 if self._acik() and (s.get("bt", {}).get("asama") == "bagli" or s.get("yayin", {}).get("link")) else 0

    def yol(self, y: str) -> dict:
        if y not in ("kapali", "bt", "yayin"):
            return self.durum()
        self._kaydet(yol=y)
        if y == "kapali":
            self.kapat()
        elif self._acik():
            self._gonder({"komut": "yol", "yol": y})
        else:
            self._ac()
        return self.durum()

    def ayar(self, d: dict) -> dict:
        if not isinstance(d, dict):
            return self.durum()
        temiz = {}
        for k, tur, alt, ust in (("seviye", float, 0, 1), ("denge", float, -1, 1), ("tampon", int, 10, 200)):
            if isinstance(d.get(k), (int, float)) and not isinstance(d.get(k), bool):
                temiz[k] = tur(max(alt, min(ust, d[k])))
        for k in ("sessiz", "oto", "kisayol", "medya_tus"):
            if isinstance(d.get(k), bool):
                temiz[k] = d[k]
        if d.get("kisayol_mod") in MODLAR:
            temiz["kisayol_mod"] = d["kisayol_mod"]
        self._kaydet(**temiz)
        a = _ayar()
        for k, v in temiz.items():
            self._gonder({"seviye": {"komut": "seviye", "v": v}, "denge": {"komut": "denge", "v": v},
                          "tampon": {"komut": "tampon", "ms": v}, "sessiz": {"komut": "sessiz", "v": v},
                          "oto": {"komut": "bt_oto", "v": v}, "medya_tus": {"komut": "medya_tus", "v": v},
                          "kisayol": self._kisayol(a), "kisayol_mod": self._kisayol(a)}[k])
        return self.durum()

    def medya(self, eylem: str) -> dict:  # telefonun medyası: oynat (aç/kapa) | gec | geri
        if eylem in EYLEMLER:
            self._gonder({"komut": "medya", "eylem": eylem})
        return self.durum()

    def kapak(self) -> dict:  # şimdi çalanın kapağı (data URL; yoksa ""), durum s.medya.kapak_no değişince
        return self._kapak

    def bt_baglan(self, cid: str) -> dict:
        if isinstance(cid, str) and cid:
            self._kaydet(bt_id=cid, yol="bt")
            self._kesildi = False
            if not self._acik():
                self._ac()  # merhaba'da bağlanır
            else:
                self._gonder({"komut": "bt_baglan", "id": cid})
        return self.durum()

    def bt_kes(self) -> dict:  # bağlantıyı keser; bu oturumda kendiliğinden yeniden bağlanmaz (cihaz hatırlanır)
        self._kesildi = True
        self._gonder({"komut": "bt_kes"})
        return self.durum()

    def kapat(self) -> dict:  # uygulama kapanışı ve "kapalı" yolu (en çok 3 sn); ayardaki yol korunur
        p, self._kapaniyor = self._p, True
        if p and p.poll() is None:
            self._gonder({"komut": "cik"})
            try:
                p.wait(2.5)
            except subprocess.TimeoutExpired:
                p.kill()
            try:
                p.stdin.close()
            except OSError:
                pass
        self._p, self._s = None, {}
        return self.durum()

    # ---------- ses.exe borusu ----------
    def _acik(self) -> bool:
        return bool(self._p and self._p.poll() is None)

    @staticmethod
    def _kisayol(a: dict) -> dict:
        return {"komut": "kisayol", "v": a["kisayol"], "mod": a["kisayol_mod"] if a["kisayol_mod"] in MODLAR else MODLAR[0]}

    def _kaydet(self, **alan):
        goz.ayar_yaz(ses={**_ayar(), **alan})

    def _ac(self):
        if self._acik() or not EXE.exists():
            return
        self._kapaniyor, self._hata = False, ""
        try:
            self._p = helm.alt_surec([str(EXE), "--headless"], cwd=str(EXE.parent),
                                     stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, close_fds=True)
        except OSError as e:
            self._hata = f"başlamadı: {e}"
            return
        threading.Thread(target=self._oku, args=(self._p,), daemon=True).start()
        helm.kayit("ses: Conch başlatıldı", self._p.pid)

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
        for satir in p.stdout:
            if p is not self._p:
                break
            try:
                self._isle(json.loads(satir))
            except Exception as e:
                helm.kayit("ses: satır:", e)
        kod = p.wait()
        if p is self._p and not self._kapaniyor:
            helm.kayit("ses: Conch beklenmedik çıktı, kod", kod)
            self._hata, self._s = f"kod {kod}", {}

    def _isle(self, m):
        t = m.get("tur")
        if t == "merhaba":
            a = _ayar()
            for d in ({"komut": "tampon", "ms": a["tampon"]}, {"komut": "seviye", "v": a["seviye"]},
                      {"komut": "sessiz", "v": a["sessiz"]}, {"komut": "denge", "v": a["denge"]},
                      {"komut": "bt_oto", "v": a["oto"]}, self._kisayol(a), {"komut": "medya_tus", "v": a["medya_tus"]},
                      {"komut": "yol", "yol": a["yol"]}):
                self._gonder(d)
            if a["yol"] == "bt" and a["bt_id"] and not self._kesildi:
                self._gonder({"komut": "bt_baglan", "id": a["bt_id"]})
        elif t == "durum":
            if m.get("kisa_no", 0) != self._s.get("kisa_no", 0):  # genel kısayol seviye/sessizi değiştirdi: kalıcı olsun
                self._kaydet(seviye=m["seviye"], sessiz=m["sessiz"])
            self._s = m
        elif t == "olay" and m.get("ad") == "kapak":
            v = m.get("veri") or ""
            tip = m.get("tip") if str(m.get("tip", "")).startswith("image/") else "image/png"
            self._kapak = {"no": m.get("no", 0), "url": f"data:{tip};base64,{v}" if v else ""}
        elif t == "hata":
            self._hata = m.get("mesaj", "")
