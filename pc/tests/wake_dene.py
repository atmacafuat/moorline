"""Wake uçtan uca deneme: gerçek Göz TLS ucu (127.0.0.1:8801) + helm/wake.py + sahte telefon istemcisi, geçici klasörde.

  py -3.13 pc/tests/wake_dene.py [MB]     varsayılan 1024 MB (telefon→PC ve PC→telefon, sha256 karşılaştırmalı)
Telefon QR eşleşmesinin sunucu tarafıyla eşleşir (guven.py), PC onaylar; istekler Bearer jetonla. Gerçek veriye dokunmaz.
"""
import base64, hashlib, http.client, json, os, socket, ssl, sys, tempfile, threading, time, urllib.parse
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")  # cp1252 konsolda "GEÇTİ" yazarken çökmesin

MB = int(sys.argv[1]) if len(sys.argv) > 1 else 1024
if os.environ.get("MOORLINE_EXE"):
    from wake_exe_dene import run
    run(MB)
    sys.exit(0)
TMP = Path(tempfile.mkdtemp(prefix="wake-dene-"))
os.environ.update(WAKE_KLASOR=str(TMP / "Wake"), WAKE_PORT="8803", MOORLINE_VERI=str(TMP), GOZ_DENEME="1", GOZ_PORT="8801")
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "helm"))
import goz, guven, wake  # noqa: E402

TLS = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
TLS.check_hostname, TLS.verify_mode = False, ssl.CERT_NONE  # sabitleme test_guvenlik.py'de
guven.eslestirme_ac(8801, ["127.0.0.1"], "DENEME-PC")
_k, _e = guven.eslestir(base64.urlsafe_b64encode(guven.ESLESME["sir"]).decode(), "iPhone", "127.0.0.1")
CIHAZ, CID = _e["jeton"], _e["cihaz"]
guven.onayla(CID)

wake.KAYIT = TMP / "wake.json"
wake.SPOOL = TMP / "wake-giden.txt"
S = wake.Sayfa()
goz.DINLEYICI.ac()
assert goz.DINLEYICI.acik, goz.DINLEYICI.hata
HEDEF = TMP / "Wake"
SONUC = []


def iste(yontem, yol, govde=None, bas=None, cihaz=CIHAZ):
    c = http.client.HTTPSConnection("127.0.0.1", 8801, timeout=120, blocksize=1 << 20, context=TLS)
    h = {"Authorization": "Bearer " + cihaz} if cihaz else {}
    h.update(bas or {})
    c.request(yontem, yol, body=govde, headers=h)
    r = c.getresponse()
    return r, c


def yolla(ad, veri, oid=None, cihaz=CIHAZ):
    h = {"X-Ad": urllib.parse.quote(ad), "X-Id": oid or os.urandom(8).hex()}
    if isinstance(veri, Path):
        h["Content-Length"] = str(veri.stat().st_size)
        with open(veri, "rb") as f:
            r, c = iste("POST", "/wake/al", f, h, cihaz)
            b = r.read()
    else:
        r, c = iste("POST", "/wake/al", veri, h, cihaz)
        b = r.read()
    c.close()
    return r.status, json.loads(b or b"{}")


def dogru(ad, kosul, ek=""):
    SONUC.append((ad, bool(kosul)))
    print(("GEÇTİ " if kosul else "KALDI ") + ad + (f"  {ek}" if ek else ""), flush=True)


def ozet(p: Path):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        while b := f.read(1 << 22):
            h.update(b)
    return h.hexdigest()


def kaynak_yap(p: Path, mb: int):
    blok = os.urandom(1 << 20)
    with open(p, "wb") as f:
        for i in range(mb):
            f.write(blok[i % 256:] + blok[:i % 256])  # her MB farklı
    return ozet(p)


