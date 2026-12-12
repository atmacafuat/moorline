"""Tepsi açılır paneli (pc/helm/tepsi.html) — EKRANSIZ Playwright kabulü (pencere açmaz, köprü sahte).

  py -3.11 pc/tests/tepsi_ekran_dene.py [cikti]     varsayılan pc/tests/tepsi_ekran/

1x ve 2x ölçek, koyu + açık: iPhone adı, pil, son aktarım, 3 eylem etiketi görünür; eylem tıkları köprüye gider;
telefon yokken Gönder/Ekran karesi kapalı; konsol hatası yok; yatay/dikey taşma yok; PNG boyutu ölçekle eşleşir.
"""
import functools, http.server, struct, sys, threading
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
PC = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PC / "tests" / "tepsi_ekran"
OUT.mkdir(parents=True, exist_ok=True)
PORT = 8831
W, H = 320, 236
SONUC = []

SAHTE = """
window.__cagri = [];
window.__var = %s;
window.pywebview = { api: new Proxy({}, { get: (_, k) => async () => {
  window.__cagri.push(k);
  if (k !== 'durum') return true;
  return window.__var
    ? { var: true, ad: 'iPhone 17 Pro', pil: 82, sarj: true, cevrim: true, simdi: 1000,
        son: { yon: 'gelen', ad: '<b>IMG_4821</b>.HEIC', boy: 3481000, durum: 'tamam', zaman: 820 } }
    : { var: false, ad: '', pil: null, sarj: false, cevrim: false, simdi: 1000, son: null };
} }) };
addEventListener('DOMContentLoaded', () => dispatchEvent(new Event('pywebviewready')));
"""


def bak(ad, kosul, ek=""):
    SONUC.append(bool(kosul))
    print(("GECTI " if kosul else "KALDI ") + ad + (f"  ({ek})" if ek and not kosul else ""))


class Sessiz(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


srv = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), functools.partial(Sessiz, directory=str(PC)))
threading.Thread(target=srv.serve_forever, daemon=True).start()

from playwright.sync_api import sync_playwright  # noqa: E402

with sync_playwright() as pw:
    tar = pw.chromium.launch(headless=True)
    for olcek in (1, 2):
        for tema in ("koyu", "acik"):
            for var in (True, False):
                ctx = tar.new_context(viewport={"width": W, "height": H}, device_scale_factor=olcek)
                ctx.add_init_script(SAHTE % ("true" if var else "false"))
                p = ctx.new_page()
                hatalar = []
                p.on("console", lambda m: m.type == "error" and hatalar.append(m.text))
                p.on("pageerror", lambda e: hatalar.append(str(e)))
                p.goto(f"http://127.0.0.1:{PORT}/helm/tepsi.html?tema={tema}&dil=tr")
                p.wait_for_function("window.__cagri.includes('durum')")
                p.wait_for_timeout(150)
                ad = f"{olcek}x-{tema}-{'tel' if var else 'yok'}"
                metin = p.inner_text("body")
                if var:
                    bak(f"{ad}: ad + pil + son aktarım", "iPhone 17 Pro" in metin and "82%" in metin
                        and "<b>IMG_4821</b>.HEIC" in metin and "3.5 MB" in metin, metin)
                    bak(f"{ad}: dosya adı HTML olarak işlenmez", p.locator("#son b").count() == 0)
                    bak(f"{ad}: eylemler açık", all(p.is_enabled(f"#{k}") for k in ("gonder", "ekran", "kilitle")))
                else:
                    bak(f"{ad}: telefon yok", "iPhone yok" in metin, metin)
                    bak(f"{ad}: Gönder/Ekran kapalı, Kilitle açık",
                        p.is_disabled("#gonder") and p.is_disabled("#ekran") and p.is_enabled("#kilitle"))
                bak(f"{ad}: 3 eylem etiketi", all(t in metin for t in ("Gönder", "Ekran karesi", "Kilitle")), metin)
                bak(f"{ad}: tema", p.evaluate("document.documentElement.dataset.tema") == tema)
                bak(f"{ad}: taşma yok", p.evaluate(
                    "document.documentElement.scrollWidth <= innerWidth && document.documentElement.scrollHeight <= innerHeight"))
                bak(f"{ad}: dokunma hedefi >= 44", p.evaluate(
                    "[...document.querySelectorAll('button')].every(b => { const r = b.getBoundingClientRect(); return r.width >= 44 && r.height >= 44 })"))
                png = OUT / f"tepsi-{ad}.png"
                p.screenshot(path=str(png))
                gw, gh = struct.unpack(">II", png.read_bytes()[16:24])
                bak(f"{ad}: PNG {gw}x{gh}", (gw, gh) == (W * olcek, H * olcek))
                if var and tema == "koyu":
                    for k in ("gonder", "ekran", "kilitle", "ac"):
                        p.click(f"#{k}")
                    p.keyboard.press("Escape")
                    c = p.evaluate("window.__cagri")
                    bak(f"{ad}: tıklar köprüye gider", all(k in c for k in ("gonder", "ekran", "kilitle", "ac", "kapat")), str(c))
                bak(f"{ad}: konsol hatası yok", not hatalar, "; ".join(hatalar))
                ctx.close()
    tar.close()
srv.shutdown()
print(f"{sum(SONUC)}/{len(SONUC)} geçti, görüntüler: {OUT}")
sys.exit(0 if all(SONUC) else 1)
