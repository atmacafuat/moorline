"""Göz PC arayüzü uçtan uca testi (Playwright + sahte API). Kullanım: py -3.11 test_arayuz.py
Çıktı: tasarim/yenileme/test-cikti.txt. arayuz.html / sahte.js'ye dokunmaz; gerçek veriye yazmaz."""
import os, sys, time, pathlib, traceback
from playwright.sync_api import sync_playwright

KOK = pathlib.Path(__file__).resolve().parents[1]  # pc/
CIKTI = pathlib.Path(__file__).with_name("test-cikti.txt")
KILIT = pathlib.Path(os.environ.get("OLCUM_KILIT") or pathlib.Path(__import__("tempfile").gettempdir()) / "olcum.kilit")
ILK = "20261111-000729"  # ornek.js[0]: konu'da [m:ss], doğru'da Kaynaklar + Devamı, yarar var
SONUC, SAYFA_HATA, KAYNAK_YOK = [], [], []
B = None
BUGUN = time.strftime("%Y-%m-%dT%H:%M:%S")


def kilit_bekle():
    while KILIT.exists():
        if time.time() - KILIT.stat().st_mtime > 25 * 60:
            return
        print("olcum.kilit var, 60 sn bekleniyor", flush=True)
        time.sleep(60)


def ac(sen="x", w=1440, h=900, tema="dark", az=False, bekle=True, gv="inc"):
    ctx = B.new_context(viewport={"width": w, "height": h}, color_scheme=tema, reduced_motion="reduce" if az else "no-preference")
    pg = ctx.new_page(); pg._ad = ""
    pg.on("pageerror", lambda e: SAYFA_HATA.append((pg._ad, "pageerror", str(e))))
    def kon(m):
        if m.type != "error": return
        if "Failed to load resource" in m.text: KAYNAK_YOK.append(m.text[:80])
        else: SAYFA_HATA.append((pg._ad, "console", m.text))
    pg.on("console", kon)
    pg.goto((KOK / "arayuz.html").as_uri() + f"?deneme={sen}")
    pg.wait_for_function("() => window.sahte && window.pywebview && (document.querySelector('.gc[data-id]') || document.querySelector('#durumbos .bosd') || document.querySelector('#kartlar .bosd'))", timeout=15000)
    pg.evaluate(f"sekme('{gv}',false)")  # Göz başlıktaki seçiciyle açılır; maddeler çoğunlukla İncelemeler'de
    # Helm köprüsü: api.goz.* adıyla, api.helm.* "helm." önekiyle kaydedilir
    pg.evaluate("""() => { window.__c = [];
      for (const [on, a] of [['', window.pywebview.api.goz], ['helm.', window.pywebview.api.helm]])
        for (const k of Object.keys(a)) { const o = a[k]; a[k] = (...x) => { window.__c.push([on + k, ...x]); return o(...x); } } }""")
    pg._ctx = ctx
    return pg


def git(pg, v): pg.evaluate(f"sekme('{v}',true)"); pg.wait_for_timeout(80)


def cagri(pg, ad):
    return [c[1:] for c in pg.evaluate("window.__c") if c[0] == ad]


def bekle(pg, js, ms=4000, ne="koşul"):
    try: pg.wait_for_function(js, timeout=ms)
    except Exception: raise AssertionError(f"zaman aşımı: {ne}")


def kart(pg, i=ILK): return pg.locator(f'.gc[data-id="{i}"]')
def det_ac(pg, i=ILK):
    kart(pg, i).click(); bekle(pg, "document.querySelector('#ort').classList.contains('ac')", ne="detay açılmadı")
def js(pg, e): return pg.evaluate(e)
def yeni_isaret(pg, idx=0, **kv):  # sahte durumda öğeyi değiştirir; yeni=true anahtarı değiştirip yeniden çizdirir
    pg.evaluate("([i,kv]) => Object.assign(window.sahte.durum.incelemeler[i], kv)", [idx, kv])
def ok(k, m="başarısız"):
    if not k: raise AssertionError(m)


TESTLER = []
def madde(ad, **kw):
    def d(f): TESTLER.append((ad, f, kw)); return f
    return d


# ---------------------------------------------------------------- maddeler
@madde("Göz seçicisi (Bugün/İncelemeler/Profil/İşler) + eski sekme adları + ray sayfaları + ayar kaydı")
def t_sekme(pg):
    ad = {"bugun": "Bugün", "inc": "İncelemeler", "pro": "Profil", "is": "İşler"}
    for v in ["bugun", "pro", "is", "inc"]:
        pg.click(f'#gseg [data-v="{v}"]')
        ok(js(pg, f"document.querySelector('#v-{v}').classList.contains('sel')"), f"{v} görünmedi")
        ok(js(pg, f"document.querySelector('#gseg [data-v=\"{v}\"]').classList.contains('on')"), f"{v} düğmesi seçili değil")
        bekle(pg, f"document.querySelector('#gbas').textContent==={ad[v]!r}", 1500, f"başlık {v}")
        ok(js(pg, "[...document.querySelectorAll('.gv')].filter(x=>getComputedStyle(x).display!=='none').length") == 1, "birden çok görünüm")
    ok(any(c[0] == "sekme" for c in cagri(pg, "ayar")), "ayar('sekme') çağrılmadı")
    for eski, yeni in [("kan", "pro"), ("sira", "bugun"), ("inc", "inc")]:  # helm_dene ve kayıtlı ayar eski adları kullanır
        js(pg, f"sekme('{eski}',true)"); ok(js(pg, f"document.querySelector('#v-{yeni}').classList.contains('sel')"), f"{eski} → {yeni} eşlenmedi")
    for s in ["kumanda", "ekran", "kamera", "ayarlar", "goz"]:  # ray: Helm sayfaları
        pg.click(f'.rd[data-s="{s}"]'); pg.wait_for_timeout(700)
        ok(js(pg, f"!document.querySelector('.sayfa[data-sayfa=\"{s}\"]').hidden && Helm.etkin==='{s}'"), f"{s} sayfası açılmadı")
        ok(js(pg, "[...document.querySelectorAll('.sayfa')].filter(x=>!x.hidden).length") == 1, "birden çok sayfa görünür")
    ok(not js(pg, "!!document.querySelector('.side')"), "eski Göz yan menüsü duruyor")
    ok([c[0] for c in cagri(pg, "helm.sayfa")] == ["kumanda", "ekran", "kamera", "ayarlar", "goz"], "helm.sayfa çağrıları")
    ok(js(pg, "document.querySelector('.sayfa[data-sayfa=\"ekran\"] .govde').children.length") > 0, "araç sayfası boş")
    pg.click('.rd[data-s="kumanda"]')
    js(pg, "sekme('pro',true)"); ok(js(pg, "Helm.etkin") == "goz", "alt sekme Göz sayfasını açmadı")


@madde("Sayaçlar: Tümü çipi, İşler, Sırada", gv="bugun")
def t_rozet(pg):
    ok(pg.inner_text("#n-inc").strip() == "20", "n-inc " + pg.inner_text("#n-inc"))
    ok(pg.inner_text("#n-is").strip() == "4", "n-is " + pg.inner_text("#n-is"))
    pg.evaluate("window.sahte.durdur()"); pg.fill("#linkk", "https://www.instagram.com/reel/ROZET0001/"); pg.press("#linkk", "Enter")
    bekle(pg, "document.querySelector('#n-sira').textContent.trim()!==''", ne="n-sira boş")


