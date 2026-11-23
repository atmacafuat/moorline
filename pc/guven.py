"""Güven: PC sertifikası (sabitlenir), cihaz kaydı (QR eşleşme, onay, iptal, Kumanda izinleri), yerel jetonlar.

Karar belgesi: docs/SECURITY-DECISIONS.md; telefon sözleşmesi: docs/PROTOCOL-V2.md.
- Sertifika: ilk açılışta öz imzalı EC P-256 (`cryptography`), VERI/guven/pc.crt + pc.key. Sabit = tüm DER'in SHA-256'sı.
- Eşleşme: yalnız PC'de kullanıcı açar; QR {host, port, parmak izi, tek kullanımlık sır}; sır 120 sn, 5 yanlışta kapanır.
  Telefon sırla /eslestir'e gelir, jeton + Kumanda anahtarı alır; PC kullanıcısı onaylayana dek her uç 403 "onay".
- Kayıt VERI/guven/cihazlar.json: jetonun yalnız SHA-256'sı; Kumanda anahtarı ham (HMAC doğrulamak için).
  Klasör ACL'si yalnız bu kullanıcı. İzinler varsayılan boş (Kumanda'da hiçbir şey yapamaz).
- Yerel jeton VERI/guven/yerel.jeton: Göz yerel uçları (tarayıcı eklentisi, deneme betikleri) X-Yerel-Jeton ile.
- Kumanda çekirdeği yalnız 127.0.0.1; jetonu %APPDATA%\\Kumanda\\yerel.jeton (çekirdek yazar), X-Yerel başlığıyla.
"""
import base64, hashlib, hmac, json, os, secrets, socket, subprocess, threading, time
from pathlib import Path

import surec

VERI = surec.veri_klasoru()
KLASOR = VERI / "guven"
SERT, ANAHTAR = KLASOR / "pc.crt", KLASOR / "pc.key"
KAYIT = KLASOR / "cihazlar.json"
YEREL = KLASOR / "yerel.jeton"
SURUM = KLASOR / "surum"
SIR_SN, YANLIS_EN_COK = 120, 5
PENCERE_SN = 30            # Kumanda imzası: |şimdi - X-Zaman| sınırı
IZINLER = ("ses", "kilitle", "uyku", "guc")  # + "uygulama:<id>"
KILIT = threading.RLock()
ESLESME: dict = {}         # açık eşleşme penceresi: {"sir": bytes, "bitis": epoch, "yanlis": n}
OTURUM: dict = {}          # cihaz id -> açık bağlantılar (iptalde kapatılır)
NONCE: dict = {}           # Kumanda imzası tekrar koruması: nonce -> zaman
DEGISTI: list = []         # cihaz listesi değişince çağrılır (Wake sağ tık menüsü)
ISTEK: list = []           # yeni eşleşme isteği gelince f(cihaz) (PC'de onay kartı, görev çubuğu)


def _acl(yol: Path):
    """Yalnız bu kullanıcı (miras kesilir). Klasöre (OI)(CI): içindeki her dosya da."""
    kim = f"{os.environ.get('USERDOMAIN', '')}\\{os.environ.get('USERNAME', '')}".lstrip("\\")
    hak = "(OI)(CI)F" if yol.is_dir() else "F"
    r = subprocess.run(["icacls", str(yol), "/inheritance:r", "/grant:r", f"{kim}:{hak}"], capture_output=True,
                       creationflags=surec.GIZLI)
    if r.returncode:
        surec.kayit("guven: ACL kurulamadı", yol)


def _hazirla():
    if not KLASOR.exists():
        KLASOR.mkdir(parents=True)
        _acl(KLASOR)
    if not SURUM.exists():  # sert geçiş (bir kez): eski ilk-gelen eşleşmesi silinir, herkes QR ile yeniden eşleşir
        (VERI / "eslesme.txt").unlink(missing_ok=True)
        SURUM.write_text("2", encoding="utf-8")


# ---------- sertifika ----------

