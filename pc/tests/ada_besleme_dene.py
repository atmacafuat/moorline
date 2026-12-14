"""Canlı adacık beslemesi (Ses · Göz · Ekran · Kamera) — EKRANSIZ deneme (pencere açmaz; köprü sahte, gerçek çekirdeğe dokunmaz).

  py -3.11 pc/tests/ada_besleme_dene.py

Her sayfa için: (a) sayfa hiç açılmadan oturum başlayınca adacık arka plan yoklamasıyla (≤4 sn) görünür, oturum bitince kalkar;
(b) sayfa açılıp başka sayfaya geçilince adacık görünür, açılır, tek düğme (Durdur) köprüyü çağırır ve adacık kalkar
(Göz'de düğme yok; iş bitince kalkar). Sayfa kaynaklı konsol hatası (window.__hata) yok.
"""
import copy, functools, http.server, sys, threading
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dil_yardim import dil_url  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
PC = Path(__file__).resolve().parents[1]
PORT = 8841
SONUC = []
SAYFALAR = ["goz", "kumanda", "ekran", "kamera", "wake", "ses", "ayarlar"]
CAGRI = []

SES_ACIK = {"surec": True, "ayar": {"yol": "yayin", "tampon": 40, "seviye": .5, "denge": 0, "sessiz": False, "oto": False, "medya_tus": False, "kisayol": False},
            "s": {"tur": "yayin", "yayin": {"link": "usb", "gecikme_ms": 42, "paket": 100, "tampon_ms": 40, "hedef_ms": 40, "dusen": 0, "bosalma": 0},
                  "bt": {"cihazlar": []}, "kisayol": {}, "medya": {}}}
SES_KAPALI = copy.deepcopy(SES_ACIK); SES_KAPALI["ayar"]["yol"] = "kapali"; SES_KAPALI["surec"] = False; SES_KAPALI["s"] = {}
GOZ_ACIK = {"acik": True, "islenenler": [{"id": "a", "adim": "incele"}], "bekleyenler": [{"id": "b"}, {"id": "c"}], "sira": 2, "parti": None,
            "ipler": ["192.168.1.40"], "ad": "MASAUSTU", "port": 8787}
GOZ_BOS = dict(GOZ_ACIK, islenenler=[], bekleyenler=[], sira=0)
EKRAN_AYAR = {"mode": "usb", "ip": "", "code": "", "res": 1, "mbps": 60, "rot": 0, "pos": 2}
EKRAN_ACIK = {"asama": "canli", "surec": True, "ayar": EKRAN_AYAR, "cozunurluk": "2556x1179", "ms": 18, "fps": 60, "mbps": 24}
EKRAN_KAPALI = {"asama": "kapali", "surec": False, "ayar": EKRAN_AYAR}
KAMERA_ACIK = {"asama": "acik", "bagli": True, "fps": 30, "mbps": 8.2, "ayar": {"mode": "usb"}, "state": {}, "caps": {"cameras": []}}
KAMERA_KAPALI = {"asama": "kapali", "ayar": {"mode": "usb"}}

ACIK = {"ses": SES_ACIK, "goz": GOZ_ACIK, "ekran": EKRAN_ACIK, "kamera": KAMERA_ACIK}
KAPALI = {"ses": SES_KAPALI, "goz": GOZ_BOS, "ekran": EKRAN_KAPALI, "kamera": KAMERA_KAPALI}
DUR = {"ses": "yol", "ekran": "durdur", "kamera": "kapat"}  # adacık düğmesinin çağırdığı metot
S = dict(KAPALI)


def kopru(ad, metod, args):
    CAGRI.append([ad, metod])
    if ad == "helm" and metod == "sayfalar":
        return {"sayfalar": SAYFALAR, "tema": "", "ad": "Moorline", "sayfa": "kumanda"}
    if ad == "goz" and metod == "isler":
        return {"isler": [], "projeler": []}
    if ad == "goz" and metod in ("incelemeler", "hatalar"):
        return []
    if ad in S and metod == "durum":
        return S[ad]
    if ad in DUR and metod == DUR[ad]:
        S[ad] = KAPALI[ad]
        return S[ad]
    return None


def bak(ad, kosul, ek=""):
    SONUC.append(bool(kosul))
    print(("GEÇTİ " if kosul else "KALDI ") + ad + (f"  {ek}" if ek else ""), flush=True)


class Sessiz(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


srv = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), functools.partial(Sessiz, directory=str(PC)))
threading.Thread(target=srv.serve_forever, daemon=True).start()
KOPRU_JS = """
window.pywebview = { api: new Proxy({}, { get: (_, ad) => typeof ad !== 'string' || ad === 'then' ? undefined :
  new Proxy({}, { get: (_, m) => typeof m !== 'string' || m === 'then' ? undefined : (...a) => window.__kopru(ad, m, a) }) }) };
"""
GORUNUR = "!document.querySelector('.ada').classList.contains('gone')"
from playwright.sync_api import sync_playwright  # noqa: E402


