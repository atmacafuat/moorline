"""Gerçek Göz penceresini yalıtık kopyada (--deneme, port 8799) açar, sürer, ekran görüntüsü alır, kapatır.
Gerçek goz/ klasörüne yazmaz. Kullanım: py -3 pencere_dene.py <cikti_klasoru>"""
import ctypes, json, os, pathlib, shutil, subprocess, sys, tempfile, time, urllib.request, uuid
import win32api, win32clipboard, win32con, win32gui
from PIL import ImageGrab

ctypes.windll.user32.SetProcessDPIAware()
GOZ = pathlib.Path(__file__).resolve().parents[1]  # pc/
OUT = pathlib.Path(sys.argv[1]).resolve(); OUT.mkdir(parents=True, exist_ok=True)
TMP = pathlib.Path(tempfile.mkdtemp(prefix="goz-deneme-"))
PORT = 8799
LOG = []


def kur():
    for f in ("goz.py", "arayuz.html", "goz.ico"):
        shutil.copy(GOZ / f, TMP / f)
    shutil.copytree(GOZ / "ios" / "Goz" / "Fontlar", TMP / "ios" / "Goz" / "Fontlar")
    ornek = sorted(d for d in (GOZ / "ilham").glob("*/") if (d / "kare1.jpg").exists() and (d / "not.md").exists())[-8:]
    for d in ornek:  # kopya: gerçek ilham/'e dokunulmaz
        shutil.copytree(d, TMP / "ilham" / d.name)
    (TMP / "profil.md").write_text("# Zevk profili (deneme)\n\n## Örüntüler\n- **Kodla animasyon** — deneme\n", encoding="utf-8")
    (TMP / "isler.md").write_text("# İşler\n\n## Genel\n", encoding="utf-8")
    (TMP / "ayar.json").write_text(json.dumps({"pencere": {"x": 60, "y": 40, "w": 1280, "h": 800, "max": False}, "sekme": "inc"}), encoding="utf-8")
    LOG.append(f"kopya: {TMP} ({len(ornek)} örnek inceleme)")


def ac(tema="koyu"):
    env = {**os.environ, "GOZ_PORT": str(PORT), "GOZ_DENEME": "1", "GOZ_DENEME_SN": "1.5", "GOZ_TEMA": tema}
    env.pop("CLAUDE_KREDI_API_KEY", None)
    p = subprocess.Popen([sys.executable, str(TMP / "goz.py"), "--deneme"], cwd=TMP, env=env)
    PID[0] = p.pid
    for _ in range(80):
        h = pencere()
        if h and win32gui.IsWindowVisible(h):
            time.sleep(3.5)  # arayüz + ilk durum
            return p
        time.sleep(.5)
    raise SystemExit("pencere açılmadı")


import win32process
PID = [0]


def pencere():
    bul = []
    def f(h, _):
        if win32gui.IsWindowVisible(h) and win32gui.GetWindowText(h).startswith("Göz") and win32process.GetWindowThreadProcessId(h)[1] == PID[0]:
            bul.append(h)
    win32gui.EnumWindows(f, None)
    return bul[0] if bul else None


def one():
    h = pencere()
    u = ctypes.windll.user32
    u.ShowWindow(h, 9)
    win32api.keybd_event(0x12, 0, 0, 0)  # Alt: Windows'un odak kısıtını aş
    u.SetForegroundWindow(h); u.BringWindowToTop(h)
    win32api.keybd_event(0x12, 0, 2, 0)
    time.sleep(.4)
    return h


def cek(ad):
    import win32ui
    from PIL import Image
    h = pencere()
    r = win32gui.GetWindowRect(h); w, hh = r[2] - r[0], r[3] - r[1]
    dc = win32gui.GetWindowDC(h); m = win32ui.CreateDCFromHandle(dc); c = m.CreateCompatibleDC()
    bm = win32ui.CreateBitmap(); bm.CreateCompatibleBitmap(m, w, hh); c.SelectObject(bm)
    ctypes.windll.user32.PrintWindow(h, c.GetSafeHdc(), 2)  # PW_RENDERFULLCONTENT
    bi = bm.GetInfo(); Image.frombuffer("RGB", (bi["bmWidth"], bi["bmHeight"]), bm.GetBitmapBits(True), "raw", "BGRX", 0, 1).save(OUT / f"{ad}.png")
    win32gui.DeleteObject(bm.GetHandle()); c.DeleteDC(); m.DeleteDC(); win32gui.ReleaseDC(h, dc)
    LOG.append(f"{ad}: başlık='{win32gui.GetWindowText(h)}' boyut={r[2]-r[0]}x{r[3]-r[1]} konum={r[0]},{r[1]}")


def js(kod):
    q = urllib.request.Request(f"http://127.0.0.1:{PORT}/deneme/js", kod.encode(), method="POST")
    return json.loads(urllib.request.urlopen(q, timeout=10).read())["sonuc"]


def yapistir(metin):  # klavye yerine pencerenin kendi yapıştırma yolu (linkGonder): sistem penceresi odak çalmasın
    return js(f"linkGonder({json.dumps(metin)});1")