try:
    # 1) telefon -> PC, büyük dosya
    kay = TMP / "kaynak.bin"
    oz = kaynak_yap(kay, MB)
    t = time.time()
    k, j = yolla("büyük video.mov", kay)
    sn = time.time() - t
    son = HEDEF / "büyük video.mov"
    dogru(f"{MB} MB telefon→PC", k == 200 and son.exists() and ozet(son) == oz, f"{MB / sn:.0f} MB/s (istemci) · sunucu {wake.D['gelen'][0]['hiz']} MB/s")
    son.unlink()

    # 2) kesilen aktarım: başlık 100 MB der, 10 MB gönderip kopar
    s = TLS.wrap_socket(socket.create_connection(("127.0.0.1", 8801)))
    s.sendall(f"POST /wake/al HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {CIHAZ}\r\nX-Ad: yarim.mov\r\nX-Id: kesik1\r\nContent-Length: {100 << 20}\r\n\r\n".encode())
    s.sendall(os.urandom(10 << 20))
    time.sleep(.5)
    yarim_var = any(HEDEF.glob(".wake-*.yarim"))
    s.close()
    time.sleep(1)
    dogru("kesilen aktarım yarım bırakmıyor", yarim_var and not list(HEDEF.glob(".wake-*")) and not (HEDEF / "yarim.mov").exists(),
          "yazarken yarım vardı, koptuktan sonra yok")

    # 3) ad çakışması
    a = [yolla("not.txt", b"bir")[1].get("ad"), yolla("not.txt", b"iki")[1].get("ad"), yolla("NOT.txt", b"uc")[1].get("ad")]
    dogru("ad çakışması yeni ad", a == ["not.txt", "not (2).txt", "NOT (3).txt"] and (HEDEF / "not.txt").read_bytes() == b"bir", str(a))

    # 4) kötü adlar: yol geçişi, ayrılmış ad, ADS, mutlak yol
    kotu = ["../../kotu1.txt", "..\\..\\kotu2.txt", "C:\\Windows\\kotu3.dll", "CON", "a.txt:gizli", "..", "/etc/passwd"]
    adlar = [yolla(x, b"k")[1].get("ad") for x in kotu]
    disari = [p for p in TMP.rglob("*") if p.is_file() and HEDEF not in p.parents and p.parent not in (TMP, TMP / "guven")]
    dogru("kötü ad temizleniyor, klasör dışına yazılmıyor",
          all(adlar) and not disari and all((HEDEF / x).exists() for x in adlar), str(adlar))

    # 5) eşleşmesiz cihaz (yanlış jeton), jetonsuz
    k1, _ = yolla("x.txt", b"x", cihaz="baska-cihaz")
    k2, _ = yolla("y.txt", b"y", cihaz="")
    r, c = iste("GET", "/wake/kuyruk", cihaz="baska-cihaz"); r.read(); c.close()
    dogru("eşleşmesiz cihaz reddi", (k1, k2, r.status) == (401, 401, 401) and not (HEDEF / "x.txt").exists(),
          f"{k1} {k2} kuyruk {r.status}")

    # 6) aynı X-Id iki kez: tek dosya
    j1, j2 = yolla("tek.txt", b"1", oid="ayni-id")[1], yolla("tek.txt", b"1", oid="ayni-id")[1]
    dogru("yinelenen gönderim tek dosya", j1 == j2 and not (HEDEF / "tek (2).txt").exists())

    # 7) PC -> telefon: sağ tık yolu (spool → Gönder penceresi → Gönder) + kuyruk + indirme + aldım
    wake.spool_ekle([kay, kay])
    yollar = wake.topla()
    dogru("sağ tık sırası tekilleşiyor", yollar == [str(kay.resolve())] and not wake.SPOOL.exists(), str(yollar))
    wake.ekle(yollar)
    r, c = iste("GET", "/wake/kuyruk"); l = json.loads(r.read())["ogeler"]; c.close()
    oge = l[0] if l else {}
    t = time.time()
    r, c = iste("GET", f"/wake/dosya/{oge.get('id')}")
    h, n = hashlib.sha256(), 0
    while b := r.read(1 << 22):
        h.update(b); n += len(b)
    c.close()
    sn = time.time() - t
    r, c = iste("POST", f"/wake/aldim/{oge.get('id')}", b""); r.read(); c.close()
    g = wake.bul(oge.get("id", ""))
    dogru(f"{MB} MB PC→telefon (sağ tık kuyruğu)", oge.get("boy") == MB << 20 and h.hexdigest() == oz and g and g["durum"] == "gitti",
          f"{MB / sn:.0f} MB/s (istemci) · sunucu {g and g['hiz']} MB/s")
    r, c = iste("GET", "/wake/kuyruk"); l2 = json.loads(r.read())["ogeler"]; c.close()
    dogru("gidenden sonra kuyruk boş", l2 == [])

    # 8) durum() arayüz verisi
    d = S.durum()
    dogru("arayüz durumu", d["acik"] and len(d["gelen"]) >= 10 and d["giden"][0]["durum"] == "gitti" and "yol" not in d["giden"][0])

    # ---------- küçük pencere (pencere açılmadan aynı arka uç: wake.Kucuk) ----------
    def kuyruk():
        r, c = iste("GET", "/wake/kuyruk"); l = json.loads(r.read())["ogeler"]; c.close(); return l

    def indir(oid, en_cok=None, yavas=0):
        """Sahte telefon indirir: en_cok bayttan sonra koparır; yavas: parça başı bekleme."""
        r, c = iste("GET", f"/wake/dosya/{oid}")
        h, n = hashlib.sha256(), 0
        try:
            while b := r.read(1 << 20):
                h.update(b); n += len(b)
                if en_cok and n >= en_cok:
                    break
                time.sleep(yavas)
        except (OSError, http.client.HTTPException):
            pass
        if en_cok:
            c.sock.shutdown(socket.SHUT_RDWR)
        c.close()
        return r.status, n, h.hexdigest()

    def aldim(oid):
        r, c = iste("POST", f"/wake/aldim/{oid}", b""); r.read(); c.close()

    def bekle(kosul, sn=10):
        son = time.time() + sn
        while time.time() < son and not kosul():
            time.sleep(.05)
        return kosul()

    # 9) Gönder: çoklu dosya, hazır → aktarım (telefon kapalı: bekliyor) → bitti; toplam ve sayılar
    g = TMP / "gonder"; g.mkdir()
    f = [g / "klip.mp4", g / "afis.png", g / "notlar.txt"]
    f[0].write_bytes(os.urandom(3 << 20)); f[2].write_bytes(b"not" * 1000)
    from PIL import Image
    Image.new("RGB", (400, 300), (200, 80, 40)).save(f[1])
    k = wake.Kucuk("gonder", [*f, g / "olmayan.bin"]); k._ac()
    once_n = len(wake.D["giden"])
    d0 = k.durum()
    dogru("Gönder hazır: 3 dosya, önizleme, cihaz, kuyruğa girmedi", d0["hal"] == "hazir" and len(d0["ogeler"]) == 3
          and d0["toplam"] == sum(x.stat().st_size for x in f) and d0["ogeler"][1]["onz"].startswith("data:image/jpeg")
          and d0["cihazlar"] and len(wake.D["giden"]) == once_n, f"{d0['hal']} {len(d0['ogeler'])} cihaz={d0['cihazlar']}")
    d1 = k.gonder()
    dogru("Gönder → aktarım, hepsi bekliyor", d1["hal"] == "aktarim" and [o["durum"] for o in d1["ogeler"]] == ["bekliyor"] * 3 and d1["biten"] == 0)
    l = {o["id"]: o for o in kuyruk()}
    ok = all(i in l for i in k._ids)
    for i in k._ids[:2]:
        indir(i); aldim(i)
    d2 = k.durum()
    dogru("kısmi: 2/3 tamam, aktarım sürüyor", ok and d2["hal"] == "aktarim" and [o["durum"] for o in d2["ogeler"]].count("tamam") == 2)
    indir(k._ids[2])
    bekle(lambda: k.durum()["ogeler"][2]["durum"] != "gidiyor", 5)  # TLS: sunucu akışı istemciden az sonra kapatır
    d3 = k.durum()
    aldim(k._ids[2]); d4 = k.durum()
    dogru("akış bitti → kaydediliyor → aldım → bitti", d3["ogeler"][2]["durum"] == "kaydediliyor" and d4["hal"] == "bitti"
          and d4["biten"] == d4["toplam"] and d4["sure"] >= 0, f"{d3['ogeler'][2]['durum']} → {d4['hal']}")
    ana = S.durum()
    dogru("ana Helm aynı listeyi görüyor", all(any(o["id"] == i and o["durum"] == "gitti" for o in ana["giden"]) for i in k._ids))
    k.kapat()
    dogru("kapat → pencere listesinden çıkar", k._anahtar not in wake.PENCERE)

    # 10) Gönder hata: telefon akışın ortasında koparır → hata "Bağlantı koptu" → Yeniden dene → yeniden sunulur
    buyuk = g / "buyuk.bin"; buyuk.write_bytes(os.urandom(64 << 20))
    k = wake.Kucuk("gonder", [buyuk]); k._ac(); k.gonder()
    indir(k._ids[0], en_cok=4 << 20)
    bekle(lambda: k.durum()["hal"] == "hata")
    d = k.durum()
    gizli = k._ids[0] not in [o["id"] for o in kuyruk()]
    k.yeniden()
    dogru("hata → Yeniden dene", d["hal"] == "hata" and d["ogeler"][0]["neden"] == "Bağlantı koptu" and gizli
          and k._ids[0] in [o["id"] for o in kuyruk()] and k.durum()["hal"] == "aktarim", f"{d['hal']} {d['ogeler'][0].get('neden')}")

    # 11) Gönder Vazgeç: akış sürerken → öğe silinir, telefon eksik alır
    sonuc = {}
    t = threading.Thread(target=lambda: sonuc.update(r=indir(k._ids[0], yavas=.02)))
    t.start()
    bekle(lambda: k._ids[0] in wake.CANLI and wake.CANLI[k._ids[0]]["alinan"] > 0)
    k.vazgec(); t.join(20)
    dogru("Vazgeç akışı keser, öğe kalkar", wake.bul(k._ids[0]) is None and sonuc.get("r", (0, 1 << 30))[1] < 64 << 20
          and k.durum()["ogeler"] == [], f"alınan {sonuc.get('r', (0, 0))[1] >> 20} MB")
    k.kapat()

    # 12) Al: telefondan gelince pencere (oturum), klasör değiştir (biten taşınır), tür kuralı, sonraki oturumda kural
    wake.PENCERE.clear()
    yolla("IMG_1.HEIC", b"h" * 5000)
    bekle(lambda: "al" in wake.PENCERE)
    al = wake.PENCERE.get("al")
    da = al.durum() if al else {}
    dogru("Al penceresi açıldı, varsayılan klasör", al and da["hal"] == "bitti" and da["klasor"] == str(HEDEF)
          and da["ogeler"][0]["ad"] == "IMG_1.HEIC" and da["turler"] == ["HEIC"] and not da["kural"],
          str({x: da.get(x) for x in ("hal", "klasor_kisa", "turler")}))
    foto = TMP / "Fotolar"
    al.klasor_sec(str(foto))
    tasindi = (foto / "IMG_1.HEIC").exists() and not (HEDEF / "IMG_1.HEIC").exists()
    yolla("IMG_2.HEIC", b"i" * 5000)
    dogru("klasör değişti: biten taşındı, sonraki aynı oturumda oraya", tasindi and (foto / "IMG_2.HEIC").exists()
          and len(al.durum()["ogeler"]) == 2 and al.durum()["klasor"] == str(foto) and wake.D["son"][0] == str(foto))
    al.kural(True)
    dogru("tür kuralı açık (kalıcı)", wake.D["kural"].get(".heic") == str(foto) and al.durum()["kural"]
          and json.loads(wake.KAYIT.read_text(encoding="utf-8"))["kural"][".heic"] == str(foto))
    al.kapat()
    yolla("IMG_3.heic", b"j" * 10); yolla("rapor.pdf", b"k" * 10)
    bekle(lambda: "al" in wake.PENCERE and len(wake.PENCERE["al"]._ids) == 2)
    dogru("yeni oturum: HEIC kurala, PDF varsayılana", (foto / "IMG_3.heic").exists() and (HEDEF / "rapor.pdf").exists())
    a2 = wake.PENCERE["al"]
    a2.kural(False)
    dogru("kural kapandı", ".heic" not in wake.D["kural"] and ".pdf" not in wake.D["kural"])
    a2.kapat()

    # 13) Al aktarım sürerken: klasör değişirse bitince oraya; Vazgeç yarım bırakmaz; kopma Al'da hata gösterir
    def yavas_yolla(ad, mb, oid, kopar=False):
        s = TLS.wrap_socket(socket.create_connection(("127.0.0.1", 8801)))
        s.sendall((f"POST /wake/al HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {CIHAZ}\r\nX-Ad: {urllib.parse.quote(ad)}\r\nX-Id: {oid}\r\n"
                   f"Content-Length: {mb << 20}\r\n\r\n").encode())
        try:
            for i in range(mb):
                if kopar and i == mb // 2:
                    break
                s.sendall(os.urandom(1 << 20)); time.sleep(.03)
            if not kopar:
                s.settimeout(10); s.recv(1000)
        except OSError:
            pass
        s.close()
    t = threading.Thread(target=yavas_yolla, args=("video.mov", 40, "yavas1")); t.start()
    bekle(lambda: "al" in wake.PENCERE and "yavas1" in wake.CANLI and wake.CANLI["yavas1"]["alinan"] > 2 << 20)
    a3 = wake.PENCERE["al"]
    ara = a3.durum()
    vid = TMP / "Videolar"
    a3.klasor_sec(str(vid)); t.join(30)
    dogru("aktarım sürerken klasör değişti → bitince yeni klasörde", ara["hal"] == "aktarim" and 0 < ara["biten"] < ara["toplam"] and ara["hiz"] > 0
          and (vid / "video.mov").exists() and (vid / "video.mov").stat().st_size == 40 << 20 and a3.durum()["hal"] == "bitti",
          f"ara {ara['biten'] >> 20}/{ara['toplam'] >> 20} MB")
    t = threading.Thread(target=yavas_yolla, args=("iptal.mov", 40, "yavas2")); t.start()
    bekle(lambda: "yavas2" in wake.CANLI and wake.CANLI["yavas2"]["alinan"] > 0)
    a3.vazgec(); t.join(30)
    dogru("Al Vazgeç: dosya yok, yarım yok, listede yok", not (vid / "iptal.mov").exists() and not list(vid.glob(".wake-*"))
          and len(a3.durum()["ogeler"]) == 1)
    yavas_yolla("kopuk.mov", 10, "yavas3", kopar=True)
    bekle(lambda: a3.durum()["hal"] == "hata")
    dh = a3.durum()
    dogru("Al kopma → hata", dh["hal"] == "hata" and any(o.get("neden") == "Bağlantı koptu" for o in dh["ogeler"]) and not list(vid.glob(".wake-*")))
    a3.kapat()

    # 14) Klasör PC → telefon: diske zip yazılmaz, anında zip (chunked), içerik birebir
    import zipfile, io
    kl = TMP / "Tatil"; (kl / "Gün 1").mkdir(parents=True)
    (kl / "a.txt").write_bytes(b"merhaba"); (kl / "Gün 1" / "b.bin").write_bytes(os.urandom(3 << 20))
    k = wake.Kucuk("gonder", [kl]); k._ac()
    dz = k.durum()
    k.gonder()
    l = [o for o in kuyruk() if o["id"] == k._ids[0]]
    r, c = iste("GET", f"/wake/dosya/{k._ids[0]}")
    zb = r.read(); te = r.getheader("Transfer-Encoding"); c.close()
    aldim(k._ids[0])
    with zipfile.ZipFile(io.BytesIO(zb)) as z:
        icerik = {i.filename: z.read(i) for i in z.infolist()}
    dogru("klasör → tek zip, içerik aynı", dz["ogeler"][0]["klasor"] and l and l[0]["ad"] == "Tatil.zip" and te == "chunked"
          and icerik == {"Tatil/a.txt": b"merhaba", "Tatil/Gün 1/b.bin": (kl / "Gün 1" / "b.bin").read_bytes()}
          and k.durum()["hal"] == "bitti" and not list(TMP.rglob("*.zip")), f"{sorted(icerik)} {len(zb)} B")
    k.kapat()

    # 15) Klasör telefon → PC (zip'siz, dosya dosya X-Klasor), kötü yol dışarı çıkmaz
    def yolla_k(ad, veri, kl):
        r, c = iste("POST", "/wake/al", veri, {"X-Ad": urllib.parse.quote(ad), "X-Id": os.urandom(8).hex(), "X-Klasor": urllib.parse.quote(kl)})
        b = r.read(); c.close(); return r.status, json.loads(b or b"{}")
    yolla_k("1.jpg", b"1", "Tatil/Gün 1"); yolla_k("2.jpg", b"2", "Tatil/Gün 2"); yolla_k("3.jpg", b"3", "../../dis/..\\x")
    disari = [p for p in TMP.rglob("3.jpg") if HEDEF not in p.parents]
    dogru("telefon → PC klasör yapısı", (HEDEF / "Tatil" / "Gün 1" / "1.jpg").exists() and (HEDEF / "Tatil" / "Gün 2" / "2.jpg").exists()
          and (HEDEF / "dis" / "x" / "3.jpg").exists() and not disari)
    wake.PENCERE.pop("al", None)

    # 16) yer: Gönder imlecin yanında, Al sağ altta; ikisi de ekran içinde
    _, _, l_, t_, r_, b_ = wake._alan()
    s_ = wake.olcek()
    gx, gy = wake.yer("gonder", 360, 420); ax, ay = wake.yer("al", 360, 420)
    _, _, pl, pt, pr, pb = wake._alan((0, 0))
    dogru("pencere yerleri ekran içinde", l_ <= gx * s_ and (gx + 360) * s_ <= r_ + 2 and t_ <= gy * s_ and (gy + 420) * s_ <= b_ + 2
          and abs((ax + 360 + 16) * s_ - pr) < 3 * s_ and abs((ay + 420 + 16) * s_ - pb) < 3 * s_,
          f"gönder {gx},{gy} · al {ax},{ay} · ölçek {s_}")
    # 17) Sağ tık alt menü (HKCU, deneme kökü Software\WakeDene; gerçek menüye dokunmaz)
    import winreg, ctypes
    wake.ANAHTAR, wake.ANAHTAR_K = r"Software\WakeDene\*\shell\Wake", r"Software\WakeDene\Directory\shell\Wake"

    def agac(a):
        """{alt anahtar yolu: {değer: veri}} (yoksa {})."""
        out = {}
        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, a) as k:
                i, d = 0, {}
                while True:
                    try:
                        n, v, _ = winreg.EnumValue(k, i); d[n] = v; i += 1
                    except OSError:
                        break
                out[""] = d
                i, alt = 0, []
                while True:
                    try:
                        alt.append(winreg.EnumKey(k, i)); i += 1
                    except OSError:
                        break
            for s in alt:
                out.update({f"{s}\\{y}".rstrip("\\"): v for y, v in agac(a + "\\" + s).items()})
        except FileNotFoundError:
            pass
        return out

    def argv(cmd, yol):
        ctypes.windll.shell32.CommandLineToArgvW.restype = ctypes.POINTER(ctypes.c_wchar_p)
        n = ctypes.c_int()
        p = ctypes.windll.shell32.CommandLineToArgvW(cmd.replace("%1", yol), ctypes.byref(n))
        return [p[i] for i in range(n.value)]

    wake._yaz(wake.ANAHTAR, {"MUIVerb": "Wake ile gönder"}, "eski")  # eski tek komutlu yapı: Helm açılışında alt menüye geçer
    wake.sagtik_yenile()
    t1, t2 = agac(wake.ANAHTAR), agac(wake.ANAHTAR_K)
    alt = sorted(k for k in t1 if k.count("\\") == 1 and k.startswith("shell\\"))
    tuhaf = r"C:\Bir Klasör\a b & c.txt"
    a1 = argv(t1.get("shell\\c00\\command", {}).get("", ""), tuhaf)
    a2 = argv(t1.get("shell\\zsec\\command", {}).get("", ""), tuhaf)
    dogru("alt menü kuruldu: Wake ▸ iPhone ── Alıcı seç…", "command" not in t1 and t1[""]["MUIVerb"] == "Wake" and t1[""]["SubCommands"] == ""
          and alt == ["shell\\c00", "shell\\zsec"] and t1["shell\\c00"]["MUIVerb"] == "iPhone" and t1["shell\\c00"]["Icon"].endswith("telefon.ico")
          and t1["shell\\zsec"]["MUIVerb"] == "Alıcı seç…" and t1["shell\\zsec"]["CommandFlags"] == 0x20 and t2.keys() == t1.keys()
          and a1[1:] == [str(Path(wake.__file__).resolve()), "--cihaz", CID, "--gonder", tuhaf] and a2[2:] == ["--gonder", tuhaf]
          and wake.sagtik_var(), f"{alt} {a1[2:]}")
    asil = wake.cihazlar
    wake.cihazlar = lambda: []; wake.sagtik_yenile(); t3 = agac(wake.ANAHTAR)
    wake.cihazlar = asil; wake.sagtik_yenile(); t4 = agac(wake.ANAHTAR)
    dogru("eşleşme silinince cihaz menüden çıkar, gelince döner", "shell\\c00" not in t3 and t3["shell\\zsec"]["CommandFlags"] == 0
          and t4.keys() == t1.keys())
    asil = wake.cihazlar
    wake.cihazlar = lambda: [{"id": 'x" & calc', "ad": "kötü kimlik"}, {"id": "pc-1", "ad": '@ @C:\\x.dll,-1 & "a"\n', "tur": "pc"}]
    wake.sagtik_kur(); t5 = agac(wake.ANAHTAR)
    wake.cihazlar = asil
    m = t5.get("shell\\c00", {}).get("MUIVerb", "")
    dogru("kötü cihaz kimliği yazılmaz, ad @/& /satır sonu temiz", "shell\\c01" not in t5 and not m.startswith("@") and "&&" in m and "\n" not in m
          and argv(t5["shell\\c00\\command"][""], "f")[2:4] == ["--cihaz", "pc-1"] and t5["shell\\c00"]["Icon"].endswith("pc.ico"), repr(m))
    wake.sagtik_kaldir()
    dogru("kaldır: bütün alt anahtarlar gider", agac(wake.ANAHTAR) == {} and agac(wake.ANAHTAR_K) == {} and not wake.sagtik_var())

    # 18) Sağ tık ▸ cihaz: pencere açmadan doğrudan gönderim (hap), Alıcı seç… ayrı pencere, bilinmeyen cihaz pencereye düşer
    wake.PENCERE.clear()
    wake.spool_ekle([f[0], f[2]], CID); wake.spool_ekle([f[1]]); wake.spool_ekle([g / "buyuk.bin"], "baska")
    S.sagtik_geldi()
    dg = [p for p in wake.PENCERE.values() if p._dogrudan]
    sc = [p for p in wake.PENCERE.values() if not p._dogrudan]
    d = dg[0].durum() if dg else {}
    dogru("cihaza tık: kuyruğa girdi, hap, alıcı iPhone", len(dg) == 1 and d["hal"] == "aktarim" and d["pil"] and d["dogrudan"]
          and d["alici"]["ad"] == "iPhone" and len(d["ogeler"]) == 2 and all(i in [o["id"] for o in kuyruk()] for i in dg[0]._ids))
    ds = sc[0].durum() if sc else {}
    dogru("Alıcı seç… / bilinmeyen cihaz: pencere hazır, kuyrukta değil", len(sc) == 1 and ds["hal"] == "hazir" and len(ds["ogeler"]) == 2
          and not ds["pil"] and ds["alici"] is None)
    sc[0].gonder("bilinmeyen")
    dogru("bilinmeyen alıcı gönderim başlatmaz", sc[0].durum()["hal"] == "hazir")
    sc[0].kapat()
    for i in dg[0]._ids:
        indir(i); aldim(i)
    d = dg[0].durum()
    dogru("doğrudan gönderim uçtan uca bitti", d["hal"] == "bitti" and d["biten"] == d["toplam"] == f[0].stat().st_size + f[2].stat().st_size)
    dg[0].kapat()
except Exception:  # finally'deki sys.exit istisnayı yutmasın: yarıda kalan koşu geçmiş sayılmaz
    import traceback
    traceback.print_exc()
    SONUC.append(("beklenmeyen hata", False))
finally:
    S.kapat()
    goz.DINLEYICI.kapat()
    wake._sil_agac(r"Software\WakeDene")
    import shutil
    shutil.rmtree(TMP, ignore_errors=True)
    print(f"\n{sum(ok for _, ok in SONUC)}/{len(SONUC)} geçti")
    sys.exit(0 if all(ok for _, ok in SONUC) else 1)
