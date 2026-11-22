"""Wake: telefon <-> PC ham dosya aktarımı. Helm sayfası arka ucu (window.pywebview.api.wake.<metot>()) + küçük pencereler.

Ağ: kendi küçük HTTP sunucusu, port 8791 (deneme: GOZ_PORT+2; WAKE_PORT ezer). Göz'ün ağ anahtarına bağlı: Göz
dinlemiyorsa 503. Güven: Göz eşleşmesi (eslesme.txt'deki X-Cihaz); eşleşme burada kurulmaz, yalnız okunur. Yerel ağ
(özel IP) dışından gelen istek 403. Telefon PC'yi Göz'ün Bonjour'uyla bulur, aynı adrese 8791'den gelir.
Uçlar (hepsi X-Cihaz):
  GET  /wake/durum        → {"ad"}   (eşleşme denetimi)
  POST /wake/al           telefon→PC. X-Id, X-Ad (yüzde kodlu ad), Content-Length; gövde ham dosya. İsteğe bağlı
                          X-Klasor (yüzde kodlu göreli klasör, "Tatil/Gün 1"): klasör zip'siz, dosya dosya gelir.
                          Akışla <hedef>\\.wake-<id>.yarim'e yazılır, bitince adına taşınır (çakışırsa "ad (2).uz").
                          Hedef: Al penceresinde seçilen klasör > tür kuralı > İndirilenler\\Wake.
                          Kesilirse yarım silinir. → {"ok", "ad"}. Aynı X-Id ikinci kez → ilk yanıt (çift kayıt yok).
  GET  /wake/kuyruk       PC→telefon bekleyenler → {"ogeler": [{"id", "ad", "boy"}]}
  GET  /wake/dosya/<id>   dosya baytları (Content-Length, X-Ad). Klasör: anında üretilen zip (sıkıştırmasız),
                          Transfer-Encoding: chunked (boyu önceden bilinmez; kesilirse eksik zip "tamam" sanılmaz).
  POST /wake/aldim/<id>   telefon kaydetti → öğe "gitti"
Sağ tık (eski menü, "Daha fazla seçenek"): HKCU\\Software\\Classes\\{*,Directory}\\shell\\Wake alt menü (SubCommands=""):
  Wake\\shell\\c00.. her eşleşmiş cihaz → wake.py --cihaz <id> --gonder "%1": pencere açmadan gönderir (sağ altta hap)
  Wake\\shell\\zsec "Alıcı seç…" (ayırıcıyla) → wake.py --gonder "%1": iki sütunlu Gönder penceresi (imlecin yanı)
Yol wake-giden.txt'ye eklenir, açık Helm'e olayla haber verilir; Helm kapalıysa `helm.py --wake` başlar: ana pencere
gizli, yalnız küçük pencere; pencere ve aktarım bitince süreç kapanır. Açılışta başlayan hiçbir şey yok.
Cihaz listesi Helm açılışında ve eşleşme kurulunca/unutulunca yeniden yazılır.
Kur/kaldır: `wake.py --kur` | `wake.py --kaldir` (tüm alt anahtarlarla; yönetici gerekmez).
"""
import ctypes, hmac, ipaddress, json, mimetypes, os, re, secrets, shutil, subprocess, sys, threading, time, unicodedata, urllib.parse, uuid
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

KOK = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(KOK))  # sağ tık kipi: surec (veri klasörü kuralı goz.py ile ortak)
from surec import veri_klasoru  # noqa: E402
VERI = veri_klasoru()
SPOOL = VERI / "wake-giden.txt"   # sağ tık buraya satır ekler
KAYIT = VERI / "wake.json"        # giden kuyruğu + gelen geçmişi + tür kuralları
ANAHTAR = r"Software\Classes\*\shell\Wake"
ANAHTAR_K = r"Software\Classes\Directory\shell\Wake"  # klasöre sağ tık (yalnız kullanıcı anahtarı açınca kurulur)
PARCA = 1 << 20
SON = 50                         # listelerde tutulan öğe
YASAK = re.compile(r'[\x00-\x1f<>:"/\\|?*]')
AYRILMIS = {"CON", "PRN", "AUX", "NUL", *(f"COM{i}" for i in range(1, 10)), *(f"LPT{i}" for i in range(1, 10))}
FOTO = {".jpg", ".jpeg", ".png", ".gif", ".webp", ".bmp"}
# Gelen önizlemesi (Helm sayfası): tür uzantıdan; WebView2'nin gösteremediği (HEIC vb.) "diger" → simge + ad + boyut.
HEIC = {".heic", ".heif"}         # WebView2 çizmez: önizleme için JPEG'e çevrilir (önbellek), özgün dosyaya dokunulmaz
ONIZ_TUR = {**dict.fromkeys(FOTO | HEIC | {".svg", ".avif", ".ico"}, "resim"),
            **dict.fromkeys((".mp4", ".webm", ".mov", ".m4v"), "video"),
            **dict.fromkeys((".mp3", ".m4a", ".wav", ".ogg", ".aac", ".flac", ".opus"), "ses"), ".pdf": "pdf",
            **dict.fromkeys((".txt", ".md", ".json", ".csv", ".log", ".srt", ".xml", ".yml", ".yaml", ".ini", ".py", ".js",
                             ".ts", ".css", ".html", ".bat", ".ps1", ".sh"), "metin")}
JETON = secrets.token_hex(16)     # önizleme ucu jetonu: yalnız bu Helm'in sayfası (127.0.0.1) okur
METIN_EN_COK = 64 << 10
ONB = VERI / "wake-onbellek"      # çevrilen önizlemeler + küçük resimler
CEVIR_KILIT = threading.Lock()   # ponytail: tek kilit, aynı anda tek çeviri; liste uzunsa ilk açılış birkaç sn sürer


# ---------- yardımcılar (stdlib; sağ tık kipi goz/helm yüklemez) ----------

def ad_temizle(ad: str) -> str:
    """Telefondan gelen ad: yalnız son parça, Windows'ta yasak karakter yok, ayrılmış ad yok, makul uzunluk."""
    ad = unicodedata.normalize("NFC", urllib.parse.unquote(ad or ""))
    ad = YASAK.sub("_", re.split(r"[\\/]", ad)[-1]).strip().rstrip(". ")
    kok, uz = os.path.splitext(ad)
    if not kok.strip("._ "):
        kok = "dosya"
    if kok.split(".")[0].upper() in AYRILMIS:
        kok = "_" + kok
    return kok[:150] + uz[:16]


def alt_klasor(yol: str) -> Path:
    """X-Klasor: her parça ad_temizle'den geçer, "."/".." ve boşlar atılır; sonuç hep göreli (en çok 8 düzey)."""
    p = [ad_temizle(x) for x in re.split(r"[\\/]", urllib.parse.unquote(yol or "")) if x.strip(". ")]
    return Path(*p[:8]) if p else Path()


def yerlestir(yarim: Path, ad: str, klasor: Path | None = None) -> Path:
    """Yarımı (ya da biten dosyayı) klasördeki adına taşır; ad varsa "ad (2).uz"... Üstüne yazma yok.
    Aynı birimde os.rename (hedef varsa hata verir); başka birime shutil.move."""
    klasor = klasor or yarim.parent
    klasor.mkdir(parents=True, exist_ok=True)
    kok, uz = os.path.splitext(ad)
    for n in range(1, 10000):
        h = klasor / (ad if n == 1 else f"{kok} ({n}){uz}")
        if h.exists():
            continue
        try:
            os.rename(yarim, h)
            return h
        except FileExistsError:
            continue
        except OSError as e:
            if getattr(e, "winerror", 0) != 17:  # ERROR_NOT_SAME_DEVICE
                raise
            shutil.move(yarim, h)
            return h
    raise OSError("ad bulunamadı")


def indirilenler() -> Path:
    if os.environ.get("WAKE_KLASOR"):
        return Path(os.environ["WAKE_KLASOR"])
    if os.environ.get("GOZ_DENEME") or "--deneme" in sys.argv:  # deneme kopyası gerçek İndirilenler'e yazmaz
        return VERI / "wake-indirilen"
    try:  # kullanıcı İndirilenler'i taşımış olabilir
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders") as k:
            return Path(os.path.expandvars(winreg.QueryValueEx(k, "{374DE290-123F-4565-9164-39C4925E467B}")[0])) / "Wake"
    except OSError:
        return Path.home() / "Downloads" / "Wake"