def sertifika() -> tuple[Path, Path]:
    with KILIT:
        _hazirla()
        if not (SERT.exists() and ANAHTAR.exists()):
            import datetime
            from cryptography import x509
            from cryptography.hazmat.primitives import hashes, serialization
            from cryptography.hazmat.primitives.asymmetric import ec
            from cryptography.x509.oid import NameOID
            k = ec.generate_private_key(ec.SECP256R1())
            ad = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "Moorline PC")])
            simdi = datetime.datetime.now(datetime.timezone.utc)
            s = (x509.CertificateBuilder().subject_name(ad).issuer_name(ad).public_key(k.public_key())
                 .serial_number(x509.random_serial_number()).not_valid_before(simdi - datetime.timedelta(days=1))
                 .not_valid_after(simdi + datetime.timedelta(days=365 * 20))
                 .add_extension(x509.BasicConstraints(ca=False, path_length=None), critical=True).sign(k, hashes.SHA256()))
            ANAHTAR.write_bytes(k.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8,
                                                serialization.NoEncryption()))
            SERT.write_bytes(s.public_bytes(serialization.Encoding.PEM))
            surec.kayit("guven: yeni PC sertifikası")
    return SERT, ANAHTAR


def parmak_izi() -> str:
    """Sabit: tüm DER sertifikanın SHA-256'sı, küçük harf hex (64)."""
    import ssl
    der = ssl.PEM_cert_to_DER_cert(sertifika()[0].read_text(encoding="ascii"))
    return hashlib.sha256(der).hexdigest()


def baglam():
    import ssl
    b = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    b.minimum_version = ssl.TLSVersion.TLSv1_2
    b.load_cert_chain(*sertifika())
    return b


# ---------- yerel jetonlar ----------

def yerel_jeton() -> str:
    with KILIT:
        _hazirla()
        if not YEREL.exists():
            YEREL.write_text(secrets.token_hex(32), encoding="ascii")
        return YEREL.read_text(encoding="ascii").strip()


def esit(a: str, b: str) -> bool:
    return bool(a) and bool(b) and hmac.compare_digest(a.encode(), b.encode())


def kumanda_istek(yol: str, govde: dict | None = None, sn: float = 1.0, cihaz_ad: str = "") -> tuple[int, dict]:
    """Kumanda çekirdeği 127.0.0.1:8790/yerel/* (KUMANDA_PORT ezer). (durum kodu, JSON); bağlantı yoksa (0, {})."""
    import http.client
    port = int(os.environ.get("KUMANDA_PORT") or 8790)
    try:
        j = (Path(os.environ.get("APPDATA") or Path.home()) / "Kumanda" / "yerel.jeton").read_text(encoding="ascii").strip()
    except OSError:
        return 0, {}
    h = {"X-Yerel": j, "Host": f"127.0.0.1:{port}", "Content-Type": "application/json"}
    if cihaz_ad:
        h["X-Cihaz-Ad"] = "".join(c for c in cihaz_ad if c.isprintable() and c != "|")[:40]
    try:
        c = http.client.HTTPConnection("127.0.0.1", port, timeout=sn)
        c.request("GET" if govde is None else "POST", yol, None if govde is None else json.dumps(govde).encode(), h)
        r = c.getresponse()
        b = r.read()
        try:
            return r.status, json.loads(b or b"{}")
        except ValueError:
            return r.status, {}
    except (OSError, http.client.HTTPException):
        return 0, {}


# ---------- cihaz kaydı ----------

def _oku() -> list[dict]:
    try:
        return json.loads(KAYIT.read_text(encoding="utf-8")).get("cihazlar", [])
    except (OSError, ValueError):
        return []


def _yaz(l: list[dict]):
    _hazirla()
    t = KAYIT.with_suffix(".tmp")
    t.write_text(json.dumps({"surum": 2, "cihazlar": l}, ensure_ascii=False, indent=1), encoding="utf-8")
    t.replace(KAYIT)


