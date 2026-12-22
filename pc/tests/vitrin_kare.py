"""README and website screenshots: the real UI in headless Chromium with sample data (no window, no real data touched).

  py -3.11 pc/tests/vitrin_kare.py [out]     default: <repo>/site/img   (writes <page>-<light|dark>.webp)
"""
import functools, http.server, io, json, sys, threading, time
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timedelta
from pathlib import Path

from PIL import Image, ImageDraw
from playwright.sync_api import sync_playwright

PC = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PC.parent / "site" / "img"
PAGES = ["bugun", "goz", "wake", "pano", "kumanda", "ekran", "kamera", "ses", "ayarlar"]
NAMES = {"bugun": "today", "goz": "goz", "wake": "transfer", "pano": "clipboard", "kumanda": "remote", "ekran": "display",
         "kamera": "camera", "ses": "sound"}
# Text that must be on the page before it is photographed (an empty page must fail, not ship).
READY = {"bugun": ["IMG_4821.HEIC", "64%"], "goz": ["One-take coffee ad", "64%"], "wake": ["31.5 MB/s", "contract-signed.pdf", "64%"],
         "pano": ["Meet at the north entrance", "64%"], "kumanda": ["Night Road", "Shut down", "64%"], "ekran": ["Latency"], "kamera": ["Camera"], "ses": ["Ada's iPhone", "Level"]}
W, H = 1120, 700
NOW = int(time.time())
iso = lambda m: (datetime.now() - timedelta(minutes=m)).strftime("%Y-%m-%dT%H:%M:%S")
PHONE = "Ada's iPhone"

WAKE = {"acik": True, "simdi": NOW, "partiler": [],
        "canli": [{"id": "c1", "ad": "Screen Recording 14.32.mov", "yon": "gelen", "boy": 214_000_000, "alinan": 90_000_000,
                   "gelen": 90_000_000, "giden": 90_000_000, "hiz": 31.5, "durum": "gidiyor", "kimden": PHONE}],
        "gelen": [{"id": "g1", "ad": "IMG_4821.HEIC", "boy": 3_200_000, "zaman": NOW - 40},
                  {"id": "g2", "ad": "contract-signed.pdf", "boy": 412_000, "zaman": NOW - 23 * 60},
                  {"id": "g3", "ad": "IMG_4790.MOV", "boy": 86_000_000, "zaman": NOW - 2 * 3600}],
        "giden": [{"id": "o1", "ad": "slides-final.pptx", "boy": 18_400_000, "zaman": NOW - 3 * 3600, "durum": "gitti"},
                  {"id": "o2", "ad": "boarding-pass.pdf", "boy": 98_000, "zaman": NOW - 5 * 3600, "durum": "gitti"}]}
CLIP = [{"id": 5, "metin": "Meet at the north entrance, 18:30", "zaman": NOW - 4 * 60},
        {"id": 4, "metin": "https://github.com/atmacafuat/moorline", "zaman": NOW - 35 * 60},
        {"id": 3, "metin": "192.168.1.40", "zaman": NOW - 2 * 3600},
        {"id": 2, "metin": "ffmpeg -i in.mov -crf 20 out.mp4", "zaman": NOW - 5 * 3600},
        {"id": 1, "metin": "Flour 500 g, water 350 g, salt 10 g", "zaman": NOW - 26 * 3600}]


def review(i, title, channel, mins, kind, score, **s):
    return {"id": i, "baslik": title, "kanal": channel, "tarih": iso(mins), "tur": kind, "kare": 1, "url": "https://example.com/" + i, "bolum": s,
            "etiketler": [], "geri": "", "not": "", "yeni": i == "r1", "gizli": False, "hafif": False, "sorular": [], "uzun": False,
            "kaynak": "telefon", "dogrulaniyor": False}


REVIEWS = [review("r1", "One-take coffee ad, shot by hand", "corner.studio", 12, "Reel", 3, kanca="The cup is in frame within a second.",
                  neden="The camera never cuts, and the pace doubles halfway through.", fikir="Try a one-take product opening.", yarar="Doğrudan: your next product clip."),
           review("r2", "A shadow trick that keeps 60 fps", "smalldev", 40, "Short", 2, kanca="Before and after frame counter.", neden="It shows a number.", yarar="Kısmen: the game you are building."),
           review("r3", "Lighting a room with one lamp", "lampandwall", 60 * 26, "Video", 1, kanca="One light.", yarar="Belki: the desk setup.")]
