"""Moorline.exe (masaustu/, Tauri) için GEÇİCİ arka uç: helm.py'nin sayfaları pencere olmadan; pencereyi Rust tutar.
D madde 3 (docs/PAKET-PLANI.md) arka ucu Rust'a taşıyınca bu dosya silinir. helm.py ve sayfa modülleri değişmez:
pywebview yerine sahte bir `webview` modülü + SahtePencere konur, pencere işleri Rust'a gider.

Sözleşme: satır başına bir JSON (UTF-8). Pencere adı: "ana" (helm) ya da "k<n>" (Wake küçük pencereleri).
  Rust -> Python  {"id",ad,yol,args}  köprü çağrısı (Rust'ta yazılmamış metotlar) -> {"id",r} | {"id",h:hata}
                  {"cevap":no,r}      js/dialog/ayar/sunucu isteğinin sonucu
                  {"olay":gosterildi(hwnd)|yuklendi|kapandi|kapaniyor|durum(kucuk,max)|goster|cik|tepsi|sayfa(s)
                          |cihaz(istek)|kayit(s), ad}
  Python -> Rust  {"t":"hazir",csp,ad,sayfalar} · {"t":"ac",ad,url,harita,w,h,x,y,...} · {"t":"kapat"|"baslik"|"js"|"dialog",ad,...}
                  {"t":"ayar",yaz} (ayar.json Rust'ta) · {"t":"sunucu",ac,port,yerel_port,deneme,ad,ic_port,ic_jeton}
Rust'ta (masaustu/src): tek örnek, ayar.json, helm.sayfalar/sayfa/tema/kapat(tepsi|simdi), pencere yeri, telefon
sunucusu + eşleşme + Kumanda vekili (Göz/Wake iş uçları goz.IcSunucu'da, Rust doğrulayıp aktarır).
stdin kapanırsa (Moorline.exe bitti) kapanış yapılır, süreç çıkar.
"""
import enum, inspect, itertools, json, os, sys, threading, types
from pathlib import Path
from types import SimpleNamespace

# Borular yalnız sözleşmeye: başıboş print / C çıktısı satırları bozmasın
CIKIS = os.fdopen(os.dup(1), "w", encoding="utf-8", newline="\n")
GIRIS = os.fdopen(os.dup(0), "r", encoding="utf-8")
_bos = os.open(os.devnull, os.O_RDWR)
os.dup2(_bos, 0)
os.dup2(_bos, 1)
sys.stdout = sys.stderr = open(os.devnull, "w")

YAZ = threading.Lock()
BEKLE: dict = {}          # no -> [Event, sonuç]
SAY = itertools.count(1)
PENCERELER: dict = {}     # ad -> SahtePencere
DOM: list = []            # (seçici, Olay): Wake bırak kartı (bugün yalnız pywebview DOM olayıyla tam yol verir)


def gonder(d: dict):
    with YAZ:
        CIKIS.write(json.dumps(d, ensure_ascii=False, default=str) + "\n")
        CIKIS.flush()


def sor(d: dict, sn: float | None = 5.0):
    n = next(SAY)
    b = BEKLE[n] = [threading.Event(), None]
    gonder(d | {"no": n})
    b[0].wait(sn)
    return BEKLE.pop(n, b)[1]


class Olay(list):
    """pywebview olayı: `+= f`; tetiklenince her işleyici kendi iş parçacığında."""
    def __iadd__(self, f):
        self.append(f)
        return self

    def __isub__(self, f):
        f in self and self.remove(f)
        return self

    def __call__(self):
        for f in list(self):
            threading.Thread(target=f, daemon=True).start()


def harita(o) -> dict:
    """JS'e açılan metotlar: kök nesnenin genel metotları (0) ve genel alt nesnelerin metotları ({...})."""
    def metotlar(x):
        return {k: 0 for k, v in inspect.getmembers(x, callable) if not k.startswith("_") and not inspect.isclass(v)}
    h = {}
    for k, v in vars(o).items() if hasattr(o, "__dict__") else ():
        if not k.startswith("_") and not callable(v) and hasattr(v, "__dict__"):
            h[k] = metotlar(v)
    return h | metotlar(o)


class SahtePencere:
    """pywebview Window'un kullanılan yüzü: evaluate_js, set_title, destroy, create_file_dialog, native.Handle, events, dom."""

    def __init__(self, ad: str, api):
        self.ad, self.api, self.hwnd = ad, api, 0
        self.events = SimpleNamespace(**{o: Olay() for o in ("shown", "loaded", "closed", "closing", "maximized",
                                                              "minimized", "restored")})
        self.native = SimpleNamespace(Handle=SimpleNamespace(ToInt64=lambda: self.hwnd))
        self.dom = SimpleNamespace(get_element=self._eleman)
        PENCERELER[ad] = self

    def evaluate_js(self, kod: str):
        return sor({"t": "js", "ad": self.ad, "kod": kod})

    def set_title(self, s: str):
        gonder({"t": "baslik", "ad": self.ad, "s": s})

    def destroy(self):
        gonder({"t": "kapat", "ad": self.ad})

    def maximize(self):
        pass  # Rust "max" ile kurar

    def create_file_dialog(self, tur=10, directory="", allow_multiple=False, save_filename="", file_types=()):
        r = sor({"t": "dialog", "ad": self.ad, "tur": int(tur), "dizin": str(directory or ""),
                 "coklu": bool(allow_multiple), "turler": list(file_types)}, None)
        return tuple(r) if r else None

    def _eleman(self, secici: str):
        e = SimpleNamespace(events=SimpleNamespace(drop=Olay()))
        DOM.append((secici, e.events))
        return e


