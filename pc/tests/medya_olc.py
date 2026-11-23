"""Madde 1 ölçümü: gerçek iPhone, BT. ses.exe headless; pencere yok, kısayol yok."""
import json, os, subprocess, sys, threading, time
sys.stdout.reconfigure(encoding="utf-8")
EXE = r"C:\AI\Projeler\uygulamalar\moorline\pc\ses\bin\Release\net10.0-windows10.0.19041.0\ses.exe"
p = subprocess.Popen([EXE, "--headless"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                     env=dict(os.environ, SES_KISAYOL="0"), creationflags=0x08000000)
SON, OLAY = {}, []


def oku():
    for s in p.stdout:
        m = json.loads(s)
        if m.get("tur") == "durum":
            SON.clear(); SON.update(m)
        else:
            OLAY.append(m)


threading.Thread(target=oku, daemon=True).start()


def k(**d):
    p.stdin.write((json.dumps(d) + "\n").encode()); p.stdin.flush()


def ozet(t):
    b, m = SON.get("bt", {}), SON.get("medya", {})
    print(f"[{t}] bt={b.get('asama')} {b.get('ad')} hata={b.get('hata')} ses_oturum={b.get('ses_oturum')} | medya destek={m.get('destek')} "
          f"kaynak={m.get('kaynak')!r} kaynaklar={m.get('kaynaklar')} baslik={m.get('baslik')!r} sanatci={m.get('sanatci')!r} "
          f"caliyor={m.get('caliyor')} kapak_no={m.get('kapak_no')}", flush=True)


try:
    time.sleep(1)
    k(komut="yol", yol="bt")
    time.sleep(3)
    ozet("bt izle")
    cih = [c for c in SON.get("bt", {}).get("cihazlar", []) if "iPhone" in c["ad"]]
    print("cihazlar:", SON.get("bt", {}).get("cihazlar"))
    if not cih:
        sys.exit("iPhone A2DP kaynak listesinde yok")
    k(komut="bt_baglan", id=cih[0]["id"])
    for i in range(60):
        time.sleep(1.5); ozet(f"{(i + 1) * 1.5:.0f}s")
        if SON.get("medya", {}).get("destek") and SON["medya"].get("baslik"):
            break
    kap = [m for m in OLAY if m.get("ad") == "kapak"]
    print("kapak olayları:", [(m["no"], m["tip"], len(m["veri"])) for m in kap])
    if SON.get("medya", {}).get("destek"):
        c0 = SON["medya"]["caliyor"]
        k(komut="medya", eylem="oynat"); time.sleep(2.5); ozet("oynat/durdur 1"); c1 = SON["medya"]["caliyor"]
        k(komut="medya", eylem="oynat"); time.sleep(2.5); ozet("oynat/durdur 2 (geri al)"); c2 = SON["medya"]["caliyor"]
        print(f"çalma durumu: {c0} -> {c1} -> {c2}")
        b0 = SON["medya"]["baslik"]
        k(komut="medya", eylem="gec"); time.sleep(3); ozet("geç")
        k(komut="medya", eylem="geri"); time.sleep(3); ozet("geri")
        print("geç başlık değişti:", b0, "->", SON["medya"]["baslik"])
    print("hatalar:", [m for m in OLAY if m.get("tur") == "hata"])
finally:
    k(komut="bt_kes"); time.sleep(1); ozet("kesildi")
    k(komut="cik"); p.wait(5)
