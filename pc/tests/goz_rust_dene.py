"""D4/P1: gerçek exe, geçici veri, deneme kipi; ağ/model üretimi ve pencere yok.

MOORLINE_EXE mutlak yol. Python yan süreci özellikle bulunmayan yola ayarlanır:
Göz tek başına Rust'ta çalışmalı. ACL kapısı sandbox dışında şef tarafından koşulur.
MOORLINE_UYUM_KOPYA verilirse yalnız bu kopyadan salt okuma uyumu da sınanır.
"""
import ctypes
import hashlib
import http.client
import json
import os
from pathlib import Path
import shutil
import socket
import ssl
import subprocess
import sys
import tempfile
import time
from urllib.parse import parse_qs, urlsplit
import uuid

sys.stdout.reconfigure(encoding="utf-8")
TMP = Path(tempfile.mkdtemp(prefix="goz-rust-p1-"))
EXE = str(Path(os.environ["MOORLINE_EXE"]).resolve())


def bos_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


GP, YP = bos_port(), bos_port()
while GP == YP:
    YP = bos_port()
os.environ.update(MOORLINE_VERI=str(TMP / "veri"), APPDATA=str(TMP / "appdata"),
                  GOZ_DENEME="1", GOZ_DENEME_SN=".12", GOZ_PORT=str(GP), GOZ_YEREL_PORT=str(YP))
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import goz, guven  # noqa: E402

SONUC = []
J = {"X-Yerel-Jeton": guven.yerel_jeton()}
ORTAM = os.environ | dict(MOORLINE_PENCERESIZ="1", MOORLINE_PY=str(TMP / "python-yok.exe"))
exe = None


def bak(ad, kosul):
    SONUC.append(bool(kosul))
    print(("GEÇTİ " if kosul else "KALDI ") + ad, flush=True)
    assert kosul, ad


def istek(yontem, yol, body=None, h=None, telefon=False):
    if isinstance(body, dict):
        body = json.dumps(body, ensure_ascii=False).encode()
    if telefon:
        ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        ctx.check_hostname, ctx.verify_mode = False, ssl.CERT_NONE
        c = http.client.HTTPSConnection("127.0.0.1", GP, context=ctx, timeout=15)
        c.connect()
        assert hashlib.sha256(c.sock.getpeercert(binary_form=True)).hexdigest() == guven.parmak_izi()
    else:
        c = http.client.HTTPConnection("127.0.0.1", YP, timeout=15)
    c.request(yontem, yol, body, h or {})
    r = c.getresponse()
    b = r.read()
    c.close()
    try:
        return r.status, json.loads(b or b"{}")
    except ValueError:
        return r.status, b


def kopru(yol, *args):
    kod, v = istek("POST", "/deneme/kopru", {"yol": yol, "args": args}, J)
    assert kod == 200 and "h" not in v, v
    return v["r"]


def bekle(f, sn=20):
    son = time.monotonic() + sn
    while time.monotonic() < son:
        try:
            if f():
                return True
        except (OSError, http.client.HTTPException):
            pass
        time.sleep(.05)
    return False


def oge(u, h=None, telefon=False, parti="P1"):
    oid = str(uuid.uuid4())
    h = (h or J) | {"X-Id": oid, "X-Tur": "link", "X-Parti": parti, "X-Toplam": "3"}
    assert istek("POST", "/oge", u.encode(), h, telefon)[0] == 200
    return oid


def cpu_suresi(pid):
    from ctypes import wintypes
    k = ctypes.windll.kernel32
    k.OpenProcess.restype = wintypes.HANDLE
    k.CloseHandle.argtypes = [wintypes.HANDLE]
    k.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
    h = k.OpenProcess(0x1000, False, pid)
    assert h
    a, b, c, d = [wintypes.FILETIME() for _ in range(4)]
    try:
        assert k.GetProcessTimes(h, ctypes.byref(a), ctypes.byref(b), ctypes.byref(c), ctypes.byref(d))
        return ((c.dwHighDateTime << 32) + c.dwLowDateTime + (d.dwHighDateTime << 32) + d.dwLowDateTime) / 1e7
    finally:
        k.CloseHandle(h)


