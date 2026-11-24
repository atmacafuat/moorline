"""Helm: tek pencere, sayfalar (Göz · Kumanda · İkinci ekran · Kamera · Wake · Conch · Ayarlar). Kabuk burada; sayfa mantığı başka yerde.

Kabuk: pencere (pywebview), simge ve AppUserModelID, tek örnek + öne getirme, tepsi, kapanış kutusu, görev çubuğu
yanıp sönmesi, başlık, görünürlük bildirimi, Kumanda çekirdeğinin yaşam döngüsü, sayfa köprüsü.
Sayfalar: Göz = goz.py (Kopru); diğerleri helm/<ad>.py içinde `class Sayfa` (ada göre yüklenir). Arayüz: arayuz.html
+ helm/kabuk.js|css + helm/<ad>.js|css. Köprü: window.pywebview.api.<sayfa>.<metot>(), kabuğun kendisi api.helm.*.
Alt süreçler surec.alt_surec ile tek Job Object'te: Helm nasıl biterse bitsin hiçbir alt süreç kalmaz.
Kullanım: `pythonw helm.py [--deneme]` (eski Python kabuğu; Moorline.exe artık bunu çalıştırmaz). `pyw goz.py` aynı kabukla yalnız Göz'ü açar.
"""
import ctypes, hmac, importlib.util, json, os, secrets, socket, subprocess, sys, threading, time
from pathlib import Path
from types import SimpleNamespace

sys.modules.setdefault("helm", sys.modules[__name__])  # `pythonw helm.py`: sayfa modülleri `import helm` ile bunu alsın
import goz  # noqa: E402  (DENEME ve PORT içe alınırken argv/ortamdan okunur)
from goz import KOK, kayit, ayar_oku, ayar_yaz  # noqa: E402
from surec import alt_surec, ayri_ac  # noqa: E402,F401  (sayfa modülleri helm.alt_surec / helm.ayri_ac da kullanabilir)

SURUM = "1.0"
SAYFALAR = ("goz", "kumanda", "ekran", "kamera", "wake", "ses")  # arka ucu olan sayfalar
ARAYUZ_SAYFA = ["ayarlar"]  # yalnız arayüz (tek başına Göz'de de)
SIMGE = KOK / "helm.ico"
KUMANDA = Path(os.environ.get("HELM_KUMANDA") or KOK.parent / "kumanda" / "pc" / "target" / "release" / "kumanda.exe")  # HELM_KUMANDA ezer
# Göz ile aynı kilit: Helm ve tek başına Göz aynı anda açılmaz (aynı gelen/ sırası, aynı 8787)
TEK_AD = r"Local\moorline.goz" + ("" if goz.PORT == 8787 else f".{goz.PORT}")
# --wake: sağ tık Helm'i yalnız Wake için başlattı (helm/wake.py sagtik_gonder): ana pencere gizli, Kumanda yok;
# küçük pencereler ve aktarımlar bitince süreç kapanır. Helm ikinci kez açılırsa ana pencere gelir, normal Helm olur.
WAKE_KIP = "--wake" in sys.argv

P: dict = {"ad": "Moorline", "baslik": "Moorline", "sayfa": "goz", "gorunur": True}  # pencere durumu
ARKA: dict = {}          # sayfa adı -> arka uç nesnesi
TEPSI: dict = {}         # sistem tepsisi simgesi (yalnız tepsideyken görünür)
KAPAT: dict = {"mod": None, "zorla": False}  # "bitince": sayfalar boşalınca kapanır
# Kumanda çekirdeğinin tek sahibi kabuk (sayfanın Başlat'ı da buradan geçer). Popen burada durmalı: çöp toplanırsa
# stdin borusu kapanır ve hub kipi biter. Elle açılmış çekirdeğe dokunulmaz (p None kalır).
KUMANDA_D: dict = {"p": None, "hal": "", "kod": None}  # hal: "" | "basliyor" | "hata" (kod: çıkış kodu)
KUMANDA_KILIT = threading.Lock()
# pywebview'in 127.0.0.1 dosya sunucusu: her açılışta yeni jeton (sayfa adresinde ?t=, sonra çerez), Host denetimi, CSP
SAYFA_JETON = secrets.token_urlsafe(24)
CSP = ("default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; "
       "img-src 'self' data: blob: http://127.0.0.1:*; media-src 'self' blob: http://127.0.0.1:*; "
       "connect-src 'self' http://127.0.0.1:*; font-src 'self' data:; object-src 'none'; base-uri 'none'; "
       "form-action 'none'; frame-ancestors 'none'")


