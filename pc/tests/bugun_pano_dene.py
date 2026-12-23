"""Bugün ve Pano sayfaları — EKRANSIZ deneme (pencere açmaz; köprü sahte, gerçek çekirdeğe dokunmaz).

  py -3.11 pc/tests/bugun_pano_dene.py [cikti]     varsayılan pc/tests/bugun_pano/<dil>

Ray sırası (Bugün ilk), kayıtlı sayfa yoksa Bugün açılır. Bugün: Aktarım + Göz satırları zamana göre, telefon pili, şimdi çalan yalnız
Ses medya bilgisi varken. Pano: liste, arama süzer, satır/düğme = tam metinle helm.pano_kopyala, boş durum. Pencere gizliyken köprü çağrısı
yok; sayfa kaynaklı konsol hatası (window.__hata) yok. Koyu + açık kareler.
"""
import functools, http.server, sys, threading, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dil_yardim import DIL, T, dil_url  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
PC = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PC / "tests" / "bugun_pano" / DIL
PORT = 8846
SONUC = []
SAYFALAR = ["bugun", "goz", "wake", "pano", "kumanda", "ekran", "kamera", "ses", "ayarlar"]
SIMDI = int(time.time())
ISO = lambda s: time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime(SIMDI - s))
WAKE = {"acik": True, "simdi": SIMDI, "canli": [], "partiler": [],
        "gelen": [{"id": "g1", "ad": "IMG_4821.HEIC", "boy": 3_200_000, "zaman": SIMDI - 30}, {"id": "g2", "ad": "rapor.pdf", "boy": 15_000, "zaman": SIMDI - 23 * 60}],
        "giden": [{"id": "o1", "ad": "sunum-final.pptx", "boy": 18_400_000, "zaman": SIMDI - 3 * 3600, "durum": "gitti"},
                  {"id": "o2", "ad": "bekleyen.zip", "boy": 1, "zaman": SIMDI - 60, "durum": "bekliyor"}]}
GOZ = [{"id": "20261214-101000", "tarih": ISO(40 * 60), "baslik": "Godot'da 60 FPS'e inen gölge hilesi", "kanal": "devlog.tr", "gizli": False},
       {"id": "20261214-090000", "tarih": ISO(60), "baslik": "gizli inceleme", "kanal": "x", "gizli": True}]
CIHAZ = {"eslesme": {"var": True, "kimlik": "Ada'nın iPhone'u, iPhone 16 Pro", "zaman": SIMDI - 20, "pil": {"seviye": 64, "sarj": False, "zaman": SIMDI - 30}, "bekleyen": []}}
MEDYA = {"destek": True, "baslik": "Midnight City", "sanatci": "M83", "caliyor": True}
PANO = [{"id": 5, "metin": "Kancayı soru olarak yaz", "zaman": SIMDI - 35 * 60},
        {"id": 4, "metin": "https://github.com/remotion-dev/skills", "zaman": SIMDI - 3600},
        {"id": 3, "metin": "192.168.1.23", "zaman": SIMDI - 2 * 3600, "kaynak": "telefon", "cihaz": "<b>Ada</b>'nın iPhone'u"},
        {"id": 2, "metin": "ffmpeg -i in.mov -crf 20 out.mp4\nikinci satır", "zaman": SIMDI - 26 * 3600},
        {"id": 1, "metin": "Perşembe 14:00 toplantı", "zaman": SIMDI - 50 * 3600}]
S = {"medya": None, "bt": False, "pano": PANO, "sayfa": ""}
CAGRI, KOPYA = [], []


