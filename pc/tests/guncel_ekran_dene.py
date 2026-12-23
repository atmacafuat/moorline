"""Güncelleme düğmesi — EKRANSIZ görüntü denemesi (pencere açmaz; köprü sahte).

  py -3.11 pc/tests/guncel_ekran_dene.py [cikti]     varsayılan pc/tests/guncel_ekran/<dil>

Koyu + açık: yok (düğme gizli), var, iniyor %40, hazır + soru, hata. Basınca indir çağrılır, hazırda soru açılır,
"Sonra" düğmeyi hazır bırakır, "Yeniden başlat" guncel_kur çağırır; iş sürerken soru süren işi yazar; hata türleri tost gösterir; konsol hatası yok.
"""
import functools, http.server, sys, threading
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dil_yardim import DIL, T, dil_url  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
PC = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PC / "tests" / "guncel_ekran" / DIL
PORT = 8831
SONUC, CAGRI = [], []
DURUM = {"v": None, "mesgul": None}


def kopru(ad, metod, args):
    if ad == "helm":
        CAGRI.append(metod)
        if metod == "sayfalar":
            return {"sayfalar": ["goz", "kumanda", "ekran", "kamera", "wake", "ses", "ayarlar"], "tema": "", "ad": "Moorline", "sayfa": "kumanda"}
        if metod == "guncel":
            return DURUM["v"]
        if metod == "mesgul_ayrinti":
            return DURUM["mesgul"]
    if ad == "goz" and metod == "isler":
        return {"isler": [], "projeler": []}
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
from playwright.sync_api import sync_playwright  # noqa: E402

OUT.mkdir(parents=True, exist_ok=True)

with sync_playwright() as pw:
    tar = pw.chromium.launch(headless=True)
    for tema in ("dark", "light"):
        t = "koyu" if tema == "dark" else "acik"
        DURUM["v"] = None
        ctx = tar.new_context(viewport={"width": 1100, "height": 720}, device_scale_factor=1.25, color_scheme=tema)
        ctx.expose_function("__kopru", kopru)
        ctx.add_init_script(KOPRU_JS)
        p = ctx.new_page()
        hatalar = []
        p.on("pageerror", lambda e: hatalar.append(str(e)))
        p.on("console", lambda m: m.type == "error" and hatalar.append(m.text))
        p.goto(dil_url(f"http://127.0.0.1:{PORT}/arayuz.html"))
        p.evaluate("dispatchEvent(new Event('pywebviewready'))")
        p.wait_for_function("Helm.etkin==='kumanda'", timeout=8000)
        p.wait_for_timeout(700)
        bak(f"durum yok: düğme gizli ({t})", p.evaluate("document.querySelector('.gun').hidden"))

        def kare(ad, v, bekle=350):
            p.evaluate("v => Helm.guncel(v)", v)
            p.wait_for_timeout(bekle)
            p.screenshot(path=str(OUT / f"{ad}-{t}.png"))
            p.screenshot(path=str(OUT / f"{ad}-{t}-yakin.png"), clip={"x": 0, "y": 420, "width": 260, "height": 300})

        kare("1-var", {"d": "var", "s": "1.0.5"})
        bak(f"var: görünür, sürüm yazılı ({t})", p.evaluate("!document.querySelector('.gun').hidden && document.querySelector('.gun .g-s').textContent==='1.0.5'"))
        CAGRI.clear(); p.click(".gun"); p.wait_for_timeout(150)
        bak(f"var: basınca indir çağrıldı ({t})", "guncel_indir" in CAGRI, CAGRI)
        kare("2-iniyor-40", {"d": "iniyor", "s": "1.0.5", "p": 40})
        bak(f"iniyor: %40 ({t})", p.evaluate("document.querySelector('.gun .g-s').textContent") == "40%")
        kare("3-hazir-soru", {"d": "hazir", "s": "1.0.5"}, 500)
        bak(f"hazır: soru açıldı ({t})", p.evaluate("!!document.querySelector('.kapanis [data-m=kur]')"))
        p.click(".kapanis [data-m=sonra]"); p.wait_for_timeout(200)
        bak(f"Sonra: soru kapandı, düğme hazır ({t})", p.evaluate("!document.querySelector('.kapanis') && document.querySelector('.gun').dataset.d==='hazir'"))
        p.screenshot(path=str(OUT / f"4-hazir-sonra-{t}-yakin.png"), clip={"x": 0, "y": 420, "width": 260, "height": 300})
        p.click(".gun"); p.wait_for_timeout(300)
        CAGRI.clear(); p.click(".kapanis [data-m=kur]"); p.wait_for_timeout(150)
        bak(f"Yeniden başlat: guncel_kur çağrıldı ({t})", "guncel_kur" in CAGRI, CAGRI)
        DURUM["mesgul"] = {"goz": 0, "wake": 1, "ekran": 0}
        kare("6-hazir-mesgul", {"d": "hazir", "s": "1.0.5", "sor": True}, 500)
        bak(f"iş sürerken soru aktarımı yazar, Sonra öne çıkar ({t})", p.inner_text(".kapanis p") == T("Aktarım sürüyor")
            and p.evaluate("document.activeElement.dataset.m") == "sonra")
        p.click(".kapanis [data-m=sonra]")
        DURUM["mesgul"] = None
        p.evaluate("Helm.kapanisSor({goz: 2, wake: 1})")
        bak(f"kapanış kutusu aktarımı yazar, 'bitince' yok ({t})", T("Aktarım sürüyor") in p.inner_text(".kapanis #kpb")
            and p.evaluate("!document.querySelector('.kapanis [data-m=bitince]')"))
        p.click(".kapanis [data-m=vazgec]")
        kare("5-hata", {"d": "hata", "s": "1.0.5"})
        for k, m in ((None, "İndirilemedi, tekrar dene"), ("kur", "Kurulamadı, tekrar dene"), ("gecici", "Geçici klasörde kurulu, yeniden kur")):
            p.evaluate("v => Helm.guncel(v)", {"d": "hata", "s": "1.0.5", "k": k})
            bak(f"hata {k or 'indirme'}: tost ({t})", p.evaluate("document.querySelector('#tostlar .tost:last-child .t').textContent") == T(m))
        bak(f"hata: tekrar simgesi ({t})", p.evaluate("getComputedStyle(document.querySelector('.gun .g-tekrar')).display") != "none")
        p.evaluate("Helm.guncel(null)")
        bak(f"null: gizli ({t})", p.evaluate("document.querySelector('.gun').hidden"))
        bak(f"konsol hatası yok ({t})", not hatalar, hatalar[:3])
        ctx.close()
    tar.close()
srv.shutdown()
print(f"\n{sum(SONUC)}/{len(SONUC)} geçti · görüntüler: {OUT}")
sys.exit(0 if all(SONUC) else 1)
