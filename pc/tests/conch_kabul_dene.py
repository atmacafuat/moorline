"""Conch KABUL denemesi (docs/PAKET-PLANI.md bölüm A) — koddan bağımsız, plan maddelerine göre. EKRANSIZ.

  py -3.11 pc/tests/conch_kabul_dene.py <cikti_klasoru>

Üç katman, hiçbirinde pencere açılmaz, ana sese/başka uygulamaya dokunulmaz, Bluetooth gerekmez:
  S  Kaynak (salt okunur): Mini.cs pencere bayrakları + süre, Program.cs bildirim, Bt.cs "X" davranışı.
  P  Sayfa: arayuz.html headless Chromium'da, sahte pywebview köprüsü (çağrılar kaydedilir), koyu + açık tema.
  Y  Python arka uç: helm/ses.py gerçek, ses.exe yerine sahte alt süreç (stdin'e gelen komutlar günlüğe yazılır);
     sayfanın yaptığı çağrılar (P) aynen Y'ye oynatılır → ses.exe'ye giden JSON komutu doğrulanır.
  E  Gerçek ses.exe (varsa): boştayken görünür pencere yok; mini_png çizimi (SES_KISAYOL=0, yol açılmaz).
Öğe adları sabit id'ye bağlı değil: rol/aria-label/title/metin ile bulunur. Varsayımlar rapora ve kontrol adlarına bakın.
"""
import ctypes, functools, http.server, json, os, re, subprocess, sys, tempfile, textwrap, threading, time
from ctypes import wintypes
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from dil_yardim import DIL, T, dil_url  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
PC = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="conch-kabul-"))
OUT = OUT / DIL if len(sys.argv) > 1 else OUT
OUT.mkdir(parents=True, exist_ok=True)
TMP = Path(tempfile.mkdtemp(prefix="conch-kabul-tmp-"))
os.environ["MOORLINE_VERI"] = str(TMP / "veri")
SONUC = []


def bak(ad, kosul, ek=""):
    SONUC.append(bool(kosul))
    print(("GEÇTİ " if kosul else "KALDI ") + ad + (f"  {ek}" if ek else ""), flush=True)


def oku(yol):
    try:
        return (PC / yol).read_text(encoding="utf-8")
    except OSError:
        return ""


# ============================================================ S: kaynak
mini, prog, btcs = oku("ses/Mini.cs"), oku("ses/Program.cs"), oku("ses/Bt.cs")
ex = re.search(r"ExStyle\s*\|=([^;]*);", mini)
exs = (ex.group(1) if ex else "") + " " + mini
low = lambda s: s.lower()
bak("S3 mini: odak almaz (WS_EX_NOACTIVATE + ShowWithoutActivation)",
    ("0x08000000" in exs or "WS_EX_NOACTIVATE" in mini) and re.search(r"ShowWithoutActivation\s*(=>\s*true|\{\s*get\s*\{\s*return\s+true)", mini) is not None)
bak("S3 mini: tıklamayı geçirir (WS_EX_TRANSPARENT + HTTRANSPARENT)",
    ("0x20" in (ex.group(1) if ex else "") or "WS_EX_TRANSPARENT" in mini) and ("HTTRANSPARENT" in mini or "0x84" in mini))
bak("S3 mini: görev çubuğu/Alt+Tab'da yok (TOOLWINDOW, ShowInTaskbar=false)",
    ("0x80" in (ex.group(1) if ex else "") or "WS_EX_TOOLWINDOW" in mini) and re.search(r"ShowInTaskbar\s*=\s*false", mini) is not None)
iv = re.findall(r"Interval\s*=\s*(\d+)", mini)
bak("S3 mini: süre 2-3 sn ve sonunda gizlenir", any(2000 <= int(v) <= 3000 for v in iv) and re.search(r"Tick[^;]*Hide\(\)|Hide\(\)", mini) is not None, iv)
bak("S5 bildirim metinleri 'bağlandı' + 'koptu' ve sessiz ses", "bağlandı" in prog and "koptu" in prog and "silent" in prog)
kes = re.search(r"void Kes\([^)]*\)\s*\{(.*?)\n    \}", btcs, re.S)
bak("S7 X: Bt.Kes seçimi + hatırlanan hedefi siler, zamanlayıcıyı durdurur",
    bool(kes) and 'Secili = ""' in kes.group(1) and 'hatirla = ""' in kes.group(1) and "yeniden" in kes.group(1))