# ---------- pencere ----------

def pencere_bul() -> int:
    """Başlığı 'Moorline'/'Göz' (ya da 'Moorline · 7/15'; eski 'Helm') olan görünür pencere: eski sürüm Göz'ü de bulur."""
    from ctypes import wintypes
    u, bul = ctypes.windll.user32, []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def f(h, _):
        t = ctypes.create_unicode_buffer(64)
        u.GetWindowTextW(h, t, 64)
        if t.value.split(" · ")[0] in ("Moorline", "Helm", "Göz") and u.IsWindowVisible(h):
            bul.append(h)
        return True

    u.EnumWindows(f, 0)
    return bul[0] if bul else 0


def pencere_on() -> bool:
    return bool(P.get("h")) and ctypes.windll.user32.GetForegroundWindow() == P["h"]


def gorev_yanip(n: int = 3):
    """Görev çubuğu simgesi n kez yanıp söner (FlashWindowEx, FLASHW_TRAY)."""
    from ctypes import wintypes

    class FLASHWINFO(ctypes.Structure):
        _fields_ = [("cbSize", wintypes.UINT), ("hwnd", wintypes.HWND), ("dwFlags", wintypes.DWORD),
                    ("uCount", wintypes.UINT), ("dwTimeout", wintypes.DWORD)]

    try:
        if P.get("h"):
            ctypes.windll.user32.FlashWindowEx(ctypes.byref(FLASHWINFO(ctypes.sizeof(FLASHWINFO), P["h"], 2, n, 0)))
    except Exception as e:
        kayit("yanıp sönme:", e)


def baslik(ilerleme: str = ""):
    b = P["ad"] + (f" · {ilerleme}" if ilerleme else "")
    w = P.get("p")
    if w and P.get("baslik") != b:
        P["baslik"] = b
        try:
            w.set_title(b)
        except Exception as e:
            kayit("başlık:", e)


def js(kod: str):
    """Arayüzde JS; arayüz iş parçacığında çağrılırsa kilitlenir, bu yüzden olay işleyicileri ayrı iş parçacığı açar."""
    if kod.startswith("//wake:"):  # deneme (/deneme/js yalnız deneme kipinde): küçük Wake penceresinde, "//wake:al\n..."
        a, kod = kod[7:].split("\n", 1)
        m = sys.modules.get("helm_wake")
        k = m and (m.PENCERE.get(a) or next(iter(m.PENCERE.values()), None))
        return k._w.evaluate_js(kod) if k and k._w else None
    return P["p"].evaluate_js(kod) if P.get("p") else None


def pencere_gorunur(acik: bool):
    """Tepsi/küçültme/geri: arayüze açıkça bildirilir (gizli WinForms penceresinde visibilitychange gelmeyebilir).
    Arayüz görünmezken hiçbir sayfa yoklama yapmaz."""
    if P.get("gorunur") == acik:
        return
    P["gorunur"] = acik
    threading.Thread(target=lambda: js(f"window.Helm&&Helm.pencere({'true' if acik else 'false'})"), daemon=True).start()


