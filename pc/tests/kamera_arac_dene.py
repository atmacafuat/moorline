"""Kamera aracı: renk süzgeci LGPL ffmpeg'de olan süzgeçlerle eski "eq" ile aynı görüntüyü verir; telkam-host bulunur.

  py -3.13 pc/tests/kamera_arac_dene.py      (önce: dotnet build -c Release odak/panel; ffmpeg: MOORLINE_FFMPEG ya da PATH)
Odak --test: motor, pencere, kayıt yazımı yok. ffmpeg yoksa ya da "eq" içermiyorsa (LGPL) kıyas atlanır, zincir yine koşar.
"""
import json, os, re, shutil, subprocess, sys, tempfile
from pathlib import Path

sys.stdout.reconfigure(encoding="utf-8")
ODAK = Path(os.environ.get("ODAK_EXE") or Path(__file__).resolve().parents[2] / "odak/panel/bin/Release/net10.0-windows/Odak.exe")
tmp = Path(tempfile.mkdtemp(prefix="moorline-kamera-")).resolve()  # CI TEMP kısa ad (RUNNER~1); .NET uzununu döner
GIZLI = subprocess.CREATE_NO_WINDOW


def odak(*a):
    return json.loads(subprocess.run([str(ODAK), "--test", *map(str, a)], capture_output=True, timeout=30, creationflags=GIZLI).stdout.decode("utf-8").strip().splitlines()[-1])


# telkam-host: kayıtlı DLL'in yanı → üst klasörlerde vcam/bin → yok
kurulu, depo, bos = tmp / "baska yer/bin", tmp / "depo", tmp / "bos/a"
for k in (kurulu, depo / "vcam/bin", depo / "panel/bin", bos):
    k.mkdir(parents=True)
(kurulu / "telkam-host.exe").touch(); (depo / "vcam/bin/telkam-host.exe").touch()
assert Path(odak(kurulu / "TelKamVCam.dll", bos)["host"]) == kurulu / "telkam-host.exe"
assert Path(odak("", depo / "panel/bin")["host"]) == depo / "vcam/bin/telkam-host.exe"
assert Path(odak(tmp / "silinmis/TelKamVCam.dll", depo / "panel/bin")["host"]) == depo / "vcam/bin/telkam-host.exe"
d = odak("", bos)
assert d["host"] is None and d["bos"] == "", d

# "eq" (yalnız GPL) hiçbir zincirde yok
suzgecler = set(re.findall(r"(?:^|,)([a-z0-9]+)=", d["suzgec"]))
assert suzgecler == {"unsharp", "format", "lutyuv", "colorchannelmixer"}, d["suzgec"]
ff = os.environ.get("MOORLINE_FFMPEG") or shutil.which("ffmpeg")
if not ff:
    print("KAMERA ARACI GEÇTİ (ffmpeg yok: görüntü kıyası atlandı)")
    sys.exit(0)


def kare(vf):
    r = subprocess.run([ff, "-v", "error", "-f", "lavfi", "-i", "testsrc2=s=640x360", "-frames:v", "1", "-vf", f"format=yuv420p,{vf},format=yuv420p", "-f", "rawvideo", "-"],
                       capture_output=True, timeout=60, creationflags=GIZLI)
    assert r.returncode == 0 and len(r.stdout) == 640 * 360 * 3 // 2, r.stderr.decode(errors="replace")
    return r.stdout


kare(d["suzgec"])
if re.search(r"^ ..\S? eq ", subprocess.run([ff, "-hide_banner", "-filters"], capture_output=True, text=True, creationflags=GIZLI).stdout, re.M):
    # Odak'ın eski zinciri: Contrast=40, Bright=-20, Sat=60
    eski, yeni = kare("eq=contrast=1.2:brightness=-0.05:saturation=1.6"), kare(d["renk"])
    fark = max(abs(a - b) for a, b in zip(eski, yeni))
    ort = sum(abs(a - b) for a, b in zip(eski, yeni)) / len(eski)
    print("en büyük fark:", fark, "ortalama:", round(ort, 2))
    # eq hızlı (SIMD) yolda tamsayıya yuvarlar: birkaç basamak fark görünmez
    assert fark <= 4 and ort < 3 and kare("null") != yeni, fark
shutil.rmtree(tmp, ignore_errors=True)
print("KAMERA ARACI GEÇTİ")