class _DosyaBilgi(ctypes.Structure):  # SHFILEINFOW
    _fields_ = [("hIcon", ctypes.c_void_p), ("iIcon", ctypes.c_int), ("dwAttributes", ctypes.c_uint32),
                ("szDisplayName", ctypes.c_wchar * 260), ("szTypeName", ctypes.c_wchar * 80)]


def gorunen_ad(p: Path) -> str:
    """Windows'un yerelleştirilmiş klasör adı (Türkçe Windows'ta Downloads → "İndirilenler"); olmazsa son parça."""
    b = _DosyaBilgi()
    if ctypes.windll.shell32.SHGetFileInfoW(str(p), 0, ctypes.byref(b), ctypes.sizeof(b), 0x200):  # SHGFI_DISPLAYNAME
        return b.szDisplayName or p.name
    return p.name


def kisa(p) -> str:
    """Pencerede gösterilen klasör adı: ev klasörü altındaysa "İndirilenler\\Wake" (sistem dilinde), değilse tam yol."""
    p = Path(p)
    if p == indirilenler():
        return gorunen_ad(p.parent) + "\\Wake"
    try:
        r = p.relative_to(Path.home()).parts
        r = [gorunen_ad(Path.home() / r[0]), *r[1:]] if r else list(p.parts)
    except ValueError:
        r = list(p.parts)
    s = "\\".join(r).replace("\\\\", "\\")
    return s if len(s) <= 28 or len(r) <= 2 else "…\\" + "\\".join(r[-2:])  # uzun yolda son iki klasör


def pythonw() -> str:
    s = Path(os.environ.get("LOCALAPPDATA", "")) / r"Microsoft\WindowsApps\PythonSoftwareFoundation.Python.3.13_qbz5n2kfra8p0\pythonw.exe"
    return str(s if s.exists() else Path(sys.executable).with_name("pythonw.exe"))


def cihazlar() -> list:
    """Eşleşmiş cihazlar: [{"id", "ad", "tur"}]. Şimdilik Göz eşleşmesi tek telefon; liste yapısı birden çoğuna hazır."""
    goz = sys.modules.get("goz")
    es = goz.ESLESME if goz else VERI / "eslesme.txt"
    return [{"id": "iphone", "ad": "iPhone", "tur": "telefon"}] if es.exists() and es.read_text(encoding="utf-8").strip() else []


CIHAZ_ID = re.compile(r"[a-z0-9-]{1,32}")


def menu_ad(ad: str) -> str:
    """Kayıt defterindeki MUIVerb: "@" ile başlarsa Explorer onu DLL kaynağı sanar; "&" kısayol işareti; denetim karakteri yok."""
    ad = re.sub(r"[\x00-\x1f\x7f]", "", str(ad or "")).lstrip("@ ").strip()[:60] or "Cihaz"
    return ad.replace("&", "&&")


def ikon(tur: str) -> str:
    p = KOK / "helm" / ("pc.ico" if tur == "pc" else "telefon.ico")
    return str(p if p.exists() else KOK / "helm.ico")


def komut(*arg) -> str:
    return f'"{pythonw()}" "{Path(__file__).resolve()}" ' + " ".join(arg) + ' "%1"'


def sagtik_var() -> bool:
    """Menü kurulu mu (yeni alt menü ya da eski tek komutlu yapı; eskisi yenilemede alt menüye geçer)."""
    import winreg
    for a in (r"\shell\zsec\command", r"\command"):
        try:
            winreg.CloseKey(winreg.OpenKey(winreg.HKEY_CURRENT_USER, ANAHTAR + a))
            return True
        except OSError:
            pass
    return False


def _sil_agac(kok: str):
    """HKCU altındaki anahtarı alt anahtarlarıyla siler (yoksa sessiz)."""
    import winreg
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, kok) as k:
            alt = []
            while True:
                try:
                    alt.append(winreg.EnumKey(k, len(alt)))
                except OSError as e:
                    if getattr(e, "winerror", 0) != 259:  # ERROR_NO_MORE_ITEMS dışı (erişim vb.) yutulmaz
                        raise
                    break
    except FileNotFoundError:
        return
    for a in alt:
        _sil_agac(kok + "\\" + a)
    try:
        winreg.DeleteKey(winreg.HKEY_CURRENT_USER, kok)
    except FileNotFoundError:
        pass


def _yaz(yol: str, degerler: dict, cmd: str | None = None):
    import winreg
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, yol) as k:
        for ad, v in degerler.items():
            winreg.SetValueEx(k, ad, 0, winreg.REG_DWORD if isinstance(v, int) else winreg.REG_SZ, v)
    if cmd is not None:
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, yol + r"\command") as k:
            winreg.SetValueEx(k, "", 0, winreg.REG_SZ, cmd)


SAGTIK_KILIT = threading.Lock()  # Helm içinde: anahtar (aç/kapa) ile eşleşme kancası aynı anda yazmasın


def sagtik_kur():
    with SAGTIK_KILIT:
        _sagtik_kur()


def _sagtik_kur():
    """Eski menüde (Daha fazla seçenek) alt menü: Wake ▸ her eşleşmiş cihaz (doğrudan gönderir) ── Alıcı seç…
    Yalnız HKCU. Alt öğeler Wake\\shell altında, ada göre sıralı (c00.., zsec en sonda). Her kurulum ağacı baştan yazar."""
    for a in (ANAHTAR, ANAHTAR_K):
        _sil_agac(a)  # eski tek komutlu yapı ve eski cihazlar gitsin
        _yaz(a, {"MUIVerb": "Wake", "Icon": str(KOK / "helm.ico"), "SubCommands": "", "MultiSelectModel": "Player"})
        n = 0
        for c in cihazlar():
            if not CIHAZ_ID.fullmatch(str(c.get("id", ""))):
                continue  # komut satırına yalnız güvenli kimlik girer
            _yaz(fr"{a}\shell\c{n:02d}", {"MUIVerb": menu_ad(c.get("ad")), "Icon": ikon(c.get("tur", "")),
                                         "MultiSelectModel": "Player"}, komut("--cihaz", c["id"], "--gonder"))
            n += 1
        _yaz(fr"{a}\shell\zsec", {"MUIVerb": "Alıcı seç…", "MultiSelectModel": "Player", "CommandFlags": 0x20 if n else 0},
             komut("--gonder"))  # 0x20: ECF_SEPARATORBEFORE


def sagtik_yenile():
    """Eşleşme değişti / Helm açıldı: menü kuruluysa cihaz listesini yeniden yazar."""
    try:
        with SAGTIK_KILIT:
            if sagtik_var():
                _sagtik_kur()
    except OSError as e:
        g = sys.modules.get("goz")
        g and g.kayit("wake: sağ tık yenilenemedi:", e)


def sagtik_kaldir():
    with SAGTIK_KILIT:
        for a in (ANAHTAR, ANAHTAR_K):
            _sil_agac(a)


def spool_ekle(yollar, cihaz: str | None = None):
    """Sıra satırı: "yol" (Alıcı seç…) ya da "cihaz<TAB>yol" (doğrudan gönder; TAB Windows yolunda olamaz)."""
    on = f"{cihaz}\t" if cihaz else ""
    with open(SPOOL, "a", encoding="utf-8") as f:
        for y in yollar:
            f.write(on + str(Path(y).resolve()) + "\n")


def tek_ad() -> str:
    """Helm'in tek örnek adı (helm.TEK_AD ile aynı kural; sağ tık kipi helm'i yüklemez)."""
    p = int(os.environ.get("GOZ_PORT", 8787))
    return r"Local\moorline.goz" + ("" if p == 8787 else f".{p}")


def sagtik_gonder(yollar, cihaz: str | None = None):
    """Sağ tık: yol sıraya; Helm açıksa olayla haber ver, kapalıysa Helm'i --wake ile başlat. cihaz varsa pencere
    açılmadan o cihaza gönderilir (köşede küçük hap), yoksa Gönder penceresi (Alıcı seç…).
    Explorer çoklu seçimde dosya başına bir süreç açar: hepsi aynı sıraya yazar, açılan tek Helm hepsini toplar."""
    spool_ekle(yollar, cihaz)
    k = ctypes.windll.kernel32
    k.OpenEventW.restype = k.CreateMutexW.restype = ctypes.c_void_p
    k.SetEvent.argtypes = k.CloseHandle.argtypes = [ctypes.c_void_p]
    ev = k.OpenEventW(0x0002, False, tek_ad() + ".wake")  # EVENT_MODIFY_STATE
    if ev:
        ctypes.windll.user32.AllowSetForegroundWindow(-1)  # pencere imlecin yanında öne gelebilsin
        k.SetEvent(ev)
        k.CloseHandle(ev)
        return
    ilk = k.CreateMutexW(None, False, tek_ad() + ".wake-baslat")
    if k.GetLastError() == 183:  # başka sağ tık süreci Helm'i zaten başlatıyor
        return
    subprocess.Popen([pythonw(), str(KOK / "helm.py"), "--wake"], cwd=KOK, close_fds=True)
    time.sleep(3)  # aynı seçimin diğer süreçleri bu sırada ikinci Helm açmasın
    k.CloseHandle(ilk)


