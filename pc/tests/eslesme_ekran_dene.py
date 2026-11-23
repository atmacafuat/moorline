"""Eşleşme akışı — EKRANSIZ görüntü denemesi (pencere açmaz; 8787/8788/8790'a dokunmaz; veri geçici klasörde).

  py -3.11 pc/tests/eslesme_ekran_dene.py [cikti]     varsayılan pc/tests/eslesme_ekran/

arayuz.html headless Chromium'da, köprü sahte; goz.cihaz_durum/eslestirme_ac/cihaz_* gerçek guven.py'ye gider
(MOORLINE_VERI geçici). Adımlar (koyu + açık): ilk açılış kartı (QR kendiliğinden) → telefon QR'ı okutur (gerçek
guven.eslestir) → Wake sayfasındayken onay kartı ≤1 sn → Onayla → Bağlandı → Cihazlar paneli (izinler kapalı) → izin aç.
"""
import functools, http.server, os, sys, tempfile, threading, time
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
GOZ = Path(__file__).resolve().parents[1]
os.environ["MOORLINE_VERI"] = tempfile.mkdtemp(prefix="moorline-eslesme-")
sys.path.insert(0, str(GOZ))
import base64  # noqa: E402
import guven  # noqa: E402

OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else GOZ / "tests" / "eslesme_ekran"
PORT = 8817
SONUC = []


def kopru(ad, metod, args):
    if ad == "helm":
        return {"sayfalar": ["goz", "wake", "ayarlar"], "tema": "", "ad": "Moorline", "sayfa": "goz"} if metod == "sayfalar" else None
    if ad == "kumanda" and metod == "eylemler":
        return {"eylemler": [{"id": "spotify", "ad": "Spotify", "tur": "uygulama"}, {"id": "obs", "ad": "OBS", "tur": "uygulama"}]}
    if ad == "goz":
        d = lambda: {"eslesme": guven.eslesme_ozet(), "cihazlar": guven.cihazlar(), "eslestirme": guven.eslestirme_durum()}
        if metod == "cihaz_durum":
            return d()
        if metod == "eslestirme_ac":
            return guven.eslestirme_ac(PORT, ["192.168.1.40"], "MASAUSTU")
        if metod == "eslestirme_kapat":
            guven.eslestirme_kapat(); return d()
        if metod == "cihaz_onayla":
            guven.onayla(args[0]); return d()
        if metod == "cihaz_kaldir":
            guven.iptal(args[0]); return d()
        if metod == "cihaz_izin":
            guven.izin(*args); return d()
    return None


def bak(ad, kosul, ek=""):
    SONUC.append(bool(kosul))
    print(("GEÇTİ " if kosul else "KALDI ") + ad + (f"  {ek}" if ek else ""), flush=True)