def simge_koy(pencere):
    """Başlık çubuğu ve görev çubuğunda simge (pywebview Windows'ta icon parametresini kullanmıyor)."""
    try:
        from ctypes import c_void_p, c_int, c_uint, c_wchar_p
        u = ctypes.windll.user32
        # 64 bit tutamaçlar int'e kırpılmasın: dönüş/argüman türleri açık
        u.LoadImageW.restype = c_void_p
        u.LoadImageW.argtypes = [c_void_p, c_wchar_p, c_uint, c_int, c_int, c_uint]
        u.SendMessageW.argtypes = [c_void_p, c_uint, c_void_p, c_void_p]
        u.SetClassLongPtrW.restype = c_void_p
        u.SetClassLongPtrW.argtypes = [c_void_p, c_int, c_void_p]
        h = P["h"]
        # görev çubuğu çoğu zaman pencere sınıfının simgesine bakar (Python/WinForms varsayılanı): ikisini de değiştir
        m = u.GetSystemMetrics  # ölçeğe göre 16/20/24 ve 32/40/48: .ico'daki o boyutun kendi çizimi (küçültme bulanıklığı yok)
        for boy, tur, sinif in ((m(49), 0, -34), (m(11), 1, -14)):  # küçük: ICON_SMALL/GCLP_HICONSM, büyük: ICON_BIG/GCLP_HICON
            ik = u.LoadImageW(None, str(SIMGE), 1, boy, boy, 0x10)
            u.SendMessageW(h, 0x80, tur, ik)
            u.SetClassLongPtrW(h, sinif, ik)
        # Açık AppUserModelID'li pencerede görev çubuğu simgeyi pencere özelliklerinden alır; yoksa pythonw simgesi çıkar
        from win32com.propsys import propsys, pscon
        betik = KOK / ("goz.py" if P["kimlik"] == "moorline.goz" else "helm.py")
        ps = propsys.SHGetPropertyStoreForWindow(h, propsys.IID_IPropertyStore)
        for anahtar, deger in ((pscon.PKEY_AppUserModel_ID, P["kimlik"]),
                               (pscon.PKEY_AppUserModel_RelaunchIconResource, f"{SIMGE},0"),
                               (pscon.PKEY_AppUserModel_RelaunchDisplayNameResource, P["ad"]),
                               (pscon.PKEY_AppUserModel_RelaunchCommand, f'"{Path(sys.executable).with_name("pythonw.exe")}" "{betik}"')):
            ps.SetValue(anahtar, propsys.PROPVARIANTType(deger))
        ps.Commit()
    except Exception as e:
        kayit("simge:", e)


def pencere_yeri() -> dict:
    """Kayıtlı pencere yeri; ekran değiştiyse ve görünür alanın dışındaysa ortaya alınır (x/y yok)."""
    p = dict(ayar_oku().get("pencere") or {})
    w, h = max(820, int(p.get("w") or 1100)), max(560, int(p.get("h") or 720))
    m = ctypes.windll.user32.GetSystemMetrics
    sx, sy, sw, sh = m(76), m(77), m(78), m(79)  # sanal ekran (tüm monitörler)
    x, y = p.get("x"), p.get("y")
    if x is None or y is None or not (sx - w + 120 <= x <= sx + sw - 120 and sy <= y <= sy + sh - 80):
        x = y = None
    return {"x": x, "y": y, "w": min(w, sw), "h": min(h, sh), "max": bool(p.get("max"))}


# ---------- tepsi ----------

def ui_da(f):
    """pywebview WinForms arayüz iş parçacığında çalıştırır (NotifyIcon olayları ancak orada gelir)."""
    try:
        from System import Action
        P["p"].native.Invoke(Action(f))
    except Exception as e:
        kayit("arayüz:", e)


def tepsiye_al():
    def f():
        import System.Windows.Forms as F
        from System.Drawing import Icon
        s = TEPSI.get("s")
        if not s:
            s = TEPSI["s"] = F.NotifyIcon()
            s.Icon, s.Text = Icon(str(SIMGE), F.SystemInformation.SmallIconSize), P["ad"]  # 16/20 px çizimi, küçültme değil
            m = F.ContextMenuStrip()
            m.Items.Add("Aç").Click += lambda *_: geri_getir()
            m.Items.Add("Tamamen kapat").Click += lambda *_: pencere_kapat()
            s.ContextMenuStrip = m
            s.MouseClick += lambda _, e: geri_getir() if e.Button == F.MouseButtons.Left else None
        s.Visible = True
        P["p"].native.Hide()  # gizli pencere görev çubuğunda da görünmez
    ui_da(f)
    pencere_gorunur(False)
    kayit("tepsiye küçültüldü")


