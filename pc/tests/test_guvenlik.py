"""Güvenlik fazı başsız sınaması (docs/SECURITY-DECISIONS.md, docs/PROTOCOL-V2.md): gerçek Göz sunucuları (TLS + yerel),
geçici veri klasöründe, yalnız 127.0.0.1, portlar 8821-8824. Pencere yok, gerçek Kumanda yok (sahte çekirdek), AI çağrısı yok.
  py -3.13 pc/tests/test_guvenlik.py
  MOORLINE_EXE=masaustu/target/release/Moorline.exe py -3.13 pc/tests/test_guvenlik.py
      aynı denetimler Rust sunucusuna (masaustu/src/sunucu.rs) karşı: exe pencere kurmadan açılır (MOORLINE_PENCERESIZ),
      PC tarafı adımları (QR aç, onayla, izin, kaldır) köprüden: yerel uçta POST /deneme/kopru (yalnız deneme kipi + jeton).
"""
import base64, hashlib, hmac, http.client, json, os, secrets, socket, ssl, subprocess, sys, tempfile, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

TMP = Path(tempfile.mkdtemp(prefix="guvenlik-"))
os.environ.update(MOORLINE_VERI=str(TMP / "veri"), APPDATA=str(TMP / "appdata"), GOZ_DENEME="1", GOZ_PORT="8821",
                  GOZ_YEREL_PORT="8822", WAKE_PORT="8823", KUMANDA_PORT="8824")
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "helm"))
import goz, guven, helm, wake  # noqa: E402

SONUC = []
sys.stdout.reconfigure(encoding="utf-8")


def dogru(ad, kosul, ek=""):
    SONUC.append(bool(kosul))
    print(("GEÇTİ " if kosul else "KALDI ") + ad + (f"  {ek}" if ek else ""), flush=True)


# --- sahte Kumanda çekirdeği (8824): yalnız doğru X-Yerel jetonu ve Host'u kabul eder, çağrıları kaydeder ---
KJ = secrets.token_hex(32)
(TMP / "appdata" / "Kumanda").mkdir(parents=True)
(TMP / "appdata" / "Kumanda" / "yerel.jeton").write_text(KJ, encoding="ascii")
CEKIRDEK = []


