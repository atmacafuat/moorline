"""Wake gelen önizlemesi — EKRANSIZ deneme (pencere açmaz, hiçbir uygulama başlatmaz).

  py -3.11 tasarim/helm/wake_onizle_dene.py [cikti]    varsayılan tasarim/helm/ekran/wake-onizle

Gerçek helm/wake.py (Sayfa + 127.0.0.1 HTTP ucu) bellekte, sahte Göz modülüyle; arayüz arayuz.html headless Chromium'da,
pywebview köprüsü sahte (window.pywebview.api → Python). Aç / Klasörde göster / Kopyala taklit edilir (kaydedilir),
Sil geçici klasörde gerçek çalışır ama çöp kutusu yerine düz silme. Gerçek İndirilenler'e, eslesme.txt'ye dokunmaz.
"""
import functools, http.server, json, os, shutil, sys, tempfile, threading, time, types, urllib.error, urllib.request
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dil_yardim import DIL, T, dil_url  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
GOZ = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else GOZ / "tasarim" / "helm" / "ekran" / "wake-onizle"
OUT = OUT / DIL
TMP = Path(tempfile.mkdtemp(prefix="wake-onizle-"))
K = TMP / "Wake"
K.mkdir(parents=True)
os.environ.update(WAKE_KLASOR=str(K), WAKE_PORT="8807", MOORLINE_VERI=str(TMP), GOZ_DENEME="1")
(TMP / "eslesme.txt").write_text("deneme", encoding="utf-8")
sys.modules["goz"] = types.SimpleNamespace(DINLEYICI=types.SimpleNamespace(acik=True), ESLESME=TMP / "eslesme.txt", AD="DENEME-PC",
                                           DENEME=True, PORT=8805, TELEFON={}, WAKE={}, kayit=lambda *a: None)
sys.path.insert(0, str(GOZ / "helm"))
import wake  # noqa: E402

# örnek dosyalar
from PIL import Image, ImageDraw  # noqa: E402
im = Image.new("RGB", (1600, 1000), (24, 26, 30)); d = ImageDraw.Draw(im)
for i in range(14):
    d.ellipse((80 + i * 100, 300 + (i % 3) * 120, 260 + i * 100, 480 + (i % 3) * 120), fill=(240 - i * 9, 85 + i * 6, 58 + i * 8))
im.save(K / "afis-taslak.png")
Image.new("RGB", (800, 1100), "white").save(K / "rapor.pdf")
(K / "notlar.txt").write_text("Wake önizleme denemesi\n\n" + "\n".join(f"{i:02d}. satır — İstanbul, şğüöç" for i in range(60)), encoding="utf-8")
HEIC_ORNEK = os.environ.get("WAKE_HEIC_ORNEK")  # gerçek HEIC (kopyası kullanılır); yoksa çözülemeyen sahte dosya
if HEIC_ORNEK and Path(HEIC_ORNEK).exists():
    shutil.copy(HEIC_ORNEK, K / "IMG_2231.HEIC")
else:
    (K / "IMG_2231.HEIC").write_bytes(os.urandom(4096))
KAY = TMP / "kaynak"; KAY.mkdir()
Image.new("RGB", (1200, 800), (40, 90, 160)).save(KAY / "tasarim-v2.png")
ff = os.environ.get("WAKE_FFMPEG") or shutil.which("ffmpeg")
if ff:
    import subprocess
    subprocess.run([ff, "-y", "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=1280x720:d=3", "-pix_fmt", "yuv420p", str(K / "klip.mp4")],
                   creationflags=0x08000000)
ADLAR = ["afis-taslak.png", "klip.mp4", "rapor.pdf", "notlar.txt", "IMG_2231.HEIC", "eski-sunum.key"]
simdi = time.time()
gelen = [{"id": f"{i:012x}", "ad": a, "yol": str(K / a), "boy": (K / a).stat().st_size if (K / a).exists() else 5_400_000,
          "zaman": simdi - i * 700, "hiz": 31.5} for i, a in enumerate(ADLAR)]
wake.KAYIT = TMP / "wake.json"
wake.ONB = TMP / "onbellek"  # gerçek wake-onbellek/e yazılmaz
wake.SPOOL = TMP / "wake-giden.txt"
giden = [{"id": "a00000000001", "ad": "tasarim-v2.png", "yol": str(KAY / "tasarim-v2.png"), "boy": (KAY / "tasarim-v2.png").stat().st_size,
          "zaman": simdi - 300, "durum": "gitti", "hiz": 42.0},
         {"id": "a00000000002", "ad": "silinen-klip.mov", "yol": str(KAY / "silinen-klip.mov"), "boy": 88_000_000,
          "zaman": simdi - 5000, "durum": "gitti", "hiz": 38.0}]