@madde("Başlık: durum satırı, telefon rozeti (iPhone + 'önce'), API anahtarı ≤3 gün uyarısı, veri tasarrufu")
def t_ust(pg):
    ok(pg.inner_text("#baslik") == "Dinliyor", "başlık " + pg.inner_text("#baslik"))
    ok("192.168.1.20" in pg.inner_text("#alt"), "IP yok: " + pg.inner_text("#alt"))
    t = pg.inner_text('.sayfa[data-sayfa="goz"] .rozet')
    ok("iPhone" in t and "önce" in t, "telefon rozeti: " + t)
    ok(pg.is_visible("#apih") and "2 gün" in pg.inner_text("#apih"), "API gün uyarısı yok")
    pg.click("#yaprak"); bekle(pg, "document.querySelector('#yaprak').classList.contains('on')", ne="yaprak açılmadı")
    ok(cagri(pg, "tasarruf") == [[True]], "tasarruf(true) çağrılmadı")
    bekle(pg, "document.querySelector('#yaprak2').textContent.includes('Tasarruf')", ne="Tasarruf etiketi yok")


@madde("API hatası senaryosu: üst şerit uyarısı + tam ekran durum + Ayarlar düğmesi", sen="apihata")
def t_apihata(pg):
    ok(pg.inner_text("#baslik") == "API hatası", "başlık " + pg.inner_text("#baslik"))
    ok(pg.is_visible("#apih"), "apih görünmüyor")
    ok("API anahtarı çalışmıyor" in pg.inner_text("#durumbos"), "boş durum yok")
    pg.click('#durumbos [data-git="ayarlar"]'); ok(js(pg, "Helm.etkin==='ayarlar' && !document.querySelector('.sayfa[data-sayfa=\"ayarlar\"]').hidden"), "Ayarlar'a gitmedi")


@madde("Göz kapalı/aç anahtarı + 'Göz kapalı' ekranı + Aç düğmesi")
def t_anahtar(pg):
    pg.click("#sw"); bekle(pg, "document.querySelector('#app').classList.contains('off')", ne="kapanmadı")
    ok(pg.inner_text("#baslik") == "Kapalı", "başlık " + pg.inner_text("#baslik"))
    ok("Göz kapalı" in pg.inner_text("#durumbos"), "kapalı ekranı yok")
    ok(cagri(pg, "anahtar")[0] == [False], "anahtar(false)")
    pg.click("#acb"); bekle(pg, "!document.querySelector('#app').classList.contains('off')", ne="açılmadı")
    ok(pg.inner_text("#baslik") == "Dinliyor", "açıldı başlık " + pg.inner_text("#baslik"))
    ok(pg.locator(".gc[data-id]").count() > 0, "kartlar geri gelmedi")


@madde("Link kutusu: geçersiz link uyarısı (ve API çağrılmaz)", gv="bugun")
def t_link_gecersiz(pg):
    pg.fill("#linkk", "merhaba dünya"); pg.press("#linkk", "Enter")
    bekle(pg, "!document.querySelector('#linkuy').hidden", ne="uyarı çıkmadı")
    ok("Geçerli link değil" in pg.inner_text("#linkuy"), "uyarı metni")
    ok(cagri(pg, "link_ekle") == [], "link_ekle çağrıldı")
    pg.fill("#linkk", "x"); ok(js(pg, "document.querySelector('#linkuy').hidden"), "yazınca uyarı kalkmadı")


@madde("Link kutusu: geçerli link sahte sıraya girer, kutu boşalır, tik geri bildirimi", gv="bugun")
def t_link_gecerli(pg):
    pg.evaluate("window.sahte.durdur()")
    u = "https://www.instagram.com/reel/YENIGECERLI1/"
    pg.fill("#linkk", u); pg.press("#linkk", "Enter")
    bekle(pg, "window.sahte.durum.sira.length+window.sahte.durum.calisan.length>=1", ne="sıraya girmedi")
    ok(cagri(pg, "link_ekle") == [[u]], "link_ekle argümanı")
    ok(pg.input_value("#linkk") == "", "kutu boşalmadı")
    bekle(pg, "document.querySelector('#ekle use').getAttribute('href')==='#check'", 1500, "tik görünmedi")
    bekle(pg, "document.querySelector('#ekle use').getAttribute('href')==='#link'", 3000, "tik geri dönmedi")
    ok(pg.locator("#proc .isi, #proc .bek").count() > 0 and "YENIGECERLI1" in pg.text_content("#proc"), "Sırada listesinde yok")


@madde("Link kutusu: aynı link ikinci kez → 'Zaten sırada' bildirimi", gv="bugun")
def t_link_tekrar_sirada(pg):
    pg.evaluate("window.sahte.durdur()")
    u = "https://www.instagram.com/reel/TEKRARSIRA11/"
    pg.fill("#linkk", u); pg.press("#linkk", "Enter"); bekle(pg, "window.sahte.durum.sira.length>=1")
    bekle(pg, "document.querySelector('#linkk').value===''")
    pg.fill("#linkk", u + "?utm=1"); pg.press("#linkk", "Enter")
    bekle(pg, "[...document.querySelectorAll('.tost')].some(t=>t.textContent.includes('Zaten sırada'))", ne="Zaten sırada bildirimi yok")
    ok(len(cagri(pg, "link_ekle")) == 1, "ikinci link API'ye gitti")
    ok(js(pg, "window.sahte.durum.sira.length")==1, "sıra iki oldu")


@madde("Link kutusu: incelenmiş link → 'Zaten incelendi' + Aç eylemi detay açar", gv="bugun")
def t_link_incelendi(pg):
    pg.fill("#linkk", "https://www.instagram.com/reel/DebBBH2C8NS/"); pg.press("#linkk", "Enter")
    bekle(pg, "[...document.querySelectorAll('.tost')].some(t=>t.textContent.includes('Zaten incelendi'))", ne="Zaten incelendi bildirimi yok")
    ok(cagri(pg, "link_ekle") == [], "API'ye gitti")
    pg.locator(".tost .btn", has_text="Aç").first.click()
    bekle(pg, "document.querySelector('#ort').classList.contains('ac')", ne="Aç detay açmadı")
    ok(js(pg, "document.querySelector('#det').dataset.id") == ILK, "yanlış kart")


@madde("Link kutusu: Ctrl+V (kutuda), sayfada Ctrl+V, sağ tık yapıştır, sürükle-bırak", gv="bugun")
def t_link_yolu(pg):
    pg.evaluate("window.sahte.durdur()")
    paste = """([hedef, t]) => { const dt = new DataTransfer(); dt.setData('text', t);
      const e = new ClipboardEvent('paste', {clipboardData: dt, bubbles: true, cancelable: true});
      (hedef === 'kutu' ? document.querySelector('#linkk') : document.body).dispatchEvent(e); }"""
    pg.focus("#linkk"); pg.evaluate(paste, ["kutu", "https://www.instagram.com/reel/PASTEKUTU01/"])
    bekle(pg, "window.sahte.durum.sira.length>=1", ne="kutuya yapıştırma")
    pg.evaluate(paste, ["sayfa", "https://www.instagram.com/reel/PASTESAYFA1/"])
    bekle(pg, "window.sahte.durum.sira.length>=2", ne="sayfaya yapıştırma")
    pg.click("#linkk", button="right")
    bekle(pg, "window.sahte.durum.sira.length>=3", ne="sağ tık yapıştır"); ok(len(cagri(pg, "pano")) == 1, "pano çağrılmadı")
    pg.evaluate("""() => { const dt = new DataTransfer(); dt.setData('text/uri-list', 'https://www.instagram.com/reel/SURUKLE0001/');
      document.dispatchEvent(new DragEvent('dragenter', {dataTransfer: dt, bubbles: true}));
      document.dispatchEvent(new DragEvent('drop', {dataTransfer: dt, bubbles: true, cancelable: true})); }""")
    bekle(pg, "window.sahte.durum.sira.length>=4", ne="sürükle-bırak")


