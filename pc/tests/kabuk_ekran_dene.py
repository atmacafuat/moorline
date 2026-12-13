"""Kabuk (ray, başlık, telefon satırı, canlı adacık) — EKRANSIZ görüntü denemesi (pencere açmaz; köprü sahte).

  py -3.11 pc/tests/kabuk_ekran_dene.py [cikti]     varsayılan pc/tests/kabuk_ekran/<dil>

Koyu + açık, 1200×760: ray sırası ve görünen adlar, seçili öğe, telefon satırı, adacık (kompakt, açık, döner, ilgili sayfada gizli,
boşalınca kapanır, Enter/Escape, tek düğme, flaş ≤2 sn kapanır), kabuk kaynaklı konsol hatası yok.
"""
import functools, http.server, sys, threading
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dil_yardim import DIL, dil_url  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
PC = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PC / "tests" / "kabuk_ekran" / DIL
PORT = 8833
SONUC = []
SAYFALAR = ["goz", "kumanda", "ekran", "kamera", "wake", "ses", "ayarlar"]


def kopru(ad, metod, args):
    if ad == "helm" and metod == "sayfalar":
        return {"sayfalar": SAYFALAR, "tema": "", "ad": "Moorline", "sayfa": "kumanda"}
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
WAKE = """{sayfa:'wake', ikon:'wake', deger:'%42', p:.42, baslik:'Ekran Kaydı 2026-12-09 14.32.mov', alt:"iPhone → PC · İndirilenler\\\\Aktarım",
  alt2:'90 / 214 MB', hiz:'31,5 MB/sn', dugme:{ad:'Durdur', f:()=>{window.__durdu=1}}}"""
from playwright.sync_api import sync_playwright  # noqa: E402

OUT.mkdir(parents=True, exist_ok=True)

