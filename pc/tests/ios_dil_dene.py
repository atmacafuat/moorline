"""iPhone metinleri: Swift'teki görünen her Türkçe metnin İngilizce karşılığı var mı (Mac gerekmez).

Türkçe harf taşıyan her sabit metin ve CAGRI'daki çağrıların metni denetlenir; Türkçe harfsiz metin başka bir
yardımcıya verilirse (ör. satir("Depolama")) görülmez.

  py -3.13 pc/tests/ios_dil_dene.py
"""
import pathlib, re, sys
sys.stdout.reconfigure(encoding="utf-8")

IOS = pathlib.Path(__file__).resolve().parents[2] / "ios"
HARF = re.compile("[çğıöşüÇĞİÖŞÜ]")
# Metni gösteren çağrılar: doğrudan içlerindeki sabit metin çevrilir (SwiftUI, String(localized:), L).
CAGRI = re.compile(r"(?:\bL|\bText|\bButton|\bLabel|\bToggle|\bPicker|\bSection|\bTab|\bMenu|\bnavigationTitle|\baccessibility(?:Label|Hint)"
                   r"|\bContentUnavailableView|\bIntentDescription|\bconfirmationDialog|\bgoster|\bsendError)\($"
                   r"|\b(?:localized|title|shortTitle|requestValueDialog|baslik|prompt): $|LocalizedStringResource = $")
# Çevrilmeyen: marka, sabit proje adı, iki dilde aynı yazılanlar; günlük (log.) ve demo satırları ayrıca atlanır.
HARIC = {"Göz", "Shorts fabrikası", "Panel", "Bonjour", "Retina", "Moorline", "Aa", "PC", "TLS", "\0 ms"}
KOMUT = re.compile(r"\w+: [\w|]+\Z")   # kamera komutunun beklenen değeri: "ae: auto|manual"


def tablo(p):
    """.strings: (anahtar → değer, yinelenen anahtarlar)."""
    s = re.sub(r"/\*.*?\*/", "", p.read_text(encoding="utf-8"), flags=re.S)
    c = re.findall(r'^"((?:[^"\\]|\\.)*)"\s*=\s*"((?:[^"\\]|\\.)*)";', s, re.M)
    a = [k for k, _ in c]
    return dict(c), sorted({k for k in a if a.count(k) > 1})


def metinler(s):
    """Swift kaynağındaki sabit metinler: (satır, öncesi, metin, L içinde mi). İç içe \\( … ) ve yorumlar çözülür."""
    cikti = []

    def dizi(i, once, l_ici):
        bas, parca = i, []
        while s[i] != '"':
            if s.startswith("\\(", i):
                i = kod(i + 2, True, False)
                parca.append("\0")
            elif s[i] == "\\":
                parca.append(s[i:i + 2]); i += 2
            else:
                parca.append(s[i]); i += 1
        cikti.append((s.count("\n", 0, bas) + 1, once, "".join(parca), l_ici))
        return i + 1

    def kod(i, ic, l_ici):
        while i < len(s):
            if s.startswith("//", i):
                i = s.find("\n", i)
                if i < 0:
                    return len(s)
            elif s.startswith("/*", i):
                i = s.index("*/", i) + 2
            elif s.startswith('"""', i):
                i = s.index('"""', i + 3) + 3
            elif s[i] == '"':
                i = dizi(i + 1, s[max(0, i - 60):i], l_ici)
            elif s[i] == "(":
                i = kod(i + 1, True, l_ici or re.search(r"\bL$", s[max(0, i - 2):i]) is not None)
            elif s[i] == ")" and ic:
                return i + 1
            else:
                i += 1
        return i

    kod(0, False, False)
    return cikti


def eksikler(s, en):
    kalip = [re.compile(re.sub(r"%(?:lld|@)", "\0", re.escape(k)) + r"\Z") for k in en if "%" in k]
    satirlar = s.split("\n")
    for no, once, m, l_ici in metinler(s):
        duz = m.replace("\0", "")
        if not re.search(r"[^\W\d_]{2}", duz) or m in en or m in HARIC or KOMUT.match(m) or any(k.match(m) for k in kalip):
            continue
        satir = satirlar[no - 1]
        if "log." in satir or "Demo.acik" in satir or "applicationName" in satir:
            continue
        if l_ici or HARF.search(duz):
            yield no, m.replace("\0", "…")
        elif CAGRI.search(once):
            yield no, m.replace("\0", "…")


# Kendi denemesi: ayrıştırıcı bozulursa boş liste "geçti" görünmesin.
ornek = 'Text("Var"); L(a ? "Yok" : "Var") // L("yorum")\nText("\\(n) yeni"); x = "Şu"; f("\\(L("İç")) son")'
assert sorted(m for _, m in eksikler(ornek, {"Var": "", "%lld yeni": ""})) == sorted(["Yok", "Şu", "İç"])

en, cift = tablo(IOS / "Ortak/en.lproj/Localizable.strings")
hata = [f"yinelenen anahtar: {k}" for k in cift]
hata += [f"boş çeviri: {k}" for k, v in en.items() if not v.strip()]
say = lambda t: sorted(re.findall(r"%(?:lld|@)", t))
hata += [f"yer tutucu farklı: {k}" for k, v in en.items() if say(k) != say(v)]
kaynak = [p for p in sorted(IOS.rglob("*.swift")) if p.name != "DemoVeri.swift"]
for p in kaynak:
    hata += [f"{p.relative_to(IOS).as_posix()}:{no} İngilizcesi yok: {m}" for no, m in eksikler(p.read_text(encoding="utf-8"), en)]

# Siri cümleleri ayrı tabloda; anahtar koddakiyle aynı, her çeviride uygulama adı olmalı.
AD = "${applicationName}"
niyet = (IOS / "Goz/Niyetler.swift").read_text(encoding="utf-8")
cumle = {c.replace(r"\(.applicationName)", AD) for l in re.findall(r"phrases: \[(.*?)\]", niyet, re.S) for c in re.findall(r'"([^"]*)"', l)}
assert cumle, "Siri cümlesi bulunamadı"
for dil in ("en", "tr"):
    t, cift = tablo(IOS / f"Goz/{dil}.lproj/AppShortcuts.strings")
    hata += [f"AppShortcuts {dil}: {k}" for k in sorted(cumle ^ set(t)) + cift]
    hata += [f"AppShortcuts {dil} uygulama adı yok: {k}" for k, v in t.items() if AD not in v]

print(f"{len(en)} çeviri, {len(kaynak)} dosya, {len(cumle)} Siri cümlesi")
for h in hata:
    print("HATA", h)
print("SONUÇ", "GEÇTİ" if not hata else f"KALDI ({len(hata)})")
sys.exit(1 if hata else 0)
