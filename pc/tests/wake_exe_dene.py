"""Wake uçtan uca (Moorline.exe, ekransız): telefon↔PC [MB] (varsayılan 1024) sha256; gerçek veri/pencere yok.
  MOORLINE_EXE=masaustu/target/release/Moorline.exe py -3.13 pc/tests/wake_exe_dene.py [MB]"""
import ctypes
import hashlib
import io
import json
import os
from pathlib import Path
import socket
import sys
import time
import urllib.parse
import zipfile
from wake_exe_destek import Exe


def run(mb=1024):
    x = None
    sonuc = []
    tamam = False
    def bak(ad, ok):
        sonuc.append(bool(ok))
        print(('GEÇTİ ' if ok else 'KALDI ') + ad, flush=True)
        assert ok, ad
    def sha(p):
        with open(p, 'rb') as f:
            return hashlib.file_digest(f, 'sha256').hexdigest()
    try:
        x = Exe()
        def yolla(ad, data, oid=None, alt=''):
            h = x.bearer | {'X-Ad': urllib.parse.quote(ad), 'X-Id': oid or os.urandom(12).hex(), 'X-Klasor': urllib.parse.quote(alt)}
            if isinstance(data, Path):
                h['Content-Length'] = str(data.stat().st_size)
                with data.open('rb') as f:
                    return x.json('POST', '/wake/al', f, h, True)
            return x.json('POST', '/wake/al', data, h, True)
        def indir(i):
            r, c = x.istek('GET', '/wake/dosya/' + i, telefon=True)
            h = hashlib.sha256()
            try:
                while b := r.read(1 << 20):
                    h.update(b)
                return r.status, h.hexdigest()
            finally:
                c.close()
        def aldim(i):
            return x.json('POST', '/wake/aldim/' + i, b'', telefon=True)[0]
        def kuyruk():
            return x.json('GET', '/wake/kuyruk', telefon=True)[1]['ogeler']
        def ham(i, ad='yarim.mov', boy=100 << 20):
            s = x.tls.wrap_socket(socket.create_connection(('127.0.0.1', x.gp)))
            s.sendall((f'POST /wake/al HTTP/1.1\r\nHost: x\r\nAuthorization: {x.bearer["Authorization"]}\r\nX-Ad: {ad}\r\nX-Id: {i}\r\nContent-Length: {boy}\r\n\r\n').encode())
            return s

        bak('Python olmadan Wake hazır', x.kopru('wake.durum')['acik'])
        bak('eşleşmesiz telefon 401', x.json('GET', '/wake/kuyruk', h={}, telefon=True)[0] == 401)
        bak('yerel telefon ucu kapalı', x.json('GET', '/wake/kuyruk')[0] == 403)
        kay = x.tmp / 'buyuk.bin'
        b = os.urandom(1 << 20)
        with kay.open('wb') as f:
            for i in range(mb):
                f.write(b[i % 256:] + b[:i % 256])
        digest = sha(kay)
        kod, v = yolla('büyük.mov', kay)
        bak(f'{mb} MiB telefon→PC sha256', kod == 200 and sha(x.hedef / v['ad']) == digest)
        x.kopru('wake.ekle', [str(kay)])
        i = kuyruk()[0]['id']
        bak(f'{mb} MiB PC→telefon sha256', indir(i) == (200, digest) and aldim(i) == 200)
        (x.hedef / v['ad']).unlink()

        a = [yolla('NOT.txt', str(i).encode())[1]['ad'] for i in range(3)]
        bak('çakışma kaynak dosyayı korur', a == ['NOT.txt', 'NOT (2).txt', 'NOT (3).txt'] and (x.hedef / a[0]).read_bytes() == b'0')
        once = yolla('tek.txt', b'1', 'ayni-id')
        bak('aynı X-Id ilk yanıt, tek kayıt', once == yolla('tek.txt', b'2', 'ayni-id') and not (x.hedef / 'tek (2).txt').exists())
        for ad in ['../../kotu.txt', r'C:\Windows\kotu.dll', 'CON', 'a.txt:gizli']:
            _, v = yolla(ad, b'x')
            bak('ad kaçışı: ' + ad, (x.hedef / v['ad']).parent == x.hedef and (x.hedef / v['ad']).exists())
        yolla('a.txt', b'a', alt='Tatil/Gün 1')
        yolla('b.txt', b'b', alt='../../dis/..\\x')
        bak('X-Klasor göreli ve temiz', (x.hedef / 'Tatil/Gün 1/a.txt').read_bytes() == b'a' and (x.hedef / 'dis/x/b.txt').read_bytes() == b'b')
        s = ham('kesik')
        s.sendall(b'a' * (2 << 20))
        bak('yarım akışta var', x.bekle(lambda: bool(list(x.hedef.rglob('.wake-kesik.yarim')))))
        s.close()
        bak('kopma yarımı temizler', x.bekle(lambda: not list(x.hedef.rglob('.wake-*.yarim'))))

        # Açık 4 soket, beşinci ve altıncı reddedilir; aynı slotlar /oge ile paylaşılır.
        sockets = []
        try:
            for j in range(4):
                t = ham('dolu-' + str(j))
                t.sendall(b'x' * 4096)
                sockets.append(t)
            bak('4 aktif yükleme', x.bekle(lambda: len(x.kopru('wake.durum')['canli']) == 4))
            bak('5. ve 6. yükleme 503', [yolla('dolu.txt', b'z')[0] for _ in range(2)] == [503, 503])
            bak('Göz aynı 4 slotu kullanır', x.json('POST', '/oge', b'x', x.bearer | {'X-Tur': 'link', 'X-Id': 'dolu-goz'}, True)[0] == 503)
        finally:
            for t in sockets:
                t.close()
        bak('slot ve yarım dosyalar serbest', x.bekle(lambda: not x.kopru('wake.durum')['canli'] and not list(x.hedef.rglob('.wake-*.yarim'))))

        kl = x.tmp / 'Tatil'
        (kl / 'Gün 1').mkdir(parents=True)
        (kl / 'a.txt').write_bytes(b'merhaba')
        (kl / 'Gün 1/b.bin').write_bytes(os.urandom(3 << 20))
        d = x.kopru('wake.ekle', [str(kl)])
        i = d['giden'][0]['id']
        r, c = x.istek('GET', '/wake/dosya/' + i, telefon=True)
        te, data = r.getheader('Transfer-Encoding'), r.read()
        c.close()
        with zipfile.ZipFile(io.BytesIO(data)) as z:
            bak('klasör stored chunked ZIP, baytlar aynı', te == 'chunked' and set(z.namelist()) == {'Tatil/a.txt', 'Tatil/Gün 1/b.bin'} and all(e.compress_type == zipfile.ZIP_STORED for e in z.infolist()) and z.read('Tatil/Gün 1/b.bin') == (kl / 'Gün 1/b.bin').read_bytes())
        aldim(i)
        bak('ZIP diske yazılmadı', not list(x.tmp.rglob('*.zip')))

        # C5: dosya kuyruğa girdikten sonra bir kaynak Win32 paylaşım kilidiyle okunamaz olur.
        ff = [x.tmp / f'parti-{i}.txt' for i in range(5)]
        for j, f in enumerate(ff):
            f.write_bytes(('dosya' + str(j)).encode())
        d = x.kopru('wake.ekle', list(map(str, ff)))
        parti = d['giden'][0]['parti']
        ogeler = [o for o in d['giden'] if o.get('parti') == parti]
        kernel = ctypes.windll.kernel32
        from ctypes import wintypes
        kernel.CreateFileW.restype = wintypes.HANDLE
        kernel.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, wintypes.LPVOID, wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE]
        kernel.CloseHandle.argtypes = [wintypes.HANDLE]
        kilit = kernel.CreateFileW(str(ff[2]), 0x80000000, 0, None, 3, 0, None)
        assert kilit not in (None, wintypes.HANDLE(-1).value)
        try:
            for o in ogeler:
                status, _ = indir(o['id'])
                if status == 200:
                    aldim(o['id'])
            d = x.kopru('wake.durum')
            p = next(p for p in d['partiler'] if p['id'] == parti)
            hata = next(o for o in d['giden'] if o.get('parti') == parti and o['durum'] == 'hata')
            bak('C5: 4 gitti, 1 hata; toplam korunur', p['toplam'] == 5 and p['biten'] == 4 and p['hata'] == 1 and p['boy'] == sum(f.stat().st_size for f in ff))
        finally:
            kernel.CloseHandle(kilit)
        x.kopru('wake.yeniden', hata['id'])
        bak('yalnız hata yeniden sunuldu', [o['id'] for o in kuyruk()] == [hata['id']])
        bak('yalnız hata yeniden gitti', indir(hata['id'])[0] == 200 and aldim(hata['id']) == 200)
        p = next(p for p in x.kopru('wake.durum')['partiler'] if p['id'] == parti)
        bak('C5 parti tamam ve toplam bayt eşit', p['biten'] == 5 and p['giden_bayt'] == p['boy'] and p['hata'] == 0)

        # Eski spool satırı → küçük pencere; tüm işlemler native köprüde.
        (x.veri / 'wake-giden.txt').write_text(str(ff[0]) + '\n' + str(ff[0]) + '\n' + x.cid + '\t' + str(ff[1]) + '\n', encoding='utf-8')
        x.kopru('wake.sagtik_geldi')
        ready = []
        for j in range(1, 10):
            try:
                d = x.kopru(f'k{j}.durum')
                if d['kip'] == 'gonder':
                    ready.append((j, d))
            except AssertionError:
                pass
        bak('eski spool tekilleşti ve doğrudan hap', len(ready) == 2 and any(d['hal'] == 'hazir' and len(d['ogeler']) == 1 for _, d in ready) and any(d['pil'] and d['dogrudan'] and d['alici']['id'] == x.cid for _, d in ready))
        for j, _ in ready:
            x.kopru(f'k{j}.vazgec')
            x.kopru(f'k{j}.kapat')

        # Test HKCU alt anahtarı, gerçek Software\Classes'a dokunulmaz.
        import winreg
        x.kopru('wake.sagtik', True)
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, x.root + r'\*\shell\Wake\shell\c00\command') as k:
            cmd = winreg.QueryValueEx(k, '')[0]
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, x.root + r'\Directory\shell\Wake\shell\zsec\command') as k:
            sec = winreg.QueryValueEx(k, '')[0]
        bak('sağ tık exe ve cihaz argümanları', cmd == f'"{x.exe}" --wake-gonder --cihaz {x.cid} "%1"' and sec == f'"{x.exe}" --wake-gonder "%1"')
        x.kopru('goz.cihaz_kaldir', x.cid)
        def cihaz_yok():
            try:
                with winreg.OpenKey(winreg.HKEY_CURRENT_USER, x.root + r'\*\shell\Wake\shell\c00'):
                    return False
            except FileNotFoundError:
                return True
        bak('eşleşme değişince menü yenilendi', x.bekle(cihaz_yok))
        x.kopru('wake.sagtik', False)
        bak('sağ tık test ağacı kaldırıldı', not x.kopru('wake.durum')['sagtik'])
        # 30 sn boşta CPU (tam exe, yalnız Wake iş parçacığına atfedilmez).
        from ctypes import wintypes
        kernel.OpenProcess.restype = wintypes.HANDLE
        kernel.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
        handle = kernel.OpenProcess(0x1000, False, x.p.pid)
        def cpu():
            v = [wintypes.FILETIME() for _ in range(4)]
            assert kernel.GetProcessTimes(handle, *map(ctypes.byref, v))
            return sum((t.dwHighDateTime << 32) + t.dwLowDateTime for t in v[2:]) / 1e7
        try:
            a = cpu()
            time.sleep(30)
            art = cpu() - a
            print(f'CPU_30SN_ARTIS={art:.6f}', flush=True)
            bak('boşta CPU < 0.3 CPU sn / 30 sn', art < .3)
        finally:
            kernel.CloseHandle(handle)
        tamam = True
    finally:
        if x:
            x.kapat()
        print(f'wake-exe: {sum(sonuc)}/{len(sonuc)} kontrol; ' + ('TAMAMLANDI' if tamam else 'TAMAMLANMADI'), flush=True)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    run(int(sys.argv[1]) if len(sys.argv) > 1 else 1024)