def geri_getir():
    def f():
        import System.Windows.Forms as F
        if TEPSI.get("s"):
            TEPSI["s"].Visible = False
        n = P["p"].native
        n.Show()
        if n.WindowState == F.FormWindowState.Minimized:
            n.WindowState = F.FormWindowState.Maximized if P.get("max") else F.FormWindowState.Normal
        n.Activate()
    ui_da(f)
    pencere_gorunur(True)
    if P.pop("wake_kip", False) and not goz.DENEME:  # yalnız Wake için açılmıştı: artık tam Helm
        KUMANDA_D["hal"] = "basliyor"
        threading.Thread(target=kumanda_baslat, daemon=True).start()


def wake_bitince():
    """--wake kipi: küçük pencere ve aktarım kalmayınca (ana pencere hiç açılmadıysa) Helm kapanır."""
    time.sleep(8)
    while P.get("wake_kip"):
        a = ARKA.get("wake")
        if not a or not a._mesgul():
            time.sleep(1.5)  # pencere kapanırken yeni sağ tık gelmiş olabilir
            if P.get("wake_kip") and (not a or not a._mesgul()):
                kayit("wake kipi: iş bitti, kapanıyor")
                return pencere_kapat()
        time.sleep(1)


def goster_bekle(ad: str):
    """İkinci örnek bu olayı tetikler: pencere tepsideyken de geri gelir."""
    from ctypes import c_void_p
    k = ctypes.windll.kernel32
    k.CreateEventW.restype = c_void_p
    k.WaitForSingleObject.argtypes = [c_void_p, ctypes.c_uint32]
    h = k.CreateEventW(None, False, False, ad)
    while h and k.WaitForSingleObject(h, 0xFFFFFFFF) == 0:
        geri_getir()


def tek_ornek() -> bool:
    """İkinci Helm/Göz açılmasın: aynı gelen/ sırasını iki işçi işler, Bonjour'da iki PC görünür. Varsa onu öne getir."""
    global KILIT_TEK
    k = ctypes.windll.kernel32
    KILIT_TEK = k.CreateMutexW(None, False, TEK_AD)
    if k.GetLastError() != 183:  # ERROR_ALREADY_EXISTS
        return True
    k.OpenEventW.restype = ctypes.c_void_p
    k.SetEvent.argtypes = [ctypes.c_void_p]
    ev = k.OpenEventW(0x0002, False, TEK_AD + (".wake" if WAKE_KIP else ".goster"))  # EVENT_MODIFY_STATE
    if ev:  # açık örnek pencereyi kendisi getirir (tepside gizliyken de); öne geçme iznini ona ver
        ctypes.windll.user32.AllowSetForegroundWindow(-1)  # ASFW_ANY
        k.SetEvent(ev)
        return False
    h = pencere_bul()  # eski sürüm: başlık "Göz · 7/15" olabilir
    if h:
        ctypes.windll.user32.ShowWindow(h, 9)  # SW_RESTORE
        ctypes.windll.user32.SetForegroundWindow(h)
    return False


# ---------- Kumanda çekirdeği (Helm açıkken açık, Helm'le kapanır) ----------

def kumanda_istek(yol: str, govde: dict | None = None, sn: float = 1.0) -> dict | None:
    """127.0.0.1:8790/yerel/*: çekirdeğin yerel jetonuyla (guven.kumanda_istek). 200 ise JSON gövde, değilse None."""
    import guven
    s, j = guven.kumanda_istek(yol, govde, sn)
    return j if s == 200 else None


