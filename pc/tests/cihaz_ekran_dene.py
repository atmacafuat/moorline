"""Eşleşme akışı (tasarım v3) — EKRANSIZ görüntü denemesi, sahte köprü (pencere açmaz, veri klasörüne dokunmaz).

  py -3.11 pc/tests/cihaz_ekran_dene.py [cikti]     varsayılan pc/tests/ayarlar_ekran/<dil>/ (cihaz-*.png)

Koyu + açık geniş, koyu dar: eşleşme ekranı (QR + kalan süre m:ss + 3 adım) → Sonra eşleşmeyi değiştirmez, sayfalarda
"Telefon bağlı değil" bloğu → Eşleştir ekranı geri açar → telefon okutur: onay kartında iki cihazdaki 6 haneli kod + kalan
süre → Onayla → Bağlandı → Cihazlar çekmecesi (Unut, izinler) → Ayarlar "Telefon ekle" bağlıyken de QR'ı açar.
"""
import functools, http.server, random, re, sys, threading, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dil_yardim import DIL, T, dil_url  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
PC = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PC / "tests" / "ayarlar_ekran" / DIL
PORT = 8835
SONUC = []
SAYFALAR = ["goz", "kumanda", "ekran", "kamera", "wake", "ses", "ayarlar"]
ES = {}
KOPRU_LOG = []

random.seed(7)
QR_SVG = '<svg viewBox="0 0 33 33" shape-rendering="crispEdges"><rect width="33" height="33" fill="#fff"/><path d="' + "".join(
    f"M{x + 4} {y + 4}h1v1h-1z" for y in range(25) for x in range(25)
    if (x < 7 and y < 7 and (x in (0, 6) or y in (0, 6) or 2 <= x <= 4 and 2 <= y <= 4))
    or (x > 17 and y < 7 and (x in (18, 24) or y in (0, 6) or 20 <= x <= 22 and 2 <= y <= 4))
    or (x < 7 and y > 17 and (x in (0, 6) or y in (18, 24) or 2 <= x <= 4 and 20 <= y <= 22))
    or (not (x < 8 and y < 8 or x > 16 and y < 8 or x < 8 and y > 16) and random.random() < .5)) + '" fill="#000"/></svg>'


def sifirla():
    ES.clear()
    ES.update(var=False, bekleyen=[], cihazlar=[], acik=False)


def durum():
    on = [c for c in ES["cihazlar"] if c["onayli"]]
    return {"eslesme": {"var": bool(on), "kimlik": ", ".join(c["ad"] for c in on), "zaman": time.time() - 5 if on else None,
                        "bekleyen": [dict(id=c["id"], ad=c["ad"], ip=c["ip"], olusma=c["olusma"], kod=c["kod"]) for c in ES["cihazlar"] if not c["onayli"]]},
            "cihazlar": ES["cihazlar"], "eslestirme": {"acik": ES["acik"], "kalan": 100 if ES["acik"] else 0}}


def kopru(ad, metod, args):
    KOPRU_LOG.append(f"{ad}.{metod}")
    if ad == "helm":
        if metod == "sayfalar":
            return {"sayfalar": SAYFALAR, "tema": "", "ad": "Moorline", "sayfa": "ayarlar"}
        if metod == "ayarlar":
            return {"surum": "1.4.0", "bagimlilik": []}
        return None
    if ad == "goz":
        if metod == "cihaz_durum":
            return durum()
        if metod == "eslestirme_ac":
            ES["acik"] = True
            return {"svg": QR_SVG, "kalan": 120}
        if metod == "eslestirme_kapat":
            ES["acik"] = False
            return True
        if metod == "cihaz_onayla":
            for c in ES["cihazlar"]:
                if c["id"] == args[0]:
                    c["onayli"] = True
                    c["son"] = time.time()
            return durum()
        if metod == "cihaz_izin":
            for c in ES["cihazlar"]:
                if c["id"] == args[0]:
                    s = set(c["izinler"])
                    (s.add if args[2] else s.discard)(args[1])
                    c["izinler"] = sorted(s)
            return durum()
        if metod == "durum":
            return {"acik": True, "eslesme": durum()["eslesme"], "cihazlar": ES["cihazlar"], "eslestirme": {"acik": ES["acik"]},
                    "islenenler": [], "bekleyenler": [], "ipler": ["192.168.1.40"], "port": 8787, "ad": "MASAUSTU", "ayar": {}}
        if metod in ("incelemeler", "hatalar"):
            return []
        if metod == "canli":
            return {"yeni": 0}
        if metod == "isler":
            return {"isler": [], "projeler": []}
        if metod == "kisi":
            return {"ad": "Ada", "projeler": [], "dil": "tr", "ai_saglayici": "anthropic", "aylik_tavan_dolar": 20, "veri": "42 MB"}
        return None
    if metod != "durum":
        return None
    return {"kumanda": {"hal": "canli", "hazir": True, "ip": "192.168.1.40", "cihazlar": []}, "ekran": {"asama": "kapali"},
            "kamera": {"asama": "kapali"}, "wake": {"acik": True, "canli": []}, "ses": {"surec": False, "eksik": False, "s": {}}}.get(ad)


