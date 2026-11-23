"""Geri dönüş: Rust'un ürettiği sertifika/anahtarı ve yazdığı kayıtları eski Python (guven.py) aynen kullanabiliyor mu."""
import json, os, socket, subprocess, sys, tempfile, time, ssl, http.client, hashlib
from pathlib import Path
sys.stdout.reconfigure(encoding="utf-8")
T = Path(tempfile.mkdtemp(prefix="geri-"))
os.environ.update(MOORLINE_VERI=str(T))
env = dict(os.environ, GOZ_DENEME="1", GOZ_PORT="8871", GOZ_YEREL_PORT="8872", MOORLINE_PENCERESIZ="1")
p = subprocess.Popen([r"C:\AI\Projeler\uygulamalar\moorline\masaustu\target\release\Moorline.exe"], env=env)
for _ in range(150):
    try:
        socket.create_connection(("127.0.0.1", 8872), .2).close(); break
    except OSError:
        time.sleep(.1)
sys.path.insert(0, r"C:\AI\Projeler\uygulamalar\moorline\pc")
import guven  # noqa: E402
from cryptography import x509  # noqa: E402
j = guven.yerel_jeton()
def k(yol, *a):
    c = http.client.HTTPConnection("127.0.0.1", 8872, timeout=10)
    c.request("POST", "/deneme/kopru", json.dumps({"yol": yol, "args": a}), {"X-Yerel-Jeton": j})
    return json.loads(c.getresponse().read())["r"]
from urllib.parse import parse_qs, urlsplit  # noqa: E402
s = parse_qs(urlsplit(k("goz.eslestirme_ac")["metin"]).query)["s"][0]
b = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT); b.check_hostname, b.verify_mode = False, ssl.CERT_NONE
c = http.client.HTTPSConnection("127.0.0.1", 8871, context=b, timeout=10)
c.request("POST", "/eslestir", json.dumps({"sir": s, "ad": "Rust'ta eşleşen"}))
e = json.loads(c.getresponse().read())
k("goz.cihaz_onayla", e["cihaz"]); k("goz.cihaz_izin", e["cihaz"], "ses", True)
p.kill(); time.sleep(.5)
# şimdi yalnız Python: Rust'un dosyalarıyla
cert = x509.load_pem_x509_certificate(guven.SERT.read_bytes())
ctx = guven.baglam()  # load_cert_chain: anahtar + sertifika eşleşmeli
c = guven.bul(e["jeton"])
print("Python sertifikayı okur:", cert.subject.rfc4514_string(), cert.not_valid_after_utc.year, cert.extensions[0].critical)
print("Python TLS bağlamı kurulur:", bool(ctx))
print("Python jetonu tanır, onaylı, izin:", c and c["onayli"], c and c["izinler"])
print("Kumanda anahtarı eşleşir:", c and bytes.fromhex(c["anahtar"]) == __import__("base64").b64decode(e["kumanda"]))
print("parmak izi:", guven.parmak_izi() == hashlib.sha256(ssl.PEM_cert_to_DER_cert(guven.SERT.read_text())).hexdigest())
print("dosya:", (T / "guven" / "cihazlar.json").read_text(encoding="utf-8")[:120].replace("\n", " "))
