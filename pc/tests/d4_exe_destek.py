"""D4/P3 dış kapı koşucusu: ekransız, System32 PATH, yalnız geçici veri.

Moorline'ın çocukları Toolhelp ile 20 ms aralıkla izlenir; her kontrol noktası
ayrıca Win32_Process.ParentProcessId kaydı alır. Kısa ömürlü süreçlerin tamamını
kanıtlayan ETW kaydı değildir. Testin kendi Python süreci ağaç dışında tutulur.
"""
import ctypes
from ctypes import wintypes as w
import http.client
import json
import os
from pathlib import Path
import secrets
import shutil
import socket
import subprocess
import tempfile
import threading
import time
import uuid


def port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def ses_fixture(klasor):
    """Windows'un mevcut .NET Framework derleyicisi; indirme/kurulum yok."""
    csc = Path(os.environ['SystemRoot']) / 'Microsoft.NET/Framework64/v4.0.30319/csc.exe'
    assert csc.is_file(), f'fixture derleyicisi yok: {csc}'
    hedef = Path(klasor) / 'ses-fixture.exe'
    subprocess.run([str(csc), '/nologo', '/target:exe', '/out:' + str(hedef),
                    str(Path(__file__).with_name('d4_ses_fixture.cs'))],
                   check=True, creationflags=subprocess.CREATE_NO_WINDOW, timeout=30)
    return hedef


class PE(ctypes.Structure):
    _fields_ = [('dwSize', w.DWORD), ('cntUsage', w.DWORD), ('pid', w.DWORD),
               ('heap', ctypes.c_size_t), ('module', w.DWORD), ('threads', w.DWORD),
               ('parent', w.DWORD), ('priority', w.LONG), ('flags', w.DWORD), ('name', w.WCHAR * 260)]


K = ctypes.WinDLL('kernel32', use_last_error=True)
K.CreateToolhelp32Snapshot.argtypes = [w.DWORD, w.DWORD]
K.CreateToolhelp32Snapshot.restype = w.HANDLE
K.Process32FirstW.argtypes = K.Process32NextW.argtypes = [w.HANDLE, ctypes.POINTER(PE)]
K.CloseHandle.argtypes = [w.HANDLE]


def processes():
    h = K.CreateToolhelp32Snapshot(2, 0)
    if h == ctypes.c_void_p(-1).value:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        pe = PE(dwSize=ctypes.sizeof(PE))
        ok = K.Process32FirstW(h, ctypes.byref(pe))
        rows = []
        while ok:
            rows.append({'ProcessId': pe.pid, 'ParentProcessId': pe.parent, 'Name': pe.name})
            ok = K.Process32NextW(h, ctypes.byref(pe))
        return rows
    finally:
        K.CloseHandle(h)


