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
    raise SystemExit(f"Moorline.exe {sure:.0f} sn içinde 127.0.0.1:{port} açmadı ya da pc.crt yazmadı")