# ============================================================ P: sayfa (sahte köprü)
CALLS = []
AYAR = {"yol": "bt", "bt_id": "bt-1", "oto": True, "seviye": .8, "sessiz": False, "denge": 0.0, "tampon": 40, "kisayol": True, "medya_tus": True}
ST = {"bagli": True, "caliyor": True, "destek": True, "cakisma": False}
CIHAZ = [{"id": "bt-1", "ad": "iPhone Test"}, {"id": "bt-2", "ad": "iPad Test"}]


def durum():
    a = dict(AYAR)
    ks = {"acik": True, "mod": "ctrl+alt", "sessiz": not ST["cakisma"], "artir": True, "azalt": True,
          "oneri": "ctrl+shift" if ST["cakisma"] else "", "medya": a["medya_tus"]}
    b = {"asama": "bagli" if ST["bagli"] else "kapali", "oto": a["oto"], "id": a["bt_id"] if ST["bagli"] else "",
         "ad": CIHAZ[0]["ad"] if ST["bagli"] else "", "hata": "", "ses_oturum": 1, "cihazlar": CIHAZ}
    md = {"destek": ST["destek"], "tus": a["medya_tus"], "baslik": "Gece Yolu" if ST["destek"] else "", "sanatci": "Kedi Orkestrası" if ST["destek"] else "",
          "caliyor": ST["caliyor"] and ST["destek"], "kaynak": "iPhone Test", "kaynaklar": [], "kapak_no": 0}
    return {"surec": True, "eksik": False, "hata": "", "ayar": a,
            "s": {"tur": "durum", "yol": a["yol"], "kisayol": ks, "bt": b, "medya": md, "yayin": {"acik": False, "link": "", "paket": 0}}}


def kopru(ad, metod, args):
    if ad == "helm":
        return {"sayfalar": ["goz", "ses", "ayarlar"], "tema": "", "ad": "Moorline", "sayfa": "ses"} if metod == "sayfalar" else None
    CALLS.append((ad, metod, json.loads(json.dumps(args))))
    if ad != "ses":
        return None
    if metod == "ayar" and args and isinstance(args[0], dict):
        AYAR.update(args[0])
    elif metod == "yol":
        AYAR["yol"] = args[0]
    elif metod == "bt_baglan":
        AYAR.update(bt_id=args[0], yol="bt"); ST["bagli"] = True
    elif metod == "bt_kes":
        AYAR["bt_id"] = ""; ST["bagli"] = False
    return durum()


class Sessiz(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a):
        pass