@madde("Kart: tıkla → detay (başlık, bölümler, kapat), ←/→ gezinme, Esc, Enter/Boşluk ile açma")
def t_detay(pg):
    det_ac(pg)
    ok(pg.inner_text("#dbas") == js(pg, f"INC.find(r=>r.id==='{ILK}').baslik"), "başlık farklı")
    t = pg.inner_text("#det")
    t = pg.text_content("#det")
    for s in ["Ne anlatıyor", "Doğru mu", "Biçim", "İşimize yarar mı"]: ok(s in t, f"bölüm yok: {s}")
    ok(pg.locator("#det .serit2 img").count() == 10, "şerit kare sayısı")
    pg.click("#det .serit2 img:nth-child(3)"); ok(js(pg, "document.querySelector('#buyuk').src")==js(pg, "document.querySelector('#det .serit2 img:nth-child(3)').src"), "şerit büyük kareyi değiştirmedi")
    liste = js(pg, "LISTE.map(r=>r.id)"); i = liste.index(ILK)
    pg.keyboard.press("ArrowRight"); bekle(pg, f"document.querySelector('#det').dataset.id==={liste[i+1]!r}", ne="→ çalışmadı")
    pg.keyboard.press("ArrowLeft"); bekle(pg, f"document.querySelector('#det').dataset.id==={ILK!r}", ne="← çalışmadı")
    pg.keyboard.press("Escape"); bekle(pg, "!document.querySelector('#ort').classList.contains('ac')", ne="Esc kapatmadı")
    kart(pg).focus(); pg.keyboard.press("Enter"); bekle(pg, "document.querySelector('#ort').classList.contains('ac')", ne="Enter açmadı")
    pg.click("#det .kapat"); bekle(pg, "!document.querySelector('#ort').classList.contains('ac')", ne="X kapatmadı")
    kart(pg).focus(); pg.keyboard.press("Space"); bekle(pg, "document.querySelector('#ort').classList.contains('ac')", ne="Boşluk açmadı")
    pg.click('.sayfa[data-sayfa="goz"] .sbas b'); bekle(pg, "!document.querySelector('#ort').classList.contains('ac')", ne="boş yere tık kapatmadı")


@madde("Detay paneli: açılınca odak panelde, kart seçili, ızgara daralır; sekme değişince kapanır; Esc odağı karta döndürür")
def t_tab(pg):
    det_ac(pg)
    ok(js(pg, "document.querySelector('#det').contains(document.activeElement)"), "odak panelde değil")
    ok(js(pg, f"document.querySelector('.gc[data-id=\"{ILK}\"]').classList.contains('sec')"), "kart seçili görünmüyor")
    ok(js(pg, "document.querySelector('#v-inc').classList.contains('panelli')"), "ızgara panele yer açmadı")
    pg.keyboard.press("Tab"); ok(js(pg, "document.querySelector('#det').contains(document.activeElement)"), "Tab panelden ilk adımda çıktı")
    pg.keyboard.press("Escape")
    ok(js(pg, f"document.activeElement===document.querySelector('.gc[data-id=\"{ILK}\"]')"), "kapanınca odak karta dönmedi")
    ok(not js(pg, "document.querySelector('#v-inc').classList.contains('panelli')"), "ızgara eski genişliğe dönmedi")
    det_ac(pg); git(pg, "pro"); ok(not js(pg, "document.querySelector('#ort').classList.contains('ac')"), "sekme değişince panel açık kaldı")


@madde("Geri bildirim düğmeleri (kartta ve detayda): aç-kapa + API")
def t_geri(pg):
    b = kart(pg).locator('[data-geri="ilham"]')
    b.click(); bekle(pg, "true"); ok(b.get_attribute("aria-pressed") == "true", "açılmadı")
    ok(cagri(pg, "geri_bildirim")[-1] == [ILK, "ilham"], "API argümanı")
    kart(pg).locator('[data-geri="yarar"]').click(); ok(kart(pg).locator('[data-geri="yarar"]').get_attribute("aria-pressed") == "true", "yarar açılmadı")
    ok(kart(pg).locator('[data-geri="ilham"]').get_attribute("aria-pressed") == "false", "ilham kapanmadı")
    kart(pg).locator('[data-geri="yarar"]').click(); ok(kart(pg).locator('[data-geri="yarar"]').get_attribute("aria-pressed") == "false", "kapa çalışmadı")
    det_ac(pg); pg.click('#det [data-geri="yanlis"]'); ok(pg.get_attribute('#det [data-geri="yanlis"]', "aria-pressed") == "true", "detayda açılmadı")
    ok(kart(pg).locator('[data-geri="yanlis"]').get_attribute("aria-pressed") == "true", "kartla eşitlenmedi")


@madde("Arama (Ctrl+F odaklar, süzer, temizle düğmesi)")
def t_ara(pg):
    git(pg, "pro"); pg.keyboard.press("Control+f")
    ok(js(pg, "document.activeElement.id") == "ara", "Ctrl+F kutuyu odaklamadı")
    ok(js(pg, "document.querySelector('#v-inc').classList.contains('sel')"), "İncelemelere dönmedi")
    top = pg.locator(".gc[data-id]").count()
    pg.keyboard.type("auto-tune"); bekle(pg, f"document.querySelectorAll('.gc[data-id]').length<{top}", ne="süzülmedi")
    n = pg.locator(".gc[data-id]").count(); ok(n >= 1 and kart(pg).count() == 1, f"sonuç {n}")
    ok(pg.is_visible("#temiz"), "temizle düğmesi yok")
    pg.click("#temiz"); bekle(pg, f"document.querySelectorAll('.gc[data-id]').length==={top}", ne="temizlenmedi")
    ok(pg.input_value("#ara") == "", "kutu boş değil")
    pg.fill("#ara", "zzzyokböyle"); ok("Sonuç yok" in pg.inner_text("#kartlar"), "'Sonuç yok' yok")


@madde("Etiket filtresi (sayılı şerit): seç / kaldır, sayı eşleşir")
def t_etiket(pg):
    b = pg.locator("#etkler [data-etk]").first; ad = b.get_attribute("data-etk"); sayi = int(b.locator("em").inner_text())
    top = pg.locator(".gc[data-id]").count()
    b.click(); bekle(pg, f"document.querySelectorAll('.gc[data-id]').length==={sayi}", ne=f"{ad}: {sayi} kart beklendi, {pg.locator('.gc[data-id]').count()}")
    ok(pg.locator("#etkler .cip.on[data-etk]").count() == 1, "seçili çip yok")
    pg.locator("#etkler [data-etk].on").click(); bekle(pg, f"document.querySelectorAll('.gc[data-id]').length==={top}", ne="kaldırılmadı")


@madde("Etiket şeridi tekerlekle yatay kayar (dar pencerede)", w=820, h=560)
def t_serit(pg):
    ok(js(pg, "document.querySelector('#arac').scrollWidth>document.querySelector('#arac').clientWidth"), "şerit taşmıyor (test koşulu)")
    pg.mouse.move(400, 130); a = js(pg, "(()=>{const r=document.querySelector('#arac').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]})()")
    pg.mouse.move(*a); pg.mouse.wheel(0, 200); pg.wait_for_timeout(200)
    ok(js(pg, "document.querySelector('#arac').scrollLeft")>0, "tekerlek yatay kaydırmadı")


