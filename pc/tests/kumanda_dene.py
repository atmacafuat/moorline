"""Moorline.exe içindeki Kumanda çekirdeği — EKRANSIZ protokol denemesi (docs/protocol-kumanda.md).
  MOORLINE_EXE=masaustu/target/release/Moorline.exe py -3.13 pc/tests/kumanda_dene.py
Exe pencere kurmadan (MOORLINE_PENCERESIZ), deneme kipinde, KURU (hiçbir eylem gerçekten çalışmaz), geçici APPDATA/veri,
portlar 8841-8843: gerçek 8790 çekirdeğine ve kullanıcı verisine dokunmaz. Sonda "Bitince kapat" exe'yi kapatır.
"""
import http.client, json, os, socket, subprocess, sys, tempfile, time
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
TMP = Path(tempfile.mkdtemp(prefix="kumanda-"))
KP, GP, YP = 8841, 8842, 8843
ESKI = TMP / "eski"
ESKI.mkdir()
(ESKI / "eylemler.txt").write_text("# eski\nnot|Not|doc|C:\\Windows\\notepad.exe||notepad.exe|\n", encoding="utf-8")
ORTAM = os.environ | dict(MOORLINE_VERI=str(TMP / "veri"), APPDATA=str(TMP / "appdata"), GOZ_DENEME="1", GOZ_PORT=str(GP),
                          GOZ_YEREL_PORT=str(YP), KUMANDA_PORT=str(KP), MOORLINE_KUMANDA="1", KUMANDA_KURU="1",
                          KUMANDA_ESKI=str(ESKI), MOORLINE_PENCERESIZ="1")
SONUC = []


def bak(ad, kosul, ek=""):
    SONUC.append(bool(kosul))
    print(("GEÇTİ " if kosul else "KALDI ") + ad + (f"  {ek}" if ek else ""), flush=True)


def bekle_port(p, sn=15):
    for _ in range(int(sn * 10)):
        try:
            socket.create_connection(("127.0.0.1", p), .2).close()
            return True
        except OSError:
            time.sleep(.1)
    return False


def istek(m, yol, govde=None, jeton=None, host=f"127.0.0.1:{KP}", ham=None):
    c = http.client.HTTPConnection("127.0.0.1", KP, timeout=5)
    b = ham if ham is not None else (json.dumps(govde).encode() if govde is not None else None)
    h = {"Host": host, "Content-Type": "application/json"}
    if jeton is not None:
        h["X-Yerel"] = jeton
    c.request(m, yol, b, h)
    r = c.getresponse()
    return r.status, json.loads(r.read() or b"{}")


(TMP / "veri" / "guven").mkdir(parents=True)  # yerel uç jetonu: exe üretmez, var olanı okur
(TMP / "veri" / "guven" / "yerel.jeton").write_text(os.urandom(32).hex(), encoding="ascii")


def kopru(yol, *a):
    yj = (TMP / "veri" / "guven" / "yerel.jeton").read_text(encoding="ascii").strip()
    c = http.client.HTTPConnection("127.0.0.1", YP, timeout=10)
    c.request("POST", "/deneme/kopru", json.dumps({"yol": yol, "args": a}), {"X-Yerel-Jeton": yj})
    return json.loads(c.getresponse().read()).get("r")