PORT = 8827
srv = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), functools.partial(Sessiz, directory=str(PC)))
threading.Thread(target=srv.serve_forever, daemon=True).start()
KOPRU_JS = """
window.pywebview = { api: new Proxy({}, { get: (_, ad) => typeof ad !== 'string' || ad === 'then' ? undefined :
  new Proxy({}, { get: (_, m) => typeof m !== 'string' || m === 'then' ? undefined : (...a) => window.__kopru(ad, m, a) }) }) };
"""
# arayüzdeki görünür etkileşimli öğeleri işaretler (data-tk) ve etiketlerini döner
ISARETLE = """() => {
  const k = document.querySelector('.sayfa[data-sayfa="ses"]'); if (!k) return [];
  const gor = e => e.getClientRects().length > 0 && getComputedStyle(e).visibility !== 'hidden';
  let n = 0;
  return [...k.querySelectorAll('button,[role=button],[role=switch],input[type=range],kbd,a,.hapd')].filter(gor).map(e => {
    e.setAttribute('data-tk', ++n);
    const s = e.querySelector('svg');
    return { tk: n, tag: e.tagName.toLowerCase(), rol: e.getAttribute('role') || '', aria: e.getAttribute('aria-label') || '', title: e.getAttribute('title') || '',
             metin: (e.textContent || '').trim(), svg: s ? s.innerHTML : '', dis: !!e.disabled || e.getAttribute('aria-disabled') === 'true',
             on: e.getAttribute('aria-checked') ?? e.getAttribute('aria-pressed'), tur: e.type || '' };
  });
}"""
KONTRAST = """(sel) => {
  const lum = c => { const m = c.match(/[\\d.]+/g).map(Number); const f = v => { v /= 255; return v <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; };
    return .2126 * f(m[0]) + .7152 * f(m[1]) + .0722 * f(m[2]); };
  const el = [...document.querySelectorAll('.sayfa[data-sayfa="ses"] *')].find(e => e.children.length === 0 && /Gece Yolu/.test(e.textContent));
  if (!el) return null;
  let b = el; let bg = null;
  while (b) { const c = getComputedStyle(b).backgroundColor; const m = c.match(/[\\d.]+/g); if (m && (m.length < 4 || +m[3] > .6)) { bg = c; break; } b = b.parentElement; }
  bg = bg || getComputedStyle(document.body).backgroundColor;
  const l1 = lum(getComputedStyle(el).color), l2 = lum(bg);
  return { oran: (Math.max(l1, l2) + .05) / (Math.min(l1, l2) + .05), bg: l2 };
}"""
ETIKET = lambda c: f"{c['aria']} {c['title']} {c['metin']}"
KATEGORI = {
    "oynat/durdur": (r"oynat|duraklat|durdur|çal\b|play|pause", r"oynat|play|pause|durdur|duraklat|toggle"),
    "geç": (r"sonraki|sonrak|ileri|\bge[cç]\b|next|skip", r"gec|geç|next|sonraki|skip|ileri"),
    "geri": (r"önceki|onceki|\bgeri\b|prev|back", r"geri|prev|onceki|önceki|back"),
}
YASAK = re.compile(r"(^|[_\W])(ana|master|endpoint|sistem|system|windows|global)([_\W]|$)", re.I)
GECERLI = {}   # kategori → (metod, args) : Y katmanında oynatılır
from playwright.sync_api import sync_playwright  # noqa: E402