def sayfa_koru(app, port: int):
    """WSGI sarmalayıcı: Host tam 127.0.0.1/localhost:<port> (DNS rebinding), jeton (?t= ya da çerez) şart; CSP başlığı.
    Başka kullanıcı ya da tarayıcı sayfası kareleri/notları bu sunucudan okuyamaz."""
    from http.cookies import SimpleCookie
    from urllib.parse import parse_qs

    def sar(env, basla):
        q = parse_qs(env.get("QUERY_STRING", "")).get("t", [""])[0]
        c = SimpleCookie(env.get("HTTP_COOKIE", "")).get("helm_t")
        j = q or (c.value if c else "")
        if env.get("HTTP_HOST") not in (f"127.0.0.1:{port}", f"localhost:{port}") or \
                not hmac.compare_digest(j.encode(), SAYFA_JETON.encode()):
            basla("403 Forbidden", [("Content-Type", "text/plain")])
            return [b"403"]

        def basla2(durum, basliklar, hata=None):
            basliklar = [(k, v) for k, v in basliklar if k.lower() != "cache-control"] + [
                ("Set-Cookie", f"helm_t={SAYFA_JETON}; Path=/; HttpOnly; SameSite=Strict"),
                ("Content-Security-Policy", CSP), ("Cache-Control", "no-store"), ("X-Content-Type-Options", "nosniff")]
            return basla(durum, basliklar, hata) if hata else basla(durum, basliklar)
        return app(env, basla2)
    return sar


def kumanda_baslat() -> bool:
    """Çekirdek kapalıysa Helm'in işinde `--hub` ile başlatır (çekirdek varsa exe UI açmadan çıkar; stdin kapanınca
    biter). Açılışta kabuk, sonra sayfanın Başlat'ı çağırır; ikisi aynı süreci paylaşır, çift başlatma olmaz."""
    with KUMANDA_KILIT:
        p = KUMANDA_D["p"]
        if p is not None and p.poll() is None:
            return True  # bizim çekirdek çalışıyor ya da başlıyor
        if kumanda_istek("/yerel/durum") is not None:
            KUMANDA_D["hal"] = ""
            kayit("kumanda: zaten açık, dokunulmuyor")
            return True
        if not KUMANDA.exists():
            KUMANDA_D["hal"] = ""
            kayit("kumanda: exe yok", KUMANDA)
            return False
        try:
            p = alt_surec([str(KUMANDA), "--hub"], cwd=KUMANDA.parent, close_fds=True, stdin=subprocess.PIPE)
        except OSError as e:
            KUMANDA_D.update(hal="hata", kod=None)
            kayit("kumanda başlamadı:", e)
            return False
        KUMANDA_D.update(p=p, hal="basliyor", kod=None)
    for _ in range(48):
        time.sleep(.25)
        if kumanda_istek("/yerel/durum") is not None:
            kumanda_istek("/yerel/tepsi", {"acik": False})  # Helm'in simgesi yeter, iki simge olmasın
            KUMANDA_D["hal"] = ""
            kayit("kumanda: başlatıldı")
            return True
        if p.poll() is not None:  # port alamazsa sessizce çıkar (cekirdek.rs)
            KUMANDA_D.update(hal="hata", kod=p.returncode)
            kayit("kumanda: çıktı, kod", p.returncode)
            return False
    KUMANDA_D["hal"] = ""
    kayit("kumanda: 12 sn'de cevap vermedi")
    return False


def kumanda_durdur():
    """Yalnız bu Helm'in başlattığı çekirdek: /yerel/cik, sonra stdin kapanır (hub kipi EOF'ta biter)."""
    with KUMANDA_KILIT:
        p, KUMANDA_D["p"] = KUMANDA_D["p"], None
    if p is None or p.poll() is not None:
        return
    kumanda_istek("/yerel/cik", {})
    try:
        p.stdin.close()
        p.wait(1.5)
    except Exception:
        pass
    kayit("kumanda: kapatıldı" if p.poll() is not None else "kumanda: kapanmadı (iş kapanınca biter)")


# ---------- kapanış ----------

def mesgul_ayrinti() -> dict:
    """Sayfa başına süren iş (kapanış kutusu): {"goz": işlenen gönderi, "ekran": 1 açıksa, "kamera": 1 açıksa}."""
    d = {}
    for ad, a in ARKA.items():
        try:
            if hasattr(a, "mesgul"):
                d[ad] = int(a.mesgul())
        except Exception as e:
            kayit(f"{ad}: mesgul:", e)
    return d