# ---------- durum ----------

KILIT = threading.RLock()
D = {"giden": [], "gelen": [], "kural": {}, "son": []}   # öğeler yeniden eskiye; kural: ".heic" -> klasör
CANLI: dict = {}                 # id -> {"id","yon","ad","boy","alinan","bas"[, "klasor", "iptal"]}
BITEN: dict = {}                 # gelen X-Id -> yanıt (yineleme)
GELEN_HATA: dict = {}            # gelen id -> {"ad","boy","alinan","neden"} (Al penceresi gösterir)
YOKLAMA = [0.0]                  # telefonun son kuyruk sorusu (uygulama açık mı)
PENCERE: dict = {}               # açık küçük pencereler: "al" -> Kucuk, "g<n>" -> Kucuk
KANCA = {"gelen": None}          # Sayfa kurar: telefondan aktarım başlayınca Al penceresi


class Iptal(Exception):
    pass


def kaydet():
    t = KAYIT.with_suffix(".tmp")
    t.write_text(json.dumps(D, ensure_ascii=False), encoding="utf-8")
    os.replace(t, KAYIT)


def yukle():
    try:
        d = json.loads(KAYIT.read_text(encoding="utf-8"))
        D["giden"], D["gelen"] = d.get("giden", [])[:SON], d.get("gelen", [])[:SON]
        D["kural"], D["son"] = d.get("kural", {}), d.get("son", [])[:4]
    except (OSError, ValueError):
        pass
    for o in D["giden"]:
        if o["durum"] == "gidiyor":
            o["durum"] = "bekliyor"


def klasor_boy(p: Path) -> int:
    return sum(f.stat().st_size for f in p.rglob("*") if f.is_file() and not f.is_symlink())


def oge_yap(y) -> dict | None:
    """Gönderilecek yol → öğe. Klasör telefona zip olarak gider (anında üretilir, diske zip yazılmaz)."""
    p = Path(str(y).strip().strip('"'))
    if not str(y).strip():
        return None
    if p.is_file():
        return {"yol": str(p), "ad": p.name, "boy": p.stat().st_size}
    if p.is_dir():
        return {"yol": str(p), "ad": (p.name or "klasor") + ".zip", "boy": klasor_boy(p), "klasor": True}
    return None


def ekle(yollar) -> list:
    ids = []
    with KILIT:
        for y in yollar:
            o = oge_yap(y)
            if not o:
                continue
            o.update(id=uuid.uuid4().hex[:12], durum="bekliyor", zaman=time.time(), hiz=0)
            D["giden"].insert(0, o)
            ids.append(o["id"])
        del D["giden"][SON:]
        if ids:
            kaydet()
    return ids


def topla() -> list:
    """Sağ tıkın bıraktığı yollar (sıra boşalır). Yazan süreç dosyayı açık tutuyorsa taşıma başarısız: sonra denenir."""
    t = SPOOL.with_suffix(".alindi")
    if not t.exists():
        if not SPOOL.exists():
            return []
        try:
            os.replace(SPOOL, t)
        except OSError:
            return []
    try:
        l = [s for s in t.read_text(encoding="utf-8").splitlines() if s.strip()]
        t.unlink()
        return list(dict.fromkeys(l))
    except OSError:
        return []


def bul(oid: str):
    return next((o for o in D["giden"] if o["id"] == oid), None)


def bul_gelen(oid: str):
    return next((o for o in D["gelen"] if o["id"] == oid), None)


def _onb(p: Path, ek: str) -> Path:
    s = p.stat()
    import hashlib
    return ONB / (hashlib.sha1(f"{p}|{s.st_size}|{s.st_mtime_ns}".encode()).hexdigest()[:20] + ek)


def heic_jpeg(p: Path) -> Path | None:
    """HEIC/HEIF → JPEG (en uzun kenar 2048), Windows WIC ile; sonuç önbellekte. Codec yoksa None."""
    h = _onb(p, "-b.jpg")
    with CEVIR_KILIT:
        if not h.exists():
            ONB.mkdir(parents=True, exist_ok=True)
            t = h.with_suffix(".tmp")
            try:
                subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-STA", "-ExecutionPolicy", "Bypass", "-File",
                                str(Path(__file__).with_name("heic.ps1")), str(p), str(t), "2048"],
                               capture_output=True, timeout=60, creationflags=0x08000000)
                if t.exists() and t.stat().st_size:
                    os.replace(t, h)
            except (OSError, subprocess.SubprocessError):
                pass
            t.unlink(missing_ok=True)
    return h if h.exists() else None


def kucuk_resim(p: Path) -> Path | None:
    """Liste için 160 px kare küçük resim (resim türleri; HEIC önce JPEG'e çevrilir)."""
    k = _onb(p, "-k.jpg")
    if k.exists():
        return k
    kaynak = heic_jpeg(p) if p.suffix.lower() in HEIC else p
    if not kaynak:
        return None
    try:
        from PIL import Image, ImageOps
        with Image.open(kaynak) as im:
            im = ImageOps.exif_transpose(im).convert("RGB")
            im = ImageOps.fit(im, (160, 160))
            ONB.mkdir(parents=True, exist_ok=True)
            t = k.with_suffix(".tmp")
            im.save(t, "JPEG", quality=82)
            os.replace(t, k)
    except Exception:
        return None
    return k


def bul_her(oid: str):
    """Önizleme/seçenekler: gelen ya da giden öğe → (öğe, yön)."""
    o = bul_gelen(oid)
    if o:
        return o, "gelen"
    o = bul(oid)
    return (o, "giden") if o else (None, "")


def cop_kutusu(yol: str) -> bool:
    """Geri Dönüşüm Kutusu'na taşır (geri alınabilir silme)."""
    class Islem(ctypes.Structure):
        _fields_ = [("hwnd", ctypes.c_void_p), ("wFunc", ctypes.c_uint), ("pFrom", ctypes.c_wchar_p), ("pTo", ctypes.c_wchar_p),
                    ("fFlags", ctypes.c_ushort), ("fAnyOperationsAborted", ctypes.c_int), ("hNameMappings", ctypes.c_void_p),
                    ("lpszProgressTitle", ctypes.c_wchar_p)]
    # FO_DELETE; FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI. pFrom çift boş karakterle biter.
    s = Islem(None, 3, yol + "\0", None, 0x40 | 0x10 | 0x04 | 0x400, 0, None, None)
    return ctypes.windll.shell32.SHFileOperationW(ctypes.byref(s)) == 0 and not s.fAnyOperationsAborted


def mbs(boy, sn) -> float:
    return round(boy / max(sn, 1e-3) / 1e6, 1)


def hedef_klasor(ad: str) -> Path:
    """Gelen dosyanın klasörü: açık Al penceresinde seçilen > bu türün kuralı > İndirilenler\\Wake."""
    al = PENCERE.get("al")
    if al and al._klasor:
        return Path(al._klasor)
    k = D["kural"].get(os.path.splitext(ad)[1].lower())
    return Path(k) if k and Path(k).is_dir() else indirilenler()


class Parcali:
    """HTTP chunked yazıcı (1 MB tamponlu). zipfile buna yazar; alinan sayılır, iptal bakılır."""

    def __init__(self, w, c):
        self.w, self.c, self.t = w, c, bytearray()

    def write(self, b):
        if self.c.get("iptal"):
            raise Iptal
        self.t += b
        self.c["alinan"] += len(b)
        if len(self.t) >= PARCA:
            self.bas()
        return len(b)

    def bas(self):
        if self.t:
            self.w.write(b"%x\r\n" % len(self.t))
            self.w.write(self.t)
            self.w.write(b"\r\n")
            self.t = bytearray()

    def flush(self):
        pass

    def bitir(self):
        self.bas()
        self.w.write(b"0\r\n\r\n")