with sync_playwright() as pw:
    tar = pw.chromium.launch(headless=True)
    for tema in ("dark", "light"):
        t = "koyu" if tema == "dark" else "acik"
        ctx = tar.new_context(viewport={"width": 1200, "height": 760}, device_scale_factor=1, color_scheme=tema)
        ctx.expose_function("__kopru", kopru)
        ctx.add_init_script(KOPRU_JS)
        p = ctx.new_page()
        hatalar = []
        # yalnız kabuktan doğan hatalar (sahte köprü boş döner; sayfaların kendi hataları bu denemenin konusu değil)
        p.on("pageerror", lambda e: "kabuk.js" in ((e.stack or "").split("\n    at ") + ["", ""])[1] and hatalar.append(str(e)))
        p.goto(dil_url(f"http://127.0.0.1:{PORT}/arayuz.html"))
        p.evaluate("dispatchEvent(new Event('pywebviewready'))")
        p.wait_for_function("Helm.etkin==='kumanda'", timeout=8000)
        p.wait_for_timeout(700)

        sira = p.evaluate("[...document.querySelectorAll('.ray .rd')].map(b=>b.dataset.s)")
        bak(f"ray sırası ({t})", sira == ["goz", "wake", "kumanda", "ekran", "kamera", "ses", "ayarlar"], str(sira))
        adlar = p.evaluate("[...document.querySelectorAll('.ray .rd .re')].map(e=>e.offsetHeight>0 && e.textContent.trim())")
        bak(f"ray adları görünür ({t})", all(adlar), str(adlar))
        bak(f"Ayarlar rayın dibinde ({t})", p.evaluate("(()=>{const b=document.querySelector('.rd[data-s=ayarlar]');return b.getBoundingClientRect().bottom>innerHeight-40})()"))
        bak(f"seçili: kumanda aria-current ({t})", p.evaluate("document.querySelector('.rd[aria-current=page]')?.dataset.s") == "kumanda")
        bak(f"ray düğmesi ≥44 px ({t})", p.evaluate("(()=>{const r=document.querySelector('.rd').getBoundingClientRect();return r.width>=44&&r.height>=44})()"))
        bak(f"telefon satırı başlık altında ({t})", p.evaluate("!!document.querySelector('.sayfa:not([hidden]) .sbas .rozet[data-d=yok]')"))
        bak(f"adacık boşken gizli ({t})", p.evaluate("document.querySelector('.ada').classList.contains('gone')"))
        p.screenshot(path=str(OUT / f"kabuk-{t}.png"))

        p.evaluate(f"Helm.telefon({{d:'bagli', t:\"Ada'nın iPhone'u · Wi-Fi · %64\"}}); Helm.ada('wake', {WAKE})")
        p.wait_for_timeout(900)
        bak(f"adacık görünür (başka sayfada) ({t})", p.evaluate("!document.querySelector('.ada').classList.contains('gone')"))
        bak(f"kompakt değer ({t})", "%42" in p.evaluate("document.querySelector('.ada-c').textContent"))
        p.screenshot(path=str(OUT / f"kabuk-ada-{t}.png"))

        p.focus(".ada-c"); p.keyboard.press("Enter"); p.wait_for_timeout(900)
        bak(f"Enter ile açılır ({t})", p.evaluate("document.querySelector('.ada').classList.contains('acik') && document.querySelector('.ada-c').getAttribute('aria-expanded')==='true'"))
        p.screenshot(path=str(OUT / f"kabuk-ada-acik-{t}.png"))
        p.keyboard.press("Escape"); p.wait_for_timeout(300)
        bak(f"Escape ile kapanır ({t})", p.evaluate("!document.querySelector('.ada').classList.contains('acik')"))

        p.click(".ada-c"); p.wait_for_timeout(600)
        p.click(".ada-d"); p.wait_for_timeout(200)
        bak(f"tek düğme çağrılır ({t})", p.evaluate("window.__durdu===1"))

        p.click(".ada-c"); p.wait_for_timeout(400)
        p.mouse.click(600, 500); p.wait_for_timeout(300)
        bak(f"dışarı tıklayınca kapanır ({t})", p.evaluate("!document.querySelector('.ada').classList.contains('acik')"))

        p.click(".ada-c"); p.wait_for_timeout(300)
        p.evaluate("Helm.ada('wake', {sayfa:'wake', ikon:'wake', deger:'%50'})"); p.wait_for_timeout(300)
        bak(f"açık içerik boşalınca kapanır ({t})", p.evaluate("!document.querySelector('.ada').classList.contains('acik')"))

        p.evaluate("Helm.git('wake')"); p.wait_for_timeout(400)
        bak(f"ilgili sayfada gizli ({t})", p.evaluate("document.querySelector('.ada').classList.contains('gone')"))
        p.evaluate("Helm.git('kumanda')"); p.wait_for_timeout(400)
        bak(f"başka sayfaya dönünce görünür ({t})", p.evaluate("!document.querySelector('.ada').classList.contains('gone')"))

        p.evaluate("Helm.ada('ses', {sayfa:'ses', ikon:'ses', deger:'58 ms'})")
        once = p.evaluate("document.querySelector('.ada-c').textContent")
        p.wait_for_timeout(4300)
        sonra = p.evaluate("document.querySelector('.ada-c').textContent")
        bak(f"iki işte 4 sn'de döner ({t})", once != sonra, f"{once!r} → {sonra!r}")
        p.evaluate("Helm.pencere(false)")
        bak(f"pencere gizliyken adacık gizli ({t})", p.evaluate("document.querySelector('.ada').classList.contains('gone')"))
        p.evaluate("Helm.pencere(true); Helm.ada('ses', null); Helm.ada('wake', null)"); p.wait_for_timeout(300)
        bak(f"işler bitince gizli ({t})", p.evaluate("document.querySelector('.ada').classList.contains('gone')"))

        p.evaluate("Helm.adaFlas({ikon:'check', baslik:'Bağlandı', alt:\"Ada'nın iPhone'u\", ton:'g'})"); p.wait_for_timeout(700)
        bak(f"flaş açık ({t})", p.evaluate("document.querySelector('.ada').classList.contains('acik') && !document.querySelector('.ada').classList.contains('gone')"))
        p.screenshot(path=str(OUT / f"kabuk-flas-{t}.png"))
        p.wait_for_timeout(1700)
        bak(f"flaş ≤2 sn kapanır ({t})", p.evaluate("document.querySelector('.ada').classList.contains('gone')"))

        p.evaluate("Helm.git('ayarlar')"); p.wait_for_timeout(900)
        p.screenshot(path=str(OUT / f"kabuk-ayarlar-{t}.png"))
        bak(f"kabuk hatası yok ({t})", not hatalar, str(hatalar[:3]))
        ctx.close()
    tar.close()
srv.shutdown()
print(f"{sum(SONUC)}/{len(SONUC)} geçti · kareler: {OUT}")
sys.exit(0 if all(SONUC) else 1)
