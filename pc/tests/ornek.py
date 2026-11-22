"""Salt okur: ilham/ içinden en yeni 60 incelemeyi ornek.js'ye (window.ORNEK) döker. goz modülünü import etmez."""
import json, re, sys, time, urllib.parse
from pathlib import Path

KOK = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(KOK / "pc"))
from surec import veri_klasoru  # noqa: E402
ILHAM = veri_klasoru() / "ilham"
BOLUMLER = {"ne anlatıyor": "konu", "doğru": "dogru", "işimize": "yarar", "biçim": "bicim",
            "başlık": "baslik", "ne": "ne", "kanca": "kanca", "görsel": "gorsel", "anlatım": "anlatim",
            "neden": "neden", "somut": "fikir", "bizim": "fikir", "tek somut": "fikir", "senin notun": "istek"}


def notu_coz(metin):  # goz.py notu_coz ile aynı, '## ' başlıkları dahil
    b, anahtar = {}, None
    for satir in metin.splitlines():
        m = re.match(r"\s*[-*]?\s*\*\*(.+?):?\*\*:?\s*(.*)", satir) or re.match(r"#{1,3}\s+(.+?):?\s*()$", satir)
        if m:
            etiket = m.group(1).strip().replace("İ", "i").replace("I", "ı").lower()
            anahtar = next((v for k, v in sorted(BOLUMLER.items(), key=lambda x: -len(x[0])) if etiket.startswith(k)), None)
            if anahtar:
                b[anahtar] = m.group(2).strip()
        elif anahtar and satir.strip():
            b[anahtar] = (b[anahtar] + " " + satir.strip()).strip()
    return b


def tur_adi(k):
    u = k.get("url") or ""
    if k.get("sayfa"):
        return k["sayfa"]
    if k.get("tur") == "foto":
        return "Foto"
    if k.get("tur") == "video":
        return "Video"
    for p, ad in (("/reel", "Reel"), ("/shorts", "Short"), ("tiktok.", "TikTok"), ("/p/", "Gönderi")):
        if p in u:
            return ad
    return "Video"


def kanal(k, b):
    x = b.get("uploader") or b.get("channel")
    if not x and (m := re.match(r"Video by (.+)", b.get("title") or "")):
        x = m.group(1)
    if not x and k.get("url"):
        x = (urllib.parse.urlsplit(k["url"]).hostname or "").removeprefix("www.")
    return x or "Video"


def oku(d, ad):
    try:
        return json.loads((d / ad).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}


liste = []
for d in sorted((p.parent for p in ILHAM.glob("*/not.md") if (p.parent / "kare1.jpg").exists()), reverse=True)[:60]:
    if not re.fullmatch(r"\d{8}-\d{6}", d.name):
        continue
    metin = (d / "not.md").read_text(encoding="utf-8", errors="replace")
    k, bi = oku(d, "kaynak.json"), oku(d, "bilgi.json")
    b = notu_coz(metin)
    baslik = b.get("baslik")
    if not baslik:
        m = re.search(r"^# (?!İlham notu)(.+)$", metin, re.M)
        baslik = m.group(1) if m else next((s.strip() for s in metin.splitlines() if s.strip()), "İnceleme")
    s = int(d.name[-1])
    t = time.strptime(d.name, "%Y%m%d-%H%M%S")
    liste.append({
        "id": d.name, "tarih": time.strftime("%Y-%m-%dT%H:%M:%S", t), "tur": tur_adi(k), "kanal": kanal(k, bi),
        "baslik": baslik[:90], "url": k.get("url"), "oge": k.get("oge"), "kare": len(list(d.glob("kare*.jpg"))),
        "bolum": {**{x: "" for x in ("konu", "dogru", "yarar", "bicim", "istek")}, **b}, "not": metin[:4000],
        "hafif": bool(k.get("hafif")), "uzun": bool(k.get("uzun")), "etiketler": k.get("etiketler") or [],
        "dogrulaniyor": False, "geri": "", "gizli": False, "yeni": False,
        "kaynak": "telefon" if s % 2 == 0 else "chrome" if s % 3 == 0 else "pc", "parti": None, "sorular": []})

(Path(__file__).with_name("ornek.js")).write_text(
    "window.ORNEK=" + json.dumps(liste, ensure_ascii=False, indent=1) + ";\n", encoding="utf-8")
print(len(liste), "inceleme yazıldı")
