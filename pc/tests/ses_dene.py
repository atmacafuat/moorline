"""Conch yayın alıcısı başsız deneme: gerçek ses.exe --headless + sahte Python göndericisi (USB yolu taklidi, 127.0.0.1).

  py -3.13 pc/tests/ses_dene.py          (önce: dotnet build -c Release pc/ses)
USB'de PC telefona bağlanır (usbmux → aygıt 5310). Burada SES_USB_DENE_PORT ile ses.exe usbmux yerine 127.0.0.1:<port>'a
bağlanır; deneme o portta telefon uzantısı gibi dinler. Wi-Fi yolu v1'de yok: PC hiçbir portu dinlemez.
Senaryolar (her biri 10 sn, 48k/2/s16 sinüs, 10 ms paket): düz, titreşim (0-25 ms rastgele gecikme), saat kayması
(gönderici %0,1 hızlı). Her birinde: bağlı + tampon hedefe yakın + düşen/boşalma ~0. Ayrıca yanlış biçim reddi ve
Bluetooth cihaz listesinin hatasız döndüğü, kanal dengesi hesabı, kısayolların kayıt/bırakma (1 sn'den kısa). Çıkış seviyesi 0 + sessiz: hoparlörden ses gelmez. Port SES_DENE_PORT (8892,
yalnız 127.0.0.1): 8787/8790/8792'ye ve gerçek usbmux'a dokunmaz.
"""
import json, math, os, random, socket, struct, subprocess, sys, threading, time
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
KOK = Path(__file__).resolve().parents[1]
EXE = Path(os.environ.get("SES_EXE") or KOK / r"ses\bin\Release\net10.0-windows10.0.19041.0\ses.exe")
PORT = int(os.environ.get("SES_DENE_PORT", "8892"))
HEDEF = 40
SONUC = []
SON = {}
OLAY = []


def dogru(ad, kosul, ek=""):
    SONUC.append(bool(kosul))
    print(("GEÇTİ " if kosul else "KALDI ") + ad + (f"  {ek}" if ek else ""), flush=True)