def zip_akit(kok: Path, out):
    """Klasörü sıkıştırmadan zip olarak akıtır (zip64 açık; diske geçici dosya yok). İçte üst klasör adı korunur."""
    import zipfile
    with zipfile.ZipFile(out, "w", zipfile.ZIP_STORED, allowZip64=True, strict_timestamps=False) as z:
        for p in sorted(kok.rglob("*")):
            if not p.is_file() or p.is_symlink():
                continue
            zi = zipfile.ZipInfo.from_file(p, (Path(kok.name) / p.relative_to(kok)).as_posix(), strict_timestamps=False)
            with open(p, "rb") as f, z.open(zi, "w") as d:
                while b := f.read(PARCA):
                    d.write(b)


# ---------- ağ ----------

class Isleyici(BaseHTTPRequestHandler):
    timeout = 60  # takılan bağlantı yarım dosyayla asılı kalmasın
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        pass

    def cevap(self, kod: int, govde: dict):
        b = json.dumps(govde, ensure_ascii=False).encode("utf-8")
        self.send_response(kod)
        if kod >= 400:  # gövde okunmamış olabilir: bağlantı yeniden kullanılmasın
            self.close_connection = True
            self.send_header("Connection", "close")
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def izin(self) -> bool:
        """Yerel ağ + Göz ağ anahtarı açık + Göz'le eşleşmiş cihaz. Eşleşme burada kurulmaz."""
        goz = sys.modules.get("goz")
        try:
            ip = ipaddress.ip_address(self.client_address[0])
            ip = getattr(ip, "ipv4_mapped", None) or ip
            yerel = ip.is_private or ip.is_loopback
        except ValueError:
            yerel = False
        if not yerel:
            return self.cevap(403, {"ok": False}) and False
        if goz and not goz.DINLEYICI.acik:
            return self.cevap(503, {"ok": False}) and False
        es = goz.ESLESME if goz else VERI / "eslesme.txt"
        beklenen = es.read_text(encoding="utf-8").strip() if es.exists() else ""
        if not beklenen or not hmac.compare_digest((self.headers.get("X-Cihaz") or "").strip().encode(), beklenen.encode()):
            if goz:
                goz.kayit("wake: eşleşmeyen cihaz reddedildi:", self.client_address[0])
            return self.cevap(403, {"ok": False}) and False
        if goz:
            goz.TELEFON.update(zaman=time.time(), ip=self.client_address[0])
        return True

    def do_GET(self):
        yol = self.path.split("?")[0]
        if yol.startswith("/wake/onizle/"):
            return self.onizle(yol.rsplit("/", 1)[1])
        if not (yol in ("/wake/durum", "/wake/kuyruk") or yol.startswith("/wake/dosya/")):
            return self.cevap(404, {"ok": False})
        if not self.izin():
            return
        if yol == "/wake/durum":
            goz = sys.modules.get("goz")
            return self.cevap(200, {"ad": goz.AD if goz else ""})
        if yol == "/wake/kuyruk":
            YOKLAMA[0] = time.time()
            with KILIT:
                # akış bitti ama "aldım" gelmediyse (uygulama kapandı) 2 dk sonra yeniden sunulur
                l = [{"id": o["id"], "ad": o["ad"], "boy": o["boy"]} for o in reversed(D["giden"]) if o["id"] not in CANLI
                     and (o["durum"] == "bekliyor" or o["durum"] == "gidiyor" and time.time() - o.get("bitis", 0) > 120)]
            return self.cevap(200, {"ogeler": l})
        self.gonder(yol.rsplit("/", 1)[1])

    def onizle(self, oid: str):
        """Helm sayfasının önizlemesi: yalnız 127.0.0.1 + jeton; gelen dosya Range destekli (video ileri sarılır)."""
        j = urllib.parse.parse_qs(urllib.parse.urlsplit(self.path).query).get("j", [""])[0]
        if self.client_address[0] not in ("127.0.0.1", "::1", "::ffff:127.0.0.1") or not hmac.compare_digest(j.encode(), JETON.encode()):
            return self.cevap(403, {"ok": False})
        with KILIT:
            o, _ = bul_her(oid)
        p = Path(o["yol"]) if o else None
        if not p or not p.is_file():
            return self.cevap(404, {"ok": False})
        if "k=1" in self.path.split("?", 1)[1]:
            p = kucuk_resim(p) if p.suffix.lower() in FOTO | HEIC else None
        elif p.suffix.lower() in HEIC:
            p = heic_jpeg(p)
        if not p:
            return self.cevap(404, {"ok": False})
        boy = p.stat().st_size
        a, b = 0, boy - 1
        m = re.fullmatch(r"bytes=(\d*)-(\d*)", (self.headers.get("Range") or "").strip())
        parca = bool(m and (m[1] or m[2]))
        if parca:
            a, b = (int(m[1]), min(int(m[2]), boy - 1) if m[2] else boy - 1) if m[1] else (max(0, boy - int(m[2])), boy - 1)
            if a > b:
                return self.cevap(416, {"ok": False})
        self.send_response(206 if parca else 200)
        self.send_header("Content-Type", mimetypes.guess_type(p.name)[0] or "application/octet-stream")
        self.send_header("Content-Length", str(b - a + 1))
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Cache-Control", "no-store")
        if parca:
            self.send_header("Content-Range", f"bytes {a}-{b}/{boy}")
        self.end_headers()
        try:
            with open(p, "rb") as f:
                f.seek(a)
                kalan = b - a + 1
                while kalan > 0 and (v := f.read(min(PARCA, kalan))):
                    self.wfile.write(v)
                    kalan -= len(v)
        except OSError:  # video öğesi akışı keser (ileri sarma): olağan
            self.close_connection = True

    def gonder(self, oid: str):
        with KILIT:
            o = bul(oid)
            if not o or o["durum"] in ("gitti", "hata") or oid in CANLI:
                return self.cevap(404 if not o else 409, {"ok": False})
            f, klasor = None, bool(o.get("klasor"))
            if klasor and not Path(o["yol"]).is_dir() or not klasor and not Path(o["yol"]).is_file():
                o.update(durum="hata", neden="Dosya yok")
                kaydet()
                return self.cevap(410, {"ok": False})
            if not klasor:
                try:
                    f = open(o["yol"], "rb")
                except OSError:
                    o.update(durum="hata", neden="Dosya açılmadı")
                    kaydet()
                    return self.cevap(410, {"ok": False})
            boy = o["boy"] if klasor else os.fstat(f.fileno()).st_size
            c = CANLI[oid] = {"id": oid, "yon": "giden", "ad": o["ad"], "boy": boy, "alinan": 0, "bas": time.time()}
            o["durum"], o["boy"] = "gidiyor", boy
        neden = ""
        try:
            self.send_response(200)
            self.send_header("Content-Type", "application/zip" if klasor else "application/octet-stream")
            self.send_header("X-Ad", urllib.parse.quote(o["ad"]))
            if klasor:
                self.send_header("Transfer-Encoding", "chunked")
                self.end_headers()
                p = Parcali(self.wfile, c)
                zip_akit(Path(o["yol"]), p)
                p.bitir()
                ok = True
            else:
                self.send_header("Content-Length", str(boy))
                self.end_headers()
                with f:
                    while b := f.read(PARCA):
                        if c.get("iptal"):
                            raise Iptal
                        self.wfile.write(b)
                        c["alinan"] += len(b)
                ok = c["alinan"] == boy
                neden = "" if ok else "Dosya değişti"
        except Iptal:
            ok, neden = False, "iptal"
            self.close_connection = True
        except OSError:
            ok, neden = False, "Bağlantı koptu"
            self.close_connection = True
        finally:
            if f:
                f.close()
        with KILIT:
            CANLI.pop(oid, None)
            if neden == "iptal":
                D["giden"] = [x for x in D["giden"] if x["id"] != oid]
            elif o["durum"] == "gidiyor":  # aldim gelene dek "gidiyor"; kesildiyse hata (Yeniden dene)
                if ok:
                    o["hiz"], o["bitis"] = mbs(c["alinan"], time.time() - c["bas"]), time.time()
                else:
                    o.update(durum="hata", neden=neden)
            kaydet()

    def do_POST(self):
        yol = self.path.split("?")[0]
        if yol == "/wake/al":
            return self.al()
        m = re.fullmatch(r"/wake/aldim/([0-9a-f]{12})", yol)
        if not m:
            return self.cevap(404, {"ok": False})
        if not self.izin():
            return
        with KILIT:
            o = bul(m.group(1))
            if o:
                o["durum"], o["zaman"] = "gitti", time.time()
                kaydet()
        self.cevap(200 if o else 404, {"ok": bool(o)})

    def al(self):
        if not self.izin():
            return
        oid = re.sub(r"[^A-Za-z0-9-]", "", self.headers.get("X-Id") or "")[:64] or uuid.uuid4().hex
        try:
            boy = int(self.headers.get("Content-Length"))
            if boy < 0:
                raise ValueError
        except (TypeError, ValueError):
            return self.cevap(411, {"ok": False})
        ad, alt = ad_temizle(self.headers.get("X-Ad")), alt_klasor(self.headers.get("X-Klasor"))
        with KILIT:
            if oid in BITEN:
                return self.cevap(200, BITEN[oid])
            mesgul = oid in CANLI
            if not mesgul:
                GELEN_HATA.pop(oid, None)
                c = CANLI[oid] = {"id": oid, "yon": "gelen", "ad": ad, "boy": boy, "alinan": 0, "bas": time.time(),
                                  "klasor": str(hedef_klasor(ad)), "alt": str(alt)}
        if mesgul:
            return self.cevap(409, {"ok": False})
        if KANCA["gelen"]:
            threading.Thread(target=KANCA["gelen"], args=(oid,), daemon=True).start()
        hedef = Path(c["klasor"]) / alt
        yarim = hedef / f".wake-{oid}.yarim"
        neden = "Bağlantı koptu"
        try:
            hedef.mkdir(parents=True, exist_ok=True)
            if shutil.disk_usage(hedef).free < boy + (64 << 20):
                neden = "Yer yok"
                return self.cevap(507, {"ok": False})
            with open(yarim, "wb") as f:
                kalan, tampon = boy, bytearray(PARCA)
                g = memoryview(tampon)
                while kalan:
                    if c.get("iptal"):
                        neden = "iptal"
                        raise ConnectionError("iptal")
                    n = self.rfile.readinto(g[:min(PARCA, kalan)])
                    if not n:
                        raise ConnectionError("kesildi")
                    f.write(g[:n])
                    kalan -= n
                    c["alinan"] += n
            with KILIT:  # pencereden klasör değiştiyse son yer orası
                son_klasor = Path(c["klasor"]) / alt
            son = yerlestir(yarim, c["ad"], son_klasor)
            neden = ""
        except (OSError, ConnectionError) as e:
            yarim.unlink(missing_ok=True)
            self.close_connection = True
            goz = sys.modules.get("goz")
            if goz:
                goz.kayit("wake: yarım kaldı, silindi:", c["ad"], c["alinan"], "/", boy, e)
            try:
                self.cevap(400, {"ok": False})
            except OSError:
                pass
            return
        finally:
            with KILIT:  # CANLI'den çıkış ve BITEN aynı kilitte: aradaki anda aynı X-Id ikinci dosya açamaz
                CANLI.pop(oid, None)
                if neden:
                    GELEN_HATA[oid] = {"ad": ad, "boy": boy, "alinan": c["alinan"], "neden": neden, "klasor": c["klasor"]}
                else:
                    y = BITEN[oid] = {"ok": True, "ad": son.name}
                    D["gelen"].insert(0, {"id": oid, "ad": son.name, "yol": str(son), "boy": boy, "zaman": time.time(),
                                          "hiz": mbs(boy, time.time() - c["bas"])})
                    del D["gelen"][SON:]
                    kaydet()
        self.cevap(200, y)