app = lambda i, n, s, on=False: {"id": i, "ad": n, "simge": s, "exe": f"C:\\a\\{i}.exe", "arg": "", "surec": f"{i}.exe", "tur": "uygulama", "acik": on}
pwr = lambda i, n, s: {"id": i, "ad": n, "simge": s, "tur": "guc"}
ACTIONS = [app("chrome", "Chrome", "globe", True), app("code", "VS Code", "terminal", True), app("music", "Music", "music.note", True), app("obs", "OBS", "camera"),
           app("steam", "Steam", "gamecontroller"), app("files", "Files", "folder"), pwr("kilitle", "Lock", "lock"), pwr("uyku", "Sleep", "moon"),
           pwr("yeniden", "Restart", "arrow.clockwise"), pwr("kapat", "Shut down", "power")]
DEVICE = {"id": "d1", "ad": f"{PHONE}, iPhone 16 Pro", "ip": "192.168.1.23", "olusma": NOW - 86400, "kod": "482913", "onayli": True, "son": NOW - 5,
          "izinler": ["dokunmatik", "ses", "pano", "kilitle"]}
PAIRED = {"eslesme": {"var": True, "kimlik": DEVICE["ad"], "zaman": NOW - 5, "pil": {"seviye": 64, "sarj": False, "zaman": NOW - 30}, "bekleyen": []},
          "cihazlar": [DEVICE], "eslestirme": {"acik": False, "kalan": 0}}
GOZ = {"acik": True, "api": "", "duraklatildi": False, "sira": 0, "ad": "DESK", "ipler": ["192.168.1.40"], "port": 8787, "ayar": {"sekme": "incelemeler"}, "islenenler": [],
       "bekleyenler": [], "parti": None, "eslesme": PAIRED["eslesme"], "eklenti": {}, "tasarruf": {"acik": False}, "olaylar": [], "bildirimler": [],
       "anahtar_kalan": None, "ay_maliyet": 0.4, "kurulum": False}
SOUND = {"ayar": {"yol": "bt", "bt_id": "bt-1", "oto": True, "seviye": .8, "sessiz": False, "denge": 0.0, "tampon": 40, "kisayol": True, "kisayol_mod": "ctrl+alt", "medya_tus": True},
         "surec": True,
         "s": {"tur": "durum", "kisayol": {"acik": True, "mod": "ctrl+alt", "sessiz": True, "artir": True, "azalt": True, "oneri": "", "medya": True},
               "bt": {"asama": "bagli", "id": "bt-1", "ad": PHONE, "ses_oturum": 1, "cihazlar": [{"id": "bt-1", "ad": PHONE}], "hata": ""},
               # Windows gets no track info from the iPhone over Bluetooth, so none is shown here either.
               "medya": {"destek": False, "tus": True, "baslik": "", "sanatci": "", "caliyor": True, "kaynak": "", "kaynaklar": [], "kapak_no": 0},
               "yayin": {"acik": False, "link": "", "bagli": False, "caliyor": False, "tampon_ms": 0, "hedef_ms": 40, "gecikme_ms": 0, "dusen": 0, "bosalma": 0, "paket": 0, "oran": 1.0, "hata": ""}}}
SCREEN = {"asama": "canli", "surec": True, "ayar": {"mode": "usb", "ip": "", "code": "", "res": 1, "mbps": 60, "rot": 0, "pos": 2},
          "cozunurluk": "2556x1179", "telefon": PHONE, "ms": 18, "fps": 60, "mbps": 24, "guvenli": True}
CAMERA = {"asama": "kapali", "bagli": False, "ayar": {"mode": "usb", "ayna": True}, "state": {}, "caps": {}, "setler": []}


def bridge(ad, m, a):
    if ad == "helm":
        return {"sayfalar": {"sayfalar": PAGES, "tema": "", "ad": "Moorline", "sayfa": "bugun"}, "pano_gecmis": {"ogeler": CLIP},
                "ayarlar": {"surum": "1.1.1", "bagimlilik": []}}.get(m)
    if ad == "wake":
        return WAKE if m == "durum" else None
    if ad == "goz":
        return {"durum": GOZ, "cihaz_durum": PAIRED, "incelemeler": REVIEWS, "hatalar": [], "isler": {"isler": [], "projeler": []}, "ozet": {"metin": ""},
                "profil": {"toplam": 42, "oruntuler": [], "gonderilenler": []},
                "kisi": {"ad": "", "projeler": [], "dil": "en", "ai_saglayici": "", "git_esitle": False, "aylik_tavan_dolar": 0, "aktar_klasoru": "", "anahtar": False, "veri": ""}}.get(m)
    if ad == "kumanda":
        return {"durum": {"hal": "canli", "hazir": True, "ad": "DESK", "ip": "192.168.1.40", "cpu": 3.4, "ram_mb": 12.6, "ms": 4.2, "uyanma_dk": 3, "ses": {"seviye": 42, "sessiz": False},
                          "cihazlar": [{"id": "a1", "cihaz": PHONE, "son": ""}]},
                "parlaklik": {"seviye": 70}, "ses": {"seviye": 42, "sessiz": False}, "medya_durum": {"baslik": "Night Road", "sanatci": "Blue Hour", "uygulama": "Music", "oynuyor": True},
                "eylemler": {"eylemler": ACTIONS}, "kayit": {"satirlar": [f"{datetime.now():%Y-%m-%d} {h} | {x} | {PHONE}" for h, x in (("09:12:00", "music"), ("09:12:20", "ses · 42"), ("10:40:00", "kilitle"))]}}.get(m)
    if ad == "ses":
        return SOUND if m == "durum" else None
    if ad in ("ekran", "kamera"):
        return json.loads(json.dumps(SCREEN if ad == "ekran" else CAMERA))
    return None