def mesgul() -> int:
    """'Bitince kapat' yalnız Göz işini bekler: Kamera ve İkinci ekran kendiliğinden bitmez."""
    return mesgul_ayrinti().get("goz", 0)


def pencere_kapat():
    KAPAT["zorla"] = True  # destroy da closing olayını tetikler; koruma bir kez atlansın
    if P.get("p"):
        threading.Thread(target=P["p"].destroy, daemon=True).start()


def bitince_kontrol():
    if KAPAT["mod"] == "bitince" and not mesgul():
        KAPAT["mod"] = None
        pencere_kapat()


def kapat(mod: str) -> bool:
    if mod == "tepsi":  # "bitince" seçiliyse korunur: tepsideyken de iş bitince kapanır
        tepsiye_al()
    elif mod == "simdi":
        pencere_kapat()
    elif mod == "bitince":
        KAPAT["mod"] = "bitince"
        bitince_kontrol()
    else:  # "vazgec"
        KAPAT["mod"] = None
    return True


def kapanis():
    """Sıra: sayfa arka uçları kapat() (birlikte, en çok 3 sn) -> Kumanda -> tepsi simgesi. Sonra os._exit işi kapatır."""
    if P.get("bitti"):
        return
    P["bitti"] = True

    def kapa(ad, a):
        try:
            a.kapat()
        except Exception as e:
            kayit(f"{ad}: kapat:", e)

    isler = [threading.Thread(target=kapa, args=x, daemon=True) for x in ARKA.items() if hasattr(x[1], "kapat")]
    for t in isler:
        t.start()
    son = time.time() + 3
    for t in isler:
        t.join(max(0.0, son - time.time()))
    kumanda_durdur()
    s = TEPSI.pop("s", None)
    if s:  # süreç os._exit ile biter: önce simgeyi kaldır, hayalet kalmasın
        try:
            s.Visible = False
            s.Dispose()
        except Exception as e:
            kayit("tepsi:", e)


# ---------- sayfa köprüsü ----------

def arka_uclar(adlar) -> dict:
    """Göz: goz.Kopru; diğerleri helm/<ad>.py `Sayfa()`. Bozuk sayfa Helm'i düşürmez, yalnız o sayfa çıkmaz."""
    d = {}
    for ad in adlar:
        try:
            if ad == "goz":
                d[ad] = goz.Kopru()
                continue
            spec = importlib.util.spec_from_file_location(f"helm_{ad}", KOK / "helm" / f"{ad}.py")
            m = importlib.util.module_from_spec(spec)
            sys.modules[spec.name] = m
            spec.loader.exec_module(m)
            d[ad] = m.Sayfa()
        except Exception as e:
            kayit(f"sayfa {ad} yüklenemedi:", e)
    return d


class KabukKopru:
    """window.pywebview.api.helm.*"""

    def sayfalar(self) -> dict:
        a = ayar_oku()
        return {"ad": P["ad"], "sayfalar": list(ARKA) + ARAYUZ_SAYFA, "sayfa": P["sayfa"],
                "tema": a.get("tema", ""), "tema_zorla": os.environ.get("GOZ_TEMA", "")}  # GOZ_TEMA: ekran denetimi

    def sayfa(self, ad: str) -> bool:  # arayüz sayfa değiştirdi
        if ad in ARKA or ad in ARAYUZ_SAYFA:
            P["sayfa"] = ad
            ayar_yaz(sayfa=ad)
            return True
        return False

    def tema(self, t: str) -> bool:
        if t in ("sistem", "acik", "koyu"):
            ayar_yaz(tema=t)
            return True
        return False

    def kapat(self, mod: str) -> bool:
        return kapat(mod)

    def ayarlar(self) -> dict:  # Ayarlar sayfası açılınca bir kez
        return {"bagimlilik": bagimliliklar(), "surum": surum()}