class AnaPencere(SahtePencere):
    def destroy(self):  # helm.pencere_kapat: tamamen kapat
        cikis()


class DOMEventHandler:
    def __init__(self, callback, *a, **k):
        self.callback = callback


def yerel(url: str) -> str:
    """pywebview dosya yolu (KOK altı) -> moorline:// göreli adres."""
    k = str(KOK)
    return url[len(k):].lstrip("\\/").replace("\\", "/") if url.startswith(k) else url


def pencere_ac(baslik, url, js_api=None, width=800, height=600, x=None, y=None, hidden=False, frameless=False,
               resizable=True, on_top=False, min_size=(200, 100), focus=True, background_color="#FFFFFF", **_):
    p = SahtePencere(f"k{next(SAY)}", js_api)
    gonder({"t": "ac", "ad": p.ad, "baslik": baslik, "url": yerel(url), "harita": harita(js_api) if js_api else {},
            "w": width, "h": height, "x": x, "y": y, "gizli": hidden, "cercevesiz": frameless, "boyut": resizable,
            "ustte": on_top, "min": list(min_size), "odak": focus, "renk": background_color})
    return p


# Sahte pywebview: sayfa modülleri `import webview` dediğinde bu gelir (gerçek pencere asla açılmaz)
webview = types.ModuleType("webview")
webview.FileDialog = enum.IntEnum("FileDialog", {"OPEN": 10, "FOLDER": 20, "SAVE": 30})
webview.OPEN_DIALOG, webview.FOLDER_DIALOG, webview.SAVE_DIALOG = 10, 20, 30
webview.create_window = pencere_ac
webview.dom = types.ModuleType("webview.dom")
webview.dom.DOMEventHandler = DOMEventHandler
sys.modules["webview"], sys.modules["webview.dom"] = webview, webview.dom

KOK = Path(__file__).resolve().parent
sys.path.insert(0, str(KOK))
import helm  # noqa: E402
import goz  # noqa: E402
import guven  # noqa: E402
from goz import kayit, ayar_oku, ayar_yaz  # noqa: E402

P = helm.P


def ana_ac():
    """Ana pencere (yoksa kurulur, varsa öne gelir). Kayıtlı yer helm.pencere_yeri'nden."""
    yer = helm.pencere_yeri()
    v = int(max(f.stat().st_mtime for f in [KOK / "arayuz.html", *(KOK / "helm").glob("*.*")]))
    gonder({"t": "ac", "ad": "ana", "baslik": P["baslik"], "url": f"arayuz.html?v={v}&t={helm.SAYFA_JETON}",
            "harita": HARITA, "w": yer["w"], "h": yer["h"], "x": yer["x"], "y": yer["y"], "max": yer["max"],
            "min": [820, 560], "renk": "#0B0C0E"})


def tepsiye_al():  # helm.kapat("tepsi"): pencere ve WebView yok edilir, tepside yalnız Moorline.exe
    gonder({"t": "kapat", "ad": "ana"})
    helm.pencere_gorunur(False)
    kayit("tepsiye küçültüldü (WebView kapandı)")


def geri_getir():
    ana_ac()
    helm.pencere_gorunur(True)


def cikis():
    helm.kapanis()
    os._exit(0)


def kapaniyor(m: dict):
    """X: yer kaydını Rust yaptı; arayüz sorar (iş sürüyorsa "bitince" de; helm.main kapaniyor ile aynı)."""
    try:
        ok = helm.js(f"window.Helm ? (Helm.kapanisSor({json.dumps(helm.mesgul_ayrinti())}), true) : false")
    except Exception:
        ok = False
    if not ok:
        helm.pencere_kapat()


def cagir(m: dict):
    try:
        o = PENCERELER[m["ad"]].api
        for p in m["yol"].split("."):
            if p.startswith("_"):
                raise AttributeError(p)
            o = getattr(o, p)
        gonder({"id": m["id"], "r": o(*(m.get("args") or []))})
    except Exception as e:
        gonder({"id": m["id"], "h": f"{type(e).__name__}: {e}"})