class Cekirdek(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def yanit(self, kod, j):
        b = json.dumps(j).encode()
        self.send_response(kod)
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def isle(self):
        govde = self.rfile.read(int(self.headers.get("Content-Length") or 0))
        if self.headers.get("X-Yerel") != KJ or self.headers.get("Host") != "127.0.0.1:8824":
            return self.yanit(403, {"hata": "jeton"})
        CEKIRDEK.append((self.command, self.path, json.loads(govde or b"{}"), self.headers.get("X-Cihaz-Ad")))
        if self.path == "/yerel/eylemler":
            return self.yanit(200, {"eylemler": [{"id": "not", "ad": "Not", "tur": "uygulama", "exe": "C:\\x.exe"},
                                                 {"id": "kilitle", "ad": "Kilitle", "tur": "guc"},
                                                 {"id": "kapat", "ad": "Kapat", "tur": "guc", "onay": True}]})
        if self.path == "/yerel/ses":
            return self.yanit(200, {"seviye": 40, "sessiz": False})
        self.yanit(200, {"durum": "basladi"})

    do_GET = do_POST = isle


cek = ThreadingHTTPServer(("127.0.0.1", 8824), Cekirdek)
threading.Thread(target=cek.serve_forever, daemon=True).start()

EXE = os.environ.get("MOORLINE_EXE")
if EXE:
    # var olan, geniş izinli (TEMP'ten miras) veri klasörü: Rust her açılışta yalnız bu kullanıcıya daraltmalı
    (TMP / "veri" / "guven").mkdir(parents=True)
    exe = subprocess.Popen([EXE], env=os.environ | {"MOORLINE_PENCERESIZ": "1"})
    for _ in range(150):
        try:
            socket.create_connection(("127.0.0.1", 8822), .2).close()
            break
        except OSError:
            time.sleep(.1)

    def kopru(yol, *a):
        c = http.client.HTTPConnection("127.0.0.1", 8822, timeout=10)
        c.request("POST", "/deneme/kopru", json.dumps({"yol": yol, "args": a}), {"X-Yerel-Jeton": guven.yerel_jeton()})
        r = json.loads(c.getresponse().read())
        if "h" in r:
            raise RuntimeError(r["h"])
        return r["r"]

    K = type("K", (), {ad: staticmethod(lambda *a, ad=ad: kopru("goz." + ad, *a)) for ad in
                       ("eslestirme_ac", "cihaz_onayla", "cihaz_izin", "cihaz_kaldir")})
    sir_bitir = lambda: kopru("goz.deneme_sir_bitir")  # noqa: E731
else:
    goz.WAKE["sinif"] = wake.Isleyici
    K = goz.Kopru()
    goz.DINLEYICI.ac()
    assert goz.DINLEYICI.acik, goz.DINLEYICI.hata
    sir_bitir = lambda: guven.ESLESME.update(bitis=time.time() - 1)  # noqa: E731
PIN = guven.parmak_izi()


def baglan(pin=PIN):
    """iOS kuralı: zincir/ad denetimi yok, tek kimlik tüm DER sertifikanın SHA-256'sı; uymazsa istek gönderilmez."""
    b = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    b.check_hostname, b.verify_mode = False, ssl.CERT_NONE
    c = http.client.HTTPSConnection("127.0.0.1", 8821, context=b, timeout=10)
    c.connect()
    if hashlib.sha256(c.sock.getpeercert(binary_form=True)).hexdigest() != pin:
        c.close()
        raise ssl.SSLError("sabit uymadı")
    return c


def iste(yontem, yol, govde=None, jeton=None, bas=None, pin=PIN):
    c = baglan(pin)
    h = dict(bas or {})
    if jeton:
        h["Authorization"] = "Bearer " + jeton
    b = json.dumps(govde).encode() if isinstance(govde, dict) else govde
    c.request(yontem, yol, b, h)
    r = c.getresponse()
    j = r.read()
    c.close()
    try:
        return r.status, json.loads(j or b"{}")
    except ValueError:
        return r.status, {}


def kum(yontem, yol, jeton, anahtar, govde=b"", nonce=None, zaman=None):
    z, n = str(zaman or int(time.time())), nonce or secrets.token_hex(16)
    imza = hmac.new(anahtar, f"{yontem}\n{yol}\n{z}\n{n}\n".encode() + govde, "sha256").hexdigest()
    return iste(yontem, yol, govde or None, jeton, {"X-Zaman": z, "X-Nonce": n, "X-Imza": imza})


def ham(veri, port=8821, sure=5):
    """Ham istek (TLS ya da düz yerel uç): yanıtın ilk baytları ve süresi; yanıt gelmezse b""."""
    s = socket.create_connection(("127.0.0.1", port), 5)
    if port == 8821:
        b = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        b.check_hostname, b.verify_mode = False, ssl.CERT_NONE
        s = b.wrap_socket(s)
    s.settimeout(sure)
    t = time.time()
    c = b""
    try:
        s.sendall(veri)
        while b"\r\n" not in c and (p := s.recv(200)):  # durum satırı birkaç parçada gelebilir
            c += p
    except OSError:
        pass
    s.close()
    return c, time.time() - t


def kod(c):
    return int(c.split(b" ")[1]) if c.startswith(b"HTTP/") else 0


BUYUK = b"Content-Length: 104857600\r\n\r\n"  # 100 MB bildirilir, gövde hiç gelmez


def yerel(yontem, yol, jeton=None, host="127.0.0.1:8822"):
    c = http.client.HTTPConnection("127.0.0.1", 8822, timeout=5)
    c.putrequest(yontem, yol, skip_host=True)
    c.putheader("Host", host)
    if jeton:
        c.putheader("X-Yerel-Jeton", jeton)
    c.putheader("Content-Length", "0")
    c.endheaders()
    r = c.getresponse()
    r.read()
    c.close()
    return r.status


try:
    # 1) sertifika sabitlemesi
    try:
        baglan("00" * 32)
        yanlis = False
    except ssl.SSLError:
        yanlis = True
    q = K.eslestirme_ac()
    p = {k: v[0] for k, v in parse_qs(urlsplit(q["metin"]).query).items()}
    dogru("yanlış parmak izi reddedilir, QR'daki iz sunulan sertifikanın", yanlis and p["f"] == PIN and p["p"] == "8821"
          and q["svg"].startswith("<svg") and p["v"] == "2")

    # 2) düz HTTP reddedilir (TLS el sıkışması bozulur, HTTP yanıtı yok)
    s = socket.create_connection(("127.0.0.1", 8821), 5)
    s.sendall(b"GET /durum HTTP/1.1\r\nHost: x\r\n\r\n")
    try:
        cevap = s.recv(100)
    except OSError:
        cevap = b""
    s.close()
    dogru("düz HTTP isteği reddedilir", not cevap.startswith(b"HTTP/"), repr(cevap[:20]))

    # 3) QR sırrı: tek kullanımlık + süreli + kısıtlı deneme
    sir = p["s"]
    k1 = [iste("POST", "/eslestir", {"sir": "A" * 22, "ad": "kötü"})[0] for _ in range(guven.YANLIS_EN_COK)]
    k2, _ = iste("POST", "/eslestir", {"sir": sir, "ad": "iPhone"})  # 5 yanlıştan sonra pencere kapandı
    p = {k: v[0] for k, v in parse_qs(urlsplit(K.eslestirme_ac()["metin"]).query).items()}
    sir_bitir()
    k3, _ = iste("POST", "/eslestir", {"sir": p["s"], "ad": "iPhone"})  # süresi geçti
    p = {k: v[0] for k, v in parse_qs(urlsplit(K.eslestirme_ac()["metin"]).query).items()}
    k4, e = iste("POST", "/eslestir", {"sir": p["s"], "ad": "iPhone · Deneme"})
    k5, _ = iste("POST", "/eslestir", {"sir": p["s"], "ad": "ikinci"})  # aynı sır yeniden
    dogru("QR sırrı tek kullanımlık, süreli, 5 yanlışta kapanır", k1 == [401] * 5 and (k2, k3, k4, k5) == (401, 401, 200, 401)
          and e.get("jeton") and len(guven.cihazlar()) == 1, f"{k1} {k2} {k3} {k4} {k5}")
    J, CID, ANAHTAR = e["jeton"], e["cihaz"], base64.b64decode(e["kumanda"])
    kayit = json.loads(guven.KAYIT.read_text(encoding="utf-8"))["cihazlar"][0]
    dogru("PC jetonu yalnız özetiyle saklar", J not in guven.KAYIT.read_text(encoding="utf-8")
          and kayit["jeton"] == hashlib.sha256(J.encode()).hexdigest())

    # 4) onaysız cihaz giremez
    c, t = ham(b"POST /oge HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer " + J.encode() + b"\r\nX-Id: a\r\nX-Tur: video\r\n" + BUYUK)
    dogru("onaysız cihazın büyük gövdesi beklenmeden 403", kod(c) == 403 and t < 3, f"{c[:15]!r} {t:.1f} sn")
    k6, e6 = iste("GET", "/durum", jeton=J)
    k7, _ = iste("GET", "/wake/durum", jeton=J)
    k8, _ = kum("GET", "/kumanda/durum", J, ANAHTAR)
    K.cihaz_onayla(CID)
    k9, e9 = iste("GET", "/durum", jeton=J)
    dogru("onaysız cihaz 403 onay, PC onayından sonra 200", (k6, e6.get("hata"), k7, k8, k9) == (403, "onay", 403, 403, 200)
          and e9.get("ad") == goz.AD)

    # 5) jetonsuz / yanlış jeton 401 (Göz, Wake, Kumanda)
    r = [iste("GET", "/durum")[0], iste("GET", "/durum", jeton="yanlis")[0], iste("GET", "/incelemeler", jeton=J + "x")[0],
         iste("GET", "/wake/kuyruk")[0], iste("POST", "/oge", b"x", bas={"X-Id": "a", "X-Tur": "link"})[0],
         iste("GET", "/kumanda/durum", jeton="yanlis")[0]]
    dogru("jetonsuz / yanlış jeton 401", r == [401] * 6, str(r))
    dogru("Wake telefon uçları Göz TLS ucundan", iste("GET", "/wake/durum", jeton=J) == (200, {"ad": goz.AD}))

    # 5b) B1: 7. baytı karakter ortasına düşen Authorization (latin-1 0xE9) süreci düşürmez
    kb1 = iste("GET", "/durum", bas={"Authorization": "Bearer\xe9x"})[0]
    dogru("bozuk Authorization başlığı 401, sunucu ayakta", kb1 == 401 and iste("GET", "/durum", jeton=J)[0] == 200
          and (not EXE or exe.poll() is None), f"{kb1}")

    # 5c) B3: kimliksizin büyük gövdesi aktarılmadan, beklenmeden reddedilir; uç bazlı boyut sınırı
    c1, t1 = ham(b"POST /oge HTTP/1.1\r\nHost: x\r\nX-Id: a\r\nX-Tur: video\r\n" + BUYUK)
    c2, t2 = ham(b"POST /sira HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer " + J.encode() + b"\r\n" + BUYUK)
    c3, t3 = ham(b"POST /kalp HTTP/1.1\r\nHost: 127.0.0.1:8822\r\n" + BUYUK, port=8822)
    dogru("büyük gövde: jetonsuz 401, JSON ucunda sınır, yerel jetonsuz; hiçbiri gövdeyi beklemez",
          kod(c1) == 401 and kod(c2) == (413 if EXE else kod(c2)) > 0 and kod(c3) > 0 and max(t1, t2, t3) < 3,
          f"{kod(c1)} {kod(c2)} {kod(c3)} {max(t1, t2, t3):.1f} sn")

    # 6) Kumanda: varsayılan yetki kapalı, imza ve tekrar denetimi, izin verilince çekirdeğe gider
    CEKIRDEK.clear()
    kd, ed = kum("GET", "/kumanda/durum", J, ANAHTAR)
    kc, ec = kum("POST", "/kumanda/calistir", J, ANAHTAR, b'{"id":"kilitle"}')
    ks, _ = kum("POST", "/kumanda/ses", J, ANAHTAR, b'{"islem":"+"}')
    kv, _ = kum("POST", "/kumanda/vazgec", J, ANAHTAR, b"{}")
    dogru("Kumanda yetkisi varsayılan kapalı", (kd, ed.get("eylemler"), ed.get("ses"), kc, ec.get("hata"), ks, kv)
          == (200, [], None, 403, "izin", 403, 403) and not any(c[1] != "/yerel/eylemler" for c in CEKIRDEK), str(CEKIRDEK))
    K.cihaz_izin(CID, "kilitle", True)
    n = secrets.token_hex(16)
    kc, ec = kum("POST", "/kumanda/calistir", J, ANAHTAR, b'{"id":"kilitle"}', nonce=n)
    kt, et = kum("POST", "/kumanda/calistir", J, ANAHTAR, b'{"id":"kilitle"}', nonce=n)
    kk, _ = kum("POST", "/kumanda/calistir", J, ANAHTAR, b'{"id":"kapat"}')
    kz, ez = kum("POST", "/kumanda/calistir", J, ANAHTAR, b'{"id":"kilitle"}', zaman=int(time.time()) - 120)
    kb, eb = kum("POST", "/kumanda/calistir", J, b"\0" * 32, b'{"id":"kilitle"}')
    kd, ed = kum("GET", "/kumanda/durum", J, ANAHTAR)
    giden = [c for c in CEKIRDEK if c[1] == "/yerel/calistir"]
    dogru("izinli eylem çekirdeğe (cihaz adıyla), tekrar/eski zaman/yanlış anahtar 401, izinsiz 403",
          (kc, kt, et.get("hata"), kk, kz, ez.get("hata"), kb, eb.get("hata")) == (200, 401, "tekrar", 403, 401, "zaman", 401, "imza")
          and giden == [("POST", "/yerel/calistir", {"id": "kilitle", "kuru": False}, "iPhone · Deneme")]
          and [x["id"] for x in ed["eylemler"]] == ["kilitle"] and "exe" not in json.dumps(ed), str(giden))

    if EXE:  # B2: kayıt yazılamazsa (cihazlar.tmp klasör) izin kaldırma/iptal başarı demez; iptal bellekte hemen geçerli
        tmp = guven.KAYIT.with_suffix(".tmp")
        tmp.mkdir()
        hata = []
        for f in (lambda: K.cihaz_izin(CID, "kilitle", False), lambda: K.cihaz_kaldir(CID)):
            try:
                f()
                hata.append(False)
            except RuntimeError:
                hata.append(True)
        r = [iste("GET", "/durum", jeton=J)[0], kum("GET", "/kumanda/durum", J, ANAHTAR)[0]]
        tmp.rmdir()
        dogru("kayıt yazılamazsa izin kaldırma ve iptal hata verir, iptal yine de hemen geçerli",
              hata == [True, True] and r == [401, 401] and len(guven.cihazlar()) == 1, f"{hata} {r}")

    # 7) iptal sonrası 401 (jeton + Kumanda anahtarı birlikte)
    K.cihaz_kaldir(CID)
    r = [iste("GET", "/durum", jeton=J)[0], kum("GET", "/kumanda/durum", J, ANAHTAR)[0], iste("GET", "/wake/kuyruk", jeton=J)[0]]
    dogru("iptal sonrası 401", r == [401] * 3 and guven.cihazlar() == [], str(r))

    # 8) yerel uçlar: jeton ve Host; TLS ucunda yerel jeton geçmez
    YJ = guven.yerel_jeton()
    r = [yerel("GET", "/canli"), yerel("GET", "/canli", "yanlis"), yerel("GET", "/canli", YJ, host="kotu.site:8822"),
         yerel("GET", "/canli", YJ, host="127.0.0.1:8822"), yerel("GET", "/canli", YJ, host="localhost:8822"),
         yerel("POST", "/kalp", YJ), yerel("POST", "/kalp", YJ, host="evil.example")]
    tls = iste("POST", "/kalp", b"", bas={"X-Yerel-Jeton": YJ})[0]
    dogru("yerel uçlarda jeton ve Host denetimi", r == [401, 401, 401, 200, 200, 200, 403] and tls == (401 if EXE else 403),  # Rust: jetonsuz TLS 401
          f"{r} tls={tls}")

    # 9) pywebview sayfa sunucusu: Host + jeton, CSP başlığı
    def wsgi(host, qs="", cerez=""):
        out = {}
        g = helm.sayfa_koru(lambda env, basla: (basla("200 OK", [("Content-Type", "text/html")]), [b"ok"])[1], 5555)
        b = g({"HTTP_HOST": host, "QUERY_STRING": qs, "HTTP_COOKIE": cerez}, lambda d, h, e=None: out.update(d=d, h=dict(h)))
        return out["d"][:3], out["h"], b
    a = wsgi("127.0.0.1:5555")
    b = wsgi("kotu.site:5555", "t=" + helm.SAYFA_JETON)
    c = wsgi("127.0.0.1:5555", "t=" + helm.SAYFA_JETON)
    d = wsgi("localhost:5555", cerez="helm_t=" + helm.SAYFA_JETON)
    dogru("sayfa sunucusu jeton + Host ister, CSP koyar", a[0] == b[0] == "403" and c[0] == d[0] == "200"
          and "script-src 'self';" in c[1]["Content-Security-Policy"] and "HttpOnly" in c[1]["Set-Cookie"])

    # 10) kaynak sınırları: el sıkışma süresi, bağlantı sınırı
    t = time.time()
    s = socket.create_connection(("127.0.0.1", 8821), 30)
    try:
        kapandi = s.recv(1) == b""
    except OSError:
        kapandi = True
    s.close()
    dogru("takılan TLS el sıkışması ~10 sn'de kapanır", kapandi and 8 < time.time() - t < 15, f"{time.time() - t:.1f} sn")

    # B4: damla damla gelen el sıkışma da toplam ~10 sn'de kapanır (her okumada süre yenilenmez)
    t = time.time()
    s = socket.create_connection(("127.0.0.1", 8821), 5)
    s.sendall(b"\x16\x03\x01\x02\x00")  # TLS kaydı başı: 512 baytlık ClientHello vaat edilir
    s.settimeout(1)
    while time.time() - t < 25:
        try:
            s.recv(100)
            break  # kapandı
        except socket.timeout:
            try:
                s.sendall(b"\x01")
            except OSError:
                break
        except OSError:
            break
    s.close()
    dogru("damla damla TLS el sıkışması da ~10 sn'de kapanır", 8 < time.time() - t < 13, f"{time.time() - t:.1f} sn")

    if EXE:  # var olan klasörün ACL'si: miras yok, tek girdi bu kullanıcı
        acl = subprocess.run(["icacls", str(TMP / "veri" / "guven")], capture_output=True).stdout.decode("mbcs", "replace").lower()
        girdi = [x for x in acl.splitlines() if ":(" in x]
        kim = os.environ.get("USERNAME", "").lower() + ":("
        dogru("var olan veri klasörünün ACL'si açılışta yalnız bu kullanıcıya daraltılır",
              bool(girdi) and all(kim in x and "(i)" not in x for x in girdi), str(girdi))
except Exception:
    import traceback
    traceback.print_exc()
    SONUC.append(False)
finally:
    goz.DINLEYICI.kapat()
    if EXE:
        exe.kill()
    cek.shutdown()
    print(f"\n{sum(SONUC)}/{len(SONUC)} geçti", flush=True)
    os._exit(0 if SONUC and all(SONUC) else 1)