@madde("Gizle (detay) → Gizlenenler filtresi → Göster")
def t_gizle(pg):
    top = pg.locator(".gc[data-id]").count()
    det_ac(pg); pg.click("#gizle"); ok(cagri(pg, "gizle")[-1] == [ILK, True], "gizle API")
    pg.keyboard.press("Escape"); bekle(pg, f"document.querySelectorAll('.gc[data-id]').length==={top-1}", ne="kart gizlenmedi")
    bekle(pg, "!!document.querySelector('#gizb')", ne="Gizlenenler çipi yok")
    pg.click("#gizb"); bekle(pg, "document.querySelectorAll('.gc[data-id]').length===1", ne="Gizlenenler listesi")
    det_ac(pg); ok(pg.inner_text("#gizle") == "Göster", "düğme Göster değil"); pg.click("#gizle")
    pg.keyboard.press("Escape"); bekle(pg, "!document.querySelector('#gizb.sel')||document.querySelectorAll('.gc[data-id]').length===0", ne="geri gösterme")
    ok(cagri(pg, "gizle")[-1] == [ILK, False], "göster API")


@madde("Yeni filtresi (Yeni çipi, sayaç, kart noktası)")
def t_yeni(pg):
    yeni_isaret(pg, 0, yeni=True); yeni_isaret(pg, 1, yeni=True)
    bekle(pg, "!!document.querySelector('#yenib')", ne="Yeni çipi çıkmadı")
    ok(pg.is_visible("#n-yeni"), "yan sekme noktası")
    pg.click("#yenib"); bekle(pg, "document.querySelectorAll('.gc[data-id]').length===2", ne="Yeni filtresi 2 kart vermedi")
    ok(pg.locator(".gc .yn").count() == 2, "kart noktaları")
    det_ac(pg, js(pg, "LISTE[0].id")); pg.keyboard.press("Escape")
    ok(cagri(pg, "goruldu") != [], "goruldu çağrılmadı"); ok(pg.locator(".gc .yn").count() == 1, "açılan kartın noktası kalktı mı")


@madde("Düzen: Gün (Bugün/Dün/tarih başlıkları) / Proje (proje başlıkları) / İşe yarar (başlıksız, puan sırası)")
def t_duzen(pg):
    bas = pg.locator(".gunb").all_inner_texts(); ok(len(bas) >= 1, "gün başlığı yok")
    ok(all(__import__("re").match(r"^(Bugün|Dün|\d\d\.\d\d)\d+$", b.replace("\n", "").strip()) for b in bas), f"gün başlıkları: {bas}")
    pg.click('#dizsec [data-v="proje"]'); pg.wait_for_timeout(300)
    bas = pg.locator(".gunb").all_inner_texts(); ok(len(bas) >= 2, f"proje grubu {bas}")
    ok(any(p in " ".join(bas) for p in ["Shorts fabrikası", "Eskiler", "Göz", "MineDesk", "Flux"]), f"proje adı yok {bas}")
    pg.click('#dizsec [data-v="yarar"]'); pg.wait_for_timeout(300)
    ok(pg.locator(".gunb").count() == 0, "işe yarar düzeninde başlık var")
    p = js(pg, "LISTE.map(puan)"); ok(p == sorted(p, reverse=True), f"puan sırası bozuk {p}")
    ok(js(pg, "document.querySelector('#dizsec .on').dataset.v") == "yarar", "seçili düğme")
    pg.click('#dizsec [data-v="gun"]'); pg.wait_for_timeout(300); ok(pg.locator(".gunb").count() >= 1, "Gün geri gelmedi")


@madde("Ctrl+tık çoklu seçim + seçim çubuğu (Görüldü/Gizle/Sil onaylı) + Esc")
def t_secim(pg):
    k = pg.locator(".gc[data-id]")
    k.nth(0).click(modifiers=["Control"]); k.nth(1).click(modifiers=["Control"])
    ok(pg.is_visible("#secbar") and "2 seçili" in pg.inner_text("#secbar"), "çubuk: " + pg.inner_text("#secbar"))
    ok(pg.locator(".gc.secili").count() == 2, "seçili sayısı")
    ok(js(pg, "document.querySelector('#ort').classList.contains('ac')") is False, "detay açıldı")
    k.nth(2).click(); ok("3 seçili" in pg.inner_text("#secbar"), "seçim varken düz tık seçmedi")
    pg.keyboard.press("Escape"); ok(pg.is_hidden("#secbar") and pg.locator(".gc.secili").count() == 0, "Esc temizlemedi")
    k.nth(0).click(modifiers=["Control"]); pg.click('#secbar [data-sb="goruldu"]'); ok(cagri(pg, "goruldu") != [], "Görüldü API")
    k.nth(0).click(modifiers=["Control"]); top = k.count(); pg.click('#secbar [data-sb="gizle"]')
    bekle(pg, f"document.querySelectorAll('.gc[data-id]').length==={top-1}", ne="toplu gizleme")
    k.nth(0).click(modifiers=["Control"]); pg.click("#sbsil"); ok(cagri(pg, "inceleme_sil") == [], "Sil ilk tıkta çalıştı")
    pg.click("#sbsil"); bekle(pg, f"document.querySelectorAll('.gc[data-id]').length==={top-2}", ne="toplu silme"); ok(len(cagri(pg, "inceleme_sil")) == 1, "sil API")
    git(pg, "inc")
    k.nth(0).click(modifiers=["Control"]); k.nth(3).click(modifiers=["Shift"]); ok(pg.locator(".gc.secili").count() == 4, "Shift aralık seçimi")


@madde("Hata kartları: Yeniden dene → sıraya girer; Linki aç → disari; Kaldır", sen="hata")
def t_hata(pg):
    ok(pg.locator("#hk .hk").count() == 3, "3 hata kartı beklendi")
    ok("Erişilemez" in pg.inner_text("#hk"), "eylem cümlesi")
    pg.locator("#hk .hk").nth(0).locator("[data-url]").click()
    ok(cagri(pg, "disari")[-1][0].startswith("https://www.instagram.com/reel/Silinmis"), "disari argümanı")
    pg.locator("#hk [data-htek]").first.click()
    bekle(pg, "document.querySelectorAll('#hk .hk').length===2", ne="kart kalkmadı (yeniden dene)")
    bekle(pg, "window.sahte.durum.sira.length+window.sahte.durum.calisan.length>=1", ne="sıraya girmedi")
    pg.locator("#hk [data-hsil]").first.click(); bekle(pg, "document.querySelectorAll('#hk .hk').length===1", ne="Kaldır çalışmadı")
    ok(len(cagri(pg, "hata_sil")) == 1 and len(cagri(pg, "hata_tekrar")) == 1, "API sayıları")


@madde("Parti kutusu (Bugün): tıkla → İncelemeler'de parti filtresi (Parti çipi, süzülmüş kartlar), çip ile kaldır", sen="parti15", gv="bugun")
def t_parti(pg):
    pg.evaluate("window.sahte.durdur(); window.sahte.tik(30000)")
    bekle(pg, "!document.querySelector('#parti').hidden", 6000, "parti kutusu görünmedi")
    bekle(pg, "document.querySelectorAll('#pserit .fk[data-d=\"hazir\"]').length>=10", 6000, "parti ilerlemedi")
    top = pg.locator(".gc[data-id]").count()
    pg.click("#parti"); bekle(pg, "!!document.querySelector('#pfb')", ne="Parti çipi yok")
    n = pg.locator(".gc[data-id]").count(); ok(0 < n < top, f"süzme: {top} → {n}")
    pg.click("#pfb"); bekle(pg, f"document.querySelectorAll('.gc[data-id]').length==={top}", ne="filtre kalkmadı")
    ok(js(pg, "document.querySelector('#v-inc').classList.contains('sel')"), "parti İncelemeler'i açmadı")
    git(pg, "bugun"); ok("hazır" in pg.inner_text("#pbilgi"), "parti bilgisi: " + pg.inner_text("#pbilgi"))
    pg.click('#peylem [data-pe="kapat"]'); ok(pg.is_hidden("#parti"), "parti kapatılamadı")
    ok(pg.is_visible("#pbos"), "parti kapanınca son incelemeler görünmedi")