def olay(m: dict):
    o, p = m["olay"], PENCERELER.get(m.get("ad", "ana"))
    if o == "gosterildi" and p:
        p.hwnd = int(m.get("hwnd") or 0)
        if p.ad == "ana":
            P["h"] = p.hwnd
        p.events.shown()
    elif o == "yuklendi" and p:
        p.events.loaded()
        if p.ad == "ana" and os.environ.get("MOORLINE_DENETIM"):  # ekransız deneme: köprü + arayüz ayakta mı
            threading.Thread(target=lambda: (threading.Event().wait(3), kayit("denetim:", helm.js(
                "(await pywebview.api.helm.sayfalar()).sayfalar.join(',') + ' hata:' + window.__hata.length"))),
                daemon=True).start()
    elif o == "kapandi" and p:
        if p.ad == "ana":
            P.pop("h", None)
        else:
            PENCERELER.pop(p.ad, None)
        p.events.closed()
    elif o == "kapaniyor":
        threading.Thread(target=kapaniyor, args=(m,), daemon=True).start()
    elif o == "durum":
        P["max"] = bool(m.get("max"))
        helm.pencere_gorunur(not m.get("kucuk"))
    elif o == "goster":
        threading.Thread(target=geri_getir, daemon=True).start()
    elif o == "cik":
        helm.pencere_kapat()
    elif o == "tepsi":  # Rust pencereyi yok etti
        helm.pencere_gorunur(False)
        kayit("tepsiye küçültüldü (WebView kapandı)")
    elif o == "sayfa":
        P["sayfa"] = m.get("s")
    elif o == "cihaz":  # Rust'taki cihaz kaydı değişti / yeni eşleşme isteği (Wake menüsü, onay kartı, bildirim)
        guven._haber()
        for f in guven.ISTEK if m.get("istek") else ():
            threading.Thread(target=f, args=(m["istek"],), daemon=True).start()
    elif o == "kayit":
        kayit(m.get("s", ""))
    elif o == "birak" and p:
        threading.Thread(target=birak, args=(p, m), daemon=True).start()


def birak(p: SahtePencere, m: dict):
    """Bırakılan dosyalar: noktadaki eleman kayıtlı seçicinin içindeyse onun drop işleyicileri (pywebview olayı biçiminde)."""
    e = {"dataTransfer": {"files": [{"pywebviewFullPath": y} for y in m.get("yollar") or []]}}
    for secici, olaylar in DOM:
        x, y = float(m.get("x") or 0), float(m.get("y") or 0)
        if p.evaluate_js(f"!!document.elementFromPoint({x},{y})?.closest({json.dumps(secici)})"):
            for h in olaylar.drop:
                getattr(h, "callback", h)(e)


def oku():
    for satir in GIRIS:
        try:
            m = json.loads(satir)
        except ValueError:
            continue
        if "id" in m:
            threading.Thread(target=cagir, args=(m,), daemon=True).start()
        elif "cevap" in m:
            b = BEKLE.get(m["cevap"])
            if b:
                b[1] = m.get("r")
                b[0].set()
        elif "olay" in m:
            olay(m)
    cikis()  # Moorline.exe kapandı


def main():
    global HARITA
    # okuyucu en önce: ayar.json ve dinleyici Rust'a sorulur (tek örnek kilidini de Moorline.exe tuttu)
    okuyucu = threading.Thread(target=oku, daemon=True)
    okuyucu.start()
    goz.AYAR_KANAL = lambda alan: sor({"t": "ayar", "yaz": alan})
    goz.IC["sor"] = lambda d: sor(d, 10)
    goz.denetim()
    helm.tepsiye_al, helm.geri_getir = tepsiye_al, geri_getir  # helm.kapat bunları çağırır
    P.update(ad="Moorline", baslik="Moorline", kimlik="moorline.helm")
    helm.ARKA.update(helm.arka_uclar(helm.SAYFALAR))
    kayitli = ayar_oku().get("sayfa")
    P["sayfa"] = kayitli if kayitli in helm.ARKA or kayitli in helm.ARAYUZ_SAYFA else "goz"
    P["p"] = AnaPencere("ana", helm.Kopru(helm.ARKA))
    HARITA = harita(P["p"].api)
    goz.KABUK = SimpleNamespace(pencere=True, on=lambda: P["sayfa"] == "goz" and P["gorunur"] and helm.pencere_on(),
                                yanip=helm.gorev_yanip, baslik=helm.baslik, bosta=helm.bitince_kontrol, js=helm.js,
                                one=helm.pencere_on, goster=geri_getir)
    goz.baslat()
    if not goz.DENEME:  # Kumanda her zaman Moorline'la başlar, Moorline'la biter
        helm.KUMANDA_D["hal"] = "basliyor"
        threading.Thread(target=helm.kumanda_baslat, daemon=True).start()
    os.chdir(KOK)
    gonder({"t": "hazir", "csp": helm.CSP, "ad": goz.AD, "sayfalar": list(helm.ARKA)})
    ana_ac()
    okuyucu.join()


if __name__ == "__main__":
    main()
