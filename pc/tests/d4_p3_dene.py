"""Şef dış kapısı: Python'suz açılış, eksik araçlar, native Kumanda, süreç ağacı.
MOORLINE_EXE=<mutlak hedef> python pc/tests/d4_p3_dene.py
Gerçek AppData/HKCU, ekran, ses, sürücü, dış URL kullanılmaz.
"""
import json
import socket
import subprocess
import time
from pathlib import Path
from d4_exe_destek import Exe, processes, ses_fixture


def fixture(x):
    actions = x.tmp / 'appdata/Kumanda'
    actions.mkdir(parents=True)
    (actions / 'eylemler.txt').write_text('# yorum korunmalı\n', encoding='utf-8')
    flux = x.tmp / 'appdata/Flux'
    flux.mkdir()
    (flux / 'settings.json').write_text('\ufeff' + json.dumps({'Mode': 'wifi', 'WifiMbps': 25, 'UsbMbps': 37, 'Res': 'dengeli'}), encoding='utf-8')
    for key in ('FLUX_EXE', 'ODAK_EXE', 'SES_EXE'):
        x.env[key] = str(x.tmp / (key + '-yok.exe'))


with Exe(fixture=fixture) as x:
    assert x.call('helm.sayfalar')['sayfalar'] == ['bugun', 'goz', 'wake', 'pano', 'kumanda', 'ekran', 'kamera', 'ses', 'ayarlar']
    assert x.call('ekran.durum')['ayar']['mbps'] == 37
    for _ in range(2):
        e, k = x.call('ekran.ac'), x.call('kamera.ac')
        # Python sözleşmesinin adı "eksik"; uydurma "yok" enum'u eklenmez.
        assert e['asama'] == 'eksik' and 'Flux.exe' in e['eksik'] and not e['surec'], e
        assert k['asama'] == 'eksik' and k['eksik'], k
    assert x.call('ekran.ayar', {'mode': 'usb', 'mbps': 999, 'rot': True})['ayar']['mbps'] == 150
    assert x.call('ekran.ayar', {'foo': 1})['ok'] is False
    assert x.call('kamera.komut', {'komut': 'cik'}) is False
    assert x.call('kamera.lut_sec') == ''  # ekransız kipte diyalog açılmaz
    assert x.call('ses.durum')['eksik'] is True
    assert not x.call('ses.yol', 'bt')['surec']
    d = x.call('ses.ayar', {'seviye': 4, 'denge': -4, 'tampon': 9, 'oto': False, 'kisayol_mod': 'alt+shift'})
    assert (d['ayar']['seviye'], d['ayar']['denge'], d['ayar']['tampon']) == (1., -1., 10)
    assert x.call('ses.kapat')['surec'] is False
    assert x.wait(lambda: x.call('kumanda.durum')['hazir'])
    assert x.call('kumanda.exe_sec') is None
    assert x.call('kumanda.eylemler_yaz', [{'id':'a','ad':'A','simge':'x','exe':str(Path(x.exe))}])['durum'] == 'tamam'
    # Deck geçişi: katalog deck.json'a yazılır; eski eylemler.txt dokunulmadan kalır, deck.json'un ilk hali .yedek'e alınır.
    assert (x.tmp / 'appdata/Kumanda/eylemler.txt').read_text(encoding='utf-8') == '# yorum korunmalı\n'
    assert (x.tmp / 'appdata/Kumanda/deck.json.yedek').exists() or not (x.tmp / 'appdata/Kumanda/deck.json.yedek').parent.joinpath('deck.json').exists()
    assert x.call('kumanda.eylemler_yaz', [{'id':'kapat','ad':'X','exe':'x'}])['hata'] == 'gecersiz'
    big = x.call('kumanda.eylemler_yaz', [{'id':'a','ad':'a','exe':'x' * 9000}])
    assert big['hata'] == 'buyuk' and big['sinir'] == 8192 and big['bayt'] > 8192, big
    assert x.call('kumanda.calistir', 'a', True)['durum'] == 'kuru'
    assert all(v == 0 for v in x.call('helm.mesgul_ayrinti').values())
    b = {r['id']: r for r in x.call('helm.ayarlar')['bagimlilik']}
    assert list(b) == ['uc', 'ag', 'duvar', 'net', 'apple', 'ffmpeg', 'ytdlp', 'ekran', 'kamera'], b
    assert b['uc']['hal'] == 'tamam' and all(r['hal'] in ('tamam', 'sorun', 'bilinmiyor', 'bekle') for r in b.values()), b
    assert all(r['hal'] == 'sorun' for r in b.values() if r['duzelt']), b
    for i, h in (('duvar', 'powershell.exe'), ('ag', 'ms-settings:'), ('net', 'https://dotnet.microsoft.com/'), ('apple', 'ms-windows-store:')):
        assert h in x.call('helm.teshis_duzelt', i)['kayit'][1], i  # yalnız kaydedilir, açılmaz
    assert x.call('helm.teshis_duzelt', 'calc.exe') == {'ok': False}
    isler = x.call('goz.isler')  # Conch UI fixture'ındaki null'dan bağımsız gerçek köprü.
    assert isinstance(isler, dict) and isinstance(isler['projeler'], list) and isinstance(isler['isler'], list), isler
    x.check_tree()
