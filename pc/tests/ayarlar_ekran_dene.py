"""Ayarlar ekranı — EKRANSIZ görüntü denemesi (pencere açmaz; köprü sahte, gerçek veri klasörüne dokunmaz).

  py -3.11 pc/tests/ayarlar_ekran_dene.py [cikti]     varsayılan pc/tests/ayarlar_ekran/

Koyu + açık geniş pencere (telefon bağlı) ve dar pencere (telefon yok): 9 grup görünür, durum satırlarında simge + ad + durum,
PC → telefon bildirimi varsayılan kapalı, tür anahtarı saklanır, modül satırı sayfaya gider, konsol hatası yok, yatay taşma yok.
"""
import functools, http.server, sys, threading, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dil_yardim import DIL, T, dil_url  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
PC = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else PC / "tests" / "ayarlar_ekran" / DIL
PORT = 8829
SONUC = []
TEL = {"var": True}
BIL = {}
SMB = {}
DUZELT = []


def kontrol():
    """teshis.rs satırları: güvenlik duvarı düğmesine basılana kadar engelli."""
    r = lambda i, h, d, z=False: {"id": i, "hal": h, "d": d, "duzelt": z}
    duvar = r("duvar", "tamam", "izinli") if "duvar" in DUZELT else r("duvar", "sorun", "engelli", True)
    ag = r("ag", "tamam", "ozel") if "ag" in DUZELT else r("ag", "sorun", "ortak", True)
    net = r("net", "tamam", "hazir") if "ag" in DUZELT else r("net", "bilinmiyor", "bilinmiyor")
    return [r("uc", "tamam", "dinliyor"), ag, duvar, net, r("apple", "tamam", "hazir"), r("ffmpeg", "tamam", "hazir"),
            r("ytdlp", "bekle", "inecek"), r("ekran", "bekle", "kurulu_degil"), r("kamera", "tamam", "hazir")]
SAYFALAR = ["goz", "kumanda", "ekran", "kamera", "wake", "ses", "ayarlar"]


def eslesme():
    if not TEL["var"]:
        return {"var": False, "kimlik": "", "bekleyen": []}
    return {"var": True, "kimlik": "Ada'nın iPhone'u, 192.168.1.23", "zaman": time.time() - 30, "bekleyen": []}


def goz_durum():
    return {"acik": True, "api": "", "hata": "", "duraklatildi": False, "kurulum": False, "kaldigi_yer": 0, "ayar": {},
            "islenenler": [], "bekleyenler": [], "parti": None, "sira": 0, "ad": "MASAUSTU", "ipler": ["192.168.1.40"], "port": 8787,
            "anahtar_kalan": 20, "ay_maliyet": 1.25, "eslesme": eslesme(), "cihazlar": [], "eslestirme": {"acik": False},
            "eklenti": {"bagli": True, "zaman": time.time() - 60}, "tasarruf": {"acik": False}}


