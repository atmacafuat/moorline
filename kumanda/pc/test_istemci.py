"""Kumanda çekirdeği uçtan uca testi (yalnız stdlib).
Çekirdek KUMANDA_KURU=1 ile çalışırken: python test_istemci.py [host]
Güç/ses/uygulama eylemleri kuru kipte yalnız kayda yazılır."""
import base64, hashlib, hmac, json, os, sys, time, urllib.request, urllib.error

HOST = sys.argv[1] if len(sys.argv) > 1 else "127.0.0.1"
URL = f"http://{HOST}:8790"


def istek(m, yol, govde=b"", basliklar=None):
    r = urllib.request.Request(URL + yol, data=govde if m == "POST" else None, method=m, headers=basliklar or {})
    try:
        with urllib.request.urlopen(r, timeout=5) as y:
            return y.status, json.loads(y.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def imzali(cihaz, anahtar, m, yol, veri=None, zaman=None, nonce=None, bozuk=False):
    govde = json.dumps(veri).encode() if veri is not None else b""
    z = str(zaman if zaman is not None else int(time.time()))
    n = nonce or os.urandom(16).hex()
    mesaj = f"{m}\n{yol}\n{z}\n{n}\n".encode() + govde
    imza = hmac.new(anahtar, mesaj, hashlib.sha256).hexdigest()
    if bozuk:
        imza = ("0" if imza[0] != "0" else "1") + imza[1:]
    return istek(m, yol, govde, {"X-Cihaz": cihaz, "X-Zaman": z, "X-Nonce": n, "X-Imza": imza})


hata = 0


def bekle(ad, kosul, ek=""):
    global hata
    print(("TAMAM " if kosul else "HATA  ") + ad, ek)
    hata += not kosul


YEREL = {"X-Yerel": "1"}


def yerel(m, yol, veri=None):
    return istek(m, "/yerel/" + yol, json.dumps(veri).encode() if veri is not None else b"", YEREL)


# --- /yerel: başlık, kod, eylemler, kuru çalıştır, kayıt ---
bekle("X-Yerel'siz durum 403", istek("GET", "/yerel/durum")[0] == 403)
bekle("X-Yerel'siz kod 403", istek("POST", "/yerel/kod")[0] == 403)
bekle("X-Yerel: 0 → 403", istek("GET", "/yerel/durum", basliklar={"X-Yerel": "0"})[0] == 403)
bekle("yabancı Host → 403", istek("GET", "/yerel/durum", basliklar={**YEREL, "Host": "kotu.example:8790"})[0] == 403)
s, d = yerel("GET", "durum")
bekle("GET durum kod üretmez", s == 200 and d["kod"] == "" and d["kalan"] == 0, d.get("kod"))
bekle("durum ad + ip", bool(d.get("ad")) and d.get("ip", "—") != "—", (d.get("ad"), d.get("ip")))
s, d = yerel("GET", "durum")
bekle("ikinci GET de boş", d["kod"] == "", d.get("kod"))

eslesmis = len(d["cihazlar"])
s, r = yerel("POST", "calistir", {"id": "anydesk", "kuru": True})
bekle("kuru çalıştır (uygulama)", s == 200 and r.get("durum") == "kuru" and "exe" in r, r)
s, r = yerel("POST", "calistir", {"id": "kapat"})
bekle("kuru varsayılan (güç)", r == {"durum": "kuru", "tur": "guc", "id": "kapat", "onay": True}, r)
s, r = yerel("POST", "calistir", {"id": "kilitle", "kuru": False})
bekle(f"PC'den kilitle ({eslesmis} cihaz, panik yok)", s == 200 and r.get("durum") == "basladi", r)
s, r = yerel("POST", "calistir", {"id": "olmayan", "kuru": False})
bekle("PC'den bilinmeyen", r.get("neden") == "bulunamadi", r)
bekle("çekirdek ayakta", yerel("GET", "durum")[0] == 200)
s, r = yerel("GET", "kayit")
bekle("kayit son satır PC", s == 200 and len(r["satirlar"]) <= 200 and any("kilitle | PC" in x for x in r["satirlar"][-3:]), r["satirlar"][-1:])

# --- /yerel: ses, parlaklık, medya, vazgeç (kuru: hiçbir şey değişmez) ---
s, r = yerel("GET", "ses")
bekle("yerel ses oku", s == 200 and "seviye" in r and "sessiz" in r, r)
s, r2 = yerel("POST", "ses", {"seviye": 30})
bekle("yerel ses ayarla (kuru: aynı kalır)", s == 200 and r2.get("seviye") == r.get("seviye"), r2)
bekle("yerel ses boş gövde 400", yerel("POST", "ses", {})[0] == 400)
bekle("durumda ses", "seviye" in yerel("GET", "durum")[1].get("ses", {}))
s, r = yerel("GET", "parlaklik")
bekle("parlaklık oku (değer ya da yok)", s == 200 and (isinstance(r.get("seviye"), int) or r.get("neden") == "yok"), r)
s, r = yerel("POST", "parlaklik", {"seviye": 50})
bekle("parlaklık ayarla (kuru)", s == 200 and "seviye" in r, r)
bekle("parlaklık alan 400", yerel("POST", "parlaklik", {})[0] == 400)
for i in ("oynat", "ileri", "geri"):
    bekle(f"medya {i}", yerel("POST", "medya", {"islem": i}) == (200, {"durum": "tamam"}))
s, r = yerel("GET", "medya")
bekle("medya oku (parça ya da boş)", s == 200 and "baslik" in r and isinstance(r.get("oynuyor"), bool) and (r["baslik"] is None or "sanatci" in r and "uygulama" in r), r)
bekle("medya bilinmeyen 400", yerel("POST", "medya", {"islem": "x"})[0] == 400)
bekle("vazgeç: bekleyen yok", yerel("POST", "vazgec", {})[1].get("neden") == "bekleyen yok")
s, r = yerel("POST", "calistir", {"id": "yeniden", "kuru": False})
bekle("PC'den yeniden: tek sayaç bekliyor", r == {"durum": "bekliyor", "sure": 5}, r)
bekle("PC'den vazgeç", yerel("POST", "vazgec", {})[1] == {"durum": "iptal", "id": "yeniden"})
time.sleep(5.5)
bekle("vazgeçilen uygulanmadı", not any("yeniden | uygulandı" in x for x in yerel("GET", "kayit")[1]["satirlar"][-5:]))

s, r = yerel("GET", "eylemler")
bekle("eylemler oku", s == 200 and any(x["id"] == "kapat" for x in r["eylemler"]), [x["id"] for x in r["eylemler"]])
ALAN = ("id", "ad", "simge", "exe", "arg", "surec")
eski = [{**{k: x[k] for k in ALAN}, "one": x.get("one", False)} for x in r["eylemler"] if x["tur"] == "uygulama"]
yeni = eski + [{"id": "deneme", "ad": "Deneme", "simge": "star", "exe": r"C:\Windows\notepad.exe", "arg": "", "surec": "notepad.exe", "one": False}]
s, r = yerel("POST", "eylemler", {"eylemler": yeni})
bekle("eylemler yaz", s == 200 and r.get("sayi") == len(yeni), r)
s, r = yerel("GET", "eylemler")
geri = [{**{k: x[k] for k in ALAN}, "one": x.get("one", False)} for x in r["eylemler"] if x["tur"] == "uygulama"]
bekle("gidiş-dönüş aynı", geri == yeni, [x["id"] for x in geri])
s, r = yerel("POST", "calistir", {"id": "deneme", "kuru": True})
bekle("yeni eylem kuru", r.get("var") is True, r)
for ad, bozuk in [("boş ad", {"ad": ""}), ("boş yol", {"exe": " "}), ("| içeren", {"arg": "a|b"}), ("güç id", {"id": "kapat"})]:
    s, r = yerel("POST", "eylemler", {"eylemler": eski + [{**yeni[-1], **bozuk}]})
    bekle(f"eylemler {ad} 400", s == 400 and r.get("sira") == len(eski), r)
s, r = yerel("POST", "eylemler", {"eylemler": yeni + [{**yeni[-1], "id": "x%d" % i, "ad": "x" * 60} for i in range(80)]})
bekle("8192 üstü gövde 413", s == 413, r)
s, r = yerel("GET", "eylemler")
bekle("413 sonrası dosya değişmedi", len([x for x in r["eylemler"] if x["tur"] == "uygulama"]) == len(yeni))
s, r = yerel("POST", "eylemler", {"eylemler": eski})
bekle("eski eylemler geri", s == 200, r)

s, k = yerel("POST", "kod")
bekle("POST kod üretir", s == 200 and len(k["kod"]) == 6 and k["kalan"] == 60, k)
s, d = yerel("GET", "durum")
bekle("GET aynı kodu döner", d["kod"] == k["kod"], d.get("kod"))
s, e = istek("POST", "/eslestir", json.dumps({"kod": d["kod"], "cihaz": "Test · Python"}).encode())
bekle("eşleş", s == 200 and "anahtar" in e, e.get("id"))
cid, key = e["id"], base64.b64decode(e["anahtar"])
s, e2 = istek("POST", "/eslestir", json.dumps({"kod": d["kod"], "cihaz": "x"}).encode())
bekle("kod tek kullanımlık", s == 401, e2)
bekle("eşleşince kod boş", yerel("GET", "durum")[1]["kod"] == "")

s, r = imzali(cid, key, "GET", "/durum")
bekle("imzalı /durum", s == 200 and any(x["id"] == "kapat" for x in r["eylemler"]), [x["id"] for x in r["eylemler"]])
print("      ses:", r["ses"])
bekle("yanlış imza 401", imzali(cid, key, "GET", "/durum", bozuk=True)[0] == 401)
bekle("eski zaman 401", imzali(cid, key, "GET", "/durum", zaman=int(time.time()) - 31)[0] == 401)
n = os.urandom(16).hex()
bekle("ilk nonce 200", imzali(cid, key, "GET", "/durum", nonce=n)[0] == 200)
bekle("tekrar nonce 401", imzali(cid, key, "GET", "/durum", nonce=n)[0] == 401)
s, r = imzali("yok123", key, "GET", "/durum")
bekle("bilinmeyen cihaz 401", s == 401 and r.get("hata") == "cihaz", r)
s, r = istek("GET", "/durum")
bekle("imzasız 401", s == 401, r)

s, r = imzali(cid, key, "POST", "/ses", {"islem": "+"})
bekle("/ses +", s == 200 and "seviye" in r, r)
s, r = imzali(cid, key, "POST", "/calistir", {"id": "kilitle"})
bekle("kilitle (kuru)", r.get("durum") == "basladi", r)
s, r = imzali(cid, key, "POST", "/calistir", {"id": "anydesk"})
bekle("anydesk (kuru)", r.get("durum") in ("basladi", "zaten"), r)
s, r = imzali(cid, key, "POST", "/calistir", {"id": "olmayan"})
bekle("bilinmeyen eylem", r.get("neden") == "bulunamadi", r)
s, r = imzali(cid, key, "POST", "/calistir", {"id": "kapat"})
bekle("kapat bekliyor", r == {"durum": "bekliyor", "sure": 5}, r)
s, r = imzali(cid, key, "POST", "/vazgec", {"id": "kapat"})
bekle("vazgeç", r.get("durum") == "iptal", r)

# "kod tek kullanımlık" denemesi 1. yanlıştı; 4 tane daha → toplam 5
for i in range(2, 6):
    s, r = istek("POST", "/eslestir", json.dumps({"kod": "000000", "cihaz": "x"}).encode())
    bekle(f"yanlış kod {i} → 401", s == 401, r)
s, r = istek("POST", "/eslestir", json.dumps({"kod": "000000", "cihaz": "x"}).encode())
bekle("6. deneme kilit 429", s == 429 and r.get("hata") == "kilit", r)

s, d = yerel("GET", "durum")
bekle("cihaz listede", any(c["id"] == cid for c in d["cihazlar"]), d["cihazlar"])
yerel("POST", "kaldir", {"id": cid})
bekle("kaldırılan cihaz 401", imzali(cid, key, "GET", "/durum")[0] == 401)

print("\nSONUÇ:", "hepsi geçti" if not hata else f"{hata} hata")
sys.exit(1 if hata else 0)
