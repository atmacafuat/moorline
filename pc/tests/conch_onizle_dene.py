"""Conch sayfası — EKRANSIZ görüntü denemesi (pencere açmaz, ses.exe başlatmaz).

  py -3.11 pc/tests/conch_onizle_dene.py [cikti]    varsayılan geçici klasör

arayuz.html headless Chromium'da, pywebview köprüsü sahte; ses.durum() Python'daki sahte durumu döner (yayında paket
sayacı gerçek zamanla 100/sn artar). Durumlar: kapalı, bağlanıyor, akıyor, kopuk, bt — koyu ve açık; akıyor için 6 kare.
Ayrıca: boştayken (bağlı, akış yok) rAF karesi yok; azaltılmış harekette halka/dalga döngüsü yok; sayfa hatası yok.
"""
import copy, functools, http.server, sys, tempfile, threading, time
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
GOZ = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="conch-ekran-"))
AYAR = {"yol": "yayin", "bt_id": "", "oto": True, "seviye": .8, "sessiz": False, "denge": 0.0, "tampon": 40, "kisayol": True}
CIHAZ = [{"id": "bt-1", "ad": "iPhone"}, {"id": "bt-2", "ad": "iPad Air"}]
KIS = {"acik": True, "sessiz": False, "artir": True, "azalt": True}   # Ctrl+Alt+M başka uygulamada
T0 = time.time()


def yayin(link):
    return {"acik": True, "link": link, "bagli": bool(link), "caliyor": bool(link), "tampon_ms": 41.3 if link else 0, "hedef_ms": 40,
            "gecikme_ms": 58 if link else 0, "dusen": 0, "bosalma": 0, "paket": int((time.time() - T0) * 100) if link else 0, "oran": 1.0, "hata": ""}


DURUM = {"ad": "kapali"}


def durum():
    ad = DURUM["ad"]
    a = dict(AYAR, yol={"kapali": "kapali", "bt": "bt"}.get(ad, "yayin"))
    if ad == "bt":
        a["bt_id"] = "bt-1"
    if ad == "kapali":
        return {"ayar": a, "surec": False, "s": {}}
    s = {"tur": "durum", "kisayol": KIS, "bt": {"asama": "bagli" if ad == "bt" else "", "id": "bt-1" if ad == "bt" else "", "ad": CIHAZ[0]["ad"] if ad == "bt" else "",
                                               "ses_oturum": 1, "cihazlar": CIHAZ, "hata": ""},
         "yayin": yayin("usb" if ad in ("akiyor", "bagli") else "")}
    if ad == "bagli":
        s["yayin"]["paket"] = 5000   # bağlı ama paket artmıyor → akış yok
    return {"ayar": a, "surec": True, "s": copy.deepcopy(s)}


def kopru(ad, metod, args):
    if ad == "helm":
        return {"sayfalar": ["goz", "ses", "ayarlar"], "tema": "", "ad": "Moorline", "sayfa": "ses"} if metod == "sayfalar" else None
    if ad == "ses":
        return durum() if metod in ("durum", "ayar", "yol", "bt_baglan", "bt_kes") else None
    return None