try:
    with sync_playwright() as pw:
        tar = pw.chromium.launch(headless=True)
        for tema in ("dark", "light"):
            t = "koyu" if tema == "dark" else "acik"
            AYAR.update(yol="bt", bt_id="bt-1", oto=True, seviye=.8, sessiz=False, denge=0.0, medya_tus=True)
            ST.update(bagli=True, caliyor=True, destek=True, cakisma=False)
            CALLS.clear()
            ctx = tar.new_context(viewport={"width": 1280, "height": 800}, device_scale_factor=1.25, color_scheme=tema)
            ctx.expose_function("__kopru", kopru)
            ctx.add_init_script(KOPRU_JS)
            p = ctx.new_page()
            hatalar, diger = [], []
            p.on("pageerror", lambda e: (hatalar if re.search(r"ses\.|kabuk\.", e.stack or "") else diger).append(str(e)))
            p.on("console", lambda m: m.type == "error" and (hatalar if re.search(r"ses\.|kabuk\.", m.location.get("url", "")) else diger).append(m.text))
            p.goto(dil_url(f"http://127.0.0.1:{PORT}/arayuz.html"))
            p.evaluate("dispatchEvent(new Event('pywebviewready'))")
            p.wait_for_selector('.sayfa[data-sayfa="ses"]', timeout=15000)
            p.evaluate("document.fonts.ready")
            p.wait_for_timeout(1800)
            sayfa = '.sayfa[data-sayfa="ses"]'
            metin = lambda: p.inner_text(sayfa)
            ctl = lambda: p.evaluate(ISARETLE)
            shot = lambda ad: p.screenshot(path=str(OUT / f"conch-kabul-{ad}-{t}.png"))
            shot("bagli-caliyor")

            # --- A1: şimdi çalan
            bak(f"A1 şimdi çalan başlık + sanatçı görünür ({t})", "Gece Yolu" in metin() and "Kedi" in metin())
            kt = p.evaluate(KONTRAST, None)
            bak(f"{t} tema: başlık okunur kontrast ≥3", bool(kt) and kt["oran"] >= 3, kt)
            bak(f"{t} tema: zemin {'koyu' if t == 'koyu' else 'açık'}" if kt else f"{t} tema: zemin", bool(kt) and ((kt["bg"] < .35) if t == "koyu" else (kt["bg"] > .55)), kt)
            # --- A1: oynat/durdur/geç/geri → köprü
            kon = ctl()
            for kat, (ara, cagri) in KATEGORI.items():
                aday = [c for c in kon if c["tag"] in ("button", "") and c["rol"] != "switch" and c["tur"] != "range" and re.search(ara, ETIKET(c), re.I)]
                if not aday:
                    bak(f"A1 komut düğmesi var: {kat} ({t})", False, "etiketi (aria-label/title/metin) eşleşen düğme yok")
                    continue
                n = len(CALLS)
                p.click(f'[data-tk="{aday[0]["tk"]}"]'); p.wait_for_timeout(500)
                yeni = [c for c in CALLS[n:] if c[0] == "ses" and re.search(cagri, c[1] + " " + json.dumps(c[2], ensure_ascii=False), re.I)]
                bak(f"A1 '{kat}' düğmesi ses köprüsüne doğru komutu yollar ({t})", bool(yeni), CALLS[n:][:2])
                if yeni:
                    GECERLI.setdefault(kat, (yeni[0][1], yeni[0][2]))
            # oynat/durdur düğmesi çalma durumuna göre değişir
            def pp():
                aday = [c for c in ctl() if c["rol"] != "switch" and c["tur"] != "range" and re.search(KATEGORI["oynat/durdur"][0], ETIKET(c), re.I)]
                return (ETIKET(aday[0]), aday[0]["svg"], aday[0]["on"]) if aday else None
            a0 = pp(); ST["caliyor"] = False; p.wait_for_timeout(1800); a1 = pp(); shot("duraklatildi")
            bak(f"A1 oynat/durdur düğmesi çalıyor↔duraklatıldı farkı gösterir ({t})", a0 is not None and a1 is not None and a0 != a1)
            ST["caliyor"] = True
            # oturum yokken bayat başlık yok, komut düğmesi pasif/gizli
            ST["destek"] = False; p.wait_for_timeout(1800); shot("medya-yok")
            kon2 = ctl()
            canli = [c for c in kon2 if re.search(KATEGORI["oynat/durdur"][0], ETIKET(c), re.I) and c["rol"] != "switch" and not c["dis"]]
            bak(f"A1 medya oturumu yokken başlık gösterilmez, komut düğmesi pasif/yok ({t})", "Gece Yolu" not in metin() and not canli, [ETIKET(c) for c in canli])
            ST["destek"] = True; p.wait_for_timeout(1800)

            # --- A2: seviye/denge yalnız Conch oturumu
            kon = ctl()
            sv = [c for c in kon if c["tur"] == "range" and re.search(r"seviye|level|volume|ses\b", ETIKET(c), re.I)]
            dg = [c for c in kon if c["tur"] == "range" and re.search(r"denge|balance", ETIKET(c), re.I)]
            bak(f"A2 seviye ve denge kaydırıcısı var ({t})", bool(sv) and bool(dg), [ETIKET(c) for c in kon if c["tur"] == "range"])
            n = len(CALLS)
            for lst, v in ((sv, "30"), (dg, "-40")):
                if lst:
                    p.evaluate("([tk,v])=>{const e=document.querySelector(`[data-tk=\"${tk}\"]`);e.value=v;e.dispatchEvent(new Event('input',{bubbles:true}));e.dispatchEvent(new Event('change',{bubbles:true}));}", [lst[0]["tk"], v])
                    p.wait_for_timeout(300)
            ses_cagri = [c for c in CALLS[n:] if c[0] == "ses" and c[1] != "durum"]
            tum = " ".join(c[1] + " " + json.dumps(c[2]) for c in ses_cagri)
            bak(f"A2 seviye=0.3 ve denge=-0.4 Conch ayarı olarak gider ({t})", '"seviye": 0.3' in tum and '"denge": -0.4' in tum, tum[:160])
            bak(f"A2 ana ses/uç nokta/sistem komutu yok (yalnız Conch oturumu) ({t})", not YASAK.search(tum) and not [c for c in CALLS[n:] if c[0] != "ses" and re.search(r"seviye|denge|sessiz|volume|ses", c[1] + json.dumps(c[2]), re.I)], tum[:160] + " | diğer: " + str([c[:2] for c in CALLS[n:] if c[0] != "ses"]))
            shot("seviye")

            # --- A3: mini oynatıcı sayfada sürekli görünmez
            sabit = p.evaluate("""() => [...document.querySelectorAll('body *')].filter(e => /mini/i.test((e.id||'')+' '+(typeof e.className==='string'?e.className:''))
              && e.getClientRects().length && getComputedStyle(e).visibility!=='hidden' && getComputedStyle(e).position==='fixed').map(e=>e.className)""")
            bak(f"A3 sayfada sürekli görünen yüzen mini oynatıcı yok ({t})", not sabit, sabit)

            # --- A4: medya tuşu ayarı
            kon = ctl()
            mt = [c for c in kon if c["rol"] == "switch" and re.search(r"medya|media", ETIKET(c), re.I)]
            bak(f"A4 'medya tuşları' aç/kapa anahtarı var ve açık ({t})", bool(mt) and mt[0]["on"] == "true", [(c["aria"], c["on"]) for c in kon if c["rol"] == "switch"])
            if mt:
                n = len(CALLS); p.click(f'[data-tk="{mt[0]["tk"]}"]'); p.wait_for_timeout(1800)
                c1 = json.dumps([c[2] for c in CALLS[n:] if c[1] == "ayar"])
                kon = ctl(); m2 = [c for c in kon if c["rol"] == "switch" and re.search(r"medya|media", ETIKET(c), re.I)]
                bak(f"A4 anahtar kapatılınca ayar(medya… false) gider, anahtar kapalı görünür ({t})", re.search(r"medya[^}]*false", c1) is not None and m2 and m2[0]["on"] == "false", c1)
                shot("medya-tus-kapali")
                p.click(f'[data-tk="{m2[0]["tk"]}"]'); p.wait_for_timeout(1800)
                bak(f"A4 yeniden açılır ({t})", AYAR["medya_tus"] is True)
            else:
                bak(f"A4 kapat/aç ({t})", False, "anahtar yok")

            # --- A6: kısayol çakışmasında öneri
            def kisrow():
                return p.evaluate("""() => { const k = document.querySelector('.sayfa[data-sayfa="ses"] kbd'); const r = k && (k.closest('.sat,.kis,section,div') || k.parentElement);
                  return r ? r.innerText + ' ' + r.innerHTML : ''; }""")
            once = kisrow(); ST["cakisma"] = True; p.wait_for_timeout(1800); sonra = kisrow(); shot("kisayol-cakisma")
            bak(f"A6 çakışmada boştaki birleşim (Ctrl+Shift) önerilir, çakışma yokken önerilmez ({t})",
                re.search(r"shift", sonra, re.I) is not None and re.search(r"shift", once, re.I) is None, sonra[-120:])
            ST["cakisma"] = False; p.wait_for_timeout(1500)

            # --- A7: cihaz kutusu
            kon = ctl()
            blok = p.evaluate("""() => { const e = [...document.querySelectorAll('.sayfa[data-sayfa="ses"] section,.sayfa[data-sayfa="ses"] .kutu')].find(x => /iPhone Test/.test(x.innerText) && /iPad Test/.test(x.innerText)); if (!e) return 0;
              e.setAttribute('data-cihaz-kutu', '1'); return 1; }""")
            ic = p.evaluate("""() => [...document.querySelectorAll('[data-cihaz-kutu] button,[data-cihaz-kutu] [role=switch],[data-cihaz-kutu] [role=button],[data-cihaz-kutu] .hapd')]
      .filter(e => e.getClientRects().length).map(e => { const g = e.closest('[title]'); const sv = e.querySelector('svg') || (e.parentElement && e.parentElement.querySelector('svg'));
      return { aria: e.getAttribute('aria-label') || '', title: (g && g.getAttribute('title')) || '',
      metin: (e.innerText || '').trim(), svg: sv ? sv.innerHTML : '', rol: e.getAttribute('role') || '' }; })""")
            bak(f"A7 cihaz kutusu bulundu ve içinde simge kontrolleri var ({t})", bool(blok) and len(ic) >= 2, len(ic))
            eksik = [c["aria"] or c["svg"][:30] for c in ic if not c["metin"] and not (c["title"].strip() and c["aria"].strip())]
            bak(f"A7 her simge kontrolünde hem ipucu (title) hem aria-label var ({t})", bool(ic) and not eksik, eksik)
            oto = [c for c in ic if re.search(r"kendili|oto|auto", c["aria"] + c["title"], re.I)]
            yen = [c for c in p.evaluate(ISARETLE) if re.search(r"yenile|refresh|tara\b|rescan|reload", ETIKET(c), re.I)]
            bak(f"A7 'kendiliğinden bağlan' kontrolü var ({t})", bool(oto))
            eski = "M20 11a8 8 0 0 0-14.6-4.5"
            bak(f"A7 'kendiliğinden bağlan' simgesi yenile simgesi değil (eski döngü okları yok, yenile düğmesiyle aynı değil) ({t})",
                bool(oto) and eski not in oto[0]["svg"] and "v4h4" not in oto[0]["svg"] and all(y["svg"] != oto[0]["svg"] for y in yen), oto[0]["svg"][:60] if oto else "")
            shot("cihaz-kutusu")
            # X: bağlantıyı keser, bu oturumda kendiliğinden yeniden bağlanmaz
            kes_ = [c for c in p.evaluate(ISARETLE) if re.search(r"\bkes\b|kes$|bağlantıyı kes|disconnect|ayır|kapat", ETIKET(c), re.I) and c["rol"] != "switch"]
            bak(f"A7 bağlı cihaz satırında X (kes) kontrolü var ({t})", bool(kes_), [ETIKET(c) for c in kes_])
            if kes_:
                n = len(CALLS); p.click(f'[data-tk="{kes_[0]["tk"]}"]'); p.wait_for_timeout(500)
                bak(f"A7 X bt_kes çağrısı yapar ({t})", any(c[0] == "ses" and c[1] == "bt_kes" for c in CALLS[n:]), CALLS[n:][:3])
                p.wait_for_timeout(7500)   # cihaz listede görünüyor + oto açık: sayfa kendiliğinden bt_baglan çağırmamalı
                bak(f"A7 X sonrası sayfa kendiliğinden yeniden bağlanmaz (7 sn) ({t})", not any(c[1] == "bt_baglan" for c in CALLS[n:]), [c for c in CALLS[n:] if c[1] == "bt_baglan"])
                shot("x-sonrasi")
                bak(f"A7 X sonrası arayüz 'bağlı değil' gösterir ({t})", p.evaluate("[...document.querySelectorAll('.sayfa[data-sayfa=\"ses\"] .cip')].every(e => e.dataset.d !== 'bagli')"))
            else:
                for ad in ("X bt_kes çağrısı", "X sonrası yeniden bağlanmaz", "X sonrası arayüz"):
                    bak(f"A7 {ad} ({t})", False, "X kontrolü bulunamadı")

            # --- konsol
            bak(f"konsol/sayfa hatası yok (ses/kabuk) ({t})", not hatalar, hatalar[:2] + (["diğer: " + d for d in diger[:2]] if diger else []))
            ctx.close()
        tar.close()