print('D4-P3: bütün native açılış/eksik araç/Kumanda kontrolleri geçti', flush=True)


def child_fixture(x):
    x.env['SES_EXE']=str(ses_fixture(x.tmp))
    x.env['D4_KOMUT_LOG']=str(x.tmp/'stdin.log')


with Exe(fixture=child_fixture) as x:
    log=x.tmp/'stdin.log'
    x.call('ses.yol','bt')
    assert x.wait(lambda:log.exists() and '"komut":"yol"' in log.read_text(encoding='utf-8'))
    x.check_tree()
    children={r['ProcessId'] for r in processes() if r['ParentProcessId']==x.p.pid and r['Name'].lower()=='ses-fixture.exe'}
    assert children,'C# fixture alt süreci görülmedi'
    # Yalnız bu testin exe'si: ani bitişte Windows Job Object çocuğu götürmeli.
    x.p.kill();x.p.wait(5)
    assert x.wait(lambda:not any(r['ProcessId'] in children for r in processes()),5),'Job Object alt süreci kapatmadı'
print('D4-P3: C# JSON borusu ve ani bitişte Job Object temizliği geçti (fixture)',flush=True)


# Kurulum başarısızsa eski sürüm "--yeniden" ile açılır: eski süreç (stdin borusu) kapanana dek bekler, sonra açılır.
with Exe() as x:
    y=subprocess.Popen([x.exe,'--yeniden'],env=x.env,stdin=subprocess.PIPE,creationflags=subprocess.CREATE_NO_WINDOW)
    try:
        time.sleep(1.5)
        assert y.poll() is None,'--yeniden eski süreci beklemedi'
        x.p.kill();x.p.wait(5)
        y.stdin.close()
        assert x.wait(lambda:x.call('helm.sayfalar').get('sayfalar')),'--yeniden açılmadı'
        assert y.poll() is None
    finally:
        x.p.kill();x.p=y;x.ids.add(y.pid)
print('D4-P3: --yeniden eski sürecin kapanmasını bekleyip açıldı',flush=True)


# ffmpeg yokken Başlat: indirme sürerken "basliyor" (kilitlenme yok), bitince araç kendiliğinden ve ffmpeg yoluyla başlar; inmezse açık hata.
# İnternete çıkılmaz: HTTPS_PROXY yerel bir dinleyicidir, bağlantıyı tutar; "indi" anı PATH'e konan boş ffmpeg.exe ile taklit edilir.
def ffmpegsiz(x):
    x.vekil = socket.create_server(('127.0.0.1', 0))
    x.bin = x.tmp / 'bin'
    x.bin.mkdir()
    fx = str(ses_fixture(x.tmp))
    x.env.update(FLUX_EXE=fx, ODAK_EXE=fx, D4_KOMUT_LOG=str(x.tmp / 'stdin.log'), LOCALAPPDATA=str(x.tmp / 'yerel'), NO_PROXY='', no_proxy='',
                 HTTPS_PROXY=f'http://127.0.0.1:{x.vekil.getsockname()[1]}', PATH=x.env['PATH'] + ';' + str(x.bin))


for ad in ('ekran', 'kamera'):
    with Exe(fixture=ffmpegsiz) as x:
        x.vekil.settimeout(20)
        log = x.tmp / 'stdin.log'
        bilgi = lambda: (lambda d: (d['asama'], d.get('metin') or d.get('durum') or d.get('hata')))(x.call(ad + '.durum'))
        assert bilgi()[0] == 'kapali', bilgi()     # ffmpeg eksikliği Başlat'ı kapatmaz
        x.call(ad + '.ac')
        s, _ = x.vekil.accept()
        assert bilgi() == ('basliyor', 'indiriliyor'), bilgi()
        assert not log.exists()
        s.close()                                   # indirme düştü
        assert x.wait(lambda: bilgi() == ('hata', 'indirilemedi')), bilgi()
        x.call(ad + '.ac')                          # yeniden Başlat → yeniden iner
        s, _ = x.vekil.accept()
        (x.bin / 'ffmpeg.exe').write_bytes(b'')
        s.close()
        assert x.wait(lambda: log.exists() and '"baglan"' in log.read_text(encoding='utf-8')), bilgi()
        x.call(ad + ('.durdur' if ad == 'ekran' else '.kapat'))
        x.vekil.close()
    print(f'D4-P3: {ad} ffmpeg indirmesini bekleyip kendiliğinden başladı', flush=True)
