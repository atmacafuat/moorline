"""İkinci ekran yakalama dayanıklılığı: gerçek Flux Session, sahte telefon (127.0.0.1) + sahte ffmpeg.

  py -3.13 pc/tests/yakalama_dene.py          (önce: dotnet build -c Release flux/pc)
Ekran yakalanmaz, monitör modu değişmez, pencere/ayar/kayıt defteri yok (Flux --test yakalama).
"""
import json, os, subprocess, sys, tempfile
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
PC = Path(__file__).resolve().parents[1]
FLUX = Path(os.environ.get("FLUX_EXE") or PC.parent / "flux/pc/bin/Release/net10.0-windows/Flux.exe")
tmp = Path(tempfile.mkdtemp(prefix="moorline-yakalama-"))
csc = Path(os.environ["SystemRoot"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
fx = tmp / "ffmpeg.exe"
subprocess.run([str(csc), "/nologo", "/target:exe", f"/out:{fx}", str(Path(__file__).with_name("yakalama_ffmpeg_fixture.cs"))], check=True, timeout=60)


def kos(kip, *ek):
    sayac = tmp / f"{kip}.txt"
    env = dict(os.environ, MOORLINE_FFMPEG=str(fx), FX_KIP=kip, FX_SAYAC=str(sayac), TEMP=str(tmp), TMP=str(tmp))
    o = subprocess.run([str(FLUX), "--test", "yakalama", *ek], env=env, capture_output=True, timeout=60, creationflags=subprocess.CREATE_NO_WINDOW).stdout.decode("utf-8")
    print(kip, *ek, o.strip(), flush=True)
    if "ATLANDI" in o:
        return None, 0
    return json.loads(o.strip().splitlines()[-1]), len(sayac.read_text().split()) if sayac.exists() else 0


d, n = kos("nv")
assert d["kod"] == "hata_nvidia" and d["son"] and d["canli"] == [] and n == 1 and d["ms"] < 5000, (d, n)
d, n = kos("surucu")
assert d["kod"] == "hata_surucu" and d["son"] and n == 1 and d["ms"] < 5000, (d, n)
d, n = kos("olu")
assert d["kod"] == "hata_yakalama" and d["son"] and d["canli"] == [] and n == 7 and 15000 < d["ms"] < 25000, (d, n)
d, n = kos("kurtar")
assert d["kod"] == "surdu" and d["sonCanli"] and d["canli"][0] == 1 and n == 4 and d["kare"] > 200, (d, n)
# 3 sn'den uzun kareden sonra hedef ekran kaybolur: deneme hakkı bir kez yenilenir, sonra biter; kalıcı hata hemen biter
d, n = kos("kayip", "kayip")
assert d["kod"] == "hata_sanal_ekran" and d["son"] and d["canli"] == [1, 0] and n == 1 and d["ms"] < 35000, (d, n)
d, n = kos("kayipson", "kayip", "son")
assert d["kod"] == "hata_sanal_ekran" and d["son"] and d["canli"][0] == 1 and not d["sonCanli"] and n == 1 and d["ms"] < 12000, (d, n)
d, n = kos("yok", "hedefsiz")
if d:
    assert d["kod"] == "hata_sanal_ekran" and d["son"] and n == 0, (d, n)
log = tmp / "flux.log"
assert log.stat().st_size < 262144 + 4096
print("YAKALAMA GEÇTİ")
