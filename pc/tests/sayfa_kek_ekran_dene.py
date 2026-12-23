"""Kumanda · Ekran · Kamera sayfaları — EKRANSIZ görüntü denemesi (pencere açmaz; köprü sahte, gerçek çekirdeğe dokunmaz).

  py -3.11 pc/tests/sayfa_kek_ekran_dene.py [cikti]     varsayılan %TEMP%/moorline-sayfa-kek/<dil> (depo dışı)

Koyu + açık 1200×760 ve dar 860×700: her sayfa canlı veriyle çizilir; düğmeler köprüyü çağırır (ses, medya, güç, eylem
düzenleyici, ekran aç/kapat + konum + yön + çözünürlük, kamera aç/kapat + ayna); araç durum kodları çevrilir, ham kod/Flux/Odak
görünmez; Wi-Fi seçeneği gizli; sanal kamera ışığı gerçek durumu gösterir; .NET eksikse indirme bağlantısı var; simge düğmelerinin aria-label'ı var,
tıklanabilir alanlar ≥26 px (bölmeli seçici parçaları hariç); yatay taşma yok; sayfa kaynaklı konsol hatası yok.
"""
import functools, http.server, json, sys, tempfile, threading, urllib.parse
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dil_yardim import DIL, dil_url  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
PC = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.gettempdir()) / "moorline-sayfa-kek" / DIL
PORT = 8834
SONUC = []
SAYFALAR = ["goz", "kumanda", "ekran", "kamera", "wake", "ses", "ayarlar"]
CAGRI = []

EYLEM = [
    {"id": "claude", "ad": "Claude", "simge": "sparkle", "exe": "C:\\a\\claude.exe", "arg": "", "surec": "claude.exe", "tur": "uygulama", "acik": True},
    {"id": "chrome", "ad": "Chrome", "simge": "globe", "exe": "C:\\a\\chrome.exe", "arg": "", "surec": "chrome.exe", "tur": "uygulama", "acik": True},
    {"id": "code", "ad": "VS Code", "simge": "terminal", "exe": "C:\\a\\code.exe", "arg": "", "surec": "code.exe", "tur": "uygulama"},
    {"id": "spotify", "ad": "Spotify", "simge": "music.note", "exe": "C:\\a\\spotify.exe", "arg": "", "surec": "spotify.exe", "tur": "uygulama", "acik": True},
    {"id": "obs", "ad": "OBS", "simge": "camera", "exe": "C:\\a\\obs.exe", "arg": "", "surec": "obs.exe", "tur": "uygulama"},
    {"id": "steam", "ad": "Steam", "simge": "gamecontroller", "exe": "C:\\a\\steam.exe", "arg": "", "surec": "steam.exe", "tur": "uygulama"},
    {"id": "dosya", "ad": "Dosyalar", "simge": "folder", "exe": "C:\\Windows\\explorer.exe", "arg": "", "surec": "explorer.exe", "tur": "uygulama"},
    {"id": "kilitle", "ad": "Kilitle", "simge": "lock", "tur": "guc"},
    {"id": "uyku", "ad": "Uyku", "simge": "moon", "tur": "guc"},
    {"id": "yeniden", "ad": "Yeniden", "simge": "arrow.clockwise", "tur": "guc"},
    {"id": "kapat", "ad": "Kapat", "simge": "power", "tur": "guc"},
]
# vizör karesi: 16:9 sahte görüntü (gerçek akış yok); onizle() bunu <img>'e verir
KARE = ("data:image/svg+xml," + urllib.parse.quote(
    '<svg xmlns="http://www.w3.org/2000/svg" width="1920" height="1080" viewBox="0 0 160 90"><defs><radialGradient id="g" cx=".78" cy=".22" r=".7">'
    '<stop offset="0" stop-color="#f3c58c"/><stop offset=".45" stop-color="#7a5236"/><stop offset="1" stop-color="#241812"/></radialGradient></defs>'
    '<rect width="160" height="90" fill="url(#g)"/><rect y="70" width="160" height="20" fill="#1a110c" opacity=".7"/>'
    '<circle cx="72" cy="42" r="13" fill="#3b2a20"/><path d="M44 90c2-18 14-28 28-28s26 10 28 28z" fill="#3b2a20"/></svg>'))