class Sunucu(ThreadingHTTPServer):
    allow_reuse_address = False
    daemon_threads = True

    def server_bind(self):
        import socket
        if hasattr(socket, "SO_EXCLUSIVEADDRUSE"):
            self.socket.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
        super().server_bind()


def port() -> int:
    goz = sys.modules.get("goz")
    gp = goz.PORT if goz else 8787
    return int(os.environ.get("WAKE_PORT") or (8791 if gp == 8787 else gp + 2))


# ---------- ekran (küçük pencerelerin yeri) ----------

def _alan(nokta=None):
    """(imleç x, y, çalışma alanı sol, üst, sağ, alt): fiziksel piksel. nokta yoksa imlecin olduğu ekran."""
    from ctypes import wintypes
    u = ctypes.windll.user32

    class MI(ctypes.Structure):
        _fields_ = [("cbSize", wintypes.DWORD), ("rcMonitor", wintypes.RECT), ("rcWork", wintypes.RECT), ("dwFlags", wintypes.DWORD)]

    pt = wintypes.POINT()
    if nokta is None:
        u.GetCursorPos(ctypes.byref(pt))
    else:
        pt.x, pt.y = nokta
    u.MonitorFromPoint.restype = ctypes.c_void_p
    u.MonitorFromPoint.argtypes = [wintypes.POINT, wintypes.DWORD]
    u.GetMonitorInfoW.argtypes = [ctypes.c_void_p, ctypes.POINTER(MI)]
    mi = MI()
    mi.cbSize = ctypes.sizeof(MI)
    u.GetMonitorInfoW(u.MonitorFromPoint(pt, 2), ctypes.byref(mi))  # en yakın ekran ((0,0) hep birincilde)
    r = mi.rcWork
    return pt.x, pt.y, r.left, r.top, r.right, r.bottom


def olcek() -> float:
    try:
        return ctypes.windll.user32.GetDpiForSystem() / 96
    except Exception:
        return 1.0


def yer(kip: str, w: int, h: int, s: float | None = None, imlec=None) -> tuple:
    """Mantıksal (s ile çarpılınca fiziksel) sol üst. Gönder: imlecin sağ altı (ekrana sığdırılır); Al: birincil ekranın
    sağ altı. s: pencerenin kendi ölçeği (GetDpiForWindow); yoksa sistem ölçeği (pencere açılınca düzeltilir)."""
    s = s or olcek()
    if kip == "gonder":
        x, y, l, t, r, b = _alan(imlec)
        x, y = x + int(14 * s), y + int(10 * s)
    else:
        _, _, l, t, r, b = _alan((0, 0))
        x, y = r, b
    m = int(16 * s)
    x = max(l + m, min(x, r - int(w * s) - m))
    y = max(t + m, min(y, b - int(h * s) - m))
    return int(x / s), int(y / s)


def tam_ekran() -> bool:
    """Tam ekran oyun / sunum / meşgul (QUNS_BUSY, D3D tam ekran, sunum kipi): Al penceresi öne çıkmaz."""
    try:
        s = ctypes.c_int()
        ctypes.windll.shell32.SHQueryUserNotificationState(ctypes.byref(s))
        return s.value in (2, 3, 4)
    except Exception:
        return False


ONIZ: dict = {}


def onizleme(yol: str) -> str:
    """Resim dosyası için 72 px JPEG data URL (yoksa "")."""
    if yol in ONIZ:
        return ONIZ[yol]
    v = ""
    try:
        p = Path(yol)
        if p.suffix.lower() in FOTO and p.stat().st_size < 60 << 20:
            import base64, io
            from PIL import Image
            with Image.open(p) as im:
                im.thumbnail((144, 144))
                b = io.BytesIO()
                im.convert("RGB").save(b, "JPEG", quality=78)
            v = "data:image/jpeg;base64," + base64.b64encode(b.getvalue()).decode()
    except Exception:
        v = ""
    ONIZ[yol] = v
    return v


# ---------- küçük pencere (Gönder / Al) ----------

KW, KH, PW, PH = 360, 420, 240, 52   # Al penceresi ve hap (mantıksal px)
GW, GH = 600, 360                    # Gönder: iki sütun (solda dosya, sağda Kime + alıcılar)
SAYAC = [0]


