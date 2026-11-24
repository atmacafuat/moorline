"""Kapı yardımcısı regresyonu: kurulu Windows py.exe, exe açılışını engellemez.
Gerçek Moorline/alt süreç/pencere açılmaz; yalnız Popen'a verilecek ortam incelenir.
"""
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import d4_exe_destek as destek


class BaslatmaDurdu(Exception):
    pass


class OrtamDene(unittest.TestCase):
    def test_windows_py_kurulu_olsa_da_surec_denetimine_ulasir(self):
        captured = {}

        def popen(*args, **kwargs):
            captured.update(kwargs['env'])
            raise BaslatmaDurdu()

        with tempfile.TemporaryDirectory(prefix='d4-ortam-birim-') as tmp:
            with patch.dict(os.environ, {'MOORLINE_EXE':__file__, 'MOORLINE_PY':'eski.exe', 'MOORLINE_WHISPER_PY':'eski.exe'}):
                with patch.object(destek.tempfile, 'mkdtemp', return_value=tmp), \
                     patch.object(destek.subprocess, 'Popen', side_effect=popen), \
                     patch.object(destek.shutil, 'which', return_value=str(Path(os.environ['SystemRoot'])/'py.exe')):
                    with self.assertRaises(BaslatmaDurdu):
                        destek.Exe()
        self.assertEqual(captured['PATH'], str(Path(os.environ['SystemRoot'])/'System32'))
        self.assertNotIn('MOORLINE_PY',captured)
        self.assertNotIn('MOORLINE_WHISPER_PY',captured)
        self.assertEqual(captured['MOORLINE_PENCERESIZ'],'1')


if __name__=='__main__':
    unittest.main()