DURUM = {
    "ekran": {"asama": "canli", "surec": True, "ayar": {"mode": "usb", "ip": "", "code": "", "res": 1, "mbps": 60, "rot": 0, "pos": 2},
              "cozunurluk": "2556x1179", "telefon": "Ada'nın iPhone'u", "ms": 18, "fps": 60, "mbps": 24, "guvenli": True},
    "kamera": {"asama": "acik", "bagli": True, "onizleme": KARE, "fps": 30, "mbps": 8.2, "ayar": {"mode": "usb", "ayna": True},
               "state": {"camera": "on", "w": 1920, "h": 1080, "fps": 30, "zoom": 1, "ev": 0, "ae": "auto", "af": "auto", "awb": "auto", "torch": False},
               "caps": {"cameras": [{"id": "on", "position": "front", "name": "Ön", "device_type": "TrueDepth"},
                                    {"id": "arka", "position": "back", "name": "Geniş", "device_type": "WideAngle"}],
                        "torch": True, "zoom_min": 1, "zoom_max": 5, "ev_min": -2, "ev_max": 2, "af_lock": True, "wb_gains": True,
                        "formats": [{"w": 1280, "h": 720, "max_fps": 60}, {"w": 1920, "h": 1080, "max_fps": 60}], "codecs": ["h264", "hevc"]},
               "setler": ["Masa"]},
}


def kopru(ad, metod, args):
    CAGRI.append([ad, metod, args])
    if ad == "helm" and metod == "sayfalar":
        return {"sayfalar": SAYFALAR, "tema": "", "ad": "Moorline", "sayfa": "kumanda"}
    if ad == "goz" and metod == "isler":
        return {"isler": [], "projeler": []}
    if ad == "kumanda":
        if metod == "durum":
            return {"hal": "canli", "hazir": True, "ad": "MASAUSTU", "ip": "192.168.1.40", "cpu": 3.4, "ram_mb": 12.6, "ms": 4.2, "uyanma_dk": 3,
                    "ses": {"seviye": 42, "sessiz": False},
                    "cihazlar": [{"id": "a1", "cihaz": "Ada'nın iPhone'u", "son": "ses · 2 dk"}]}
        if metod == "parlaklik":
            return {"seviye": args[0] if args else 70}
        if metod == "ses":
            return {"seviye": args[0] if args and args[0] is not None else 42, "sessiz": bool(args[1]) if len(args) > 1 and args[1] is not None else False}
        if metod == "medya_durum":
            return {"baslik": "Gece Yolu", "sanatci": "Mavi Ses", "uygulama": "Spotify", "oynuyor": True}
        if metod == "medya":
            return True
        if metod == "eylemler":
            return {"eylemler": EYLEM}
        if metod == "kayit":
            # kayit.txt sona ekler: en yeni en altta
            return {"satirlar": ["2026-12-12 21:00:00 | medya · oynat | Ada'nın iPhone'u", "2026-12-12 23:10:00 | kilitle | Ada'nın iPhone'u",
                                 "2026-12-13 12:40:00 | parlaklik · 70 | Ada'nın iPhone'u", "2026-12-13 13:50:02 | claude | Ada'nın iPhone'u",
                                 "2026-12-13 14:02:10 | ses · 42 | Ada'nın iPhone'u"]}
        if metod == "calistir":
            return {"durum": "kuru", "exe": "C:\\a\\x.exe", "var": True} if args[1] else {"durum": "tamam"}
        return None
    if ad == "ekran":
        d = DURUM["ekran"]
        if metod == "ayar":
            d["ayar"].update(args[0])
        elif metod == "durdur":
            d.update(asama="kapali", surec=False)
        elif metod == "ac":
            d.update(asama="canli", surec=True)
        return json.loads(json.dumps(d))
    if ad == "kamera":
        d = DURUM["kamera"]
        if metod == "kapat":
            d["asama"] = "kapali"
        elif metod == "ac":
            d["asama"] = "acik"
        elif metod == "komut" and args and args[0].get("komut") == "ayna":
            d["ayar"]["ayna"] = args[0]["acik"]
        return json.loads(json.dumps(d)) if metod in ("durum", "ac", "kapat") else True
    return None


def bak(ad, kosul, ek=""):
    SONUC.append(bool(kosul))
    print(("GEÇTİ " if kosul else "KALDI ") + ad + (f"  {ek}" if ek else ""), flush=True)


def cagrildi(ad, metod):
    return any(c[0] == ad and c[1] == metod for c in CAGRI)


