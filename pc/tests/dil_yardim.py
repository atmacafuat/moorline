"""Denemeler için dil: MOORLINE_DIL=en ise sayfa ?dil=en ile açılır ve beklenen Türkçe metinler T() ile İngilizceye çevrilir.

  from dil_yardim import DIL, T, dil_url
  pg.goto(dil_url(url));  assert T("Telefon yok") in metin
T(s): s tablodaki bir Türkçe değerse (ya da değerlerden oluşuyorsa) İngilizce karşılığı, değilse s (veri, Rust metni).
"""
import json, os, pathlib, re, subprocess

DIL = "en" if os.environ.get("MOORLINE_DIL") == "en" else "tr"
_HELM = pathlib.Path(__file__).resolve().parents[1] / "helm"
_TR, _EN = {}, {}
if DIL == "en":
    js = "globalThis.window=globalThis;" + "".join(f"require({json.dumps(str(_HELM / f))});" for f in ("dil-tr.js", "dil-en.js")) + "console.log(JSON.stringify(window.DIL))"
    _d = json.loads(subprocess.run(["node", "-e", js], capture_output=True, text=True, encoding="utf-8", check=True).stdout)
    _TR, _EN = _d["tr"], _d["en"]
    _TERS = {}
    for k, v in _TR.items():
        _TERS.setdefault(v, _EN[k])
    # yer tutuculu değerler: '{n} gönderi' → regex
    _KALIP = [(re.compile("^" + re.sub(r"\\\{(\w+)\\\}", r"(?P<\1>.+?)", re.escape(v)) + "$"), _EN[k]) for k, v in _TR.items() if "{" in v]


def T(s):
    if DIL == "tr" or not isinstance(s, str):
        return s
    if s in _TERS:
        return _TERS[s]
    for r, en in _KALIP:
        m = r.match(s)
        if m:
            return re.sub(r"\{(\w+)\}", lambda x: m.groupdict().get(x.group(1), x.group(0)), en)
    return s


def dil_url(u):
    if DIL == "tr":
        return u
    return u + ("&" if "?" in u else "?") + "dil=en"