try:
    exe = subprocess.Popen([EXE], env=ORTAM, creationflags=subprocess.CREATE_NO_WINDOW)
    bak("Python olmadan Göz başlar", bekle(lambda: (TMP / "veri/guven/pc.crt").exists()))
    bak("native köprü hazır", bekle(lambda: kopru("goz.mesgul") == 0))
    bak("kimliksiz oge 401", istek("POST", "/oge", b"https://example.org", {}, True)[0] == 401)
    qr = kopru("goz.eslestirme_ac")
    sir = parse_qs(urlsplit(qr["metin"]).query)["s"][0]
    kod, c = istek("POST", "/eslestir", {"sir": sir, "ad": "P1 telefon"}, telefon=True)
    assert kod == 200
    bearer = {"Authorization": "Bearer " + c["jeton"]}
    bak("onaysız oge 403", istek("POST", "/oge", b"https://example.org", bearer, True)[0] == 403)
    kopru("goz.cihaz_onayla", c["cihaz"])
    kopru("goz.sira_eylem", "duraklat")
    ids = [oge("https://example.org/1", bearer, True), oge("https://example.org/2", bearer, True),
           oge("https://example.org/3", J | {"Origin": "chrome-extension://p1"})]
    l = kopru("goz.partiler")
    bak("üç öğe tek karışık parti", len(l) == 1 and l[0]["toplam"] == 3 and l[0]["kaynak"] == "karisik")
    v = kopru("goz.canli")
    bak("canlı sıra ve duraklatma", v["duraklatildi"] and len(v["bekleyenler"]) == 3)
    kopru("goz.sira_eylem", "devam")
    bak("üç inceleme hazır", bekle(lambda: len(kopru("goz.incelemeler")) == 3 and kopru("goz.mesgul") == 0))
    l = kopru("goz.incelemeler")
    bak("alanlar ve okunmamış", all(i["yeni"] and i["parti"] == "P1" and i["sorular"] == [] for i in l))
    bak("parti tamamlandı", kopru("goz.partiler")[0]["bitti"])
    iid = l[0]["id"]
    bak("görüldü", kopru("goz.goruldu", [iid]) and not next(i for i in kopru("goz.incelemeler") if i["id"] == iid)["yeni"])
    bak("gizle", kopru("goz.gizle", iid) and next(i for i in kopru("goz.incelemeler") if i["id"] == iid)["gizli"])
    bak("HTTP gizleneni süzer", len(istek("GET", "/incelemeler", h=J)[1]["incelemeler"]) == 2)
    bak("inceleme sil", kopru("goz.inceleme_sil", iid) and len(kopru("goz.incelemeler")) == 2)
    for p in ["/kare/../profil.md/1", "/kare/%2e%2e/1", "/kare/C:/1", "/kare/20261123-120000/11"]:
        bak("kare kaçışı " + p, istek("GET", p, h=J)[0] in (403, 404))
    bak("is ekle", kopru("goz.is_ekle", "Genel", "Türkçe işi dene", l[1]["id"]))
    isler = kopru("goz.isler")["isler"]
    bak("Python işler okuyucusu eşit", isler == goz.isler())
    i = isler[0]
    asli = goz.ISLER
    ref = TMP / "referans-isler.md"
    goz.ISLER = ref
    goz.is_ekle("Genel", "Türkçe işi dene", l[1]["id"], iid=i["id"], tarih=i["tarih"])
    bak("iş dosya biçimi eşit", ref.read_bytes() == asli.read_bytes())
    bak("is işaretle", kopru("goz.is_isaretle", i["id"], True))
    goz.is_isaretle(i["id"], True)
    bak("işaretleme biçimi eşit", ref.read_bytes() == asli.read_bytes())
    bak("is düzenle", kopru("goz.is_duzenle", i["id"], "Yeni metin", "Genel"))
    goz.is_duzenle(i["id"], "Yeni metin", "Genel")
    bak("düzenleme biçimi eşit", ref.read_bytes() == asli.read_bytes())
    goz.ISLER = asli
    kopru("goz.sira_eylem", "duraklat")
    oid = oge("https://example.org/iptal", parti="iptal")
    bak("bekleyen iptal", kopru("goz.iptal", oid))
    bak("iptal sıradan çıkar", all(i["oid"] != oid for i in kopru("goz.canli")["bekleyenler"]))
    kopru("goz.sira_eylem", "devam")
    oge("https://example.org/hata", parti="hata")
    bak("kalıcı hata", bekle(lambda: bool(kopru("goz.hatalar"))))
    h = kopru("goz.hatalar")[0]
    bak("hata tekrar", kopru("goz.hata_tekrar", h["id"]))
    bak("tekrar tamamlanır", bekle(lambda: kopru("goz.mesgul") == 0))
    # Boşta kaynağı yalnız ölç: HTTP yoklaması ölçümün dışında.
    cpu = cpu_suresi(exe.pid)
    time.sleep(30)
    delta = cpu_suresi(exe.pid) - cpu
    print(f"CPU_30SN_ARTIS={delta:.6f} saniye", flush=True)
    bak("boşta CPU ~0", delta < .25)
    kopru("goz.sira_eylem", "duraklat")
    oge("https://example.org/bitince", parti="bitince")
    assert kopru("goz.mesgul") > 0
    kopru("helm.kapat", "bitince")
    time.sleep(.3)
    bak("iş varken bitince kapat bekler", exe.poll() is None)
    kopru("goz.sira_eylem", "devam")
    exe.wait(15)
    bak("iş bitince kapanır", exe.returncode == 0)
    copy = os.environ.get("MOORLINE_UYUM_KOPYA")
    if copy:
        # Verilen kopyayı dahi değiştirme: başlatma bakımı yalnız bu ikinci kopyada.
        copy = Path(copy).resolve()
        uyum = TMP / "uyum-veri"
        uyum.mkdir()
        for ad in ("ilham", "isler.md", "profil.md", "partiler.json"):
            p = copy / ad
            if p.is_dir():
                shutil.copytree(p, uyum / ad)
            elif p.is_file():
                shutil.copyfile(p, uyum / ad)
        adet = len(list(uyum.glob("ilham/*/not.md")))
        assert adet > 0, "Uyum kopyası boş: gerçek veri uyumu kanıtlanamaz"
        GP, YP = bos_port(), bos_port()
        while GP == YP:
            YP = bos_port()
        env = ORTAM | dict(MOORLINE_VERI=str(uyum), GOZ_PORT=str(GP), GOZ_YEREL_PORT=str(YP))
        exe = subprocess.Popen([EXE], env=env, creationflags=subprocess.CREATE_NO_WINDOW)
        bak("kopya okuyucu başlar", bekle(lambda: (uyum / "guven/yerel.jeton").is_file()))
        J = {"X-Yerel-Jeton": (uyum / "guven/yerel.jeton").read_text(encoding="ascii").strip()}
        bak("kopya köprüsü hazır", bekle(lambda: kopru("goz.mesgul") == 0))
        rust = [kopru(y) for y in ("goz.incelemeler", "goz.isler", "goz.profil", "goz.partiler")]
        kod = "import json,goz; print(json.dumps([goz.incelemeler(),goz.Kopru().isler(),goz.profil(),goz.partiler_son()],ensure_ascii=False))"
        ref = subprocess.run([sys.executable, "-c", kod], env=env | {"PYTHONIOENCODING": "utf-8"},
                             cwd=str(Path(__file__).resolve().parents[1]), capture_output=True,
                             encoding="utf-8", timeout=20, creationflags=subprocess.CREATE_NO_WINDOW)
        assert ref.returncode == 0, ref.stderr
        python = json.loads(ref.stdout)
        for n, ad in enumerate(("incelemeler", "isler", "profil", "partiler")):
            bak(f"gerçek kopya JSON eşitliği: {ad} ({adet} inceleme)", rust[n] == python[n])
        try:
            kopru("helm.kapat", "simdi")
        except (OSError, http.client.HTTPException):
            pass
        exe.wait(15)
    else:
        print("ERTELENDİ gerçek veri uyumu: MOORLINE_UYUM_KOPYA verilmedi", flush=True)
    print(f"SONUÇ {sum(SONUC)}/{len(SONUC)}", flush=True)
finally:
    if exe and exe.poll() is None:
        subprocess.run(["taskkill", "/T", "/F", "/PID", str(exe.pid)], capture_output=True,
                       creationflags=subprocess.CREATE_NO_WINDOW)
        exe.wait(5)