def bagimliliklar() -> list:
    """Araçların dış gereksinimleri: yalnız okunur (kurma yok). [{"ad", "kim", "var"}]"""
    import shutil, winreg

    def kayit_var(yol: str, sart=lambda k: True) -> bool:
        try:
            with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, yol) as k:
                return sart(k)
        except OSError:
            return False

    def vdd(k) -> bool:  # ROOT\DISPLAY\* içinde Root\MttVDD donanım kimliği
        i = 0
        while True:
            try:
                alt = winreg.EnumKey(k, i)
            except OSError:
                return False
            if kayit_var(rf"SYSTEM\CurrentControlSet\Enum\ROOT\DISPLAY\{alt}",
                         lambda a: any("mttvdd" in x.lower() for x in winreg.QueryValueEx(a, "HardwareID")[0])):
                return True
            i += 1

    dn = Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "dotnet" / "shared" / "Microsoft.WindowsDesktop.App"
    ff = Path(os.environ.get("LOCALAPPDATA", "")) / r"Microsoft\WinGet\Packages\Gyan.FFmpeg_Microsoft.Winget.Source_8wekyb3d8bbwe\ffmpeg-9.0-full_build\bin\ffmpeg.exe"
    try:  # usbmuxd (Apple Devices / iTunes) 27015'te dinler: yalnız bağlan-kapat
        socket.create_connection(("127.0.0.1", 27015), .3).close()
        apple = True
    except OSError:
        apple = False
    return [
        {"ad": ".NET 10", "kim": "İkinci ekran · Kamera", "var": any(d.name.startswith("10.") for d in dn.glob("*"))},
        {"ad": "ffmpeg", "kim": "İkinci ekran · Kamera", "var": bool(shutil.which("ffmpeg") or ff.exists())},
        {"ad": "Apple Devices", "kim": "USB bağlantısı", "var": apple},
        {"ad": "Sanal ekran sürücüsü", "kim": "İkinci ekran", "var": kayit_var(r"SYSTEM\CurrentControlSet\Enum\ROOT\DISPLAY", vdd)},
        {"ad": "Sanal kamera", "kim": "Kamera", "var": kayit_var(r"SOFTWARE\Classes\CLSID\{E496FA53-5A62-4F67-A155-F668356D0CD6}\InprocServer32")},
    ]


def surum() -> str:
    """Helm sürümü + dal ucunun kısa kimliği (.git okunur, git çalıştırılmaz)."""
    try:
        g = KOK / ".git"
        ref = (g / "HEAD").read_text().strip()
        if ref.startswith("ref: "):
            r = ref[5:]
            f = g / r
            ref = f.read_text().strip() if f.exists() else next(
                s.split()[0] for s in (g / "packed-refs").read_text().splitlines() if s.endswith(" " + r))
        return f"{SURUM} · {ref[:7]}"
    except Exception:
        return SURUM


class Kopru:
    """Kök köprü nesnesi: pywebview iç içe nesneleri `api.<ad>.<metot>` olarak açar."""

    def __init__(self, arka: dict):
        self.helm = KabukKopru()
        for ad, a in arka.items():
            setattr(self, ad, a)


