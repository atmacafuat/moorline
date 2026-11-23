"""Helm'i gerçek pencerede, yalıtık kopyada (geçici klasör, port 8799, --deneme) açar, sürer, ölçer, kapatır.
Gerçek goz/ verisine (ilham/, gelen/, profil.md, ayar.json) yazmaz; kopyaya örnek ilham kopyalar.

  py -3.13 tasarim/helm/helm_dene.py ekran [cikti]   5 sayfa × koyu/açık 1280x800 + 820x560 (varsayılan tasarim/helm/ekran)
  py -3.13 tasarim/helm/helm_dene.py goz             Göz sekmeleri Helm içinde: parti, kart, detay, profil, işler, ayarlar
  py -3.13 tasarim/helm/helm_dene.py tepsi [--goz]   X → kutu, tepsi, geri, ikinci örnek, tamamen kapat, bitince (--goz: goz.py)
  py -3.13 tasarim/helm/helm_dene.py bosta           tepside 30 sn: köprü çağrısı sayısı + python CPU süresi
  py -3.13 tasarim/helm/helm_dene.py omur            deneme DIŞI: Kumanda + yt-dlp + Whisper + ayrı açılan charmap; python öldürülür
Sayfa ajanları (B2-4) kendi sayfalarının görüntüsünü `ekran` ile alır: dosya adları <sayfa>-<tema>[-dar].png.
"""
import ctypes, json, os, pathlib, shutil, subprocess, sys, tempfile, time, urllib.request, uuid
import win32api, win32con, win32gui, win32process

ctypes.windll.user32.SetProcessDPIAware()
GOZ = pathlib.Path(__file__).resolve().parents[1]  # pc/
TMP = pathlib.Path(tempfile.mkdtemp(prefix="helm-deneme-"))
PORT = 8799
PID = [0]
TUM = []   # açılan her örnek (sonunda hepsi kapatılır)
LOG = []
SAYFALAR = ["goz", "kumanda", "ekran", "kamera", "wake", "ayarlar"]


def log(*a):
    s = " ".join(str(x) for x in a); LOG.append(s); print(s, flush=True)


def kur(w=1280, h=800, sayfa="goz", ornek=8):
    for f in ("goz.py", "helm.py", "surec.py", "arayuz.html", "goz.ico", "helm.ico"):
        shutil.copy(GOZ / f, TMP / f)
    shutil.copytree(GOZ / "helm", TMP / "helm", ignore=shutil.ignore_patterns("__pycache__"), dirs_exist_ok=True)
    shutil.copytree(GOZ / "fontlar", TMP / "fontlar", dirs_exist_ok=True)
    shutil.copytree(GOZ / "prompts", TMP / "prompts", dirs_exist_ok=True)
    for d in sorted(d for d in (pathlib.Path(os.environ.get("APPDATA", "")) / "Moorline" / "ilham").glob("*/") if (d / "kare1.jpg").exists() and (d / "not.md").exists())[-ornek:]:
        shutil.copytree(d, TMP / "ilham" / d.name, dirs_exist_ok=True)  # kopya: gerçek ilham/'e dokunulmaz
    (TMP / "profil.md").write_text("# Zevk profili (deneme)\n\n## Örüntüler\n- **Kodla animasyon** — deneme\n", encoding="utf-8")
    (TMP / "isler.md").write_text("# İşler\n\n## Genel\n- [ ] 2026-11-12 · Deneme işi <!-- 0a0b0c0d -->\n", encoding="utf-8")
    ayar_yaz(pencere={"x": 60, "y": 40, "w": w, "h": h, "max": False}, sekme="inc", sayfa=sayfa, ad="Deneme")  # ad: kurulum kartı çıkmasın


def ayar_yaz(**k):
    f = TMP / "ayar.json"
    a = json.loads(f.read_text(encoding="utf-8")) if f.exists() else {}
    a.update(k); f.write_text(json.dumps(a), encoding="utf-8")


def ortam(tema="", deneme=True):
    e = {**os.environ, "GOZ_PORT": str(PORT), "GOZ_DENEME_SN": "1.5", "MOORLINE_VERI": str(TMP)}
    if deneme: e["GOZ_DENEME"] = "1"
    if tema: e["GOZ_TEMA"] = tema
    e.pop("CLAUDE_KREDI_API_KEY", None)
    return e


def pencereler(pid=None):
    bul = []
    win32gui.EnumWindows(lambda h, _: bul.append(h) if win32process.GetWindowThreadProcessId(h)[1] == (pid or PID[0]) else None, None)
    return bul


AD = ["Moorline"]


def ana():
    for h in pencereler():
        if win32gui.GetWindowText(h).startswith(AD[0]) and "WindowsForms" in win32gui.GetClassName(h):
            return h
    return 0


def ac(tema="", betik="helm.py", deneme=True, arg=None):
    p = subprocess.Popen([sys.executable, str(TMP / betik)] + (arg if arg is not None else ["--deneme"] if deneme else []),
                         cwd=TMP, env=ortam(tema, deneme))
    PID[0] = p.pid
    TUM.append(p.pid)
    for _ in range(80):
        h = ana()
        if h and win32gui.IsWindowVisible(h):
            time.sleep(3.5)
            return p
        time.sleep(.5)
    raise SystemExit("pencere açılmadı")


def js(kod):
    q = urllib.request.Request(f"http://127.0.0.1:{JSP[0] or PORT}/deneme/js", kod.encode(), method="POST")
    return json.loads(urllib.request.urlopen(q, timeout=10).read())["sonuc"]


def oge(url, parti="", toplam=0):
    q = urllib.request.Request(f"http://127.0.0.1:{PORT}/oge", url.encode(), method="POST",
                               headers={"X-Id": str(uuid.uuid4()), "X-Tur": "link", "X-Kaynak": "telefon", "X-Parti": parti, "X-Toplam": str(toplam)})
    return urllib.request.urlopen(q, timeout=10).status


def cek(ad, out):
    import win32ui
    from PIL import Image
    h = ana()
    r = win32gui.GetWindowRect(h); w, hh = r[2] - r[0], r[3] - r[1]
    dc = win32gui.GetWindowDC(h); m = win32ui.CreateDCFromHandle(dc); c = m.CreateCompatibleDC()
    bm = win32ui.CreateBitmap(); bm.CreateCompatibleBitmap(m, w, hh); c.SelectObject(bm)
    ctypes.windll.user32.PrintWindow(h, c.GetSafeHdc(), 2)  # PW_RENDERFULLCONTENT
    bi = bm.GetInfo(); Image.frombuffer("RGB", (bi["bmWidth"], bi["bmHeight"]), bm.GetBitmapBits(True), "raw", "BGRX", 0, 1).save(out / f"{ad}.png")
    win32gui.DeleteObject(bm.GetHandle()); c.DeleteDC(); m.DeleteDC(); win32gui.ReleaseDC(h, dc)
    tasma = js("document.documentElement.scrollWidth-innerWidth")
    log(f"{ad}: başlık='{win32gui.GetWindowText(h)}' {w}x{hh} yatay taşma={tasma} sayfa={js('Helm.etkin')}")


def x_bas():
    win32gui.PostMessage(ana(), win32con.WM_CLOSE, 0, 0); time.sleep(1.2)
    return js("[...document.querySelectorAll('.kapanis [data-m]')].map(b=>b.dataset.m).join(' ')||'kutu yok'")


def kutu(m):
    js(f"document.querySelector('.kapanis [data-m={m}]').click();1"); time.sleep(1.5)


def bekle_bit(p, sn=20):
    try:
        p.wait(timeout=sn); return f"bitti kod {p.returncode}"
    except subprocess.TimeoutExpired:
        return "bitmedi"


class NID(ctypes.Structure):
    from ctypes import wintypes as _w
    _fields_ = [("cbSize", _w.DWORD), ("hWnd", _w.HWND), ("uID", _w.UINT), ("guid", ctypes.c_byte * 16)]


def simge(hl=None):
    """Explorer'da kayıtlı tepsi simgesi: sürecin pencerelerinden biri + uID 1..5 için Shell_NotifyIconGetRect S_OK."""
    from ctypes import wintypes
    for h in (hl if hl is not None else pencereler()):
        for i in range(1, 6):
            n = NID(ctypes.sizeof(NID), h, i); r = wintypes.RECT()
            if ctypes.windll.shell32.Shell_NotifyIconGetRect(ctypes.byref(n), ctypes.byref(r)) == 0:
                return h, i
    return None


def tepsi_tik(sag=False):
    t = simge()
    if not t: return "simge yok"
    h, i = t
    d, u = (win32con.WM_RBUTTONDOWN, win32con.WM_RBUTTONUP) if sag else (win32con.WM_LBUTTONDOWN, win32con.WM_LBUTTONUP)
    win32gui.PostMessage(h, 0x0400 + 1024, i, d); time.sleep(.1)
    win32gui.PostMessage(h, 0x0400 + 1024, i, u); time.sleep(1.2)
    return "tık"


def menu_sec(metin):
    """Tepsi menüsü (ContextMenuStrip) açıkken öğeye fareyle tıklar: Aç üst yarı, Tamamen kapat alt yarı."""
    time.sleep(.4)
    m = [h for h in pencereler() if win32gui.IsWindowVisible(h) and h != ana() and "WindowsForms" in win32gui.GetClassName(h)]
    if not m:
        return log("menü açılmadı")
    l, t, r, b = win32gui.GetWindowRect(m[0])
    log("  menü:", [(win32gui.GetClassName(h)[:28], win32gui.GetWindowRect(h)) for h in m])
    # menü penceresine tuş iletisi (gerçek fare/klavye girdisi kilitli oturumda ulaşmıyor): Aşağı ile öğe, Enter ile seç
    for k in [0x28] * (1 if metin == "Aç" else 2) + [0x0D]:
        win32gui.PostMessage(m[0], win32con.WM_KEYDOWN, k, 0); win32gui.PostMessage(m[0], win32con.WM_KEYUP, k, 0xC0000001); time.sleep(.2)
    time.sleep(1.5)

def cpu_sn(pid):
    h = win32api.OpenProcess(0x1000, False, pid)  # PROCESS_QUERY_LIMITED_INFORMATION
    t = win32process.GetProcessTimes(h)
    return (t["KernelTime"] + t["UserTime"]) / 1e7


# ---------------------------------------------------------------- senaryolar

# görünen her metnin (aile, ağırlık, biçem) üçlüsü yüklü bir yüzle birebir eşleşiyor mu (yoksa tarayıcı sahte kalın/italik üretir)
YAZI_D = ("JSON.stringify((()=>{const yuz=[...document.fonts].filter(f=>f.status==='loaded').map(f=>f.family.replace(/\"/g,'')+'|'+(f.weight==='normal'?'400':f.weight)+'|'+f.style);"
          "const kul={},eksik={};for(const e of document.querySelectorAll('body *')){if(!e.offsetParent&&e.tagName!=='BODY')continue;"
          "if(![...e.childNodes].some(n=>n.nodeType===3&&n.textContent.trim()))continue;const c=getComputedStyle(e);"
          "const k=c.fontFamily.split(',')[0].replace(/\"/g,'').trim()+'|'+c.fontWeight+'|'+c.fontStyle;kul[k]=(kul[k]||0)+1;"
          "if(!yuz.includes(k))eksik[k]=(eksik[k]||0)+1}return {yuklu:yuz.sort(),kullanilan:kul,eslesmeyen:eksik}})())")


