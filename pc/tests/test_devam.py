"""Kaldığı yerden yükleme (TRANSFER-PLAN 3. madde) uçtan uca: geçici klasörde gerçek Isleyici, yerel (düz HTTP) sunucu
127.0.0.1:8799, yerel jetonla. Gerçek veriye dokunmaz. Çalıştır: py -3.13 pc/tests/test_devam.py"""
import http.client, json, os, pathlib, socket, subprocess, sys, tempfile, threading, time
os.environ["MOORLINE_VERI"] = tempfile.mkdtemp(prefix="devam-")
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
import goz, guven

EXE = os.environ.get("MOORLINE_EXE")
t = pathlib.Path(os.environ["MOORLINE_VERI"]) if EXE else pathlib.Path(tempfile.mkdtemp())
goz.GELEN, goz.ISLENEN, goz.KOK = t / "gelen", t / "islenen.txt", t
goz.GELEN.mkdir(exist_ok=True)
goz.parti_kaydet = lambda *a, **k: None
goz.SIRA = __import__("queue").Queue()
goz.YEREL_PORT = 8799
J = {"X-Yerel-Jeton": guven.yerel_jeton()}
srv = exe = None
if EXE:
    env = os.environ | dict(GOZ_DENEME="1", GOZ_PORT="8798", GOZ_YEREL_PORT="8799",
                            MOORLINE_PENCERESIZ="1", MOORLINE_PY=str(t / "python-yok.exe"))
    exe = subprocess.Popen([str(pathlib.Path(EXE).resolve())], env=env)
    for _ in range(150):
        try:
            c = http.client.HTTPConnection("127.0.0.1", 8799, timeout=.2)
            c.request("POST", "/deneme/kopru", json.dumps({"yol": "goz.sira_eylem", "args": ["duraklat"]}), J)
            assert json.loads(c.getresponse().read())["r"] is True
            c.close()
            break
        except (OSError, ValueError):
            time.sleep(.1)
    else:
        subprocess.run(["taskkill", "/T", "/F", "/PID", str(exe.pid)], capture_output=True,
                       creationflags=subprocess.CREATE_NO_WINDOW)
        raise RuntimeError("exe ba?lamad?")
else:
    srv = goz.YerelSunucu(("127.0.0.1", 8799), goz.Isleyici)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
VERI = bytes(range(256)) * 40  # 10240 bayt
OID = "a1b2c3d4-0000-4000-8000-000000000001"


def head():
    c = http.client.HTTPConnection("127.0.0.1", 8799); c.request("HEAD", f"/oge/{OID}", headers=J)
    r = c.getresponse(); r.read(); return int(r.getheader("X-Alinan"))


def post(govde, bas=0):
    c = http.client.HTTPConnection("127.0.0.1", 8799)
    c.request("POST", "/oge", govde, {**J, "X-Id": OID, "X-Tur": "video", "X-Ad": "a.mp4", "X-Baslangic": str(bas)})
    r = c.getresponse(); r.read(); return r.status


try:
    assert head() == 0
    # yarıda kopan yükleme: 10240 bayt sözü, 4000 bayt gönderip bağlantıyı kes
    s = socket.create_connection(("127.0.0.1", 8799))
    s.sendall(f"POST /oge HTTP/1.1\r\nHost: 127.0.0.1:8799\r\nX-Yerel-Jeton: {J['X-Yerel-Jeton']}\r\nX-Id: {OID}\r\nX-Tur: video\r\nContent-Length: {len(VERI)}\r\n\r\n".encode() + VERI[:4000])
    time.sleep(.3); s.close(); time.sleep(.5)
    assert head() == 4000, head()
    assert post(VERI[6000:], bas=6000) == 409          # boşluk bırakan başlangıç reddedilir
    assert post(VERI[3000:], bas=3000) == 200          # geride başlamak serbest (üstüne yazar)
    assert (goz.GELEN / OID / "veri").read_bytes() == VERI and (goz.GELEN / OID / "meta.json").exists()
    assert head() == -1 and post(VERI) == 200          # tamam: tekrar gönderim yine 200, yeniden yazılmaz
    assert goz.kuyruga_al() == 1
    print("devam testi: tamam")
finally:
    if srv:
        srv.shutdown()
        srv.server_close()
    if exe:
        try:
            c = http.client.HTTPConnection("127.0.0.1", 8799, timeout=2)
            c.request("POST", "/deneme/kopru", json.dumps({"yol": "helm.kapat", "args": ["simdi"]}), J)
            c.getresponse().read()
            c.close()
            exe.wait(10)
        except (OSError, subprocess.TimeoutExpired):
            subprocess.run(["taskkill", "/T", "/F", "/PID", str(exe.pid)], capture_output=True,
                           creationflags=subprocess.CREATE_NO_WINDOW)
            exe.wait(5)
