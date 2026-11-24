"""D4 beş kabul betiği: System32 PATH, MOORLINE_PY yok; süreç ağacı izlenir.
Şef sandbox dışında çalıştırır; test sürücüsünün Python'u mutlak sys.executable'dır.
Çıktı klasörü ve bütün uygulama verileri geçicidir. HKCU test kökü kurulmuyor.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import uuid
from d4_exe_destek import processes

ROOT=Path(__file__).resolve().parents[2]
OUT=Path(tempfile.mkdtemp(prefix='d4-python-yok-kapi-'))
exe=str(Path(os.environ['MOORLINE_EXE']).resolve(strict=True))
win=Path(os.environ['SystemRoot'])
env=os.environ | {'MOORLINE_EXE':exe,'MOORLINE_PENCERESIZ':'1',
    'PATH':str(win/'System32'),
    'MOORLINE_SAGTIK_KOK':'Software\\MoorlineD4P3Dene\\'+uuid.uuid4().hex}
for key in ('MOORLINE_PY','MOORLINE_WHISPER_PY','PYTHONHOME','PYTHONPATH'):
    env.pop(key,None)
results=[]
for name in ('test_guvenlik.py','eslesme_ekran_dene.py','conch_kabul_dene.py','ayarlar_ekran_dene.py','kumanda_dene.py'):
    work=OUT/name.removesuffix('.py')
    work.mkdir()
    child_env=env | {'MOORLINE_VERI':str(work/'veri'),'APPDATA':str(work/'appdata'),'TEMP':str(work),'TMP':str(work)}
    cmd=[sys.executable,str(ROOT/'pc/tests'/name)]
    if name in ('conch_kabul_dene.py','ayarlar_ekran_dene.py'):
        cmd.append(str(work/'goruntuler'))
    roots=set(); tracked=set(); bad=[]; errors=[]; stop=threading.Event()
    def monitor():
        while not stop.is_set():
            try:
                rows=processes()
                # Yalnız bu kapıdan türeyen süreçler: önceden çalışan uygulamalar korunur.
                descendants={proc.pid}
                for _ in rows:
                    nxt=descendants | {r['ProcessId'] for r in rows if r['ParentProcessId'] in descendants}
                    if nxt==descendants: break
                    descendants=nxt
                roots.update(r['ProcessId'] for r in rows if r['ProcessId'] in descendants and r['Name'].lower()=='moorline.exe')
                tracked.update(roots)
                for _ in rows:
                    nxt=tracked | {r['ProcessId'] for r in rows if r['ParentProcessId'] in tracked}
                    if nxt==tracked: break
                    tracked.update(nxt)
                bad.extend(r for r in rows if r['ProcessId'] in tracked and r['Name'].lower() in ('python.exe','pythonw.exe','py.exe'))
            except Exception as e:
                errors.append(repr(e))
            stop.wait(.02)
    with (work/'sonuc.log').open('wb') as log:
        proc=subprocess.Popen(cmd,cwd=ROOT,env=child_env,stdout=log,stderr=subprocess.STDOUT,creationflags=subprocess.CREATE_NO_WINDOW)
        th=threading.Thread(target=monitor,daemon=True);th.start()
        try:
            code=proc.wait(timeout=600)
        except subprocess.TimeoutExpired:
            subprocess.run(['taskkill','/T','/F','/PID',str(proc.pid)],creationflags=subprocess.CREATE_NO_WINDOW,capture_output=True)
            code=-1
        finally:
            stop.set();th.join(3)
    # CIM ayrı kanıt: ParentProcessId alanı kaydedilir; Toolhelp örneklemesi kısa çocukları izler.
    raw=subprocess.check_output([str(win/'System32/WindowsPowerShell/v1.0/powershell.exe'),'-NoProfile','-NonInteractive','-Command',
        'Get-CimInstance Win32_Process | Select ProcessId,ParentProcessId,Name | ConvertTo-Json -Compress'],creationflags=subprocess.CREATE_NO_WINDOW,timeout=20)
    rows=json.loads(raw.decode('utf-8-sig',errors='replace'))
    leftover=[r for r in rows if r['ProcessId'] in tracked]
    native_ok=bool(roots) or name=='ayarlar_ekran_dene.py'  # bu test yalnız UI fixture'ıdır
    result={'test':name,'exit':code,'native_goruldu':native_ok,'moorline_pid':sorted(roots),'python_alt_surec':bad,'izleme_hatasi':errors,'kalan':leftover}
    results.append(result)
    print(json.dumps(result,ensure_ascii=False),flush=True)
(OUT/'ozet.json').write_text(json.dumps(results,ensure_ascii=False,indent=2),encoding='utf-8')
print('KAPI_ARTIFAKT',OUT,flush=True)
sys.exit(0 if all(r['exit']==0 and r['native_goruldu'] and not(r['python_alt_surec'] or r['izleme_hatasi'] or r['kalan']) for r in results) else 1)