def kopru(ad, metod, args):
    CAGRI.append([ad, metod])
    if ad == "helm" and metod == "sayfalar":
        return {"sayfalar": SAYFALAR, "tema": "", "ad": "Moorline", "sayfa": S["sayfa"]}
    if ad == "helm" and metod == "pano_gecmis":
        return {"ogeler": S["pano"]}
    if ad == "helm" and metod == "pano_kopyala":
        KOPYA.append(args[0])
        return True
    if ad == "wake" and metod == "durum":
        return WAKE
    if ad == "goz" and metod == "incelemeler":
        return GOZ
    if ad == "goz" and metod == "cihaz_durum":
        return CIHAZ
    if ad == "goz" and metod == "isler":
        return {"isler": [], "projeler": []}
    if ad == "goz" and metod == "hatalar":
        return []
    if ad == "ses" and metod == "durum":
        bt = S["bt"] and S["medya"]
        return {"surec": True, "ayar": {"yol": "bt" if bt else "kapali"}, "s": {"medya": S["medya"], "bt": {"asama": "bagli" if bt else "yok"}} if S["medya"] else {}}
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
B = "document.querySelector('.sayfa[data-sayfa=bugun]')"
P = "document.querySelector('.sayfa[data-sayfa=pano]')"


def bekle(p, js, ms=5000):
    try:
        p.wait_for_function(js, timeout=ms)
        return True
    except Exception:
        return False