def kopru(ad, metod, args):
    if ad == "helm":
        if metod == "sayfalar":
            return {"sayfalar": SAYFALAR, "tema": "", "ad": "Moorline", "sayfa": "ayarlar"}
        if metod == "bildirim":  # ayar.json yerine bellek
            if args:
                BIL["son"] = args[0]
            return BIL.get("son")
        if metod == "smb_adres":
            return {"ip": "192.168.1.40", "url": "smb://192.168.1.40"}
        if metod == "smb_ayar":
            SMB["ayar"] = True
            return True
        if metod == "guncel_denetle":
            return {"d": "yok"}
        if metod == "ayarlar":
            return {"surum": "1.4.0", "bagimlilik": kontrol()}
        if metod == "teshis_duzelt":
            DUZELT.append(args[0])
            return {"ok": True}
        return None
    if ad == "goz":
        if metod == "durum":
            return goz_durum()
        if metod == "cihaz_durum":
            return {"eslesme": eslesme(), "cihazlar": [], "eslestirme": {"acik": False}}
        if metod == "panoya":
            SMB["pano"] = args[0]
            return True
        if metod == "canli":
            return {"yeni": 2}
        if metod == "kisi":
            return {"ad": "Ada", "projeler": ["Moorline"], "dil": "tr", "ai_saglayici": "anthropic", "aylik_tavan_dolar": 20,
                    "git_esitle": False, "aktar_klasoru": "", "anahtar": True, "veri": "42 MB"}
        if metod == "isler":
            return {"isler": [], "projeler": ["Moorline"]}
        if metod == "eslestirme_ac":
            return {"svg": '<svg viewBox="0 0 1 1"></svg>', "kalan": 120}
        return None
    if metod != "durum":
        return None
    return {"kumanda": {"hal": "canli", "hazir": True, "ip": "192.168.1.40", "cihazlar": [{}]},
            "ekran": {"asama": "kapali"}, "kamera": {"asama": "acik", "bagli": True},
            "wake": {"acik": True, "canli": []}, "ses": {"surec": True, "eksik": False, "s": {"bt": {"asama": "bagli"}}}}.get(ad)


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
# her durum satırı: simge (svg) + ad (.m1 dolu) + durum (.m2 dolu / anahtar / nokta / mavi metin düğme)
SATIRLAR = """(sel) => [...document.querySelectorAll(sel)].filter(r => r.getClientRects().length).map(r => ({
  ad: (r.querySelector('.m1')?.textContent || '').trim(),
  simge: !!r.querySelector('.ikon svg'),
  durum: !!(r.querySelector('.m2:not(:empty)') || r.querySelector('.anh') || r.querySelector('.dur[data-d]:not([data-d=""])') || r.querySelector('.dur') || r.querySelector('.a-lb:not(:empty)'))
}))"""
GRUPLAR = [T(x) for x in ("Cihazlar", "Bağlantı", "Modüller", "Dosyalar'da aç", "Yakınlık", "Bildirimler", "Sen", "Veri ve yedek", "Hakkında")]

from playwright.sync_api import sync_playwright  # noqa: E402

OUT.mkdir(parents=True, exist_ok=True)


def ac(tar, tema, w, h):
    ctx = tar.new_context(viewport={"width": w, "height": h}, device_scale_factor=1.25, color_scheme=tema)
    ctx.expose_function("__kopru", kopru)
    ctx.add_init_script(KOPRU_JS)
    p = ctx.new_page()
    hatalar = []
    p.on("pageerror", lambda e: hatalar.append(str(e) + " " + (e.stack or "")[:300]))
    p.on("console", lambda m: m.type == "error" and hatalar.append(m.text))
    p.goto(dil_url(f"http://127.0.0.1:{PORT}/arayuz.html"))
    p.evaluate("dispatchEvent(new Event('pywebviewready'))")
    p.evaluate("document.fonts.ready")
    p.wait_for_function("Helm.etkin==='ayarlar' && document.querySelectorAll('#a-mod .a-m').length", timeout=8000)
    p.wait_for_function("document.querySelector('#a-mod .a-m[data-m=kumanda] [data-d]').textContent", timeout=5000)
    p.wait_for_timeout(600)
    return ctx, p, hatalar