class Kucuk:
    """Bir küçük pencerenin arka ucu (js_api). Veri tek yerde: D/CANLI; pencere yalnız kendi id'lerini izler.
    Pencere yoksa (deneme betiği) aynı nesne pencere açmadan çalışır."""

    def __init__(self, kip: str, yollar=(), cihaz: str | None = None):
        self._kip, self._taslak, self._ids = kip, [], []
        self._klasor = None            # Al: kullanıcının seçtiği klasör (bu oturumdaki dosyalar oraya)
        self._dogrudan = cihaz         # sağ tık ▸ cihaz: pencere yok, sağ altta hap; tıklayınca büyür
        self._cihaz = None             # gönderilen cihaz
        self._kose = "al" if kip == "al" or cihaz else "gonder"   # yer: sağ alt / imlecin yanı
        self._w, self._pil, self._bas, self._bit = None, bool(cihaz), 0.0, 0.0
        SAYAC[0] += 1
        self._anahtar = "al" if kip == "al" else f"g{SAYAC[0]}"
        self._ekle_yol(yollar)

    # --- iç ---
    def _ekle_yol(self, yollar):
        var = {t["yol"] for t in self._taslak}
        for y in yollar:
            o = oge_yap(y)
            if o and o["yol"] not in var:
                self._taslak.append(o)
                var.add(o["yol"])

    def _ac(self):
        """Pencereyi açar (Helm çalışıyorsa). Gönder imlecin yanında ve odakla; Al sağ altta, odak çalmadan."""
        PENCERE[self._anahtar] = self
        helm = sys.modules.get("helm")
        if not (helm and getattr(helm, "P", {}).get("p")):
            return
        import webview
        a = helm.ayar_oku()
        tema = os.environ.get("GOZ_TEMA") or a.get("tema") or "sistem"
        self._imlec = _alan()[:2]  # sağ tık anındaki imleç
        w, h = self._boyut()
        x, y = yer(self._kose, w, h, imlec=self._imlec)
        al = self._kose == "al"   # Al ve doğrudan gönderim: köşede, odak çalmadan
        sessiz = al and tam_ekran()
        url = f"{KOK / 'helm' / 'wake-kucuk.html'}?kip={self._kip}&tema={tema}"
        # Al gizli açılır, sayfa yüklenince etkinleştirmeden gösterilir: pywebview'ün Show()'u ve focus=False'u odağı
        # yine de alıyor (denendi). Tam ekran oyun/sunumda hep üstte de olmaz, köşede bekler.
        self._sessiz = sessiz
        self._w = webview.create_window("Wake", url, js_api=self, width=w, height=h, x=x, y=y, hidden=al,
                                        frameless=True, easy_drag=False, resizable=False, on_top=not sessiz, min_size=(PW, PH),
                                        focus=not al, background_color="#0B0C0E" if tema != "acik" else "#F6F7F9")
        self._w.events.closed += self._kapandi
        self._w.events.shown += self._gosterildi
        if al:
            self._w.events.loaded += self._goster_sessiz

    def _boyut(self) -> tuple:
        return (PW, PH) if self._pil else (KW, KH) if self._kip == "al" else (GW, GH)

    def _hwnd(self) -> int:
        return int(self._w.native.Handle.ToInt64()) if self._w and self._w.native else 0

    def _gosterildi(self):
        if self._kose == "gonder":
            self._konum(*self._boyut())
        try:  # Windows 11: çerçevesiz pencereye yuvarlak köşe (DWMWA_WINDOW_CORNER_PREFERENCE = yuvarlak)
            ctypes.windll.dwmapi.DwmSetWindowAttribute(ctypes.c_void_p(self._hwnd()), 33, ctypes.byref(ctypes.c_int(2)), 4)
        except Exception:
            pass

    def _goster_sessiz(self):
        if self._kose == "al" and self._w and not getattr(self, "_gosterdi", False):
            self._gosterdi = True
            self._konum(*self._boyut())
            u, h = ctypes.windll.user32, self._hwnd()
            u.ShowWindow(ctypes.c_void_p(h), 4)  # SW_SHOWNOACTIVATE
            # HWND_TOPMOST (sessizken HWND_TOP değil, olduğu yerde), SWP_NOMOVE|NOSIZE|NOACTIVATE|SHOWWINDOW
            u.SetWindowPos(ctypes.c_void_p(h), ctypes.c_void_p(0 if self._sessiz else -1), 0, 0, 0, 0, 0x53 | (4 if self._sessiz else 0))

    def _konum(self, w: int, h: int):
        """Boyut + yer fiziksel pikselde, pencerenin kendi ölçeğiyle, etkinleştirmeden (pywebview resize/move pencereyi
        öne alıp odaklar; açılış yeri de sistem ölçeğiyle hesaplandığından burada düzeltilir)."""
        h_ = self._hwnd()
        if not h_:
            return
        s = ctypes.windll.user32.GetDpiForWindow(ctypes.c_void_p(h_)) / 96 or olcek()
        x, y = yer(self._kose, w, h, s, getattr(self, "_imlec", None))
        ctypes.windll.user32.SetWindowPos(ctypes.c_void_p(h_), None, int(x * s), int(y * s), int(w * s), int(h * s), 0x14)

    def _kapandi(self):
        if PENCERE.get(self._anahtar) is self:
            PENCERE.pop(self._anahtar, None)
        self._w = None

    def _ogeler(self) -> list:
        s = time.time()
        if self._kip == "gonder" and not self._ids:
            return [{"id": "", "ad": t["ad"], "boy": t["boy"], "alinan": 0, "durum": "hazir", "klasor": bool(t.get("klasor")),
                     "onz": onizleme(t["yol"])} for t in self._taslak]
        l = []
        for oid in self._ids:
            c = CANLI.get(oid)
            if self._kip == "gonder":
                o = bul(oid)
                if not o:
                    continue  # vazgeçildi
                d = "gidiyor" if c else {"gitti": "tamam"}.get(o["durum"], o["durum"])
                if d == "gidiyor" and not c:
                    d = "kaydediliyor"  # akış bitti, telefonun "aldım"ı bekleniyor
                l.append({"id": oid, "ad": o["ad"], "boy": o["boy"], "alinan": c["alinan"] if c else (o["boy"] if d in ("tamam", "kaydediliyor") else 0),
                          "durum": d, "neden": o.get("neden", ""), "hiz": mbs(c["alinan"], s - c["bas"]) if c else o.get("hiz", 0),
                          "klasor": bool(o.get("klasor")), "onz": onizleme(o["yol"])})
            else:
                if c:
                    l.append({"id": oid, "ad": c["ad"], "boy": c["boy"], "alinan": c["alinan"], "durum": "iniyor",
                              "hiz": mbs(c["alinan"], s - c["bas"]), "klasor": False, "onz": ""})
                elif (o := bul_gelen(oid)):
                    l.append({"id": oid, "ad": o["ad"], "boy": o["boy"], "alinan": o["boy"], "durum": "tamam",
                              "hiz": o.get("hiz", 0), "klasor": False, "onz": onizleme(o["yol"])})
                elif (e := GELEN_HATA.get(oid)) and e["neden"] != "iptal":
                    l.append({"id": oid, "ad": e["ad"], "boy": e["boy"], "alinan": e["alinan"], "durum": "hata",
                              "neden": e["neden"], "hiz": 0, "klasor": False, "onz": ""})
        return l

    # --- arayüz (JS) ---
    def durum(self) -> dict:
        with KILIT:
            l = self._ogeler()
            canli = [o for o in l if o["durum"] in ("gidiyor", "iniyor", "bekliyor", "kaydediliyor")]
            hata = [o for o in l if o["durum"] == "hata"]
            hal = "hazir" if self._kip == "gonder" and not self._ids else "aktarim" if canli else "hata" if hata else "bitti"
            if hal == "bitti" and not self._bit:
                self._bit = time.time()
            toplam = sum(o["boy"] for o in l)
            biten = sum(min(o["alinan"], o["boy"]) for o in l)
            hiz = sum(o["hiz"] for o in l if o["durum"] in ("gidiyor", "iniyor"))
            uzlar = sorted({os.path.splitext(o["ad"])[1].lower() for o in l if os.path.splitext(o["ad"])[1]})
            klasor = self._klasor or (CANLI.get(self._ids[0], {}).get("klasor") if self._ids else None) or (
                str(Path(bul_gelen(self._ids[0])["yol"]).parent) if self._ids and bul_gelen(self._ids[0]) else None)
            klasor = klasor or str(indirilenler())
            cihaz = [c | {"cevrim": time.time() - YOKLAMA[0] < 8} for c in cihazlar()]
            return {"kip": self._kip, "hal": hal, "pil": self._pil, "ogeler": l, "toplam": toplam, "biten": biten,
                    "hiz": round(hiz, 1), "kalan": int((toplam - biten) / (hiz * 1e6)) + 1 if hiz > 0 else None,
                    "sure": round((self._bit or time.time()) - self._bas, 1) if self._bas else 0,
                    "cihazlar": cihaz, "alici": next((c for c in cihaz if c["id"] == self._cihaz), None),
                    "dogrudan": bool(self._dogrudan), "klasor": klasor, "klasor_kisa": kisa(klasor),
                    "secenek": [{"yol": k, "ad": kisa(k)} for k in dict.fromkeys([str(indirilenler()), *D["son"]])],
                    "turler": [u[1:].upper() for u in uzlar],
                    "kural": bool(uzlar) and all(D["kural"].get(u) == klasor for u in uzlar)}

    def gonder(self, cihaz: str = "iphone") -> dict:
        """Alıcıya tıklandı: dosyalar kuyruğa (telefon kuyruktan çeker). Bilinmeyen cihaz: bir şey olmaz."""
        if not self._ids and self._taslak and any(c["id"] == cihaz for c in cihazlar()):
            self._cihaz = cihaz
            self._ids = ekle([t["yol"] for t in self._taslak])
            self._bas = time.time()
        return self.durum()

    def vazgec(self) -> dict:
        with KILIT:
            for oid in self._ids:
                if oid in CANLI:
                    CANLI[oid]["iptal"] = True
            if self._kip == "gonder":
                D["giden"] = [o for o in D["giden"] if not (o["id"] in self._ids and o["durum"] == "bekliyor")]
                kaydet()
        return self.durum()

    def yeniden(self) -> dict:
        with KILIT:
            for oid in self._ids:
                o = bul(oid)
                if o and o["durum"] == "hata":
                    o.update(durum="bekliyor", neden="")
            self._bit = 0.0
            kaydet()
        return self.durum()

    def klasor_sec(self, yol: str | None = None) -> dict:
        """Al: bu oturumun klasörü. yol yoksa klasör seçme kutusu. Süren aktarım bitince oraya, bitmiş dosya hemen taşınır.
        Tür kuralı açıksa o da yeni klasöre geçer."""
        if not yol:
            import webview
            tur = webview.FileDialog.FOLDER if hasattr(webview, "FileDialog") else webview.FOLDER_DIALOG
            r = self._w.create_file_dialog(tur, directory=self.durum()["klasor"]) if self._w else None
            yol = (r[0] if isinstance(r, (list, tuple)) else r) if r else None
            if not yol:
                return self.durum()
        k = Path(yol)
        with KILIT:
            kural = self.durum()["kural"]
            self._klasor = str(k)
            for oid in self._ids:
                if oid in CANLI:
                    CANLI[oid]["klasor"] = str(k)
                elif (o := bul_gelen(oid)) and Path(o["yol"]).exists() and Path(o["yol"]).parent != k:
                    try:
                        y = yerlestir(Path(o["yol"]), o["ad"], k)
                        o.update(yol=str(y), ad=y.name)
                    except OSError as e:
                        g = sys.modules.get("goz")
                        g and g.kayit("wake: taşınamadı:", o["ad"], e)
            if str(k) != str(indirilenler()):
                D["son"] = [str(k), *[s for s in D["son"] if s != str(k)]][:4]
            if kural:
                for u in self.durum()["turler"]:
                    D["kural"]["." + u.lower()] = str(k)
            kaydet()
        return self.durum()

    def kural(self, acik: bool) -> dict:
        """Bu türü (oturumdaki uzantılar) hep şimdiki klasöre kaydet / kuralı kaldır."""
        with KILIT:
            d = self.durum()
            for u in d["turler"]:
                if acik:
                    D["kural"]["." + u.lower()] = d["klasor"]
                else:
                    D["kural"].pop("." + u.lower(), None)
            kaydet()
        return self.durum()

    def dosya_ac(self) -> bool:
        o = next((bul_gelen(i) for i in self._ids if bul_gelen(i)), None)
        if o and Path(o["yol"]).exists():
            os.startfile(o["yol"])
            return True
        return False

    def klasor_ac(self) -> bool:
        o = next((bul_gelen(i) for i in self._ids if bul_gelen(i)), None)
        if o and Path(o["yol"]).exists():
            subprocess.Popen(["explorer", "/select,", o["yol"]])
            return True
        k = Path(self.durum()["klasor"])
        k.mkdir(parents=True, exist_ok=True)
        os.startfile(k)
        return True

    def kucul(self) -> bool:
        """10 sn dokunulmadı: sağ altta küçük hap (aktarım sürer)."""
        self._pil = True
        self._konum(PW, PH)
        return True

    def buyut(self) -> bool:
        self._pil = False
        self._konum(*self._boyut())
        return True

    def kapat(self) -> bool:
        w = self._w
        self._kapandi()
        if w:
            threading.Thread(target=w.destroy, daemon=True).start()
        return True


