"""Kumanda sayfası arka ucu (B2): window.pywebview.api.kumanda.<metot>().

Çekirdeğin tek sahibi kabuk (helm.kumanda_baslat / kumanda_durdur): Helm açılınca başlar, kapanınca biter; sayfanın
"Başlat"ı da kabuğunkini çağırır (çift süreç yok). Sözleşme: kumanda/PROTOKOL.md.
GET'ler helm.kumanda_istek ile; durum kodu gereken POST'lar (/yerel/eylemler 400/413) `_post` ile.
POST /yerel/eylemler dosyayı baştan yazar, yorumlar gider: ilk yazımdan önce bir kez eylemler.txt.yedek bırakılır.
HELM_KUMANDA (deneme): helm.KUMANDA yerine açılacak exe (helm.py okur).
"""
import ctypes, json, os, shutil, threading, time
from pathlib import Path

import guven, helm

EXE = helm.KUMANDA


def _post(yol: str, govde: dict, sn: float = 2.0) -> tuple[int, dict]:
    """(durum kodu, JSON). Bağlantı yoksa (0, {}). Çekirdeğin yerel jetonuyla."""
    return guven.kumanda_istek(yol, govde, sn)


def _calisan_exe() -> Path | None:
    """Çalışan kumanda.exe'nin yolu (eylemler.txt onun yanında). Ad ile; yetki yoksa atlanır."""
    import win32process
    k = ctypes.windll.kernel32
    k.OpenProcess.restype = ctypes.c_void_p
    k.QueryFullProcessImageNameW.argtypes = [ctypes.c_void_p, ctypes.c_uint32, ctypes.c_wchar_p, ctypes.POINTER(ctypes.c_uint32)]
    k.CloseHandle.argtypes = [ctypes.c_void_p]
    for pid in win32process.EnumProcesses():
        h = k.OpenProcess(0x1000, False, pid)  # PROCESS_QUERY_LIMITED_INFORMATION
        if not h:
            continue
        try:
            b, n = ctypes.create_unicode_buffer(1024), ctypes.c_uint32(1024)
            if k.QueryFullProcessImageNameW(h, 0, b, ctypes.byref(n)) and b.value.lower().endswith("\\kumanda.exe"):
                return Path(b.value)
        finally:
            k.CloseHandle(h)
    return None


def _eylem_dosyasi() -> Path:
    """Moorline.exe'de çekirdek içeride, dosya %APPDATA%\\Kumanda'da (kumanda_os.rs); eski Helm'de kumanda.exe'nin yanında."""
    if getattr(helm, "KUMANDA_ICERDE", False):
        return Path(os.environ.get("APPDATA") or Path.home()) / "Kumanda" / "eylemler.txt"
    return (_calisan_exe() or EXE).parent / "eylemler.txt"


def _yedekle():
    """eylemler.txt'in yorumlu ilk hâli bir kez saklanır; sonraki yazımlar yedeğe dokunmaz."""
    f = _eylem_dosyasi()
    y = f.with_name("eylemler.txt.yedek")
    if f.exists() and not y.exists():
        shutil.copy2(f, y)
        helm.kayit("kumanda: eylemler yedeği", y)


def _surum_adi(yol: str) -> str:
    """exe'nin FileDescription'ı (ör. "Notepad"); yoksa dosya adı."""
    try:
        import win32api
        dil, kod = win32api.GetFileVersionInfo(yol, "\\VarFileInfo\\Translation")[0]
        ad = win32api.GetFileVersionInfo(yol, f"\\StringFileInfo\\{dil:04x}{kod:04x}\\FileDescription")
        if ad and ad.strip():
            return ad.strip()[:40]
    except Exception:
        pass
    return Path(yol).stem[:40]