finally:
    srv.shutdown()

# ============================================================ Y: Python arka uç, sahte ses.exe
LOG = TMP / "stdin.log"
(TMP / "sahte.py").write_text(textwrap.dedent(f"""
    import sys, json
    print(json.dumps({{"tur": "merhaba", "surum": 1}}), flush=True)
    for s in sys.stdin:
        open({str(LOG)!r}, "a", encoding="utf-8").write(s)
        if json.loads(s).get("komut") == "cik": break
"""), encoding="utf-8")
(TMP / "sahte.cmd").write_text(f'@"{sys.executable}" "{TMP / "sahte.py"}" %*\r\n', encoding="utf-8")
NATIVE = bool(os.environ.get("MOORLINE_EXE"))
NATIVE_EXE = None
if NATIVE:
    # Python arka uç yüklenmez; aynı çağrılar Moorline.exe -> C# fixture stdin'ine gider.
    from d4_exe_destek import Exe, ses_fixture
    fixture_exe = ses_fixture(TMP)
    NATIVE_EXE = Exe({"SES_EXE": str(fixture_exe), "D4_KOMUT_LOG": str(LOG)})
    class NativeSes:
        def __getattr__(self, ad):
            return lambda *args: NATIVE_EXE.call("ses." + ad, *args)
    def ayar_oku():
        return json.loads((NATIVE_EXE.veri / "ayar.json").read_text(encoding="utf-8"))
    Y = True
