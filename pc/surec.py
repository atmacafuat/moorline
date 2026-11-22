"""Helm alt süreçleri: Job Object (KILL_ON_JOB_CLOSE | BREAKAWAY_OK), her alt süreç kendi işinde.

Helm (ya da tek başına Göz) süreci nasıl biterse bitsin (kapanış, çökme, Görev Yöneticisi) iş tutamaçları kapanır ve
işteki her süreç torunlarıyla birlikte biter. Uzun yaşayan her alt süreç (Kumanda, Whisper, `calistir` ile yt-dlp/ffmpeg/
gallery-dl/git, ileride Flux/Odak) `alt_surec` ile açılır. Süreç askıda başlatılır, işe atanır, sonra sürdürülür: ilk
komutundan önce torun açıp işten kaçamaz. Kullanıcının açtığı şeyler (klasör, dosya, tarayıcı) `ayri_ac` ile açılır:
Helm'in kendisi işte değildir, ShellExecute ile açılan uygulama işe girmez, Helm kapanınca ayakta kalır.
BREAKAWAY_OK: işteki Kumanda telefondan açtığı uygulamaları CREATE_BREAKAWAY_FROM_JOB ile işten ayırabilir.
"""
import ctypes, os, subprocess
from ctypes import wintypes

GIZLI = getattr(subprocess, "CREATE_NO_WINDOW", 0)
ASKIDA = 0x00000004  # CREATE_SUSPENDED
kayit = lambda *a: None  # goz.py kendi günlüğünü bağlar

_k = ctypes.WinDLL("kernel32", use_last_error=True)
_k.CreateJobObjectW.restype = wintypes.HANDLE
_k.CreateJobObjectW.argtypes = [ctypes.c_void_p, wintypes.LPCWSTR]
_k.SetInformationJobObject.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
_k.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]
_nt = ctypes.WinDLL("ntdll")
_nt.NtResumeProcess.argtypes = [wintypes.HANDLE]


class _Temel(ctypes.Structure):
    _fields_ = [("PerProcessUserTimeLimit", ctypes.c_int64), ("PerJobUserTimeLimit", ctypes.c_int64),
                ("LimitFlags", wintypes.DWORD), ("MinimumWorkingSetSize", ctypes.c_size_t),
                ("MaximumWorkingSetSize", ctypes.c_size_t), ("ActiveProcessLimit", wintypes.DWORD),
                ("Affinity", ctypes.c_size_t), ("PriorityClass", wintypes.DWORD), ("SchedulingClass", wintypes.DWORD)]


class _Genis(ctypes.Structure):  # JOBOBJECT_EXTENDED_LIMIT_INFORMATION
    _fields_ = [("Temel", _Temel), ("IoInfo", ctypes.c_uint64 * 6), ("ProcessMemoryLimit", ctypes.c_size_t),
                ("JobMemoryLimit", ctypes.c_size_t), ("PeakProcessMemoryUsed", ctypes.c_size_t),
                ("PeakJobMemoryUsed", ctypes.c_size_t)]


_ISLER: list[int] = []  # açık iş tutamaçları: süreç sonuna kadar kapanmaz, kapanınca içlerindeki her şey biter


def _yeni_is() -> int:
    h = _k.CreateJobObjectW(None, None)
    bilgi = _Genis()
    bilgi.Temel.LimitFlags = 0x2000 | 0x800  # KILL_ON_JOB_CLOSE | BREAKAWAY_OK
    if not h or not _k.SetInformationJobObject(h, 9, ctypes.byref(bilgi), ctypes.sizeof(bilgi)):
        kayit("iş nesnesi kurulamadı:", ctypes.get_last_error())
    _ISLER.append(h or 0)
    return h or 0


def alt_surec(komut, **kw) -> subprocess.Popen:
    """subprocess.Popen ile aynı; süreç Helm'in işine atanır (varsayılan: konsol penceresi yok).
    Her alt süreç kendi işinde: Store Python'un çocukları paket işinde başlar ve iç içe iş yalnız BOŞ işe atanabilir
    (dolu ortak işe atama ERROR_ACCESS_DENIED veriyordu)."""
    kw["creationflags"] = kw.get("creationflags", GIZLI) | ASKIDA
    p = subprocess.Popen(komut, **kw)
    h = int(p._handle)
    try:
        if not _k.AssignProcessToJobObject(_yeni_is(), h):
            kayit("işe atanamadı:", komut[0] if isinstance(komut, (list, tuple)) else komut, ctypes.get_last_error())
    finally:
        _nt.NtResumeProcess(h)
    # ponytail: iş tutamacı alt süreç bitince de açık kalır (günde yüzlerce tutamaç); sorun olursa bitende kapat
    return p

def ayri_ac(hedef):
    """Klasör, dosya ya da adres: Windows'un varsayılan uygulamasıyla, Helm'in işi dışında."""
    os.startfile(str(hedef))


def veri_klasoru():
    """Kullanıcı verisi (kod yeri değil): MOORLINE_VERI > deneme kipinde porta göre geçici klasör > %APPDATA%\\Moorline.
    goz.py ve helm/wake.py (sağ tık kipi goz'u yüklemez) aynı kuralı buradan alır."""
    import sys, tempfile
    from pathlib import Path
    if os.environ.get("MOORLINE_VERI"):
        p = Path(os.environ["MOORLINE_VERI"])
    elif os.environ.get("GOZ_DENEME") or "--deneme" in sys.argv:
        p = Path(tempfile.gettempdir()) / f"moorline-deneme-{os.environ.get('GOZ_PORT', 8787)}"
    else:
        p = Path(os.environ.get("APPDATA") or Path.home()) / "Moorline"
    p.mkdir(parents=True, exist_ok=True)
    return p


if __name__ == "__main__":  # öz denetim: iş tutamacı kapanınca alt süreç ölür, ayrı açılan ölmez
    import sys, time
    _k.IsProcessInJob.argtypes = [wintypes.HANDLE, wintypes.HANDLE, ctypes.POINTER(ctypes.c_int)]
    # paket dışı çocuk önce, Store Python çocuğu sonra: ikisi de işte olmalı (eski ortak iş bunda düşüyordu)
    l = [alt_surec(["cmd", "/c", "ping -n 30 127.0.0.1 >nul"]), alt_surec([sys.executable, "-c", "import time; time.sleep(60)"])]
    for p, h in zip(l, _ISLER):
        q = ctypes.c_int()
        assert p.poll() is None and _k.IsProcessInJob(int(p._handle), h, ctypes.byref(q)) and q.value, "alt süreç işte değil"
    for h in _ISLER:
        _k.CloseHandle(h)
    time.sleep(.5)
    assert all(p.poll() is not None for p in l), "iş kapanınca alt süreç ölmedi"
    print("surec: tamam")