class Exe:
    def __init__(self, overrides=None, fixture=None):
        self.tmp = Path(tempfile.mkdtemp(prefix='moorline-d4-p3-'))
        self.veri = self.tmp / 'veri'
        (self.veri / 'guven').mkdir(parents=True)
        token = secrets.token_hex(32)
        (self.veri / 'guven/yerel.jeton').write_text(token, encoding='ascii')
        self.yp, self.gp, self.kp = port(), port(), port()
        while len({self.yp, self.gp, self.kp}) < 3:
            self.yp, self.gp, self.kp = port(), port(), port()
        self.env = dict(os.environ)
        for key in ('MOORLINE_PY', 'MOORLINE_WHISPER_PY', 'PYTHONHOME', 'PYTHONPATH'):
            self.env.pop(key, None)
        win = Path(os.environ['SystemRoot'])
        self.env.update(MOORLINE_VERI=str(self.veri), APPDATA=str(self.tmp / 'appdata'),
            TEMP=str(self.tmp), TMP=str(self.tmp), GOZ_PORT=str(self.gp), GOZ_YEREL_PORT=str(self.yp),
            KUMANDA_PORT=str(self.kp), KUMANDA_KURU='1', MOORLINE_KUMANDA='1',
            KUMANDA_ESKI=str(self.tmp / 'eski-yok'), GOZ_DENEME='1', MOORLINE_PENCERESIZ='1',
            MOORLINE_SAGTIK_KOK='Software\\MoorlineD4P3Dene\\' + uuid.uuid4().hex,
            PATH=str(win / 'System32'))
        # Bu kapı sağ tık kurmaz; kök ezmesi eski kurulu menünün yenilenmesini de önler.
        self.env.update(overrides or {})
        if fixture:
            fixture(self)
        # Windows\py.exe kurulu olabilir; kabul ölçütü Moorline'ın süreç ağacıdır.
        self.exe = str(Path(os.environ['MOORLINE_EXE']).resolve(strict=True))
        self.headers = {'X-Yerel-Jeton': token}
        self.stop = threading.Event()
        self.seen = {}
        self.errors = []
        self.p = subprocess.Popen([self.exe], env=self.env, creationflags=subprocess.CREATE_NO_WINDOW)
        self.ids = {self.p.pid}
        self.watcher = threading.Thread(target=self._watch, daemon=True)
        self.watcher.start()
        try:
            assert self.wait(lambda: self.call('helm.sayfalar').get('sayfalar')), 'yerel köprü 25 sn içinde hazırlanmadı'
            self.check_tree()
        except BaseException:
            self.close()
            raise

    def _watch(self):
        while not self.stop.is_set():
            try:
                self._record(processes())
            except Exception as e:
                self.errors.append(repr(e))
            self.stop.wait(.02)

    def _record(self, rows):
        ids = set(self.ids)
        for _ in range(len(rows) + 1):
            newer = ids | {int(r['ProcessId']) for r in rows if int(r['ParentProcessId']) in ids}
            if newer == ids:
                break
            ids = newer
        self.ids.update(ids)
        for r in rows:
            if int(r['ProcessId']) in ids:
                self.seen[int(r['ProcessId'])] = r

    def check_tree(self):
        ps = Path(os.environ['SystemRoot']) / 'System32/WindowsPowerShell/v1.0/powershell.exe'
        cmd = [str(ps), '-NoProfile', '-NonInteractive', '-Command',
            'Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name | ConvertTo-Json -Compress']
        for deneme in range(3):  # CI runner'da WMI ilk sorguda 20 sn'yi aşabiliyor
            try:
                raw = subprocess.check_output(cmd, creationflags=subprocess.CREATE_NO_WINDOW, timeout=60)
                break
            except subprocess.TimeoutExpired:
                if deneme == 2:
                    raise
        rows = json.loads(raw.decode('utf-8-sig', errors='replace'))
        self._record(rows if isinstance(rows, list) else [rows])
        bad = [r for r in list(self.seen.values()) if str(r['Name']).lower() in ('python.exe', 'pythonw.exe', 'py.exe')]
        assert not self.errors, self.errors
        assert not bad, bad
        print('PYTHON_ALT_SUREC_YOK', json.dumps(list(self.seen.values()), ensure_ascii=False), flush=True)

    @staticmethod
    def wait(f, seconds=25):
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            try:
                if f():
                    return True
            except (OSError, http.client.HTTPException):
                pass
            time.sleep(.05)
        return False

    def call(self, name, *args):
        c = http.client.HTTPConnection('127.0.0.1', self.yp, timeout=8)
        try:
            c.request('POST', '/deneme/kopru', json.dumps({'yol': name, 'args': args}).encode(), self.headers)
            r = c.getresponse()
            v = json.loads(r.read())
            assert r.status == 200 and 'h' not in v, (name, r.status, v)
            return v['r']
        finally:
            c.close()

    def close(self):
        if self.p.poll() is None:
            try:
                self.call('helm.kapat', 'simdi')
                self.p.wait(8)
            except Exception:
                self.p.kill()
                self.p.wait(5)
        self.stop.set()
        self.watcher.join(2)
        kalan = lambda: [r for r in processes() if r['ProcessId'] in self.ids and r['ProcessId'] != self.p.pid
                         and r['Name'].lower() != 'vctip.exe']  # MSVC telemetrisi: derleyiciden sonra kendi kapanır
        self.wait(lambda: not kalan(), 10)  # conhost.exe, konsollu alt süreçten bir an sonra kapanır
        live = kalan()
        assert not live, ('Moorline alt süreci kaldı', live)
        # ACL engeli varsa üretim ACL'sine dokunulmaz, yol raporlanır.
        try:
            shutil.rmtree(self.tmp)
        except OSError as e:
            print('GECICI_ARTIK', str(self.tmp), repr(e), flush=True)

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()