def bekle(p, js, ms=6000):
    try:
        p.wait_for_function(js, timeout=ms)
        return True
    except Exception:
        return False


with sync_playwright() as pw:
    tar = pw.chromium.launch(headless=True)
    ctx = tar.new_context(viewport={"width": 1200, "height": 760}, device_scale_factor=1, color_scheme="dark")
    ctx.expose_function("__kopru", kopru)
    ctx.add_init_script(KOPRU_JS)
    p = ctx.new_page()
    p.goto(dil_url(f"http://127.0.0.1:{PORT}/arayuz.html"))
    p.evaluate("dispatchEvent(new Event('pywebviewready'))")
    p.wait_for_function("Helm.etkin==='kumanda'", timeout=8000)
    p.wait_for_timeout(5000)  # ilk yoklamalar: hepsi kapalı
    bak("başta adacık gizli", not p.evaluate(GORUNUR))

    # (a) Göz sayfa hiç açılmadan: iş gelir → adacık; biter → kalkar (Göz açıkken hep yoklanır)
    S["goz"] = GOZ_ACIK
    bak("Göz (sayfa kapalıyken) adacık görünür", bekle(p, GORUNUR))
    bak("Göz kompakt değer 3", p.evaluate("document.querySelector('.ada-c').textContent.trim()") == "3", p.evaluate("document.querySelector('.ada-c').textContent"))
    S["goz"] = GOZ_BOS
    bak("Göz iş bitince adacık kalkar", bekle(p, "!" + GORUNUR))

    # (b) her sayfa: aç (oturum açık), başka sayfaya geç → adacık; aç → Durdur → kalkar
    for ad in ("ses", "ekran", "kamera", "goz"):
        S[ad] = ACIK[ad]
        p.evaluate(f"Helm.git('{ad}')"); p.wait_for_timeout(1200)
        bak(f"{ad}: sayfa açıkken adacık gizli", not p.evaluate(GORUNUR))
        p.evaluate("Helm.git('kumanda')")
        bak(f"{ad}: başka sayfada adacık görünür", bekle(p, GORUNUR))
        bak(f"{ad}: adacık bu sayfanın", p.evaluate("document.querySelector('.ada-c').getAttribute('aria-label')") != "",
            p.evaluate("document.querySelector('.ada-c').getAttribute('aria-label')"))
        if ad in DUR:
            p.click(".ada-c"); p.wait_for_timeout(600)
            bak(f"{ad}: adacık açılır", p.evaluate("document.querySelector('.ada').classList.contains('acik')"))
            n = len(CAGRI)
            p.click(".ada-d")
            bak(f"{ad}: Durdur köprüyü çağırır", bekle(p, "1", 500) and [ad, DUR[ad]] in CAGRI[n:])
        else:
            S[ad] = KAPALI[ad]
        bak(f"{ad}: oturum bitince adacık kalkar", bekle(p, "!" + GORUNUR))

    hata = p.evaluate("window.__hata")
    bak("sayfa hatası yok", not hata, str(hata[:3]))
    ctx.close()

    # (a) Ses/Ekran/Kamera sayfa hiç açılmadan (ör. Conch oto bağlanma): yeni bağlam, ilk yanıt açık → adacık; biter → kalkar
    for ad in ("ses", "ekran", "kamera"):
        S.update(KAPALI); S[ad] = ACIK[ad]
        ctx = tar.new_context(viewport={"width": 1200, "height": 760}, color_scheme="dark")
        ctx.expose_function("__kopru", kopru)
        ctx.add_init_script(KOPRU_JS)
        p = ctx.new_page()
        p.goto(dil_url(f"http://127.0.0.1:{PORT}/arayuz.html"))
        p.evaluate("dispatchEvent(new Event('pywebviewready'))")
        p.wait_for_function("Helm.etkin==='kumanda'", timeout=8000)
        bak(f"{ad}: sayfa hiç açılmadan adacık görünür", bekle(p, GORUNUR))
        S[ad] = KAPALI[ad]
        bak(f"{ad}: sayfa hiç açılmadan oturum bitince kalkar", bekle(p, "!" + GORUNUR, 10000))
        hata = p.evaluate("window.__hata")
        bak(f"{ad}: sayfa hatası yok", not hata, str(hata[:3]))
        ctx.close()
    tar.close()
srv.shutdown()
print(f"{sum(SONUC)}/{len(SONUC)} geçti")
sys.exit(0 if all(SONUC) else 1)