with sync_playwright() as pw:
    tar = pw.chromium.launch(headless=True)
    for tema in ("dark", "light"):
        t = "koyu" if tema == "dark" else "acik"
        S.update(medya=None, bt=False, pano=PANO)
        ctx = tar.new_context(viewport={"width": 1200, "height": 760}, device_scale_factor=1, color_scheme=tema)
        ctx.expose_function("__kopru", kopru)
        ctx.add_init_script(KOPRU_JS)
        p = ctx.new_page()
        p.goto(dil_url(f"http://127.0.0.1:{PORT}/arayuz.html"))
        p.evaluate("dispatchEvent(new Event('pywebviewready'))")
        bak(f"kayıtlı sayfa yok: Bugün açılır ({t})", bekle(p, "Helm.etkin==='bugun'"))
        sira = p.evaluate("[...document.querySelectorAll('.ray .rd')].filter(b=>!b.hidden).map(b=>b.dataset.s)")
        bak(f"ray sırası ({t})", sira == SAYFALAR, str(sira))

        # ---- Bugün ----
        bak(f"Bugün satırları geldi ({t})", bekle(p, f"{B}.querySelectorAll('[data-git]').length>=4"))
        satirlar = p.evaluate(f"[...{B}.querySelectorAll('.bg-liste [data-git] .m1')].map(e=>e.textContent)")
        bak(f"son işler zamana göre: Aktarım + Göz ({t})", satirlar[:4] == ["IMG_4821.HEIC", "rapor.pdf", "Godot'da 60 FPS'e inen gölge hilesi", "sunum-final.pptx"], str(satirlar))
        bak(f"gizli Göz ve bekleyen giden yok ({t})", "gizli inceleme" not in satirlar and "bekleyen.zip" not in satirlar)
        bak(f"telefon: ad + pil ({t})", p.evaluate(f"(()=>{{const c={B}.querySelector('[data-cihaz]');return !!c&&c.textContent.includes(\"Ada'nın iPhone'u\")&&c.textContent.includes('64')}})()"))
        bak(f"medya yokken şimdi çalan yok ({t})", p.evaluate(f"!{B}.querySelector('.bg-calan')"))
        S["medya"] = MEDYA
        p.wait_for_timeout(4500)
        bak(f"medya var ama BT bağlı değil: şimdi çalan yok ({t})", p.evaluate(f"!{B}.querySelector('.bg-calan')"))
        S["bt"] = True
        bak(f"Ses medya bilgisi gelince şimdi çalan ({t})", bekle(p, f"{B}.querySelector('.bg-calan')?.textContent.includes('Midnight City')", 7000))
        p.wait_for_timeout(400)
        p.screenshot(path=str(OUT / f"bugun-{t}.png"))
        p.click(".sayfa[data-sayfa=bugun] [data-git=wake]")
        bak(f"satır tıklayınca Aktarım ({t})", bekle(p, "Helm.etkin==='wake'", 2000))

        # ---- Pano ----
        p.evaluate("Helm.git('pano')")
        bak(f"Pano listesi ({t})", bekle(p, f"{P}.querySelectorAll('.satir[data-id]').length===5"))
        bak(f"alt satır sayı ({t})", T("Son 20 kopya · 5").replace("5", "") in p.evaluate(f"{P}.querySelector('.sbas small').textContent"))
        ikonlar = p.evaluate(f"[...{P}.querySelectorAll('.satir[data-id] .ikon use')].map(u=>u.getAttribute('href'))")
        bak(f"tür simgesi: bağlantı / metin ({t})", ikonlar[1] == "#link" and ikonlar[0] == "#text", str(ikonlar))
        bak(f"kaynak + zaman ({t})", p.evaluate(f"{P}.querySelector('.satir[data-id] .m2').textContent").startswith("PC · "))
        bak(f"telefondan gelen: telefonun adı, düz metin ({t})", p.evaluate(f"{P}.querySelector('.satir[data-id=\"3\"] .m2').textContent").startswith("<b>Ada</b>'nın iPhone'u · "))
        p.wait_for_timeout(300)
        p.screenshot(path=str(OUT / f"pano-{t}.png"))
        p.fill(".pn-ara input", "ffmpeg")
        bak(f"arama süzer ({t})", p.evaluate(f"{P}.querySelectorAll('.satir[data-id]').length") == 1)
        n = len(KOPYA)
        p.click(".sayfa[data-sayfa=pano] .satir[data-id='2'] [data-kopya]")
        bak(f"düğme tam metni kopyalar ({t})", bekle(p, "1", 300) and KOPYA[n:] == [PANO[3]["metin"]], str(KOPYA[n:]))
        bak(f"kopyalandı tiki ({t})", p.evaluate(f"{P}.querySelector('[data-kopya].tamam')") is not None)
        p.fill(".pn-ara input", "zzzz")
        bak(f"sonuç yok ({t})", bekle(p, f"!!{P}.querySelector('.pn-yok')", 2500))
        p.fill(".pn-ara input", "")
        p.wait_for_timeout(1500)
        n = len(KOPYA)
        p.click(".sayfa[data-sayfa=pano] .satir[data-id='3'] .m1")
        bak(f"satıra tıklama kopyalar ({t})", bekle(p, "1", 300) and KOPYA[n:] == ["192.168.1.23"], str(KOPYA[n:]))
        S["pano"] = []
        bak(f"boş durum ({t})", bekle(p, f"!!{P}.querySelector('.bos') && {P}.querySelector('.pn-ara').hidden", 5000))
        p.screenshot(path=str(OUT / f"pano-bos-{t}.png"))

        # ---- gizli pencere: köprü sessiz (wake/ses durum öteki sayfaların adacık yoklaması da çağırır; burada yalnız bu sayfalara özgüler) ----
        KENDI = ("pano_gecmis", "incelemeler", "cihaz_durum")
        p.evaluate("Helm.git('bugun')"); p.wait_for_timeout(500)
        p.evaluate("Helm.pencere(false)"); p.wait_for_timeout(300)
        a = len([c for c in CAGRI if c[1] in KENDI])
        p.wait_for_timeout(5000)
        b = len([c for c in CAGRI if c[1] in KENDI])
        bak(f"pencere gizliyken Bugün/Pano yoklamaz ({t})", a == b, f"{a} → {b}")
        hata = p.evaluate("window.__hata")
        bak(f"konsol hatası yok ({t})", not hata, str(hata[:3]))
        ctx.close()
    tar.close()
srv.shutdown()
print(f"{sum(SONUC)}/{len(SONUC)} geçti · kareler: {OUT}")
sys.exit(0 if all(SONUC) else 1)