class Sessiz(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


srv = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), functools.partial(Sessiz, directory=str(GOZ)))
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
        for c in guven.cihazlar():
            guven.iptal(c["id"])
        ctx = tar.new_context(viewport={"width": 1280, "height": 800}, device_scale_factor=1.25, color_scheme=tema)
        ctx.expose_function("__kopru", kopru)
        ctx.add_init_script(KOPRU_JS)
        p = ctx.new_page()
        hatalar = []
        p.on("pageerror", lambda e: hatalar.append(str(e)) if "cihaz" in (e.stack or "") or "kabuk" in (e.stack or "") else None)
        p.goto(f"http://127.0.0.1:{PORT}/arayuz.html")
        p.evaluate("dispatchEvent(new Event('pywebviewready'))")
        p.evaluate("document.fonts.ready")
        p.evaluate("document.getElementById('kurulum').open&&document.getElementById('kurulum').close()")
        # 1) ilk açılış: QR kendiliğinden
        p.wait_for_function("document.querySelector('.cb-ilk [data-qr] svg')&&!document.querySelector('.cb-ilk').hidden", timeout=8000)
        p.wait_for_function("!document.querySelector('.cb-ilk').getAnimations({subtree:true}).some(a=>a.playState==='running'&&a.effect.getTiming().iterations===1&&a.effect.getTiming().duration<5000)", timeout=8000)
        p.wait_for_timeout(300)
        p.screenshot(path=str(OUT / f"1-ilk-acilis-{t}.png"))
        bak(f"ilk açılış kartı + QR ({t})", True)
        bak(f"çip 'Telefon yok' ({t})", p.evaluate("document.querySelector('.rozet').dataset.d") == "yok")
        # 2) başka sayfaya geç (Wake), telefon QR'ı okutur
        p.click("[data-i=sonra]")
        p.evaluate("Helm.git('wake')"); p.wait_for_timeout(800)
        sir = guven.ESLESME.get("sir")
        bak(f"panel/kart kapalıyken QR penceresi kapandı ({t})", not sir)
        guven.eslestirme_ac(PORT, ["192.168.1.40"], "MASAUSTU")
        t0 = time.time()
        k, _ = guven.eslestir(base64.urlsafe_b64encode(guven.ESLESME["sir"]).decode(), "Fuat'ın iPhone'u", "192.168.1.23")
        p.wait_for_function("document.getElementById('cb-onay').open", timeout=3000)
        bak(f"onay kartı ≤1.2 sn ({t})", time.time() - t0 <= 1.2, f"{time.time() - t0:.2f} sn")
        p.wait_for_timeout(500)
        bak(f"çip 'onay bekliyor' ({t})", p.evaluate("document.querySelector('.sayfa:not([hidden]) .rozet').dataset.d") == "bekliyor")
        p.screenshot(path=str(OUT / f"2-onay-karti-{t}.png"))
        # 3) Onayla → Bağlandı
        p.click("#cb-onay [data-o=evet]"); p.wait_for_timeout(700)
        p.screenshot(path=str(OUT / f"3-baglandi-{t}.png"))
        guven.gorundu(guven.cihazlar()[0]["id"], "192.168.1.23")  # telefon onaydan hemen sonra yoklar
        bak(f"cihaz onaylandı ({t})", guven.cihazlar()[0]["onayli"] and guven.cihazlar()[0]["izinler"] == [])
        # 4) panel açılır, izinler kapalı; bir izni aç
        p.wait_for_function("document.getElementById('cb-panel').open&&document.querySelector('#cb-liste .cb-t')", timeout=4000)
        p.wait_for_timeout(700)
        p.screenshot(path=str(OUT / f"4-cihazlar-paneli-{t}.png"))
        bak(f"tüm izinler kapalı başlar ({t})", p.evaluate("document.querySelectorAll('#cb-liste .cb-t.on').length") == 0)
        p.click("#cb-liste .cb-t[data-i=ses]"); p.click("#cb-liste .cb-t[data-i=kilitle]"); p.wait_for_timeout(1300)
        bak(f"izin açıldı ({t})", guven.cihazlar()[0]["izinler"] == ["kilitle", "ses"], guven.cihazlar()[0]["izinler"])
        p.screenshot(path=str(OUT / f"5-izinler-acik-{t}.png"))
        bak(f"cihaz varken panelde QR kapalı, eşleşme penceresi yok ({t})", not guven.eslestirme_durum()["acik"] and not p.evaluate("!!document.querySelector('#cb-panel [data-qr] svg')"))
        p.click("[data-p=yeni]"); p.wait_for_function("document.querySelector('#cb-panel [data-qr] svg')", timeout=3000)
        bak(f"'Yeni telefon' QR'ı açar ({t})", guven.eslestirme_durum()["acik"])
        p.keyboard.press("Escape"); p.wait_for_timeout(1200)
        bak(f"çip 'bağlı' ({t})", p.evaluate("document.querySelector('.sayfa:not([hidden]) .rozet').dataset.d") == "bagli")
        bak(f"sayfa hatası yok ({t})", not hatalar, hatalar[:2])
        ctx.close()
    tar.close()
srv.shutdown()
print(f"\n{sum(SONUC)}/{len(SONUC)} geçti · görüntüler: {OUT}")
sys.exit(0 if all(SONUC) else 1)