@madde("Parti: canlı iken Duraklat / Hepsini iptal (onaylı) ve bildirim tostu", sen="uc", gv="bugun")
def t_parti_eylem(pg):
    ok(pg.is_visible("#parti"), "parti yok")
    pg.click('#peylem [data-pe="duraklat"]'); bekle(pg, "document.querySelector('#baslik').textContent==='Duraklatıldı'", ne="duraklatılmadı")
    pg.click('#peylem [data-pe="devam"]'); bekle(pg, "document.querySelector('#baslik').textContent!=='Duraklatıldı'", ne="devam etmedi")
    pg.click("#hepiptal"); ok(js(pg, "window.sahte.durum.sira.length+window.sahte.durum.calisan.length") > 0, "ilk tık iptal etti")
    pg.click("#hepiptal"); bekle(pg, "window.sahte.durum.sira.length+window.sahte.durum.calisan.length===0", ne="hepsi iptal edilmedi")


@madde("Sırada (Bugün): işlenenler + adım şeridi, sayaç, iptal, öne al; Duraklat/Hepsini iptal başlıkta", sen="uc", gv="bugun")
def t_proc(pg):
    ok(pg.locator("#proc .isi").count() == 3, "3 işlenen beklendi")
    ok(pg.locator("#proc .isi .asama i").count() == 9, "adım şeridi")
    ok(pg.inner_text("#n-sira").strip() == "7", "Sırada sayacı: " + pg.inner_text("#n-sira"))
    ok(pg.locator('#sira-eylem [data-se="duraklat"]').count() == 1 and pg.locator("#sirahep").count() == 1, "Sırada başlığında Duraklat / Hepsini iptal yok")
    ok(pg.locator("#proc .bek").count() == 4, "bekleyen satırı")
    pg.locator("#proc [data-oneal]").first.click(); bekle(pg, "true"); ok(cagri(pg, "sira_eylem")[0][0] == "one_al", "one_al API")
    pg.locator("#proc .bek [data-iptal]").first.click(); bekle(pg, "document.querySelectorAll('#proc .bek').length===3", ne="sıradan iptal")
    pg.locator("#proc .isi [data-iptal]").first.click(); bekle(pg, "document.querySelectorAll('#proc .isi').length<=2", 3000, "işleyen iptal")
    ok(len(cagri(pg, "iptal")) == 2, "iptal API sayısı")


@madde("Dar pencerede (820) Bugün tek sütun: Sırada kartı görünür, link satırı eklenir", w=820, h=560, gv="bugun")
def t_proc_dar(pg):
    ok(pg.is_visible("#ekle") and pg.is_visible("#proc"), "Sırada kartı görünmüyor")
    ok(len(js(pg, "getComputedStyle(document.querySelector('#v-bugun .g-iki')).gridTemplateColumns").split(" ")) == 1, "tek sütun değil")
    pg.evaluate("window.sahte.durdur()"); pg.fill("#linkk", "https://www.instagram.com/reel/DARPANEL001/"); pg.press("#linkk", "Enter")
    bekle(pg, "document.querySelector('#proc').textContent.includes('DARPANEL001')", ne="satır eklenmedi")


@madde("Gönderilen (Bugün): bugünkü satırlar (satır → detay), durum çubuğu, Günlük aç/kapat/kopyala", gv="bugun")
def t_sira(pg):
    yeni_isaret(pg, 0, tarih=BUGUN, yeni=True)
    bekle(pg, "document.querySelectorAll('#akis .ak[data-id]').length>=1", ne="Gönderilen'de satır yok")
    ok("hazır" in pg.text_content("#gon-bar"), "durum çubuğu lejantı")
    pg.locator("#akis .ak[data-id]").first.click(); bekle(pg, "document.querySelector('#ort').classList.contains('ac')", ne="satır detay açmadı")
    pg.keyboard.press("Escape")
    pg.click("#logac"); ok(pg.is_visible("#logk") and pg.inner_text("#logac") == "Kapat", "günlük açılmadı")
    pg.click("#logkop"); bekle(pg, "document.querySelector('#logkop').classList.contains('tamam')", ne="kopyalandı yok")
    ok(len(cagri(pg, "panoya")) == 1, "panoya çağrılmadı"); pg.click("#logac"); ok(pg.is_hidden("#logk"), "günlük kapanmadı")


@madde("Kanallar (Profil): liste → kanal detayı (gönderiler, Görüldü) → gönderi detayı → geri")
def t_kanal(pg):
    git(pg, "kan"); n = pg.locator("#kanic .kr").count(); ok(n >= 3, f"{n} kanal")
    k = pg.locator("#kanic .kr").first; ad = k.get_attribute("data-k"); sayi = int(k.locator("em").inner_text())
    k.click(); bekle(pg, "!!document.querySelector('#kgeri')", ne="kanal detayı açılmadı")
    ok(pg.inner_text("#kanic h2") == ad, "kanal adı"); ok(pg.locator("#kanic .ok1").count() == sayi, "gönderi sayısı")
    pg.click("#kyeni"); ok(len(cagri(pg, "goruldu")) == 1, "Görüldü API")
    pg.locator("#kanic .ok1").first.click(); bekle(pg, "document.querySelector('#ort').classList.contains('ac')", ne="gönderi detayı")
    pg.keyboard.press("Escape")
    pg.click("#kgeri"); bekle(pg, f"document.querySelectorAll('#kanic .kr').length==={n}", ne="geri dönmedi")
    k.click(); git(pg, "kan"); ok(pg.locator("#kanic .kr").count() == n, "sekme('kan') listeye döndürmedi")


@madde("Profil: toplam, hafta çubukları, örüntüler, kanallar, konular (→ İncelemeler süzgeci), Gönderilenler→detay, Haftalık özet Aç/Kapat")
def t_profil(pg):
    git(pg, "pro"); bekle(pg, "document.querySelector('#p-top').textContent!=='0'", ne="toplam 0")
    ok(int(pg.inner_text("#p-top")) == 20, "toplam " + pg.inner_text("#p-top"))
    ok(pg.locator("#p-list .or").count() == 5 and pg.locator("#p-list .guc5 i.d").count() > 0, "örüntü noktaları")
    ok(pg.locator("#hafta-p > div").count() == 7, "hafta çubukları")
    ok(pg.locator("#kanic .kr").count() >= 1, "kanal satırları")
    ok(pg.is_visible("#ozet") and "Haftalık özet" in pg.inner_text("#ozet"), "özet")
    a = pg.locator("#ozet p, #ozet li").count(); pg.click("#ozac"); bekle(pg, f"document.querySelectorAll('#ozet p,#ozet li').length>{a}", ne="Aç genişletmedi")
    ok(pg.inner_text("#ozac") == "Kapat", "düğme metni"); pg.click("#ozac"); bekle(pg, f"document.querySelectorAll('#ozet p,#ozet li').length==={a}", ne="Kapat daraltmadı")
    pg.locator("#p-gl button").first.click(); bekle(pg, "document.querySelector('#ort').classList.contains('ac')", ne="Gönderilenler detay açmadı")
    pg.keyboard.press("Escape"); b = pg.locator("#konu [data-konu]").first; t = b.get_attribute("data-konu"); b.click()
    bekle(pg, "document.querySelector('#v-inc').classList.contains('sel')", ne="konu İncelemeler'i açmadı")
    ok(pg.locator(f'#etkler .cip.on[data-etk="{t}"]').count() == 1, "konu süzgeci seçilmedi")