with sync_playwright() as pw:
    tar = pw.chromium.launch(headless=True)
    for tema in ("dark", "light"):
        t = "koyu" if tema == "dark" else "acik"
        TEL["var"] = True
        BIL.clear()
        DUZELT.clear()
        ctx, p, hatalar = ac(tar, tema, 1280, 1180)
        gor = p.evaluate("[...document.querySelectorAll('.sayfa[data-sayfa=ayarlar] .grup-bas')].filter(e=>e.getClientRects().length).map(e=>e.textContent)")
        bak(f"9 grup görünür ({t})", gor == GRUPLAR, gor)
        for sel, ad in (("#a-cih .satir", "Cihazlar"), ("#a-mod .satir", "Modüller"), ("#a-bil .satir", "Bildirimler")):
            r = p.evaluate(SATIRLAR, sel)
            eks = [x for x in r if not (x["ad"] and x["simge"] and x["durum"])]
            bak(f"{ad}: her satırda simge + ad + durum ({t})", r and not eks, eks or len(r))
        r = p.evaluate(SATIRLAR, "#a-sen .satir, #a-veri .satir, #a-hak .satir")
        bak(f"Sen/Veri/Hakkında: her satırda simge ({t})", r and all(x["simge"] for x in r))
        bak(f"6 modül satırı ({t})", p.evaluate("[...document.querySelectorAll('#a-mod .a-m')].map(b=>b.dataset.m).join()") == "goz,ses,wake,ekran,kamera,kumanda")
        mod = p.evaluate("Object.fromEntries([...document.querySelectorAll('#a-mod .a-m')].map(b=>[b.dataset.m,b.querySelector('[data-d]').textContent]))")
        bak(f"modül durumları gerçek ({t})", mod.get("goz") == T("2 yeni") and mod.get("ses") == T("çalıyor") and mod.get("ekran") == T("kapalı") and T("dinliyor") in mod.get("kumanda", ""), mod)
        bak(f"telefon satırı bağlı ({t})", p.evaluate("document.querySelector('#a-cihaz').dataset.d") == "bagli" and "iPhone" in p.inner_text("#a-cihaz"))
        bak(f"telefon satırı ilk ekranda ({t})", p.evaluate("document.querySelector('#a-cihaz').getBoundingClientRect().bottom") < 300)
        bak(f"telefon → PC açık ({t})", p.get_attribute("#a-bil .anh[data-y=tel_pc]:not([data-t])", "aria-checked") == "true")
        bak(f"PC → telefon varsayılan kapalı ({t})", p.get_attribute("#a-bil .anh[data-y=pc_tel]:not([data-t])", "aria-checked") == "false"
            and p.evaluate("[...document.querySelectorAll('[data-yon=pc_tel] .a-tur')].every(r=>!r.getClientRects().length)"))
        bak(f"SMB: adres gösterilir, 3 adım ({t})", p.inner_text("#a-smb-url") == "smb://192.168.1.40" and p.evaluate("document.querySelectorAll('#a-smb .a-adim').length") == 3)
        bak(f"SMB: dokunma hedefi >=44 ({t})", p.evaluate("[...document.querySelectorAll('#a-smb button.satir')].every(b=>b.getBoundingClientRect().height>=44)"))
        p.click("#a-smb-kop"); p.wait_for_timeout(150)
        p.click("#a-smb-ayar"); p.wait_for_timeout(150)
        bak(f"SMB: kopyala + paylaşım ayarı köprüsü ({t})", SMB.get("pano") == "smb://192.168.1.40" and SMB.get("ayar") is True, SMB)
        p.screenshot(path=str(OUT / f"1-ayarlar-{t}.png"))
        # bağlantı kontrolü: özet, yalnız bozuk/bilinmeyen satır, düğme yalnız bozukta
        ozet = lambda: p.inner_text("#a-bagl .a-oz .m1")
        gorunen = lambda: p.evaluate("[...document.querySelectorAll('#a-bagl .a-k')].filter(r=>r.getClientRects().length).map(r=>r.dataset.k).join()")
        bak(f"kontrol: 2 sorun üstte ({t})", ozet() == ("2 problems" if DIL == "en" else "2 sorun") and gorunen() == "ag,duvar,net", (ozet(), gorunen()))
        bak(f"kontrol: düğme yalnız bozuk satırda ({t})", p.evaluate("[...document.querySelectorAll('#a-bagl [data-duzelt]')].map(b=>b.dataset.duzelt).join()") == "ag,duvar")
        p.click("#a-bagl .a-oz"); p.wait_for_timeout(300)
        bak(f"kontrol: özet hepsini açar ({t})", p.evaluate("[...document.querySelectorAll('#a-bagl .a-k')].every(r=>r.getClientRects().length)") and T("ilk kullanımda iner") in p.inner_text("#a-bagl [data-k=ytdlp]"))
        p.locator("#a-bag").screenshot(path=str(OUT / f"4-kontrol-{t}.png"))
        p.click("#a-bagl .a-oz")
        p.click("#a-bagl [data-duzelt=duvar]"); p.wait_for_timeout(200)
        bak(f"kontrol: düzeltince yeniden bakılır ({t})", DUZELT == ["duvar"] and ozet() == T("1 sorun") and gorunen() == "ag,net", (DUZELT, ozet(), gorunen()))
        p.click("#a-bagl [data-duzelt=ag]"); p.wait_for_timeout(200)
        bak(f"kontrol: her şey hazır ({t})", ozet() == T("Her şey hazır") and gorunen() == "", (ozet(), gorunen()))
        p.locator("#a-bag").screenshot(path=str(OUT / f"5-kontrol-hazir-{t}.png"))
        p.click("#a-gun"); p.wait_for_timeout(200)
        bak(f"güncelleme denetle: sonuç satırda ({t})", p.inner_text("#a-gun .m2") == T("Güncel"))
        bak(f"telefon → PC: yalnız göndereni olan türler ({t})", p.evaluate("[...document.querySelectorAll('[data-yon=tel_pc] .a-tur .anh')].map(b=>b.dataset.t).join()") == "pil,dosya,pano")
        # tür anahtarı saklanır
        p.click("#a-bil .anh[data-y=tel_pc][data-t=pil]"); p.wait_for_timeout(150)
        s = BIL.get("son") or {}
        bak(f"tür anahtarı saklandı ({t})", s.get("tel_pc", {}).get("tur", {}).get("pil") is False and s.get("pc_tel", {}).get("acik") is False, s)
        p.click("#a-bil .anh[data-y=pc_tel]:not([data-t])"); p.wait_for_timeout(250)
        bak(f"PC → telefon açılınca türler görünür ({t})", p.evaluate("[...document.querySelectorAll('[data-yon=pc_tel] .a-tur')].every(r=>r.getClientRects().length)"))
        p.screenshot(path=str(OUT / f"2-bildirim-acik-{t}.png"))
        bak(f"konsol hatası yok ({t})", not hatalar, hatalar[:3])
        p.click("#a-mod .a-m[data-m=kumanda]")
        bak(f"modül satırı sayfaya gider ({t})", p.wait_for_function("Helm.etkin==='kumanda'", timeout=3000) is not None)
        ctx.close()
    # dar pencere, telefon yok
    TEL["var"] = False
    DUZELT.clear()
    ctx, p, hatalar = ac(tar, "dark", 600, 1000)
    p.click("[data-i=sonra]"); p.wait_for_timeout(500)
    bak("dar: telefon yok → 'Telefonu bağla' ilk satır", p.inner_text("#a-tel") == ("Connect phone" if DIL == "en" else "Telefonu bağla")  # T() belirsiz: cihaz.* ve ayar.* iki farklı İngilizce
        and p.evaluate("document.querySelector('#a-cihaz').getBoundingClientRect().top < document.querySelector('#a-sen').getBoundingClientRect().top"))
    bak("dar: tek sütun", p.evaluate("getComputedStyle(document.querySelector('.a-iki')).gridTemplateColumns.split(' ').length") == 1)
    bak("dar: yatay taşma yok", p.evaluate("[...document.querySelectorAll('.sayfa[data-sayfa=ayarlar] .satir')].every(r=>r.scrollWidth<=r.clientWidth+1) && document.querySelector('.sayfa[data-sayfa=ayarlar] .govde').scrollWidth<=document.querySelector('.sayfa[data-sayfa=ayarlar] .govde').clientWidth+1"))
    p.locator("#a-bag").screenshot(path=str(OUT / "6-kontrol-dar.png"))
    p.screenshot(path=str(OUT / "3-dar-telefon-yok.png"))
    p.click("#a-cihaz"); p.wait_for_timeout(400)
    bak("dar: telefon satırı Cihazlar panelini açar", p.evaluate("document.getElementById('cb-panel').open"))
    bak("dar: konsol hatası yok", not hatalar, hatalar[:3])
    ctx.close()
    tar.close()
srv.shutdown()
print(f"\n{sum(SONUC)}/{len(SONUC)} geçti · görüntüler: {OUT}")
sys.exit(0 if all(SONUC) else 1)