class Sessiz(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


srv = http.server.ThreadingHTTPServer(("127.0.0.1", 8809), functools.partial(Sessiz, directory=str(GOZ)))
threading.Thread(target=srv.serve_forever, daemon=True).start()
KOPRU_JS = """
window.pywebview = { api: new Proxy({}, { get: (_, ad) => typeof ad !== 'string' || ad === 'then' ? undefined :
  new Proxy({}, { get: (_, m) => typeof m !== 'string' || m === 'then' ? undefined : (...a) => window.__kopru(ad, m, a) }) }) };
window.__raf = 0; const _r = requestAnimationFrame; window.requestAnimationFrame = f => (window.__raf++, _r(f));
"""
SONUC = []


def halka(p):
    return p.evaluate("getComputedStyle(document.querySelector('.sayfa[data-sayfa=\"ses\"] .cn-kab .hl')).animationName")


def bak(ad, kosul, ek=""):
    SONUC.append(bool(kosul))
    print(("GEÇTİ " if kosul else "KALDI ") + ad + (f"  {ek}" if ek else ""), flush=True)


from playwright.sync_api import sync_playwright  # noqa: E402

OUT.mkdir(parents=True, exist_ok=True)
try:
    with sync_playwright() as pw:
        tar = pw.chromium.launch(headless=True)
        for tema in ("dark", "light"):
            t = "koyu" if tema == "dark" else "acik"
            ctx = tar.new_context(viewport={"width": 1280, "height": 800}, device_scale_factor=1.25, color_scheme=tema)
            ctx.expose_function("__kopru", kopru)
            ctx.add_init_script(KOPRU_JS)
            p = ctx.new_page()
            hatalar = []
            p.on("pageerror", lambda e: hatalar.append(str(e)) if "ses" in (e.stack or "") or "kabuk" in (e.stack or "") else None)
            DURUM["ad"] = "kapali"
            p.goto("http://127.0.0.1:8809/arayuz.html")
            p.evaluate("dispatchEvent(new Event('pywebviewready'))")
            p.wait_for_selector('[data-sayfa="ses"] .cn', timeout=15000)
            p.evaluate("document.fonts.ready")

            def kip(ad, bekle=1600):
                DURUM["ad"] = ad
                p.wait_for_timeout(bekle)
                return p.get_attribute('[data-sayfa="ses"] .cn', "data-an")

            def cek(ad):
                p.screenshot(path=str(OUT / f"conch-{ad}-{t}.png"))

            p.wait_for_timeout(900); cek("kapali")
            bak(f"kapalı ({t})", p.get_attribute('[data-sayfa="ses"] .cn', "data-an") == "kapali")
            # Conch açılınca (gonder→ciz) yoklama başlar: güç düğmesiyle aç
            DURUM["ad"] = "bagliyor"; p.click('[data-sayfa="ses"] .cn-guc'); p.wait_for_timeout(700)
            cek("bagliyor")
            ad_ = halka(p)
            bak(f"bağlanıyor: halka döngüsü ({t})", p.get_attribute('[data-sayfa="ses"] .cn', "data-an") == "bagliyor" and ad_ == "cn-halka", ad_)
            bak(f"kısayol çakışması işareti ({t})", p.evaluate("document.querySelector('[data-sayfa=ses] kbd[data-k=sessiz]').classList.contains('cakisma')"))
            an = kip("akiyor", 2600)
            bak(f"akıyor ({t})", an == "akiyor", an)
            for i in range(6):
                p.wait_for_timeout(90)
                p.locator('.sayfa[data-sayfa="ses"] .cn-sahne').screenshot(path=str(OUT / f"conch-akiyor-{t}-kare{i + 1}.png"))
            cek("akiyor")
            r0 = p.evaluate("window.__raf"); p.wait_for_timeout(500); r1 = p.evaluate("window.__raf")
            bak(f"akarken rAF ~30/sn ({t})", 8 <= r1 - r0 <= 40, r1 - r0)
            # kopuk: akıştan bağlanıyora; toplama anının görüntüsü
            DURUM["ad"] = "bagliyor"
            p.wait_for_function("document.querySelector('[data-sayfa=ses] .cn').classList.contains('kopuk')", timeout=3000)
            p.wait_for_timeout(110); cek("kopuk")
            bak(f"kopunca halka bir kez toplanır ({t})", halka(p) == "cn-topla")
            p.wait_for_timeout(800)
            bak(f"kopuk sınıfı kalkar ({t})", not p.evaluate("document.querySelector('[data-sayfa=ses] .cn').classList.contains('kopuk')"))
            # bağlı, paket artmıyor: dalga düz, kare yok
            kip("bagli", 2600)
            r0 = p.evaluate("window.__raf"); p.wait_for_timeout(800); r1 = p.evaluate("window.__raf")
            bak(f"bağlı ama akış yok: rAF yok ({t})", r1 - r0 == 0, r1 - r0)
            # Bluetooth: kart geçişi
            p.click('[data-sayfa="ses"] .cn-yol[data-v="bt"]'); DURUM["ad"] = "bt"; p.wait_for_timeout(1500); cek("bt")
            bak(f"Bluetooth yolu ({t})", p.get_attribute('[data-sayfa="ses"] .cn', "data-yol") == "bt")
            tasma = p.evaluate("document.querySelector('[data-sayfa=ses] .govde').scrollWidth - document.querySelector('[data-sayfa=ses] .govde').clientWidth")
            bak(f"yatay taşma yok ({t})", tasma <= 0, tasma)
            if t == "koyu":   # dar pencere
                p.set_viewport_size({"width": 820, "height": 900}); DURUM["ad"] = "akiyor"
                p.click('[data-sayfa="ses"] .cn-yol[data-v="yayin"]'); p.wait_for_timeout(2600); cek("dar")
                p.set_viewport_size({"width": 1280, "height": 800})
            bak(f"sayfa hatası yok ({t})", not hatalar, hatalar[:2])
            ctx.close()
        # azaltılmış hareket
        ctx = tar.new_context(viewport={"width": 1280, "height": 800}, reduced_motion="reduce", color_scheme="dark")
        ctx.expose_function("__kopru", kopru); ctx.add_init_script(KOPRU_JS)
        p = ctx.new_page(); DURUM["ad"] = "akiyor"
        p.goto("http://127.0.0.1:8809/arayuz.html"); p.evaluate("dispatchEvent(new Event('pywebviewready'))")
        p.wait_for_selector('[data-sayfa="ses"] .cn'); p.wait_for_timeout(2600)
        r0 = p.evaluate("window.__raf"); p.wait_for_timeout(600); r1 = p.evaluate("window.__raf")
        bak("azaltılmış hareket: dalga döngüsü yok", r1 - r0 <= 1, r1 - r0)
        DURUM["ad"] = "bagliyor"; p.wait_for_timeout(1500)
        bak("azaltılmış hareket: halka animasyonu yok", halka(p) == "none")
        ctx.close()
        tar.close()
finally:
    srv.shutdown()
print(f"conch-onizle: {sum(SONUC)}/{len(SONUC)}  ekranlar: {OUT}")