def main(ad: str = "Moorline", sayfalar=SAYFALAR, kimlik: str = "moorline.helm"):
    import webview
    global SIMGE
    if kimlik == "moorline.goz":  # `pyw goz.py`: tek başına Göz kendi simgesiyle
        SIMGE = KOK / "goz.ico"
    if not tek_ornek():
        return
    ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID(kimlik)  # görev çubuğunda Python değil Moorline
    P.update(ad=ad, baslik=ad, kimlik=kimlik)
    ARKA.update(arka_uclar(sayfalar))
    kayitli = ayar_oku().get("sayfa")
    P["sayfa"] = kayitli if kayitli in ARKA or kayitli in ARAYUZ_SAYFA else "goz"
    goz.KABUK = SimpleNamespace(pencere=True, on=lambda: P["sayfa"] == "goz" and P["gorunur"] and pencere_on(),
                                yanip=gorev_yanip, baslik=baslik, bosta=bitince_kontrol, js=js,
                                one=pencere_on, goster=geri_getir)
    goz.baslat()
    if not goz.DENEME and not WAKE_KIP:  # Kumanda her zaman Helm'le başlar, Helm'le biter
        KUMANDA_D["hal"] = "basliyor"
        threading.Thread(target=kumanda_baslat, daemon=True).start()
    os.chdir(KOK)  # arayuz.html göreli yolu; pywebview kendi 127.0.0.1 sunucusundan kareleri de sunar
    import bottle  # kareler (ilham/...) kullanıcı verisinde: pywebview'in dosya sunucusu onları VERI'den versin
    _sf = bottle.static_file
    bottle.static_file = lambda f, root, **kw: _sf(f, root=str(goz.VERI) if f.startswith("ilham/") else root, **kw)
    with socket.socket() as so:  # boş port: iki örnek (ör. deneme kopyası) birbirinin dosyasını sunmasın
        so.bind(("127.0.0.1", 0))
        port = so.getsockname()[1]
    _run = bottle.run
    bottle.run = lambda app=None, **kw: _run(app=sayfa_koru(app, port), **kw)  # pywebview sunucusu korumalı
    yer = pencere_yeri()
    # ?v=: WebView2 eski dosyayı göstermesin (sunucu ayrıca no-store); ?t=: sayfa sunucusu jetonu
    v = int(max(f.stat().st_mtime for f in [KOK / "arayuz.html", *(KOK / "helm").glob("*.*")]))
    pencere = webview.create_window(ad, f"{KOK / 'arayuz.html'}?v={v}&t={SAYFA_JETON}", js_api=Kopru(ARKA), width=yer["w"],
                                    height=yer["h"], x=yer["x"], y=yer["y"], min_size=(820, 560),
                                    background_color="#0B0C0E", hidden=WAKE_KIP)
    P["p"], P["max"] = pencere, yer["max"]
    if WAKE_KIP:
        P.update(wake_kip=True, gorunur=False)
        threading.Thread(target=wake_bitince, daemon=True).start()

    def kapaniyor():  # kaldığı yerden açılsın (maksimizeyken önceki normal boyutu koru)
        try:
            eski = ayar_oku().get("pencere") or {}
            yeni = eski if P.get("max") else {"x": pencere.x, "y": pencere.y, "w": pencere.width, "h": pencere.height}
            ayar_yaz(pencere={**yeni, "max": bool(P.get("max"))})
        except Exception as e:
            kayit("pencere yeri:", e)
        if not KAPAT["zorla"]:  # kapanmayı iptal et, arayüz sorsun: tepsi / tamamen (iş sürüyorsa bitince de)
            def sor():  # kapanış işleyicisi arayüz iş parçacığında; evaluate_js orada beklerse kilitlenir
                try:
                    ok = js(f"window.Helm ? (Helm.kapanisSor({json.dumps(mesgul_ayrinti())}), true) : false")
                except Exception:
                    ok = False
                if not ok:  # arayüz soramıyorsa kullanıcı pencerede mahsur kalmasın
                    pencere_kapat()

            threading.Thread(target=sor, daemon=True).start()
            return False

    def gosterildi():
        try:
            P["h"] = int(pencere.native.Handle.ToInt64())
        except Exception as e:
            kayit("pencere tutamacı:", e)
        simge_koy(pencere)
        yer["max"] and not P.get("wake_kip") and pencere.maximize()

    pencere.events.closing += kapaniyor
    pencere.events.closed += kapanis
    pencere.events.shown += gosterildi
    pencere.events.maximized += lambda: (P.update(max=True), pencere_gorunur(True))
    pencere.events.restored += lambda: (P.update(max=False), pencere_gorunur(True))
    pencere.events.minimized += lambda: pencere_gorunur(False)
    threading.Thread(target=goster_bekle, args=(TEK_AD + ".goster",), daemon=True).start()
    try:
        webview.start(http_server=True, http_port=port, private_mode=False, storage_path=str(goz.VERI / ".webview"))
    finally:
        kapanis()
    os._exit(0)  # işçi iş üstündeyse bile süreç tamamen bitsin; iş tutamacı kapanır, alt süreçler biter


if __name__ == "__main__":
    goz.denetim()
    main()