def _eski_yapistir(metin):
    win32clipboard.OpenClipboard(); win32clipboard.EmptyClipboard(); win32clipboard.SetClipboardText(metin, win32con.CF_UNICODETEXT); win32clipboard.CloseClipboard()
    h = one()
    r = win32gui.GetWindowRect(h)  # link kutusunun dışına (ızgara boşluğu) tıkla ki yapıştırma belgeye gitsin
    win32api.SetCursorPos((r[0] + 320, r[1] + 620))  # güvenlik penceresinin (ekran ortası) dışında; win32api.mouse_event(2, 0, 0); win32api.mouse_event(4, 0, 0); time.sleep(.2)
    win32api.keybd_event(0x11, 0, 0, 0); win32api.keybd_event(0x56, 0, 0, 0); win32api.keybd_event(0x56, 0, 2, 0); win32api.keybd_event(0x11, 0, 2, 0)


def oge(url, parti="", toplam=0):
    q = urllib.request.Request(f"http://127.0.0.1:{PORT}/oge", url.encode(), method="POST",
                               headers={"X-Id": str(uuid.uuid4()), "X-Tur": "link", "X-Kaynak": "telefon", "X-Parti": parti, "X-Toplam": str(toplam)})
    return urllib.request.urlopen(q, timeout=10).status


def basliklar(sn):
    goren = []
    for _ in range(int(sn / .25)):
        t = win32gui.GetWindowText(pencere() or 0)
        if t not in goren:
            goren.append(t)
        time.sleep(.25)
    return goren


try:
    kur()
    p = ac("koyu")
    cek("01-acilis-1280x800-koyu")
    yapistir("https://ornek.test/video/bir")
    time.sleep(1.0); cek("02-yapistir-sirada")
    time.sleep(1.6); cek("03-asama-dinleniyor")
    time.sleep(4.0); cek("04-hazir-kart")
    parti = str(uuid.uuid4())
    for i in range(5):
        oge(f"https://ornek.test/parti/{i}", parti, 5); time.sleep(.3)
    time.sleep(1.0); cek("05-parti5-geldi")
    LOG.append("parti başlıkları: " + " | ".join(basliklar(14)))
    cek("06-parti5-bitti")
    yapistir("https://ornek.test/video/bir")
    time.sleep(.6); cek("07-ayni-link")
    LOG.append("aynı link bildirimi: " + str(js("[...document.querySelectorAll('.tost .t')].map(x=>x.textContent).join(' | ')")))
    oge("https://ornek.test/hata/yok")
    time.sleep(3); cek("08-hata")
    for i in range(3):
        oge(f"https://ornek.test/kapanis/{i}")
    time.sleep(1.0)
    win32gui.PostMessage(pencere(), win32con.WM_CLOSE, 0, 0)
    time.sleep(1.2); cek("09-kapanis-uyari")
    LOG.append("kapanış diyaloğu: " + str(js("document.querySelector('.kapanis b')?.textContent||'yok'")))
    js("document.querySelector('.kapanis [data-m=bitince]').click();1")
    t0 = time.time()
    try:
        p.wait(timeout=40); LOG.append(f"Bitince kapat: süreç {time.time()-t0:.1f} sn sonra kapandı (kod {p.returncode})")
    except subprocess.TimeoutExpired:
        LOG.append("Bitince kapat: 40 sn'de kapanmadı"); p.kill()
    ayar = json.loads((TMP / "ayar.json").read_text(encoding="utf-8"))
    LOG.append(f"kapanışta ayar.json pencere={ayar.get('pencere')} sekme={ayar.get('sekme')}")
    # açık tema + 820x560 + kaldığı yerden
    ayar["pencere"] = {"x": 120, "y": 90, "w": 820, "h": 560, "max": False}; ayar["sekme"] = "sira"
    (TMP / "ayar.json").write_text(json.dumps(ayar), encoding="utf-8")
    p = ac("acik")
    cek("10-acik-820x560-sekme-sira")
    LOG.append("açılış sekmesi: " + str(js("document.querySelector('.nv.sel')?.dataset.v")) + " tema: " + str(js("document.documentElement.dataset.tema")))
    js("sekme('inc');1"); time.sleep(.8); cek("11-acik-820x560-incelemeler")
    win32gui.PostMessage(pencere(), win32con.WM_CLOSE, 0, 0)
    p.wait(timeout=20)
    LOG.append(f"ikinci kapanış: kod {p.returncode}")
    LOG.append("sunucu.log sonu:\n" + "\n".join((TMP / "sunucu.log").read_text(encoding="utf-8", errors="replace").splitlines()[-25:]))
finally:
    for _ in range(3):
        h = pencere()
        if not h:
            break
        win32gui.PostMessage(h, win32con.WM_CLOSE, 0, 0); time.sleep(1)
    subprocess.run(["taskkill", "/F", "/T", "/PID", str(PID[0])], capture_output=True) if PID[0] else None
    (OUT / "gunluk.txt").write_text("\n".join(LOG), encoding="utf-8")
    print("\n".join(LOG))
    time.sleep(1)
    shutil.rmtree(TMP, ignore_errors=True)
    print("geçici klasör silindi:", not TMP.exists())