def ekran(out):
    out.mkdir(parents=True, exist_ok=True)
    for w, h, ek in ((1280, 800, ""), (820, 560, "-dar")):
        for tema in ("koyu", "acik"):
            kur(w, h)
            p = ac(tema)
            for s in SAYFALAR:
                js(f"Helm.git('{s}');1"); time.sleep(1.4); cek(f"{s}-{tema}{ek}", out)
                if tema == "koyu" and not ek: log(f"  yazı {s}:", js(YAZI_D))
            x_bas(); kutu("simdi"); log("kapanış:", bekle_bit(p))


def goz_sekmeleri(out):
    out.mkdir(parents=True, exist_ok=True)
    kur()
    p = ac("koyu")
    js("linkGonder('https://ornek.test/video/bir');1"); time.sleep(6); cek("goz-1-kart", out)
    parti = str(uuid.uuid4())
    for i in range(5):
        oge(f"https://ornek.test/parti/{i}", parti, 5); time.sleep(.3)
    time.sleep(2); cek("goz-2-parti-suruyor", out)
    t0, basliklar = time.time(), []
    while time.time() - t0 < 16:
        b = win32gui.GetWindowText(ana())
        if b not in basliklar: basliklar.append(b)
        time.sleep(.25)
    log("parti başlıkları:", " | ".join(basliklar))
    cek("goz-3-parti-bitti", out)
    log("kart sayısı:", js("document.querySelectorAll('.gc[data-id]').length"), "tost:", js("[...document.querySelectorAll('.tost .t')].map(x=>x.textContent).join(' | ')"))
    js("detay(LISTE[0].id);1"); time.sleep(1); cek("goz-4-detay", out)
    log("detay başlığı:", js("document.querySelector('#det h2')?.textContent"))
    js("kapa();sekme('pro',true);1"); time.sleep(1.2); cek("goz-5-profil", out)
    log("profil toplam:", js("document.querySelector('#p-top').textContent"))
    js("sekme('is',true);1"); time.sleep(1.2); cek("goz-6-isler", out)
    log("iş satırı:", js("document.querySelectorAll('#isliste .isr').length"))
    js("sekme('sira',true);1"); time.sleep(1.2); cek("goz-7-sira", out)
    js("Helm.git('ayarlar');1"); time.sleep(1.5); cek("goz-8-ayarlar", out)
    log("ayarlar PC satırı:", js("document.querySelector('#a-pc2').textContent"), "| API:", js("document.querySelector('#a-api').textContent"))
    js("Helm.git('kumanda');sekme('kan',true);1"); time.sleep(1.2); cek("goz-9-kanallar", out)
    log("kanallar (Kumanda'dan alt sekmeyle Göz'e dönüş):", js("Helm.etkin"), js("document.querySelectorAll('#kanic .kr').length"))
    x_bas(); kutu("simdi"); log("kapanış:", bekle_bit(p))


def tepsi(betik):
    kur()
    p = ac(betik=betik); h = ana()
    log("1 kutu:", x_bas()); kutu("tepsi")
    log("1 tepsi: görünür", bool(win32gui.IsWindowVisible(h)), "simge", bool(simge()), "arayüz görünür?", js("Helm.gorunur('goz')"))
    n0 = len(list((TMP / "ilham").glob("*/not.md"))); log("1 tepsideyken işleme:", oge("https://ornek.test/tepsi/1")); time.sleep(6)
    log("1 tepsideyken işlenen not.md:", len(list((TMP / "ilham").glob("*/not.md"))) - n0)
    log("2 sol tık:", tepsi_tik(), "→ görünür", bool(win32gui.IsWindowVisible(h)), "simge", bool(simge()), "arayüz görünür?", js("Helm.gorunur('goz')"))
    ctypes.windll.user32.ShowWindow(h, 6); time.sleep(1)  # küçült
    log("3 küçültülünce arayüz görünür?", js("Helm.gorunur('goz')"))
    x_bas(); kutu("tepsi")
    q = subprocess.run([sys.executable, str(TMP / betik), "--deneme"], cwd=TMP, env=ortam(), timeout=30); time.sleep(1.5)
    log("3 ikinci örnek kodu", q.returncode, "→ görünür", bool(win32gui.IsWindowVisible(h)), "küçük", bool(ctypes.windll.user32.IsIconic(h)), "simge", bool(simge()))
    x_bas(); kutu("tepsi")
    log("4 sağ tık:", tepsi_tik(sag=True)); menu_sec("Aç")
    log("4 Aç sonrası: görünür", bool(win32gui.IsWindowVisible(h)), "simge", bool(simge()))
    log("5 kutu:", x_bas()); hl = pencereler(); kutu("simdi")
    log("5 Tamamen kapat (kutu):", bekle_bit(p), "hayalet simge", simge(hl))
    p = ac(betik=betik)
    x_bas(); kutu("tepsi"); hl = pencereler()
    tepsi_tik(sag=True); menu_sec("Tamamen kapat")
    log("6 Tamamen kapat (menü):", bekle_bit(p), "hayalet simge", simge(hl))
    p = ac(betik=betik)
    for i in range(12):
        oge(f"https://ornek.test/bitince/{i}")
    time.sleep(1)
    log("7 kutu:", x_bas()); kutu("bitince")
    log("7 ikinci X:", x_bas()); kutu("tepsi"); hl = pencereler()
    log("7 bitince:", bekle_bit(p, 60), "hayalet simge", simge(hl))
    p = ac(betik=betik)
    x_bas(); kutu("vazgec")
    log("8 vazgeç: süreç", p.poll(), "görünür", bool(win32gui.IsWindowVisible(ana())))
    x_bas(); kutu("simdi"); log("8 kapanış:", bekle_bit(p))
    log("kumanda satırı (deneme kipinde olmamalı):", [s for s in (TMP / "sunucu.log").read_text(encoding="utf-8").splitlines() if "kumanda" in s])


def bosta():
    kur()
    p = ac()
    a = js("Helm.cagri"); time.sleep(10); b = js("Helm.cagri")
    log(f"görünür, Göz sayfası, 10 sn: {b - a} köprü çağrısı")
    js("Helm.git('kumanda');1"); time.sleep(1); a = js("Helm.cagri"); time.sleep(10); b = js("Helm.cagri")
    log(f"görünür, Kumanda sayfası, 10 sn: {b - a} köprü çağrısı")
    js("Helm.git('goz');1"); time.sleep(2)
    x_bas(); kutu("tepsi"); time.sleep(2)
    a, c0 = js("Helm.cagri"), cpu_sn(p.pid); time.sleep(30); b, c1 = js("Helm.cagri"), cpu_sn(p.pid)
    log(f"tepside 30 sn: {b - a} köprü çağrısı, python CPU +{c1 - c0:.3f} sn ({(c1 - c0) / 30 * 100:.2f}% bir çekirdek)")
    tepsi_tik(); time.sleep(2); a = js("Helm.cagri"); time.sleep(3); log(f"geri gelince 3 sn: {js('Helm.cagri') - a} çağrı (yoklama yeniden başladı)")
    ctypes.windll.user32.ShowWindow(ana(), 6); time.sleep(2)
    a = js("Helm.cagri"); time.sleep(10); log(f"küçültülmüş 10 sn: {js('Helm.cagri') - a} çağrı")
    ctypes.windll.user32.ShowWindow(ana(), 9); time.sleep(1)
    x_bas(); kutu("simdi"); log("kapanış:", bekle_bit(p))


OMUR = r'''import sys, threading, time
sys.argv = [sys.argv[0]]
import goz, helm
goz.acilis_isleri = lambda: None      # açılışta ücretli API işi yok
goz.aktar_yaz = lambda: None; goz.kaydet = lambda m: None
def sonra():
    time.sleep(6)
    threading.Thread(target=goz.calistir, args=(["yt-dlp", "--socket-timeout", "120", "http://10.255.255.1/v"],), daemon=True).start()
    goz.WHISPER._baslat()
    helm.ayri_ac(r"C:\Windows\System32\charmap.exe")
threading.Thread(target=sonra, daemon=True).start()
helm.main()
'''


def cocuklar(kok_pid):
    """kok_pid'in tüm torunları (wmic yok: CIM)."""
    r = subprocess.run(["powershell", "-NoProfile", "-Command",
                        "Get-CimInstance Win32_Process | Select ProcessId,ParentProcessId,Name | ConvertTo-Json"], capture_output=True, text=True)
    l = json.loads(r.stdout)
    agac, bul = {}, []
    for x in l: agac.setdefault(x["ParentProcessId"], []).append(x)
    yigin = [kok_pid]
    while yigin:
        for x in agac.get(yigin.pop(), []):
            bul.append((x["ProcessId"], x["Name"])); yigin.append(x["ProcessId"])
    return bul


def kendi(ad):
    """Bu betiğin (ve açtığı Helm'lerin) torunu olan `ad` süreçleri: kullanıcının o sırada açtığına dokunulmaz."""
    return [pid for pid, n in cocuklar(os.getpid()) if n.lower() == ad.lower()]


def yasiyor(pid):
    try:
        h = win32api.OpenProcess(0x1000, False, pid); return win32process.GetExitCodeProcess(h) == 259
    except Exception:
        return False


def omur():
    if subprocess.run(["tasklist", "/FI", "IMAGENAME eq kumanda.exe", "/NH"], capture_output=True, text=True).stdout.count("kumanda.exe"):
        raise SystemExit("kumanda.exe zaten açık (Göz?): dokunulmuyor, deneme yapılmadı")
    kur()
    (TMP / "omur_kos.py").write_text(OMUR, encoding="utf-8")
    p = ac(betik="omur_kos.py", deneme=False, arg=[])
    time.sleep(8)
    c = cocuklar(p.pid)
    log("canlı alt süreçler:", c)
    log("sunucu.log kumanda:", [s for s in (TMP / "sunucu.log").read_text(encoding="utf-8").splitlines() if "kumanda" in s or "işe" in s])
    t0 = time.time()
    subprocess.run(["powershell", "-NoProfile", "-Command", f"Stop-Process -Id {p.pid} -Force"])
    time.sleep(2)
    kalan = [(pid, ad) for pid, ad in c if yasiyor(pid)]
    log(f"Stop-Process -Force sonrası {time.time() - t0:.1f} sn: ayakta kalanlar:", kalan)
    for pid, ad in kalan:
        if ad.lower() == "charmap.exe":
            subprocess.run(["taskkill", "/PID", str(pid), "/F"], capture_output=True); log("charmap kapatıldı (deneme bitti)")


def ekran_fluxlar():
    r = subprocess.run(["tasklist", "/FI", "IMAGENAME eq Flux.exe", "/NH", "/FO", "CSV"], capture_output=True, text=True).stdout
    return [int(l.split(",")[1].strip('"')) for l in r.splitlines() if l.startswith('"Flux.exe"')]


def ekran_bekle(kosul, sn=6.0):
    t = time.time()
    while time.time() - t < sn:
        if kosul(): return time.time() - t
        time.sleep(.1)
    return None


