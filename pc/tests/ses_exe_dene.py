"""ses_dene MOORLINE_EXE kipi: gerçek ses.exe'ye native ses.* köprüsünden USB PCM.
Telefon göndericisi taklittir; fiziksel Bluetooth/iPhone kabulü değildir.
"""
import json
import math
import os
from pathlib import Path
import socket
import struct
import threading
import time
from d4_exe_destek import Exe, port


def main():
    actual = Path(os.environ.get('SES_EXE') or Path(__file__).resolve().parents[1] / r'ses\bin\Release\net10.0-windows10.0.19041.0\ses.exe').resolve(strict=True)
    p = port()
    with socket.create_server(('127.0.0.1', p)) as tel:
        with Exe({'SES_EXE':str(actual), 'SES_USB_DENE_PORT':str(p), 'SES_KISAYOL':'0'}) as x:
            # Alt süreç başlangıçta yok; ayarlar açılmadan kalıcılaştırılır.
            assert not x.call('ses.durum')['surec']
            x.call('ses.ayar', {'seviye':0., 'sessiz':True, 'tampon':40, 'kisayol':False, 'medya_tus':False, 'oto':False})
            x.call('ses.yol', 'yayin')
            assert x.wait(lambda:x.call('ses.durum')['s'].get('yayin', {}).get('acik'))
            errors = []

            def send(jitter=0., speed=1.):
                try:
                    tel.settimeout(8)
                    s, _ = tel.accept()
                    with s:
                        s.sendall((json.dumps({'v':1,'sr':48000,'ch':2,'fmt':'s16le'})+'\n').encode())
                        begin = time.monotonic()
                        import random
                        for i in range(1000):
                            due = begin + i * .01 / speed + (random.uniform(0,jitter) if jitter else 0)
                            time.sleep(max(0.,due-time.monotonic()))
                            pcm = b''.join(struct.pack('<hh', *([int(8000*math.sin((i*480+j)*math.tau*440/48000))]*2)) for j in range(480))
                            s.sendall(struct.pack('<IQ',8+len(pcm),int(i*.01/speed*1e9))+pcm)
                except BaseException as e:
                    errors.append(repr(e))

            for name,jitter,speed in [('duz',0.,1.),('titresim',.025,1.),('saat_kaymasi',0.,1.001)]:
                rows=[]
                th=threading.Thread(target=send,args=(jitter,speed));th.start()
                assert x.wait(lambda:x.call('ses.durum')['s'].get('yayin',{}).get('link')=='usb',8)
                start=time.monotonic()
                while th.is_alive():
                    d=x.call('ses.durum')['s']
                    if time.monotonic()-start>5 and d.get('yayin',{}).get('link')=='usb':
                        rows.append(d)
                    time.sleep(.15)
                th.join()
                assert not errors,errors
                assert rows,(name,'tampon ölçümü yok')
                avg=sum(r['yayin']['tampon_ms'] for r in rows)/len(rows)
                assert abs(avg-40)<=15,(name,avg)
                assert x.call('ses.durum')['ayar']['sessiz'] is True
                print('SES_EXE_NATIVE',name,'tampon_ms',avg,flush=True)
                assert x.wait(lambda:x.call('ses.durum')['s']['yayin']['link']=='',8)
                x.check_tree()
            assert x.call('helm.mesgul_ayrinti')['ses']==0
            x.call('ses.yol','kapali')
            assert not x.call('ses.durum')['surec']
            x.check_tree()
    print('ses_dene exe: native köprü + gerçek C# + üç PCM senaryosu geçti',flush=True)


if __name__=='__main__':
    main()