TEL = socket.create_server(("127.0.0.1", PORT))  # telefon uzantısının 5310'u yerine
env = dict(os.environ, SES_USB_DENE_PORT=str(PORT), SES_KISAYOL="0")
p = subprocess.Popen([str(EXE), "--headless"], stdin=subprocess.PIPE,
                     stdout=subprocess.PIPE, env=env, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
GECMIS = []


def oku():
    for s in p.stdout:
        m = json.loads(s)
        if m.get("tur") == "durum":
            SON.clear(); SON.update(m)
            GECMIS.append((time.time(), m))
        else:
            OLAY.append(m)


threading.Thread(target=oku, daemon=True).start()


def komut(**d):
    p.stdin.write((json.dumps(d) + "\n").encode()); p.stdin.flush()


def kabul():  # ses.exe'nin açtığı bağlantı (telefon uzantısının yerinde)
    TEL.settimeout(5)
    s, _ = TEL.accept()
    s.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
    return s


def gonder(sure, titresim=0.0, hiz=1.0):
    s = kabul()
    s.sendall((json.dumps({"v": 1, "sr": 48000, "ch": 2, "fmt": "s16le"}) + "\n").encode())
    n, aralik = 480, 0.010 / hiz
    t0, faz, k, son = time.perf_counter(), 0.0, 0, 0.0
    try:
        while (now := time.perf_counter()) - t0 < sure:
            hedef = max(son, t0 + k * aralik + (random.uniform(0, titresim) if titresim else 0))
            if hedef > now:
                time.sleep(hedef - now)
            son = hedef
            pcm = bytearray(n * 4)
            for i in range(n):
                v = int(8000 * math.sin(faz)); faz += 2 * math.pi * 440 / 48000
                struct.pack_into("<hh", pcm, i * 4, v, v)
            s.sendall(struct.pack("<IQ", 8 + len(pcm), int(k * aralik * 1e9)) + pcm)
            k += 1
    finally:
        s.close()
    return k


def bekle(f, sure=3.0):
    son = time.time() + sure
    while time.time() < son:
        if SON and f(SON):
            return True
        time.sleep(0.05)
    return False


try:
    dogru("merhaba + ilk durum", bekle(lambda d: d["yol"] == "kapali"))
    komut(komut="bt_liste")
    time.sleep(1.5)
    bl = [m for m in OLAY if m.get("ad") == "bt_liste"]
    hatalar = [m for m in OLAY if m.get("tur") == "hata"]
    dogru("Bluetooth cihaz listesi hatasız", bl and not hatalar, f"{len(bl[0]['liste']) if bl else '-'} cihaz")
    for b, k in ((-0.5, [1, 0.5]), (1, [0, 1]), (0.25, [0.75, 1]), (0, [1, 1])):
        komut(komut="denge", v=b)
        dogru(f"denge {b:+}", bekle(lambda d: d["denge"] == b and [round(x, 4) for x in d["kanal"]] == k), str(SON.get("kanal")))
    komut(komut="kisayol", v=True)
    dogru("kısayollar kaydoldu", bekle(lambda d: d["kisayol"].get("acik")), json.dumps(SON.get("kisayol")))
    komut(komut="kisayol", v=False)
    dogru("kısayollar bırakıldı", bekle(lambda d: d["kisayol"] == {"acik": False}))
    komut(komut="seviye", v=0); komut(komut="sessiz", v=True); komut(komut="tampon", ms=HEDEF)
    komut(komut="yol", yol="yayin")
    dogru("yayın açık", bekle(lambda d: d["yayin"]["acik"]))

    # yanlış biçim: başlıktan sonra kapanmalı
    s = kabul()
    s.sendall((json.dumps({"v": 1, "sr": 44100, "ch": 2, "fmt": "s16le"}) + "\n").encode())
    s.settimeout(3)
    try:
        kapandi = s.recv(1) == b""
    except OSError:
        kapandi = True
    s.close()
    dogru("yanlış biçim reddedildi", kapandi and bekle(lambda d: d["yayin"]["hata"] == "biçim desteklenmiyor"))

    for ad, tit, hiz in (("düz", 0, 1.0), ("titreşim 0-25 ms", 0.025, 1.0), ("saat kayması +%0,1", 0, 1.001)):
        d0 = dict(SON["yayin"]); gc0 = SON["gc"]
        t_bas = time.time()
        th = threading.Thread(target=gonder, args=(10, tit, hiz)); th.start()
        bagli = bekle(lambda d: d["yayin"]["link"] == "usb" and d["yayin"]["caliyor"], 4)
        th.join()
        orn = [m for t, m in GECMIS if t_bas + 5 < t < t_bas + 10 and m["yayin"]["link"] == "usb"]
        tam = [m["yayin"]["tampon_ms"] for m in orn]
        ort = sum(tam) / len(tam) if tam else -1
        y = SON["yayin"] if not orn else orn[-1]["yayin"]
        dusen, bos = y["dusen"] - d0["dusen"], y["bosalma"] - d0["bosalma"]
        cpu = max((m["cpu"] for m in orn), default=-1)
        dogru(f"{ad}: bağlı + çalıyor", bagli)
        dogru(f"{ad}: tampon hedefe yakın", abs(ort - HEDEF) <= 15, f"ort {ort:.1f} ms (hedef {HEDEF}), aralık {min(tam, default=0):.0f}-{max(tam, default=0):.0f}")
        dogru(f"{ad}: düşen/boşalma ~0", dusen <= 1 and bos <= 1,
              f"düşen {dusen}, boşalma {bos}, oran {y['oran']}, gecikme {y['gecikme_ms']} ms, işlemci %{cpu}, gc0 +{SON['gc'] - gc0}")
        bekle(lambda d: d["yayin"]["link"] == "", 3)

    # boşta: akış yok, graf 3 sn sonra kapanır; işlemci ölç
    dogru("akış bitince oynatıcı kapandı", bekle(lambda d: not d["yayin"]["caliyor"], 6))
    TEL.close()  # telefon "çıkarıldı": ses.exe 200 ms'de bir boşa dener
    import ctypes
    from ctypes import wintypes
    k32 = ctypes.windll.kernel32
    h = k32.OpenProcess(0x1000, False, p.pid)
    def zaman():
        a, b, c, d = (wintypes.FILETIME() for _ in range(4))
        k32.GetProcessTimes(h, ctypes.byref(a), ctypes.byref(b), ctypes.byref(c), ctypes.byref(d))
        return ((c.dwHighDateTime << 32 | c.dwLowDateTime) + (d.dwHighDateTime << 32 | d.dwLowDateTime)) / 1e7
    time.sleep(3)  # .NET katmanlı derleme arka planı otursun
    z0 = zaman(); time.sleep(10); z1 = zaman()
    bos_cpu = (z1 - z0) / 10 * 100  # GetProcessTimes adımı 15,6 ms: bir adım = %0,16
    dogru("boşta işlemci ~0", bos_cpu < 0.35, f"10 sn'de {1000 * (z1 - z0):.1f} ms işlemci (%{bos_cpu:.3f} tek çekirdek)")
finally:
    try:
        komut(komut="cik"); p.wait(3)
    except Exception:
        p.kill()
    TEL.close()

print(f"\n{sum(SONUC)}/{len(SONUC)} geçti", flush=True)
sys.exit(0 if all(SONUC) else 1)