EKRAN_D = "JSON.stringify((()=>{const k=document.querySelector('.sayfa[data-sayfa=ekran]');return {asama:k.querySelector('.ek').dataset.asama,dad:k.querySelector('.dad').textContent,dmet:k.querySelector('.dmet').textContent,buton:k.querySelector('[data-e=ac]').textContent,tel:k.querySelector('.tel').style.transform}})())"


def ekran_js(kod):
    """js() ama önce İkinci ekran sayfası kurulmuş olsun; sayfa yeniden yüklendiyse günlüğe yazar."""
    t = js("performance.timeOrigin")
    if EKRAN_T.get("t") not in (None, t): log("  !! arayüz yeniden yüklendi")
    EKRAN_T["t"] = t
    ekran_bekle(lambda: js("!!document.querySelector('.sayfa[data-sayfa=ekran] .ek')"), 10)
    return js(kod)


EKRAN_T = {}


def ekran_kur(*a, **k):
    """kur() (helm.py pywebview iç sunucusunu artık boş portta açar: paralel örnekler karışmaz)."""
    kur(*a, **k)
    EKRAN_T.clear()


def ekran_sayfa(out):
    """İkinci ekran (B3): durumların görüntüsü (sahte yalnız deneme kipinde) + gerçek Flux.exe ile Aç/ayar/Kapat/tepsi/zaten açık.
    Port 8802. Flux settings.json yedeklenir ve sonda birebir geri yazılır."""
    global PORT
    PORT = 8802
    out.mkdir(parents=True, exist_ok=True)
    if ekran_fluxlar(): raise SystemExit("Flux.exe açık: dokunulmuyor, deneme yapılmadı")
    ayar = pathlib.Path(os.environ["APPDATA"]) / "Flux" / "settings.json"
    yedek = ayar.read_bytes() if ayar.exists() else None
    try:
        for tema in ("koyu", "acik"):
            ekran_kur(sayfa="ekran"); p = ac(tema)
            for ad in ("", "basliyor", "usb", "canli", "hata", "zaten", "eksik"):
                ekran_js(f"Helm.api('ekran').deneme('{ad}');1"); ekran_js("Helm.git('goz');1"); time.sleep(.4); ekran_js("Helm.git('ekran');1"); time.sleep(1.4)
                cek(f"ekran-{tema}-{ad or 'kapali'}", out); log("  ", ekran_js(EKRAN_D))
            ekran_js("Helm.api('ekran').deneme('wifi');document.querySelector('.sayfa[data-sayfa=ekran] .segm[data-a=mode] [data-v=wifi]').click();1"); time.sleep(1.5)
            cek(f"ekran-{tema}-wifi", out); log("  ", ekran_js(EKRAN_D))
            x_bas(); kutu("simdi"); log("kapanış:", bekle_bit(p))
        for tema in ("koyu", "acik"):
            ekran_kur(820, 560, sayfa="ekran"); p = ac(tema)
            for ad in ("", "canli", "wifi"):
                ekran_js(f"Helm.api('ekran').deneme('{ad}');1")
                if ad == "wifi": ekran_js("document.querySelector('.sayfa[data-sayfa=ekran] .segm[data-a=mode] [data-v=wifi]').click();1")
                ekran_js("Helm.git('goz');1"); time.sleep(.4); ekran_js("Helm.git('ekran');1"); time.sleep(1.4)
                cek(f"ekran-{tema}-dar-{ad or 'kapali'}", out)
            x_bas(); kutu("simdi"); log("kapanış:", bekle_bit(p))

        # gerçek Flux
        isaret = pathlib.Path(os.environ["TEMP"]) / "flux.canli"
        isaret.write_text("deneme", encoding="utf-8")
        ekran_kur(sayfa="ekran"); p = ac("koyu")
        log("1 flux.canli kancası: işaret", "kaldı" if isaret.exists() else "silindi", "|",
            [s for s in (TMP / "sunucu.log").read_text(encoding="utf-8").splitlines() if "flux.canli" in s])
        log("2 Aç öncesi Flux:", ekran_fluxlar(), ekran_js(EKRAN_D))
        ekran_js("document.querySelector('.sayfa[data-sayfa=ekran] [data-e=ac]').click();1")
        log("3 Aç → süreç", ekran_bekle(lambda: bool(ekran_fluxlar())), "sn", ekran_fluxlar())
        time.sleep(2); cek("ekran-gercek-usb", out); log("  ", ekran_js(EKRAN_D))
        for pos in (0, 1, 2):
            ekran_js(f"document.querySelector('.sayfa[data-sayfa=ekran] .hayal rect[data-p=\"{pos}\"]').dispatchEvent(new MouseEvent('click'));1"); time.sleep(1.6)
            log(f"4 konum {pos}:", ekran_js(EKRAN_D))
        ekran_js("document.querySelector('.sayfa[data-sayfa=ekran] .donb').dispatchEvent(new MouseEvent('click'));1"); time.sleep(1.6)
        log("4 döndür:", ekran_js(EKRAN_D))
        cek("ekran-gercek-dikey", out)
        ekran_js("document.querySelector('.sayfa[data-sayfa=ekran] .donb').dispatchEvent(new MouseEvent('click'));1"); time.sleep(1.6)
        ekran_js("document.querySelector('.sayfa[data-sayfa=ekran] .segm[data-a=res] [data-v=\"1\"]').click();1"); time.sleep(1.6)
        ekran_js("document.querySelector('.sayfa[data-sayfa=ekran] .segm[data-a=res] [data-v=\"0\"]').click();1"); time.sleep(1.6)
        ekran_js("(r=>{r.value=90;r.dispatchEvent(new Event('change'))})(document.querySelector('.sayfa[data-sayfa=ekran] .hiz input'));1"); time.sleep(1.6)
        
        ekran_js("Helm.api('ekran').durum().then(d=>window.__ed=JSON.stringify({olay:d.olay,ayar:d.ayar,asama:d.asama,metin:d.metin}));1"); time.sleep(.6)
        log("  arka uç:", ekran_js("window.__ed"))
        ekran_js("document.querySelector('.sayfa[data-sayfa=ekran] .segm[data-a=mode] [data-v=wifi]').click();1"); time.sleep(3)
        cek("ekran-gercek-wifi", out); log("6 Wi-Fi:", ekran_js(EKRAN_D))
        ekran_js("document.querySelector('.sayfa[data-sayfa=ekran] .segm[data-a=mode] [data-v=usb]').click();1"); time.sleep(2.5)
        log("6 USB:", ekran_js(EKRAN_D))
        a = ekran_js("Helm.cagri"); time.sleep(5); log("7 görünür, 5 sn:", ekran_js("Helm.cagri") - a, "çağrı")
        ekran_js("window.__ek=0;(o=>{for(const k of Object.keys(o))if(typeof o[k]==='function'){const f=o[k];o[k]=(...a)=>{window.__ek++;return f(...a)}}})(Helm.api('ekran'));1")
        ekran_js("Helm.git('ayarlar');1"); time.sleep(1); a, e = ekran_js("Helm.cagri"), ekran_js("window.__ek"); time.sleep(5)
        log("7 Ayarlar sayfası, 5 sn:", ekran_js("Helm.cagri") - a, "çağrı (tümü),", ekran_js("window.__ek") - e, "ekran çağrısı")
        ekran_js("Helm.git('ekran');1"); time.sleep(1)
        x_bas(); kutu("tepsi"); time.sleep(1); a = ekran_js("Helm.cagri"); time.sleep(8); log("7 tepside 8 sn (Flux açık):", ekran_js("Helm.cagri") - a, "çağrı, Flux", ekran_fluxlar())
        tepsi_tik(); time.sleep(1.5)
        ekran_js("document.querySelector('.sayfa[data-sayfa=ekran] [data-e=ac]').click();1")
        log("8 Kapat → süreç yok:", ekran_bekle(lambda: not ekran_fluxlar()), "sn"); time.sleep(.8); log("  ", ekran_js(EKRAN_D))
        # ikinci Flux
        dis = subprocess.Popen([str(GOZ.parent / "flux" / "pc" / "bin" / "Release" / "net10.0-windows" / "Flux.exe"), "--headless"], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL)
        time.sleep(1.5)
        ekran_js("document.querySelector('.sayfa[data-sayfa=ekran] [data-e=ac]').click();1"); time.sleep(2.5)
        cek("ekran-gercek-zaten", out); log("9 ikinci Flux açıkken:", ekran_js(EKRAN_D))
        dis.stdin.write(b'{"komut":"cik"}\n'); dis.stdin.flush(); dis.wait(5); log("  dış Flux kapandı", dis.returncode)
        # zorla öldürme
        ekran_js("document.querySelector('.sayfa[data-sayfa=ekran] [data-e=ac]').click();1"); ekran_bekle(lambda: bool(ekran_fluxlar())); time.sleep(1)
        f = ekran_fluxlar(); log("10 Aç:", f)
        subprocess.run(["powershell", "-NoProfile", "-Command", f"Stop-Process -Id {p.pid} -Force"])
        log("10 Helm zorla öldürüldü → Flux yok:", ekran_bekle(lambda: not ekran_fluxlar()), "sn", ekran_fluxlar(), "işaret", isaret.exists())
    finally:
        for pid in kendi("Flux.exe"): subprocess.run(["taskkill", "/F", "/PID", str(pid)], capture_output=True)
        if yedek is not None and (not ayar.exists() or ayar.read_bytes() != yedek):
            ayar.write_bytes(yedek); log("Flux settings.json geri yazıldı")
        log("settings.json:", "bu süreçten görünmüyor (sanal/engelli APPDATA)" if yedek is None else
            ("yedekle aynı" if ayar.exists() and ayar.read_bytes() == yedek else "FARKLI"))


# ---------------------------------------------------------------- Kamera (B4, Odak)
KAMERA_H264 = os.environ.get("KAMERA_H264") or str(pathlib.Path(tempfile.gettempdir()) / "deneme.h264")  # örnek H.264 akışı
KAMERA_EXE = str(GOZ.parent / "odak" / "panel" / "bin" / "Release" / "net10.0-windows" / "Odak.exe")
KAMERA_AYAR = [pathlib.Path(os.environ["APPDATA"]) / "Odak",  # bu Python'un gördüğü dosya (Store Python ile Claude kabuğu farklı kopya görür)
               pathlib.Path(os.environ["LOCALAPPDATA"]) / "Packages" / "PythonSoftwareFoundation.Python.3.13_qbz5n2kfra8p0" / "LocalCache" / "Roaming" / "Odak"]
KAMERA_D = ("JSON.stringify((()=>{const k=document.querySelector('.sayfa[data-sayfa=kamera]'),q=s=>k.querySelector(s);"
            "return {a:q('.kam').dataset.a,bas:q('.bekle b').textContent,alt:q('.bekle small').textContent,sbas:q('.sbas small').textContent,"
            "buton:q('.acb').textContent,fps:q('.hf').dataset.t,mbps:q('.hm').dataset.t,kare:q('.vizor').classList.contains('kareli'),"
            "img:q('.kare').getAttribute('src')||'',nw:q('.kare').naturalWidth,bol:[...k.querySelectorAll('.bol')].map(b=>b.dataset.b+(b.open?'+':'')).join(' '),"
            "set:[...k.querySelectorAll('.cip.set')].map(c=>c.textContent+(c.classList.contains('sel')?'*':'')).join(' '),"
            "tasma:[q('.kam'),q('.panel'),q('.sol')].map(e=>e.scrollWidth-e.clientWidth).join(','),dikey:q('.sol').scrollHeight-q('.sol').clientHeight}})())")