def okutur():
    ES["cihazlar"].append({"id": "c1", "ad": "Ada'nın iPhone'u", "onayli": False, "izinler": [], "olusma": int(time.time()) - 20,
                           "son": None, "ip": "192.168.1.23", "kod": "432319"})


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
GORUNUR = "s => { const e = document.querySelector(s); return !!e && !!e.getClientRects().length && getComputedStyle(e).visibility !== 'hidden' }"

from playwright.sync_api import sync_playwright  # noqa: E402

OUT.mkdir(parents=True, exist_ok=True)


def ac(tar, tema, w, h):
    sifirla()
    ctx = tar.new_context(viewport={"width": w, "height": h}, device_scale_factor=1.25, color_scheme=tema)
    ctx.expose_function("__kopru", kopru)
    ctx.add_init_script(KOPRU_JS)
    p = ctx.new_page()
    hatalar = []
    p.on("pageerror", lambda e: hatalar.append(str(e)))
    p.on("console", lambda m: m.type == "error" and hatalar.append(m.text))
    p.goto(dil_url(f"http://127.0.0.1:{PORT}/arayuz.html"))
    p.evaluate("dispatchEvent(new Event('pywebviewready'))")
    p.evaluate("document.fonts.ready")
    p.wait_for_function("document.querySelector('.cb-ilk [data-qr] svg') && !document.querySelector('.cb-ilk').hidden", timeout=8000)
    p.wait_for_timeout(900)
    return ctx, p, hatalar


