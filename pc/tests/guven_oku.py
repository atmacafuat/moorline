"""Testler için: Moorline.exe'nin <MOORLINE_VERI>/guven altına yazdığı dosyaları salt okur (sunucu.rs ile aynı biçim)."""
import hashlib, json, os, secrets, ssl
from pathlib import Path

YANLIS_EN_COK = 5  # sunucu.rs: eşleşme penceresi bu kadar yanlış sırda kapanır


def klasor() -> Path:
    return Path(os.environ["MOORLINE_VERI"]) / "guven"


def kayit() -> Path:
    return klasor() / "cihazlar.json"


def jeton_yaz():
    """Exe açılmadan önce: yerel uç jetonu (exe kendisi üretmez, var olanı okur)."""
    klasor().mkdir(parents=True, exist_ok=True)
    (klasor() / "yerel.jeton").write_text(secrets.token_hex(32), encoding="ascii")


def yerel_jeton() -> str:
    return (klasor() / "yerel.jeton").read_text(encoding="ascii").strip()


def parmak_izi() -> str:
    """Sabit: tüm DER sertifikanın SHA-256'sı, küçük harf hex (iOS ile aynı)."""
    return hashlib.sha256(ssl.PEM_cert_to_DER_cert((klasor() / "pc.crt").read_text(encoding="ascii"))).hexdigest()


def cihazlar() -> list[dict]:
    try:
        return json.loads(kayit().read_text(encoding="utf-8")).get("cihazlar", [])
    except (OSError, ValueError):
        return []


def exe_bekle(exe, port: int, sure: float = 90) -> None:
    """Exe hem portu açana hem pc.crt'yi yazana kadar bekler; exe ölürse ya da süre dolarsa açıkça düşer (CI'da ilk açılış yavaş)."""
    import socket, time
    son = time.monotonic() + sure
    while time.monotonic() < son:
        if exe.poll() is not None:
            raise SystemExit(f"Moorline.exe açılışta kapandı (çıkış kodu {exe.returncode})")
        try:
            socket.create_connection(("127.0.0.1", port), .2).close()
            if (klasor() / "pc.crt").exists():
                return
        except OSError:
            pass
        time.sleep(.1)
    _teshis(exe)
    raise SystemExit(f"Moorline.exe {sure:.0f} sn içinde 127.0.0.1:{port} açmadı ya da pc.crt yazmadı")


def _teshis(exe) -> None:
    """CI'da sessiz kalan exe için: süreçler, dinlenen portlar, veri klasörü, günlükler, WebView2."""
    import subprocess
    ps = (f"Get-Process Moorline -ErrorAction SilentlyContinue | Format-Table Id,StartTime,Responding,MainWindowTitle -Auto | Out-String -Width 200;"
          f"Get-NetTCPConnection -OwningProcess {exe.pid} -ErrorAction SilentlyContinue | Format-Table LocalAddress,LocalPort,State -Auto | Out-String;"
          "Get-ItemProperty 'HKLM:/SOFTWARE/WOW6432Node/Microsoft/EdgeUpdate/Clients/{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}' -Name pv -ErrorAction SilentlyContinue | Select-Object pv | Out-String;"
          "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" -ErrorAction SilentlyContinue | Measure-Object | Select-Object Count | Out-String")
    print("--- teşhis ---", flush=True)
    print(subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True, errors="replace").stdout, flush=True)
    kok = klasor().parent
    for p in sorted(kok.rglob("*")) if kok.exists() else []:
        print(" ", p.relative_to(kok), p.stat().st_size if p.is_file() else "/", flush=True)
        if p.is_file() and p.suffix in (".log", ".txt") and p.stat().st_size < 20000:
            print(p.read_text(encoding="utf-8", errors="replace")[-4000:], flush=True)
    for g in (os.environ.get("MOORLINE_EXE_LOG"),):
        if g and os.path.exists(g):
            print("--- exe çıktısı ---\n" + open(g, encoding="utf-8", errors="replace").read()[-6000:], flush=True)