def kamera_surec(ad):
    r = subprocess.run(["tasklist", "/FI", f"IMAGENAME eq {ad}", "/NH", "/FO", "CSV"], capture_output=True, text=True).stdout
    return [int(l.split(",")[1].strip('"')) for l in r.splitlines() if l.lower().startswith(f'"{ad.lower()}"')]


def kamera_kur(w=1280, h=800):
    kur(w, h, sayfa="kamera")


def kamera_tik(s):
    js(f"document.querySelector('.sayfa[data-sayfa=kamera] {s}').click();1")


def kamera_kaydir(k, oran):
    js(f"(r=>{{r.value={oran};r.dispatchEvent(new Event('input'));r.dispatchEvent(new Event('change'))}})(document.querySelector('.sayfa[data-sayfa=kamera] [data-k=\"{k}\"] input'));1")


def kamera_d():
    return json.loads(js(KAMERA_D))


def kamera_bekle(kosul, sn=8.0):
    t = time.time()
    while time.time() - t < sn:
        try:
            if kosul(): return round(time.time() - t, 2)
        except Exception:
            pass
        time.sleep(.1)
    return None


def kamera_baglanti(port):  # MJPEG portuna kurulu TCP bağlantıları (istemci sayısı)
    r = subprocess.run(["netstat", "-ano", "-p", "TCP"], capture_output=True, text=True).stdout
    return sum(1 for l in r.splitlines() if f"127.0.0.1:{port} " in l and "ESTABLISHED" in l and l.split()[1].endswith(f":{port}"))


def kamera_odak_agaci():
    o = kamera_surec("Odak.exe")
    return {"odak": o, "cocuk": [x for pid in o for x in cocuklar(pid)], "telkam": kamera_surec("telkam-host.exe")}