class Sayfa:
    """Helm açılışında bir kez kurulur. Genel metotlar köprüye açılır; öznitelikler `_` ile başlamalı."""

    def durum(self) -> dict:
        t = time.perf_counter()
        d = helm.kumanda_istek("/yerel/durum")
        if d is not None:  # ms: Helm → çekirdek gidiş-dönüş; cihazlar Göz'ün kaydından (çekirdek artık tutmaz)
            d["cihazlar"] = [{"id": c["id"], "cihaz": c["ad"], "son": "—"} for c in guven.cihazlar() if c["onayli"]]
            return {"hazir": True, "hal": "canli", "ms": round((time.perf_counter() - t) * 1000, 1), **d}
        k = helm.KUMANDA_D
        if k["hal"] == "hata":
            return {"hazir": False, "hal": "hata", "cikis": k["kod"]}
        if k["hal"] == "basliyor":
            return {"hazir": False, "hal": "basliyor"}
        if not EXE.exists() and not getattr(helm, "KUMANDA_ICERDE", False):
            return {"hazir": False, "hal": "eksik", "exe": str(EXE)}
        return {"hazir": False, "hal": "kapali"}

    def baslat(self) -> bool:
        """Kabuğun çekirdeğini (yeniden) başlatır; köprüyü bekletmez, durum() 'basliyor' ile izlenir."""
        if getattr(helm, "KUMANDA_ICERDE", False):
            return helm.kumanda_baslat()  # içerideki çekirdek süreçle başlar; açık mı diye bakılır
        if not EXE.exists():
            return False
        helm.KUMANDA_D["hal"] = "basliyor"
        threading.Thread(target=helm.kumanda_baslat, daemon=True).start()
        helm.kayit("kumanda: sayfadan başlatıldı")
        return True

    def cihazlar(self) -> list:
        """Telefonlar Göz'ün kaydında (guven.py): eşleşme, onay, izin ve kaldırma Göz köprüsünden."""
        return guven.cihazlar()

    def eylemler(self) -> dict | None:
        return helm.kumanda_istek("/yerel/eylemler")

    def eylemler_yaz(self, liste: list) -> dict:
        """{"durum":"tamam","sayi"} | {"hata":"gecersiz","sira"} | {"hata":"buyuk","sinir","bayt"} | {"hata":"kapali"}"""
        govde = {"eylemler": liste}
        try:
            _yedekle()
        except OSError as e:
            helm.kayit("kumanda: yedek alınamadı", e)
            return {"hata": "yedek"}  # yedeksiz yazma: yorumlar geri gelmez
        s, j = _post("/yerel/eylemler", govde)
        if s == 200:
            return j
        if s == 0:
            return {"hata": "kapali"}
        if s == 413:
            return {**j, "hata": "buyuk", "bayt": len(json.dumps(govde, ensure_ascii=False, separators=(",", ":")).encode())}
        return j or {"hata": str(s)}

    def calistir(self, eid: str, kuru: bool = True) -> dict:
        s, j = _post("/yerel/calistir", {"id": str(eid), "kuru": bool(kuru)})
        return j if s == 200 else {"durum": "hata", "neden": "kapali" if s == 0 else str(s)}

    def vazgec(self) -> dict | None:
        """Bekleyen yeniden başlat/kapat iptali (tek sayaç çekirdekte)."""
        return helm.kumanda_istek("/yerel/vazgec", {})

    def ses(self, seviye=None, sessiz=None) -> dict | None:
        """İkisi de None: oku. {"seviye","sessiz"}"""
        g = {k: v for k, v in (("seviye", None if seviye is None else max(0, min(100, int(seviye)))), ("sessiz", None if sessiz is None else bool(sessiz))) if v is not None}
        return helm.kumanda_istek("/yerel/ses", g or None)

    def parlaklik(self, seviye=None) -> dict | None:
        """{"seviye"} ya da {"seviye":null,"neden":"yok"}. DDC/CI yavaş olabilir: 2 sn."""
        return helm.kumanda_istek("/yerel/parlaklik", None if seviye is None else {"seviye": max(0, min(100, int(seviye)))}, sn=2.0)

    def medya(self, islem: str) -> bool:
        return helm.kumanda_istek("/yerel/medya", {"islem": str(islem)}) is not None

    def medya_durum(self) -> dict | None:
        """{"baslik","sanatci","oynuyor","uygulama"}; çalan yoksa baslik None; eski çekirdekte (uç yok) None."""
        return helm.kumanda_istek("/yerel/medya")

    def kayit(self) -> dict | None:
        return helm.kumanda_istek("/yerel/kayit")

    def exe_sec(self) -> dict | None:
        """Dosya seçici: {"exe","ad","surec"}; vazgeçilirse None."""
        import webview
        w = helm.P.get("p")
        if not w:
            return None
        r = w.create_file_dialog(webview.FileDialog.OPEN if hasattr(webview, "FileDialog") else webview.OPEN_DIALOG, file_types=("Uygulama (*.exe)", "Tüm dosyalar (*.*)"))
        if not r:
            return None
        yol = str(r[0] if isinstance(r, (list, tuple)) else r)
        return {"exe": yol, "ad": _surum_adi(yol), "surec": Path(yol).name}
