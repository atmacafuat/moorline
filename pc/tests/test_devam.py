"""Kaldığı yerden yükleme (TRANSFER-PLAN 3. madde) uçtan uca: Moorline.exe ekransız, deneme kipi, geçici veri klasörü,
yerel (düz HTTP) uç 127.0.0.1:8799, yerel jetonla. Gerçek veriye dokunmaz.
  MOORLINE_EXE=masaustu/target/release/Moorline.exe py -3.13 pc/tests/test_devam.py"""
import http.client, json, os, pathlib, secrets, socket, subprocess, tempfile, time

t = pathlib.Path(tempfile.mkdtemp(prefix="devam-"))
GELEN = t / "gelen"
(t / "guven").mkdir()
YJ = secrets.token_hex(32)
(t / "guven" / "yerel.jeton").write_text(YJ, encoding="ascii")
J = {"X-Yerel-Jeton": YJ}
env = os.environ | dict(MOORLINE_VERI=str(t), GOZ_DENEME="1", GOZ_PORT="8798", GOZ_YEREL_PORT="8799",
                        MOORLINE_PENCERESIZ="1", MOORLINE_PY=str(t / "python-yok.exe"))
exe = subprocess.Popen([str(pathlib.Path(os.environ["MOORLINE_EXE"]).resolve())], env=env)
for _ in range(250):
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
    raise RuntimeError("exe başlamadı")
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
    s.sendall(f"POST /oge HTTP/1.1\r\nHost: 127.0.0.1:8799\r\nX-Yerel-Jeton: {YJ}\r\nX-Id: {OID}\r\nX-Tur: video\r\nContent-Length: {len(VERI)}\r\n\r\n".encode() + VERI[:4000])
    time.sleep(.3); s.close(); time.sleep(.5)
    assert head() == 4000, head()
    assert post(VERI[6000:], bas=6000) == 409          # boşluk bırakan başlangıç reddedilir
    assert post(VERI[3000:], bas=3000) == 200          # geride başlamak serbest (üstüne yazar)
    assert (GELEN / OID / "veri").read_bytes() == VERI and (GELEN / OID / "meta.json").exists()
    assert head() == -1 and post(VERI) == 200          # tamam: tekrar gönderim yine 200, yeniden yazılmaz
    assert [d.name for d in GELEN.iterdir() if (d / "meta.json").exists()] == [OID]  # sırada tek öğe
    print("devam testi: tamam")
finally:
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
