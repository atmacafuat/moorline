"""Eşleşme akışı — EKRANSIZ görüntü denemesi (pencere açmaz; 8787/8788/8790'a dokunmaz; veri geçici klasörde).

  py -3.11 pc/tests/eslesme_ekran_dene.py [cikti]     varsayılan pc/tests/eslesme_ekran/

arayuz.html headless Chromium'da, köprü sahte; goz.cihaz_durum/eslestirme_ac/cihaz_* gerçek guven.py'ye gider
(MOORLINE_VERI geçici). Adımlar (koyu + açık): ilk açılış kartı (QR kendiliğinden) → telefon QR'ı okutur (gerçek
guven.eslestir) → Wake sayfasındayken onay kartı ≤1 sn → Onayla → Bağlandı → Cihazlar paneli (izinler kapalı) → izin aç.

  MOORLINE_EXE=masaustu/target/release/Moorline.exe ...   aynı akış Rust'a karşı: goz.* köprü çağrıları exe'nin
  /deneme/kopru ucuna, telefon gerçek HTTPS (sabitlenmiş) ile POST /eslestir ve GET /durum yapar (exe ekransız, 8831/8832).
"""
import functools, hashlib, http.client, http.server, json, os, socket, ssl, subprocess, sys, tempfile, threading, time
from urllib.parse import parse_qs, urlsplit
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dil_yardim import DIL, T, dil_url  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
GOZ = Path(__file__).resolve().parents[1]
os.environ["MOORLINE_VERI"] = tempfile.mkdtemp(prefix="moorline-eslesme-")
sys.path.insert(0, str(GOZ))
import base64  # noqa: E402
import guven  # noqa: E402

OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else GOZ / "tests" / "eslesme_ekran" / DIL
if len(sys.argv) > 1:
    OUT = OUT / DIL
PORT = 8817
SONUC = []


EXE = os.environ.get("MOORLINE_EXE")


def exe_kopru(yol, *a):
    c = http.client.HTTPConnection("127.0.0.1", 8832, timeout=10)
    c.request("POST", "/deneme/kopru", json.dumps({"yol": yol, "args": a}), {"X-Yerel-Jeton": guven.yerel_jeton()})
    return json.loads(c.getresponse().read())["r"]


def telefon(yontem, yol, govde=None, jeton=""):
    """iOS gibi: sabit = sunulan DER'in SHA-256'sı."""
    b = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    b.check_hostname, b.verify_mode = False, ssl.CERT_NONE
    c = http.client.HTTPSConnection("127.0.0.1", 8831, context=b, timeout=10)
    c.connect()
    assert hashlib.sha256(c.sock.getpeercert(binary_form=True)).hexdigest() == guven.parmak_izi()
    c.request(yontem, yol, json.dumps(govde).encode() if govde else None, {"Authorization": "Bearer " + jeton} if jeton else {})
    r = c.getresponse()
    return r.status, json.loads(r.read() or b"{}")


if EXE:  # Rust'a karşı: yalnız ekran tarafı (arayüz) buradaki Chromium'da; cihaz işleri exe'de
    _exe = subprocess.Popen([EXE], env=os.environ | {"GOZ_DENEME": "1", "GOZ_PORT": "8831", "GOZ_YEREL_PORT": "8832",
                                                     "MOORLINE_PENCERESIZ": "1"})
    for _ in range(150):
        try:
            socket.create_connection(("127.0.0.1", 8832), .2).close()
            break
        except OSError:
            time.sleep(.1)
    JETON = {}

    def eslestirme_acik():
        return exe_kopru("goz.cihaz_durum")["eslestirme"]["acik"]

    def cihaz_temizle():
        for c in guven.cihazlar():
            exe_kopru("goz.cihaz_kaldir", c["id"])

    def telefon_okutur(ad, ip):
        s = parse_qs(urlsplit(exe_kopru("goz.eslestirme_ac")["metin"]).query)["s"][0]
        t0 = time.time()
        k, e = telefon("POST", "/eslestir", {"sir": s, "ad": ad})
        JETON["j"] = e.get("jeton", "")
        return k, t0

    def telefon_yoklar(cid, ip):
        telefon("GET", "/durum", jeton=JETON["j"])