else:
    os.environ["SES_EXE"] = str(TMP / "sahte.cmd")
    argv0, sys.argv = sys.argv, sys.argv[:1]
    sys.path.insert(0, str(PC)); sys.path.insert(0, str(PC / "helm"))
    try:
        import importlib.util
        sp = importlib.util.spec_from_file_location("ses_arka", PC / "helm" / "ses.py")
        ses = importlib.util.module_from_spec(sp); sp.loader.exec_module(ses)
        import goz
        Y = True
    except Exception as e:  # noqa: BLE001
        Y = False
        bak("Y ses.py yüklenir (sahte alt süreçle)", False, repr(e))
    sys.argv = argv0
    if Y:
        ayar_oku = goz.ayar_oku


def komutlar():
    try:
        return [json.loads(s) for s in LOG.read_text(encoding="utf-8").splitlines() if s.strip()]
    except OSError:
        return []


def bekle(kosul, sn=5):
    t0 = time.time()
    while time.time() - t0 < sn:
        if kosul():
            return True
        time.sleep(.1)
    return False


if Y:
    s = NativeSes() if NATIVE else ses.Sayfa()
    try:
        s.yol("bt")
        bak("Y alt süreç açılır, merhaba'da yol/seviye komutları gider", bekle(lambda: {"yol", "seviye"} <= {k.get("komut") for k in komutlar()}), [k.get("komut") for k in komutlar()])
        n = len(komutlar())
        s.ayar({"seviye": .4, "denge": -.5, "sessiz": True})
        bekle(lambda: len(komutlar()) >= n + 3)
        yeni = komutlar()[n:]
        bak("A2 seviye/denge/sessiz ses.exe'ye yalnız Conch komutu olarak gider", {k["komut"] for k in yeni} == {"seviye", "denge", "sessiz"}
            and not any(YASAK.search(k["komut"]) for k in yeni), yeni)
        n = len(komutlar())
        s.ayar({"medya_tus": False}); bekle(lambda: len(komutlar()) > n)
        k = komutlar()[n:]
        bak("A4 medya_tus=false → {komut:medya_tus, v:false} ses.exe'ye gider", any(c.get("komut") == "medya_tus" and c.get("v") is False for c in k), k)
        bak("A4 ayar kalıcı (ayar.json) ve durum() yansıtır", ayar_oku().get("ses", {}).get("medya_tus") is False and s.durum()["ayar"].get("medya_tus") is False)
        s.ayar({"medya_tus": True})
        # sayfanın gerçekten yaptığı çağrıları oynat
        beklenen = {"oynat/durdur": {"oynat"}, "geç": {"gec"}, "geri": {"geri"}}
        for kat, (metod, args) in GECERLI.items():
            n = len(komutlar())
            try:
                getattr(s, metod)(*args)
            except Exception as e:  # noqa: BLE001
                bak(f"A1 ses.py '{kat}' çağrısı ({metod}) çalışır", False, repr(e)); continue
            bekle(lambda: len(komutlar()) > n)
            k = komutlar()[n:]
            bak(f"A1 ses.py '{kat}' → ses.exe'ye {{komut:medya, eylem:{'|'.join(beklenen[kat])}}}", any(c.get("komut") == "medya" and c.get("eylem") in beklenen[kat] for c in k), k)
        if not GECERLI:
            bak("A1 ses.py medya komutları (sayfadan çağrı alınamadı)", False)
        # X
        n = len(komutlar()); s.bt_kes(); bekle(lambda: len(komutlar()) > n)
        k = komutlar()[n:]
        bak("A7 ses.py bt_kes → ses.exe'ye bt_kes gider", any(c.get("komut") == "bt_kes" for c in k), k)
        n = len(komutlar()); s.ayar({"oto": True}); s.yol("bt"); time.sleep(1)
        bak("A7 X sonrası oto/yol yeniden gönderilse de bt_baglan gitmez (bu oturumda durur)", not any(c.get("komut") == "bt_baglan" for c in komutlar()[n:]), komutlar()[n:])
        bak("A7 X 'oto' ayarını kalıcı kapatmaz (yalnız bu oturum)", ayar_oku().get("ses", {}).get("oto", True) is True)
    finally:
        try:
            s.kapat()
            if NATIVE_EXE:
                NATIVE_EXE.check_tree()
        finally:
            if NATIVE_EXE:
                NATIVE_EXE.close()