with sync_playwright() as pw:
    tar = pw.chromium.launch(headless=True)
    for tema, w, h in (("dark", 1280, 820), ("light", 1280, 820), ("dark", 600, 900)):
        t = ("koyu" if tema == "dark" else "acik") + ("-dar" if w < 800 else "")
        ctx, p, hatalar = ac(tar, tema, w, h)
        kal = p.inner_text("[data-kalan]")
        bak(f"eşleşme ekranı: QR + kalan süre m:ss ({t})", re.fullmatch(r"[12]:\d\d", kal), kal)
        bak(f"eşleşme ekranı: 3 adım, başlık ({t})", p.evaluate("document.querySelectorAll('.cb-ilk .cb-adim>li:not(.cb-ok)').length") == 3
            and p.inner_text(".cb-ib") == T("Telefonu bağla"))
        bak(f"eşleşme ekranı: yatay taşma yok ({t})", p.evaluate("(()=>{const e=document.querySelector('.cb-ilk');return e.scrollWidth<=e.clientWidth+1})()"))
        bak(f"Sonra düğmesi >=36 px ({t})", p.evaluate("document.querySelector('[data-i=sonra]').getBoundingClientRect().height") >= 36)
        p.screenshot(path=str(OUT / f"cihaz-1-esles-{t}.png"))
        # Sonra: eşleşme değişmez, QR kapanır, sayfalarda nötr blok
        p.click("[data-i=sonra]"); p.wait_for_timeout(300)
        p.evaluate("Helm.git('goz')"); p.wait_for_timeout(700)
        bak(f"Sonra: eşleşme yok kalır, QR penceresi kapanır ({t})", not ES["var"] and not ES["cihazlar"] and not ES["acik"])
        bak(f"Sonra: 'Telefon bağlı değil' bloğu görünür ({t})", p.evaluate(GORUNUR, ".sayfa[data-sayfa=goz] .cb-yokb")
            and T("Telefon bağlı değil") in p.inner_text(".sayfa[data-sayfa=goz] .cb-yokb"))
        bak(f"telefon satırı: bağlı değil ({t})", p.evaluate("document.querySelector('.sayfa[data-sayfa=goz] .rozet').dataset.d") == "yok"
            and p.inner_text(".sayfa[data-sayfa=goz] .rozet .rt") == T("Telefon bağlı değil"))
        p.screenshot(path=str(OUT / f"cihaz-2-bagli-degil-{t}.png"))
        p.click(".sayfa[data-sayfa=goz] .cb-yokb [data-esles]")
        p.wait_for_function("!document.querySelector('.cb-ilk').hidden && document.querySelector('.cb-ilk [data-qr] svg')", timeout=3000)
        bak(f"Eşleştir ekranı geri açar ({t})", ES["acik"])
        # telefon okutur → onay kartı: kod + kalan süre
        okutur(); p.evaluate("Helm.cihazIstek()")
        p.wait_for_function("document.getElementById('cb-onay').open", timeout=3000); p.wait_for_timeout(700)
        bak(f"onay kartı: iki cihazda aynı kod ({t})", p.inner_text(".cb-k6") == "432 319", p.inner_text(".cb-k6"))
        ok = p.inner_text("[data-okalan]")
        bak(f"onay kartı: kalan süre 4:3x-4:4x ({t})", re.fullmatch(r"4:[34]\d", ok), ok)
        bak(f"onay kartı: Onayla odakta, düğmeler >=44 ({t})", p.evaluate("document.activeElement.dataset.o") == "evet"
            and p.evaluate("[...document.querySelectorAll('#cb-onay [data-o]')].every(b=>b.getBoundingClientRect().height>=43.5)"),
            p.evaluate("[document.activeElement.outerHTML.slice(0,80), ...[...document.querySelectorAll('#cb-onay [data-o]')].map(b=>b.getBoundingClientRect().height)]"))
        p.screenshot(path=str(OUT / f"cihaz-3-onay-{t}.png"))
        p.click("#cb-onay [data-o=evet]"); p.wait_for_timeout(700)
        p.screenshot(path=str(OUT / f"cihaz-4-baglandi-{t}.png"))
        p.wait_for_function("document.getElementById('cb-panel').open && document.querySelector('#cb-liste .cb-t')", timeout=4000)
        p.wait_for_timeout(500)
        bak(f"onay sonrası: eşleşti, ekran ve blok kapandı ({t})", ES["cihazlar"][0]["onayli"] and p.evaluate("document.querySelector('.cb-ilk').hidden")
            and not p.evaluate(GORUNUR, ".sayfa[data-sayfa=goz] .cb-yokb"))
        bak(f"çekmece: Unut + izinler kapalı ({t})", p.inner_text("#cb-liste [data-sil]") == T("Unut")
            and p.evaluate("document.querySelectorAll('#cb-liste .cb-t.on').length") == 0)
        p.click("#cb-liste .cb-t[data-i=conch]"); p.wait_for_timeout(300)
        bak(f"izin köprüye gider ({t})", ES["cihazlar"][0]["izinler"] == ["conch"])
        p.click("#cb-liste .cb-t[data-i=ac]"); p.wait_for_timeout(300)
        bak(f"link açma izni kapalı başlar, köprüye gider ({t})", ES["cihazlar"][0]["izinler"] == ["ac", "conch"]
            and p.inner_text("#cb-liste .cb-t[data-i=ac] span") == T("Link aç"))
        p.screenshot(path=str(OUT / f"cihaz-5-cekmece-{t}.png"))
        p.keyboard.press("Escape"); p.wait_for_timeout(300)
        # Ayarlar "Telefon ekle": bağlıyken de QR
        p.evaluate("Helm.git('ayarlar')"); p.wait_for_timeout(700)
        p.wait_for_function("!document.querySelector('#a-ekle').hidden", timeout=3000)
        p.click("#a-ekle")
        p.wait_for_function("!document.querySelector('.cb-ilk').hidden && document.querySelector('.cb-ilk [data-qr] svg')", timeout=3000)
        p.wait_for_timeout(1300)
        bak(f"Telefon ekle: bağlıyken QR açık kalır ({t})", p.evaluate("!document.querySelector('.cb-ilk').hidden"))
        p.click("[data-i=sonra]"); p.wait_for_timeout(300)
        bak(f"Sonra: bağlıyken blok yok ({t})", not p.evaluate(GORUNUR, ".sayfa[data-sayfa=goz] .cb-yokb") and p.evaluate("document.querySelector('.cb-ilk').hidden"))
        bak(f"konsol hatası yok ({t})", not hatalar, hatalar[:3])
        ctx.close()
    tar.close()
srv.shutdown()
print(f"\n{sum(SONUC)}/{len(SONUC)} geçti · görüntüler: {OUT}")
sys.exit(0 if all(SONUC) else 1)