def _haber():
    for f in DEGISTI:
        threading.Thread(target=f, daemon=True).start()


def cihazlar() -> list[dict]:
    """Arayüz için (sırsız): [{"id","ad","onayli","izinler","olusma","son","ip"}]."""
    with KILIT:
        return [{k: c.get(k) for k in ("id", "ad", "onayli", "izinler", "olusma", "son", "ip")} for c in _oku()]


def eslesme_ozet() -> dict:
    """Telefon durumunun tek kaynağı (başlık çipi, Göz, Wake): onaylı cihazlar + onay bekleyenler."""
    l = cihazlar()
    on = [c for c in l if c["onayli"]]
    son = max(on, key=lambda c: c.get("son") or 0, default=None)
    return {"var": bool(on), "kimlik": ", ".join(c["ad"] for c in on), "zaman": son and son.get("son"),
            "ip": son and son.get("ip"), "bekleyen": [{k: c.get(k) for k in ("id", "ad", "ip", "olusma")} for c in l if not c["onayli"]]}


def eslestirme_ac(port: int, ipler: list[str], ad: str) -> dict:
    """PC'de kullanıcı açar. Yeni sır (eskisi geçersiz). QR metni + SVG + kalan sn."""
    with KILIT:
        sir = secrets.token_bytes(16)
        ESLESME.clear()
        ESLESME.update(sir=sir, bitis=time.time() + SIR_SN, yanlis=0)
    from urllib.parse import quote
    metin = (f"moorline://pair?v=2&h={','.join(ipler)}&p={port}&f={parmak_izi()}"
             f"&s={base64.urlsafe_b64encode(sir).rstrip(b'=').decode()}&n={quote(ad)}")
    return {"metin": metin, "svg": qr_svg(metin), "kalan": SIR_SN}


def eslestirme_kapat():
    with KILIT:
        ESLESME.clear()


def eslestirme_durum() -> dict:
    with KILIT:
        kalan = int(ESLESME.get("bitis", 0) - time.time())
        if kalan <= 0:
            ESLESME.clear()
        return {"acik": kalan > 0, "kalan": max(kalan, 0)}


def eslestir(sir: str, ad: str, ip: str) -> tuple[int, dict]:
    """POST /eslestir: doğru sır → onaysız yeni cihaz + jeton + Kumanda anahtarı (yalnız bu yanıtta ağa çıkar)."""
    try:
        verilen = base64.urlsafe_b64decode(str(sir) + "=" * (-len(str(sir)) % 4))
    except (ValueError, TypeError):
        verilen = b""
    with KILIT:
        if not ESLESME or time.time() > ESLESME["bitis"]:
            ESLESME.clear()
            return 401, {"hata": "sir"}
        if not hmac.compare_digest(verilen, ESLESME["sir"]):
            ESLESME["yanlis"] += 1
            if ESLESME["yanlis"] >= YANLIS_EN_COK:  # kısıtlı deneme: pencere kapanır, kullanıcı yeniden açar
                ESLESME.clear()
            return 401, {"hata": "sir"}
        ESLESME.clear()  # tek kullanımlık
        jeton, anahtar = secrets.token_urlsafe(32), secrets.token_bytes(32)
        ad = "".join(c for c in str(ad or "") if c.isprintable() and c not in "|<>")[:40].strip() or "Telefon"
        c = {"id": secrets.token_hex(4), "ad": ad, "jeton": hashlib.sha256(jeton.encode()).hexdigest(),
             "anahtar": anahtar.hex(), "onayli": False, "izinler": [], "olusma": int(time.time()), "son": None, "ip": ip}
        _yaz(_oku() + [c])
    surec.kayit("guven: eşleşme isteği", ad, ip)
    _haber()
    for f in ISTEK:
        threading.Thread(target=f, args=({"id": c["id"], "ad": ad, "ip": ip},), daemon=True).start()
    return 200, {"cihaz": c["id"], "jeton": jeton, "kumanda": base64.b64encode(anahtar).decode(), "ad": socket.gethostname(),
                 "durum": "bekliyor"}


