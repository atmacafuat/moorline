"""Gerçek %APPDATA%\\Moorline\\guven'in KOPYASIYLA Rust sunucusu: eşleşmiş telefon yeniden eşleşmeden tanınır mı.
Asıl klasöre yazılmaz. Ekransız (MOORLINE_PENCERESIZ), deneme portları 8851/8852."""
import hashlib, http.client, json, os, shutil, socket, ssl, subprocess, sys, tempfile, time
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
ASIL = Path(os.environ["APPDATA"]) / "Moorline"
T = Path(tempfile.mkdtemp(prefix="gercek-kopya-"))
shutil.copytree(ASIL / "guven", T / "guven")
if (ASIL / "ayar.json").exists():
    shutil.copy2(ASIL / "ayar.json", T / "ayar.json")
once = {p.name: p.read_bytes() for p in (T / "guven").iterdir() if p.is_file()}
os.environ["MOORLINE_VERI"] = str(T)
sys.path.insert(0, r"C:\AI\Projeler\uygulamalar\moorline\pc")
import guven  # noqa: E402  (kopyayı okur)

pin_py = guven.parmak_izi()
cihaz_py, ozet_py = guven.cihazlar(), guven.eslesme_ozet()
env = dict(os.environ, GOZ_DENEME="1", GOZ_PORT="8851", GOZ_YEREL_PORT="8852", MOORLINE_PENCERESIZ="1")
p = subprocess.Popen([r"C:\AI\Projeler\uygulamalar\moorline\masaustu\target\release\Moorline.exe"], env=env)
try:
    for _ in range(150):
        try:
            socket.create_connection(("127.0.0.1", 8852), .2).close()
            break
        except OSError:
            time.sleep(.1)
    b = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    b.check_hostname, b.verify_mode = False, ssl.CERT_NONE
    c = http.client.HTTPSConnection("127.0.0.1", 8851, context=b, timeout=10)
    c.connect()
    pin_rs = hashlib.sha256(c.sock.getpeercert(binary_form=True)).hexdigest()
    surum = c.sock.version()
    c.request("GET", "/durum", headers={"Authorization": "Bearer yanlis"})
    kod = c.getresponse().status
    y = http.client.HTTPConnection("127.0.0.1", 8852, timeout=10)
    y.request("POST", "/deneme/kopru", json.dumps({"yol": "goz.cihaz_durum", "args": []}), {"X-Yerel-Jeton": guven.yerel_jeton()})
    d = json.loads(y.getresponse().read())["r"]
    y = http.client.HTTPConnection("127.0.0.1", 8852, timeout=10)
    y.request("POST", "/deneme/kopru", json.dumps({"yol": "helm.sayfalar", "args": []}), {"X-Yerel-Jeton": guven.yerel_jeton()})
    s = json.loads(y.getresponse().read())["r"]
    sonra = {p.name: p.read_bytes() for p in (T / "guven").iterdir() if p.is_file()}
    print("onaylı cihaz sayısı:", sum(x["onayli"] for x in cihaz_py), "toplam:", len(cihaz_py))
    print("parmak izi aynı (Python kopyadan = Rust'un sunduğu):", pin_py == pin_rs, surum)
    print("cihaz listesi aynı:", d["cihazlar"] == cihaz_py)
    print("özet aynı:", d["eslesme"] == ozet_py)
    print("yanlış jeton 401:", kod == 401)
    print("kayıt dosyaları değişmedi:", once == sonra)
    print("tema/sayfa ayar.json'dan:", s["tema"], s["sayfa"])
finally:
    p.kill()
    shutil.rmtree(T, ignore_errors=True)