@madde("İşler: ekle, işaretle, düzenle (Enter / Esc), sil (çift tık onay), isler.md aç")
def t_isler(pg):
    git(pg, "is"); bekle(pg, "document.querySelectorAll('#isliste .isr').length===6", ne="6 iş beklendi")
    ok(pg.locator("#isliste .isg h5").count() == 6, "proje grupları")
    pg.select_option("#isproje", "Flux"); pg.fill("#ismet", "Yeni deneme işi"); pg.press("#ismet", "Enter")
    bekle(pg, "document.querySelectorAll('#isliste .isr').length===7", ne="iş eklenmedi")
    ok(cagri(pg, "is_ekle")[0][:2] == ["Flux", "Yeni deneme işi"], "is_ekle argümanı"); ok(pg.input_value("#ismet") == "", "kutu boşalmadı")
    ok(pg.inner_text("#n-is") == "5", "rozet " + pg.inner_text("#n-is"))
    rid = pg.locator('#isliste .isr', has_text="Yeni deneme işi").get_attribute("data-id"); r = pg.locator(f'#isliste .isr[data-id="{rid}"]'); r.locator(".iskutu").click()
    ok("ok" in (r.get_attribute("class") or ""), "işaretlenmedi"); ok(cagri(pg, "is_isaretle")[-1][1] is True, "is_isaretle API")
    r.hover(); r.locator("[data-isd]").click(); g = r.locator("input"); ok(g.input_value() == "Yeni deneme işi", "düzenleme kutusu")
    g.fill("Düzenlenmiş iş"); g.press("Enter"); bekle(pg, "[...document.querySelectorAll('#isliste .m')].some(m=>m.textContent==='Düzenlenmiş iş')", ne="Enter kaydetmedi")
    ok(cagri(pg, "is_duzenle")[-1][1] == "Düzenlenmiş iş", "is_duzenle API")
    r.hover(); r.locator("[data-isd]").click(); g = r.locator("input"); g.fill("İptal edilecek"); g.press("Escape")
    bekle(pg, "[...document.querySelectorAll('#isliste .m')].some(m=>m.textContent==='Düzenlenmiş iş')", ne="Esc eski metni geri getirmedi")
    ok(len(cagri(pg, "is_duzenle")) == 1, "Esc kaydetti")
    r.hover(); r.locator("[data-iss]").click(); ok(cagri(pg, "is_sil") == [], "ilk tıkta silindi"); ok("Evet" in r.locator("[data-iss]").inner_text(), "onay yazısı")
    r.locator("[data-iss]").click(); bekle(pg, "document.querySelectorAll('#isliste .isr').length===6", ne="silinmedi"); ok(len(cagri(pg, "is_sil")) == 1, "is_sil API")
    pg.click('[data-ac="isler.md"]'); ok(cagri(pg, "ac")[-1] == ["isler.md"], "isler.md")


@madde("İşler: 'inceleme' bağlantısı ilgili incelemeyi açar")
def t_is_inceleme(pg):
    pg.evaluate("""() => { const o = window.sahte.durum.incelemeler[2]; window.sahte.durum.isler[0].inceleme = o.id; }""")
    git(pg, "is"); pg.locator("#isliste [data-inc]").first.click()
    bekle(pg, "document.querySelector('#ort').classList.contains('ac')", ne="inceleme açılmadı")


@madde("Ayarlar: dümen (modül etiketleri → sayfa), tema Sistem/Açık/Koyu (+API), Unut onayı, Aç düğmeleri, durum satırları")
def t_ayar(pg):
    pg.click('.rd[data-s="ayarlar"]')
    bekle(pg, "document.querySelectorAll('#ad-sahne .ad-m').length>=4", ne="dümen etiketleri yok")
    bekle(pg, "document.querySelector('#dk-don .tut[data-m=\"goz\"]').classList.contains('on')", ne="Göz kolu kırmızı değil")
    g = pg.inner_text('.ad-m[data-m="goz"]'); ok("yeni" in g or "dinliyor" in g, "Göz durumu: " + g)
    ok(js(pg, "document.documentElement.dataset.tema") == "", "sistem+koyu → koyu olmalı")
    pg.click('#temasec [data-t="acik"]'); ok(js(pg, "document.documentElement.dataset.tema") == "acik", "Açık")
    ok(cagri(pg, "helm.tema")[-1] == ["acik"], "tema API")
    bekle(pg, "document.querySelector('#a-tel').textContent.includes('iPhone')", ne="Ayarlar'da Göz durumu yoklanmadı")
    pg.click('#temasec [data-t="koyu"]'); ok(js(pg, "document.documentElement.dataset.tema") == "", "Koyu")
    pg.click('#temasec [data-t="sistem"]'); ok(js(pg, "document.documentElement.dataset.tema") == "", "Sistem(koyu)")
    ok(pg.get_attribute('#temasec [data-t="sistem"]', "class").find("on") >= 0, "Sistem seçili değil")
    ok("iPhone" in pg.inner_text("#a-tel") and "192.168.1.23" in pg.inner_text("#a-tel2"), "eşleşme satırı")
    ok("bağlı" in pg.inner_text("#a-chr"), "Chrome satırı"); ok("gün kaldı" in pg.inner_text("#a-api"), "API satırı"); ok("$" in pg.inner_text("#a-mal"), "ay maliyeti")
    pg.click("#unut"); ok(cagri(pg, "eslesmeyi_unut") == [], "ilk tıkta unuttu"); ok("Evet" in pg.inner_text("#unut"), "onay yazısı yok")
    pg.click("#unut"); bekle(pg, "document.querySelector('#a-tel').textContent==='Eşleşme yok'", ne="unutulmadı"); ok(pg.is_hidden("#unut"), "Unut gizlenmedi")
    pg.click('[data-ac="profil.md"]'); ok(cagri(pg, "ac")[-1] == ["profil.md"], "profil.md"); pg.click("#klasor"); ok(len(cagri(pg, "klasoru_ac")) == 1, "klasör")
    pg.click('.ad-m[data-m="kumanda"]'); bekle(pg, "Helm.etkin==='kumanda'", ne="dümen etiketi PC sayfasına gitmedi")


@madde("Tema: açık sistem renk şemasında Sistem=açık", tema="light")
def t_tema_acik(pg):
    ok(js(pg, "document.documentElement.dataset.tema") == "acik", "sistem+açık → açık olmalı")


@madde("Kapanış diyaloğu Helm.kapanisSor(3): Bitince / Şimdi / Vazgeç / Esc")
def t_kapanis(pg):
    pg.evaluate("Helm.kapanisSor(3)"); ok("3 gönderi işleniyor" in pg.inner_text(".kapanis"), "metin")
    ok(js(pg, "document.activeElement.dataset.m") == "bitince", "odak 'Bitince kapat'ta değil")
    pg.evaluate("Helm.kapanisSor(5)"); ok(pg.locator(".kapanis").count() == 1, "ikinci diyalog açıldı")
    pg.click('.kapanis [data-m="bitince"]'); ok(cagri(pg, "helm.kapat")[-1] == ["bitince"], "bitince"); ok(pg.locator(".kapanis").count() == 0, "kapanmadı")
    bekle(pg, "[...document.querySelectorAll('.tost')].some(t=>t.textContent.includes('Sıra bitince kapanacak'))", ne="tost")
    pg.evaluate("Helm.kapanisSor(3)"); pg.click('.kapanis [data-m="simdi"]'); ok(cagri(pg, "helm.kapat")[-1] == ["simdi"], "simdi")
    pg.evaluate("Helm.kapanisSor(3)"); pg.click('.kapanis [data-m="vazgec"]'); ok(cagri(pg, "helm.kapat")[-1] == ["vazgec"], "vazgec")
    pg.evaluate("Helm.kapanisSor(3)"); pg.keyboard.press("Escape"); ok(pg.locator(".kapanis").count() == 0, "Esc kapatmadı"); ok(len(cagri(pg, "helm.kapat")) == 4, "kapat sayısı")


