"""Göz sayfası — EKRANSIZ görüntü denemesi (pencere açmaz; köprü sahte, kareler bellekte üretilir).

  py -3.11 pc/tests/goz_ekran_dene.py [cikti]     varsayılan geçici klasör

Koyu + açık 1200×760 ve dar 820×900: Bugün (sıra, parti, gönderilen), İncelemeler (kartlar + açık inceleme), Profil, İşler.
Denetim: başlık "Göz", puan her yerde n/3, hata bloğu tek düğmeli, simge düğmelerinde ad, yatay taşma yok, sayfa hatası yok.
"""
import functools, http.server, io, sys, tempfile, threading
from datetime import datetime, timedelta
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dil_yardim import DIL, T, dil_url  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
PC = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1]).resolve() / DIL if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="goz-ekran-"))
PORT = 8834
SONUC = []
SIMDI = datetime.now()
ts = lambda dk: (SIMDI - timedelta(minutes=dk)).strftime("%Y-%m-%dT%H:%M:%S")
INC = [
    {"id": "r1", "baslik": "Elle çekilen kahve reklamı, tek plan", "kanal": "lokma.studio", "tarih": ts(12), "tur": "Reel", "kare": 3, "url": "https://instagram.com/reel/A1",
     "bolum": {"kanca": "Ürün ilk saniyede elde.", "neden": "Kamera hiç kesmiyor; ritim ikinci saniyede ikiye katlanıyor.", "fikir": "Tek planlık ürün açılışı dene.",
               "yarar": "Doğrudan: Shorts fabrikası için tek plan açılış."}, "etiketler": ["reklam", "tek plan"], "geri": "", "not": "not", "yeni": True},
    {"id": "r2", "baslik": "Godot'da 60 FPS'e inen gölge hilesi", "kanal": "devlog.tr", "tarih": ts(40), "tur": "Short", "kare": 1, "url": "https://youtube.com/shorts/B2",
     "bolum": {"kanca": "Önce/sonra FPS sayacı.", "neden": "Somut sayı.", "yarar": "Kısmen: Keskin gölge maliyeti."}, "etiketler": ["godot"], "geri": "yarar", "not": ""},
    {"id": "r3", "baslik": "Eski fotoğrafları canlandırma akışı", "kanal": "arsiv.hikaye", "tarih": ts(60 * 26), "tur": "Reel", "kare": 2, "url": "https://instagram.com/reel/C3",
     "bolum": {"konu": "Eski fotoğraf → hareket.", "yarar": "Belki: Eskiler dizisi."}, "etiketler": ["animasyon"], "geri": "", "not": ""},
    {"id": "r4", "baslik": "Tek kişilik stüdyoda ışık kurulumu", "kanal": "ışık.ve.gölge", "tarih": ts(60 * 50), "tur": "Video", "kare": 0, "url": "https://youtube.com/watch?v=D4",
     "bolum": {"kanca": "Tek ışık.", "yarar": "Hayır."}, "etiketler": ["ışık"], "geri": "", "not": "", "hafif": True},
]
for r in INC:
    for k, v in {"gizli": False, "yeni": False, "hafif": False, "sorular": [], "uzun": False, "kaynak": "telefon", "dogrulaniyor": False}.items():
        r.setdefault(k, v)
