"""Kaldığı yerden yükleme (TRANSFER-PLAN 3. madde) uçtan uca: geçici klasörde gerçek Isleyici, 127.0.0.1:8799.
Gerçek gelen/, ilham/ ve kuyruğa dokunmaz. Çalıştır: py -3.11 tasarim/yenileme/test_devam.py"""
import http.client, pathlib, socket, sys, tempfile, threading, time
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2]))
import goz

t = pathlib.Path(tempfile.mkdtemp())
goz.GELEN, goz.ISLENEN, goz.KOK = t / "gelen", t / "islenen.txt", t
goz.GELEN.mkdir()
goz.parti_kaydet = lambda *a, **k: None           # parti kaydı bu testin konusu değil
goz.SIRA = __import__("queue").Queue()
srv = goz.ThreadingHTTPServer(("127.0.0.1", 8799), goz.Isleyici)
threading.Thread(target=srv.serve_forever, daemon=True).start()
VERI = bytes(range(256)) * 40  # 10240 bayt
OID = "a1b2c3d4-0000-4000-8000-000000000001"


def head():
    c = http.client.HTTPConnection("127.0.0.1", 8799); c.request("HEAD", f"/oge/{OID}")
    r = c.getresponse(); r.read(); return int(r.getheader("X-Alinan"))


def post(govde, bas=0):
    c = http.client.HTTPConnection("127.0.0.1", 8799)
    c.request("POST", "/oge", govde, {"X-Id": OID, "X-Tur": "video", "X-Ad": "a.mp4", "X-Baslangic": str(bas)})
    r = c.getresponse(); r.read(); return r.status


try:
    assert head() == 0
    # yarıda kopan yükleme: 10240 bayt sözü, 4000 bayt gönderip bağlantıyı kes
    s = socket.create_connection(("127.0.0.1", 8799))
    s.sendall(f"POST /oge HTTP/1.1\r\nHost: x\r\nX-Id: {OID}\r\nX-Tur: video\r\nContent-Length: {len(VERI)}\r\n\r\n".encode() + VERI[:4000])
    time.sleep(.3); s.close(); time.sleep(.5)
    assert head() == 4000, head()
    assert post(VERI[6000:], bas=6000) == 409          # boşluk bırakan başlangıç reddedilir
    assert post(VERI[3000:], bas=3000) == 200          # geride başlamak serbest (üstüne yazar)
    assert (goz.GELEN / OID / "veri").read_bytes() == VERI and (goz.GELEN / OID / "meta.json").exists()
    assert head() == -1 and post(VERI) == 200          # tamam: tekrar gönderim yine 200, yeniden yazılmaz
    assert goz.kuyruga_al() == 1
    print("devam testi: tamam")
finally:
    srv.shutdown()