@madde("Detay: Soru sor (cevap eklenir, kutu boşalır, boş soru gitmez)")
def t_soru(pg):
    det_ac(pg); pg.click("#sorf button"); ok(cagri(pg, "soru") == [], "boş soru gitti")
    pg.fill("#sori", "Bu nasıl yapılmış?"); pg.press("#sori", "Enter")
    bekle(pg, "document.querySelectorAll('#sorl .sc').length===1", 3000, "cevap gelmedi")
    ok("Sahte cevap" in pg.inner_text("#sorl"), "cevap metni"); ok(pg.input_value("#sori") == "", "kutu boşalmadı")
    ok(cagri(pg, "soru")[0] == [ILK, "Bu nasıl yapılmış?"], "soru API")


@madde("Detay: hafif inceleme rozeti + Tam incele (arka uca gider, 'Sırada')")
def t_tam(pg):
    yeni_isaret(pg, 0, hafif=True, yeni=True)
    bekle(pg, f"!!document.querySelector('.gc[data-id=\"{ILK}\"] [title^=\"Hafif\"]')", ne="hafif rozeti kartta yok")
    det_ac(pg); pg.click("#tam"); bekle(pg, "document.querySelector('#tam').textContent==='Sırada'", ne="Sırada yazmadı")
    ok(cagri(pg, "tam_incele") == [[ILK]], "tam_incele API")


@madde("Detay: İşe dönüştür (proje seç → metin düzenle → Ekle; Vazgeç)")
def t_ise(pg):
    det_ac(pg); pg.click("#iseac"); ok(pg.locator("#ise [data-proje]").count() == 8, "8 proje")
    pg.click('#ise [data-proje="Göz"]'); t = pg.input_value("#ismetin"); ok(len(t) > 20, "metin dolu değil")
    pg.click("#isvaz"); ok(pg.locator("#iseac").count() == 1, "Vazgeç başa dönmedi")
    pg.click("#iseac"); pg.click('#ise [data-proje="Göz"]'); pg.fill("#ismetin", "Denenen iş metni"); pg.click("#isekle")
    bekle(pg, "document.querySelector('#ise .tamam')", ne="Eklendi yok"); ok("Eklendi · Göz" in pg.inner_text("#ise"), "metin")
    ok(cagri(pg, "is_ekle")[0] == ["Göz", "Denenen iş metni", ILK], "is_ekle argümanı")
    bekle(pg, "document.querySelector('#n-is').textContent==='5'", ne="İşler rozeti artmadı")


@madde("Detay: [m:ss] zaman düğmesi disari çağırır; zamanli() YouTube için ?t= üretir")
def t_zaman(pg):
    det_ac(pg); z = pg.locator("#det .zmn"); ok(z.count() >= 3, f"{z.count()} zaman düğmesi")
    z.first.click(); c = cagri(pg, "disari"); ok(len(c) == 1 and c[0][0].startswith("https://www.instagram.com/reel/DebBBH2C8NS"), f"disari {c}")
    ok("t=67s" in js(pg, "zamanli('https://www.youtube.com/watch?v=abc',67)"), "YouTube zaman")
    ok("t=3661s" in js(pg, "zamanli('https://youtu.be/abc',3661)"), "youtu.be zaman")


@madde("Detay: Kaynaklar alan adı listesi, metin linki → disari, Devamı/Daha az")
def t_kaynak(pg):
    det_ac(pg); a = pg.locator("#det .kay a"); ok(a.count() >= 2, "kaynak linkleri")
    ok(all("." in t and "/" not in t.replace("/", "", 1) for t in a.all_inner_texts()), "alan adı biçimi " + str(a.all_inner_texts()))
    a.first.click(); ok(cagri(pg, "disari")[-1][0].startswith("https://"), "disari")
    d = pg.locator("#det [data-devam]").first; ok(d.inner_text() == "Devamı", "Devamı yok")
    p = d.locator("xpath=preceding-sibling::p[1]"); ok("kat" in p.get_attribute("class"), "kısaltılmamış")
    d.click(); ok(d.inner_text() == "Daha az" and "kat" not in (p.get_attribute("class") or ""), "açılmadı")
    d.click(); ok(d.inner_text() == "Devamı", "tekrar kısalmadı")


@madde("Detay eylemleri: Yeniden incele, Notu/Linki kopyala, not.md, Aç, Sil (satır içi onay)")
def t_eylemler(pg):
    det_ac(pg); pg.click("#yeni"); bekle(pg, "document.querySelector('#yeni').textContent==='Sırada'", ne="yeniden incele"); ok(cagri(pg, "yeniden_incele") == [[ILK]], "API")
    pg.click("#notk"); ok(cagri(pg, "panoya")[-1][0].startswith("**Senin notun:**") or "Başlık" in cagri(pg, "panoya")[-1][0], "not panoya")
    pg.click("#kaynak"); ok(cagri(pg, "panoya")[-1][0].startswith("https://www.instagram.com/reel/DebBBH2C8NS"), "link panoya")
    pg.click('#det [data-ac$="not.md"]'); ok(cagri(pg, "ac")[-1][0] == f"ilham/{ILK}/not.md", "not.md")
    pg.click("#det .alt [data-url]"); ok(len(cagri(pg, "disari")) == 1, "Aç")
    top = pg.locator(".gc[data-id]").count()
    pg.click("#sil"); ok(cagri(pg, "inceleme_sil") == [], "ilk tıkta silindi"); pg.click("#sil")
    bekle(pg, f"document.querySelectorAll('.gc[data-id]').length==={top-1}", ne="silinmedi"); ok(pg.is_hidden("#ort .det") or not js(pg, "document.querySelector('#ort').classList.contains('ac')"), "detay kapanmadı")


@madde("Yeni gelen kart: işlem bitince listeye düşer, Yeni noktası + sayaç, banyo animasyonu", sen="bir")
def t_yenikart(pg):
    pg.evaluate("window.__b=0; new MutationObserver(m=>m.forEach(x=>{if(x.target.classList&&x.target.classList.contains('banyo'))window.__b++})).observe(document.body,{subtree:true,childList:true,attributes:true,attributeFilter:['class']})")
    pg.evaluate("window.sahte.durdur()"); n = pg.locator(".gc[data-id]").count()
    pg.evaluate("window.sahte.tik(12000)")
    bekle(pg, f"document.querySelectorAll('.gc[data-id]').length==={n+1}", 4000, "yeni kart düşmedi")
    ok(pg.locator(".gc .yn").count() >= 1, "Yeni noktası yok")
    ok(js(pg, "window.__b") >= 1 or js(pg, "document.querySelectorAll('.gc.banyo').length") >= 1, "banyo animasyon sınıfı hiç eklenmedi")