HATA = [{"id": "h1", "url": "https://instagram.com/reel/C9xQ", "sebep": "indirilemedi", "eylem": "Hesap gizli olabilir", "tarih": ts(5)}]
DURUM = {"acik": True, "api": "", "duraklatildi": False, "sira": 2, "ad": "MASAUSTU", "ipler": ["192.168.1.20"], "port": 8765, "ayar": {"sekme": "bugun"},
         "islenenler": [{"id": "o1", "tur": "link", "ad": "https://instagram.com/reel/E5", "adim": "incele", "adimlar": {"indir": {"bitti": True}, "dokum": {"bitti": True}, "incele": {"bilgi": ""}}}],
         "bekleyenler": [{"id": "o2", "tur": "link", "ad": "https://youtube.com/shorts/F6"}, {"id": "o3", "tur": "link", "ad": "https://tiktok.com/@a/video/7", "tekrar": True}],
         "parti": {"id": "p1", "toplam": 6, "bitti": False, "kalan_sn": 240, "maliyet": .12, "son": None,
                   "ogeler": [{"oid": "a", "durum": "hazir", "inceleme": "r1", "ad": "x"}, {"oid": "b", "durum": "hazir", "inceleme": "r2", "ad": "x"},
                              {"oid": "c", "durum": "inceleniyor", "ad": "x"}, {"oid": "d", "durum": "geldi", "ad": "x"}]},
         "eslesme": {"var": True, "kimlik": "x, Ada'nın iPhone'u", "bekleyen": []}, "eklenti": {}, "tasarruf": {"acik": False}, "olaylar": ["14:02 indirildi"],
         "bildirimler": [], "anahtar_kalan": None, "ay_maliyet": 1.4, "kurulum": False}
PROFIL = {"toplam": 42, "oruntuler": [{"ad": "Tek plan, kesme yok", "sayi": 4, "ayrinti": ""}, {"ad": "İlk saniyede ürün", "sayi": 3, "ayrinti": ""}], "gonderilenler": []}
ISLER = {"isler": [{"id": "i1", "proje": "Keskin", "metin": "Gölge hilesini dene", "tarih": ts(30), "yapildi": False, "inceleme": "r2"}], "projeler": ["Genel", "Keskin", "Shorts fabrikası"]}


EKLENEN = []


def kopru(ad, metod, args):
    if metod == "link_ekle":
        EKLENEN.append(args[0])
        return True
    if ad == "helm" and metod == "sayfalar":
        return {"sayfalar": ["goz", "ses", "ayarlar"], "tema": "", "ad": "Moorline", "sayfa": "goz"}
    if ad != "goz":
        return None
    return {"durum": DURUM, "incelemeler": INC, "hatalar": HATA, "profil": PROFIL, "isler": ISLER, "ozet": {"metin": ""},
            "kisi": {"ad": "", "projeler": ["Genel"], "dil": "tr", "ai_saglayici": "", "git_esitle": False, "aylik_tavan_dolar": 0, "aktar_klasoru": "", "anahtar": False, "veri": ""}}.get(metod)


def kare_jpg():
    from PIL import Image, ImageDraw
    im = Image.new("RGB", (180, 320))
    d = ImageDraw.Draw(im)
    for y in range(320):
        d.line([(0, y), (180, y)], fill=(int(220 - y * .35), int(160 - y * .3), int(110 - y * .2)))
    d.rectangle([60, 140, 120, 230], fill=(245, 232, 210))
    b = io.BytesIO(); im.save(b, "JPEG"); return b.getvalue()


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
JPG = kare_jpg()
G = '.sayfa[data-sayfa=goz] '
from playwright.sync_api import sync_playwright  # noqa: E402