def kamera_sayfa(out):
    """Kamera (B4): durum görüntüleri + gerçek Odak.exe (ODAK_H264 dosyası) ile Aç/önizleme/görüntü/set/Kapat/öldür/zaten.
    Port 8803. Odak settings.json/presets.json yedeklenir, sonda birebir geri yazılır."""
    global PORT
    PORT = 8803
    out.mkdir(parents=True, exist_ok=True)
    if kamera_surec("Odak.exe") or kamera_surec("telkam-host.exe"):
        raise SystemExit("Odak/telkam-host açık: dokunulmuyor, deneme yapılmadı")
    yedek = {d / f: (d / f).read_bytes() if (d / f).exists() else None for d in KAMERA_AYAR for f in ("settings.json", "presets.json")}
    os.environ["ODAK_H264"] = KAMERA_H264
    try:
        # 1) durumlar, iki tema, geniş + dar (örnek caps yalnız --deneme + HELM_KAMERA_ORNEK=1)
        for w, h, ek in ((1280, 800, ""), (820, 560, "-dar")):
            for tema in ("koyu", "acik"):
                os.environ["HELM_KAMERA_ORNEK"] = "1"
                kamera_kur(w, h); p = ac(tema)
                cek(f"kamera-kapali-{tema}{ek}", out); log("  ", kamera_d())
                kamera_tik(".acb"); log("  Aç →", kamera_bekle(lambda: kamera_d()["kare"]), "sn kare")
                time.sleep(1.2); cek(f"kamera-canli-{tema}{ek}", out); log("  ", kamera_d())
                if not ek and tema == "koyu":
                    for s in ('[data-sw="ae"]', '[data-b="odak"] summary', '[data-sw="af"]', '[data-b="bd"] summary', '[data-sw="awb"]'):
                        kamera_tik(s); time.sleep(.5)
                    js("document.querySelector('.sayfa[data-sayfa=kamera] .panel').scrollTop=0;1"); time.sleep(1)
                    cek(f"kamera-manuel-{tema}", out); log("  manuel:", kamera_d())
                    js("document.querySelector('.sayfa[data-sayfa=kamera] .panel').scrollTop=9999;1")
                    kamera_tik('[data-b="ileri"] summary'); kamera_tik('[data-b="gor"] summary'); time.sleep(.8)
                    js("document.querySelector('.sayfa[data-sayfa=kamera] .panel').scrollTop=9999;1"); time.sleep(.6)
                    cek(f"kamera-ileri-{tema}", out)
                    # örnek dosya ~60 sn'de başa sarar, kısa kopmada panel yeniden kurulur: kaydırıcı gelene dek bekle
                    kamera_bekle(lambda: js("!!document.querySelector('.sayfa[data-sayfa=kamera] [data-k=\"zoom\"] input')"), 8)
                    js("(a=>{window.__ks=[];const f=a.komut;a.komut=(d)=>{window.__ks.push(d);return f.call(a,d)}})(Helm.api('kamera'));"
                       "(r=>{for(let i=0;i<20;i++){r.value=i*40;r.dispatchEvent(new Event('input'))}})(document.querySelector('.sayfa[data-sayfa=kamera] [data-k=\"zoom\"] input'));1")
                    time.sleep(.4); log("  zoom sürükleme 20 input → set:", js("JSON.stringify(window.__ks.filter(d=>d.key==='zoom').map(d=>d.value))"))
                    js("(v=>{const r=v.getBoundingClientRect();v.dispatchEvent(new MouseEvent('click',{clientX:r.left+r.width*.25,clientY:r.top+r.height*.5,bubbles:true}))})(document.querySelector('.sayfa[data-sayfa=kamera] .vizor'));1")
                    time.sleep(.15); cek(f"kamera-odakla-{tema}", out)
                    log("  dokun-odakla:", js("JSON.stringify(window.__ks.filter(d=>d.key==='focus_point'))"), js("document.querySelector('.sayfa[data-sayfa=kamera] .halka').className"))
                x_bas(); kutu("simdi"); log("kapanış:", bekle_bit(p))
        os.environ.pop("HELM_KAMERA_ORNEK", None)

        # 2) bekliyor (dosya yok: telefon bekleniyor), Wi-Fi alanları, hata, araç eksik
        os.environ.pop("ODAK_H264")
        kamera_kur(); p = ac("koyu")
        kamera_tik(".acb"); log("bekliyor:", kamera_bekle(lambda: kamera_d()["a"] == "bekliyor"), "sn"); time.sleep(1.5)
        cek("kamera-bekliyor-koyu", out); log("  ", kamera_d())
        kamera_tik('.mod [data-m="wifi"]'); time.sleep(1.5); cek("kamera-wifi-koyu", out); log("  wifi:", kamera_d())
        kamera_tik('.mod [data-m="usb"]'); time.sleep(1)
        o = kamera_odak_agaci(); log("  süreçler:", o)
        for pid in kendi("Odak.exe"): subprocess.run(["taskkill", "/F", "/PID", str(pid)], capture_output=True)
        log("  Odak dışarıdan öldürüldü → hata:", kamera_bekle(lambda: kamera_d()["a"] == "hata"), "sn"); time.sleep(.8)
        cek("kamera-hata-koyu", out); log("  ", kamera_d())
        x_bas(); kutu("simdi"); log("kapanış:", bekle_bit(p))
        os.environ["ODAK_EXE"] = r"C:\yok\Odak.exe"
        kamera_kur(820, 560); p = ac("koyu"); time.sleep(.5); cek("kamera-eksik-koyu-dar", out); log("eksik:", kamera_d())
        x_bas(); kutu("simdi"); log("kapanış:", bekle_bit(p))
        os.environ.pop("ODAK_EXE")
        os.environ["ODAK_H264"] = KAMERA_H264

        # 3) gerçek Odak, dosyadan akış: önizleme, sayılar, görüntü ayarları, setler, görünürlük, Kapat
        on_set = KAMERA_AYAR[0] / "presets.json"
        KAMERA_AYAR[0].mkdir(exist_ok=True)
        on_set.write_text(json.dumps({"Gece": {"mirror": True, "img": {"sharp": 10, "contrast": 20, "bright": -10, "sat": 0, "warm": 15, "lut": "", "lut_strength": 100}},
                                      "Gündüz": {"mirror": False, "img": {"sharp": 0, "contrast": 0, "bright": 0, "sat": 0, "warm": 0, "lut": "", "lut_strength": 100}}}), encoding="utf-8")
        kamera_kur(); p = ac("koyu")
        time.sleep(3); log("4 Aç öncesi (sayfa açık, 3 sn):", kamera_odak_agaci())
        t0 = time.time(); kamera_tik(".acb")
        log("4 Aç → bağlı + kare:", kamera_bekle(lambda: kamera_d()["kare"], 12), "sn", kamera_odak_agaci())
        olc = []
        for _ in range(6):
            d = kamera_d(); olc.append((d["fps"], d["mbps"])); time.sleep(.5)
        log("4 fps/Mbps örnekleri:", olc)
        cek("kamera-gercek-canli", out); time.sleep(1); cek("kamera-gercek-canli-2", out)
        from PIL import Image, ImageChops
        a, b = Image.open(out / "kamera-gercek-canli.png"), Image.open(out / "kamera-gercek-canli-2.png")
        log("4 iki kare arası fark (önizleme akıyor):", ImageChops.difference(a.convert("RGB"), b.convert("RGB")).getbbox())
        src = kamera_d()["img"]; port = int(src.split(":")[2].split("/")[0]); log("4 önizleme:", src.split("/")[2], "bağlantı", kamera_baglanti(port))
        kamera_kaydir("g:kontrast", 700); kamera_kaydir("g:netlik", 250); kamera_tik('[data-sw="ayna"]'); time.sleep(2)
        for d_ in KAMERA_AYAR:
            f = d_ / "settings.json"
            if f.exists():
                s = json.loads(f.read_text(encoding="utf-8")); log(f"5 {f}: Contrast={s.get('Contrast')} Sharp={s.get('Sharp')} Mirror={s.get('Mirror')}")
        kamera_tik('.set .ya[data-ad="Gece"]'); time.sleep(2); log("6 set yükle Gece:", kamera_d()["set"])
        for d_ in KAMERA_AYAR:
            f = d_ / "settings.json"
            if f.exists():
                s = json.loads(f.read_text(encoding="utf-8")); log(f"6   {f.name}: Contrast={s.get('Contrast')} Warm={s.get('Warm')} Mirror={s.get('Mirror')} Preset={s.get('Preset')}")
        cek("kamera-gercek-set", out)
        kamera_tik('.set .sil[data-ad="Gündüz"]'); time.sleep(.3); kamera_tik('.set .sil[data-ad="Gündüz"]'); time.sleep(1.5)
        log("6 set sil Gündüz:", kamera_d()["set"], "| presets.json:", list(json.loads(on_set.read_text(encoding="utf-8"))))
        js("document.querySelector('.sayfa[data-sayfa=kamera] .cip.yeni').click();(i=>{i.value='Yeni';i.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter'}))})(document.querySelector('.sayfa[data-sayfa=kamera] .cip.giris input'));1")
        time.sleep(1.5); log("6 set kaydet (telefon durumu yok, düğme kapalı olmalı):", js("document.querySelector('.sayfa[data-sayfa=kamera] .cip.yeni').disabled"), kamera_d()["set"])
        odak = kamera_surec("Odak.exe")[0]
        for i in range(8):
            d = kamera_d(); log(f"7 iz {i}: kare={d['kare']} nw={d['nw']} img={'var' if d['img'] else 'yok'} bağlantı={kamera_baglanti(port)} durum={d['bas']}"); time.sleep(.5)
        for tur in range(2):
            c0 = cpu_sn(odak); time.sleep(5); c1 = cpu_sn(odak)
            log(f"7 görünür 5 sn: Odak CPU +{c1 - c0:.2f} sn, bağlantı {kamera_baglanti(port)}")
            js("(a=>{if(window.__kd!==undefined)return;window.__kd=0;for(const m of ['durum','komut','ac','kapat'])"
               "{const f=a[m];a[m]=(...x)=>{window.__kd++;return f.apply(a,x)}}})(Helm.api('kamera'));1")
            js("Helm.git('ayarlar');1"); time.sleep(1.5)
            k_ = js("window.__kd"); time.sleep(5); log(f"7 Ayarlar sayfasında 5 sn: kamera köprü çağrısı {js('window.__kd') - k_}")
            a_ = js("Helm.cagri"); c0 = cpu_sn(odak); time.sleep(5); c1 = cpu_sn(odak)
            log(f"7 Ayarlar sayfasında 5 sn: köprü {js('Helm.cagri') - a_} çağrı, Odak CPU +{c1 - c0:.2f} sn, önizleme bağlantısı {kamera_baglanti(port)}, img src '{kamera_d()['img']}'")
            js("Helm.git('kamera');1"); kamera_bekle(lambda: kamera_d()["kare"]); time.sleep(1)
        js("Helm.git('goz');1"); time.sleep(1)
        x_bas(); kutu("tepsi"); time.sleep(1); a_ = js("Helm.cagri"); time.sleep(5)
        log(f"7 tepside 5 sn: köprü {js('Helm.cagri') - a_} çağrı, bağlantı {kamera_baglanti(port)}")
        tepsi_tik(); js("Helm.git('kamera');1"); log("7 geri → kare:", kamera_bekle(lambda: kamera_d()["kare"]), "sn, bağlantı", kamera_baglanti(port))
        a_ = js("Helm.cagri"); time.sleep(5); log("7 görünür 5 sn köprü:", js("Helm.cagri") - a_, "çağrı")
        o = kamera_odak_agaci(); log("8 Kapat öncesi:", o)
        pids = o["odak"] + [x[0] for x in o["cocuk"]] + o["telkam"]
        t0 = time.time(); kamera_tik(".acb")
        log("8 Kapat → üçü de yok:", kamera_bekle(lambda: not any(yasiyor(x) for x in pids), 5), "sn | arayüz kapalı:", kamera_bekle(lambda: kamera_d()["a"] == "kapali"), "sn")
        cek("kamera-gercek-kapandi", out)
        # 4) Helm zorla öldürülür
        kamera_tik(".acb"); kamera_bekle(lambda: kamera_d()["kare"], 12); o = kamera_odak_agaci(); log("9 Aç:", o)
        pids = o["odak"] + [x[0] for x in o["cocuk"]] + o["telkam"]
        subprocess.run(["powershell", "-NoProfile", "-Command", f"Stop-Process -Id {p.pid} -Force"])
        log("9 Helm zorla öldürüldü → hepsi yok:", kamera_bekle(lambda: not any(yasiyor(x) for x in pids), 5), "sn", kamera_odak_agaci())
        # 5) ikinci Odak açıkken
        dis = subprocess.Popen([KAMERA_EXE, "--headless"], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(1.5)
        kamera_kur(); p = ac("koyu"); kamera_tik(".acb")
        log("10 zaten açık:", kamera_bekle(lambda: kamera_d()["a"] == "zaten"), "sn"); time.sleep(.8)
        cek("kamera-zaten-koyu", out); log("  ", kamera_d())
        dis.stdin.write(b'{"komut":"cik"}\n'); dis.stdin.flush(); dis.wait(5); log("  dış Odak kapandı", dis.returncode)
        x_bas(); kutu("simdi"); log("kapanış:", bekle_bit(p))
    finally:
        for ad in ("Odak.exe", "telkam-host.exe"):
            for pid in kendi(ad): subprocess.run(["taskkill", "/F", "/PID", str(pid)], capture_output=True)
        time.sleep(.5)
        for f, b in yedek.items():
            if b is None and f.exists(): f.unlink(); log("silindi (yedekte yoktu):", f)
            elif b is not None and f.read_bytes() != b: f.write_bytes(b); log("geri yazıldı:", f)
        log("Odak ayarları yedekle aynı:", all((f.read_bytes() if f.exists() else None) == b for f, b in yedek.items()))










# ---------------------------------------------------------------- kumanda (B2)
# py -3.13 tasarim/helm/helm_dene.py kumanda [cikti]
# Yalıtık çekirdek: target\release exe'si yerinde (eylemler.txt yanında, sonda geri yazılır), APPDATA geçici, KUMANDA_KURU=1, Helm 8801.
# Sayfa Başlat → kod → sahte telefon eşleşir → cihaz → eylem ekle/düzenle/sırala/sil → dene → hatalar → kaldır → görünürlük.
KUMANDA_EXE = GOZ.parent / "kumanda" / "pc" / "target" / "release" / "kumanda.exe"
KUMANDA_TXT = """# id|ad|simge|exe|argüman|süreç adı|one
# deneme dosyası: bu yorum .yedek'te kalmalı
claude|Claude|sparkle|C:\\Windows\\explorer.exe|shell:AppsFolder\\Claude_pzs8sxrjxfjjc!Claude|Claude.exe|1
anydesk|AnyDesk|display.2|C:\\Program Files (x86)\\AnyDesk\\AnyDesk.exe||AnyDesk.exe|
minedesk|MineDesk|cube|C:\\AI\\Projeler\\MineDesk\\src-tauri\\target\\release\\minedesk.exe||minedesk.exe|
ekran|İkinci ekran|iphone|C:\\Windows\\System32\\cmd.exe||Flux.exe|
kamera|Kamera|camera|C:\\Windows\\System32\\cmd.exe||Odak.exe|
dosyalar|Dosyalar|folder|C:\\Windows\\explorer.exe||explorer.exe|
"""
KM = {"ok": 0, "hata": 0}


def kumanda_bak(ad, kosul, ek=""):
    KM["ok" if kosul else "hata"] += 1
    log(("TAMAM " if kosul else "HATA  ") + ad, ek)


def kumanda_yerel(m, yol, veri=None):
    import urllib.error
    q = urllib.request.Request("http://127.0.0.1:8790/yerel/" + yol, data=None if veri is None else json.dumps(veri).encode(),
                               method=m, headers={"X-Yerel": "1"})
    try:
        with urllib.request.urlopen(q, timeout=3) as r:
            return r.status, json.loads(r.read() or b"{}")
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")
    except OSError:
        return 0, {}


def kumanda_tel(m, yol, veri=None):
    """Sahte telefon: kumanda/pc/test_istemci.py ile aynı imza."""
    import hashlib, hmac, urllib.error
    govde = json.dumps(veri).encode() if veri is not None else b""
    z, n = str(int(time.time())), os.urandom(16).hex()
    imza = hmac.new(KM["anahtar"], f"{m}\n{yol}\n{z}\n{n}\n".encode() + govde, hashlib.sha256).hexdigest()
    q = urllib.request.Request("http://127.0.0.1:8790" + yol, data=govde if m == "POST" else None, method=m,
                               headers={"X-Cihaz": KM["id"], "X-Zaman": z, "X-Nonce": n, "X-Imza": imza})
    try:
        with urllib.request.urlopen(q, timeout=3) as r:
            return r.status, json.loads(r.read() or b"{}")
    except urllib.error.HTTPError as e:
        return e.code, {}


def kumanda_esles(kod, cihaz="iPhone · Deneme"):
    import base64
    q = urllib.request.Request("http://127.0.0.1:8790/eslestir", json.dumps({"kod": kod, "cihaz": cihaz}).encode(), method="POST")
    e = json.loads(urllib.request.urlopen(q, timeout=3).read())
    KM["id"], KM["anahtar"] = e["id"], base64.b64decode(e["anahtar"])
    return e


def kumanda_acik_mi():
    return kumanda_yerel("GET", "durum")[0] == 200


def kumanda_dosya():
    return [s for s in (KM["dir"] / "eylemler.txt").read_text(encoding="utf-8").splitlines() if s and not s.startswith("#")]


def kumanda_bekle(kosul, sn=8.0):
    t = time.time()
    while time.time() - t < sn:
        try:
            if kosul(): return True
        except Exception:
            pass
        time.sleep(.25)
    return False


def kumanda_q(sel, ne="click()"):
    return js(f"(()=>{{const e=document.querySelector({json.dumps(sel)});if(!e)return 'yok';e.{ne};return 1}})()")


def kumanda_yaz(sel, deger):
    return js(f"(()=>{{const e=document.querySelector({json.dumps(sel)});e.value={json.dumps(deger)};e.dispatchEvent(new Event('input',{{bubbles:true}}));return 1}})()")


def kumanda_sayac():  # yalnız api.kumanda.* çağrıları (Helm.cagri tüm sayfaları sayar)
    js("(()=>{const a=window.pywebview.api.kumanda;if(a.__km)return 1;a.__km=1;window.KMC=0;for(const k of Object.keys(a)){const f=a[k];if(typeof f==='function')a[k]=(...x)=>{KMC++;return f.apply(a,x)}}return 1})()")


def kumanda_bos_mu():  # başka Helm denemesi açıkken pywebview'in sabit 42001 sunucusu karışıyor (şefe not)
    r = subprocess.run(["powershell", "-NoProfile", "-Command", "@(Get-CimInstance Win32_Process -Filter \"Name like 'python%'\" | Where-Object { $_.CommandLine -match 'helm.py' }).Count"], capture_output=True, text=True)
    return r.stdout.strip() == "0"


def kumanda_ac(tema, w=1280, h=800, exe=None):
    if not kumanda_bekle(kumanda_bos_mu, 300): log("  uyarı: başka Helm açık, yine de açılıyor")
    os.environ["HELM_KUMANDA"] = str(exe or KM["exe"])
    kur(w, h, sayfa="kumanda")
    p = ac(tema)
    log('  ilk durum:', kumanda_bekle(lambda: js("document.querySelector('main[data-sayfa=kumanda]').dataset.hal||''") != '', 15))
    return p


def kumanda_baslat_bekle():
    kumanda_q("#km-bas")
    return kumanda_bekle(lambda: js("document.querySelector('main[data-sayfa=kumanda]').dataset.hal") == "canli", 12)


def kumanda_kapat(p):
    x_bas(); kutu("simdi"); log("kapanış:", bekle_bit(p))
    kumanda_bak("Helm kapanınca çekirdek de kapandı", kumanda_bekle(lambda: not kumanda_acik_mi(), 6))


def kumanda_diyalog(yol):
    """Seç'in açtığı Windows dosya kutusuna (fare kullanmadan) yolu yazar, Aç'a basar."""
    t = time.time()
    while time.time() - t < 8:
        d = [h for h in pencereler() if win32gui.GetClassName(h) == "#32770" and win32gui.IsWindowVisible(h)]
        if d:
            ed = []
            win32gui.EnumChildWindows(d[0], lambda c, _: ed.append(c) if win32gui.GetClassName(c) == "Edit" else None, None)
            if not ed: return "edit yok"
            win32gui.SendMessage(ed[0], win32con.WM_SETTEXT, 0, yol); time.sleep(.3)
            win32gui.PostMessage(d[0], win32con.WM_COMMAND, 1, 0)  # IDOK
            return "tamam"
        time.sleep(.25)
    return "kutu açılmadı"


def kumanda_sayfa(out):
    out.mkdir(parents=True, exist_ok=True)
    global PORT
    PORT = 8801
    if kumanda_acik_mi() or subprocess.run(["tasklist", "/FI", "IMAGENAME eq kumanda.exe", "/NH"], capture_output=True, text=True).stdout.count("kumanda.exe"):
        raise SystemExit("8790'da çekirdek / kumanda.exe zaten açık: dokunulmuyor, deneme yapılmadı")
    # gerçek %APPDATA%\Kumanda (ve Store Python'un sanal kopyası): önce/sonra özet + yedek
    import hashlib
    gercek = [pathlib.Path(os.environ["APPDATA"]) / "Kumanda"] + list(pathlib.Path(os.environ["LOCALAPPDATA"], "Packages").glob("PythonSoftwareFoundation.Python.*/LocalCache/Roaming/Kumanda"))
    ozet = lambda: {str(f): hashlib.sha256(f.read_bytes()).hexdigest() for d in gercek if d.exists() for f in d.rglob("*") if f.is_file()}
    once = ozet()
    yedek = TMP / "_gercek_yedek"
    for d in gercek:
        if d.exists(): shutil.copytree(d, yedek / d.name / str(abs(hash(str(d)))), dirs_exist_ok=True)
    kt = pathlib.Path(tempfile.mkdtemp(prefix="helm-kumanda-"))
    # Ağ dinleyen exe kopyalanmaz (her yeni yol yeni güvenlik duvarı kuralı açar): target\release'ten çalışır,
    # yanındaki eylemler.txt(.yedek) sonda birebir geri yazılır.
    KM.update(dir=KUMANDA_EXE.parent, exe=KUMANDA_EXE, kt=kt)
    eskiler = {f: (f.read_bytes() if f.exists() else None) for f in (KM["dir"] / "eylemler.txt", KM["dir"] / "eylemler.txt.yedek")}
    (kt / "appdata").mkdir(); (kt / "bozuk").mkdir()
    shutil.copy2(r"C:\Windows\System32\where.exe", kt / "bozuk" / "kumanda.exe")  # --hub'ı bilmez, hemen hata koduyla çıkar
    (KM["dir"] / "eylemler.txt.yedek").unlink(missing_ok=True)
    (KM["dir"] / "eylemler.txt").write_text(KUMANDA_TXT, encoding="utf-8")
    os.environ.update(APPDATA=str(kt / "appdata"), KUMANDA_KURU="1")
    try:
        kumanda_senaryo(out)
    finally:
        if kumanda_acik_mi() and kendi("kumanda.exe"): kumanda_yerel("POST", "cik", {})  # yalnız bizim açtığımız çekirdek
        time.sleep(1)
        kumanda_bak("son: 8790 kapalı", not kumanda_acik_mi())
        kumanda_bak("son: kumanda.exe süreci yok", "kumanda.exe" not in subprocess.run(["tasklist", "/FI", "IMAGENAME eq kumanda.exe", "/NH"], capture_output=True, text=True).stdout)
        sonra = ozet()
        kumanda_bak("gerçek %APPDATA%\\Kumanda değişmedi", once == sonra, [k for k in set(once) | set(sonra) if once.get(k) != sonra.get(k)])
        yaz = sorted(str(f.relative_to(kt)) for f in kt.rglob("*") if f.is_file())
        log("yalıtık klasöre yazılanlar:", yaz)
        for f, b in eskiler.items():
            if b is None: f.unlink(missing_ok=True)
            else: f.write_bytes(b)
        log(f"SONUÇ: {KM['ok']} tamam, {KM['hata']} hata")
        shutil.rmtree(kt, ignore_errors=True)


def kumanda_senaryo(out):
    # 1) araç eksik, başlamadı
    p = kumanda_ac("koyu", exe=KM["kt"] / "yok" / "kumanda.exe")
    js("Helm.git('kumanda');1"); time.sleep(1.5)
    kumanda_bak("eksik: hal", js("document.querySelector('main[data-sayfa=kumanda]').dataset.hal") == "eksik")
    cek("kumanda-eksik-koyu", out)
    x_bas(); kutu("simdi"); bekle_bit(p)
    p = kumanda_ac("koyu", exe=KM["kt"] / "bozuk" / "kumanda.exe")
    kumanda_q("#km-bas"); time.sleep(3)
    kumanda_bak("başlamadı: hal hata", js("document.querySelector('main[data-sayfa=kumanda]').dataset.hal") == "hata", js("document.querySelector('.km-bos small')?.textContent"))
    cek("kumanda-baslamadi-koyu", out)
    x_bas(); kutu("simdi"); bekle_bit(p)

    # 2) kapalı → başlıyor → dinliyor
    p = kumanda_ac("koyu")
    kumanda_sayac()
    kumanda_bak("kapalı: hal", js("document.querySelector('main[data-sayfa=kumanda]').dataset.hal") == "kapali")
    kumanda_bak("kapalı: Eşleştir pasif", js("document.querySelector('#km-esle').disabled") is True)
    cek("kumanda-kapali-koyu", out)
    kumanda_q("#km-bas")
    time.sleep(.15); cek("kumanda-basliyor-koyu", out)
    kumanda_bak("başlat → dinliyor", kumanda_bekle(lambda: js("document.querySelector('main[data-sayfa=kumanda]').dataset.hal") == "canli", 12))
    time.sleep(1.5)
    s, d = kumanda_yerel("GET", "durum")
    kumanda_bak("açılışta kod yok (GET üretmez)", d.get("kod") == "" and js("document.querySelector('.km-hal').classList.contains('kod')") is False)
    kumanda_bak("PC adı/IP ekranda", js("document.querySelector('.km-ad').textContent") == d.get("ad") and d.get("ip", "") in js("document.querySelector('.km-ip').textContent"), (d.get("ad"), d.get("ip")))
    kumanda_bak("eylem kartı sayısı = dosya", js("document.querySelectorAll('.km-k[data-id]').length") == len(kumanda_dosya()))
    kumanda_bak("güç satırı 4", js("document.querySelectorAll('.km-g').length") == 4)
    kumanda_bak("Dosyalar açık (explorer)", js("document.querySelector('.km-k[data-id=dosyalar]').classList.contains('acik')") is True)
    cek("kumanda-bos-koyu", out)

    # 2b) ses / parlaklık / medya / güç tek sayaç (kuru çekirdek: hiçbir şey gerçekten değişmez)
    son = lambda n=4: kumanda_yerel("GET", "kayit")[1].get("satirlar", [])[-n:]
    ses = kumanda_yerel("GET", "ses")[1]
    kumanda_bak("ses kartı = çekirdek", js("document.querySelector('.km-kayd[data-k=ses]').getAttribute('aria-valuenow')") == str(ses.get("seviye")), ses)
    pr = kumanda_yerel("GET", "parlaklik")[1]
    pk = js("[document.querySelector('.km-kayd[data-k=isik]').getAttribute('aria-valuenow'),document.querySelector('.km-isik').classList.contains('yok')]")
    kumanda_bak("parlaklık kartı = çekirdek (değer ya da yok)", (pk[1] is True) if pr.get("seviye") is None else pk[0] == str(pr["seviye"]), (pr, pk))
    js("(()=>{const k=document.querySelector('.km-kayd[data-k=ses]');k.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowLeft',bubbles:true}));return 1})()"); time.sleep(.8)
    kumanda_bak("ses ← → istek (kayıtta)", any(f"ses {max(0, ses.get('seviye', 0) - 5)} | PC" in x for x in son()), son())
    md = kumanda_yerel("GET", "medya")[1]
    time.sleep(2.5)
    kumanda_bak("medya kartı = çekirdek (parça ya da boş)", js("document.querySelector('.km-pa').textContent") == (md.get("baslik") or "Medya"), (md, js("document.querySelector('.km-md').textContent")))
    # kayan sayı: her .km-n içinde en çok bir kalıcı (git olmayan) span; giden span gel sınıfını taşımaz
    ust = js("[...document.querySelectorAll('.km-n')].filter(n=>n.querySelectorAll('span:not(.git)').length>1||n.querySelector('span.git.gel')).map(n=>n.dataset.k)")
    kumanda_bak("sayılar üst üste binmiyor", ust == [], ust)
    kumanda_q(".km-kon [data-m=ileri]"); time.sleep(.6)
    kumanda_bak("medya ileri → istek", any("medya ileri | PC" in x for x in son()), son())
    kumanda_q(".km-g[data-id=yeniden]"); time.sleep(.8)
    kumanda_bak("yeniden: hemen istek, halka sayıyor", js("document.querySelector('.km-g[data-id=yeniden]').classList.contains('sayiyor')") is True and any("yeniden · bekliyor | PC" in x for x in son()), son())
    cek("kumanda-sayac-koyu", out)
    kumanda_q(".km-g[data-id=yeniden]"); time.sleep(.8)
    kumanda_bak("ikinci tık → /yerel/vazgec", any("yeniden · vazgeçildi | PC" in x for x in son()) and js("document.querySelector('.km-g.sayiyor')") is None, son())
    time.sleep(5)
    kumanda_bak("vazgeçilen uygulanmadı", not any("yeniden | uygulandı" in x for x in son(8)), son())

    # 3) eşleşme
    kumanda_q("#km-esle"); time.sleep(1.2)
    kod = js("document.querySelector('.km-rakam b').textContent").replace(" ", "")
    s, d = kumanda_yerel("GET", "durum")
    kumanda_bak("kod büyük ve çekirdekle aynı", len(kod) == 6 and kod == d.get("kod"), kod)
    time.sleep(2.5); cek("kumanda-kod-koyu", out)
    kalan = js("document.querySelector('[data-k=kalan]').dataset.v")
    kumanda_bak("geri sayım akıyor", int(kalan) < 60, kalan)
    e = kumanda_esles(kod)
    time.sleep(1.6); cek("kumanda-eslesti-koyu", out)
    kumanda_bak("eşleşince kod kayboldu", kumanda_bekle(lambda: js("document.querySelector('.km-hal').classList.contains('kod')") is False, 4))
    kumanda_bak("cihaz listede", js("[...document.querySelectorAll('.km-c b')].map(b=>b.textContent).join()") == "iPhone · Deneme")
    kumanda_tel("POST", "/calistir", {"id": "kilitle"}); time.sleep(2.5)
    kumanda_bak("son eylem satırda", "kilitle" in js("document.querySelector('.km-c small').textContent"), js("document.querySelector('.km-c small').textContent"))

    # 4) eylem ekle: dosya seçici → ad/süreç önerisi → kaydet
    yedek = KM["dir"] / "eylemler.txt.yedek"
    kumanda_q(".km-yeni"); time.sleep(.6)
    kumanda_q("#km-sec"); r = kumanda_diyalog(r"C:\Windows\notepad.exe"); time.sleep(1.2)
    kumanda_bak("dosya seçici: yol yazıldı", r == "tamam" and js("document.querySelector('#km-exe').value").lower() == r"c:\windows\notepad.exe", r)
    kumanda_bak("ad ve süreç önerildi", js("document.querySelector('#km-surec').value").lower() == "notepad.exe" and js("document.querySelector('#km-ad').value") != "", (js("document.querySelector('#km-ad').value"), js("document.querySelector('#km-surec').value")))
    if r != "tamam":  # kutu otomasyonu tutmazsa elle doldur, akış sürsün
        kumanda_yaz("#km-exe", r"C:\Windows\notepad.exe"); kumanda_yaz("#km-surec", "notepad.exe"); kumanda_yaz("#km-ad", "Notepad")
    js("document.querySelector('.km-ds [data-s=\"doc.text\"]').click();1")
    time.sleep(.4); cek("kumanda-duzenle-koyu", out)
    kumanda_q("#km-kay"); time.sleep(1.8)
    l = kumanda_dosya()
    nid = js("(()=>{const k=[...document.querySelectorAll('.km-k[data-id]')];return k[k.length-1].dataset.id})()")
    log("  yeni eylem id:", nid)
    kumanda_bak("ekle → dosyada", any(x.split("|")[0] == nid and x.split("|")[3].lower() == r"c:\windows\notepad.exe" and x.split("|")[5].lower() == "notepad.exe" for x in l), l[-1])
    kumanda_bak(".yedek bırakıldı (yorumlar içinde)", yedek.exists() and yedek.read_text(encoding="utf-8") == KUMANDA_TXT)
    kumanda_bak("ekle → ızgarada", js(f"!!document.querySelector('.km-k[data-id={nid}]')"))

    # 5) düzenle + dene (kuru → gerçek; çekirdek KUMANDA_KURU=1)
    kumanda_q(f".km-k[data-id={nid}]"); time.sleep(.6)
    kumanda_yaz("#km-ad", "Not Defteri"); js("document.querySelector('.km-ds [data-s=star]').click();1"); kumanda_q("#km-one")
    kumanda_q("#km-dene"); time.sleep(2)
    l = kumanda_dosya()
    kumanda_bak("düzenle (Dene önce kaydeder) → dosyada", any(x.startswith(f"{nid}|Not Defteri|star|") and x.endswith("|1") for x in l), [x for x in l if x.startswith(nid)])
    kumanda_bak("kuru: ne açılacak", js("document.querySelector('.km-dy b')?.textContent||''").lower().endswith("notepad.exe") and "Dosya var" in js("document.querySelector('.km-dd').textContent"))
    cek("kumanda-dene-koyu", out)
    kumanda_q("#km-calis"); time.sleep(1.5)
    kumanda_bak("gerçek çalıştır → Başladı / Öne geldi", any(m in js("document.querySelector('#km-calis').textContent") for m in ("Başladı", "Öne geldi")), js("document.querySelector('#km-calis').textContent"))
    s, k = kumanda_yerel("GET", "kayit")
    kumanda_bak("kayıtta '| PC'", any(f"{nid} | PC" in x for x in k.get("satirlar", [])[-3:]), k.get("satirlar", [])[-1:])
    kumanda_q("#km-dx"); time.sleep(.5)
    # bozuk alan (yerel denetim)
    kumanda_q(".km-yeni"); time.sleep(.5); kumanda_yaz("#km-ad", "a|b"); kumanda_q("#km-kay"); time.sleep(.6)
    kumanda_bak("bozuk alan satır içinde", js("document.querySelector('.km-duz .km-hata').hidden") is False and js("document.querySelector('#km-ad').classList.contains('hatali')"))
    cek("kumanda-alan-koyu", out)
    kumanda_q("#km-dx"); time.sleep(.5)

    # 6) sürükle sırala (DragEvent) + Alt+→
    once = [x.split("|")[0] for x in kumanda_dosya()]
    js("""(()=>{const izg=document.querySelector('.km-izg'),k=[...izg.querySelectorAll('.km-k[data-id]')],a=k[k.length-1],b=k[0],dt=new DataTransfer();
      a.dispatchEvent(new DragEvent('dragstart',{bubbles:true,dataTransfer:dt}));const r=b.getBoundingClientRect();
      b.dispatchEvent(new DragEvent('dragover',{bubbles:true,cancelable:true,dataTransfer:dt,clientX:r.left+4,clientY:r.top+4}));
      a.dispatchEvent(new DragEvent('dragend',{bubbles:true,dataTransfer:dt}));return 1})()"""); time.sleep(1.8)
    sonra = [x.split("|")[0] for x in kumanda_dosya()]
    kumanda_bak("sürükle → dosya sırası", sonra == [once[-1]] + once[:-1], sonra)
    kumanda_bak("ızgara dosyayla aynı sırada", js("[...document.querySelectorAll('.km-k[data-id]')].map(k=>k.dataset.id).join()") == ",".join(sonra))
    js("(()=>{const k=document.querySelector('.km-k[data-id]');k.focus();k.dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowRight',altKey:true,bubbles:true}));return 1})()"); time.sleep(1.8)
    s2 = [x.split("|")[0] for x in kumanda_dosya()]
    kumanda_bak("Alt+→ → dosya sırası", s2 == [sonra[1], sonra[0]] + sonra[2:], s2)

    # 7) hatalar: elle bozulmuş dosya (yinelenen id) → 400; şişmiş dosya → 413
    asil = (KM["dir"] / "eylemler.txt").read_text(encoding="utf-8")
    (KM["dir"] / "eylemler.txt").write_text(asil + "dosyalar|Dosyalar 2|folder|C:\\Windows\\explorer.exe||explorer.exe|\n", encoding="utf-8")
    time.sleep(6.5)
    js("""(()=>{const izg=document.querySelector('.km-izg'),k=[...izg.querySelectorAll('.km-k[data-id]')],a=k[1],b=k[0],dt=new DataTransfer();
      a.dispatchEvent(new DragEvent('dragstart',{bubbles:true,dataTransfer:dt}));const r=b.getBoundingClientRect();
      b.dispatchEvent(new DragEvent('dragover',{bubbles:true,cancelable:true,dataTransfer:dt,clientX:r.left+4,clientY:r.top+4}));
      a.dispatchEvent(new DragEvent('dragend',{bubbles:true,dataTransfer:dt}));return 1})()"""); time.sleep(1.8)
    kumanda_bak("400 satır içinde", js("document.querySelector('.km-ey>.km-hata').hidden") is False and "Geçersiz" in js("document.querySelector('.km-ey>.km-hata').textContent"), js("document.querySelector('.km-ey>.km-hata').textContent"))
    kumanda_bak("400 → dosya değişmedi", (KM["dir"] / "eylemler.txt").read_text(encoding="utf-8").startswith(asil))
    cek("kumanda-hata400-koyu", out)
    uzun = "".join(f"x{i}|Uzun eylem {i}|star|C:\\Windows\\System32\\{'a' * 90}.exe|{'b' * 40}|x{i}.exe|\n" for i in range(40))
    (KM["dir"] / "eylemler.txt").write_text(asil + uzun, encoding="utf-8")
    time.sleep(6.5)
    kumanda_bak("ölçü 8 KB üstünü gösterir", js("document.querySelector('#km-bayt').classList.contains('dolu')"), js("document.querySelector('#km-bayt').textContent"))
    js("""(()=>{const izg=document.querySelector('.km-izg'),k=[...izg.querySelectorAll('.km-k[data-id]')],a=k[1],b=k[0],dt=new DataTransfer();
      a.dispatchEvent(new DragEvent('dragstart',{bubbles:true,dataTransfer:dt}));const r=b.getBoundingClientRect();
      b.dispatchEvent(new DragEvent('dragover',{bubbles:true,cancelable:true,dataTransfer:dt,clientX:r.left+4,clientY:r.top+4}));
      a.dispatchEvent(new DragEvent('dragend',{bubbles:true,dataTransfer:dt}));return 1})()"""); time.sleep(1.8)
    kumanda_bak("413 satır içinde", "8 KB" in js("document.querySelector('.km-ey>.km-hata').textContent"), js("document.querySelector('.km-ey>.km-hata').textContent"))
    js("document.querySelector('.km-ey>.km-hata').scrollIntoView({block:'center'});1"); time.sleep(.4)
    cek("kumanda-hata413-koyu", out)
    (KM["dir"] / "eylemler.txt").write_text(asil, encoding="utf-8")
    js("document.querySelector('main[data-sayfa=kumanda] .govde').scrollTop=0;1"); time.sleep(6.5)

    # 8) sil (iki adım)
    kumanda_q(f".km-k[data-id={nid}]"); time.sleep(.5)
    kumanda_q("#km-sil"); time.sleep(.3)
    kumanda_bak("sil: ilk tık yalnız onay ister", any(x.startswith(f"{nid}|") for x in kumanda_dosya()))
    kumanda_q("#km-sil"); time.sleep(1.6)
    kumanda_bak("sil → dosyadan gitti", not any(x.startswith(f"{nid}|") for x in kumanda_dosya()))

    # 9) kayıt (açılır)
    kumanda_bak("kayıt kendiliğinden kapalı", js("document.querySelector('.km-kyt').open") is False)
    js("document.querySelector('.km-kyt').open=true;1"); time.sleep(1.2)
    kumanda_bak("kayıt satırları", js("document.querySelectorAll('.km-ks2').length") >= 2)
    js("document.querySelector('.km-kyt').scrollIntoView({block:'end'});1"); time.sleep(.4)
    cek("kumanda-kayit-koyu", out)
    js("document.querySelector('.km-kyt').open=false;document.querySelector('main[data-sayfa=kumanda] .govde').scrollTop=0;1"); time.sleep(.5)

    # 10) görünürlük: kumanda çağrıları
    a = js("KMC"); time.sleep(10); b = js("KMC"); kumanda_bak(f"görünür 10 sn: {b - a} çağrı (≤20)", 0 < b - a <= 20)
    js("Helm.git('goz');1"); time.sleep(1); a = js("KMC"); time.sleep(10); b = js("KMC"); kumanda_bak(f"başka sayfa 10 sn: {b - a} çağrı", b - a == 0)
    js("Helm.git('kumanda');1"); time.sleep(1.5)
    x_bas(); kutu("tepsi"); time.sleep(1); a = js("KMC"); time.sleep(10); b = js("KMC"); kumanda_bak(f"tepside 10 sn: {b - a} çağrı", b - a == 0)
    tepsi_tik(); time.sleep(2)
    ctypes.windll.user32.ShowWindow(ana(), 6); time.sleep(1); a = js("KMC"); time.sleep(8); b = js("KMC"); kumanda_bak(f"küçültülmüş 8 sn: {b - a} çağrı", b - a == 0)
    ctypes.windll.user32.ShowWindow(ana(), 9); time.sleep(2.5)

    # 11) kaldır (iki adım, satır içinde)
    kumanda_q(".km-kal"); time.sleep(.3)
    cek("kumanda-kaldir-koyu", out)
    kumanda_bak("kaldır: ilk tık onay", js("document.querySelector('.km-kal').classList.contains('onay')") and kumanda_tel("GET", "/durum")[0] == 200)
    kumanda_q(".km-kal"); time.sleep(1.5)
    kumanda_bak("kaldır → listeden gitti", js("document.querySelectorAll('.km-c').length") == 0)
    kumanda_bak("kaldırılan cihaz 401", kumanda_tel("GET", "/durum")[0] == 401)

    # 12) çekirdek dışarıdan kapanınca "kapalı"
    kumanda_yerel("POST", "cik", {})
    kumanda_bak("çekirdek gidince kapalı", kumanda_bekle(lambda: js("document.querySelector('main[data-sayfa=kumanda]').dataset.hal") == "kapali", 6))
    kumanda_kapat(p)

    # 13) tam ekranlar: koyu/açık × geniş/dar (cihazlı, kodlu, düzenleyici)
    for tema in ("koyu", "acik"):
        for w, h, ek in ((1280, 800, ""), (820, 560, "-dar")):
            p = kumanda_ac(tema, w, h)
            js("Helm.git('kumanda');1")
            kumanda_bak(f"{tema}{ek}: başladı", kumanda_baslat_bekle())
            for c in kumanda_yerel("GET", "durum")[1].get("cihazlar", []):  # önceki turun cihazı
                kumanda_yerel("POST", "kaldir", {"id": c["id"]})
            kumanda_q("#km-esle"); time.sleep(1.2)
            kumanda_esles(js("document.querySelector('.km-rakam b').textContent").replace(" ", ""), "iPhone 16 · Deneme")
            kumanda_tel("POST", "/calistir", {"id": "anydesk"}); time.sleep(4.5)
            cek(f"kumanda-{tema}{ek}", out)
            kumanda_q("#km-esle"); time.sleep(3.2); cek(f"kumanda-kod-{tema}{ek}", out)
            kumanda_q(".km-k[data-id=claude]"); time.sleep(.8); cek(f"kumanda-duzenle-{tema}{ek}", out)
            kumanda_q("#km-dx"); time.sleep(.4)
            ta = js("[...document.querySelectorAll('[data-sayfa=kumanda] *')].filter(e=>e.scrollWidth>e.clientWidth+1&&getComputedStyle(e).overflowX==='visible'&&e.clientWidth>0).map(e=>e.tagName+'.'+(e.className.baseVal??e.className)).join(' ')")
            log(f"  taşan öğe ({tema}{ek}):", ta)
            kumanda_kapat(p)


# ---------------------------------------------------------------- kumanda son

# ---------------------------------------------------------------- uçtan uca, gerçek kip (B5)
# py -3.13 tasarim/helm/helm_dene.py uc [cikti]
# Deneme kipi DEĞİL: yalıtık kopya, GOZ_PORT 8805 (Bonjour yok), açılış API işleri ve dışa aktarım kapalı. Kumanda: gerçek
# uygulama\kumanda.exe, yalıtık APPDATA, KUMANDA_KURU=1. Flux ve Odak gerçek exe (Odak ODAK_H264 dosyasından akar).
# JS: kopyadaki koşturucu 8806'da yalnız 127.0.0.1'e helm.js() açar (gerçek kipte /deneme/js yok).
UC = r'''import http.server, json, sys, threading, time
sys.argv = [sys.argv[0]]
import goz, helm
goz.acilis_isleri = lambda: None      # açılışta ücretli API işi yok
goz.aktar_yaz = lambda: None; goz.kaydet = lambda m: None

class H(http.server.BaseHTTPRequestHandler):
    def do_POST(self):
        kod = self.rfile.read(int(self.headers.get("Content-Length") or 0)).decode("utf-8")
        b = json.dumps({"sonuc": helm.js(kod)}).encode()
        self.send_response(200); self.send_header("Content-Length", str(len(b))); self.end_headers(); self.wfile.write(b)
    def log_message(self, *a): pass

threading.Thread(target=http.server.ThreadingHTTPServer(("127.0.0.1", %d), H).serve_forever, daemon=True).start()
threading.Thread(target=lambda: (time.sleep(4), goz.WHISPER._baslat()), daemon=True).start()  # Whisper da kapanışta ölmeli
helm.main()
'''
JSP = [0]


def uc_sec(kod):
    return js(f"(()=>{{const e=document.querySelector({json.dumps(kod)});return e?e.textContent.trim():null}})()")


def uc_ac(out):
    p = ac(betik="uc_kos.py", deneme=False, arg=[])
    t = time.time()
    hal = lambda: js("document.querySelector('main[data-sayfa=kumanda]')?.dataset.hal||''")
    js("Helm.git('kumanda');1")
    log("  Kumanda kendiliğinden 'canli':", ekran_bekle(lambda: hal() == "canli", 15), "sn |", uc_sec("main[data-sayfa=kumanda] .sbas small"))
    return p


def uc_araclar(out, cekim=True):
    js("document.querySelector('#km-esle').click();1")
    log("  Eşleştir → kod:", ekran_bekle(lambda: js("document.querySelector('main[data-sayfa=kumanda]').classList.contains('kodlu')"), 5), "sn",
        "| çekirdekteki kod:", kumanda_yerel("GET", "durum")[1].get("kod"))
    if cekim: cek("uc-kumanda-kod", out)
    js("Helm.git('ekran');1"); time.sleep(1)
    js("document.querySelector('.sayfa[data-sayfa=ekran] [data-e=ac]').click();1")
    log("  İkinci ekran Aç → Flux:", ekran_bekle(lambda: bool(kendi("Flux.exe")), 8), "sn |",
        ekran_bekle(lambda: json.loads(js(EKRAN_D))["asama"] == "bekliyor", 10), "sn", json.loads(js(EKRAN_D))["dmet"])
    if cekim: cek("uc-ekran-bekliyor", out)
    js("Helm.git('kamera');1"); time.sleep(1)
    kamera_tik(".acb")
    log("  Kamera Aç → kare:", kamera_bekle(lambda: kamera_d()["kare"], 15), "sn |", {k: v for k, v in kamera_d().items() if k in ("a", "fps", "mbps")})
    if cekim: time.sleep(1.5); cek("uc-kamera-canli", out)


def uc_izle(p):
    c = [(pid, ad) for pid, ad in cocuklar(p.pid) if not ad.lower().startswith(("msedgewebview2", "conhost"))]
    log("  izlenen süreçler:", sorted({ad for _, ad in c}))
    return c + [(p.pid, "python (Helm)")]


def uc_bitti_mi(izl, sn=6):
    t0 = time.time()
    while time.time() - t0 < sn:
        if not any(yasiyor(x) for x, _ in izl): return round(time.time() - t0, 2), []
        time.sleep(.05)
    return None, [(x, a) for x, a in izl if yasiyor(x)]


def uc(out):
    global PORT
    out.mkdir(parents=True, exist_ok=True)
    PORT, JSP[0] = 8805, 8806
    if kumanda_acik_mi() or kamera_surec("kumanda.exe") or ekran_fluxlar() or kamera_surec("Odak.exe") or kamera_surec("telkam-host.exe"):
        raise SystemExit("Kumanda/Flux/Odak zaten açık: dokunulmuyor, deneme yapılmadı")
    ad = pathlib.Path(tempfile.mkdtemp(prefix="helm-uc-appdata-"))
    os.environ.update(APPDATA=str(ad), KUMANDA_KURU="1", ODAK_H264=KAMERA_H264)
    os.environ.pop("HELM_KUMANDA", None)
    isaret = pathlib.Path(os.environ["TEMP"]) / "flux.canli"
    try:
        kur(1280, 800, sayfa="goz")
        (TMP / "uc_kos.py").write_text(UC % JSP[0], encoding="utf-8")
        p = uc_ac(out)
        uc_araclar(out)
        log("1 X →", x_bas(), "| başlık:", uc_sec(".kapanis #kpb"), "| alt:", uc_sec(".kapanis p"))
        cek("uc-kapanis-kutusu", out)
        hl = pencereler(); izl = uc_izle(p)
        kutu("tepsi"); hl = pencereler()  # tepsi simgesinin gizli penceresi ilk küçültmede kurulur
        a = js("Helm.cagri"); time.sleep(30); b = js("Helm.cagri")
        log("2 tepside 30 sn:", b - a, "köprü çağrısı | yaşayan:", sum(yasiyor(x) for x, _ in izl), "/", len(izl), "| tepsi simgesi:", bool(simge(hl)))
        log("3 geri:", tepsi_tik(), "görünür", bool(win32gui.IsWindowVisible(ana())), "| Kamera kare:", kamera_d()["kare"])
        log("4 X →", x_bas(), uc_sec(".kapanis #kpb")); izl = uc_izle(p); hl = pencereler()
        kutu("simdi")
        sure, kalan = uc_bitti_mi(izl)
        log("4 Tamamen kapat → hepsi yok:", sure, "sn | kalan:", kalan, "| hayalet simge:", simge(hl), "| flux.canli:", isaret.exists(),
            "| Helm kodu:", p.poll())
        # aynı senaryo, python zorla öldürülür
        p = uc_ac(out); uc_araclar(out, cekim=False); izl = uc_izle(p)
        hl = pencereler()
        subprocess.run(["powershell", "-NoProfile", "-Command", f"Stop-Process -Id {p.pid} -Force"])
        sure, kalan = uc_bitti_mi(izl)
        log("5 python zorla öldürüldü → hepsi yok:", sure, "sn | kalan:", kalan, "| flux.canli:", isaret.exists())
        time.sleep(1); log("  (tepsi simgesi Explorer'da kalır mı: pencere yok olduğundan Explorer fare geçince siler)", simge(hl))
    finally:
        for a_ in ("Flux.exe", "Odak.exe", "telkam-host.exe", "kumanda.exe", "ffmpeg.exe"):
            for pid in kendi(a_): subprocess.run(["taskkill", "/F", "/PID", str(pid)], capture_output=True)
        shutil.rmtree(ad, ignore_errors=True)


if __name__ == "__main__":  # içe alınınca (eleştirmen sürücüleri) hiçbir şey çalışmaz, TMP silinmez
    try:
        ne = sys.argv[1] if len(sys.argv) > 1 else "ekran"
        out = pathlib.Path(sys.argv[2]).resolve() if len(sys.argv) > 2 and not sys.argv[2].startswith("--") else GOZ / "tasarim" / "helm" / "ekran"
        if ne == "ekran": ekran(out)
        elif ne == "goz": goz_sekmeleri(out)
        elif ne == "tepsi":
            if "--goz" in sys.argv: AD[0] = "Göz"
            tepsi("goz.py" if "--goz" in sys.argv else "helm.py")
        elif ne == "bosta": bosta()
        elif ne == "omur": omur()
        elif ne == "kumanda": kumanda_sayfa(pathlib.Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else GOZ / "tasarim" / "helm" / "ekran" / "kumanda")
        elif ne == "kamera": kamera_sayfa(pathlib.Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else GOZ / "tasarim" / "helm" / "ekran" / "kamera")
        elif ne == "uc": uc(out if len(sys.argv) > 2 else GOZ / "tasarim" / "helm" / "ekran" / "son")
        elif ne == "ekran-sayfa": ekran_sayfa(pathlib.Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else GOZ / "tasarim" / "helm" / "ekran" / "ekran-sayfa")
    finally:

        for pid in TUM:
            subprocess.run(["taskkill", "/F", "/T", "/PID", str(pid)], capture_output=True)
        time.sleep(1)
        shutil.rmtree(TMP, ignore_errors=True)
        log("geçici klasör silindi:", not TMP.exists())