@madde("Kalıcı kısayollar: Ctrl+F detay açıkken kapatıp aramaya gider")
def t_ctrlf_detay(pg):
    det_ac(pg); pg.keyboard.press("Control+f")
    ok(not js(pg, "document.querySelector('#ort').classList.contains('ac')"), "detay kapanmadı"); ok(js(pg, "document.activeElement.id") == "ara", "odak")


@madde("Uzun veri senaryosu: yatay taşma yok, kartlar ve detay açılır", sen="uzun")
def t_uzun(pg):
    ok(js(pg, "document.documentElement.scrollWidth<=innerWidth+1"), "sayfa yatay taşıyor")
    pg.locator(".gc[data-id]").first.click(); pg.wait_for_timeout(300)
    ok(js(pg, "(()=>{const d=document.querySelector('#det');return d.scrollWidth<=d.clientWidth+1})()"), "detay yatay taşıyor")


@madde("Boş senaryo: 'Henüz inceleme yok' boş ekranı, Sıra boş, Kanal yok", sen="bos")
def t_bos(pg):
    ok("Henüz inceleme yok" in pg.inner_text("#kartlar"), "boş ekran yok")
    git(pg, "bugun"); ok("Sıra boş" in pg.inner_text("#proc") and "Henüz yok" in pg.inner_text("#akis"), "Bugün boş durumları")
    git(pg, "kan"); ok("Kanal yok" in pg.inner_text("#kanic"), "Kanal yok")


@madde("Sıfır kare senaryosu: kart/detay/kanal açılır", sen="sifirkare")
def t_sifir(pg):
    pg.locator(".gc[data-id]").first.click(); bekle(pg, "document.querySelector('#ort').classList.contains('ac')"); pg.keyboard.press("Escape")
    git(pg, "kan"); ok(pg.locator("#kanic .kr").count() > 0, "kanallar")


@madde("Kapalı senaryo: kapalı ekranı (Bugün ve İncelemeler), kartlar gizli, Profil açık", sen="kapali")
def t_kapali(pg):
    ok("Göz kapalı" in pg.inner_text("#durumbos") and pg.locator(".gc[data-id]").count() == 0, "kapalı ekran")
    git(pg, "bugun"); ok(pg.is_visible("#durumbos") and pg.is_hidden("#v-bugun"), "Bugün'de kapalı ekranı yok")
    git(pg, "pro"); ok(pg.is_hidden("#durumbos") and pg.is_visible("#v-pro"), "Profil kapalıyken görünmüyor")


@madde("prefers-reduced-motion: link ekle + detay + film şeridi hatasız", az=True, sen="uc", gv="bugun")
def t_azhareket(pg):
    pg.fill("#linkk", "https://www.instagram.com/reel/AZHAREKET01/"); pg.press("#linkk", "Enter"); pg.wait_for_timeout(400)
    git(pg, "inc"); det_ac(pg, js(pg, "LISTE[0].id")); pg.keyboard.press("Escape"); pg.evaluate("window.sahte.tik(10000)"); pg.wait_for_timeout(1500)
    ok(js(pg, "document.querySelector('.ucan')") is None, "reduced-motion'da uçan öğe var")


# ---------------------------------------------------------------- duman turu
def duman():
    s = []
    for w, h in [(820, 560), (1440, 900)]:
        for tema in ["dark", "light"]:
            for sen in ["x", "uc", "hata", "kapali", "apihata", "uzun", "bos", "sifirkare", "elli", "parti15"]:
                ad = f"{w}x{h} {tema} {sen}"
                try:
                    pg = ac(sen, w, h, tema); pg._ad = "duman " + ad
                    beklenen = "acik" if tema == "light" else ""
                    tabs = []
                    for v in ["bugun", "inc", "kan", "pro", "is", "ayarlar", "kumanda", "ekran", "kamera", "goz", "inc"]:
                        (git(pg, v) if v not in ('ayarlar', 'kumanda', 'ekran', 'kamera', 'goz') else pg.click(f'.rd[data-s="{v}"]')); pg.wait_for_timeout(120)
                        tasma = pg.evaluate("document.documentElement.scrollWidth-innerWidth")
                        if tasma > 1: tabs.append(f"{v}:yatay+{tasma}")
                    if pg.locator(".gc[data-id]").count():
                        pg.locator(".gc[data-id]").first.click(); pg.wait_for_timeout(250)
                        t = pg.evaluate("(()=>{const d=document.querySelector('#det');return d.scrollWidth-d.clientWidth})()")
                        if t > 1: tabs.append(f"detay:yatay+{t}")
                        pg.keyboard.press("Escape")
                    dt = pg.evaluate("document.documentElement.dataset.tema")
                    if dt != beklenen: tabs.append(f"tema={dt!r}")
                    s.append((ad, "GEÇTİ" if not tabs else "KALDI", ", ".join(tabs)))
                    pg._ctx.close()
                except Exception as e:
                    s.append((ad, "KALDI", str(e).splitlines()[0][:150]))
    return s


def main():
    global B
    kilit_bekle()
    with sync_playwright() as p:
        B = p.chromium.launch(channel="chrome", args=["--allow-file-access-from-files"])
        try:
            for ad, f, kw in TESTLER:
                pg = None; t0 = time.time()
                try:
                    pg = ac(kw.get("sen", "x"), kw.get("w", 1440), kw.get("h", 900), kw.get("tema", "dark"), kw.get("az", False), gv=kw.get("gv", "inc")); pg._ad = ad
                    f(pg); SONUC.append((ad, "GEÇTİ", "", time.time() - t0))
                except Exception as e:
                    m = (str(e).strip().splitlines() or [repr(e)])[0][:260]
                    if not isinstance(e, AssertionError): m = type(e).__name__ + ": " + m
                    SONUC.append((ad, "KALDI", m, time.time() - t0))
                finally:
                    try: pg and pg._ctx.close()
                    except Exception: pass
            dm = duman()
        finally:
            B.close()
    gecen = sum(1 for r in SONUC if r[1] == "GEÇTİ"); dg = sum(1 for r in dm if r[1] == "GEÇTİ")
    L = [f"Göz arayüz testi {time.strftime('%Y-%m-%d %H:%M')} (Playwright, sahte API)", f"Özellik maddeleri: {gecen} GEÇTİ / {len(SONUC)-gecen} KALDI (toplam {len(SONUC)})",
         f"Duman turu: {dg} GEÇTİ / {len(dm)-dg} KALDI (toplam {len(dm)})", "", "== Maddeler =="]
    L += [f"[{r[1]}] {r[0]}" + (f"\n        sebep: {r[2]}" if r[2] else "") for r in SONUC]
    L += ["", "== Duman turu (820x560 / 1440x900, koyu / açık; Göz görünümleri + sayfalar + detay, yatay taşma, tema) =="]
    L += [f"[{r[1]}] {r[0]}" + (f"  -> {r[2]}" if r[2] else "") for r in dm]
    L += ["", f"== Sayfa hataları (pageerror / console error): {len(SAYFA_HATA)} =="]
    L += [f"  [{a}] {b}: {c[:300]}" for a, b, c in SAYFA_HATA] or ["  yok"]
    L += ["", f"Kaynak yüklenemedi (kare/resim 404, hata sayılmadı): {len(KAYNAK_YOK)}"]
    CIKTI.write_text("\n".join(L) + "\n", encoding="utf-8")
    print("\n".join(L[:3])); print("çıktı:", CIKTI)
    for r in SONUC:
        if r[1] == "KALDI": print("KALDI:", r[0], "|", r[2])
    for r in dm:
        if r[1] == "KALDI": print("DUMAN KALDI:", r[0], "|", r[2])


if __name__ == "__main__":
    main()