class Sessiz(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


srv = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), functools.partial(Sessiz, directory=str(PC)))
threading.Thread(target=srv.serve_forever, daemon=True).start()
KOPRU_JS = """
window.pywebview = { api: new Proxy({}, { get: (_, ad) => typeof ad !== 'string' || ad === 'then' ? undefined :
  new Proxy({}, { get: (_, m) => typeof m !== 'string' || m === 'then' ? undefined : (...a) => window.__kopru(ad, m, a) }) }) };
"""
# görünür etkileşimli öğeler: simge düğmesinin adı var mı, en az 36 px mi, sayfa yatay taşıyor mu
DENETIM = """(ad) => {
  const k = document.querySelector(`.sayfa[data-sayfa=${ad}]`), r0 = k.getBoundingClientRect();
  const el = [...k.querySelectorAll('button,[role=slider],[role=switch],input')].filter(e => e.offsetWidth && !e.closest('[hidden]'));
  const adsiz = el.filter(e => e.tagName === 'BUTTON' && !e.textContent.trim() && !e.getAttribute('aria-label')).map(e => e.className);
  const kucuk = el.filter(e => { const r = e.getBoundingClientRect(); return Math.min(r.width, r.height) < 26 && !e.closest('.seg'); }).map(e => e.className || e.tagName);
  const g = k.querySelector('.govde');
  return { adsiz, kucuk, tasma: g.scrollWidth - g.clientWidth };
}"""
from playwright.sync_api import sync_playwright  # noqa: E402

OUT.mkdir(parents=True, exist_ok=True)

