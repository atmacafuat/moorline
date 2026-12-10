"""PC canlı göstergesi GET /kumanda/sistem — EKRANSIZ deneme (masaustu/src/sistem.rs).
  MOORLINE_EXE=masaustu/target/release/Moorline.exe py -3.13 pc/tests/sistem_dene.py
Exe pencere kurmadan, deneme kipinde, geçici veri/APPDATA, yalnız 127.0.0.1, portlar 8851-8854. Eşleşme ve onay köprüden
(POST /deneme/kopru). Denetlenen: imzasız 401, onaysız 403, alan adları/türleri, ikinci istekte CPU dolu, yanıt < 50 ms.
"""
import base64, hashlib, hmac, http.client, json, os, secrets, ssl, subprocess, sys, tempfile, time
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

TMP = Path(tempfile.mkdtemp(prefix="sistem-"))
os.environ.update(MOORLINE_VERI=str(TMP / "veri"), APPDATA=str(TMP / "appdata"), GOZ_DENEME="1", GOZ_PORT="8851",
                  GOZ_YEREL_PORT="8852", WAKE_PORT="8853", KUMANDA_PORT="8854")
sys.path.insert(0, str(Path(__file__).resolve().parent))
import guven_oku as guven  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
SONUC = []
SAYI = ["cpu_yuzde", "ram_kullanilan_mb", "ram_toplam_mb", "ram_yuzde", "ag_gelen_bayt_sn", "ag_giden_bayt_sn",
        "disk_yuzde", "disk_bos_gb", "disk_toplam_gb"]
GPU = ["gpu_yuzde", "gpu_isi_c", "gpu_vram_kullanilan_mb", "gpu_vram_toplam_mb"]


def dogru(ad, kosul, ek=""):
    SONUC.append(bool(kosul))
    print(("GEÇTİ " if kosul else "KALDI ") + ad + (f"  {ek}" if ek else ""), flush=True)


def kopru(yol, *a):
    c = http.client.HTTPConnection("127.0.0.1", 8852, timeout=10)
    c.request("POST", "/deneme/kopru", json.dumps({"yol": yol, "args": a}), {"X-Yerel-Jeton": guven.yerel_jeton()})
    r = json.loads(c.getresponse().read())
    if "h" in r:
        raise RuntimeError(r["h"])
    return r["r"]


def baglan():
    b = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    b.check_hostname, b.verify_mode = False, ssl.CERT_NONE
    c = http.client.HTTPSConnection("127.0.0.1", 8851, context=b, timeout=10)
    c.connect()
    assert hashlib.sha256(c.sock.getpeercert(binary_form=True)).hexdigest() == guven.parmak_izi()
    return c


def iste(yontem, yol, govde=None, bas=None):
    """(durum, JSON, ms): süre yalnız istek+yanıt, TLS el sıkışması hariç."""
    c = baglan()
    t = time.perf_counter()
    c.request(yontem, yol, govde, bas or {})
    r = c.getresponse()
    j = r.read()
    ms = (time.perf_counter() - t) * 1000
    c.close()
    return r.status, json.loads(j or b"{}"), ms


def kum(yol, jeton, anahtar):
    z, n = str(int(time.time())), secrets.token_hex(16)
    imza = hmac.new(anahtar, f"GET\n{yol}\n{z}\n{n}\n".encode(), "sha256").hexdigest()
    return iste("GET", yol, bas={"Authorization": "Bearer " + jeton, "X-Zaman": z, "X-Nonce": n, "X-Imza": imza})


guven.jeton_yaz()
exe = subprocess.Popen([os.environ["MOORLINE_EXE"]], env=os.environ | {"MOORLINE_PENCERESIZ": "1"},
                       stdout=open(TMP / "exe.log", "w"), stderr=subprocess.STDOUT)
try:
    guven.exe_bekle(exe, 8852)
    p = {k: v[0] for k, v in parse_qs(urlsplit(kopru("goz.eslestirme_ac")["metin"]).query).items()}
    s, e, _ = iste("POST", "/eslestir", json.dumps({"sir": p["s"], "ad": "iPhone · Deneme"}).encode())
    J, CID, A = e["jeton"], e["cihaz"], base64.b64decode(e["kumanda"])
    dogru("eşleşildi", s == 200)

    s, d, _ = kum("/kumanda/sistem", J, A)
    dogru("onaysız cihaz 403", (s, d.get("hata")) == (403, "onay"), s)
    kopru("goz.cihaz_onayla", CID)
    s, d, _ = iste("GET", "/kumanda/sistem", bas={"Authorization": "Bearer " + J})
    dogru("imzasız 401", s == 401, d)
    s, d, _ = iste("GET", "/kumanda/sistem")
    dogru("jetonsuz 401", s == 401, d)

    s, ilk, _ = kum("/kumanda/sistem", J, A)  # ısınma: NVML ilk açılışı + CPU/ağ için ilk örnek
    dogru("ilk istek 200, alanların hepsi var", s == 200 and set(ilk) == set(SAYI + GPU), sorted(ilk))
    sureler = []
    for _ in range(5):
        time.sleep(.6)
        s, d, ms = kum("/kumanda/sistem", J, A)
        sureler.append(ms)
    dogru("ikinci istekte tüm sayılar dolu ve aralıkta", s == 200 and all(isinstance(d[k], (int, float)) for k in SAYI)
          and all(0 <= d[k] <= 100 for k in ("cpu_yuzde", "ram_yuzde", "disk_yuzde"))
          and d["ram_kullanilan_mb"] <= d["ram_toplam_mb"], {k: d[k] for k in SAYI})
    dogru("GPU alanları sayı ya da null", all(d[k] is None or isinstance(d[k], (int, float)) for k in GPU),
          {k: d[k] for k in GPU})
    dogru("yanıt < 50 ms", max(sureler) < 50, " ".join(f"{x:.1f}" for x in sureler))
except Exception:
    import traceback
    traceback.print_exc()
    SONUC.append(False)
finally:
    exe.kill()
    print(f"\n{sum(SONUC)}/{len(SONUC)} geçti", flush=True)
    os._exit(0 if SONUC and all(SONUC) else 1)