# ---------- Helm sayfası ----------

class Sayfa:
    """Helm açılışında bir kez kurulur; genel metotlar köprüye açılır."""

    def __init__(self):
        import goz
        self._goz = goz
        yukle()
        for y in indirilenler().glob(".wake-*.yarim"):  # önceki oturumdan kalan yarımlar (iş yokken)
            y.unlink(missing_ok=True)
        self._s, self._hata, self._bagli = None, "", False
        try:
            self._s = Sunucu(("127.0.0.1" if goz.DENEME else "0.0.0.0", port()), Isleyici)
            threading.Thread(target=self._s.serve_forever, daemon=True).start()
            goz.kayit("wake: dinliyor", port())
        except OSError as e:
            self._hata = f"{port()} kullanımda"
            goz.kayit("wake: açılamadı:", e)
        KANCA["gelen"] = self.gelen_basladi
        if "helm" in sys.modules and not goz.DENEME:  # Helm açılışı + eşleşme değişince sağ tık cihaz listesi güncellenir
            goz.ESLESME_DEGISTI.append(sagtik_yenile)
            threading.Thread(target=sagtik_yenile, daemon=True).start()
        if "helm" in sys.modules:  # yalnız Helm içinde: sağ tık olayını bekle (deneme betiği gerçek Helm'in olayını almasın)
            threading.Thread(target=self._sagtik_bekle, daemon=True).start()

    # --- küçük pencereler (köprüye açık değil: _ ile) ---
    def _sagtik_bekle(self):
        k = ctypes.windll.kernel32
        k.CreateEventW.restype = ctypes.c_void_p
        k.WaitForSingleObject.argtypes = [ctypes.c_void_p, ctypes.c_uint32]
        h = k.CreateEventW(None, False, False, tek_ad() + ".wake")
        if "--wake" in sys.argv:  # sağ tık Helm'i bu iş için başlattı: sıradakileri hemen göster
            self.sagtik_geldi()
        while h and k.WaitForSingleObject(h, 0xFFFFFFFF) == 0:
            self.sagtik_geldi()

    def sagtik_geldi(self):
        """Sağ tıkla gelen yollar: açık ve henüz gönderilmemiş Gönder penceresine eklenir, yoksa yeni pencere."""
        time.sleep(.35)  # çoklu seçimde dosya başına bir süreç: hepsi sıraya yazsın
        helm = sys.modules.get("helm")
        for _ in range(100):  # --wake açılışı: ana pencere nesnesi kurulana dek (pencere ona bağlı açılır)
            if not helm or helm.P.get("p"):
                break
            time.sleep(.1)
        yollar, dogrudan = [], {}
        bilinen = {c["id"] for c in cihazlar()}
        for s in topla():
            c, ayr, y = s.partition("\t")
            if not ayr:
                c, y = "", s
            elif "\t" in y:
                continue  # bozuk satır
            if c and c in bilinen:
                dogrudan.setdefault(c, []).append(y)
            else:
                yollar.append(y)  # cihaz yok / eşleşme silinmiş: Alıcı seç penceresi
        for c, l in dogrudan.items():
            self._dogrudan_gonder(c, l)
        if not yollar:
            return
        acik = next((p for p in PENCERE.values() if p._kip == "gonder" and not p._ids and p._w), None)
        if acik:
            acik._ekle_yol(yollar)
            try:
                acik._w.restore()
                acik._w.show()
            except Exception:
                pass
            return
        Kucuk("gonder", yollar)._ac()

    def _dogrudan_gonder(self, cihaz: str, yollar):
        """Sağ tık ▸ cihaz: pencere açmadan kuyruğa; sağ altta hap ilerlemeyi gösterir. Aynı cihaza süren hap varsa ona eklenir."""
        with KILIT:
            acik = next((p for p in PENCERE.values() if p._dogrudan == cihaz and p.durum()["hal"] == "aktarim"), None)
            if acik:
                acik._ekle_yol(yollar)
                acik._ids += ekle(yollar)
                return
        k = Kucuk("gonder", yollar, cihaz)
        k.gonder(cihaz)
        k._bas = time.time()
        if k._ids:
            k._ac()

    def gelen_basladi(self, oid: str):
        """Telefondan aktarım başladı: açık Al penceresine eklenir, yoksa sağ altta açılır (odak çalmaz)."""
        with KILIT:
            al = PENCERE.get("al")
            yeni = al is None
            if yeni:
                al = Kucuk("al")
                PENCERE["al"] = al
                al._bas = time.time()
            if oid not in al._ids:
                al._ids.append(oid)
            al._bit = 0.0
        if yeni:
            al._ac()

    def durum(self) -> dict:
        simdi = time.time()
        with KILIT:
            canli = [{k: v for k, v in c.items() if k not in ("klasor", "iptal", "alt")} | {"hiz": mbs(c["alinan"], simdi - c["bas"])}
                     for c in CANLI.values()]
            giden = [{k: v for k, v in o.items() if k != "yol"} for o in D["giden"][:30]]
            gelen = [{k: v for k, v in o.items() if k != "yol"} for o in D["gelen"][:30]]
        return {"acik": bool(self._s) and self._goz.DINLEYICI.acik, "hata": self._hata, "port": port(),
                "klasor": str(indirilenler()), "giden": giden, "gelen": gelen, "canli": canli,
                "uygulama": simdi - YOKLAMA[0] < 8, "sagtik": sagtik_var(), "simdi": simdi,
                "onizle": f"http://127.0.0.1:{port()}/wake/onizle/", "jeton": JETON,
                "eslesme": {"var": self._goz.ESLESME.exists(), "zaman": self._goz.TELEFON.get("zaman")}}

    def ekle(self, yollar) -> dict:
        ekle(yollar or [])
        return self.durum()

    def sec(self) -> dict:
        import helm, webview
        w = helm.P.get("p")
        tur = webview.FileDialog.OPEN if hasattr(webview, "FileDialog") else webview.OPEN_DIALOG
        r = w.create_file_dialog(tur, allow_multiple=True) if w else None
        return self.ekle(list(r or []))

    def bagla(self) -> bool:
        """Bırak kartına sürüklenen dosyaların (ve klasörlerin) tam yolu yalnız pywebview'ün DOM olayıyla gelir."""
        if self._bagli:
            return True
        try:
            import helm
            from webview.dom import DOMEventHandler
            el = helm.P["p"].dom.get_element('.sayfa[data-sayfa="wake"] .w-birak')
            el.events.drop += DOMEventHandler(lambda e: ekle(
                f.get("pywebviewFullPath") for f in e.get("dataTransfer", {}).get("files", [])), True, True)
            self._bagli = True
        except Exception as e:
            self._goz.kayit("wake: bırakma bağlanamadı:", e)
        return self._bagli

    def iptal(self, oid: str) -> dict:
        with KILIT:
            if oid in CANLI:
                CANLI[oid]["iptal"] = True
            D["giden"] = [o for o in D["giden"] if not (o["id"] == oid and o["durum"] in ("bekliyor", "hata"))]
            kaydet()
        return self.durum()

    def yeniden(self, oid: str) -> dict:
        with KILIT:
            o = bul(oid)
            if o and o["durum"] == "hata":
                o.update(durum="bekliyor", neden="")
                kaydet()
        return self.durum()

    def klasor(self) -> bool:
        k = indirilenler()
        k.mkdir(parents=True, exist_ok=True)
        os.startfile(k)
        return True

    def ac(self, oid: str) -> bool:
        o, _ = bul_her(oid)
        if not o or not Path(o["yol"]).exists():
            return False
        os.startfile(o["yol"])
        return True

    def goster(self, oid: str) -> bool:
        o, _ = bul_her(oid)
        if not o or not Path(o["yol"]).exists():
            return False
        subprocess.Popen(["explorer", "/select,", o["yol"]])
        return True

    def onizle(self, oid: str) -> dict | None:
        """Gelen ya da giden öğenin önizleme bilgisi: tür + 127.0.0.1 adresi (metinde ilk 64 KB). Kaynak yoksa tür "yok".
        Giden klasör (telefona zip gider) önizlenmez: "diger"."""
        with KILIT:
            o, yon = bul_her(oid)
            o = dict(o) if o else None
        if not o:
            return None
        p = Path(o["yol"])
        var = p.is_file()
        r = {"id": oid, "yon": yon, "ad": o["ad"], "boy": o["boy"], "zaman": o["zaman"], "hiz": o.get("hiz", 0), "yer": kisa(p.parent),
             "tur": ONIZ_TUR.get(p.suffix.lower(), "diger") if var else "diger" if p.is_dir() else "yok"}
        if r["tur"] == "metin":
            try:
                with open(p, "rb") as f:
                    r["metin"] = f.read(METIN_EN_COK).decode("utf-8", "replace")
                r["kesik"] = p.stat().st_size > METIN_EN_COK
            except OSError:
                r["tur"] = "diger"
        elif var and r["tur"] != "diger":
            r["url"] = f"http://127.0.0.1:{port()}/wake/onizle/{oid}?j={JETON}"
        return r

    def kopyala(self, oid: str) -> bool:
        """Dosyayı (giden klasörse klasörü) panoya: Gezgin'de Yapıştır. Yol ortam değişkeniyle: tırnak kaçışı yok."""
        o, _ = bul_her(oid)
        if not o or not Path(o["yol"]).exists():
            return False
        r = subprocess.run(["powershell", "-NoProfile", "-NonInteractive", "-Command", "Set-Clipboard -LiteralPath $env:WAKE_YOL"],
                           env={**os.environ, "WAKE_YOL": o["yol"]}, capture_output=True, timeout=15, creationflags=0x08000000)
        return r.returncode == 0

    def kaldir(self, oid: str) -> dict:
        """Giden öğe yalnız listeden çıkar; kaynak dosyaya dokunulmaz. Süren aktarım kaldırılmaz."""
        with KILIT:
            if oid not in CANLI:
                D["giden"] = [x for x in D["giden"] if x["id"] != oid]
                kaydet()
        return self.durum()

    def sil(self, oid: str) -> dict:
        """Gelen öğe: dosya Geri Dönüşüm Kutusu'na, kayıt listeden çıkar. Dosya zaten yoksa yalnız kayıt gider."""
        o = bul_gelen(oid)
        if o and (not Path(o["yol"]).exists() or cop_kutusu(o["yol"])):
            with KILIT:
                D["gelen"] = [x for x in D["gelen"] if x["id"] != oid]
                kaydet()
        return self.durum()

    def sagtik(self, acik: bool) -> bool:
        sagtik_kur() if acik else sagtik_kaldir()
        return sagtik_var()

    def _mesgul(self) -> int:
        """Süren aktarım + açık küçük pencere (Helm --wake kipinde ikisi de bitince süreç kapanır)."""
        with KILIT:
            return len(CANLI) + len(PENCERE)

    def kapat(self):
        if self._s:
            self._s.shutdown()
            self._s.server_close()
            self._s = None


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["--gonder"]:
        sagtik_gonder(a[1:])
    elif a[:1] == ["--cihaz"]:
        if a[2:3] != ["--gonder"] or not CIHAZ_ID.fullmatch(a[1]):
            sys.exit("kullanım: wake.py --cihaz <[a-z0-9-]> --gonder <yol>...")
        sagtik_gonder(a[3:], a[1])
    elif a[:1] == ["--kur"]:
        sagtik_kur()
    elif a[:1] == ["--kaldir"]:
        sagtik_kaldir()
    elif a:
        sys.exit("kullanım: wake.py --gonder <yol>... | --cihaz <id> --gonder <yol>... | --kur | --kaldir")
    else:  # öz denetim
        assert menu_ad("@ @C:\\x.dll,-1 & b") == "C:\\x.dll,-1 && b" and menu_ad("@@") == "Cihaz"
        assert ad_temizle("..%2F..%2Fwindows%2Fsystem32%2Fx.dll") == "x.dll"
        assert ad_temizle("C:\\a\\b\\..\\c.txt") == "c.txt"
        assert ad_temizle("CON.txt") == "_CON.txt" and ad_temizle("nul") == "_nul"
        assert ad_temizle("") == "dosya" and ad_temizle("..") == "dosya" and ad_temizle("a:b*?.jpg") == "a_b__.jpg"
        assert ad_temizle("IMG_0001.HEIC") == "IMG_0001.HEIC" and ad_temizle("x.txt:gizli") == "x.txt_gizli"
        assert alt_klasor("../../a/./b%2F..%2Fc") == Path("a/b/c") and alt_klasor("") == Path() and alt_klasor("C:\\x") == Path("C_/x")
        print("tamam")