with sync_playwright() as pw:
    tar = pw.chromium.launch(headless=True)
    for tema, gen, yuk in (("light", 1200, 760), ("dark", 1200, 760), ("light", 860, 700)):
        t = ("koyu" if tema == "dark" else "acik") + ("-dar" if gen < 1000 else "")
        ctx = tar.new_context(viewport={"width": gen, "height": yuk}, device_scale_factor=1, color_scheme=tema)
        ctx.expose_function("__kopru", kopru)
        ctx.add_init_script(KOPRU_JS)
        p = ctx.new_page()
        hatalar = []
        p.on("pageerror", lambda e: any(f in (e.stack or "") for f in ("kumanda.js", "ekran.js", "kamera.js")) and hatalar.append(str(e)))
        p.goto(dil_url(f"http://127.0.0.1:{PORT}/arayuz.html"))
        p.evaluate("dispatchEvent(new Event('pywebviewready'))")
        p.wait_for_function("Helm.etkin==='kumanda'", timeout=8000)
        p.evaluate("Helm.telefon({d:'bagli', t:\"Ada'nın iPhone'u · USB · %64\"})")

        # ---- Kumanda ----
        p.wait_for_function("document.querySelectorAll('.km-izg .km-k[data-id]').length===7", timeout=6000)
        p.wait_for_function("document.querySelectorAll('.km-kl .km-ks2').length>0", timeout=6000)
        p.wait_for_timeout(600)
        p.mouse.move(1, 1); p.screenshot(path=str(OUT / f"kumanda-{t}.png"))
        d = p.evaluate(DENETIM, "kumanda")
        bak(f"kumanda: simge düğmeleri adlı ({t})", not d["adsiz"], str(d["adsiz"][:4]))
        bak(f"kumanda: dokunma alanı ≥26 px ({t})", not d["kucuk"], str(d["kucuk"][:4]))
        bak(f"kumanda: yatay taşma yok ({t})", d["tasma"] <= 1, str(d["tasma"]))
        bak(f"kumanda: son işlemler görünür ({t})", p.evaluate("document.querySelector('.km-kl').offsetHeight>0"))
        if t == "acik":
            CAGRI.clear()
            p.focus(".km-kayd[data-k=ses]"); p.keyboard.press("ArrowRight"); p.wait_for_timeout(400)
            bak("kumanda: ses sürgüsü klavyeyle köprüyü çağırır", cagrildi("kumanda", "ses"))
            p.click(".km-kon [data-m=ileri]"); p.wait_for_timeout(200)
            bak("kumanda: medya düğmesi çağırır", cagrildi("kumanda", "medya"))
            p.click(".km-g[data-id=kilitle]"); p.wait_for_timeout(200)
            bak("kumanda: güç düğmesi çağırır", cagrildi("kumanda", "calistir"))
            p.click(".km-izg .km-k[data-id=chrome]"); p.wait_for_timeout(400)
            bak("kumanda: uygulama düzenleyici açılır", p.evaluate("!document.querySelector('.km-ort').hidden"))
            p.mouse.move(1, 1); p.screenshot(path=str(OUT / f"kumanda-duzen-{t}.png"))
            p.keyboard.press("Escape"); p.wait_for_timeout(300)
            bak("kumanda: Escape düzenleyiciyi kapatır", p.evaluate("document.querySelector('.km-ort').hidden"))

        # ---- Ekran ----
        p.evaluate("Helm.git('ekran')")
        p.wait_for_function("document.querySelector('.ek')?.dataset.asama==='canli'", timeout=6000)
        p.wait_for_timeout(700)
        p.mouse.move(1, 1); p.screenshot(path=str(OUT / f"ekran-{t}.png"))
        d = p.evaluate(DENETIM, "ekran")
        bak(f"ekran: simge düğmeleri adlı ({t})", not d["adsiz"], str(d["adsiz"][:4]))
        bak(f"ekran: dokunma alanı ≥26 px ({t})", not d["kucuk"], str(d["kucuk"][:4]))
        bak(f"ekran: yatay taşma yok ({t})", d["tasma"] <= 1, str(d["tasma"]))
        bak(f"ekran: ölçüler gerçek ({t})", "18" in p.evaluate("document.querySelector('.ek-ol').textContent"))
        if t == "acik":
            CAGRI.clear()
            p.click(".ek-pos [data-v='0']"); p.wait_for_timeout(300)
            bak("ekran: konum seçici ayar gönderir", any(c[1] == "ayar" and c[2][0].get("pos") == 0 for c in CAGRI))
            p.click(".ek-rot [data-v='1']"); p.wait_for_timeout(300)
            bak("ekran: yön seçici ayar gönderir", any(c[1] == "ayar" and c[2][0].get("rot") == 1 for c in CAGRI))
            p.click(".segm[data-a=res] [data-v='2']"); p.wait_for_timeout(300)
            bak("ekran: çözünürlük ayar gönderir", any(c[1] == "ayar" and c[2][0].get("res") == 2 for c in CAGRI))
            p.click("[data-e=ac]"); p.wait_for_timeout(500)
            bak("ekran: Durdur köprüyü çağırır", cagrildi("ekran", "durdur"))
            p.mouse.move(1, 1); p.screenshot(path=str(OUT / f"ekran-kapali-{t}.png"))
            p.click("[data-e=ac]"); p.wait_for_timeout(500)
            bak("ekran: Başlat köprüyü çağırır", cagrildi("ekran", "ac"))

            asil = json.loads(json.dumps(DURUM["ekran"]))
            for as_, kod in [("hata", k) for k in ("hata_usbmuxd", "hata_sanal_ekran", "hata_nvidia", "hata_surucu", "hata_yakalama", "hata_baglanti", "indirilemedi", "kod 5 at Flux.Program.Main()")] + \
                    [("bekliyor", k) for k in ("iphone_yok", "uygulama_kapali", "koptu", "ayrildi", "baglaniyor", "telefon_yanitsiz")] + [("basliyor", "indiriliyor")]:
                DURUM["ekran"].update(asama=as_, metin=kod, surec=True)
                p.evaluate("Helm.git('kumanda')"); p.evaluate("Helm.git('ekran')"); p.wait_for_timeout(250)
                m = p.inner_text(".ek-uy .dmet")
                bak(f"ekran: {kod} çevrildi", m and "_" not in m and "Flux" not in m and m not in ("indiriliyor", "koptu"), m)
            CAGRI.clear(); p.click("[data-e=ac]", timeout=3000); p.wait_for_timeout(300)  # son durum: indiriliyor
            bak("ekran: ffmpeg inerken Durdur çalışır", cagrildi("ekran", "durdur"))
            CAGRI.clear(); p.dblclick("[data-e=ac]", delay=0); p.wait_for_timeout(500)
            bak("ekran: çift tık tek eylem", sum(c[:2] in (["ekran", "ac"], ["ekran", "durdur"], ("ekran", "ac"), ("ekran", "durdur")) for c in CAGRI) == 1, str(CAGRI))
            DURUM["ekran"].update(asama="eksik", metin="", surec=False, eksik=["Flux.exe", ".NET 10"])
            p.evaluate("Helm.git('kumanda')"); p.evaluate("Helm.git('ekran')"); p.wait_for_timeout(300)
            CAGRI.clear(); m = p.inner_text(".ek"); p.click(".eks [data-url]"); p.wait_for_timeout(200)
            bak("ekran: .NET eksik → resmî indirme sayfası", any(c[1] == "disari" and c[2][0].startswith("https://dotnet.microsoft.com/") for c in CAGRI))
            bak("ekran: Flux ve Wi-Fi görünmez", "Flux" not in m and "Wi-Fi" not in m, m[:80])
            p.mouse.move(1, 1); p.screenshot(path=str(OUT / f"ekran-eksik-{t}.png"))
            DURUM["ekran"].clear(); DURUM["ekran"].update(asil)

        # ---- Kamera ----
        p.evaluate("Helm.git('kamera')")
        p.wait_for_function("document.querySelector('.kam')?.dataset.a==='canli'", timeout=6000)
        p.wait_for_function("document.querySelector('.vizor').classList.contains('kareli')", timeout=6000)
        p.wait_for_timeout(800)
        p.mouse.move(1, 1); p.screenshot(path=str(OUT / f"kamera-{t}.png"))
        d = p.evaluate(DENETIM, "kamera")
        bak(f"kamera: simge düğmeleri adlı ({t})", not d["adsiz"], str(d["adsiz"][:4]))
        bak(f"kamera: dokunma alanı ≥26 px ({t})", not d["kucuk"], str(d["kucuk"][:4]))
        bak(f"kamera: yatay taşma yok ({t})", d["tasma"] <= 1, str(d["tasma"]))
        if t == "acik":
            CAGRI.clear()
            p.click("[data-sw=ayna]"); p.wait_for_timeout(300)
            bak("kamera: ayna anahtarı komut gönderir", any(c[1] == "komut" and c[2][0].get("komut") == "ayna" for c in CAGRI))
            p.click(".acb"); p.wait_for_timeout(700)
            bak("kamera: Durdur köprüyü çağırır", cagrildi("kamera", "kapat"))
            p.mouse.move(1, 1); p.screenshot(path=str(OUT / f"kamera-kapali-{t}.png"))
            p.click(".acb"); p.wait_for_timeout(700)
            bak("kamera: Başlat köprüyü çağırır", cagrildi("kamera", "ac"))
            asil = json.loads(json.dumps(DURUM["kamera"]))
            isik = lambda: p.evaluate("getComputedStyle(document.querySelector('.vk')).backgroundColor")
            sonuk = isik(); DURUM["kamera"]["sanal"] = True; p.wait_for_timeout(1200)
            bak("kamera: sanal kamera ışığı yalnız gerçekten varken yanar", isik() != sonuk, f"{sonuk} → {isik()}")
            DURUM["kamera"].update(bagli=False, sanal=False)
            metin = {}
            for kod in ("iphone_yok", "kablo_cikti", "uygulama_kapali", "uygulama_kapandi", "koptu", "hata"):
                DURUM["kamera"]["durum"] = kod; p.wait_for_timeout(700)
                m = metin[kod] = p.inner_text(".bekle b")
                bak(f"kamera: {kod} çevrildi", m and "_" not in m and m != kod and "Odak" not in m, m)
            bak("kamera: çözücü hatası \"iPhone bekleniyor\" demez", metin["hata"] != metin["iphone_yok"], metin["hata"])
            for as_, ek in (("basliyor", {"durum": "indiriliyor"}), ("hata", {"hata": "indirilemedi"}), ("zaten", {}), ("eksik", {"eksik": True, "net_yok": False}), ("eksik", {"eksik": True, "net_yok": True})):
                DURUM["kamera"].update(asama=as_, durum="", **ek) if "durum" not in ek else DURUM["kamera"].update(asama=as_, **ek)
                p.wait_for_timeout(700); m = p.inner_text(".kam")
                bak(f"kamera: {as_} metni ({ek})", p.inner_text(".bekle b") and not any(x in m for x in ("Odak", "Wi-Fi", "indiriliyor", "indirilemedi\n_")), m[:80].replace("\n", " | "))
            CAGRI.clear(); DURUM["kamera"].update(asama="basliyor", durum="indiriliyor", eksik=False, net_yok=False); p.wait_for_timeout(700)
            p.click(".acb", timeout=3000); p.wait_for_timeout(300)
            bak("kamera: ffmpeg inerken Durdur çalışır", cagrildi("kamera", "kapat") and not cagrildi("kamera", "ac"))
            CAGRI.clear(); p.dblclick(".acb", delay=0); p.wait_for_timeout(500)
            bak("kamera: çift tık tek eylem", sum(tuple(c[:2]) in (("kamera", "ac"), ("kamera", "kapat")) for c in CAGRI) == 1, str(CAGRI))
            DURUM["kamera"].update(asama="eksik", durum="", eksik=True, net_yok=True); p.wait_for_timeout(700)
            CAGRI.clear(); p.mouse.move(1, 1); p.screenshot(path=str(OUT / f"kamera-net-{t}.png")); p.click(".bekle .net"); p.wait_for_timeout(200)
            bak("kamera: .NET eksik → resmî indirme sayfası", any(c[1] == "disari" for c in CAGRI))
            DURUM["kamera"].clear(); DURUM["kamera"].update(asil)

        bak(f"sayfa hatası yok ({t})", not hatalar, str(hatalar[:3]))
        ctx.close()
    tar.close()
srv.shutdown()
print(f"{sum(SONUC)}/{len(SONUC)} geçti · kareler: {OUT}")
sys.exit(0 if all(SONUC) else 1)