for o in giden:
    o["parti"] = "oniz-parti"
wake.KAYIT.write_text(json.dumps({"giden": giden, "gelen": gelen, "kural": {}, "son": []}), encoding="utf-8")

# taklitler: hiçbir şey açılmaz
CAGRI = []
wake.cop_kutusu = lambda yol: (os.remove(yol), True)[1]
EXE_KIP = bool(os.environ.get("MOORLINE_EXE"))
S = None if EXE_KIP else wake.Sayfa()
X = None
if S:
    _durum = S.durum
    def fixture_durum():
        # Yalnız UI fixture'ı; üretim Python Wake'e C5 eklenmez. Native kip bunu Rust'tan alır.
        d = _durum()
        l = [o for o in d["giden"] if o.get("parti") == "oniz-parti"]
        boy = sum(o["boy"] for o in l)
        d["partiler"] = [{"id": "oniz-parti", "toplam": len(l), "biten": len(l), "boy": boy, "giden_bayt": boy, "hata": 0}]
        return d
    S.durum = fixture_durum
for m in ("ac", "goster", "kopyala", "klasor", "sec", "sagtik"):
    if S:
        setattr(S, m, (lambda ad: lambda *a: (CAGRI.append((ad, *a)), True)[1])(m))


def kopru(ad, metod, args):
    if ad == "helm":
        return {"sayfalar": ["goz", "wake", "ayarlar"], "tema": "", "ad": "Helm", "sayfa": "wake"} if metod == "sayfalar" else None
    f = getattr(S, metod, None) if ad == "wake" and not metod.startswith("_") else None
    return f(*args) if callable(f) else None


# arayüz: goz/ kökü 127.0.0.1'de
srv = http.server.ThreadingHTTPServer(("127.0.0.1", 8808), functools.partial(http.server.SimpleHTTPRequestHandler, directory=str(GOZ)))
srv.RequestHandlerClass.log_message = lambda *a: None
threading.Thread(target=srv.serve_forever, daemon=True).start()

KOPRU_JS = """
window.pywebview = { api: new Proxy({}, { get: (_, ad) => typeof ad !== 'string' || ad === 'then' ? undefined :
  new Proxy({}, { get: (_, m) => typeof m !== 'string' || m === 'then' ? undefined : (...a) => window.__kopru(ad, m, a) }) }) };
"""
SONUC = []


def bak(ad, kosul, ek=""):
    SONUC.append(bool(kosul))
    print(("GEÇTİ " if kosul else "KALDI ") + ad + (f"  {ek}" if ek else ""), flush=True)


from playwright.sync_api import sync_playwright  # noqa: E402

