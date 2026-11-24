"""D4/P2 ortak ekransız exe koşucusu; yalnız geçici veri ve test kayıt kökü."""
import http.client
import json
import os
import secrets
from pathlib import Path
import shutil
import socket
import ssl
import subprocess
import tempfile
import time
import urllib.parse
import uuid


def bos_port():
    with socket.socket() as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


class Exe:
    def __init__(self, fixture=None):
        self.tmp = Path(tempfile.mkdtemp(prefix='wake-rust-p2-'))
        self.veri = self.tmp / 'veri'
        self.veri.mkdir()
        self.hedef = self.tmp / 'Wake'
        self.hedef.mkdir()
        self.gp, self.yp, self.wp = [bos_port() for _ in range(3)]
        while len({self.gp, self.yp, self.wp}) < 3:
            self.gp, self.yp, self.wp = [bos_port() for _ in range(3)]
        self.root = 'Software\\MoorlineWakeDene\\' + uuid.uuid4().hex
        if fixture:
            fixture(self)
        # Mevcut yerel jeton sözleşmesi: ACL daraltılmadan hazırlanır, bellekte tutulur.
        # Üretim ACL'sini değiştirmez; diğer kabul betikleriyle aynı düzen.
        (self.veri / 'guven').mkdir()
        jeton = secrets.token_hex(32)
        (self.veri / 'guven/yerel.jeton').write_text(jeton, encoding='ascii')
        self.env = os.environ | dict(MOORLINE_VERI=str(self.veri), APPDATA=str(self.tmp / 'appdata'),
            WAKE_KLASOR=str(self.hedef), GOZ_PORT=str(self.gp), GOZ_YEREL_PORT=str(self.yp), WAKE_PORT=str(self.wp),
            GOZ_DENEME='1', MOORLINE_PENCERESIZ='1', MOORLINE_SAGTIK_KOK=self.root,
            MOORLINE_PY=str(self.tmp / 'python-yok.exe'))
        self.exe = str(Path(os.environ['MOORLINE_EXE']).resolve())
        self.tls = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
        self.tls.check_hostname, self.tls.verify_mode = False, ssl.CERT_NONE
        self.p = subprocess.Popen([self.exe], env=self.env, creationflags=subprocess.CREATE_NO_WINDOW)
        self.j = {'X-Yerel-Jeton': jeton}
        self.bearer = {}
        self.son_hata = ''
        try:
            assert self.bekle(self.hazir), f'exe yerel köprü hazırlanmadı (exit={self.p.poll()}, son={self.son_hata})'
            qr = self.kopru('goz.eslestirme_ac')
            sir = urllib.parse.parse_qs(urllib.parse.urlsplit(qr['metin']).query)['s'][0]
            kod, c = self.json('POST', '/eslestir', {'sir': sir, 'ad': 'P2 telefon'}, telefon=True, h={})
            assert kod == 200, (kod, c)
            self.cid = c['cihaz']
            self.bearer = {'Authorization': 'Bearer ' + c['jeton']}
            assert self.json('GET', '/wake/durum', telefon=True)[0] == 403
            self.kopru('goz.cihaz_onayla', self.cid)
        except BaseException:
            self.kapat()
            raise

    def hazir(self):
        if self.p.poll() is not None:
            raise RuntimeError(f'exe köprüden önce kapandı: {self.p.returncode}')
        try:
            return self.kopru('wake.durum')['port'] == self.wp
        except (OSError, http.client.HTTPException) as e:
            self.son_hata = repr(e)
            raise

    @staticmethod
    def bekle(f, sn=25):
        son = time.monotonic() + sn
        while time.monotonic() < son:
            try:
                if f():
                    return True
            except (ConnectionError, TimeoutError, http.client.HTTPException):
                pass
            time.sleep(.05)
        return False

    def istek(self, metot, yol, body=None, h=None, telefon=False, preview=False):
        if telefon:
            c = http.client.HTTPSConnection('127.0.0.1', self.gp, context=self.tls, timeout=120, blocksize=1 << 20)
        else:
            c = http.client.HTTPConnection('127.0.0.1', self.wp if preview else self.yp, timeout=25)
        c.request(metot, yol, body, (self.bearer if telefon else self.j or {}) if h is None else h)
        return c.getresponse(), c

    def json(self, metot, yol, body=None, h=None, telefon=False):
        if isinstance(body, dict):
            body = json.dumps(body).encode()
        r, c = self.istek(metot, yol, body, h, telefon)
        try:
            return r.status, json.loads(r.read() or b'{}')
        finally:
            c.close()

    def kopru(self, yol, *args):
        k, v = self.json('POST', '/deneme/kopru', {'yol': yol, 'args': args})
        assert k == 200 and 'h' not in v, (yol, k, v)
        return v['r']

    def kapat(self):
        try:
            if self.p.poll() is None and self.j:
                self.kopru('wake.sagtik', False)  # yalnız test alt anahtarı
                self.kopru('helm.kapat', 'simdi')
        except (OSError, AssertionError, http.client.HTTPException):
            pass
        try:
            self.p.wait(12)
        except subprocess.TimeoutExpired:
            self.p.kill()
            self.p.wait(5)
        # Yalnız bu koşucunun ürettiği UUID kökü; gerçek sağ tık ağacı hiçbir zaman temizlenmez.
        assert self.root.startswith('Software\\MoorlineWakeDene\\')
        import winreg
        def sil(key):
            try:
                with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key, 0, winreg.KEY_READ | winreg.KEY_WRITE) as h:
                    while True:
                        try:
                            alt = winreg.EnumKey(h, 0)
                        except OSError as e:
                            if e.winerror == 259:
                                break
                            raise
                        sil(key + '\\' + alt)
                winreg.DeleteKey(winreg.HKEY_CURRENT_USER, key)
            except FileNotFoundError:
                pass
        try:
            sil(self.root)
        except OSError as e:
            print('Test registry kökü temizlenemedi:', repr(e), flush=True)
        shutil.rmtree(self.tmp, ignore_errors=True)
