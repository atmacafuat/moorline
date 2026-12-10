"""PC ekran görüntüsü → telefon (GET /kumanda/ekran-karesi) — exe kipi kara kutu.
  MOORLINE_EXE=masaustu/target/release/Moorline.exe py -3.13 pc/tests/ekran_karesi_dene.py
Exe ekransız (MOORLINE_PENCERESIZ), deneme kipi, geçici veri/APPDATA, yalnız 127.0.0.1. Kare yalnız bellekte doğrulanır,
diske yazılmaz ve basılmaz; toast gösterilmez (goz.deneme_toast sayacı okunur).
"""
import base64, hashlib, hmac, http.client, secrets, ssl, struct, sys, time
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parent))
from d4_exe_destek import Exe  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
SONUC = []
YOL = "/kumanda/ekran-karesi"


def bak(ad, kosul, ek=""):
    SONUC.append(bool(kosul))
    print(("GEÇTİ " if kosul else "KALDI ") + ad + (f"  {ek}" if ek else ""), flush=True)


def boyut(b):
    """JPEG SOFn başlığından (genişlik, yükseklik)."""
    i = 2
    while i + 9 < len(b):
        if b[i] != 0xFF:
            return None
        m, n = b[i + 1], struct.unpack(">H", b[i + 2:i + 4])[0]
        if m in (0xC0, 0xC1, 0xC2):
            h, w = struct.unpack(">HH", b[i + 5:i + 9])
            return w, h
        i += 2 + n
    return None


with Exe() as x:
    q = parse_qs(urlsplit(x.call("goz.eslestirme_ac")["metin"]).query)
    PIN, PORT = q["f"][0], x.gp

    def iste(yontem, yol, govde=None, bas=None):
        b = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        b.check_hostname, b.verify_mode = False, ssl.CERT_NONE
        c = http.client.HTTPSConnection("127.0.0.1", PORT, context=b, timeout=15)
        c.connect()
        assert hashlib.sha256(c.sock.getpeercert(binary_form=True)).hexdigest() == PIN
        c.request(yontem, yol, govde, bas or {})
        r = c.getresponse()
        d = r.read()
        c.close()
        return r.status, r.getheader("Content-Type") or "", d

    import json
    st, _, d = iste("POST", "/eslestir", json.dumps({"sir": q["s"][0], "ad": "Deneme"}).encode(), {"Content-Type": "application/json"})
    e = json.loads(d)
    J, CID, KEY = e["jeton"], e["cihaz"], base64.b64decode(e["kumanda"])
    x.call("goz.cihaz_onayla", CID)

    def kum(sorgu="", yol=YOL, yontem="GET"):
        z, n = str(int(time.time())), secrets.token_hex(16)
        imza = hmac.new(KEY, f"{yontem}\n{yol}\n{z}\n{n}\n".encode(), "sha256").hexdigest()
        return iste(yontem, yol + sorgu, None, {"Authorization": "Bearer " + J, "X-Zaman": z, "X-Nonce": n, "X-Imza": imza})

    def js(r):
        try:
            return r[0], json.loads(r[2])
        except ValueError:
            return r[0], None

    toast = lambda: x.call("goz.deneme_toast")["sayi"]  # noqa: E731
    t0 = toast()
    bak("izin kapalı (varsayılan): 403 izin", js(kum()) == (403, {"hata": "izin"}))
    bak("imzasız istek 401", iste("GET", YOL, None, {"Authorization": "Bearer " + J})[0] == 401)
    bak("izin kapalı: toast yok", toast() == t0)

    x.call("goz.cihaz_izin", CID, "ekran", True)
    st, kd = js(kum(yol="/kumanda/durum"))
    bak("durum izinlerinde ekran", st == 200 and "ekran" in kd["izinler"], kd and kd.get("izinler"))

    st, tur, b = kum()
    wh = boyut(b) if st == 200 else None
    bak("izin açık: 200 image/jpeg", st == 200 and tur == "image/jpeg", (st, tur))
    bak("JPEG SOI/EOI baytları", b[:2] == b"\xff\xd8" and b[-2:] == b"\xff\xd9", len(b))
    bak("uzun kenar <= 2560", wh is not None and 0 < max(wh) <= 2560, wh)
    bak("toast +1 (deneme kipinde gösterilmez, sayılır)", toast() == t0 + 1)

    bak("hız sınırı: hemen ikinci istek 429", js(kum()) == (429, {"hata": "cok"}))
    time.sleep(1.1)
    bak("1 sn sonra yine 200", kum()[0] == 200)
    time.sleep(1.1)
    bak("ekran=99 400", js(kum("?ekran=99")) == (400, {"hata": "ekran"}))
    bak("ekran=x 400", js(kum("?ekran=x")) == (400, {"hata": "ekran"}))
    st, tur, b = kum("?ekran=1")
    wh = boyut(b) if st == 200 else None
    bak("ekran=1 tek monitör 200 JPEG", st == 200 and b[:2] == b"\xff\xd8" and wh and max(wh) <= 2560, (st, wh))

    x.call("goz.cihaz_izin", CID, "ekran", False)
    time.sleep(1.1)
    bak("izin geri kapatılınca 403", js(kum()) == (403, {"hata": "izin"}))
    bak("POST ekran-karesi 404", js(kum(yontem="POST"))[0] == 404)

print(f"\n{sum(SONUC)}/{len(SONUC)} geçti")
sys.exit(0 if all(SONUC) else 1)