tutan = socket.create_server(("127.0.0.1", KP))  # açılışta port başka programda
exe = subprocess.Popen([os.environ["MOORLINE_EXE"]], env=ORTAM)
try:
    bekle_port(YP)
    time.sleep(1)
    bak("port doluyken Başlat başlatamaz", kopru("kumanda.baslat") is False)
    time.sleep(.5)
    tutan.close()
    kopru("kumanda.baslat")
    bak("çekirdek 127.0.0.1:%d'de açıldı" % KP, bekle_port(KP) and bekle_port(YP))
    jd = TMP / "appdata" / "Kumanda" / "yerel.jeton"  # port açıldıktan sonra yazılır
    for _ in range(50):
        if jd.exists() and jd.stat().st_size >= 64:
            break
        time.sleep(.1)
    J = jd.read_text(encoding="ascii").strip()
    bak("yerel.jeton yazıldı (64 hex)", len(J) == 64 and all(c in "0123456789abcdef" for c in J))
    s, d = istek("GET", "/yerel/durum", jeton=J)
    bak("GET /yerel/durum", s == 200 and d.get("ad") and "cpu" in d and "ram_mb" in d, d.get("ram_mb"))
    bak("yanlış jeton 403", istek("GET", "/yerel/durum", jeton="0" * 64) == (403, {"hata": "jeton"}))
    bak("jetonsuz 403", istek("GET", "/yerel/durum")[0] == 403)
    bak("yanlış Host 403 (DNS rebinding)", istek("GET", "/yerel/durum", jeton=J, host="evil.example:8841") == (403, {"hata": "host"}))
    bak("bilinmeyen yol 404", istek("GET", "/x", jeton=J)[0] == 404)
    s, d = istek("GET", "/yerel/eylemler", jeton=J)
    ids = [e["id"] for e in d.get("eylemler", [])]
    bak("eski eylemler.txt bir kez taşındı", ids[:1] == ["not"] and (TMP / "appdata" / "Kumanda" / "eylemler.txt").exists(), ids)
    bak("güç eylemleri yerleşik", ids[-4:] == ["kilitle", "uyku", "yeniden", "kapat"])
    liste = [{"id": "hesap", "ad": "Hesap", "simge": "x", "exe": r"C:\Windows\System32\calc.exe", "arg": "", "surec": "calc.exe"}]
    bak("POST /yerel/eylemler yazar", istek("POST", "/yerel/eylemler", {"eylemler": liste}, J) == (200, {"durum": "tamam", "sayi": 1}))
    bak("geçersiz eylem 400", istek("POST", "/yerel/eylemler", {"eylemler": [dict(liste[0], id="kilitle")]}, J)[0] == 400)
    bak("büyük gövde 413", istek("POST", "/yerel/eylemler", ham=b"x" * 9000, jeton=J)[0] == 413)
    s, d = istek("POST", "/yerel/calistir", {"id": "hesap"}, J)
    bak("kuru çalıştırma anlatır", d.get("durum") == "kuru" and d.get("var") is True, d)
    s, d = istek("POST", "/yerel/calistir", {"id": "yeniden", "kuru": False}, J)
    bak("yeniden başlat bekler", d == {"durum": "bekliyor", "sure": 5})
    bak("vazgeç iptal eder", istek("POST", "/yerel/vazgec", {}, J)[1] == {"durum": "iptal", "id": "yeniden"})
    s, d = istek("GET", "/yerel/kayit", jeton=J)
    bak("kayıt satırları", any("vazgeçildi" in x for x in d.get("satirlar", [])))
    bak("/yerel/cik süreci kapatmaz", istek("POST", "/yerel/cik", {}, J)[0] == 200 and (time.sleep(.5) or exe.poll() is None))

    d = kopru("kumanda.durum")
    bak("Kumanda sayfası içerideki çekirdeği görür", d and d.get("hal") == "canli", d and d.get("hal"))
    a = kopru("helm.ayarlar")
    bak("helm.ayarlar Rust'ta (5 bağımlılık + sürüm)", a and len(a["bagimlilik"]) == 5 and a["surum"], a and a["surum"])
    ps = Path(os.environ.get("SystemRoot", r"C:\Windows")) / r"System32\WindowsPowerShell\v1.0\powershell.exe"  # PATH yalnız System32 olabilir
    cocuk = subprocess.run([str(ps), "-NoProfile", "-Command",
                            f"(Get-CimInstance Win32_Process -Filter 'ParentProcessId={exe.pid}').Name"], capture_output=True, text=True).stdout
    bak("kumanda.exe başlatılmadı", "kumanda" not in cocuk.lower(), cocuk.split())
    kopru("helm.kapat", "bitince")  # Göz'de iş yok: hemen kapanır
    try:
        exe.wait(12)
    except subprocess.TimeoutExpired:
        pass
    bak("'Bitince kapat' iş yokken uygulamayı kapatır", exe.poll() is not None)
    bak("çekirdek süreçle kapandı", not bekle_port(KP, .5))
finally:
    if exe.poll() is None:
        exe.kill()
print(f"\n{sum(SONUC)}/{len(SONUC)} geçti")
sys.exit(0 if all(SONUC) else 1)