def thumb(i):
    """Drawn stand-ins for the saved posts: a cup, a lit cube with its shadow, a lamp."""
    im = Image.new("RGB", (360, 640), {"r1": (214, 150, 104), "r2": (52, 84, 140), "r3": (44, 42, 48)}[i])
    d = ImageDraw.Draw(im)
    if i == "r1":
        d.rectangle([0, 470, 360, 640], fill=(120, 72, 48))
        d.rounded_rectangle([110, 270, 230, 480], 22, fill=(248, 238, 222))
        d.arc([200, 310, 280, 420], -90, 90, fill=(248, 238, 222), width=16)
    elif i == "r2":
        d.polygon([(180, 420), (270, 380), (350, 440), (250, 490)], fill=(30, 50, 92))
        d.polygon([(90, 260), (180, 215), (270, 260), (180, 305)], fill=(236, 242, 252))
        d.polygon([(90, 260), (180, 305), (180, 420), (90, 372)], fill=(150, 180, 226))
        d.polygon([(270, 260), (180, 305), (180, 420), (270, 372)], fill=(92, 128, 190))
    else:
        d.polygon([(130, 270), (230, 270), (350, 560), (10, 560)], fill=(240, 196, 96))
        d.polygon([(145, 180), (215, 180), (235, 275), (125, 275)], fill=(232, 228, 220))
        d.rectangle([176, 0, 184, 180], fill=(232, 228, 220))
    b = io.BytesIO()
    im.save(b, "JPEG", quality=88)
    return b.getvalue()


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


JS = """
window.pywebview = { api: new Proxy({}, { get: (_, ad) => typeof ad !== 'string' || ad === 'then' ? undefined :
  new Proxy({}, { get: (_, m) => typeof m !== 'string' || m === 'then' ? undefined : (...a) => window.__kopru(ad, m, a) }) }) };
"""


def shoot(theme, port):
    with sync_playwright() as pw:
        br = pw.chromium.launch(headless=True)
        ctx = br.new_context(viewport={"width": W, "height": H}, device_scale_factor=2, color_scheme=theme, locale="en-US")
        ctx.expose_function("__kopru", bridge)
        ctx.add_init_script(JS)
        p = ctx.new_page()
        p.route(lambda u: "/ilham/" in u, lambda r: r.fulfill(body=thumb(r.request.url.split("/ilham/")[1][:2]), content_type="image/jpeg"))
        p.goto(f"http://127.0.0.1:{port}/arayuz.html?dil=en")
        p.evaluate("dispatchEvent(new Event('pywebviewready'))")
        p.wait_for_function("window.Helm && Helm.etkin === 'bugun'", timeout=8000)
        p.evaluate("document.fonts.ready")
        shots = {}
        for s, n in NAMES.items():
            p.evaluate(f"Helm.git('{s}')")
            p.wait_for_function(f"""(() => {{ const s = document.querySelector('.sayfa[data-sayfa={s}]').innerText;
              return ({json.dumps(READY[s])}).every(x => s.includes(x)); }})()""", timeout=10000)
            p.wait_for_timeout(1200)
            shots[n] = p.screenshot()
        rail = p.evaluate("[...document.querySelectorAll('.ray .rd')].filter(b=>!b.hidden).map(b=>{const r=b.getBoundingClientRect();return [b.dataset.s,Math.round(r.x),Math.round(r.y),Math.round(r.width),Math.round(r.height)]})")
        errors = p.evaluate("window.__hata || []")
        br.close()
        # Encoded after the browser is done: doing it in the loop would stall the bridge calls.
        for n, b in shots.items():
            Image.open(io.BytesIO(b)).save(OUT / f"{n}-{theme}.webp", quality=86, method=6)
        return theme, rail, errors


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(PC)))
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    with ThreadPoolExecutor(2) as ex:
        res = list(ex.map(lambda t: shoot(t, srv.server_port), ("light", "dark")))
    srv.shutdown()
    for theme, rail, errors in res:
        print(theme, rail, "errors:", errors)
    sys.exit(any(e for *_, e in res))
