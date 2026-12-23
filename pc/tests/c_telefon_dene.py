"""C paketi telefon uçları — exe kipi kara kutu (docs/C-PROTOKOL.md).
  MOORLINE_EXE=masaustu/target/x86_64-pc-windows-msvc/release/Moorline.exe py -3.13 pc/tests/c_telefon_dene.py
Exe ekransız (MOORLINE_PENCERESIZ), deneme kipi, geçici veri/APPDATA, KUMANDA_KURU=1. Gerçek pano yerine sahte pano
(deneme kipi), toast gösterilmez: son toast komutu goz.deneme_toast ile okunur.
"""
import base64, hashlib, hmac, http.client, json, secrets, socket, ssl, sys, tempfile, time
from pathlib import Path
from urllib.parse import parse_qs, urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parent))
from d4_exe_destek import Exe  # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
SONUC = []


def bak(ad, kosul, ek=""):
    SONUC.append(bool(kosul))
    print(("GEÇTİ " if kosul else "KALDI ") + ad + (f"  {ek}" if ek else ""), flush=True)


with Exe() as x:
    q = parse_qs(urlsplit(x.call("goz.eslestirme_ac")["metin"]).query)
    PIN, PORT = q["f"][0], x.gp

    def baglan():
        b = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        b.check_hostname, b.verify_mode = False, ssl.CERT_NONE
        c = http.client.HTTPSConnection("127.0.0.1", PORT, context=b, timeout=10)
        c.connect()
        assert hashlib.sha256(c.sock.getpeercert(binary_form=True)).hexdigest() == PIN
        return c

    def iste(yontem, yol, govde=None, jeton=None, bas=None):
        c = baglan()
        h = dict(bas or {})
        if jeton:
            h["Authorization"] = "Bearer " + jeton
        b = json.dumps(govde).encode() if isinstance(govde, dict) else govde
        if b is not None:
            h["Content-Type"] = "application/json"
        c.request(yontem, yol, b, h)
        r = c.getresponse()
        j = r.read()
        c.close()
        try:
            return r.status, json.loads(j or b"{}")
        except ValueError:
            return r.status, {}

    def ham_kod(yol, uzun, jeton):
        """Gövdesiz büyük Content-Length: yanıt gövde beklenmeden gelmeli."""
        b = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        b.check_hostname, b.verify_mode = False, ssl.CERT_NONE
        s = b.wrap_socket(socket.create_connection(("127.0.0.1", PORT), 5))
        s.settimeout(5)
        t = time.time()
        s.sendall(f"POST {yol} HTTP/1.1\r\nHost: x\r\nAuthorization: Bearer {jeton}\r\nContent-Length: {uzun}\r\n\r\n".encode())
        c = b""
        try:
            while b"\r\n" not in c and (p := s.recv(200)):
                c += p
        except OSError:
            pass
        s.close()
        return (int(c.split(b" ")[1]) if c.startswith(b"HTTP/") else 0), time.time() - t

    st, e = iste("POST", "/eslestir", {"sir": q["s"][0], "ad": "Deneme"})
    J, CID, KEY = e["jeton"], e["cihaz"], base64.b64decode(e["kumanda"])

    def kum(yol, govde=b"", yontem="POST"):
        z, n = str(int(time.time())), secrets.token_hex(16)
        imza = hmac.new(KEY, f"{yontem}\n{yol}\n{z}\n{n}\n".encode() + govde, "sha256").hexdigest()
        return iste(yontem, yol, govde or None, J, {"X-Zaman": z, "X-Nonce": n, "X-Imza": imza, "Content-Type": "application/json"})

    PIL = {"seviye": 18, "sarj": False, "dolu": False}
    bak("kimliksiz 401", iste("POST", "/telefon/pil", PIL) == (401, {"hata": "jeton"}))
    bak("yanlış jeton 401", iste("GET", "/telefon/pano", jeton="x" * 43) == (401, {"hata": "jeton"}))
    bak("onaysız 403", iste("POST", "/telefon/pil", PIL, J) == (403, {"hata": "onay"}))
    x.call("goz.cihaz_onayla", CID)

    # ---- pano ----
    bak("pano izni kapalı: GET 403 izin", iste("GET", "/telefon/pano", jeton=J) == (403, {"hata": "izin"}))
    bak("pano izni kapalı: POST 403 izin", iste("POST", "/telefon/pano", {"metin": "a"}, J) == (403, {"hata": "izin"}))
    x.call("goz.cihaz_izin", CID, "pano", True)
    k, t = ham_kod("/telefon/pano", 256 * 1024 + 1, J)
    bak("pano 256 KB üstü 413 (gövde beklenmeden)", k == 413 and t < 2, (k, round(t, 2)))
    bak("pano tam 256 KB kabul", iste("POST", "/telefon/pano", json.dumps({"metin": "y" * (256 * 1024 - 20)}).encode(), J)[0] == 200)
    x.call("goz.deneme_pano", "pc metni", False)
    st, p1 = iste("GET", "/telefon/pano", jeton=J)
    bak("PC → telefon: metin + kaynak pc", st == 200 and p1["metin"] == "pc metni" and p1["kaynak"] == "pc", p1)
    bak("değişmeyen pano: sürüm aynı", iste("GET", "/telefon/pano", jeton=J)[1]["surum"] == p1["surum"])
    st, y = iste("POST", "/telefon/pano", {"metin": "telefondan ğü"}, J)
    bak("telefon → PC: 200 + sürüm arttı", st == 200 and y["surum"] == p1["surum"] + 1, y)
    bak("telefon → PC: (sahte) PC panosuna yazıldı", x.call("goz.deneme_pano", None, False)["metin"] == "telefondan ğü")
    st, p2 = iste("GET", "/telefon/pano", jeton=J)
    bak("telefon metni geri yansımaz (kaynak telefon)", p2["kaynak"] == "telefon" and p2["surum"] == y["surum"], p2)
    x.call("goz.deneme_pano", "gizli parola", True)
    st, p3 = iste("GET", "/telefon/pano", jeton=J)
    bak("parola yöneticisi içeriği sayılmaz", p3["surum"] == p2["surum"] and p3["metin"] != "gizli parola", p3)
    x.call("goz.deneme_pano", "yeni pc", False)
    st, p4 = iste("GET", "/telefon/pano", jeton=J)
    bak("PC değişince sürüm +1, kaynak pc", p4["surum"] == p2["surum"] + 1 and p4["kaynak"] == "pc" and p4["metin"] == "yeni pc", p4)
    bak("bozuk JSON 400", iste("POST", "/telefon/pano", b"{x", J) == (400, {"hata": "govde"}))
    bak("eksik alan 400", iste("POST", "/telefon/pano", {"m": 1}, J) == (400, {"hata": "govde"}))

    # ---- pil ----
    k, t = ham_kod("/telefon/pil", 8193, J)
    bak("pil 8 KB üstü 413", k == 413 and t < 2, k)
    bak("pil 200", iste("POST", "/telefon/pil", PIL, J) == (200, {}))
    bak("pil geçersiz 400", iste("POST", "/telefon/pil", {"seviye": 101, "sarj": False, "dolu": False}, J)[0] == 400)
    d = x.call("goz.cihaz_durum")
    bak("pil çipe gider", d["eslesme"].get("pil", {}).get("seviye") == 18 and d["cihazlar"][0]["pil"]["sarj"] is False, d["eslesme"].get("pil"))

    # ---- bildirim telefon → PC ----
    say = lambda: x.call("goz.deneme_toast")  # noqa: E731
    t0 = say()["sayi"]
    bak("bildirim 200 + toast", iste("POST", "/telefon/bildirim", {"tur": "pil", "baslik": "Telefon pili düşük", "metin": "%18"}, J) == (200, {})
        and say()["sayi"] == t0 + 1)
    duz = say()["son"]
    KOTU = "a‘b’c‚d‛e'f\"g`h$(Get-Date)i;$env:X"
    iste("POST", "/telefon/bildirim", {"tur": "pano", "baslik": KOTU, "metin": "$(calc)"}, J)
    s = say()["son"]
    bak("toast betiği sabit (metin betiğe gömülmez)", s["args"] == duz["args"] and s["ortam"]["MOORLINE_TOAST_BASLIK"] == KOTU
        and s["ortam"]["MOORLINE_TOAST_METIN"] == "$(calc)", s["ortam"])
    bak("bildirim bilinmeyen tür 400", iste("POST", "/telefon/bildirim", {"tur": "x", "baslik": "a"}, J)[0] == 400)
    x.call("helm.bildirim", {"tel_pc": {"acik": False}})
    t1 = say()["sayi"]
    bak("ayar kapalı: 200 ama toast yok", iste("POST", "/telefon/bildirim", {"tur": "dosya", "baslik": "b", "metin": ""}, J) == (200, {})
        and say()["sayi"] == t1)
    x.call("helm.bildirim", {"tel_pc": {"acik": True, "tur": {"pil": False}}})
    iste("POST", "/telefon/bildirim", {"tur": "pil", "baslik": "b"}, J)
    bak("tür kapalı: toast yok", say()["sayi"] == t1)
    kodlar = [iste("POST", "/telefon/bildirim", {"tur": "dosya", "baslik": "c"}, J)[0] for _ in range(7)]  # önceki 4 geçerli istekle 11
    bak("dakikada 10 sınırı: 11. istek 429", kodlar == [200] * 6 + [429], kodlar)
    bak("429 gövdesi", iste("POST", "/telefon/bildirim", {"tur": "dosya", "baslik": "c"}, J) == (429, {"hata": "cok"}))
    k, _ = ham_kod("/telefon/bildirim", 8193, J)
    bak("bildirim 8 KB üstü 413", k == 413)

    # ---- bildirim PC → telefon ----
    st, b0 = iste("GET", "/telefon/bildirimler/0", jeton=J)
    bak("bildirimler/0: imleç (>0) + boş liste", st == 200 and b0["ogeler"] == [] and b0["son"] >= 1, b0)
    bak("bildirimler bozuk imleç 400", iste("GET", "/telefon/bildirimler/x", jeton=J)[0] == 400)
    f = Path(tempfile.mkdtemp(dir=x.tmp)) / "rapor.txt"
    f.write_text("x", encoding="utf-8")
    x.call("wake.ekle", [str(f)])
    st, b1 = iste("GET", f"/telefon/bildirimler/{b0['son']}", jeton=J)
    bak("PC → telefon varsayılan kapalı: kuyruk boş", b1 == {"son": b0["son"], "ogeler": []}, b1)
    x.call("helm.bildirim", {"pc_tel": {"acik": True}})
    x.call("wake.ekle", [str(f)])
    st, b2 = iste("GET", f"/telefon/bildirimler/{b0['son']}", jeton=J)
    o = b2["ogeler"]
    bak("açıkken Wake dosyası kuyruğa girer", b2["son"] == b0["son"] + 1 and len(o) == 1 and o[0]["tur"] == "dosya"
        and o[0]["metin"] == "rapor.txt" and o[0]["id"] == b2["son"], b2)
    bak("son = imleç: liste boş", iste("GET", f"/telefon/bildirimler/{b2['son']}", jeton=J)[1]["ogeler"] == [])

    # ---- PC'de aç (deneme kipinde açılmaz, kaydedilir) ----
    LINK = "https://Example.org/a,b?x=1&y=2"
    ac = lambda u: iste("POST", "/telefon/ac", {"url": u}, J)  # noqa: E731
    bak("ac izni varsayılan kapalı: 403", ac(LINK) == (403, {"hata": "izin"}) and x.call("goz.deneme_ac")["sayi"] == 0)
    x.call("goz.cihaz_izin", CID, "ac", True)
    KOTU_URL = ["file:///C:/Windows/win.ini", "javascript:alert(1)", "ms-settings:privacy", r"\\sunucu\p", "//sunucu/p", "https://a:b@example.org/",
                "https://example.org/a\nb", "https://example.org/" + "a" * 2048, "", None, 5]
    kotu = [ac(u) for u in KOTU_URL]
    bak("ac: http(s) dışı, UNC, parola, denetim karakteri, uzun: 400", kotu == [(400, {"hata": "url"})] * len(KOTU_URL), kotu)
    bak("ac: reddedilen açılmadı", x.call("goz.deneme_ac")["sayi"] == 0)
    bak("ac: geçerli 200, yeniden yazılmış adres açılır", ac(LINK) == (200, {})
        and x.call("goz.deneme_ac") == {"sayi": 1, "son": "https://example.org/a%2Cb?x=1&y=2"}, x.call("goz.deneme_ac"))
    kodlar = [ac("https://example.org/")[0] for _ in range(10)]
    bak("ac: dakikada 10, fazlası 429 ve açılmaz", kodlar == [200] * 9 + [429] and x.call("goz.deneme_ac")["sayi"] == 10, kodlar)
    x.call("goz.cihaz_izin", CID, "ac", False)
    bak("ac izni kapatılınca hemen 403", ac(LINK) == (403, {"hata": "izin"}))

    # ---- Kumanda conch ----
    bak("conch izinsiz 403", kum("/kumanda/calistir", b'{"id":"conch"}') == (403, {"hata": "izin"}))
    st, kd = kum("/kumanda/durum", yontem="GET")
    bak("izinsizken durumda conch yok", st == 200 and all(e["id"] != "conch" for e in kd["eylemler"]), kd)
    x.call("goz.cihaz_izin", CID, "conch", True)
    x.call("goz.cihaz_izin", CID, "kilitle", True)
    st, kd = kum("/kumanda/durum", yontem="GET")
    ids = [e["id"] for e in kd["eylemler"]]
    bak("durumda conch, güç eylemlerinden önce", {"id": "conch", "ad": "Conch", "simge": "hifispeaker", "tur": "uygulama"} in kd["eylemler"]
        and ids.index("conch") < ids.index("kilitle"), ids)
    bak("conch basladi", kum("/kumanda/calistir", b'{"id":"conch"}') == (200, {"durum": "basladi"}))
    bak("conch zaten", kum("/kumanda/calistir", b'{"id":"conch"}') == (200, {"durum": "zaten"}))
    bak("izin listesinde pano/conch", set(kd["izinler"]) >= {"pano", "conch"}, kd["izinler"])

    # ---- ortak pano geçmişi: A'nın metni B'ye geçmez ----
    q = parse_qs(urlsplit(x.call("goz.eslestirme_ac")["metin"]).query)
    st, e = iste("POST", "/eslestir", {"sir": q["s"][0], "ad": "İkinci"})
    J2 = e["jeton"]
    x.call("goz.cihaz_onayla", e["cihaz"])
    bak("geçmiş: izinsiz 403", iste("GET", "/telefon/pano/gecmis", jeton=J2) == (403, {"hata": "izin"}))
    x.call("goz.cihaz_izin", e["cihaz"], "pano", True)
    A_METNI = "yalnız A'nın"
    gor = lambda j: {o["metin"]: (o["kaynak"], o["cihaz"]) for o in iste("GET", "/telefon/pano/gecmis", jeton=j)[1]["ogeler"]}  # noqa: E731
    iste("POST", "/telefon/pano", {"metin": A_METNI}, J)
    pc = {o["metin"]: (o["kaynak"], o["cihaz"]) for o in x.call("helm.pano_gecmis")["ogeler"]}
    bak("geçmiş: telefonun metni PC'de adıyla", pc.get(A_METNI) == ("telefon", "Deneme"), pc.get(A_METNI))
    bak("geçmiş: A kendi metnini ve PC'ninkini görür", gor(J).get(A_METNI) == ("telefon", "Deneme") and gor(J).get("yeni pc") == ("pc", ""))
    bak("geçmiş: B yalnız PC'ninkini görür", A_METNI not in gor(J2) and gor(J2).get("yeni pc") == ("pc", "") and all(v[0] == "pc" for v in gor(J2).values()))
    x.call("goz.deneme_pano", "araya giren", False)
    iste("GET", "/telefon/pano", jeton=J2)
    x.call("goz.deneme_pano", A_METNI, False)  # Pano sayfasından geri kopya
    st, p5 = iste("GET", "/telefon/pano", jeton=J2)
    bak("A'nın metni PC'de geri kopyalanınca da B'ye geçmez", A_METNI not in gor(J2) and p5["metin"] is None and p5["kaynak"] == "telefon", p5)
    bak("geçmiş: parola yöneticisi kopyası yok", "gizli parola" not in str(x.call("helm.pano_gecmis")))

print(f"\n{sum(SONUC)}/{len(SONUC)} geçti")
sys.exit(0 if all(SONUC) else 1)