# ============================================================ E: gerçek ses.exe (pencere yok kontrolü)
EXE = PC / r"ses\bin\Release\net10.0-windows10.0.19041.0\ses.exe"
if not EXE.exists():
    bak("E ses.exe derlenmiş", False, str(EXE))
else:
    u32 = ctypes.windll.user32
    PENC = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)

    def gorunur(pid):
        n = [0]

        def cb(h, _):
            q = wintypes.DWORD()
            u32.GetWindowThreadProcessId(h, ctypes.byref(q))
            if q.value == pid and u32.IsWindowVisible(h):
                n[0] += 1
            return True
        u32.EnumWindows(PENC(cb), 0)
        return n[0]
    try:
        pr = subprocess.Popen([str(EXE), "--headless"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                              env=dict(os.environ, SES_KISAYOL="0"), creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        sat = []
        threading.Thread(target=lambda: [sat.append(x) for x in pr.stdout], daemon=True).start()
        time.sleep(2.5)
        bak("A3 ses.exe boştayken görünür pencere yok (mini sürekli görünmez)", gorunur(pr.pid) == 0, gorunur(pr.pid))
        png = OUT / "conch-mini-onizleme.png"
        pr.stdin.write((json.dumps({"komut": "mini_png", "yol": str(png), "baslik": "Gece Yolu", "alt": "Kedi Orkestrası", "glif": ""}, ensure_ascii=False) + "\n").encode()); pr.stdin.flush()
        bak("A3 mini oynatıcı çizimi PNG'ye yazılır (görüntü klasörde)", bekle(lambda: png.exists() and png.stat().st_size > 1000, 5), str(png))
        time.sleep(.5)
        bak("A3 mini çizimi sırasında da görünür pencere açılmaz", gorunur(pr.pid) == 0)
        pr.stdin.write(b'{"komut":"cik"}\n'); pr.stdin.flush()
        try:
            pr.wait(5)
        except subprocess.TimeoutExpired:
            pr.kill()
    except OSError as e:
        bak("E ses.exe başlatılır", False, repr(e))
print("Arka uç kipi: " + ("Moorline.exe + C# fixture (telefon/ses taklidi)" if NATIVE else "Python + sahte alt süreç"))
print(f"\nconch-kabul: {sum(SONUC)}/{len(SONUC)} geçti · görüntüler: {OUT}")
sys.exit(0 if all(SONUC) else 1)