def bul(jeton: str) -> dict | None:
    """Bearer jetonun cihazı (onaysız da döner; onay denetimi çağıranda)."""
    if not jeton:
        return None
    oz = hashlib.sha256(jeton.encode()).hexdigest()
    with KILIT:
        for c in _oku():
            if hmac.compare_digest(c.get("jeton", ""), oz):
                return c
    return None


def gorundu(cid: str, ip: str):
    with KILIT:
        l = _oku()
        for c in l:
            if c["id"] == cid and (not c.get("son") or time.time() - c["son"] > 30 or c.get("ip") != ip):
                c.update(son=int(time.time()), ip=ip)
                _yaz(l)


def _degistir(cid: str, f) -> bool:
    with KILIT:
        l = _oku()
        c = next((c for c in l if c["id"] == cid), None)
        if not c:
            return False
        if f(c) is False:
            l.remove(c)
        _yaz(l)
    _haber()
    return True


def onayla(cid: str) -> bool:
    return _degistir(cid, lambda c: c.update(onayli=True))


def izin(cid: str, ad: str, acik: bool) -> bool:
    if ad not in IZINLER and not (ad.startswith("uygulama:") and 9 < len(ad) <= 64):
        return False
    return _degistir(cid, lambda c: c.update(izinler=sorted({*c["izinler"], ad} if acik else set(c["izinler"]) - {ad})))


def iptal(cid: str) -> bool:
    """Jeton + Kumanda anahtarı birlikte gider, açık bağlantılar kapanır (reddetmek de bu)."""
    ok = _degistir(cid, lambda c: False)
    with KILIT:
        socklar = OTURUM.pop(cid, set())
    for s in socklar:
        try:
            s.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass
    if ok:
        surec.kayit("guven: cihaz kaldırıldı", cid)
    return ok


def oturum(cid: str, s, ekle: bool):
    with KILIT:
        k = OTURUM.setdefault(cid, set())
        k.add(s) if ekle else k.discard(s)


def izin_adi(eylem: str) -> str:
    """Kumanda eylem id'sinin gerektirdiği izin."""
    return {"kilitle": "kilitle", "uyku": "uyku", "yeniden": "guc", "kapat": "guc"}.get(eylem, "uygulama:" + eylem)


def imza_dogrula(c: dict, yontem: str, yol: str, zaman: str, nonce: str, imza: str, govde: bytes) -> str:
    """Kumanda isteği: HMAC-SHA256(anahtar, METHOD\\nPATH\\nX-Zaman\\nX-Nonce\\nGÖVDE). Hata adı ya da ""."""
    try:
        if abs(time.time() - int(zaman)) > PENCERE_SN:
            return "zaman"
    except ValueError:
        return "zaman"
    if len(nonce) != 32 or any(x not in "0123456789abcdefABCDEF" for x in nonce):
        return "nonce"
    m = hmac.new(bytes.fromhex(c["anahtar"]), f"{yontem}\n{yol}\n{zaman}\n{nonce}\n".encode() + govde, "sha256").hexdigest()
    if not hmac.compare_digest(m, (imza or "").lower()):
        return "imza"
    with KILIT:
        simdi = time.time()
        for n in [n for n, t in NONCE.items() if simdi - t > 2 * PENCERE_SN]:
            del NONCE[n]
        if nonce.lower() in NONCE:
            return "tekrar"
        NONCE[nonce.lower()] = simdi
    return ""


# ---------- QR (bayt kipi, hata düzeltme M, sürüm 1-10; harici paket yok) ----------
# ponytail: yalnız M ve sürüm ≤10 (213 bayta kadar); eşleşme metni ~180 bayt. Uzarsa tabloları büyüt.

_ECC = [0, 10, 16, 26, 18, 24, 16, 18, 22, 22, 26]   # blok başına EC kod sözcüğü (M)
_BLOK = [0, 1, 1, 1, 2, 2, 4, 4, 4, 5, 5]            # blok sayısı (M)