OUT.mkdir(parents=True, exist_ok=True)
try:
    if EXE_KIP:
        from wake_exe_destek import Exe
        X = Exe(lambda x: (x.veri / "wake.json").write_text(wake.KAYIT.read_text(encoding="utf-8"), encoding="utf-8"))
        class Native:
            def __getattr__(self, m):
                return lambda *a: X.kopru("wake." + m, *a)
        S = Native()
        for m in ("ac", "goster", "kopyala", "klasor", "sec", "sagtik"):
            setattr(S, m, (lambda ad: lambda *a: (CAGRI.append((ad, *a)), True)[1])(m))
    with sync_playwright() as pw:
        tar = pw.chromium.launch(headless=True)
        for tema in ("dark", "light"):
            ctx = tar.new_context(viewport={"width": 1280, "height": 800}, device_scale_factor=1.25, color_scheme=tema)
            ctx.expose_function("__kopru", kopru)
            ctx.add_init_script(KOPRU_JS)
            p = ctx.new_page()
            hatalar = []
            p.on("pageerror", lambda e: hatalar.append(str(e)) if "wake" in (e.stack or "") else None)  # Göz sayfası sahte köprüde boş veri alır: sayılmaz
            p.goto(dil_url("http://127.0.0.1:8808/arayuz.html"))
            p.evaluate("dispatchEvent(new Event('pywebviewready'))")
            p.wait_for_selector('[data-onz]', timeout=15000)
            p.wait_for_timeout(1200)
            t = "koyu" if tema == "dark" else "acik"
            p.screenshot(path=str(OUT / f"wake-liste-{t}.png"))
            if t == "koyu":
                bak("C5 parti satırı ve 30px halka (UI fixture)", p.locator('.w-parti').count() == 1
                    and p.locator('.w-parti .mono').inner_text().startswith('2 / 2')
                    and p.evaluate("document.querySelector('.w-parti .halka').getBoundingClientRect().width") == 30)
            for i, a in enumerate(ADLAR if t == "koyu" else ADLAR[:1]):
                p.click(f'[data-onz][data-id="{i:012x}"] .metin')
                p.wait_for_selector(".w-ort .w-onz")
                tur = p.get_attribute(".w-onz", "data-tur")
                if tur in ("resim", "video"):
                    p.wait_for_function("(()=>{const m=document.querySelector('.w-og img,.w-og video');return !m||m.naturalWidth||m.readyState>=2})()", timeout=8000)
                p.wait_for_timeout(700)
                p.screenshot(path=str(OUT / f"wake-onizle-{a.rsplit('.', 1)[1].lower()}-{t}.png"))
                bak(f"{a} önizleme", tur == {"png": "resim", "mp4": "video", "pdf": "pdf", "txt": "metin", "HEIC": "resim", "key": "yok"}[a.rsplit('.', 1)[1]], tur)
                if tur == "yok":
                    bak("dosya yokken Aç/Klasör/Kopyala kapalı", p.evaluate("[...document.querySelectorAll('.w-oa [data-o]')].filter(b=>b.disabled).length") == 3)
                if a.endswith(".HEIC"):
                    if HEIC_ORNEK:
                        bak("HEIC önizlemesi çizildi (PC'de JPEG'e çevrildi)", p.evaluate("(document.querySelector('.w-og img')?.naturalWidth||0)") > 0)
                    else:
                        print("ATLANDI HEIC codec: WAKE_HEIC_ORNEK verilmedi", flush=True)
                p.keyboard.press("Escape")
                p.wait_for_selector(".w-ort", state="detached", timeout=3000)
            # küçük resimler (gelen png + HEIC, giden png)
            p.wait_for_function("document.querySelectorAll('.kkr').length>=2 && [...document.querySelectorAll('.kkr')].every(i=>i.complete)", timeout=20000)
            kr = p.evaluate("[...document.querySelectorAll('.kkr')].map(i=>[i.closest('[data-id]').dataset.id,i.naturalWidth])")
            bak("liste küçük resimleri", sum(1 for _, w in kr if w == 160) >= (3 if HEIC_ORNEK else 2), kr)
            # giden: önizleme, bulunamadı, sağ tık "Listeden kaldır" (kaynak kalır)
            p.click('[data-onz][data-id="a00000000001"] .metin'); p.wait_for_selector(".w-onz")
            p.wait_for_timeout(600)
            p.screenshot(path=str(OUT / f"wake-giden-onizle-{t}.png"))
            bak("giden önizleme", p.get_attribute(".w-onz", "data-tur") == "resim" and p.locator('.w-onz [data-o="kaldir"]').count() == 1
                and p.locator('.w-onz [data-o="sil"]').count() == 0)
            p.keyboard.press("Escape"); p.wait_for_selector(".w-ort", state="detached")
            p.click('[data-onz][data-id="a00000000002"] .metin'); p.wait_for_selector(".w-onz")
            bak("giden kaynak yok: Bulunamadı", p.get_attribute(".w-onz", "data-tur") == "yok" and T("Bulunamadı") in p.inner_text(".w-og"))
            p.keyboard.press("Escape"); p.wait_for_selector(".w-ort", state="detached")
            p.click('[data-onz][data-id="a00000000001"] .metin', button="right"); p.wait_for_selector(".w-sm"); p.wait_for_timeout(250)
            p.screenshot(path=str(OUT / f"wake-giden-sagtik-{t}.png"))
            bak("giden sağ tık: Listeden kaldır", T("Listeden kaldır") in p.inner_text(".w-sm") and T("Sil") not in p.inner_text(".w-sm").split())
            if t == "acik":  # son tur: kaldırma kalıcı
                p.click('.w-sm [data-o="kaldir"]'); p.wait_for_timeout(700)
                bak("Listeden kaldır: satır gitti, kaynak duruyor", p.locator('[data-id="a00000000001"]').count() == 0 and (KAY / "tasarim-v2.png").exists())
            else:
                p.keyboard.press("Escape")
            # önizleme düğmeleri (taklit): Aç, Klasörde göster, Kopyala
            if t == "koyu":
                p.click('[data-onz][data-id="000000000000"] .metin'); p.wait_for_selector(".w-onz")
                for o in ("ac", "goster", "kopyala"):
                    p.click(f'.w-onz [data-o="{o}"]')
                p.wait_for_timeout(300)
                bak("önizleme Aç/Klasörde göster/Kopyala doğru id ile", [c[:2] for c in CAGRI[-3:]] == [("ac", "000000000000"), ("goster", "000000000000"), ("kopyala", "000000000000")], CAGRI[-3:])
                bak("Kopyala geri bildirimi", p.inner_text('.w-onz [data-o="kopyala"]') == T("Kopyalandı"))
                p.keyboard.press("Escape"); p.wait_for_selector(".w-ort", state="detached")
            # sağ tık menüsü
            p.click('[data-onz][data-id="000000000000"] .metin', button="right")
            p.wait_for_selector(".w-sm")
            p.wait_for_timeout(250)
            p.screenshot(path=str(OUT / f"wake-sagtik-{t}.png"))
            bak("sağ tık 5 seçenek", p.locator(".w-sm .mi").count() == 5, p.inner_text(".w-sm").replace("\n", " · "))
            if t == "koyu":
                p.click('.w-sm [data-o="goster"]')
                bak("sağ tık Klasörde göster", CAGRI[-1][:2] == ("goster", "000000000000"))
                p.click('[data-onz][data-id="000000000000"] .metin', button="right"); p.click('.w-sm [data-o="onizle"]')
                p.wait_for_selector(".w-onz"); bak("sağ tık Önizle", p.get_attribute(".w-onz", "data-tur") == "resim")
                p.keyboard.press("Escape"); p.wait_for_selector(".w-ort", state="detached")
                # Sil: iki adım, dosya gider, satır gider
                p.click('[data-onz][data-id="000000000003"] .metin'); p.wait_for_selector(".w-onz")
                p.click('.w-onz [data-o="sil"]'); p.wait_for_timeout(250)
                p.screenshot(path=str(OUT / f"wake-onizle-sil-onay-{t}.png"))
                bak("Sil önce onay ister", T("Evet") in p.inner_text('.w-onz [data-o="sil"]') and (K / "notlar.txt").exists())
                p.click('.w-onz [data-o="sil"]'); p.wait_for_selector(".w-ort", state="detached")
                p.wait_for_timeout(600)
                bak("Sil: dosya ve satır gitti", not (K / "notlar.txt").exists() and p.locator('[data-id="000000000003"]').count() == 0)
                # klavye: Enter önizler
                p.focus('[data-onz][data-id="000000000001"]'); p.keyboard.press("Enter"); p.wait_for_selector(".w-onz")
                bak("Enter önizler", p.get_attribute(".w-onz", "data-tur") == "video"); p.keyboard.press("Escape")
                tasma = p.evaluate("document.documentElement.scrollWidth - innerWidth")
                bak("yatay taşma yok", tasma <= 0, tasma)
            bak(f"sayfa hatası yok ({t})", not hatalar, hatalar[:2])
            ctx.close()
        tar.close()
    # uç güvenliği: jetonsuz / yanlış jeton 403, doğru jetonla Range 206
    wd = S.durum()
    u = wd["onizle"] + "000000000000"
    def kod(url, **h):
        try:
            return urllib.request.urlopen(urllib.request.Request(url, headers=h), timeout=5).status
        except urllib.error.HTTPError as e:
            return e.code
    bak("önizleme ucu jetonsuz 403", kod(u) == 403 and kod(u + "?j=yanlis") == 403)
    bak("önizleme ucu Range 206", kod(f"{u}?j={wd['jeton']}", Range="bytes=0-99") == 206)
    bak("özgün HEIC değişmedi", not HEIC_ORNEK or open(HEIC_ORNEK, "rb").read() == (K / "IMG_2231.HEIC").read_bytes())
    bak("hiçbir uygulama açılmadı (yalnız taklit)", all(c[0] in ("ac", "goster", "kopyala") for c in CAGRI), len(CAGRI))
finally:
    srv.shutdown()
    if X:
        X.kapat()
    elif S:
        S.kapat()
    shutil.rmtree(TMP, ignore_errors=True)
print(f"wake-onizle: {sum(SONUC)}/{len(SONUC)}  ekranlar: {OUT}")
sys.exit(0 if all(SONUC) else 1)