else:
    def eslestirme_acik():
        return bool(guven.ESLESME.get("sir")) and guven.eslestirme_durum()["acik"]

    def cihaz_temizle():
        for c in guven.cihazlar():
            guven.iptal(c["id"])

    def telefon_okutur(ad, ip):
        guven.eslestirme_ac(PORT, ["192.168.1.40"], "MASAUSTU")
        t0 = time.time()
        k, _ = guven.eslestir(base64.urlsafe_b64encode(guven.ESLESME["sir"]).decode(), ad, ip)
        return k, t0

    def telefon_yoklar(cid, ip):
        guven.gorundu(cid, ip)


def kopru(ad, metod, args):
    if EXE and ad == "goz":
        return exe_kopru(f"goz.{metod}", *args)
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
        cihaz_temizle()
        ctx = tar.new_context(viewport={"width": 1280, "height": 800}, device_scale_factor=1.25, color_scheme=tema)
        ctx.expose_function("__kopru", kopru)
        ctx.add_init_script(KOPRU_JS)
        p = ctx.new_page()
        hatalar = []
        p.on("pageerror", lambda e: hatalar.append(str(e)) if "cihaz" in (e.stack or "") or "kabuk" in (e.stack or "") else None)
        p.goto(dil_url(f"http://127.0.0.1:{PORT}/arayuz.html"))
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
        bak(f"panel/kart kapalıyken QR penceresi kapandı ({t})", not eslestirme_acik())
        k, t0 = telefon_okutur("Ada'nın iPhone'u", "192.168.1.23")
        p.wait_for_function("document.getElementById('cb-onay').open", timeout=3000)
        bak(f"onay kartı ≤1.2 sn ({t})", time.time() - t0 <= 1.2, f"{time.time() - t0:.2f} sn")
        p.wait_for_timeout(500)
        bak(f"çip 'onay bekliyor' ({t})", p.evaluate("document.querySelector('.sayfa:not([hidden]) .rozet').dataset.d") == "bekliyor")
        p.screenshot(path=str(OUT / f"2-onay-karti-{t}.png"))
        # 3) Onayla → Bağlandı
        p.click("#cb-onay [data-o=evet]"); p.wait_for_timeout(700)
        p.screenshot(path=str(OUT / f"3-baglandi-{t}.png"))
        telefon_yoklar(guven.cihazlar()[0]["id"], "192.168.1.23")  # telefon onaydan hemen sonra yoklar
        bak(f"cihaz onaylandı ({t})", guven.cihazlar()[0]["onayli"] and guven.cihazlar()[0]["izinler"] == [])
        # 4) panel açılır, izinler kapalı; bir izni aç
        p.wait_for_function("document.getElementById('cb-panel').open&&document.querySelector('#cb-liste .cb-t')", timeout=4000)
        p.wait_for_timeout(700)
        p.screenshot(path=str(OUT / f"4-cihazlar-paneli-{t}.png"))
        bak(f"tüm izinler kapalı başlar ({t})", p.evaluate("document.querySelectorAll('#cb-liste .cb-t.on').length") == 0)
        p.click("#cb-liste .cb-t[data-i=ses]"); p.click("#cb-liste .cb-t[data-i=kilitle]"); p.wait_for_timeout(1300)
        bak(f"izin açıldı ({t})", guven.cihazlar()[0]["izinler"] == ["kilitle", "ses"], guven.cihazlar()[0]["izinler"])
        p.screenshot(path=str(OUT / f"5-izinler-acik-{t}.png"))
        bak(f"cihaz varken panelde QR kapalı, eşleşme penceresi yok ({t})", not eslestirme_acik() and not p.evaluate("!!document.querySelector('#cb-panel [data-qr] svg')"))
        p.click("[data-p=yeni]"); p.wait_for_function("document.querySelector('#cb-panel [data-qr] svg')", timeout=3000)
        bak(f"'Yeni telefon' QR'ı açar ({t})", eslestirme_acik())
        p.keyboard.press("Escape"); p.wait_for_timeout(1200)
        bak(f"çip 'bağlı' ({t})", p.evaluate("document.querySelector('.sayfa:not([hidden]) .rozet').dataset.d") == "bagli")
        bak(f"sayfa hatası yok ({t})", not hatalar, hatalar[:2])
        ctx.close()
    tar.close()
srv.shutdown()
if EXE:
    _exe.kill()
print(f"\n{sum(SONUC)}/{len(SONUC)} geçti · görüntüler: {OUT}")
sys.exit(0 if all(SONUC) else 1)
