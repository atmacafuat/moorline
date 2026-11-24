"""Şef dış ölçümü: Python'suz/ekransız native exe, 60 sn; sayı uydurmaz."""
import json
import os
from pathlib import Path
import subprocess
import time
from d4_exe_destek import Exe

with Exe() as x:
    assert all(v==0 for v in x.call('helm.mesgul_ayrinti').values())
    time.sleep(5)  # açılış tek seferlik işleri ölçümün dışında
    ps=Path(os.environ['SystemRoot'])/'System32/WindowsPowerShell/v1.0/powershell.exe'
    # CREATE_NO_WINDOW çocuğu kendi gizli konsoluna yazar; çıktı boruyla alınmazsa kaybolur.
    r=subprocess.run([str(ps),'-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-File',
        str(Path(__file__).with_name('d4_bosta_olc.ps1')),'-MoorlinePid',str(x.p.pid),'-Saniye','60'],
        check=True,capture_output=True,creationflags=subprocess.CREATE_NO_WINDOW,timeout=90)
    o=json.loads(r.stdout.decode('utf-8-sig',errors='replace'))
    print(f"OLCUM private_bytes={o['private_bytes']} ({o['private_bytes']/2**20:.1f} MiB) working_set={o['working_set']} ({o['working_set']/2**20:.1f} MiB)"
          f" cpu_artis_ms_{round(o['saniye'])}sn={o['cpu_artis_ms']:.1f} thread_sayisi={o['thread_sayisi']} hedef_private_30mb={o['hedef_private_30mb']}",flush=True)
    x.check_tree()