def _carp(x: int, y: int) -> int:
    z = 0
    for i in range(7, -1, -1):
        z = (z << 1) ^ ((z >> 7) * 0x11D)
        z ^= ((y >> i) & 1) * x
    return z


def _rs(veri: list[int], derece: int) -> list[int]:
    g, kok = [0] * (derece - 1) + [1], 1
    for _ in range(derece):
        for j in range(derece):
            g[j] = _carp(g[j], kok)
            if j + 1 < derece:
                g[j] ^= g[j + 1]
        kok = _carp(kok, 2)
    r = [0] * derece
    for b in veri:
        f = b ^ r.pop(0)
        r.append(0)
        for i, k in enumerate(g):
            r[i] ^= _carp(k, f)
    return r


def _ham(v: int) -> int:
    r = (16 * v + 128) * v + 64
    if v >= 2:
        n = v // 7 + 2
        r -= (25 * n - 10) * n - 55
        if v >= 7:
            r -= 36
    return r


def qr(metin: str) -> list[list[bool]]:
    veri = metin.encode()
    for v in range(1, 11):
        sigar = (_ham(v) // 8 - _ECC[v] * _BLOK[v]) * 8
        if 4 + (16 if v >= 10 else 8) + 8 * len(veri) <= sigar:
            break
    else:
        raise ValueError("QR için metin uzun")
    bit = [int(x) for x in f"0100{len(veri):0{16 if v >= 10 else 8}b}" + "".join(f"{b:08b}" for b in veri)]
    bit += [0] * min(4, sigar - len(bit))
    bit += [0] * (-len(bit) % 8)
    kod = [int("".join(map(str, bit[i:i + 8])), 2) for i in range(0, len(bit), 8)]
    kod += [0xEC, 0x11] * ((sigar // 8 - len(kod)) // 2 + 1)
    kod = kod[:sigar // 8]
    # bloklar + EC, iç içe
    nb, ecc, ham = _BLOK[v], _ECC[v], _ham(v) // 8
    kisa_n, kisa = nb - ham % nb, ham // nb
    bloklar, k = [], 0
    for i in range(nb):
        d = kod[k:k + kisa - ecc + (0 if i < kisa_n else 1)]
        k += len(d)
        e = _rs(d, ecc)
        bloklar.append(d + ([0] if i < kisa_n else []) + e)
    son = [b[i] for i in range(len(bloklar[0])) for j, b in enumerate(bloklar) if i != kisa - ecc or j >= kisa_n]
    # matris
    n = v * 4 + 17
    m = [[False] * n for _ in range(n)]
    f = [[False] * n for _ in range(n)]

    def koy(x, y, d):
        m[y][x], f[y][x] = d, True

    for i in range(n):
        koy(6, i, i % 2 == 0)
        koy(i, 6, i % 2 == 0)
    for cx, cy in ((3, 3), (n - 4, 3), (3, n - 4)):
        for dy in range(-4, 5):
            for dx in range(-4, 5):
                if 0 <= cx + dx < n and 0 <= cy + dy < n:
                    koy(cx + dx, cy + dy, max(abs(dx), abs(dy)) not in (2, 4))
    if v > 1:
        na = v // 7 + 2
        adim = (v * 8 + na * 3 + 5) // (na * 4 - 4) * 2
        hiza = [6] + sorted(n - 7 - i * adim for i in range(na - 1))
        for i, ax in enumerate(hiza):
            for j, ay in enumerate(hiza):
                if (i, j) in ((0, 0), (0, na - 1), (na - 1, 0)):
                    continue
                for dy in range(-2, 3):
                    for dx in range(-2, 3):
                        koy(ax + dx, ay + dy, max(abs(dx), abs(dy)) != 1)

    def bicim(maske):
        d = (0 << 3) | maske  # M = 00
        r = d
        for _ in range(10):
            r = (r << 1) ^ ((r >> 9) * 0x537)
        b = ((d << 10) | r) ^ 0x5412
        g = lambda i: (b >> i) & 1 == 1
        for i in range(6):
            koy(8, i, g(i))
        koy(8, 7, g(6))
        koy(8, 8, g(7))
        koy(7, 8, g(8))
        for i in range(9, 15):
            koy(14 - i, 8, g(i))
        for i in range(8):
            koy(n - 1 - i, 8, g(i))
        for i in range(8, 15):
            koy(8, n - 15 + i, g(i))
        koy(8, n - 8, True)

    bicim(0)
    if v >= 7:
        r = v
        for _ in range(12):
            r = (r << 1) ^ ((r >> 11) * 0x1F25)
        b = (v << 12) | r
        for i in range(18):
            d = (b >> i) & 1 == 1
            a, c = n - 11 + i % 3, i // 3
            koy(a, c, d)
            koy(c, a, d)
    i, sag = 0, n - 1
    while sag >= 1:
        if sag == 6:
            sag = 5
        for dik in range(n):
            for j in range(2):
                x = sag - j
                y = n - 1 - dik if ((sag + 1) & 2) == 0 else dik
                if not f[y][x] and i < len(son) * 8:
                    m[y][x] = (son[i >> 3] >> (7 - (i & 7))) & 1 == 1
                    i += 1
        sag -= 2
    maskeler = [lambda x, y: (x + y) % 2 == 0, lambda x, y: y % 2 == 0, lambda x, y: x % 3 == 0,
                lambda x, y: (x + y) % 3 == 0, lambda x, y: (x // 3 + y // 2) % 2 == 0,
                lambda x, y: x * y % 2 + x * y % 3 == 0, lambda x, y: (x * y % 2 + x * y % 3) % 2 == 0,
                lambda x, y: ((x + y) % 2 + x * y % 3) % 2 == 0]

    def uygula(k):
        for y in range(n):
            for x in range(n):
                if not f[y][x] and maskeler[k](x, y):
                    m[y][x] = not m[y][x]

    def ceza() -> int:  # ponytail: N1 (5+ dizi), N2 (2x2), N4 (denge); N3 (bulucu benzeri) yok
        p = 0
        for sat in (*m, *zip(*m)):
            say = 1
            for a, b in zip(sat, sat[1:]):
                if a == b:
                    say += 1
                else:
                    p += say - 2 if say >= 5 else 0
                    say = 1
            p += say - 2 if say >= 5 else 0
        p += 3 * sum(m[y][x] == m[y][x + 1] == m[y + 1][x] == m[y + 1][x + 1] for y in range(n - 1) for x in range(n - 1))
        koyu = sum(map(sum, m))
        return p + abs(koyu * 20 - n * n * 10) // (n * n) * 10

    en = None
    for k in range(8):
        uygula(k)
        bicim(k)
        p = ceza()
        if en is None or p < en[0]:
            en = (p, k)
        uygula(k)
    uygula(en[1])
    bicim(en[1])
    return m


def qr_svg(metin: str) -> str:
    m = qr(metin)
    n = len(m) + 8
    yol = "".join(f"M{x + 4} {y + 4}h1v1h-1z" for y, sat in enumerate(m) for x, d in enumerate(sat) if d)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}" shape-rendering="crispEdges">'
            f'<rect width="{n}" height="{n}" fill="#fff"/><path d="{yol}" fill="#000"/></svg>')


if __name__ == "__main__":  # öz denetim: RS (thonky "HELLO WORLD" 1-M örneği), biçim bitleri, sürüm bitleri
    assert _rs([32, 91, 11, 120, 209, 114, 220, 77, 67, 64, 236, 17, 236, 17, 236, 17], 10) == \
        [196, 35, 39, 119, 235, 215, 231, 226, 93, 23]
    q = qr("x" * 150)
    assert len(q) == 4 * 8 + 17, len(q)  # 150 bayt → sürüm 8
    print("guven: tamam")