OUT.mkdir(parents=True, exist_ok=True)
try:
    with sync_playwright() as pw:
        tar = pw.chromium.launch(headless=True)
        for tema in ("dark", "light"):
            t = "koyu" if tema == "dark" else "acik"
            ctx = tar.new_context(viewport={"width": 1200, "height": 760}, device_scale_factor=1, color_scheme=tema)
            ctx.expose_function("__kopru", kopru)
            ctx.add_init_script(KOPRU_JS)
            ctx.route("**/ilham/**", lambda r: r.fulfill(status=200, content_type="image/jpeg", body=JPG))
            p = ctx.new_page()
            hatalar = []
            p.on("pageerror", lambda e: hatalar.append(str(e)))
            p.goto(dil_url(f"http://127.0.0.1:{PORT}/arayuz.html"))
            p.evaluate("dispatchEvent(new Event('pywebviewready'))")
            p.wait_for_function("Helm.etkin==='goz'", timeout=8000)
            p.wait_for_timeout(1800)
            bak(f"başlık Göz ({t})", p.inner_text(G + ".sbas b").strip() == T("Göz"), p.inner_text(G + ".sbas b"))
            p.screenshot(path=str(OUT / f"goz-bugun-{t}.png"))
            EKLENEN.clear()
            for u in ("https://youtube.com/shorts/F6", "https://tiktok.com/@a/video/7"):  # sırada: eklenmez; hatadan sonra bekleyen: yeniden denenir
                p.fill("#linkk", u); p.press("#linkk", "Enter"); p.wait_for_timeout(300)
            bak(f"yalnız hata bekleyen link yeniden eklenir ({t})", EKLENEN == ["https://tiktok.com/@a/video/7"], EKLENEN)
            p.click(G + '#gseg [data-v=inc]'); p.wait_for_timeout(900)
            bak(f"başlık sekmede de Göz ({t})", p.inner_text(G + ".sbas b").strip() == T("Göz"))
            puanlar = p.evaluate(f"[...document.querySelectorAll('{G}.gc .puan3')].map(e=>e.textContent.trim())")
            bak(f"kartlarda puan n/3 ({t})", len(puanlar) >= 3 and all(x.endswith("/3") for x in puanlar), str(puanlar))
            bak(f"hata bloğu tek ana düğme ({t})", p.evaluate(f"(()=>{{const h=document.querySelector('{G}#hk .hk');return !!h && h.querySelectorAll('[data-htek]').length===1}})()"))
            p.screenshot(path=str(OUT / f"goz-inc-{t}.png"))
            p.click(G + '.gc[data-id=r1]'); p.wait_for_timeout(900)
            bak(f"inceleme kartında puan 3/3 ({t})", p.evaluate("document.querySelector('#det .puan3')?.textContent.replace(/\\s/g,'')") == "3/3")
            bak(f"inceleme satırları: Kanca/Neden/Fikir ({t})", p.evaluate("document.querySelectorAll('#det .sx').length") >= 3)
            p.screenshot(path=str(OUT / f"goz-inceleme-{t}.png"))
            adsiz = p.evaluate(f"""[...document.querySelectorAll('{G}button')].filter(b=>b.getClientRects().length && !b.textContent.trim() && !b.getAttribute('aria-label')).map(b=>b.outerHTML.slice(0,80))""")
            bak(f"simge düğmelerinde ad ({t})", not adsiz, str(adsiz[:3]))
            p.keyboard.press("Escape"); p.wait_for_timeout(400)
            p.click(G + '#gseg [data-v=pro]'); p.wait_for_timeout(900); p.screenshot(path=str(OUT / f"goz-profil-{t}.png"))
            p.click(G + '#gseg [data-v=is]'); p.wait_for_timeout(700); p.screenshot(path=str(OUT / f"goz-isler-{t}.png"))
            tasma = p.evaluate(f"(()=>{{const g=document.querySelector('{G}.govde');return g.scrollWidth-g.clientWidth}})()")
            bak(f"yatay taşma yok ({t})", tasma <= 0, tasma)
            if t == "koyu":
                p.set_viewport_size({"width": 820, "height": 900})
                p.click(G + '#gseg [data-v=bugun]'); p.wait_for_timeout(900); p.screenshot(path=str(OUT / "goz-dar-bugun-koyu.png"))
                p.click(G + '#gseg [data-v=inc]'); p.wait_for_timeout(700); p.click(G + '.gc[data-id=r1]'); p.wait_for_timeout(900)
                p.screenshot(path=str(OUT / "goz-dar-inceleme-koyu.png"))
                tasma = p.evaluate(f"(()=>{{const g=document.querySelector('{G}.govde');return g.scrollWidth-g.clientWidth}})()")
                bak("dar pencerede yatay taşma yok", tasma <= 0, tasma)
            bak(f"sayfa hatası yok ({t})", not hatalar, hatalar[:2])
            ctx.close()
        tar.close()
finally:
    srv.shutdown()
print(f"goz-ekran: {sum(SONUC)}/{len(SONUC)}  ekranlar: {OUT}")
sys.exit(0 if SONUC and all(SONUC) else 1)
