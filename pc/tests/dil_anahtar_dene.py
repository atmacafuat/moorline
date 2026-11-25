"""Dil tabloları: her anahtar iki dilde var, kodda kullanılan her anahtar tabloda var, yer tutucular eşleşir.

  py -3.11 pc/tests/dil_anahtar_dene.py        (node gerekir; pencere açmaz)
"""
import json, pathlib, re, subprocess, sys
sys.stdout.reconfigure(encoding='utf-8')

HELM = pathlib.Path(__file__).resolve().parents[1] / "helm"
tablo_js = [HELM / "dil-tr.js", HELM / "dil-en.js"]
yukle = "globalThis.window=globalThis;" + "".join(f"require({json.dumps(str(p))});" for p in tablo_js) + "console.log(JSON.stringify(window.DIL))"
D = json.loads(subprocess.run(["node", "-e", yukle], capture_output=True, text=True, encoding="utf-8", check=True).stdout)
tr, en = D["tr"], D["en"]
hata = []
hata += [f"en'de yok: {k}" for k in tr if k not in en]
hata += [f"tr'de yok: {k}" for k in en if k not in tr]
yer = lambda s: sorted(set(re.findall(r"\{(\w+)\}", s)))
hata += [f"yer tutucu farklı: {k} {yer(tr[k])} / {yer(en[k])}" for k in tr if k in en and yer(tr[k]) != yer(en[k])]
hata += [f"boş: {k}" for k in tr if not str(tr[k]).strip() or not str(en.get(k, "x")).strip()]

kod = [*HELM.glob("*.js"), *HELM.glob("*.html"), HELM.parent / "arayuz.html"]
kullanilan = set()
for p in kod:
    if p.name.startswith("dil"):
        continue
    s = p.read_text(encoding="utf-8")
    kullanilan |= set(re.findall(r"""\bt\(\s*['"]([a-z0-9_]+\.[a-z0-9_.]+)['"]""", s))
    kullanilan |= set(re.findall(r"""data-l[atp]?=["']([a-z0-9_]+\.[a-z0-9_.]+)["']""", s))
hata += [f"tabloda yok: {k}" for k in sorted(kullanilan) if k not in tr]

print(f"{len(tr)} anahtar, kodda {len(kullanilan)} kullanım")
for h in hata:
    print("HATA", h)
print("SONUÇ", "GEÇTİ" if not hata else f"KALDI ({len(hata)})")
sys.exit(1 if hata else 0)
