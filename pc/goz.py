"""Göz: iPhone uygulamasından gelen link/foto/video öğelerini alır, inceler, zevk profili çıkarır.

Helm'in bir sayfası (pencere, tepsi, tek örnek, kapanış: helm.py). `pyw goz.py` Göz'ü tek başına aynı kabukla açar.
Yalnız pencere açıkken ve anahtar açıkken 8787'yi dinler, Bonjour `_goz._tcp`
ile duyurur; pencere kapanınca sunucu, duyuru ve alt süreçler tamamen durur. Arka plan süreci yok.
Uygulama -> POST /oge. Öğe gelen/<id>/ altına yazılır, tek işçi sırayla işler:
indir/kare/döküm -> claude -p ile ilham/<tarih>/not.md + profil.md -> commit/push. Protokol: PROTOKOL.md
"""
import json, os, platform, re, secrets, shutil, socket, subprocess, sys, tempfile, threading, time, queue, urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from types import SimpleNamespace
from urllib.parse import unquote

import guven, surec
from surec import alt_surec, ayri_ac

KOK = Path(__file__).resolve().parent  # kod; kullanıcı verisi VERI'de
# Deneme kipi (`goz.py --deneme` ya da GOZ_DENEME=1): indirme, döküm ve model çağrısı yok; sabit gecikmeli sahte not üretir,
# git kaydı, dışa aktarım ve açılış API işleri kapalı. Veri geçici klasörde; farklı GOZ_PORT ile çalıştır (Bonjour 8787 dışında kapalı).
DENEME = "--deneme" in sys.argv or bool(os.environ.get("GOZ_DENEME"))
DENEME_SN = float(os.environ.get("GOZ_DENEME_SN", "1.2"))  # deneme kipinde adım başına bekleme
VERI = surec.veri_klasoru()  # %APPDATA%\Moorline (MOORLINE_VERI ezer)
ILHAM = VERI / "ilham"
GELEN = VERI / "gelen"
PROFIL = VERI / "profil.md"
ISLENEN = VERI / "islenen.txt"  # işlenmiş öğe id'leri (tekrar önleme)
GUNLUK = VERI / "sunucu.log"
ISLER = VERI / "isler.md"     # fikirden işe: proje başlıkları altında maddeler
OZET = VERI / "ozet"          # haftalık özetler ozet/<tarih>.md
AYAR = VERI / "ayar.json"     # kullanıcı ayarları (kisi()) + anahtarın ilk görüldüğü gün (anahtarın kendisi değil, kısa özeti)
UZUN_SN = 90  # bundan uzun video: 10 kare + zaman damgalı döküm
PORT = int(os.environ.get("GOZ_PORT", 8787))
YEREL_PORT = int(os.environ.get("GOZ_YEREL_PORT") or PORT + 1)  # tarayıcı eklentisi (yalnız 127.0.0.1, düz HTTP)
YUKLEME = threading.BoundedSemaphore(4)  # aynı anda en çok 4 büyük yükleme (/oge, /wake/al)
WAKE: dict = {"sinif": None}  # helm/wake.py kaydeder: /wake/* telefon uçları TLS sunucusundan
SINIR = 500 * 1024 * 1024
SIRA: queue.Queue = queue.Queue()
KILIT = threading.Lock()
AD = platform.node() or "pc"
GIZLI = getattr(subprocess, "CREATE_NO_WINDOW", 0)  # pythonw altında her alt süreç konsol açmasın

# Arayüzün okuduğu canlı durum
CALISAN: dict = {}       # işlenen öğeler (en çok ISCI): id -> {tur, ad, adim, adimlar: {indir, dokum, incele}}
SON_HATA: dict = {}      # son geçici hata (pencerede); başarılı işte silinir
ISCI = 3                 # aynı anda en çok 3 gönderi (indirme/döküm/API eşzamanlı; dosya yazımları kilitli)
AKTIF = [0]              # işlenmekte olan öğe sayısı
TOPLU: dict = {"yeni": 0}  # sıra boşalınca: örüntüleri bir kez yenile + tek commit
PROFIL_KILIT = threading.Lock()
HATALAR = VERI / "hatalar.json"  # kalıcı indirme hataları (yeniden denenmez)
TELEFON: dict = {}       # eşleşmiş telefonun son görülmesi: {zaman, ip}
ESLESME_DEGISTI = guven.DEGISTI  # cihaz eklenince/onaylanınca/kaldırılınca çağrılır (Wake sağ tık cihaz listesi)
OLAYLAR: list[str] = []  # son günlük satırları
ALT = set()              # çalışan alt süreçler (kapanışta öldürülür)
YEREL = threading.local()  # işçi iş parçacığının işlediği öğe id'si; alt süreçler o öğeye bağlanır (iptal öldürür)
# Veri tasarrufu: açıkken link videosu indirilmez (başlık/açıklama/kapakla hafif inceleme).
# oto: kotalı ağ ya da iPhone erişim noktası algılandı; elle: kullanıcının seçimi (ağ değişince sıfırlanır)
TASARRUF: dict = {"elle": None, "oto": False, "neden": ""}
# Video 360p + en düşük http ses: kareler zaten 480 px, whisper için düşük ses yeter
BICIM = "bv*[height<=360]+wa[protocol^=http]/b[height<=360]/wv*+wa/w"
# Tasarrufta: KUCUK_SN altındaki videolar en düşük çözünürlükle iner, daha uzunu hafif incelenir.
KUCUK_BICIM = "wv*[height>=144]+wa/w[height<=360]/w"
KUCUK_SN = 180
# v10: parti kaydı, sıra denetimi, uygulama içi bildirim
PARTILER = VERI / "partiler.json"  # son 30 parti (yerel)
PARTI_KILIT = threading.RLock()
PARTI_ARA = 30            # sn: son gelişten sonra bu sürede gelen öğe aynı partiye girer
KAYNAKLAR = ("telefon", "chrome", "pc")
SURELER: list[float] = []  # son öğe süreleri (sn), kalan süre tahmini için
DEVAM = threading.Event()  # set: işçiler öğe alır; clear: duraklatıldı
DEVAM.set()
EKLENTI: dict = {"zaman": None}  # eklenti kalp atışı
BILDIRIMLER: list[dict] = []     # pencere öndeyken üretilen uygulama içi bildirimler
KALDIGI = [0]            # açılışta sıraya geri alınan öğe sayısı
ADIM_DURUM = {"indir": "indiriliyor", "dokum": "dinleniyor", "incele": "inceleniyor"}


def kayit(*a):
    satir = time.strftime("%d.%m %H:%M:%S ") + " ".join(str(x) for x in a)
    OLAYLAR.append(satir)
    del OLAYLAR[:-50]
    try:
        with GUNLUK.open("a", encoding="utf-8") as f:
            f.write(satir + "\n")
    except OSError:
        pass


surec.kayit = kayit
# Pencereye bağlı işler kabuktan gelir (helm.py bağlar); kabuksuz (denetim, test betiği) yalnız günlük.
# pencere: pencere var mı · on(): pencere önde ve Göz sayfası açık · yanip(): görev çubuğu yanıp söner
# baslik(ilerleme): "7/15" ya da "" · bosta(): Göz işi bitmiş olabilir ("bitince kapat") · js(kod): deneme betiği
# one(): pencere önde (hangi sayfa olursa) · goster(): tepsiden/küçükten geri getir
KABUK = SimpleNamespace(pencere=False, on=lambda: False, yanip=lambda n=3: None, baslik=lambda ilerleme: None,
                        bosta=lambda: None, js=lambda kod: None, one=lambda: False, goster=lambda: None)


def calistir(komut: list[str], input: str | None = None, timeout: float | None = None, **kw) -> subprocess.CompletedProcess:
    p = alt_surec(komut, stdin=subprocess.PIPE if input is not None else subprocess.DEVNULL,
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8",
                         errors="replace", creationflags=GIZLI, **kw)
    ALT.add(p)
    sahip = CALISAN.get(getattr(YEREL, "oid", None))
    if sahip is not None:
        sahip.setdefault("alt", set()).add(p)
        if sahip.get("iptal"):  # iptal, süreç başlarken geldiyse
            agac_oldur(p)
    try:
        out, err = p.communicate(input, timeout=timeout)
    except subprocess.TimeoutExpired:
        agac_oldur(p)
        out, err = p.communicate()
    finally:
        ALT.discard(p)
        if sahip is not None:
            sahip.get("alt", set()).discard(p)
    return subprocess.CompletedProcess(komut, p.returncode, out, err)


def agac_oldur(p: subprocess.Popen):
    # claude.cmd -> node gibi torunlar da gitsin
    subprocess.run(["taskkill", "/T", "/F", "/PID", str(p.pid)], capture_output=True, creationflags=GIZLI)


def linki_coz(metin: str) -> str | None:
    m = re.search(r"https?://\S+", metin)
    return m.group(0).rstrip(").,") if m else None


def istek_coz(metin: str) -> str:
    """Linkin yanına yazılan serbest metin (kullanıcının notu): link çıkarılınca kalan, en çok 500 karakter."""
    return re.sub(r"\s+", " ", re.sub(r"https?://\S+", " ", metin or "")).strip()[:500]


def link_anahtari(url: str) -> str:
    """Aynı gönderinin paylaşım takip kodlarını (?igsh=, ?si= ...) yok sayar; YouTube watch?v= korunur."""
    u = urllib.parse.urlsplit(url)
    k = u.netloc.lower().removeprefix("www.").removeprefix("m.") + u.path.rstrip("/")
    v = urllib.parse.parse_qs(u.query).get("v")
    return k + ("?v=" + v[0] if v else "")


def onceden_incelendi(url: str) -> str | None:
    """Daha önce incelenmişse o incelemenin ilham id'si, yoksa None."""
    k = link_anahtari(url)
    for f in ILHAM.glob("*/kaynak.json"):
        if not (f.parent / "not.md").exists():  # pencere kapanınca yarım kalan klasör incelenmiş sayılmasın
            continue
        try:
            if link_anahtari(json.loads(f.read_text(encoding="utf-8")).get("url", "")) == k:
                return f.parent.name
        except (OSError, ValueError):
            pass
    return None


# Whisper ayrı süreçte: model yüklemesi (ctranslate2) pencere sürecinde GIL'i tutup takılabiliyor ve
# tüm pencereyi donduruyordu. Alt süreç takılırsa süre dolunca öldürülür, pencere etkilenmez.
# Canlı whisper alt süreci: model Göz açıkken bir kez yüklenir; stdin'den JSON iş alır, stdout'a JSON yanıt yazar.
_WHISPER = r"""
import json, subprocess, sys, numpy as np
model = None
for satir in sys.stdin:
    try:
        is_ = json.loads(satir)
        ham = subprocess.run(["ffmpeg", "-loglevel", "error", "-i", is_["video"], "-f", "s16le", "-ac", "1", "-ar", "16000", "-"],
                             capture_output=True, creationflags=0x08000000).stdout
        ses = np.frombuffer(ham, np.int16).astype(np.float32) / 32768
        if not len(ses):
            metin = "(ses yok)"
        elif float(np.sqrt(np.mean(ses ** 2))) < 0.004:  # neredeyse sessiz: model hiç çalışmaz
            metin = "(konuşma yok)"
        else:
            if model is None:
                from faster_whisper import WhisperModel
                model = WhisperModel("small", device="cpu", compute_type="int8", local_files_only=True)
            try:
                parcalar, _ = model.transcribe(ses, vad_filter=True)
                parcalar = list(parcalar)
            except Exception:  # VAD varlığı yoksa düz çalış
                parcalar = list(model.transcribe(ses)[0])
            parcalar = [p for p in parcalar if any(c.isalnum() for c in p.text)]  # müzikte "..." bölümleri
            if not parcalar:
                metin = "(konuşma yok)"
            elif is_.get("zaman"):  # uzun video: "[m:ss] metin" satırları
                metin = "\n".join(f"[{int(p.start) // 60}:{int(p.start) % 60:02d}] {p.text.strip()}" for p in parcalar)
            else:
                metin = " ".join(p.text.strip() for p in parcalar)
        print(json.dumps({"metin": metin}), flush=True)
    except Exception as e:
        print(json.dumps({"hata": str(e)[:200]}), flush=True)
"""


class Whisper:
    """Tek canlı alt süreç (pencere kapanınca ALT ile öldürülür). Takılırsa öldürülüp sonraki işte yeniden başlar.
    BOSTA_SN boyunca iş gelmezse kapanır (model belleği bırakılır); sonraki dökümde yeniden açılır."""
    BOSTA_SN = 300

    def __init__(self):
        self.p, self.cikis, self.kilit, self.son = None, queue.Queue(), threading.Lock(), 0.0

    def _baslat(self):
        py = Path(sys.executable).with_name("python.exe")  # pythonw değil: alt süreçte std akışları olsun
        self.p = alt_surec([str(py if py.exists() else sys.executable), "-u", "-c", _WHISPER],
                           stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                           text=True, encoding="utf-8")
        ALT.add(self.p)
        self.cikis = queue.Queue()
        threading.Thread(target=lambda p=self.p, q=self.cikis: [q.put(x) for x in p.stdout], daemon=True).start()

    def _durdur(self):
        agac_oldur(self.p)
        ALT.discard(self.p)
        self.p = None

    def _bosta(self):
        if not self.kilit.acquire(blocking=False):  # döküm sürüyor
            return
        try:
            if self.p and time.time() - self.son >= self.BOSTA_SN:
                self._durdur()
                kayit("whisper: boşta, kapandı")
        finally:
            self.kilit.release()

    def coz(self, video: Path, zamanli: bool) -> str:
        with self.kilit:
            if not self.p or self.p.poll() is not None:
                self._baslat()
            try:
                self.p.stdin.write(json.dumps({"video": str(video), "zaman": zamanli}) + "\n")
                self.p.stdin.flush()
                y = json.loads(self.cikis.get(timeout=900 if zamanli else 300))
                return y.get("metin") or f"(döküm çıkarılamadı: {y.get('hata', '')})"
            except (queue.Empty, OSError, ValueError) as e:
                self._durdur()
                return f"(döküm çıkarılamadı: {type(e).__name__})"
            finally:
                self.son = time.time()
                t = threading.Timer(self.BOSTA_SN + 1, self._bosta)
                t.daemon = True
                t.start()


WHISPER = Whisper()


def dokum_cikar(video: Path, zamanli: bool = False) -> str:
    return WHISPER.coz(video, zamanli)


def video_suresi(video: Path) -> float:
    return float(calistir(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0",
                           str(video)]).stdout.strip() or 30)


def video_kareleri(video: Path, klasor: Path, sure: float, n: int = 6):
    for i in range(n):  # n eşit aralıklı kare, 480px (kısa video 6, uzun 10)
        calistir(["ffmpeg", "-y", "-loglevel", "error", "-ss", f"{sure * (i + 0.5) / n:.2f}", "-i", str(video),
                  "-frames:v", "1", "-vf", "scale=480:-2", str(klasor / f"kare{i + 1}.jpg")])


def embed_indir(url: str, ham: Path, en_cok: int):
    """Instagram /embed/captioned/ sayfasındaki karusel (sidecar) görsellerini ham/01.jpg.. olarak indirir."""
    import urllib.request
    m = re.search(r"instagram\.com/(?:[^/]+/)?(p|reel|tv)/([\w-]+)", url)
    if not m:
        return
    al = lambda u: urllib.request.urlopen(urllib.request.Request(u, headers={"User-Agent": "Mozilla/5.0"}), timeout=20)
    try:
        t = al(f"https://www.instagram.com/{m.group(1)}/{m.group(2)}/embed/captioned/").read().decode("utf-8", "replace")
    except OSError:
        return
    i = t.find("edge_sidecar_to_children")
    if i < 0:
        return  # tek görsel: kapak zaten başka yoldan geliyor
    # ponytail: çift kaçışlı JSON'dan regex; Instagram embed biçimi değişirse boş döner, kapak yolu kalır
    linkler = [json.loads('"' + json.loads('"' + x + '"') + '"')
               for x in re.findall(r'display_url\\":\\"(.*?)\\"', t[i:])][:en_cok]
    ham.mkdir(exist_ok=True)
    for n, u in enumerate(linkler, 1):
        try:
            (ham / f"{n:02}.jpg").write_bytes(al(u).read())
        except OSError:
            pass


def galeri_indir(url: str, klasor: Path, en_cok: int = 6) -> int:
    """gallery-dl ile ilk görselleri (videosuz) kare1..N.jpg yapar; kaç görsel geldiğini döner."""
    ham = klasor / "galeri"
    calistir([sys.executable, "-m", "gallery_dl", "-D", str(ham), "--range", f"1-{en_cok}", "-o", "videos=false", url])
    n = 0
    if "instagram.com" in url and not (ham.exists() and any(ham.iterdir())):
        embed_indir(url, ham, en_cok)  # gallery-dl Instagram'da giriş istiyor; embed sayfası girişsiz
    for g in sorted(ham.glob("*")) if ham.exists() else []:
        if g.suffix.lower() in (".jpg", ".jpeg", ".png", ".webp") and n < en_cok:
            n += 1
            calistir(["ffmpeg", "-y", "-loglevel", "error", "-i", str(g), "-vf", "scale='min(480,iw)':-2",
                      str(klasor / f"kare{n}.jpg")])
    shutil.rmtree(ham, ignore_errors=True)
    return n


MODEL = "claude-sonnet-5-5"
FIYAT = {"giris": 2.0, "cikis": 10.0, "okuma": 0.2, "yazma": 2.5}  # $ / 1M token (Sonnet 5.5; önbellek yazma 1.25x)
API_DURUM: dict = {"hata": ""}  # pencerede gösterilir: anahtar yok / süresi doldu


ANAHTAR_HIZMET = "Moorline"  # Windows Kimlik Bilgisi Yöneticisi: hizmet adı, kullanıcı "anthropic"


def api_anahtari() -> str:
    """Önce Windows Kimlik Bilgisi Yöneticisi (keyring kuruluysa), sonra ortam değişkeni CLAUDE_KREDI_API_KEY
    (geriye uyum; ANTHROPIC_API_KEY değil: o Claude Code'u krediye geçirir). Pencere değişkenden önce açılmış bir
    kabuktan başladıysa kayıt defterinden okunur."""
    if DENEME:
        return ""
    try:
        import keyring
        k = keyring.get_password(ANAHTAR_HIZMET, "anthropic") or ""
    except Exception:  # keyring yok ya da arka uç yok: sessiz geç
        k = ""
    k = k or os.environ.get("CLAUDE_KREDI_API_KEY", "")
    if not k:
        try:
            import winreg
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Environment") as h:
                k = winreg.QueryValueEx(h, "CLAUDE_KREDI_API_KEY")[0]
        except OSError:
            pass
    return k.strip()


ARAMA_FIYAT = 0.01  # $ / web araması
HAIKU = "claude-haiku-5-5"
HAIKU_FIYAT = {"giris": 0.1, "cikis": 0.5, "okuma": 0.01, "yazma": 0.125}  # $ / 1M token (100K altı istem)


def api_istemci():
    saglayici = kisi()["ai_saglayici"]
    if saglayici == "kapali":
        raise RuntimeError("AI kapalı (Ayarlar > AI)")
    if saglayici == "codex":
        return None  # api_cagir doğrudan Codex
    import anthropic
    anahtar = api_anahtari()
    if not anahtar:
        if DENEME:  # denemede Codex'i boşuna çağırma
            raise RuntimeError("API anahtarı yok (deneme)")
        API_DURUM["hata"] = "API anahtarı yok, Codex ile"
        return None  # api_cagir Codex'e geçer
    anahtar_gor(anahtar)
    return anthropic.Anthropic(api_key=anahtar, timeout=300, max_retries=2)


def tavan_asildi() -> bool:
    t = kisi()["aylik_tavan_dolar"]
    return bool(t) and ilham_sayimi()[1] >= float(t)


def api_cagir(istemci, **kw):
    """Hata eşlemesi tek yerde: 401/403 -> pencerede 'anahtar' uyarısı; diğerleri RuntimeError (öğe sırada kalır).
    Aylık tavan aşıldıysa API çağrılmaz: Codex varsa ona düşer, yoksa hata."""
    import anthropic
    if istemci is not None and not KREDI_YOK[0] and tavan_asildi():
        if not shutil.which("codex"):
            raise RuntimeError(f"Aylık API tavanı (${kisi()['aylik_tavan_dolar']}) aşıldı; Ayarlar'dan yükselt")
        API_DURUM["hata"] = "Aylık API tavanı aşıldı, Codex ile"
        istemci = None
    if istemci is None or KREDI_YOK[0]:
        return codex_cagir(**kw)
    try:
        y = istemci.beta.messages.create(**kw)
    except (anthropic.AuthenticationError, anthropic.PermissionDeniedError):
        API_DURUM["hata"] = "API anahtarı geçersiz ya da süresi doldu (CLAUDE_KREDI_API_KEY), Codex ile"
        KREDI_YOK[0] = True
        return codex_cagir(**kw)
    except anthropic.BadRequestError as e:
        if "credit" in str(e).lower():
            API_DURUM["hata"] = "API kredisi bitti, Codex ile"
            KREDI_YOK[0] = True  # ponytail: oturum boyunca Codex; kredi yüklenince Helm'i yeniden aç
            return codex_cagir(**kw)
        raise RuntimeError(f"API isteği reddedildi: {e.message}")
    except (anthropic.RateLimitError, anthropic.APIStatusError, anthropic.APIConnectionError) as e:
        raise RuntimeError(f"API ulaşılamadı: {e}")
    API_DURUM["hata"] = ""
    if y.stop_reason == "refusal":
        raise RuntimeError("API isteği reddetti")
    return y


KREDI_YOK = [False]


GEMINI_MODEL = "gemini-flash-lite-latest"  # ücretsiz katmanda çalışan; tam Flash ve web araması kotası yok


def codex_cagir(**kw):
    """Codex; o düşerse (limit/ağ) GEMINI_API_KEY varsa Gemini Lite (web araması yok, daha zayıf)."""
    try:
        return _codex(**kw)
    except Exception as e:
        if not gemini_anahtari():
            raise
        kayit("Codex düştü, Gemini ile:", str(e)[:120])
        return gemini_cagir(**kw)


def gemini_anahtari() -> str:
    k = os.environ.get("GEMINI_API_KEY", "")
    if not k:
        try:
            import winreg
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Environment") as h:
                k = winreg.QueryValueEx(h, "GEMINI_API_KEY")[0]
        except OSError:
            pass
    return k.strip()


def gemini_cagir(system=None, messages=(), **_):
    """Gemini REST (stdlib); Anthropic yanıtı kılığında döner. Görseller inline_data."""
    import urllib.request
    from types import SimpleNamespace as NS
    parca = []
    for m in messages:
        icerik = m["content"]
        for b in [{"type": "text", "text": icerik}] if isinstance(icerik, str) else icerik:
            if isinstance(b, dict) and b.get("type") == "text":
                parca.append({"text": b["text"]})
            elif isinstance(b, dict) and b.get("type") == "image":
                parca.append({"inline_data": {"mime_type": b["source"]["media_type"], "data": b["source"]["data"]}})
    govde = {"contents": [{"role": "user", "parts": parca}]}
    if system:
        govde["system_instruction"] = {"parts": [{"text": system if isinstance(system, str)
                                                   else "\n".join(b.get("text", "") for b in system)}]}
    istek = urllib.request.Request(
        f"https://generativelanguage.googleapis.com/v1beta/models/{GEMINI_MODEL}:generateContent",
        data=json.dumps(govde).encode(), headers={"Content-Type": "application/json", "x-goog-api-key": gemini_anahtari()})
    try:
        with urllib.request.urlopen(istek, timeout=180) as r:
            d = json.loads(r.read())
    except urllib.error.HTTPError as e:
        raise RuntimeError(f"Gemini {e.code}: {e.read()[:200]!r}")
    metin = "".join(p.get("text", "") for p in d["candidates"][0]["content"]["parts"]).strip()
    if not metin:
        raise RuntimeError("Gemini boş yanıt")
    API_DURUM["hata"] = ""
    sifir = NS(input_tokens=0, output_tokens=0, cache_read_input_tokens=0, cache_creation_input_tokens=0, server_tool_use=None)
    return NS(content=[NS(type="text", text=metin, citations=None)], usage=sifir, model="gemini", stop_reason="end_turn")


def _codex(system=None, messages=(), tools=None, **_):
    """API yedeği: aynı istemi `codex exec` (ChatGPT aboneliği) ile çalıştırır, Anthropic yanıtı kılığında döner.
    Görseller geçici dosyaya yazılıp -i ile verilir; web araması codex config'inde (web_search = "live")."""
    import base64, tempfile
    from types import SimpleNamespace as NS
    with tempfile.TemporaryDirectory() as t:
        parca, resim = [], []
        if system:
            parca.append(system if isinstance(system, str) else "\n".join(b.get("text", "") for b in system))
        for m in messages:
            icerik = m["content"]
            for b in [{"type": "text", "text": icerik}] if isinstance(icerik, str) else icerik:
                if isinstance(b, dict) and b.get("type") == "text":
                    parca.append(b["text"])
                elif isinstance(b, dict) and b.get("type") == "image":
                    f = Path(t) / f"kare{len(resim) + 1}.jpg"
                    f.write_bytes(base64.standard_b64decode(b["source"]["data"]))
                    resim.append(str(f))
        parca.append("Dosya okuma, komut çalıştırma ya da düzenleme yapma; yalnız istenen metni yanıt olarak yaz."
                     + (" Gerekirse web araması yap." if tools else ""))
        cikti = Path(t) / "yanit.txt"
        kmt = [shutil.which("codex") or "codex", "exec", "--skip-git-repo-check", "--ephemeral", "-s", "read-only",
               "-c", "model_reasoning_effort=low", "-C", t, "-o", str(cikti)]
        kmt.append("-")  # istem stdin'den; -i çok değer alır, istemden sonra gelmeli
        for f in resim:
            kmt += ["-i", f]
        r = subprocess.run(kmt, input="\n\n".join(parca), capture_output=True, text=True,
                           encoding="utf-8", errors="replace", timeout=600, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        metin = cikti.read_text(encoding="utf-8").strip() if cikti.exists() else ""
    if r.returncode or not metin:
        raise RuntimeError(f"Codex yedeği başarısız ({r.returncode}): {(r.stderr or r.stdout)[-300:]}")
    sifir = NS(input_tokens=0, output_tokens=0, cache_read_input_tokens=0, cache_creation_input_tokens=0, server_tool_use=None)
    API_DURUM["hata"] = ""  # Codex çalıştı: yedeğe düşmek hata değil, pencerede engel ekranı çıkmasın
    return NS(content=[NS(type="text", text=metin, citations=None)], usage=sifir, model="codex", stop_reason="end_turn")


def maliyet(yanitlar: list, fiyat: dict = FIYAT) -> dict:
    k = {"model": yanitlar[-1].model, "giris": 0, "cikis": 0, "onbellek_okuma": 0, "onbellek_yazma": 0, "arama": 0}
    for y in yanitlar:
        u = y.usage
        k["giris"] += u.input_tokens
        k["cikis"] += u.output_tokens
        k["onbellek_okuma"] += u.cache_read_input_tokens or 0
        k["onbellek_yazma"] += u.cache_creation_input_tokens or 0
        k["arama"] += getattr(getattr(u, "server_tool_use", None), "web_search_requests", 0) or 0
    k["dolar"] = round((k["giris"] * fiyat["giris"] + k["cikis"] * fiyat["cikis"] + k["onbellek_okuma"] * fiyat["okuma"]
                        + k["onbellek_yazma"] * fiyat["yazma"]) / 1e6 + k["arama"] * ARAMA_FIYAT, 4)
    return k


def kaynak_linkleri(yanitlar: list) -> list[str]:
    """Metinde atıf yapılan web kaynakları (yoksa arama sonuçlarının ilkleri), sırayla, tekrarsız, en çok 3."""
    atif, sonuc = [], []
    for y in yanitlar:
        for b in y.content:
            for c in getattr(b, "citations", None) or []:
                if getattr(c, "url", None):
                    atif.append(c.url)
            if b.type == "web_search_tool_result" and isinstance(b.content, list):
                sonuc += [x.url for x in b.content if getattr(x, "url", None)]
    return list(dict.fromkeys(atif or sonuc[:2]))[:3]


def kaynaklari_ekle(not_md: str, linkler: list[str]) -> str:
    """Model 'Kaynaklar' yazmadıysa Doğru mu paragrafının sonuna ekler."""
    if not linkler or "Kaynaklar:" in not_md:
        return not_md
    return re.sub(r"(\*\*Doğru mu:\*\*[^\n]*(?:\n(?!\*\*|\n)[^\n]*)*)", lambda m: m.group(1) + " Kaynaklar: " + ", ".join(linkler),
                  not_md, count=1)


def tum_etiketler() -> list[str]:
    e = set()
    for f in ILHAM.glob("*/kaynak.json"):
        try:
            e.update(json.loads(f.read_text(encoding="utf-8")).get("etiketler") or [])
        except (OSError, ValueError):
            pass
    return sorted(e)


def dogrula_api(istemci, iddia: str, not_md: str) -> tuple[str, list]:
    """'Doğru mu' için web araması ucuz modelde (Haiku): arama sonuçları on binlerce token; Sonnet'te ~2-3 kat pahalı.
    Yeni 'Doğru mu' paragrafını döner (bulamazsa boş)."""
    istem = (f"Bir sosyal medya gönderisinin incelemesi aşağıda. Doğrulanacak iddia/araç: {iddia}\n"
             f"web_search ile doğrula (en çok 2 arama). {dil()} 2-4 cümlelik tek paragraf yaz: doğru mu, abartı/eksik var mı, "
             "emin değilsen \"doğrulanmadı\". Paragrafın sonuna \"Kaynaklar: <url>, <url>\" ekle (en çok 3, yalnız gerçekten "
             "dayandığın sayfalar). Yalnız paragrafı yaz, başlık ya da etiket yazma.\n\nİnceleme:\n" + not_md)
    mesajlar, yanitlar = [{"role": "user", "content": istem}], []
    for _ in range(3):
        y = api_cagir(istemci, model=HAIKU, max_tokens=3000,
                      tools=[{"type": "web_search_20250305", "name": "web_search", "max_uses": 2}], messages=mesajlar)
        yanitlar.append(y)
        if y.stop_reason != "pause_turn":
            break
        mesajlar = mesajlar + [{"role": "assistant", "content": y.content}]
    metin = " ".join("".join(b.text for b in y.content if b.type == "text").split()).strip()
    metin = re.sub(r"^\**Doğru mu:?\**:?\s*", "", metin)
    return kaynaklari_ekle("**Doğru mu:** " + metin, kaynak_linkleri(yanitlar))[len("**Doğru mu:** "):], yanitlar


def dogru_degistir(not_md: str, yeni: str) -> str:
    return re.sub(r"\*\*Doğru mu:\*\*[^\n]*(?:\n(?!\*\*|\n)[^\n]*)*", lambda m: "**Doğru mu:** " + yeni, not_md, count=1)


def oruntuler_metni() -> str:
    m = PROFIL.read_text(encoding="utf-8") if PROFIL.exists() else ""
    return m.split("## Örüntüler", 1)[1].split("\n## ", 1)[0].strip() if "## Örüntüler" in m else ""


def incele_api(klasor: Path, tur: str, dosyalar: str, kare_sayisi: int) -> tuple[str, dict, list[str], str]:
    """İnceleme: Sonnet tek istek (araçsız) -> (not_md, kullanım, etiketler, doğrulanacak iddia).
    Profil burada yazılmaz (çıkış token'ı); doğrulama ayrı adımda arka planda. claude -p'ye geri dönüş yok."""
    import base64
    istemci = api_istemci()
    icerik = []
    for i in range(1, kare_sayisi + 1):
        f = klasor / f"kare{i}.jpg"
        if f.exists():
            icerik.append({"type": "image", "source": {"type": "base64", "media_type": "image/jpeg",
                                                        "data": base64.standard_b64encode(f.read_bytes()).decode()}})
    oku = lambda f: f.read_text(encoding="utf-8") if f.exists() else ""
    d = klasor.name
    icerik.append({"type": "text", "text": (
        f"Tür: {tur}\nTarih: {d[:4]}-{d[4:6]}-{d[6:8]}\nKlasör adı: {d}\n{dosyalar}\n\n"
        f"bilgi.json:\n{oku(klasor / 'bilgi.json') or '{}'}\n\n"
        + (f"Döküm:\n{oku(klasor / 'dokum.txt')}\n\n" if (klasor / "dokum.txt").exists() else "")
        + (f"Sayfa metni:\n{oku(klasor / 'sayfa.txt')}\n\n" if (klasor / "sayfa.txt").exists() else "")
        + f"{kim()} — ilgi örüntüleri:\n{oruntuler_metni() or '(henüz yok)'}\n\n"
        + f"Var olan konu etiketleri (uyanı kullan, gerekirse yenisini aç): {', '.join(tum_etiketler()) or '(yok)'}")})
    y = api_cagir(istemci,
                  model=MODEL, max_tokens=8000,
                  output_config={"effort": "low"},  # düşünme de çıkış token'ı: kısa not için low yeter
                  betas=["server-side-fallback-2026-07-01"], fallbacks="default",  # ret gelirse sunucu başka modelle dener
                  system=[{"type": "text", "text": inceleme_istemi(), "cache_control": {"type": "ephemeral"}}],
                  messages=[{"role": "user", "content": icerik}])
    metin = "".join(b.text for b in y.content if b.type == "text")
    nt = re.search(r"<not_md>\s*(.*?)\s*</not_md>", metin, re.S)
    if not nt:
        raise RuntimeError(f"API yanıtı beklenen biçimde değil ({y.stop_reason}): {metin[:300]}")
    et = re.search(r"<etiketler>\s*(.*?)\s*</etiketler>", metin, re.S)
    etiketler = [x.strip() for x in (et.group(1) if et else "").split(",") if x.strip()][:3]
    dg = re.search(r"<dogrula>\s*(.*?)\s*</dogrula>", metin, re.S)
    iddia = (dg.group(1).strip() if dg else "")
    if iddia.lower().strip(".") in ("yok", "-", "none", ""):
        iddia = ""
    return nt.group(1) + "\n", maliyet([y]), etiketler, iddia[:300]


DOGRULA = __import__("concurrent.futures").futures.ThreadPoolExecutor(2)  # arka plan doğrulamaları
DOGRULA_SAY = [0]


def dogrula_isi(klasor: Path, iddia: str):
    """Not yazıldıktan sonra: Haiku web aramasıyla 'Doğru mu' bölümünü günceller, kaynak.json'daki işareti kaldırır."""
    try:
        yeni, ys = dogrula_api(api_istemci(), iddia, (klasor / "not.md").read_text(encoding="utf-8"))
        n = klasor / "not.md"
        if yeni and n.exists():
            n.write_text(dogru_degistir(n.read_text(encoding="utf-8"), yeni), encoding="utf-8")
        kd = maliyet(ys, HAIKU_FIYAT)
        f = klasor / "kullanim.json"
        if f.exists():
            k = json.loads(f.read_text(encoding="utf-8"))
            k.update(dogrulama_dolar=kd["dolar"], arama=kd["arama"], dogrulama_giris=kd["giris"],
                     dolar=round(k["dolar"] + kd["dolar"], 4))
            f.write_text(json.dumps(k, indent=1), encoding="utf-8")
            toplam_guncelle(klasor, ana=k["dolar"])
        kayit(f"doğrulandı: {klasor.name}, arama {kd['arama']}, ${kd['dolar']}")
    except Exception as e:  # doğrulama düşerse ilk değerlendirme kalır
        kayit("doğrulama:", klasor.name, str(e)[:200])
    finally:
        kaynak_guncelle(klasor, dogrulaniyor=None)
        with KILIT:
            DOGRULA_SAY[0] -= 1
        toplu_kontrol()
        kapat_kontrol()


def toplam_guncelle(d: Path, ana: float | None = None, soru: float = 0.0):
    """maliyet = {ana (inceleme+doğrulama), soru, toplam}; okuma-artırma-yazma tek kilitte, toplam bileşenlerden."""
    with KILIT:
        f = d / "kaynak.json"
        k = json.loads(f.read_text(encoding="utf-8")) if f.exists() else {}
        m = k.get("maliyet") or {}
        if "ana" not in m:  # eski kayıt: toplam = inceleme
            m["ana"] = float(m.get("toplam") or 0) - float(m.get("soru") or 0)
        if ana is not None:
            m["ana"] = ana
        m["soru"] = round(float(m.get("soru") or 0) + soru, 4)
        m["toplam"] = round(m["ana"] + m["soru"], 4)
        k["maliyet"] = m
        f.write_text(json.dumps(k, ensure_ascii=False, indent=1), encoding="utf-8")
        MALIYET_ONB.pop(d.name, None)


def kaynak_guncelle(klasor: Path, **alan):
    f = klasor / "kaynak.json"
    with KILIT:
        k = json.loads(f.read_text(encoding="utf-8")) if f.exists() else {}
        for a, v in alan.items():
            k.pop(a, None) if v is None else k.__setitem__(a, v)
        f.write_text(json.dumps(k, ensure_ascii=False, indent=1), encoding="utf-8")


def tasarruf_acik() -> bool:
    # otomatik açılmaz; yalnız elle, ayar.json'da kalıcı
    return bool(ayar_oku().get("tasarruf"))


def kotali_ag() -> str:
    """Kotalı (metered) ağ ya da iPhone kişisel erişim noktası ise nedenini, değilse boş döner."""
    if any(i.startswith("172.20.10.") for i in yerel_ipler()):
        return "iPhone erişim noktası"
    r = calistir(["powershell", "-NoProfile", "-NonInteractive", "-Command",
                  "[Windows.Networking.Connectivity.NetworkInformation,Windows.Networking.Connectivity,"
                  "ContentType=WindowsRuntime]::GetInternetConnectionProfile().GetConnectionCost().NetworkCostType"],
                 timeout=20)
    tip = r.stdout.strip()
    return "kotalı ağ" if tip and tip != "Unrestricted" else ""


def ag_izle():
    """60 sn'de bir ağı yoklar; algı değişince elle seçim sıfırlanır (yeni ağ, yeni karar)."""
    while True:
        try:
            neden = kotali_ag()
            if bool(neden) != TASARRUF["oto"]:
                TASARRUF.update(oto=bool(neden), neden=neden, elle=None)
                kayit("tasarruf:", neden or "kapalı (sınırsız ağ)")
        except Exception as e:
            kayit("ağ yoklama:", e)
        time.sleep(60)


def profilden_cikar(iid: str):
    """profil.md 'Gönderilenler' listesinden o incelemenin satırını siler (tam inceleme yerine yenisini yazacak)."""
    if PROFIL.exists():
        satirlar = PROFIL.read_text(encoding="utf-8").splitlines(keepends=True)
        PROFIL.write_text("".join(x for x in satirlar if not (x.startswith("- ") and x.rstrip().endswith(iid))),
                          encoding="utf-8")


class Iptal(Exception):
    pass


def adim(d: dict, ad: str, bilgi: str = "", bitti: bool = False):
    if d.get("iptal"):  # ponytail: yalnız adım aralarında; süren yt-dlp/API çağrısı bitince durur
        raise Iptal()
    d.setdefault("adimlar", {})[ad] = {"bilgi": bilgi, "bitti": bitti}
    d["adim"] = ad
    if not bitti and d.get("id") and ad in ADIM_DURUM:
        parti_durum(d["id"], ADIM_DURUM[ad])


class KaliciHata(Exception):
    """Yeniden denemenin anlamı yok (erişilemez / giriş istiyor / desteklenmiyor): gelen/'den çıkar, hata kartı olur."""

    def __init__(self, sebep: str, ayrinti: str = ""):
        super().__init__(f"{sebep}: {ayrinti}")
        self.sebep = sebep


def hata_sinifi(stderr: str) -> tuple[str, str]:
    """yt-dlp çıktısından (sınıf, ERROR satırı): 'gecici' | 'erisilemez' | 'giris' | 'sayfa' (video yok/desteklenmiyor)."""
    satir = next((x for x in reversed(stderr.splitlines()) if x.startswith("ERROR")), stderr.strip()[-300:])
    k = satir.lower()
    if any(w in k for w in ("timed out", "unable to download webpage", "getaddrinfo", "connection", "temporarily",
                            "http error 5", "network")):
        return "gecici", satir
    if any(w in k for w in ("not available", "unavailable", "private", "removed", "does not exist", "http error 404",
                            "deleted", "has been terminated")):
        return "erisilemez", satir
    if any(w in k for w in ("login", "logged-in", "sign in", "cookies", "authentication", "age-restricted", "confirm your age")):
        return "giris", satir
    return "sayfa", satir


SON_KLASOR = [0.0]


def yeni_klasor() -> Path:
    """Paralel işçiler aynı saniyede klasör açmasın: ilham/<tarih-saat> benzersiz."""
    with KILIT:
        t = max(time.time(), SON_KLASOR[0] + 1)
        while (ILHAM / time.strftime("%Y%m%d-%H%M%S", time.localtime(t))).exists():
            t += 1
        SON_KLASOR[0] = t
        k = ILHAM / time.strftime("%Y%m%d-%H%M%S", time.localtime(t))
        k.mkdir(parents=True)
        return k


def sayfa_indir(url: str, klasor: Path) -> tuple[dict, int, str]:
    """Video olmayan link (makale, repo, ürün sayfası): okunabilir metin -> sayfa.txt, og:image -> kare1.jpg.
    (bilgi, kare sayısı, tür adı) döner; anlamlı içerik yoksa boş bilgi."""
    import html.parser, urllib.request
    istek = lambda u: urllib.request.urlopen(urllib.request.Request(u, headers={
        "User-Agent": "Mozilla/5.0 (compatible; Goz/1.0)", "Accept-Language": "tr,en;q=0.8"}), timeout=20)

    class Ayikla(html.parser.HTMLParser):
        ATLA = {"script", "style", "noscript", "svg", "nav", "footer", "header", "form", "button", "aside"}

        def __init__(self):
            super().__init__()
            self.meta, self.parca, self.baslik, self.derin, self.ana, self.icinde = {}, [], "", 0, [], ""

        def handle_starttag(self, tag, attrs):
            a = dict(attrs)
            if tag == "meta" and (a.get("property") or a.get("name")) and a.get("content"):
                self.meta[(a.get("property") or a.get("name")).lower()] = a["content"]
            if tag in self.ATLA:
                self.derin += 1
            if tag in ("article", "main"):
                self.ana.append(len(self.parca))
            self.icinde = tag

        def handle_endtag(self, tag):
            if tag in self.ATLA and self.derin:
                self.derin -= 1

        def handle_data(self, veri):
            v = " ".join(veri.split())
            if not v or self.derin:
                return
            if self.icinde == "title" and not self.baslik:
                self.baslik = v
            elif self.icinde in ("p", "h1", "h2", "h3", "li", "td", "pre", "code", "blockquote") and len(v) > 2:
                self.parca.append(v)

    with istek(url) as y:
        if "html" not in (y.headers.get("Content-Type") or "html"):
            return {}, 0, ""
        a = Ayikla()
        a.feed(y.read(3_000_000).decode(y.headers.get_content_charset() or "utf-8", errors="replace"))
    parca = a.parca[a.ana[0]:] if a.ana else a.parca
    metin = "\n".join(parca)[:9000]
    m = a.meta
    bilgi = {"title": m.get("og:title") or a.baslik, "description": m.get("og:description") or m.get("description"),
             "site": m.get("og:site_name") or (urllib.parse.urlsplit(url).hostname or "").removeprefix("www.")}
    kare = 0
    if m.get("og:image"):
        try:
            with istek(urllib.parse.urljoin(url, m["og:image"])) as y:
                (klasor / "kapak.img").write_bytes(y.read(6_000_000))
            calistir(["ffmpeg", "-y", "-loglevel", "error", "-i", str(klasor / "kapak.img"), "-vf",
                      "scale='min(480,iw)':-2", str(klasor / "kare1.jpg")])
            kare = int((klasor / "kare1.jpg").exists())
        except OSError:
            pass
        (klasor / "kapak.img").unlink(missing_ok=True)
    if len(metin) < 200 and not bilgi["description"]:
        return {}, kare, ""
    (klasor / "sayfa.txt").write_text(metin, encoding="utf-8")
    yol = [x for x in urllib.parse.urlsplit(url).path.split("/") if x]
    host = urllib.parse.urlsplit(url).hostname or ""
    tur = "Repo" if host.endswith(("github.com", "gitlab.com", "codeberg.org")) and len(yol) == 2 else "Makale"
    return bilgi, kare, tur


def isle(meta: dict, dizin: Path, d: dict | None = None) -> Path | None:
    """Öğeyi inceler; not.md'nin yazıldığı ilham klasörünü döner (daha önce incelendiyse None).
    Geçici hata RuntimeError (öğe gelen/'de kalır); kalıcı hata KaliciHata. Yarım klasör bırakılmaz."""
    d = d if d is not None else {}
    yerine = meta.get("yerine")  # "Tam incele": hafif incelemenin yerine geçer
    if meta["tur"] == "link" and not yerine:
        url = linki_coz((dizin / "veri").read_text(encoding="utf-8", errors="replace"))
        eski = url and onceden_incelendi(url)
        if eski:
            d["tekrar"] = eski
            return None
    klasor = yeni_klasor()
    try:
        return (_deneme_isle if DENEME else _isle)(meta, dizin, d, klasor, yerine)
    except BaseException:
        if not (klasor / "not.md").exists():
            shutil.rmtree(klasor, ignore_errors=True)
        raise


def istek_satiri(istek: str) -> str:
    return (f"\n- KULLANICININ NOTU (gönderirken yazdı): \"{istek}\". İncelemeyi buna göre yap: bu noktayı gönderide ara ve "
            "\"Ne anlatıyor\"da ona ayrıca yer ver; \"İşimize yarar mı\" bu notu doğrudan ele alsın (ne yapacağız, nasıl). "
            "Gönderide bu konu yoksa bunu açıkça söyle.") if istek else ""


def istek_basi(istek: str) -> str:
    return f"**Senin notun:** {istek}\n\n" if istek else ""


def _deneme_isle(meta: dict, dizin: Path, d: dict, klasor: Path, yerine: str | None) -> Path:
    """Deneme kipi: ağ/model yok. Link 'hata' içeriyorsa kalıcı hata; kareler ilham/'deki başka bir incelemeden kopyalanır."""
    veri = (dizin / "veri").read_text(encoding="utf-8", errors="replace") if meta["tur"] == "link" else ""
    url = linki_coz(veri) or ""
    if "hata" in url:
        raise KaliciHata("erişilemez")
    for ad, bilgi in (("indir", "4 MB"), ("dokum", "6 kare"), ("incele", "not.md")):
        adim(d, ad)
        time.sleep(DENEME_SN)
        adim(d, ad, bilgi, True)
    kaynaklar = sorted(x.parent for x in ILHAM.glob("*/kare1.jpg") if x.parent != klasor)
    if kaynaklar:
        k = kaynaklar[sum(map(ord, url or meta["id"])) % len(kaynaklar)]
        for i, f in enumerate(sorted(k.glob("kare*.jpg"))[:6], 1):
            shutil.copy(f, klasor / f"kare{i}.jpg")
    yol = urllib.parse.urlparse(url)
    kaynak = {"tur": meta["tur"], "oge": meta.get("oge") or meta["id"], "goruldu": False, "kaynak": meta.get("kaynak") or "telefon",
              "parti": meta.get("parti"), "url": url or None, "etiketler": ["deneme"], "maliyet": {"toplam": 0.0}}
    if meta.get("istek"):
        kaynak["istek"] = meta["istek"]
    (klasor / "kaynak.json").write_text(json.dumps(kaynak, ensure_ascii=False, indent=1), encoding="utf-8")
    (klasor / "not.md").write_text(istek_basi(meta.get("istek", "")) +
        f"**Başlık:** Deneme {yol.netloc}{yol.path}\n\n**Ne anlatıyor:** [0:05] Sahte inceleme: deneme kipinde üretildi.\n\n"
        "**İşimize yarar mı:** Kısmen, Shorts fabrikası için deneme.\n", encoding="utf-8")
    return klasor


def _isle(meta: dict, dizin: Path, d: dict, klasor: Path, yerine: str | None) -> Path:
    hafif = meta["tur"] == "link" and not yerine and tasarruf_acik()
    tur, kaynak, bilgi = meta["tur"], {"tur": meta["tur"], "oge": meta.get("oge") or meta["id"], "goruldu": False,
                                       "kaynak": meta.get("kaynak") or "telefon", "parti": meta.get("parti")}, {}
    istek = meta.get("istek") or (istek_coz((dizin / "veri").read_text(encoding="utf-8", errors="replace"))
                                  if tur == "link" else "")
    if istek:
        kaynak["istek"] = istek
    if hafif:
        kaynak["hafif"] = True
    video, kare_sayisi, sure, dokum, sayfa = None, 0, 0, "(ses yok)", ""
    adim(d, "indir")

    if tur == "link":
        url = linki_coz((dizin / "veri").read_text(encoding="utf-8", errors="replace"))
        if not url:
            raise RuntimeError("link bulunamadı")
        kaynak["url"] = url
        d["ad"] = url
        host = (urllib.parse.urlsplit(url).hostname or "").removeprefix("www.")
        if host in ("github.com", "gitlab.com", "codeberg.org"):  # repo: video aramaya gerek yok
            sayfa = "dogrudan"
        elif "/p/" in url:  # Instagram /p/ gönderileri görsel galeri: doğrudan gallery-dl
            pass
        elif hafif and (calistir(["yt-dlp", "-f", KUCUK_BICIM, "--match-filter", f"duration<={KUCUK_SN}",
                                  "--merge-output-format", "mp4", "--write-info-json",
                                  "-o", str(klasor / "video.%(ext)s"), url]) and (klasor / "video.mp4").exists()):
            # tasarrufta kısa video küçük indirilir (30 sn reels ~1-2 MB): kareler + döküm yine tam
            video, hafif = klasor / "video.mp4", False
            kaynak.pop("hafif", None)
            kaynak["kucuk"] = True
        elif hafif:  # uzun video: yalnız bilgi + kapak (birkaç yüz KB)
            for f in klasor.glob("video.*"):
                f.unlink()
            calistir(["yt-dlp", "--skip-download", "--write-info-json", "--write-thumbnail", "--convert-thumbnails",
                      "jpg", "-o", str(klasor / "video.%(ext)s"), url])
            kapak = next((k for k in klasor.glob("video.*") if k.suffix.lower() in (".jpg", ".webp", ".png")), None)
            if kapak:
                calistir(["ffmpeg", "-y", "-loglevel", "error", "-i", str(kapak), "-vf", "scale='min(480,iw)':-2",
                          str(klasor / "kare1.jpg")])
                kapak.unlink()
            kare_sayisi = int((klasor / "kare1.jpg").exists())
            if not (klasor / "video.info.json").exists():
                sayfa = "sayfa"  # bilgi yoksa sayfa moduna düş
        else:
            # altyazı istenmiyor: YouTube çeviri altyazısında 429 verip indirmeyi düşürüyor; döküm whisper'dan
            r = calistir(["yt-dlp", "-f", BICIM, "--merge-output-format", "mp4",
                          "--write-info-json", "-o", str(klasor / "video.%(ext)s"), url])
            video = klasor / "video.mp4"
            if not video.exists():
                video = None
                sinif, satir = hata_sinifi(r.stderr)
                if sinif == "gecici":
                    raise RuntimeError("indirilemedi (ağ): " + satir)
                if sinif == "erisilemez":
                    raise KaliciHata("erişilemez", satir)
                sayfa = sinif  # "giris" ya da "sayfa": önce galeri, sonra sayfa modu
        if sayfa != "dogrudan" and video is None and not (hafif and "/p/" not in url and not sayfa):
            kare_sayisi = galeri_indir(url, klasor, 10 if "/p/" in url else 1 if hafif else 6)  # karusel: rehber sayfaları önemli
            if kare_sayisi:
                sayfa = ""
        if sayfa or (video is None and not kare_sayisi and not hafif):
            try:
                bilgi, kare_sayisi, sayfa_tur = sayfa_indir(url, klasor)
            except OSError as e:
                raise RuntimeError(f"sayfa alınamadı (ağ): {e}")
            if not bilgi:
                raise KaliciHata("giriş istiyor" if sayfa == "giris" else "desteklenmiyor", url)
            kaynak["sayfa"] = sayfa_tur
            if sayfa == "giris":
                kaynak["not"] = "video giriş istiyor; sayfa bilgisiyle incelendi"
        if (klasor / "video.info.json").exists():
            b = json.loads((klasor / "video.info.json").read_text(encoding="utf-8"))
            bilgi = {k: b.get(k) for k in ("title", "uploader", "channel", "duration", "view_count", "like_count",
                                           "description")}
            (klasor / "video.info.json").unlink()
    elif tur == "foto":
        shutil.copy(dizin / "veri", klasor / "kare1.jpg")
        kare_sayisi = 1
    elif tur == "video":
        video = klasor / ("video" + (Path(meta.get("ad") or "").suffix or ".mp4"))
        shutil.copy(dizin / "veri", video)
    else:
        raise RuntimeError(f"bilinmeyen tür: {tur}")
    boyut = sum(f.stat().st_size for f in klasor.iterdir() if f.is_file())
    adim(d, "indir", f"{boyut / 1e6:.0f} MB" if boyut > 1e6 else f"{boyut // 1000} KB", True)

    adim(d, "dokum")
    uzun = False
    if video:
        sure = video_suresi(video)
        uzun = sure > UZUN_SN
        kare_sayisi = 10 if uzun else 6
        video_kareleri(video, klasor, sure, kare_sayisi)
        dokum = dokum_cikar(video, uzun)
        kaynak["uzun"] = uzun
    if tur != "foto" and not hafif and not kaynak.get("sayfa"):
        (klasor / "dokum.txt").write_text(dokum, encoding="utf-8")
    adim(d, "dokum", "atlandı" if hafif or kaynak.get("sayfa") else f"{kare_sayisi} kare", True)
    (klasor / "kaynak.json").write_text(json.dumps(kaynak, ensure_ascii=False, indent=1), encoding="utf-8")
    (klasor / "bilgi.json").write_text(json.dumps(bilgi, ensure_ascii=False, indent=1), encoding="utf-8")

    adim(d, "incele")
    kareler = f"kare1.jpg ... kare{kare_sayisi}.jpg" if kare_sayisi > 1 else "kare1.jpg"
    dosyalar = f"- {kareler}: gönderiden alınmış görseller" + (f" (video {round(sure)} sn, eşit aralıklı kareler)" if video else "")
    if hafif:
        dosyalar = ("- HAFİF İNCELEME: veri tasarrufu için video indirilmedi; yalnız başlık/açıklama ve kapak var. "
                    "Videoyu görmüş gibi yazma; bilmediğin yerde \"videoya bakılmadı\" de.")
        if kare_sayisi:
            dosyalar += "\n- kare1.jpg: kapak görseli"
    elif kaynak.get("sayfa"):
        dosyalar = (f"- SAYFA MODU ({kaynak['sayfa']}): video yok; \"Sayfa metni\" sayfanın okunabilir metni"
                    + (", kare1.jpg sayfanın kapak görseli" if kare_sayisi else "") + ". Biçim bölümünü atla."
                    + (" Video giriş istediği için alınamadı; videoyu görmüş gibi yazma." if kaynak.get("not") else ""))
    elif tur != "foto":
        dosyalar += "\n- dokum.txt: konuşma dökümü (\"(ses yok)\" ise gönderide ses yok)"
    if uzun:
        dosyalar += (f"\n- UZUN VİDEO ({round(sure)} sn): döküm \"[m:ss] metin\" bölümlerinde. \"Ne anlatıyor\" bölümünü "
                     "zaman damgalı ana noktalar olarak yaz: en çok 6 nokta, her biri \"[m:ss] nokta\", aralarında \" · \".")
    for v in klasor.glob("video.*"):
        v.unlink()  # kareler + döküm yeter; video yer kaplamasın
    dosyalar += istek_satiri(istek)
    not_md, kullanim, etiketler, iddia = incele_api(klasor, tur, dosyalar, kare_sayisi)
    not_md = istek_basi(istek) + not_md
    kaynak["etiketler"] = etiketler
    kaynak["maliyet"] = {"toplam": kullanim["dolar"]}
    if iddia:
        kaynak["dogrulaniyor"] = True
    (klasor / "kaynak.json").write_text(json.dumps(kaynak, ensure_ascii=False, indent=1), encoding="utf-8")
    (klasor / "not.md").write_text(("_Hafif inceleme (video indirilmedi)._\n\n" if hafif else "") + not_md, encoding="utf-8")
    (klasor / "kullanim.json").write_text(json.dumps(kullanim, indent=1), encoding="utf-8")
    kayit(f"api: giriş {kullanim['giris']}, çıkış {kullanim['cikis']}, ${kullanim['dolar']}" + (" · doğrulanıyor" if iddia else ""))
    b = notu_coz(not_md)
    with PROFIL_KILIT:
        if yerine:
            profilden_cikar(yerine)
        gonderilen_ekle(klasor.name, kanal_adi(kaynak, bilgi), b.get("baslik") or b.get("konu", "")[:80])
    if yerine and (ILHAM / yerine).is_dir() and ILHAM / yerine != klasor:
        shutil.rmtree(ILHAM / yerine, ignore_errors=True)
    if iddia:
        with KILIT:
            DOGRULA_SAY[0] += 1
        DOGRULA.submit(dogrula_isi, klasor, iddia)
    adim(d, "incele", "not.md", True)
    return klasor


def gonderilen_ekle(iid: str, kanal: str, ne: str):
    """profil.md '## Gönderilenler' sonuna tek satır (modelden profil yazdırmak yerine)."""
    satir = f"- {iid[:4]}-{iid[4:6]}-{iid[6:8]} · {kanal}: {' '.join(ne.split())} · {iid}"
    m = PROFIL.read_text(encoding="utf-8") if PROFIL.exists() else profil_basligi()
    if "## Gönderilenler" not in m:
        m = m.rstrip() + "\n\n## Gönderilenler\n"
    bas, son = m.split("## Gönderilenler", 1)
    govde, kalan = (son.split("\n## ", 1) + [""])[:2]
    govde = govde.rstrip() + "\n" + satir + "\n"
    PROFIL.write_text(bas + "## Gönderilenler" + govde + ("\n## " + kalan if kalan else ""), encoding="utf-8")


def oruntu_guncelle() -> dict:
    """Sıra boşalınca bir kez: '## Örüntüler' bölümünü tüm incelemelere göre yeniden düzenler (tek ucuz çağrı)."""
    liste = [i for i in incelemeler() if i["geri"] != "yanlis" and not i["gizli"]][:60]  # "yanlış anlamış" profile girmez
    if not liste:
        return {}
    GERI = {"ilham": f" | {kim()}: İLHAM VERDİ (ağırlık x3)", "yarar": f" | {kim()}: İŞE YARAR (ağırlık x3)"}
    satirlar = "\n".join(f"- {i['baslik']} | etiket: {', '.join(i['etiketler'])}{GERI.get(i['geri'], '')} | "
                         f"{(i['bolum'].get('konu') or i['bolum'].get('ne') or '')[:160]}" for i in liste)
    istem = (f"{kim()} adlı kullanıcının Göz ilham hattına gönderdiği gönderiler aşağıda (yeniden eskiye). Zevk profilinin \"Örüntüler\" "
             f"listesini {dil()} yeniden yaz (madde adları dahil): kullanıcının ilgi alanları (hangi konular, hangi araçlar, hangi sorunlar); biçim ikinci planda. "
             "Her madde \"- \" ile başlar, kısa adla (en çok 5 kelime), sonra \" — \" ve açıklama, sonunda \"(N gönderi)\". "
             "En çok 8 madde, tek gönderiden kesin hüküm çıkarma (\"olası\" de). Yalnız madde listesini yaz, başka metin yok.\n\n"
             f"Mevcut örüntüler:\n{oruntuler_metni() or '(yok)'}\n\nGönderiler:\n{satirlar}")
    y = api_cagir(api_istemci(), model=MODEL, max_tokens=3000, output_config={"effort": "low"},
                  messages=[{"role": "user", "content": istem}])
    yeni = "\n".join(x for x in "".join(b.text for b in y.content if b.type == "text").splitlines() if x.startswith("- "))
    if not yeni:
        return {}
    with PROFIL_KILIT:
        m = PROFIL.read_text(encoding="utf-8") if PROFIL.exists() else profil_basligi()
        bas, son = m.split("## Örüntüler", 1) if "## Örüntüler" in m else (m.rstrip() + "\n\n", "\n")
        kalan = son.split("\n## ", 1)[1] if "\n## " in son else "Gönderilenler\n"
        PROFIL.write_text(bas + "## Örüntüler\n" + yeni + "\n\n## " + kalan, encoding="utf-8")
    k = maliyet([y])
    kayit(f"örüntüler: {len(liste)} gönderi, ${k['dolar']}")
    return k


def kaydet(mesaj: str):
    """İsteğe bağlı git eşitleme: yalnız ayarda git_esitle açık ve VERI bir git deposuysa (varsayılan kapalı)."""
    if DENEME or os.environ.get("GOZ_KAYIT_YOK") or not kisi()["git_esitle"] or not (VERI / ".git").exists():
        return
    calistir(["git", "add", "ilham", "profil.md", "isler.md", "ozet"], cwd=VERI)
    calistir(["git", "commit", "-m", mesaj], cwd=VERI)
    if calistir(["git", "push"], cwd=VERI).returncode:  # push hatası sessiz geçilir
        calistir(["git", "pull", "--rebase"], cwd=VERI)
        calistir(["git", "push"], cwd=VERI)


def islendi(meta: dict, dizin: Path):
    with KILIT, ISLENEN.open("a", encoding="utf-8") as f:
        f.write(meta["id"] + "\n")
    shutil.rmtree(dizin, ignore_errors=True)


HATA_EYLEM = {"erişilemez": "Erişilemez: gönderi silinmiş ya da gizli",
              "giriş istiyor": "Giriş istiyor: ekran görüntüsünü fotoğraf olarak gönder",
              "desteklenmiyor": "Desteklenmiyor: ekran görüntüsünü fotoğraf olarak gönder"}


def hatalar() -> list[dict]:
    try:
        l = json.loads(HATALAR.read_text(encoding="utf-8")) if HATALAR.exists() else []
    except ValueError:
        return []
    for h in l:
        h["eylem"] = HATA_EYLEM.get(h.get("sebep"), h.get("sebep", ""))
    return l


def hata_tekrar(iid: str) -> bool:
    h = next((x for x in hatalar() if x["id"] == iid), None)
    if not h or not h.get("url"):
        return False
    hata_sil(iid)
    return link_ekle(h["url"], oge=h.get("oge"))


def hata_kaydet(meta: dict, dizin: Path, sebep: str):
    url = linki_coz((dizin / "veri").read_text(encoding="utf-8", errors="replace")) if meta["tur"] == "link" else ""
    with KILIT:
        l = [h for h in hatalar() if h["id"] != meta["id"]]
        l.insert(0, {"id": meta["id"], "oge": meta.get("oge") or meta["id"], "url": url or "", "sebep": sebep,
                     "tarih": time.strftime("%Y-%m-%dT%H:%M:%S")})
        HATALAR.write_text(json.dumps(l[:50], ensure_ascii=False, indent=1), encoding="utf-8")


def hata_sil(iid: str) -> bool:
    with KILIT:
        l = hatalar()
        HATALAR.write_text(json.dumps([h for h in l if h["id"] != iid], ensure_ascii=False, indent=1), encoding="utf-8")
    return True


# ---------- Parti kaydı (partiler.json), sıra ve canlı durum ----------

AKTIF_DURUM = ("geldi", "indiriliyor", "dinleniyor", "inceleniyor")


def atomik_yaz(yol: Path, metin: str):
    """Aynı dizinde geçici dosyaya yaz, os.replace ile değiştir (yazma ortasında kesilirse eski dosya sağlam kalır)."""
    gecici = yol.with_name(yol.name + ".tmp")
    gecici.write_text(metin, encoding="utf-8")
    os.replace(gecici, yol)


def parti_gecerli(p) -> bool:
    try:
        return (isinstance(p["id"], str) and isinstance(p["son"], (int, float)) and isinstance(p["basla"], (int, float))
                and isinstance(p["ogeler"], list)
                and all(isinstance(x, dict) and isinstance(x["oid"], str) and isinstance(x["durum"], str)
                        and isinstance(x["kaynak"], str) for x in p["ogeler"]))
    except (KeyError, TypeError):
        return False


def partiler_oku() -> list[dict]:
    """Doğrulanmış parti listesi. Bozuk dosya partiler.bozuk.json'a taşınır, bozuk kayıtlar oraya ayrılıp liste temizlenir."""
    with PARTI_KILIT:
        try:
            l = json.loads(PARTILER.read_text(encoding="utf-8")) if PARTILER.exists() else []
            if not isinstance(l, list):
                raise ValueError("liste değil")
        except OSError:
            return []
        except ValueError:
            try:
                os.replace(PARTILER, PARTILER.with_name("partiler.bozuk.json"))
            except OSError:
                pass
            kayit("parti: partiler.json bozuktu, partiler.bozuk.json'a taşındı")
            return []
        iyi = [p for p in l if parti_gecerli(p)]
        if len(iyi) != len(l):
            try:
                bozuk = [p for p in l if not parti_gecerli(p)]
                atomik_yaz(PARTILER.with_name("partiler.bozuk.json"), json.dumps(bozuk, ensure_ascii=False, indent=1))
                atomik_yaz(PARTILER, json.dumps(iyi, ensure_ascii=False, indent=1))
                kayit(f"parti: {len(bozuk)} bozuk kayıt karantinaya alındı")
            except OSError:
                pass
        return iyi


def son_parti(l: list[dict]) -> dict | None:
    """En son öğe gelen parti (eşitlikte listede sonraki)."""
    return max(enumerate(l), key=lambda t: (t[1]["son"], t[0]))[1] if l else None


def inceleme_maliyeti(d: Path, k: dict | None = None) -> float:
    """İncelemenin kaynak.json maliyet.toplam'ı (eski kayıtlarda kullanim.json dolar)."""
    try:
        k = k if k is not None else json.loads((d / "kaynak.json").read_text(encoding="utf-8"))
        if "maliyet" in k:
            return float(k["maliyet"].get("toplam") or 0)
        u = d / "kullanim.json"
        return float(json.loads(u.read_text(encoding="utf-8")).get("dolar") or 0) if u.exists() else 0.0
    except (OSError, ValueError, AttributeError, TypeError):
        return 0.0


MALIYET_ONB: dict[str, float] = {}  # inceleme klasörü -> maliyet; toplam_guncelle() geçersiz kılar


def maliyet_onb(ad: str) -> float:
    if ad not in MALIYET_ONB:
        d = ILHAM / ad
        v = inceleme_maliyeti(d)
        if not (d / "kaynak.json").exists():
            return v  # henüz yok: önbelleğe alma
        MALIYET_ONB[ad] = v
    return MALIYET_ONB[ad]


def parti_hesapla(p: dict, simdi: float, maliyet_da: bool = False):
    """say / toplam / kaynak / bitti / kalan_sn (isteğe bağlı maliyet) alanlarını öğelerden yeniden kurar."""
    o = p["ogeler"]
    n = lambda *d: sum(x["durum"] in d for x in o)
    p["say"] = {"geldi": n("geldi", "bekliyor"), "isleniyor": n("indiriliyor", "dinleniyor", "inceleniyor"),
                "hazir": n("hazir"), "tekrar": n("tekrar"), "hata": n("hata"), "iptal": n("iptal")}
    p["toplam"] = max(p.get("x_toplam", 0), len(o))
    ks = {x["kaynak"] for x in o}
    p["kaynak"] = (next(iter(ks)) if len(ks) == 1 else "karisik") if ks else p.get("kaynak", "pc")
    aktif = n(*AKTIF_DURUM)
    # telefon X-Toplam kadar öğe göndermediyse (bağlantı koptu) 60 sn sonra yine biter
    p["bitti"] = aktif == 0 and (len(o) >= p.get("x_toplam", 0) or simdi - p["son"] > 60)
    kalan = aktif + max(0, p.get("x_toplam", 0) - len(o))
    ort = sum(SURELER[-20:]) / len(SURELER[-20:]) if SURELER else 90
    p["kalan_sn"] = None if p["bitti"] or not kalan else int(kalan * ort / max(1, min(ISCI, kalan)))
    if maliyet_da:
        p["maliyet"] = round(sum(maliyet_onb(x["inceleme"]) for x in o
                                 if x["durum"] == "hazir" and x.get("inceleme")), 4)


def parti_islem(f) -> list[dict]:
    """Parti kaydını kilit altında okur, f(liste, simdi) ile değiştirir, hesaplar, değiştiyse yazar.
    Yeni biten partiler için tek bildirim; pencere başlığı son partiyi gösterir. Hata işçiyi düşürmez."""
    biten, l = [], []
    try:
        with PARTI_KILIT:
            l, simdi = partiler_oku(), time.time()
            onceki = json.dumps(l, ensure_ascii=False, indent=1)
            f(l, simdi)
            for i, p in enumerate(l):
                parti_hesapla(p, simdi, i >= len(l) - 2)  # maliyet yalnız son iki parti için (dosya okuma)
                if p["bitti"] and not p.get("bildirildi"):
                    p["bildirildi"] = True
                    biten.append(p)
            del l[:-30]
            yeni = json.dumps(l, ensure_ascii=False, indent=1)
            if yeni != onceki:
                atomik_yaz(PARTILER, yeni)
        baslik_guncelle(son_parti(l))
        for p in biten:
            parti_bitti(p)
    except Exception as e:
        kayit("parti:", str(e)[:200])
        return partiler_oku()  # kısmen değişmiş liste yerine diskteki doğrulanmış kayıt
    return l


def parti_kaydet(oid: str, tur: str, ad: str, kaynak: str = "pc", parti_id: str = "", toplam: int = 0) -> str:
    """Öğeyi partiye yazar: X-Parti aynıysa o parti, yoksa son gelişten 30 sn içindeyse son parti, değilse yeni parti."""
    import uuid
    sonuc = []

    def f(l, simdi):
        for p in l:
            if any(x["oid"] == oid for x in p["ogeler"]):  # aynı öğe ikinci kez kaydedilmez
                return sonuc.append(p["id"])
        p = next((q for q in l if q["id"] == parti_id), None) if parti_id else (
            son_parti(l) if l and simdi - son_parti(l)["son"] <= PARTI_ARA else None)
        if p is None:
            p = {"id": parti_id or str(uuid.uuid4()), "basla": simdi, "son": simdi, "toplam": 0, "kaynak": kaynak,
                 "bitti": False, "ogeler": [], "say": {}, "kalan_sn": None, "maliyet": 0.0}
            l.append(p)
        p["ogeler"].append({"oid": oid, "tur": tur, "ad": ad, "kaynak": kaynak, "durum": "geldi", "inceleme": None, "sebep": ""})
        p["son"] = simdi
        p["x_toplam"] = max(p.get("x_toplam", 0), toplam)
        p["bildirildi"] = False
        sonuc.append(p["id"])

    parti_islem(f)
    return sonuc[0] if sonuc else ""


def parti_durum(oid: str, durum: str, inceleme: str | None = None, sebep: str = ""):
    def f(l, simdi):
        for p in reversed(l):
            for x in p["ogeler"]:
                if x["oid"] == oid:
                    x.update(durum=durum, sebep=sebep)
                    if inceleme:
                        x["inceleme"] = inceleme
                    return
    parti_islem(f)


def parti_toparla():
    """Açılışta: önceki oturumdan yarım kalan öğeler gelen/'de duruyorsa 'geldi', yoksa 'iptal'."""
    def f(l, simdi):
        for p in l:
            for x in p["ogeler"]:
                if x["durum"] in AKTIF_DURUM + ("bekliyor",):
                    x["durum"] = "geldi" if (GELEN / x["oid"] / "meta.json").exists() else "iptal"
            p["bildirildi"] = not any(x["durum"] == "geldi" for x in p["ogeler"])  # eski parti yeniden bildirilmesin
    parti_islem(f)


def kaynak_belirle(x: str | None, yerel: bool, origin: str | None) -> str:
    x = (x or "").strip().lower()
    return x if x in KAYNAKLAR else "telefon" if not yerel else "chrome" if origin else "pc"


def parti_mesaji(say: dict) -> str:
    """'15 gönderi hazır · 2 tekrar · 1 hata' (sıfırlar yazılmaz)."""
    return " · ".join(m for m in (f"{say['hazir']} gönderi hazır" if say["hazir"] else "",
                                  f"{say['tekrar']} tekrar" if say["tekrar"] else "",
                                  f"{say['hata']} hata" if say["hata"] else "") if m)


def parti_bitti(p: dict):
    """Parti bitince tek bildirim; pencere arkadaysa görev çubuğu simgesi de yanıp söner."""
    metin = parti_mesaji(p["say"])
    if metin:
        bildir(metin, "hata" if p["say"]["hata"] and not p["say"]["hazir"] else "hazir")
        if KABUK.pencere and not KABUK.on():
            KABUK.yanip()


def baslik_guncelle(p: dict | None):
    """Pencere başlığında son partinin ilerlemesi ("Moorline · 7/15"); tek öğede sayaç yok."""
    s = p["say"] if p and not p["bitti"] else None
    KABUK.baslik(f"{s['hazir'] + s['tekrar'] + s['hata']}/{p['toplam']}" if s and p["toplam"] > 1 else "")


AY_ONBELLEK = [0.0, 0.0]


def parti_ozet(p: dict) -> dict:
    return {k: v for k, v in p.items() if k != "ogeler"}


def ilham_sayimi() -> tuple[int, float]:
    """(okunmamış inceleme sayısı, bu ay oluşturulan incelemelerin maliyeti)."""
    ay, yeni, dolar = time.strftime("%Y%m"), 0, 0.0
    for f in ILHAM.glob("*/kaynak.json"):
        d = f.parent
        if not (d / "not.md").exists():
            continue
        try:
            k = json.loads(f.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        yeni += k.get("goruldu") is False and not k.get("gizli")
        if d.name.startswith(ay):
            dolar += inceleme_maliyeti(d, k)
    return yeni, round(dolar, 4)


def sira_dizinleri() -> list[Path]:
    with SIRA.mutex:
        return list(SIRA.queue)


def bekleyen_listesi() -> list[dict]:
    """Sıradaki (henüz işlenmeyen) öğeler, işlenme sırasıyla."""
    l = []
    for d in sira_dizinleri():
        try:
            meta = json.loads((d / "meta.json").read_text(encoding="utf-8"))
        except (OSError, ValueError):
            continue
        if meta["id"] in CALISAN:
            continue
        ad = (d / "veri").read_text(encoding="utf-8", errors="replace").strip()[:200] if meta["tur"] == "link" else meta.get("ad") or ""
        l.append({"oid": meta["id"], "ad": ad, "tur": meta["tur"], "kaynak": meta.get("kaynak") or "telefon",
                  "istek": meta.get("istek") or ""})
    return l


def canli() -> dict:
    partiler = parti_islem(lambda l, s: None)  # biten parti bildirimi/başlık da burada tazelenir
    yeni, ay = ilham_sayimi()
    islenen = [{"oid": x.get("id"), "ad": x.get("ad", ""), "tur": x.get("tur"), "durum": ADIM_DURUM.get(x.get("adim"), "indiriliyor"),
                "adim_bilgi": (x.get("adimlar", {}).get(x.get("adim")) or {}).get("bilgi", "")} for x in list(CALISAN.values())]
    z = EKLENTI["zaman"]
    return {"acik": DINLEYICI.acik, "parti": son_parti(partiler),
            "partiler": [parti_ozet(p) for p in reversed(partiler[-5:])], "islenenler": islenen,
            "bekleyenler": bekleyen_listesi(), "duraklatildi": not DEVAM.is_set(), "ay_maliyet": ay, "yeni": yeni,
            "eklenti": {"bagli": bool(z and time.time() - z < 180), "zaman": z}}


def partiler_son() -> list[dict]:
    """Son 30 parti, tam (öğeleriyle), yeniden eskiye."""
    return list(reversed(parti_islem(lambda l, s: None)))


def sira_temizle():
    """İptalle dosyası silinen girdileri sıradan çıkarır; kalan iş hesabı ve 'bitince kapat' denetimi yenilenir."""
    with SIRA.mutex:
        kalan = [d for d in SIRA.queue if (d / "meta.json").exists()]
        SIRA.queue.clear()
        SIRA.queue.extend(kalan)
    kapat_kontrol()


def sira_yonet(eylem: str, oid: str = "") -> bool:
    oid = re.sub(r"[^A-Za-z0-9-]", "", oid or "")
    if eylem == "duraklat":
        DEVAM.clear()
    elif eylem == "devam":
        DEVAM.set()
    elif eylem == "one_al":
        with SIRA.mutex:  # Queue.get da aynı kilitle çalışır; deque'in başına taşı
            d = next((x for x in SIRA.queue if x.name == oid), None)
            if not d:
                return False
            SIRA.queue.remove(d)
            SIRA.queue.appendleft(d)
    elif eylem == "iptal":
        ok = iptal(oid)
        sira_temizle()
        return ok
    elif eylem == "hepsini_iptal":
        for d in list(GELEN.glob("*/")):  # sıradakiler, geçici hatada bekleyenler, duraklatmada tutulan öğe
            if d.name not in CALISAN:
                iptal(d.name)
        for o in list(CALISAN):
            iptal(o)
    else:
        return False
    if eylem == "hepsini_iptal":
        sira_temizle()
    kayit("sıra:", eylem)
    return True


def goruldu(idler=None, hepsi: bool = False) -> bool:
    if hepsi:
        idler = [f.parent.name for f in ILHAM.glob("*/kaynak.json") if (f.parent / "not.md").exists()]
    for i in idler or []:
        i = str(i)
        if gecerli_id(i):
            try:
                k = json.loads((ILHAM / i / "kaynak.json").read_text(encoding="utf-8"))
            except (OSError, ValueError):
                continue
            if k.get("goruldu") is False:  # alanı olmayan zaten görülmüş sayılır
                kaynak_guncelle(ILHAM / i, goruldu=True)
    return True


def sorular_oku(d: Path) -> list[dict]:
    try:
        return json.loads((d / "sorular.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return []


def soru(iid: str, metin: str) -> dict:
    """İncelemeye soru: not.md + (varsa) döküm ile tek Haiku çağrısı; cevap sorular.json'a eklenir."""
    metin = (metin or "").strip()[:1000]
    if not gecerli_id(iid) or not metin:
        return {"ok": False, "hata": "geçersiz istek"}
    d = ILHAM / iid
    dokum = (d / "dokum.txt").read_text(encoding="utf-8")[:12000] if (d / "dokum.txt").exists() else ""
    istem = (f"Bir sosyal medya gönderisinin incelemesi (kare açıklamalarıyla) ve varsa konuşma dökümü aşağıda. Kullanıcının ({kim()}) sorusunu "
             f"bunlara dayanarak {dil()}, en çok 6 cümleyle cevapla; gönderide yoksa \"gönderide yok\" de.\n\n"
             f"İnceleme:\n{(d / 'not.md').read_text(encoding='utf-8')}\n\n" + (f"Döküm:\n{dokum}\n\n" if dokum else "")
             + f"Soru: {metin}")
    yan_is(1)
    try:
        y = api_cagir(api_istemci(), model=HAIKU, max_tokens=1000, messages=[{"role": "user", "content": istem}])
        return _soru_kaydet(d, iid, metin, y)
    except Exception as e:
        return {"ok": False, "hata": str(e)[:200]}
    finally:
        yan_is(-1)
        kapat_kontrol()


def _soru_kaydet(d: Path, iid: str, metin: str, y) -> dict:
    cevap = "".join(b.text for b in y.content if b.type == "text").strip()
    dolar = maliyet([y], HAIKU_FIYAT)["dolar"]
    with KILIT:
        l = sorular_oku(d) + [{"soru": metin, "cevap": cevap, "tarih": time.strftime("%Y-%m-%dT%H:%M:%S")}]
        (d / "sorular.json").write_text(json.dumps(l, ensure_ascii=False, indent=1), encoding="utf-8")
    toplam_guncelle(d, soru=dolar)
    kayit(f"soru: {iid}, ${dolar}")
    return {"ok": True, "cevap": cevap, "maliyet": dolar}


# ---------- Kapanış koruması ----------

YAN_IS = [0]  # sıra dışı ücretli işler: soru, yeniden inceleme (kapanış koruması sayar)


def yan_is(delta: int):
    with KILIT:
        YAN_IS[0] += delta


def is_suruyor() -> bool:
    return AKTIF[0] > 0 or not SIRA.empty() or DOGRULA_SAY[0] > 0 or YAN_IS[0] > 0


def kalan_oge() -> int:
    return AKTIF[0] + DOGRULA_SAY[0] + YAN_IS[0] + sum((d / "meta.json").exists() for d in sira_dizinleri())


def mesgul() -> int:
    """Kapanış kutusu için: işlenen/sıradaki öğe sayısı; 0 ise Göz kapanmaya hazır (toplu kayıt da bitti)."""
    if is_suruyor():
        return max(1, kalan_oge())
    return int(bool(TOPLU["yeni"] or TOPLU.get("calisiyor")))


def kapat_kontrol():
    """Sıra, işçiler, doğrulamalar ya da toplu kayıt bitmiş olabilir: kabuk 'bitince kapat' bekliyorsa bakar."""
    KABUK.bosta()


def toplu_kontrol():
    """Sıra boş, işçiler ve doğrulamalar bitti: örüntüleri bir kez yenile, tek commit."""
    with KILIT:
        bitti = SIRA.empty() and AKTIF[0] == 0 and DOGRULA_SAY[0] == 0 and TOPLU["yeni"]
        n = TOPLU["yeni"]
        if bitti:
            TOPLU["yeni"] = 0
            TOPLU["calisiyor"] = 1
    if not bitti:
        return
    try:
        try:
            if not DENEME:
                oruntu_guncelle()
                aktar_yaz()
        except Exception as e:
            kayit("örüntüler:", str(e)[:200])
        kaydet(f"ilham: {n} gönderi")
        kayit(f"toplu kayıt: {n} gönderi")
    finally:
        TOPLU["calisiyor"] = 0


def isci():
    while True:
        DEVAM.wait()  # duraklatıldıysa öğe alınmaz: sırada kalır, /canli'de görünür, öne alınabilir
        dizin = SIRA.get()
        if not DEVAM.is_set():  # beklerken duraklatıldı: öğeyi sıranın başına geri koy
            with SIRA.mutex:
                SIRA.queue.appendleft(dizin)
                SIRA.not_empty.notify()
            continue
        if not (dizin / "meta.json").exists():  # iptal edilmiş bekleyen öğe
            continue
        with KILIT:
            AKTIF[0] += 1
        d, meta, t0 = {}, {"id": dizin.name, "tur": "?"}, time.time()
        try:
            meta = json.loads((dizin / "meta.json").read_text(encoding="utf-8"))
            ad = meta.get("ad") or (linki_coz((dizin / "veri").read_text(encoding="utf-8", errors="replace")) if meta["tur"] == "link" else "")
            d.update(id=meta["id"], tur=meta["tur"], ad=ad or meta["tur"], istek=meta.get("istek", ""), adim="indir", adimlar={})  # pencere linki adıyla göstersin
            CALISAN[meta["id"]] = d
            YEREL.oid = meta["id"]
            klasor = isle(meta, dizin, d)
            islendi(meta, dizin)
            if klasor:
                with KILIT:
                    TOPLU["yeni"] += 1
                SURELER.append(time.time() - t0)
                del SURELER[:-20]
                parti_durum(meta["id"], "hazir", klasor.name)
            else:  # daha önce incelenmiş: yeni inceleme yok, mevcut olana işaret
                parti_durum(meta["id"], "tekrar", d.get("tekrar"))
            SON_HATA.clear()
            kayit("tamam:", meta["tur"], "->", klasor.name if klasor else "zaten incelenmiş")
        except Iptal:
            islendi(meta, dizin)
            parti_durum(meta["id"], "iptal")
            kayit("iptal:", meta.get("id", "")[:8])
        except KaliciHata as e:
            hata_kaydet(meta, dizin, e.sebep)
            islendi(meta, dizin)
            parti_durum(meta["id"], "hata", sebep=e.sebep)
            kayit("indirilemedi:", str(e)[:200])
        except Exception as e:  # geçici hata: öğe gelen/'de kalır; Göz yeniden açılınca tekrar denenir
            kayit("hata:", dizin.name, str(e)[:300])
            SON_HATA.update(metin=str(e)[:300])
            parti_durum(meta["id"], "bekliyor", sebep=str(e)[:200])
        finally:
            CALISAN.pop(meta["id"], None)
            with KILIT:
                AKTIF[0] -= 1
            toplu_kontrol()
            kapat_kontrol()


def link_ekle(metin: str, **ek) -> bool:
    """Pencereden yapıştırılan/bırakılan link: telefondan gelmiş gibi gelen/ altına yazılır, sıraya girer."""
    url = linki_coz(metin or "")
    if not url:
        return False
    import uuid
    oid = str(uuid.uuid4())
    dizin = GELEN / oid
    yerine = ek.get("yerine")
    ek.setdefault("istek", istek_coz(metin))
    ek.setdefault("kaynak", "pc")
    with KILIT:  # art arda yapıştırma aynı linki iki kez indirmesin
        if not yerine and sirada_mi(url):
            return True
        dizin.mkdir(parents=True)
        (dizin / "veri").write_text(url, encoding="utf-8")
        ek["parti"] = parti_kaydet(oid, "link", url, ek["kaynak"])
        (dizin / "meta.json").write_text(json.dumps({"id": oid, "tur": "link", "ad": "", **ek}, ensure_ascii=False), encoding="utf-8")
    SIRA.put(dizin)
    kayit("tam inceleme: " + yerine if yerine else "geldi: link (pencere)")
    return True


def sirada_mi(url: str, gelen: Path = GELEN) -> bool:
    """Bu link gelen/'de (sırada ya da işleniyor) duruyor mu?"""
    k = link_anahtari(url)
    for f in gelen.glob("*/meta.json"):
        try:
            if json.loads(f.read_text(encoding="utf-8"))["tur"] == "link":
                u = linki_coz((f.parent / "veri").read_text(encoding="utf-8", errors="replace"))
                if u and link_anahtari(u) == k:
                    return True
        except (OSError, ValueError, KeyError):
            pass
    return False


def tam_incele(iid: str) -> bool:
    """Hafif incelenmiş gönderiyi videosuyla yeniden inceler; yenisi eskisinin yerine geçer."""
    f = ILHAM / iid / "kaynak.json"
    if not re.fullmatch(r"\d{8}-\d{6}", iid) or not f.exists():
        return False
    k = json.loads(f.read_text(encoding="utf-8"))
    return bool(k.get("url")) and link_ekle(k["url"], yerine=iid, oge=k.get("oge"), istek=k.get("istek") or "")


YUKLENEN = set()  # gövdesi şu an alınan öğe id'leri (aynı öğe iki bağlantıdan yazılmasın)


def oge_tamam(oid: str, gelen: Path | None = None, islenen: Path | None = None) -> bool:
    """Öğe tamamen alınmış mı (meta.json yazılmış ya da işlenmiş)?"""
    gelen, islenen = gelen or GELEN, islenen or ISLENEN
    return (gelen / oid / "meta.json").exists() or (islenen.exists() and oid in islenen.read_text(encoding="utf-8").split())


def kuyruga_al() -> int:
    """Açılışta işlenmemiş gelen/ öğelerini sıraya koyar; kaç öğe aldığını döner."""
    n = 0
    for d in sorted(GELEN.glob("*/")):
        if (d / "meta.json").exists():
            SIRA.put(d)
            n += 1
        elif not ((d / "veri.yarim").exists() and time.time() - (d / "veri.yarim").stat().st_mtime < 86400):
            shutil.rmtree(d, ignore_errors=True)  # yarım kalmış yükleme (24 saatten eski ya da devam edilemez)
    return n


def yarim_temizle(ilham: Path | None = None, simdi: float | None = None) -> int:
    """ilham/ içinde not.md'siz yarım klasörleri siler (yalnız <tarih>-<saat> adlı, en az 10 dk eski). Silinen sayısı."""
    ilham, simdi, n = ilham or ILHAM, simdi or time.time(), 0
    for d in ilham.glob("*/"):
        if re.fullmatch(r"\d{8}-\d{6}", d.name) and not (d / "not.md").exists() and simdi - d.stat().st_mtime >= 600:
            shutil.rmtree(d, ignore_errors=True)
            n += 1
    return n


# ---------- İncelemeler ve profil (telefon ve pencere aynı veriyi okur) ----------

BOLUMLER = {"ne anlatıyor": "konu", "doğru": "dogru", "işimize": "yarar", "biçim": "bicim",
            "başlık": "baslik", "ne": "ne", "kanca": "kanca", "görsel": "gorsel", "anlatım": "anlatim",
            "neden": "neden", "somut": "fikir", "bizim": "fikir", "tek somut": "fikir", "senin notun": "istek"}


def notu_coz(metin: str) -> dict:
    """not.md'deki **Etiket:** satırlarını bölümlere ayırır."""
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


def tur_adi(kaynak: dict) -> str:
    u = kaynak.get("url") or ""
    if kaynak.get("sayfa"):
        return kaynak["sayfa"]
    if kaynak.get("tur") == "foto":
        return "Foto"
    if kaynak.get("tur") == "video":
        return "Video"
    for parca, ad in (("/reel", "Reel"), ("/shorts", "Short"), ("tiktok.", "TikTok"), ("/p/", "Gönderi")):
        if parca in u:
            return ad
    return "Video"


def kanal_adi(kaynak: dict, bilgi: dict) -> str:
    k = bilgi.get("uploader") or bilgi.get("channel")
    if not k and (m := re.match(r"Video by (.+)", bilgi.get("title") or "")):
        k = m.group(1)
    if not k and kaynak.get("url"):
        k = (urllib.parse.urlsplit(kaynak["url"]).hostname or "").removeprefix("www.")
    return k or ("Fotoğraf" if kaynak.get("tur") == "foto" else "Video")


def incelemeler() -> list[dict]:
    liste = []
    for k in sorted(ILHAM.glob("*/not.md"), reverse=True):
        d = k.parent
        oku = lambda ad: json.loads((d / ad).read_text(encoding="utf-8")) if (d / ad).exists() else {}
        try:
            kaynak, bilgi, metin = oku("kaynak.json"), oku("bilgi.json"), k.read_text(encoding="utf-8")
        except (OSError, ValueError):
            continue
        b = notu_coz(metin)
        if not b.get("baslik"):  # eski notlar: Ne cümlesinin ilk parçası
            b["baslik"] = re.split(r"[,.;:—(]", b.get("ne") or b.get("konu") or "İnceleme")[0].strip()[:60]
        t = time.strptime(d.name, "%Y%m%d-%H%M%S")
        liste.append({"id": d.name, "tarih": time.strftime("%Y-%m-%dT%H:%M:%S", t), "tur": tur_adi(kaynak),
                      "kanal": kanal_adi(kaynak, bilgi), "baslik": b["baslik"], "url": kaynak.get("url"),
                      "oge": kaynak.get("oge"), "kare": len(list(d.glob("kare*.jpg"))), "bolum": b, "not": metin,
                      "hafif": bool(kaynak.get("hafif")), "uzun": bool(kaynak.get("uzun")),
                      "etiketler": kaynak.get("etiketler") or [], "dogrulaniyor": bool(kaynak.get("dogrulaniyor")),
                      "geri": kaynak.get("geri") or "", "gizli": bool(kaynak.get("gizli")),
                      "yeni": kaynak.get("goruldu") is False,  # alan yoksa görülmüş (eski kayıtlar yeni görünmesin)
                      "kaynak": kaynak.get("kaynak") or "telefon", "parti": kaynak.get("parti"),
                      "sorular": sorular_oku(d)})
    return liste


def profil() -> dict:
    metin = PROFIL.read_text(encoding="utf-8") if PROFIL.exists() else ""
    oruntuler, gonderilenler, bolum = [], [], None
    for satir in metin.splitlines():
        if satir.startswith("## "):
            bolum = satir[3:].strip().lower()
        elif satir.startswith("- ") and bolum == "örüntüler":
            m = re.search(r"\((\d+)\s*gönderi", satir)
            ad = re.split(r"\s+—\s+|\s+\(", satir[2:], maxsplit=1)[0].strip()
            oruntuler.append({"ad": ad, "sayi": int(m.group(1)) if m else 1, "ayrinti": satir[2:].strip()})
        elif satir.startswith("- ") and bolum == "gönderilenler":
            p = [x.strip() for x in satir[2:].split("·")]
            gonderilenler.append({"tarih": p[0], "ne": " · ".join(p[1:-1]) or p[0], "id": p[-1] if len(p) > 2 else ""})
    say: dict = {}
    for i in incelemeler():
        if not i["gizli"]:
            say[i["kanal"]] = say.get(i["kanal"], 0) + 1
    kanallar = [{"ad": a, "sayi": n} for a, n in sorted(say.items(), key=lambda x: -x[1])[:5]]
    return {"toplam": len(list(ILHAM.glob("*/not.md"))), "oruntuler": oruntuler, "kanallar": kanallar,
            "gonderilenler": gonderilenler[::-1], "metin": metin}


# ---------- Fikirden işe: isler.md ----------

IS_SATIRI = re.compile(r"^- \[( |x)\] (\d{4}-\d{2}-\d{2}) · (.*?)(?: · \[inceleme\]\(ilham/(\d{8}-\d{6})/not\.md\))? <!-- (\w+) -->$")


def isler() -> list[dict]:
    liste, proje = [], None
    for satir in (ISLER.read_text(encoding="utf-8").splitlines() if ISLER.exists() else []):
        if satir.startswith("## "):
            proje = satir[3:].strip()
        elif m := IS_SATIRI.match(satir.strip()):
            liste.append({"id": m.group(5), "proje": proje, "tarih": m.group(2), "metin": m.group(3),
                          "inceleme": m.group(4) or "", "yapildi": m.group(1) == "x"})
    return liste


def is_ekle(proje: str, metin: str, inceleme: str = "", iid: str = "", tarih: str = "", yapildi: bool = False) -> str | None:
    import uuid
    metin = kisalt(metin).replace("<!--", "")
    if proje not in projeler() or not metin or (inceleme and not re.fullmatch(r"\d{8}-\d{6}", inceleme)):
        return None
    iid = iid or uuid.uuid4().hex[:8]
    bag = f" · [inceleme](ilham/{inceleme}/not.md)" if inceleme else ""
    madde = f"- [{'x' if yapildi else ' '}] {tarih or time.strftime('%Y-%m-%d')} · {metin}{bag} <!-- {iid} -->"
    with KILIT:
        satirlar = ISLER.read_text(encoding="utf-8").splitlines() if ISLER.exists() else ["# İşler", ""]
        if f"## {proje}" in satirlar:
            i = satirlar.index(f"## {proje}") + 1
            while i < len(satirlar) and not satirlar[i].startswith("## ") and satirlar[i].strip():
                i += 1
            satirlar.insert(i, madde)
        else:
            satirlar += ([""] if satirlar[-1].strip() else []) + [f"## {proje}", madde]
        ISLER.write_text("\n".join(satirlar) + "\n", encoding="utf-8")
    kayit("iş:", proje)
    return iid


def kisalt(metin: str, n: int = 400) -> str:
    """Tek satır, en çok n karakter; cümle sonunda (yoksa kelime sınırında) keser."""
    m = " ".join((metin or "").split())
    if len(m) <= n:
        return m
    k = m[:n]
    son = max(k.rfind(". "), k.rfind("! "), k.rfind("? "), k.rfind(".)"))
    if son > n // 3:
        return k[:son + 1]
    k = k[:k.rfind(" ")].rstrip(",;:")
    return k if k.endswith((".", "!", "?")) else k + "…"


def is_duzenle(iid: str, metin: str | None = None, proje: str | None = None, sil: bool = False) -> bool:
    """Bir işin metnini düzenler, projesini değiştirir ya da siler (isler.md'de satır olarak)."""
    liste = isler()
    i = next((x for x in liste if x["id"] == iid), None)
    if not i or (proje and proje not in projeler()):
        return False
    with KILIT:
        satirlar = [x for x in ISLER.read_text(encoding="utf-8").splitlines() if not x.rstrip().endswith(f"<!-- {iid} -->")]
        ISLER.write_text("\n".join(satirlar) + "\n", encoding="utf-8")
    if sil:
        return True
    yeni = is_ekle(proje or i["proje"], metin if metin is not None else i["metin"], i["inceleme"], iid=iid, tarih=i["tarih"],
                   yapildi=i["yapildi"])
    return bool(yeni)


def is_isaretle(iid: str, yapildi: bool) -> bool:
    with KILIT:
        if not ISLER.exists():
            return False
        metin = ISLER.read_text(encoding="utf-8")
        yeni = re.sub(r"^- \[[ x]\](.*<!-- " + re.escape(iid) + r" -->)$", ("- [x]" if yapildi else "- [ ]") + r"\1",
                      metin, flags=re.M)
        ISLER.write_text(yeni, encoding="utf-8")
    return yeni != metin


# ---------- API anahtarı süresi ----------

ANAHTAR: dict = {"kalan": None}  # gün; pencerede 3 gün kala uyarı


def anahtar_gor(anahtar: str):
    """Anahtarın ilk görüldüğü günü ayar.json'a yazar (anahtar değil, sha256 özetinin ilk 8 hanesi). 30 günlük anahtar."""
    import datetime, hashlib
    iz = hashlib.sha256(anahtar.encode()).hexdigest()[:8]
    try:
        a = json.loads(AYAR.read_text(encoding="utf-8")) if AYAR.exists() else {}
    except ValueError:
        a = {}
    if a.get("anahtar_iz") != iz:
        a.update(anahtar_iz=iz, anahtar_ilk=time.strftime("%Y-%m-%d"))
        AYAR.write_text(json.dumps(a, indent=1), encoding="utf-8")
    gecen = (datetime.date.today() - datetime.date.fromisoformat(a["anahtar_ilk"])).days
    ANAHTAR["kalan"] = 30 - gecen


# ---------- Haftalık özet ----------

def son_ozet() -> dict:
    d = sorted(OZET.glob("*.md")) if OZET.exists() else []
    return {"tarih": d[-1].stem, "metin": d[-1].read_text(encoding="utf-8")} if d else {}


def haftanin_incelemeleri(gun: int = 7) -> list[dict]:
    sinir = time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime(time.time() - gun * 86400))
    return [i for i in incelemeler() if i["tarih"] >= sinir]


def ozet_gerekli() -> bool:
    import datetime
    o = son_ozet()
    eski = not o or (datetime.date.today() - datetime.date.fromisoformat(o["tarih"])).days >= 7
    return eski and bool(haftanin_incelemeleri())


def ozet_uret() -> dict:
    """Tek API çağrısı: haftanın notları + örüntüler -> ozet/<bugün>.md. Hafta boşsa üretmez."""
    hafta = haftanin_incelemeleri()
    if not hafta:
        return {}
    satirlar = [f"- {i['tarih'][:10]} · {i['kanal']} · {i['baslik']} · etiket: {', '.join(i['etiketler'])}\n"
                f"  Ne: {(i['bolum'].get('konu') or i['bolum'].get('ne') or '')[:400]}\n"
                f"  Yarar: {(i['bolum'].get('yarar') or i['bolum'].get('fikir') or '')[:400]}" for i in hafta]
    orun = "\n".join(f"- {o['ayrinti']}" for o in profil()["oruntuler"])
    istem = (f"{kim()} adlı kullanıcının Göz ilham hattına bu hafta gönderdikleri aşağıda. {dil()}, kısa, emoji yok, en çok 14 satır markdown yaz:\n"
             "**Bu hafta:** kaç gönderi, hangi konular (tek cümle)\n**Öne çıkan 3 fikir:** 3 madde, her biri somut eylem + hangi proje\n"
             "**İlgi yönü:** profildeki örüntülere göre ne değişiyor (1-2 cümle; değişim yoksa öyle de)\n"
             "Yalnız markdown metni yaz.\n\nGönderiler:\n" + "\n".join(satirlar) + "\n\nMevcut örüntüler:\n" + (orun or "(yok)"))
    y = api_cagir(api_istemci(), model=MODEL, max_tokens=4000, output_config={"effort": "low"},
                  messages=[{"role": "user", "content": istem}])
    metin = "".join(b.text for b in y.content if b.type == "text").strip()
    OZET.mkdir(exist_ok=True)
    f = OZET / f"{time.strftime('%Y-%m-%d')}.md"
    f.write_text(metin + "\n", encoding="utf-8")
    k = maliyet([y])
    kayit(f"özet: {len(hafta)} gönderi, ${k['dolar']}")
    return {"tarih": f.stem, "metin": metin, "kullanim": k}


# ---------- Eski notlara konu etiketi (Haiku, toplu tek çağrı) ----------

def etiketle_eski() -> dict:
    eksik = [i for i in incelemeler() if not i["etiketler"]]
    if not eksik:
        return {}
    liste = "\n".join(f"{i['id']} | {i['baslik']} | {(i['bolum'].get('konu') or i['bolum'].get('ne') or '')[:300]}"
                      for i in eksik)
    istem = (f"Her gönderi için 1-3 kısa {dil()} konu etiketi ver (ör. \"AI araçları\", \"kodla animasyon\", \"3D/Blender\"). "
             "Benzer gönderilerde aynı etiketi kullan. Var olan etiketler: " + (", ".join(tum_etiketler()) or "(yok)") +
             "\nYalnız şu biçimde, her gönderi bir satır, başka metin yok:\n<id>: etiket1, etiket2\n\nGönderiler (id | başlık | özet):\n"
             + liste)
    y = api_cagir(api_istemci(), model=HAIKU, max_tokens=2000, messages=[{"role": "user", "content": istem}])
    metin = "".join(b.text for b in y.content if b.type == "text")
    n = 0
    for m in re.finditer(r"^\s*(\d{8}-\d{6})\s*:\s*(.+)$", metin, re.M):
        f = ILHAM / m.group(1) / "kaynak.json"
        if f.exists():
            k = json.loads(f.read_text(encoding="utf-8"))
            k["etiketler"] = [x.strip() for x in m.group(2).split(",") if x.strip()][:3]
            f.write_text(json.dumps(k, ensure_ascii=False, indent=1), encoding="utf-8")
            n += 1
    k = maliyet([y], HAIKU_FIYAT)
    kayit(f"etiket: {n} eski not, ${k['dolar']}")
    return {"etiketlenen": n, "kullanim": k}


def acilis_isleri():
    """Göz açılınca bir kez: eski notlara etiket, gerekiyorsa haftalık özet. Anahtar yoksa sessizce geçer."""
    try:
        if not api_anahtari():
            return
        anahtar_gor(api_anahtari())
        degisti = bool(etiketle_eski())
        if ozet_gerekli():
            degisti |= bool(ozet_uret())
        if degisti:
            kaydet("özet/etiket")
    except Exception as e:
        kayit("açılış işi:", str(e)[:200])


# ---------- İnceleme yönetimi ----------

GERI_TURLER = ("ilham", "yarar", "yanlis")


def gecerli_id(iid: str) -> bool:
    return bool(re.fullmatch(r"\d{8}-\d{6}", iid or "")) and (ILHAM / iid / "not.md").exists()


def geri_bildirim(iid: str, tur: str) -> bool:
    """Tek dokunuş: ilham verdi / işe yarar / yanlış anlamış (aynısına yeniden dokunmak kaldırır)."""
    if not gecerli_id(iid) or tur not in GERI_TURLER + ("",):
        return False
    k = json.loads((ILHAM / iid / "kaynak.json").read_text(encoding="utf-8")) if (ILHAM / iid / "kaynak.json").exists() else {}
    kaynak_guncelle(ILHAM / iid, geri=None if not tur or k.get("geri") == tur else tur)
    with KILIT:
        TOPLU["yeni"] += 1  # sıra boşken hemen: örüntü (ağırlıklı) + commit
    threading.Thread(target=toplu_kontrol, daemon=True).start()
    return True


def gizle(iid: str, gizli: bool = True) -> bool:
    if not gecerli_id(iid):
        return False
    kaynak_guncelle(ILHAM / iid, gizli=True if gizli else None)
    return True


def inceleme_sil(iid: str) -> bool:
    if not gecerli_id(iid):
        return False
    with PROFIL_KILIT:
        profilden_cikar(iid)
    shutil.rmtree(ILHAM / iid, ignore_errors=True)
    kayit("silindi:", iid)
    threading.Thread(target=kaydet, args=(f"ilham: {iid} silindi",), daemon=True).start()
    return True


def yeniden_incele(iid: str) -> bool:
    """Link ise videosuyla baştan (tam inceleme, eskisinin yerine); foto/video ise eldeki karelerle API'den yeniden."""
    if not gecerli_id(iid):
        return False
    k = json.loads((ILHAM / iid / "kaynak.json").read_text(encoding="utf-8")) if (ILHAM / iid / "kaynak.json").exists() else {}
    if k.get("url"):
        return tam_incele(iid)

    def yeniden():
        d = ILHAM / iid
        try:
            n = len(list(d.glob("kare*.jpg")))
            dosyalar = f"- kare1.jpg ... kare{n}.jpg: gönderiden alınmış görseller" + (
                "\n- dokum.txt: konuşma dökümü" if (d / "dokum.txt").exists() else "")
            not_md, ku, et, iddia = incele_api(d, k.get("tur", "foto"), dosyalar + istek_satiri(k.get("istek", "")), n)
            (d / "not.md").write_text(istek_basi(k.get("istek", "")) + not_md, encoding="utf-8")
            kaynak_guncelle(d, etiketler=et)
            toplam_guncelle(d, ana=ku["dolar"])
            (d / "kullanim.json").write_text(json.dumps(ku, indent=1), encoding="utf-8")
            if iddia:
                kaynak_guncelle(d, dogrulaniyor=True)
                with KILIT:
                    DOGRULA_SAY[0] += 1
                DOGRULA.submit(dogrula_isi, d, iddia)
            with KILIT:
                TOPLU["yeni"] += 1
            toplu_kontrol()
        except Exception as e:
            kayit("yeniden inceleme:", iid, str(e)[:200])
            SON_HATA.update(metin=str(e)[:300])
        finally:
            yan_is(-1)
            kapat_kontrol()

    yan_is(1)
    threading.Thread(target=yeniden, daemon=True).start()
    return True


def bekleyenler() -> list[dict]:
    """gelen/'de sırada duran öğeler, gerçek işlenme sırasıyla (arayüz `id` alanını okur)."""
    return [{**x, "id": x["oid"]} for x in bekleyen_listesi()]


def iptal(oid: str) -> bool:
    """Bekleyen öğe: gelen/'den çıkar. İşlenen öğe: çalışan alt süreçleri (yt-dlp/ffmpeg) hemen öldürülür,
    işçi bir sonraki adım kontrolünde durur ve yarım klasörü siler."""
    if oid in CALISAN:
        CALISAN[oid]["iptal"] = True
        for p in list(CALISAN[oid].get("alt", ())):
            agac_oldur(p)
        return True
    d = GELEN / re.sub(r"[^A-Za-z0-9-]", "", oid)
    if not (d / "meta.json").exists():
        return False
    islendi({"id": oid}, d)  # telefondan aynı id yeniden gelirse işlenmesin
    parti_durum(oid, "iptal")
    kayit("iptal:", oid[:8])
    return True


# ---------- Dışa aktarım (Markdown/Obsidian klasörü) ----------

def aktar_yaz():
    """Ayardaki aktar_klasoru doluysa: örüntüler + en değerli 5 açık fikir (işe dönüşmemiş 'işe yarar') + son 10 gönderi
    oraya goz-zevk-profili.md olarak yazılır; notlara göreli bağlantılar. Varsayılan kapalı (boş)."""
    k = kisi()["aktar_klasoru"]
    if not k or not Path(k).is_dir():
        return
    hedef = Path(k) / "goz-zevk-profili.md"

    def bag(iid):
        try:
            return Path(os.path.relpath(ILHAM / iid / "not.md", hedef.parent)).as_posix()
        except ValueError:  # farklı sürücü
            return (ILHAM / iid / "not.md").as_uri()
    liste = [i for i in incelemeler() if not i["gizli"] and i["geri"] != "yanlis"]
    ise_donmus = {i["inceleme"] for i in isler() if i["inceleme"]}
    puan = {"yarar": 0, "ilham": 1, "": 2}
    acik = [i for i in liste if i["id"] not in ise_donmus and (i["bolum"].get("yarar") or i["bolum"].get("fikir"))
            and not (i["bolum"].get("yarar") or "").lower().startswith("yaramaz")]
    acik.sort(key=lambda i: (puan.get(i["geri"], 2), i["id"]), reverse=False)
    acik = sorted(acik[:20], key=lambda i: (puan.get(i["geri"], 2), -int(i["id"].replace("-", ""))))[:5]
    metin = [f"# Göz: {kim()} — zevk profili", "",
             f"Göz ilham hattından otomatik ({time.strftime('%Y-%m-%d %H:%M')}). Kaynak: `{VERI}`; elle düzenleme, "
             "Göz bir sonraki toplu işte üzerine yazar.", "", "## Örüntüler", oruntuler_metni() or "(henüz yok)", "",
             "## En değerli 5 açık fikir"]
    metin += [f"- [{i['baslik']}]({bag(i['id'])}): {kisalt(i['bolum'].get('yarar') or i['bolum'].get('fikir'), 220)}"
              for i in acik] or ["(yok)"]
    metin += ["", "## Son 10 gönderi"] + [f"- {i['tarih'][:10]} · [{i['baslik']}]({bag(i['id'])}) · {i['kanal']}"
                                          for i in liste[:10]]
    hedef.write_text("\n".join(metin) + "\n", encoding="utf-8")
    kayit("aktarım:", hedef)


# ---------- Bildirim, pano ----------

def bildir(metin: str, tur: str = "hazir"):
    """Pencere öndeyse uygulama içi bildirim (arayüz durum().bildirimler'den okur); arkadaysa Windows bildirimi."""
    if not KABUK.pencere:  # pencere yok (deneme/denetim): yalnız günlük
        return kayit("bildirim:", metin)
    try:
        if KABUK.on():
            import uuid
            BILDIRIMLER.append({"id": uuid.uuid4().hex[:8], "metin": metin, "tur": tur, "zaman": time.time()})
            del BILDIRIMLER[:-20]
            return
        windows_bildirim(metin)
    except Exception as e:
        kayit("bildirim:", e)


def windows_bildirim(metin: str, baslik: str = "Göz"):
    """Windows bildirimi (PowerShell + WinRT; yeni bağımlılık yok)."""
    try:
        guvenli, b = (x.replace("&", "&amp;").replace("<", "&lt;").replace("'", "&apos;") for x in (metin, baslik))
        ps = ("[Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]>$null;"
              "$x=New-Object Windows.Data.Xml.Dom.XmlDocument;"
              f"$x.LoadXml('<toast><visual><binding template=\"ToastGeneric\"><text>{b}</text><text>{guvenli}</text></binding></visual></toast>');"
              "[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier("
              "'{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe').Show("
              "[Windows.UI.Notifications.ToastNotification]::new($x))")
        threading.Thread(target=calistir, args=(["powershell", "-NoProfile", "-NonInteractive", "-Command", ps],),
                         kwargs={"timeout": 30}, daemon=True).start()
    except Exception as e:
        kayit("bildirim:", e)


def panoya(metin: str) -> bool:
    """Unicode metni Windows panosuna yazar (WebView2 pano izni olmadan da çalışır)."""
    import ctypes
    from ctypes import wintypes
    k, u = ctypes.windll.kernel32, ctypes.windll.user32
    k.GlobalAlloc.restype, k.GlobalLock.restype = wintypes.HGLOBAL, ctypes.c_void_p
    k.GlobalLock.argtypes, k.GlobalUnlock.argtypes = [wintypes.HGLOBAL], [wintypes.HGLOBAL]
    u.SetClipboardData.argtypes = [wintypes.UINT, wintypes.HANDLE]
    veri = (metin or "").encode("utf-16-le") + b"\0\0"
    if not u.OpenClipboard(None):
        return False
    try:
        u.EmptyClipboard()
        h = k.GlobalAlloc(0x0002, len(veri))
        ctypes.memmove(k.GlobalLock(h), veri, len(veri))
        k.GlobalUnlock(h)
        return bool(u.SetClipboardData(13, h))  # CF_UNICODETEXT
    finally:
        u.CloseClipboard()


AYAR_KANAL = None  # yan.py (Moorline.exe): ayar.json'un tek sahibi Rust; f(None) okur, f(alan) yazar


def ayar_oku() -> dict:
    if AYAR_KANAL:
        return AYAR_KANAL(None) or {}
    try:
        return json.loads(AYAR.read_text(encoding="utf-8")) if AYAR.exists() else {}
    except ValueError:
        return {}


def ayar_yaz(**alan):
    if AYAR_KANAL:
        return AYAR_KANAL(alan)
    with KILIT:
        a = ayar_oku()
        a.update(alan)
        AYAR.write_text(json.dumps(a, ensure_ascii=False, indent=1), encoding="utf-8")


# ---------- Kullanıcı ayarları (ilk açılışta kurulum kartı, sonra Ayarlar) ----------

KISI = {"ad": "", "projeler": ["Genel"], "dil": "tr", "ai_saglayici": "", "aylik_tavan_dolar": 0,
        "git_esitle": False, "aktar_klasoru": ""}
SAGLAYICILAR = ("anthropic", "codex", "kapali")


def kisi() -> dict:
    """ayar.json'daki kullanıcı alanları + varsayılanlar. Sağlayıcı seçilmemişse: anahtar varsa anthropic, codex varsa codex."""
    a = {**KISI, **{k: v for k, v in ayar_oku().items() if k in KISI}}
    if a["ai_saglayici"] not in SAGLAYICILAR:
        a["ai_saglayici"] = "anthropic" if api_anahtari() else "codex" if shutil.which("codex") else "kapali"
    a["projeler"] = [str(p) for p in a["projeler"] if str(p).strip()] or ["Genel"]
    return a


def kisi_yaz(alan: dict) -> dict:
    """Arayüzden gelen alanlar doğrulanıp yazılır; bilinmeyen alan yok sayılır."""
    t = {}
    if isinstance(alan.get("ad"), str):
        t["ad"] = alan["ad"].strip()[:40]
    if "projeler" in alan:
        p = alan["projeler"]
        p = p.split(",") if isinstance(p, str) else p if isinstance(p, list) else []
        t["projeler"] = list(dict.fromkeys(str(x).strip()[:40] for x in p if str(x).strip()))[:12] or ["Genel"]
    if alan.get("dil") in ("tr", "en"):
        t["dil"] = alan["dil"]
    if alan.get("ai_saglayici") in SAGLAYICILAR:
        t["ai_saglayici"] = alan["ai_saglayici"]
    if "aylik_tavan_dolar" in alan:
        try:
            t["aylik_tavan_dolar"] = max(0.0, float(alan["aylik_tavan_dolar"] or 0))
        except (TypeError, ValueError):
            pass
    if "git_esitle" in alan:
        t["git_esitle"] = bool(alan["git_esitle"])
    if isinstance(alan.get("aktar_klasoru"), str):
        t["aktar_klasoru"] = alan["aktar_klasoru"].strip()
    ayar_yaz(**t)
    return kisi()


def kim() -> str:
    return kisi()["ad"] or "kullanıcı"


def dil() -> str:
    return "English" if kisi()["dil"] == "en" else "Türkçe"


def projeler() -> list[str]:
    return kisi()["projeler"]


def inceleme_istemi() -> str:
    """prompts/inceleme.md şablonu: {ad}, {projeler}, {dil} ayardan."""
    s = (KOK / "prompts" / "inceleme.md").read_text(encoding="utf-8")
    return s.replace("{ad}", kim()).replace("{projeler}", ", ".join(projeler())).replace("{dil}", dil())


def profil_basligi() -> str:
    return f"# {kim()} — zevk profili\n\n## Örüntüler\n\n## Gönderilenler\n"


# ---------- Telefon sunucusu ----------
# İki dinleyici, birlikte açılır/kapanır:
#  - TLS (0.0.0.0:PORT): telefon. Öz imzalı sertifika (telefon parmak izini sabitler), her istekte Bearer jeton
#    (guven.py). Düz HTTP el sıkışmada düşer. Göz + Wake (/wake/*) + Kumanda (/kumanda/*) tek uç.
#  - Yerel (127.0.0.1:YEREL_PORT, düz HTTP): tarayıcı eklentisi ve deneme betikleri; X-Yerel-Jeton + Host denetimi.

def yerel_istek(host: str | None, jeton: str | None, port: int | None = None) -> bool:
    """Yerel uç: Host tam 127.0.0.1/localhost:<port> (DNS rebinding) ve yerel jeton doğru."""
    port = port or YEREL_PORT
    return host in (f"127.0.0.1:{port}", f"localhost:{port}") and guven.esit(jeton or "", guven.yerel_jeton())


class Isleyici(BaseHTTPRequestHandler):
    timeout = 60  # yarım istek iş parçacığını sonsuza dek tutmasın
    cihaz = None  # doğrulanan telefonun kaydı (TLS sunucusu)
    # İç sunucu (Moorline.exe ağı dinler, masaustu/src/sunucu.rs): kimlik kararı Rust'un, X-Ic-Kim ile gelir:
    # "yerel" | "yerel-anon" (yerel uç, jeton/Host geçti mi) · "cihaz:<id>" | "onaysiz:<id>" | "" (TLS, Bearer)
    kim = None

    def parse_request(self):
        if not super().parse_request():
            return False
        if getattr(self.server, "ic", False):
            if not guven.esit(self.headers.get("X-Ic-Jeton") or "", self.server.jeton):
                self.send_error(403)
                return False
            self.kim = self.headers.get("X-Ic-Kim") or ""
            self.client_address = (self.headers.get("X-Ic-Ip") or "127.0.0.1", 0)
        return True

    @property
    def yerel_uc(self) -> bool:
        return getattr(self.server, "yerel", False) or (self.kim or "").startswith("yerel")

    def yerel(self) -> bool:
        if self.kim is not None:
            return self.kim == "yerel"
        return getattr(self.server, "yerel", False) and yerel_istek(self.headers.get("Host"), self.headers.get("X-Yerel-Jeton"))

    def eklenti(self) -> bool:
        return self.yerel_uc and (self.headers.get("Origin") or "").startswith(("chrome-extension://", "extension://"))

    def cevap(self, kod: int, govde: dict | bytes, tip="application/json; charset=utf-8"):
        b = govde if isinstance(govde, bytes) else json.dumps(govde, ensure_ascii=False).encode("utf-8")
        if os.environ.get("GOZ_TANI") and self.client_address[0] != "127.0.0.1":  # geçici teşhis: telefondan gelen her istek
            kayit("istek:", self.client_address[0], self.command, self.path.split("?")[0], kod)
        self.send_response(kod)
        self.send_header("Content-Type", tip)
        self.send_header("Content-Length", str(len(b)))
        if self.eklenti():
            self.send_header("Access-Control-Allow-Origin", self.headers.get("Origin"))
        self.end_headers()
        self.wfile.write(b)

    def do_OPTIONS(self):  # eklentinin fetch ön isteği (yalnız yerel sunucu)
        if not self.eklenti():
            return self.cevap(403, {"ok": False})
        self.send_response(204)
        self.send_header("Access-Control-Allow-Origin", self.headers.get("Origin"))
        self.send_header("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
        self.send_header("Access-Control-Allow-Headers",
                         "X-Yerel-Jeton, X-Tur, X-Id, X-Ad, X-Not, X-Parti, X-Toplam, X-Kaynak, Content-Type")
        self.send_header("Access-Control-Max-Age", "600")
        self.end_headers()

    def eslesti(self) -> bool:
        """Yerel sunucu: yerel jeton. TLS: onaylı cihazın Bearer jetonu (yoksa 401 jeton, onaysızsa 403 onay)."""
        if self.yerel_uc:
            if self.yerel():
                return True
            self.at()
            self.cevap(401, {"hata": "jeton"})
            return False
        ip = self.client_address[0]
        if self.kim is not None:  # Moorline.exe jetonu ve onayı denetledi
            tur, _, cid = self.kim.partition(":")
            if tur != "cihaz":
                if tur != "onaysiz":
                    kayit("jetonsuz istek reddedildi:", ip, self.path.split("?")[0])
                self.at()
                self.cevap(403, {"hata": "onay"}) if tur == "onaysiz" else self.cevap(401, {"hata": "jeton"})
                return False
            self.cihaz = next((c for c in guven.cihazlar() if c["id"] == cid), None) or {"id": cid}
            TELEFON.update(zaman=time.time(), ip=ip)
            return True
        a = self.headers.get("Authorization") or ""
        c = guven.bul(a[7:].strip() if a[:7].lower() == "bearer " else "")
        if not c:
            kayit("jetonsuz istek reddedildi:", ip, self.path.split("?")[0])
            self.at()
            self.cevap(401, {"hata": "jeton"})
            return False
        if not c.get("onayli"):
            self.at()
            self.cevap(403, {"hata": "onay"})
            return False
        self.cihaz = c
        guven.oturum(c["id"], self.connection, True)
        guven.gorundu(c["id"], ip)
        TELEFON.update(zaman=time.time(), ip=ip)
        return True

    def at(self):
        """Reddedilen isteğin küçük gövdesini oku: okunmamış veriyle kapanan bağlantı RST olur, yanıt istemciye ulaşmaz."""
        try:
            n = int(self.headers.get("Content-Length") or 0)
        except ValueError:
            n = 0
        if 0 < n <= 1 << 16:
            self.rfile.read(n)
        else:
            self.close_connection = True

    def finish(self):
        try:
            super().finish()
        finally:
            if self.cihaz and self.kim is None:
                guven.oturum(self.cihaz["id"], self.connection, False)

    def telefon_ucu(self, yol: str) -> bool:
        """TLS sunucusunda /eslestir, /wake/*, /kumanda/*. True: istek burada yanıtlandı."""
        if self.yerel_uc:
            return False
        if yol == "/eslestir" and self.command == "POST":
            g = self.json_oku(2000)
            k, y = guven.eslestir(str(g.get("sir", "")), str(g.get("ad", "")), self.client_address[0])
            if k == 200:
                kayit("eşleşme isteği:", self.client_address[0], "(PC'de onay bekliyor)")
            self.cevap(k, y)
            return True
        if not yol.startswith(("/wake/", "/kumanda/")):
            return False
        if not self.eslesti():
            return True
        if yol.startswith("/kumanda/"):
            self.kumanda(yol)
        elif not WAKE["sinif"]:
            self.cevap(503, {"hata": "wake"})
        else:  # helm/wake.py işleyicisi aynı bağlantı ve durumla (aynı __dict__) çalışır
            w = object.__new__(WAKE["sinif"])
            w.__dict__ = self.__dict__
            f = getattr(w, "do_" + self.command, None)
            if not f:
                self.cevap(405, {"ok": False})
            elif yol == "/wake/al" and self.command == "POST":
                self.sinirli(f)
            else:
                f()
        return True

    def sinirli(self, f):
        """Büyük yükleme: aynı anda en çok 4 (/oge, /wake/al); fazlası 503 mesgul."""
        if not YUKLEME.acquire(blocking=False):
            self.close_connection = True
            return self.cevap(503, {"hata": "mesgul"})
        try:
            f()
        finally:
            YUKLEME.release()

    def json_oku(self, sinir: int) -> dict:
        try:
            uzun = int(self.headers.get("Content-Length") or 0)
            g = json.loads(self.rfile.read(uzun).decode("utf-8")) if 0 < uzun <= sinir else {}
        except (ValueError, UnicodeDecodeError):
            g = {}
        return g if isinstance(g, dict) else {}

    def kumanda(self, yol: str):
        """Kumanda vekili: cihazın Kumanda anahtarıyla imza + izin (varsayılan hiçbiri), sonra yerel çekirdek."""
        c = self.cihaz
        try:
            uzun = int(self.headers.get("Content-Length") or 0)
        except ValueError:
            uzun = -1
        if not 0 <= uzun <= 8192:
            self.close_connection = True
            return self.cevap(413, {"hata": "buyuk"})
        govde = self.rfile.read(uzun) if uzun else b""
        h = self.headers
        e = guven.imza_dogrula(c, self.command, yol, h.get("X-Zaman") or "", h.get("X-Nonce") or "", h.get("X-Imza") or "", govde)
        if e:
            return self.cevap(401, {"hata": e})
        try:
            j = json.loads(govde or b"{}")
        except ValueError:
            j = {}
        j = j if isinstance(j, dict) else {}
        iz = set(c.get("izinler") or [])
        kapali = (503, {"hata": "kapali"})
        if (self.command, yol) == ("GET", "/kumanda/durum"):
            s, e = guven.kumanda_istek("/yerel/eylemler")
            if s != 200:
                return self.cevap(*kapali)
            l = [{k: v for k, v in x.items() if k not in ("exe", "arg", "surec")} for x in e.get("eylemler", [])
                 if guven.izin_adi(str(x.get("id", ""))) in iz]
            ses = (guven.kumanda_istek("/yerel/ses")[1] or None) if "ses" in iz else None
            return self.cevap(200, {"ad": AD, "eylemler": l, "ses": ses, "izinler": sorted(iz)})
        if self.command != "POST" or yol not in ("/kumanda/calistir", "/kumanda/vazgec", "/kumanda/ses"):
            return self.cevap(404, {"hata": "yok"})
        eid, islem = str(j.get("id", "")), str(j.get("islem", ""))
        gerek = {"/kumanda/calistir": guven.izin_adi(eid), "/kumanda/vazgec": "guc", "/kumanda/ses": "ses"}[yol]
        if (yol == "/kumanda/calistir" and not eid) or gerek not in iz:
            return self.cevap(403, {"hata": "izin"})
        if yol == "/kumanda/ses" and islem not in ("+", "-", "sessiz"):
            return self.cevap(400, {"hata": "islem"})
        g = {"/kumanda/calistir": {"id": eid, "kuru": False}, "/kumanda/vazgec": {}, "/kumanda/ses": {"islem": islem}}[yol]
        s, r = guven.kumanda_istek("/yerel/" + yol.rsplit("/", 1)[1], g, sn=2.0, cihaz_ad=c["ad"])
        self.cevap(*(kapali if s == 0 else (s, r)))

    def do_GET(self):
        yol = self.path.split("?")[0]
        if self.telefon_ucu(yol):
            return
        if not (yol in ("/durum", "/incelemeler", "/profil", "/isler", "/ozet", "/canli") or yol.startswith("/kare/")):
            return self.cevap(404, {"ok": False})
        if not self.eslesti():
            return
        if yol == "/durum":
            self.cevap(200, {"ad": AD})
        elif yol == "/canli":
            self.cevap(200, canli())
        elif yol == "/incelemeler":
            self.cevap(200, {"incelemeler": [i for i in incelemeler() if not i["gizli"]], "hatalar": hatalar()})
        elif yol == "/profil":
            self.cevap(200, profil())
        elif yol == "/isler":
            self.cevap(200, {"projeler": projeler(), "isler": isler()})
        elif yol == "/ozet":
            self.cevap(200, son_ozet())
        else:
            m = re.fullmatch(r"/kare/(\d{8}-\d{6})/([1-9]|10)", yol)
            f = ILHAM / m.group(1) / f"kare{m.group(2)}.jpg" if m else None
            if f and f.exists():
                self.cevap(200, f.read_bytes(), "image/jpeg")
            else:
                self.cevap(404, {"ok": False})

    def do_HEAD(self):
        """Kaldığı yerden yükleme: HEAD /oge/<id> → X-Alinan: PC'deki bayt (öğe tamamsa -1)."""
        if self.telefon_ucu(self.path.split("?")[0]):
            return
        m = re.fullmatch(r"/oge/([A-Za-z0-9-]{1,64})", self.path.split("?")[0])
        if not m:
            return self.cevap(404, b"", "text/plain")
        if not self.eslesti():
            return
        oid, yarim = m.group(1), GELEN / m.group(1) / "veri.yarim"
        alinan = -1 if oge_tamam(oid) else (yarim.stat().st_size if yarim.exists() else 0)
        self.send_response(200)
        self.send_header("X-Alinan", str(alinan))
        self.send_header("Content-Length", "0")
        self.end_headers()

    def do_POST(self):
        if DENEME and self.path == "/deneme/js" and self.yerel():  # yalnız deneme kipi + bu PC: test betiği pencereyi sürer
            uzun = int(self.headers.get("Content-Length") or 0)
            kod = self.rfile.read(uzun).decode("utf-8") if 0 < uzun <= 20000 else ""
            return self.cevap(200, {"sonuc": KABUK.js(kod) if kod else None})
        if self.telefon_ucu(self.path.split("?")[0]):
            return
        if self.path == "/is":
            return self.is_al()
        if self.path == "/geri":
            return self.geri_al()
        if self.path in ("/sira", "/inceleme", "/hata", "/soru", "/goruldu", "/kalp"):
            return self.json_uc()
        if self.path != "/oge":
            return self.cevap(404, {"ok": False})
        if self.eslesti():
            self.sinirli(self.oge_al)

    def oge_al(self):
        oid = re.sub(r"[^A-Za-z0-9-]", "", self.headers.get("X-Id") or "")
        tur = self.headers.get("X-Tur")
        try:
            uzun = int(self.headers.get("Content-Length"))
        except (TypeError, ValueError):
            return self.cevap(411, {"ok": False})
        if not oid or tur not in ("link", "foto", "video"):
            return self.cevap(400, {"ok": False})
        if uzun > SINIR:
            return self.cevap(413, {"ok": False})
        try:
            bas = int(self.headers.get("X-Baslangic") or 0)
        except ValueError:
            bas = -1
        if bas < 0 or bas + uzun > SINIR:
            return self.cevap(400 if bas < 0 else 413, {"ok": False})
        dizin = GELEN / oid
        yarim = dizin / "veri.yarim"
        with KILIT:
            var = oge_tamam(oid)
            mesgul = oid in YUKLENEN
            mevcut = yarim.stat().st_size if yarim.exists() else 0
            uymaz = bas > mevcut
            if not (var or mesgul or uymaz):
                dizin.mkdir(parents=True, exist_ok=True)
                YUKLENEN.add(oid)
        if var or mesgul or uymaz:  # tekrar gelen öğe 200; aynı öğe başka bağlantıda yükleniyor ya da boşluk kalır: 409 + alınan bayt
            kalan = uzun
            while kalan > 0:
                parca = self.rfile.read(min(1 << 20, kalan))
                if not parca:
                    break
                kalan -= len(parca)
            if var:
                return self.cevap(200, {"ok": True})
            return self.cevap(409, {"ok": False, "alinan": mevcut})
        try:
            try:
                kalan = uzun
                with yarim.open("r+b" if yarim.exists() else "wb") as f:
                    f.truncate(bas)
                    f.seek(bas)
                    while kalan > 0:
                        parca = self.rfile.read(min(1 << 20, kalan))
                        if not parca:
                            raise ConnectionError("yükleme yarıda kesildi")
                        f.write(parca)
                        kalan -= len(parca)
            except Exception:
                if not yarim.exists() or yarim.stat().st_size == 0:  # devam edilecek bir şey yok
                    shutil.rmtree(dizin, ignore_errors=True)
                raise  # yarım dosya kalır: telefon HEAD /oge/<id> ile alınan baytı öğrenip X-Baslangic ile sürer
            yarim.replace(dizin / "veri")
            meta = {"id": oid, "tur": tur, "ad": unquote(self.headers.get("X-Ad") or ""),
                    "istek": unquote(self.headers.get("X-Not") or "").strip()[:500]}
            meta["kaynak"] = kaynak_belirle(self.headers.get("X-Kaynak"), self.yerel(), self.headers.get("Origin") if self.eklenti() else None)
            try:
                toplam = max(0, min(int(self.headers.get("X-Toplam") or 0), 500))
            except ValueError:
                toplam = 0
            ad = meta["ad"] or (linki_coz((dizin / "veri").read_text(encoding="utf-8", errors="replace")) or "" if tur == "link" else "")
            meta["parti"] = parti_kaydet(oid, tur, ad, meta["kaynak"], re.sub(r"[^A-Za-z0-9-]", "", self.headers.get("X-Parti") or "")[:64],
                                         toplam)
            (dizin / "meta.json").write_text(json.dumps(meta, ensure_ascii=False), encoding="utf-8")  # meta = tamam işareti
            SIRA.put(dizin)
            kayit("geldi:", tur, meta["ad"])
            self.cevap(200, {"ok": True})
        finally:  # rezervasyon: meta.json yazılıp öğe sıraya girene (ya da hata) kadar tutulur
            with KILIT:
                YUKLENEN.discard(oid)

    def is_al(self):
        if not self.eslesti():
            return
        try:
            uzun = int(self.headers.get("Content-Length") or 0)
            g = json.loads(self.rfile.read(uzun).decode("utf-8")) if 0 < uzun <= 10000 else {}
        except (ValueError, UnicodeDecodeError):
            g = {}
        iid = is_ekle(str(g.get("proje", "")), str(g.get("metin", "")), str(g.get("inceleme", "")))
        self.cevap(200 if iid else 400, {"ok": bool(iid), "id": iid})

    def geri_al(self):
        """Telefondaki tek dokunuş: {"id": "<inceleme>", "tur": "ilham|yarar|yanlis|"}."""
        if not self.eslesti():
            return
        try:
            uzun = int(self.headers.get("Content-Length") or 0)
            g = json.loads(self.rfile.read(uzun).decode("utf-8")) if 0 < uzun <= 2000 else {}
        except (ValueError, UnicodeDecodeError):
            g = {}
        ok = geri_bildirim(str(g.get("id", "")), str(g.get("tur", "")))
        self.cevap(200 if ok else 400, {"ok": ok})

    def json_uc(self):
        """v10 JSON uçları: /sira /inceleme /hata /soru /goruldu (X-Cihaz ya da yerel), /kalp (yalnız yerel)."""
        if self.path == "/kalp":
            if not self.yerel():
                return self.cevap(403, {"ok": False})
            EKLENTI["zaman"] = time.time()
            return self.cevap(200, {"ok": True, "acik": DINLEYICI.acik})
        if not self.eslesti():
            return
        try:
            uzun = int(self.headers.get("Content-Length") or 0)
            g = json.loads(self.rfile.read(uzun).decode("utf-8")) if 0 < uzun <= 20000 else {}
        except (ValueError, UnicodeDecodeError):
            g = {}
        if not isinstance(g, dict):
            g = {}
        iid, e = str(g.get("id", "")), str(g.get("eylem", ""))
        if self.path == "/soru":
            y = soru(iid, str(g.get("soru", "")))
            return self.cevap(200 if y["ok"] else 400, y)
        if self.path == "/sira":
            ok = sira_yonet(e, str(g.get("oid", "")))
        elif self.path == "/goruldu":
            ok = goruldu(g.get("idler") if isinstance(g.get("idler"), list) else None, bool(g.get("hepsi")))
        elif self.path == "/hata":
            ok = {"tekrar": hata_tekrar, "sil": hata_sil}.get(e, lambda _: False)(iid)
        else:  # /inceleme
            ok = {"sil": inceleme_sil, "gizle": gizle, "goster": lambda i: gizle(i, False), "tam": tam_incele,
                  "yeniden": yeniden_incele}.get(e, lambda _: False)(iid)
        self.cevap(200 if ok else 400, {"ok": bool(ok)})

    def log_message(self, *a):
        pass


def yerel_ipler() -> list[str]:
    ipler = {i[4][0] for i in socket.getaddrinfo(socket.gethostname(), None, socket.AF_INET)}
    ana = None
    try:  # varsayılan rota arayüzünün IP'si
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
            s.connect(("192.0.2.1", 9))
            ana = s.getsockname()[0]
            ipler.add(ana)
    except OSError:
        pass
    # Aynı ağa iki arayüzle bağlıysak (iPhone hem erişim noktası hem USB kablo: 172.20.10.5 + .7) yalnız varsayılan
    # rotanınki duyurulur; ötekine gelen isteğin yanıtı yanlış arayüzden çıkıp kayboluyor, telefon ona takılı kalıyordu.
    if ana:
        ag = ana.rsplit(".", 1)[0] + "."
        ipler = {i for i in ipler if i == ana or not i.startswith(ag)}
    return sorted(i for i in ipler if not i.startswith(("127.", "169.254.")))


class TekSunucu(ThreadingHTTPServer):
    """Windows'ta SO_REUSEADDR ikinci bir Göz'ün de aynı porta bağlanmasına izin veriyor; port yalnız bizim olsun.
    Aynı anda en çok 64 bağlantı (doğrulanmamışlar dahil); fazlası hemen kapatılır."""
    allow_reuse_address = False
    yerel = False

    def __init__(self, *a, **k):
        self.yer = threading.BoundedSemaphore(64)
        super().__init__(*a, **k)

    def server_bind(self):
        if hasattr(socket, "SO_EXCLUSIVEADDRUSE"):
            self.socket.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
        super().server_bind()

    def process_request(self, request, client_address):
        if not self.yer.acquire(blocking=False):
            return self.shutdown_request(request)
        try:
            super().process_request(request, client_address)
        except BaseException:
            self.yer.release()
            raise

    def process_request_thread(self, request, client_address):
        try:
            super().process_request_thread(request, client_address)
        finally:
            self.yer.release()


class YerelSunucu(TekSunucu):
    yerel = True


class IcSunucu(TekSunucu):
    """Moorline.exe altında: ağı (TLS + yerel) Rust dinler, doğrulayıp buraya aktarır (127.0.0.1:<rastgele>, X-Ic-Jeton)."""
    ic = True

    def __init__(self):
        self.jeton = secrets.token_hex(32)
        super().__init__(("127.0.0.1", 0), Isleyici)


IC: dict = {}  # yan.py doldurur: {"sor": f} — Rust'a istek (masaustu/src/main.rs "sunucu")


class TlsSunucu(TekSunucu):
    """El sıkışma kabul döngüsünde değil iş parçacığında (takılan istemci kabulü durdurmaz), 10 sn sınırla."""

    def __init__(self, adres, isleyici, baglam):
        self.baglam = baglam
        super().__init__(adres, isleyici)

    def finish_request(self, request, client_address):
        request.settimeout(10)
        try:
            s = self.baglam.wrap_socket(request, server_side=True)
        except (OSError, ValueError):  # düz HTTP, zaman aşımı, bozuk el sıkışma: yanıtsız kapanır
            return
        try:
            self.RequestHandlerClass(s, client_address, self)
        finally:
            try:
                s.close()
            except OSError:
                pass


class Dinleyici:
    """Açık/kapalı anahtarı: HTTP sunucusu + Bonjour duyurusu birlikte açılır, birlikte tamamen kapanır."""

    def __init__(self):
        self.sunucu, self.yerel, self.dur, self.ipler, self.hata = None, None, threading.Event(), [], ""

    @property
    def acik(self) -> bool:
        return self.sunucu is not None

    def ac(self):
        if self.sunucu:
            return
        if IC:  # Moorline.exe: portları o açar (kapalıysa hata metni ondan)
            s = IcSunucu()
            r = IC["sor"]({"t": "sunucu", "ac": True, "port": PORT, "yerel_port": YEREL_PORT, "deneme": DENEME, "ad": AD,
                           "ic_port": s.server_address[1], "ic_jeton": s.jeton}) or {"hata": "Moorline yanıt vermedi"}
            if r.get("hata"):
                s.server_close()
                self.hata = r["hata"]
                kayit("açılamadı:", self.hata)
                return
            self.sunucu, self.yerel = s, None
        else:
            try:
                self._ac()
            except OSError:
                return
        self.hata, self.dur = "", threading.Event()
        for s in (self.sunucu, self.yerel):
            if s:
                threading.Thread(target=s.serve_forever, daemon=True).start()
        if PORT == 8787 and not IC:  # deneme portunda (GOZ_PORT) Bonjour yok; Moorline.exe'de duyuruyu Rust yapar
            threading.Thread(target=self.duyur, args=(self.dur,), daemon=True).start()
        kayit(f"dinliyor: {PORT}")

    def _ac(self):
        try:
            # deneme kipinde yalnız bu PC: ağ açılmaz, güvenlik duvarı izin penceresi çıkmaz
            self.sunucu = TlsSunucu(("127.0.0.1" if DENEME else "0.0.0.0", PORT), Isleyici, guven.baglam())
            self.yerel = YerelSunucu(("127.0.0.1", YEREL_PORT), Isleyici)
        except OSError as e:
            if self.sunucu:
                self.sunucu.server_close()
            self.sunucu = None
            self.hata = f"{PORT}/{YEREL_PORT} kullanımda: {e}"
            kayit("açılamadı:", self.hata)
            raise

    def kapat(self):
        if not self.sunucu:
            return
        self.dur.set()
        if IC:
            IC["sor"]({"t": "sunucu", "ac": False})
        for s in (self.sunucu, self.yerel):
            if s:
                s.shutdown()
                s.server_close()
        self.sunucu, self.yerel, self.ipler = None, None, []
        kayit("kapandı")

    def duyur(self, dur: threading.Event):
        """Bonjour: IP listesi değişince duyuruyu yeniler (30 sn'de bir kontrol); dur gelince kaydı siler."""
        from zeroconf import ServiceInfo, Zeroconf
        zc, onceki = None, None
        # Ayrı ana ad: Windows kendi <pc>.local kaydını TÜM arayüz adresleriyle (USB 172.20.10.5, 169.254.x) yanıtlıyor;
        # aynı adı kullanınca süzülmüş liste onunla birleşiyor, süzme işe yaramıyordu.
        host = re.sub(r"[^A-Za-z0-9-]", "-", AD) + "-helm"

        try:
            while not dur.is_set():
                try:
                    durum = ipler = yerel_ipler()
                    if ipler and durum != onceki:
                        # Arayüz takılıp çıkınca eski Zeroconf soketleri bayat kalıyor: baştan kur.
                        if zc:
                            zc.unregister_all_services()
                            zc.close()
                        zc = Zeroconf()
                        adres = [socket.inet_aton(i) for i in ipler]
                        zc.register_service(ServiceInfo("_goz._tcp.local.", f"Göz {AD}._goz._tcp.local.", port=PORT,
                                                        addresses=adres, server=f"{host}.local."), allow_name_change=True)
                        onceki, self.ipler = durum, ipler
                        kayit("duyuru:", ", ".join(ipler))
                except Exception as e:
                    kayit("duyuru hatası:", e)
                dur.wait(10)
        finally:
            if zc:
                zc.unregister_all_services()
                zc.close()


DINLEYICI = Dinleyici()


def eslesme_istek(c: dict):
    """Telefon QR'ı okuttu: hangi sayfa açıksa onay kartı hemen açılır (yoklama beklenmez); pencere arkadaysa
    öne gelir, görev çubuğu yanıp söner ve Windows bildirimi düşer."""
    if not KABUK.pencere:
        return
    try:
        KABUK.js("window.Helm&&Helm.cihazIstek&&Helm.cihazIstek()")
        if not KABUK.one():
            KABUK.goster()
            KABUK.yanip(6)
            windows_bildirim(f"{c['ad']} · {c['ip']}", "Telefon bağlanmak istiyor")
    except Exception as e:
        kayit("eşleşme isteği bildirimi:", e)


guven.ISTEK.append(eslesme_istek)


class Kopru:
    """Göz sayfasının arka ucu: arayuz.html -> window.pywebview.api.goz.<ad>(). Kabuk sözleşmesi: durum(), kapat()."""

    def durum(self) -> dict:
        return {"acik": DINLEYICI.acik, "ad": AD, "port": PORT,
                "ipler": DINLEYICI.ipler or (yerel_ipler() if DINLEYICI.acik else []),
                **self.cihaz_durum(), "yerel_port": YEREL_PORT,
                # "alt" (Popen kümesi) JSON'a çevrilemez: giderse durum() düşer, pencere son halinde donar
                "islenenler": [{k: v for k, v in dict(x).items() if k != "alt"} for x in list(CALISAN.values())], "hata": DINLEYICI.hata,
                "son_hata": SON_HATA.get("metin", ""), "dogrulama": DOGRULA_SAY[0],
                "sira": SIRA.qsize(), "olaylar": OLAYLAR[-40:], "bekleyenler": bekleyenler(),
                "ayar": {k: v for k, v in ayar_oku().items() if k in ("sekme", "tema")},
                "kurulum": "ad" not in ayar_oku(),  # ilk açılış: arayüz kurulum kartını gösterir
                "tema": os.environ.get("GOZ_TEMA", ""), "api": API_DURUM["hata"], "anahtar_kalan": ANAHTAR["kalan"],
                "tasarruf": {"acik": tasarruf_acik(), "oto": False, "neden": "", "elle": tasarruf_acik()},  # GOZ_TEMA=acik|koyu: sistemi ez (ekran denetimi için)
                **self.durum_v10()}

    def durum_v10(self) -> dict:
        l = parti_islem(lambda l, s: None)
        z = EKLENTI["zaman"]
        if time.time() - AY_ONBELLEK[0] > 30:  # ilham/ taraması saniyede bir olmasın
            AY_ONBELLEK[:] = [time.time(), ilham_sayimi()[1]]
        # pencere film şeridini çizer: son parti öğeleriyle birlikte gelir
        return {"bildirimler": list(BILDIRIMLER), "parti": son_parti(l), "duraklatildi": not DEVAM.is_set(),
                "eklenti": {"bagli": bool(z and time.time() - z < 180), "zaman": z}, "kaldigi_yer": KALDIGI[0],
                "ay_maliyet": round(AY_ONBELLEK[1], 2)}

    def bildirim_al(self, bid: str) -> bool:
        BILDIRIMLER[:] = [b for b in BILDIRIMLER if b["id"] != bid]
        return True

    def canli(self) -> dict:
        return canli()

    def partiler(self) -> list[dict]:
        return partiler_son()

    def sira_eylem(self, eylem: str, oid: str = "") -> bool:
        return sira_yonet(eylem, oid)

    def goruldu(self, idler=None, hepsi: bool = False) -> bool:
        return goruldu(idler, hepsi)

    def soru(self, iid: str, metin: str) -> dict:
        return soru(iid, metin)

    def kapat(self):  # Helm kapanırken (kabuk en çok 3 sn bekler): sunucu, duyuru ve alt süreçler
        DINLEYICI.kapat()
        for p in list(ALT):
            agac_oldur(p)

    def mesgul(self) -> int:
        return mesgul()

    def anahtar(self, acik: bool) -> dict:
        DINLEYICI.ac() if acik else DINLEYICI.kapat()
        return self.durum()

    # --- cihazlar (docs/PROTOCOL-V2.md): eşleşme yalnız buradan açılır, yeni cihaz burada onaylanır ---
    def cihaz_durum(self) -> dict:
        """Kabuğun Cihazlar katmanı (başlık çipi, onay kartı, panel) her sayfada bunu yoklar: hafif, ağ yok."""
        return {"eslesme": guven.eslesme_ozet(), "cihazlar": guven.cihazlar(), "eslestirme": guven.eslestirme_durum()}

    def eslestirme_ac(self) -> dict:
        """QR: {metin, svg, kalan}. Ağ kapalıysa açılır (telefon bağlanabilsin)."""
        DINLEYICI.ac()
        return guven.eslestirme_ac(PORT, DINLEYICI.ipler or yerel_ipler(), AD)

    def eslestirme_kapat(self) -> dict:
        guven.eslestirme_kapat()
        return self.durum()

    def cihaz_onayla(self, cid: str) -> dict:
        guven.onayla(str(cid))
        return self.durum()

    def cihaz_kaldir(self, cid: str) -> dict:
        guven.iptal(str(cid))
        return self.durum()

    def cihaz_izin(self, cid: str, ad: str, acik: bool) -> dict:
        guven.izin(str(cid), str(ad), bool(acik))
        return self.durum()

    def eklenti_jetonu(self) -> bool:
        """Tarayıcı eklentisinin yerel jetonu panoya (eklenti menüsüne yapıştırılır)."""
        return panoya(guven.yerel_jeton())

    def incelemeler(self) -> list[dict]:
        return incelemeler()

    def link_ekle(self, metin: str) -> bool:
        return link_ekle(metin)

    def pano(self) -> str:  # pywebview sağ tık menüsünü kapatıyor; link kutusunda sağ tık buradan yapıştırır
        return calistir(["powershell", "-NoProfile", "-Command", "Get-Clipboard"], timeout=5).stdout.strip()

    def tam_incele(self, iid: str) -> bool:
        return tam_incele(iid)

    def isler(self) -> dict:
        return {"projeler": projeler(), "isler": isler()}

    def hatalar(self) -> list[dict]:
        return hatalar()

    def hata_sil(self, iid: str) -> bool:
        return hata_sil(iid)

    def hata_tekrar(self, iid: str) -> bool:
        return hata_tekrar(iid)

    def geri_bildirim(self, iid: str, tur: str) -> bool:
        return geri_bildirim(iid, tur)

    def gizle(self, iid: str, gizli: bool = True) -> bool:
        return gizle(iid, gizli)

    def inceleme_sil(self, iid: str) -> bool:
        return inceleme_sil(iid)

    def yeniden_incele(self, iid: str) -> bool:
        return yeniden_incele(iid)

    def iptal(self, oid: str) -> bool:
        return iptal(oid)

    def is_duzenle(self, iid: str, metin: str | None = None, proje: str | None = None) -> bool:
        return is_duzenle(iid, metin, proje)

    def is_sil(self, iid: str) -> bool:
        return is_duzenle(iid, sil=True)

    def panoya(self, metin: str) -> bool:
        # eski notlardaki kaldırılmış "<ad> neden paylaşmış" bölümü panoya da gitmesin
        metin = re.sub(r"(?ms)^(?:\*\*|#+ *)\w+ neden payla.*?(?=^\*\*|^#|\Z)", "", metin or "").rstrip() + "\n"
        return panoya(metin)

    def ayar(self, anahtar: str, deger) -> bool:
        if anahtar in ("sekme", "tema") and isinstance(deger, str) and len(deger) < 20:
            ayar_yaz(**{anahtar: deger})
            return True
        return False

    def klasoru_ac(self):
        ayri_ac(VERI)

    def is_ekle(self, proje: str, metin: str, inceleme: str = "") -> bool:
        return bool(is_ekle(proje, metin, inceleme))

    def is_isaretle(self, iid: str, yapildi: bool) -> bool:
        return is_isaretle(iid, yapildi)

    def ozet(self) -> dict:
        return son_ozet()

    def disari(self, url: str):
        if re.fullmatch(r"https?://[^\s]+", url or ""):
            ayri_ac(url)

    def tasarruf(self, acik: bool) -> dict:
        ayar_yaz(tasarruf=bool(acik))
        kayit("tasarruf:", "açık" if tasarruf_acik() else "kapalı", "(elle)")
        return self.durum()

    def profil(self) -> dict:
        return profil()

    def ac(self, yol: str):
        if re.fullmatch(r"(ilham/\d{8}-\d{6}/not\.md|profil\.md|isler\.md|ozet/\d{4}-\d{2}-\d{2}\.md)", yol):
            ayri_ac(VERI / yol)

    def kisi(self) -> dict:
        return {**kisi(), "anahtar": bool(api_anahtari()), "codex": bool(shutil.which("codex")), "veri": str(VERI)}

    def kisi_yaz(self, alan: dict) -> dict:
        kisi_yaz(alan if isinstance(alan, dict) else {})
        return self.kisi()

    def anahtar_kaydet(self, anahtar: str) -> bool:
        """API anahtarı Windows Kimlik Bilgisi Yöneticisi'ne (keyring gerekir); boş anahtar siler."""
        try:
            import keyring
            if (anahtar or "").strip():
                keyring.set_password(ANAHTAR_HIZMET, "anthropic", anahtar.strip())
            else:
                keyring.delete_password(ANAHTAR_HIZMET, "anthropic")
        except Exception as e:
            kayit("anahtar kaydedilemedi:", type(e).__name__)
            return False
        KREDI_YOK[0] = False
        API_DURUM["hata"] = ""
        return True

    def profil_sifirla(self) -> bool:
        with PROFIL_KILIT:
            PROFIL.unlink(missing_ok=True)
        kayit("profil sıfırlandı")
        return True

    def profil_disa(self) -> str:
        """profil.md + isler.md + özetler + notlar (kareler hariç) tek zip: İndirilenler'e (denemede VERI'ye)."""
        import zipfile
        hedef = (VERI if DENEME else Path.home() / "Downloads") / f"moorline-profil-{time.strftime('%Y%m%d-%H%M%S')}.zip"
        hedef.parent.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(hedef, "w", zipfile.ZIP_DEFLATED) as z:
            for f in [PROFIL, ISLER, *OZET.glob("*.md"), *ILHAM.glob("*/not.md"), *ILHAM.glob("*/kaynak.json")]:
                if f.exists():
                    z.write(f, f.relative_to(VERI).as_posix())
        if not DENEME:
            ayri_ac(hedef.parent)
        return str(hedef)

    def tum_veriyi_sil(self) -> bool:
        """Ayarlarda onaylı: VERI klasörü (ilham, profil, işler, ayar, eşleşme, günlük) tamamen silinir."""
        self.kapat()
        shutil.rmtree(VERI, ignore_errors=True)  # .webview kullanımda: kalanı bir sonraki silmede gider
        for d in (VERI, ILHAM, GELEN):
            d.mkdir(parents=True, exist_ok=True)
        OLAYLAR.clear()
        return True


def baslat():
    """Göz'ün açılışı (kabuk pencereden önce çağırır): yarım temizlik, sıra, işçiler, açılış işleri, dinleyici."""
    ILHAM.mkdir(exist_ok=True)
    GELEN.mkdir(exist_ok=True)
    yarim_temizle()  # önceki oturumdan kalan not.md'siz inceleme klasörleri (henüz işçi yok, işlenen öğeye dokunulmaz)
    KALDIGI[0] = kuyruga_al()
    parti_toparla()
    for _ in range(ISCI):
        threading.Thread(target=isci, daemon=True).start()
    threading.Thread(target=acilis_isleri, daemon=True).start()
    DINLEYICI.ac()


def denetim():
    with tempfile.TemporaryDirectory() as t:
        d = Path(t) / "a"
        d.mkdir()
        (d / "veri").write_text("https://youtube.com/watch?v=A&si=x", encoding="utf-8")
        (d / "meta.json").write_text('{"tur": "link"}', encoding="utf-8")
        assert sirada_mi("https://www.youtube.com/watch?v=A", Path(t)) and not sirada_mi("https://youtube.com/watch?v=B", Path(t))
    assert linki_coz("Bak https://youtube.com/shorts/abc kanca iyi") == "https://youtube.com/shorts/abc"
    assert linki_coz("https://www.instagram.com/reel/X1/).") == "https://www.instagram.com/reel/X1/"
    assert linki_coz("link yok") is None
    assert link_anahtari("https://www.instagram.com/reel/DfB/?exln=a") == link_anahtari("https://instagram.com/reel/DfB?mdxt=b")
    assert link_anahtari("https://youtube.com/watch?v=A&si=x") != link_anahtari("https://youtube.com/watch?v=B")
    b = notu_coz("# x\n\n**Başlık:** Kısa ad\n**Ne:** bir şey.\n\n**Görsel dil:** a\nb\n**Somut fikir:** f")
    assert b == {"baslik": "Kısa ad", "ne": "bir şey.", "gorsel": "a b", "fikir": "f"}, b
    assert notu_coz("# Ne\nbir\n\n# Kanca\nk") == {"ne": "bir", "kanca": "k"}
    assert notu_coz("**Neden tutmuş olabilir:** n")["neden"] == "n"
    yeni = "**Ne anlatıyor:** a\n**Doğru mu:** d\n**İşimize yarar mı:** y\n**Biçim:** b"
    assert notu_coz(yeni) == {"konu": "a", "dogru": "d", "yarar": "y", "bicim": "b"}
    j = guven.yerel_jeton()
    assert yerel_istek(f"127.0.0.1:{YEREL_PORT}", j) and yerel_istek(f"localhost:{YEREL_PORT}", j)
    assert not yerel_istek(f"127.0.0.1:{YEREL_PORT}", j + "x") and not yerel_istek("kotu.site", j)
    assert not yerel_istek(f"127.0.0.1:{YEREL_PORT}", "")
    m = IS_SATIRI.match("- [x] 2026-10-29 · Paketi dene · [inceleme](ilham/20261029-194207/not.md) <!-- a1b2c3d4 -->")
    assert m and m.group(1) == "x" and m.group(3) == "Paketi dene" and m.group(4) == "20261029-194207"
    assert IS_SATIRI.match("- [ ] 2026-10-29 · Elle yazılan iş <!-- 0f0f0f0f -->").group(4) is None
    n = kaynaklari_ekle("**Başlık:** B\n\n**Doğru mu:** Doğrulanmadı.\n\n**İşimize yarar mı:** Y", ["https://a.b"])
    assert "Doğrulanmadı. Kaynaklar: https://a.b\n\n**İşimize" in n, n
    assert dogru_degistir(n, "Yeni.") == "**Başlık:** B\n\n**Doğru mu:** Yeni.\n\n**İşimize yarar mı:** Y"
    assert hata_sinifi("ERROR: [youtube] x: Video unavailable. This video is not available")[0] == "erisilemez"
    assert hata_sinifi("ERROR: [vimeo] 1: The web client only works when logged-in. Use --cookies")[0] == "giris"
    assert hata_sinifi("ERROR: Unsupported URL: https://a.b/c")[0] == "sayfa"
    assert hata_sinifi("ERROR: [x] Unable to download webpage: timed out")[0] == "gecici"
    assert tur_adi({"tur": "link", "url": "https://github.com/a/b", "sayfa": "Repo"}) == "Repo"
    assert kisalt("Bir. " + "x" * 500).endswith("Bir.") and kisalt("a b c", 400) == "a b c"
    assert kisalt("kelime " * 100, 50).endswith("…") and len(kisalt("kelime " * 100, 50)) <= 51
    assert tur_adi({"tur": "link", "url": "https://youtube.com/shorts/x"}) == "Short"
    assert kanal_adi({"url": "https://x.com/a"}, {"title": "Video by tunestechtips"}) == "tunestechtips"
    i = inceleme_istemi()  # şablonda yer tutucu kalmaz, ad/dil ayardan
    assert "{" not in i.split("<not_md>")[0] and kim() in i and dil() in i, i[:200]
    assert kisi()["ai_saglayici"] in SAGLAYICILAR and kisi()["projeler"]
    v10_denetimi()


def v10_denetimi():
    """Parti kuralları, durum sayımı, okunmamış, sıra, kaynak çıkarımı; hepsi geçici klasörde."""
    global PARTILER, ILHAM, GELEN, GUNLUK, ISLENEN
    assert kaynak_belirle(None, False, None) == "telefon" and kaynak_belirle("", True, "chrome-extension://a") == "chrome"
    assert kaynak_belirle(None, True, None) == "pc" and kaynak_belirle("PC", False, None) == "pc"
    assert kaynak_belirle("x", False, None) == "telefon"
    assert parti_mesaji({"hazir": 15, "tekrar": 2, "hata": 1}) == "15 gönderi hazır · 2 tekrar · 1 hata"
    assert parti_mesaji({"hazir": 3, "tekrar": 0, "hata": 0}) == "3 gönderi hazır" and parti_mesaji({"hazir": 0, "tekrar": 0, "hata": 0}) == ""
    eski = (PARTILER, ILHAM, GELEN, list(SURELER), GUNLUK, ISLENEN)
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        PARTILER, ILHAM, GELEN, GUNLUK, ISLENEN = t / "partiler.json", t / "ilham", t / "gelen", t / "gunluk.log", t / "islenen.txt"
        ILHAM.mkdir()
        GELEN.mkdir()
        try:
            # 30 sn kuralı: art arda gelenler tek parti; 30 sn'den eski partiye girmez
            a = parti_kaydet("o1", "link", "https://a.b/1", "chrome")
            assert parti_kaydet("o2", "foto", "f.jpg", "chrome") == a and parti_kaydet("o1", "link", "x", "chrome") == a
            l = partiler_oku()
            assert len(l) == 1 and len(l[0]["ogeler"]) == 2 and l[0]["toplam"] == 2 and not l[0]["bitti"] and l[0]["kaynak"] == "chrome"
            l[0]["son"] -= 100
            PARTILER.write_text(json.dumps(l), encoding="utf-8")
            b = parti_kaydet("o3", "link", "https://a.b/3", "telefon", toplam=3)
            assert b != a and len(partiler_oku()) == 2
            # X-Parti öncelik: 30 sn kuralı yerine geçer; X-Toplam sayacı baştan 0/3; kaynak karışırsa "karisik"
            assert parti_kaydet("o4", "link", "https://a.b/4", "pc", parti_id=a) == a
            assert partiler_oku()[0]["kaynak"] == "karisik" and len(partiler_oku()[0]["ogeler"]) == 3
            p = partiler_oku()[1]
            assert p["toplam"] == 3 and p["say"]["geldi"] == 1 and p["kalan_sn"] is not None
            parti_kaydet("o5", "link", "u5", "telefon", parti_id=b, toplam=3)
            parti_kaydet("o6", "link", "u6", "telefon", parti_id=b, toplam=3)
            # durum sayımı + tekrar öğesi mevcut incelemenin id'sini taşır + parti ancak hepsi bitince biter
            parti_durum("o3", "hazir", "20260101-000001")
            parti_durum("o5", "tekrar", "20250101-000009")
            p = partiler_oku()[1]
            assert p["say"] == {"geldi": 1, "isleniyor": 0, "hazir": 1, "tekrar": 1, "hata": 0, "iptal": 0} and not p["bitti"], p["say"]
            assert next(x for x in p["ogeler"] if x["oid"] == "o5")["inceleme"] == "20250101-000009"
            parti_durum("o6", "inceleniyor")
            assert partiler_oku()[1]["say"]["isleniyor"] == 1
            parti_durum("o6", "hata", sebep="erişilemez")
            p = partiler_oku()[1]
            assert p["bitti"] and p["say"]["hata"] == 1 and p["kalan_sn"] is None and p["bildirildi"]
            assert next(x for x in p["ogeler"] if x["oid"] == "o6")["sebep"] == "erişilemez"
            assert partiler_son()[0]["id"] == b and canli()["parti"]["id"] == b and len(canli()["partiler"]) == 2
            assert "ogeler" not in canli()["partiler"][0]
            # 30'dan fazla parti tutulmaz
            for i in range(35):
                parti_kaydet(f"x{i}", "link", "u", "pc", parti_id=f"P{i}")
            assert len(partiler_oku()) == 30
            # okunmamış: alanı olmayan görülmüş, goruldu=false yeni; /goruldu düşürür
            for ad, k in (("20260101-000001", {"url": "https://a.b/3", "goruldu": False, "kaynak": "telefon", "parti": b}),
                          ("20250101-000009", {"url": "https://a.b/eski"})):
                (ILHAM / ad).mkdir()
                (ILHAM / ad / "not.md").write_text("**Başlık:** B\n", encoding="utf-8")
                (ILHAM / ad / "kaynak.json").write_text(json.dumps(k), encoding="utf-8")
            assert onceden_incelendi("https://www.a.b/eski?igsh=1") == "20250101-000009" and onceden_incelendi("https://a.b/yok") is None
            yeni = {i["id"]: i for i in incelemeler()}
            assert yeni["20260101-000001"]["yeni"] and yeni["20260101-000001"]["parti"] == b and yeni["20260101-000001"]["sorular"] == []
            assert not yeni["20250101-000009"]["yeni"] and yeni["20250101-000009"]["kaynak"] == "telefon"
            assert ilham_sayimi()[0] == 1
            assert goruldu(["20260101-000001"]) and not incelemeler()[0]["yeni"] and ilham_sayimi()[0] == 0
            # açılış temizliği: yalnız adı tarih-saat olan, not.md'siz ve 10 dk'dan eski klasör silinir
            for ad in ("20260102-000001", "20260102-000002", "elle"):
                (ILHAM / ad).mkdir()
            os.utime(ILHAM / "20260102-000001", (1, 1))
            os.utime(ILHAM / "elle", (1, 1))
            assert yarim_temizle() == 1 and not (ILHAM / "20260102-000001").exists()
            assert (ILHAM / "20260102-000002").exists() and (ILHAM / "elle").exists() and (ILHAM / "20260101-000001").exists()
            # sıra: öne al, duraklat/devam
            SIRA.queue.clear()
            for n in "abc":
                (GELEN / n).mkdir()
                SIRA.put(GELEN / n)
            assert sira_yonet("one_al", "c") and SIRA.queue[0].name == "c" and not sira_yonet("one_al", "yok")
            assert sira_yonet("duraklat") and not DEVAM.is_set() and sira_yonet("devam") and DEVAM.is_set()
            assert not sira_yonet("bilinmeyen")
            SIRA.queue.clear()
            # bekleyenler gerçek sıra: öne alınan başta, alanlar korunur
            for n in "abc":
                (GELEN / n / "meta.json").write_text(json.dumps({"id": n, "tur": "foto", "ad": n, "istek": "i"}), encoding="utf-8")
                SIRA.put(GELEN / n)
            sira_yonet("one_al", "c")
            assert [x["id"] for x in bekleyenler()] == ["c", "a", "b"] and bekleyenler()[0]["istek"] == "i"
            # iptal: dosyası silinen girdiler sıradan da çıkar
            r = sira_yonet("iptal", "a")
            assert r and [x.name for x in SIRA.queue] == ["c", "b"], (r, list(SIRA.queue))
            sira_yonet("hepsini_iptal")
            assert SIRA.empty()
            # bozuk şema karantinaya, bozuk JSON yedeğe; geçerli kayıt korunur
            PARTILER.write_text(json.dumps([None, {"id": "x"}]), encoding="utf-8")
            assert partiler_oku() == [] and json.loads(PARTILER.read_text(encoding="utf-8")) == []
            assert len(json.loads((PARTILER.parent / "partiler.bozuk.json").read_text(encoding="utf-8"))) == 2
            PARTILER.write_text("[{", encoding="utf-8")
            assert partiler_oku() == [] and not PARTILER.exists() and (PARTILER.parent / "partiler.bozuk.json").exists()
            assert parti_ozet(canli()["parti"] or {"x": 1}) is not None and canli()["parti"] is None
            # kimliksiz gelen, son öğe alan partiye katılır (P1 t=0, P2 t=40, P1'e t=60, kimliksiz t=80)
            PARTILER.unlink(missing_ok=True)
            parti_kaydet("q1", "link", "u", "pc", parti_id="P1")
            parti_kaydet("q2", "link", "u", "pc", parti_id="P2")
            l = partiler_oku()
            l[0]["son"] -= 10
            l[1]["son"] -= 25
            atomik_yaz(PARTILER, json.dumps(l))
            assert parti_kaydet("q3", "link", "u", "pc") == "P1" and son_parti(partiler_oku())["id"] == "P1"
            # maliyet bileşenleri: inceleme 0.10 + soru 0.01 + doğrulama 0.02 = 0.13
            (ILHAM / "20260105-000001").mkdir()
            kj = ILHAM / "20260105-000001" / "kaynak.json"
            kj.write_text(json.dumps({"maliyet": {"toplam": 0.10}}), encoding="utf-8")
            toplam_guncelle(kj.parent, soru=0.01)
            toplam_guncelle(kj.parent, ana=0.12)
            assert inceleme_maliyeti(kj.parent) == 0.13 and maliyet_onb(kj.parent.name) == 0.13
            toplam_guncelle(kj.parent, soru=0.01)
            assert maliyet_onb(kj.parent.name) == 0.14
        finally:
            DEVAM.set()
            SIRA.queue.clear()
            PARTILER, ILHAM, GELEN = eski[:3]
            SURELER[:] = eski[3]
            GUNLUK, ISLENEN = eski[4], eski[5]


if __name__ == "__main__":  # tek başına Göz: aynı kabuk, yalnız Göz (+ Ayarlar), eski ad ve kimlikle
    denetim()
    sys.modules["goz"] = sys.modules["__main__"]  # kabuk `import goz` ile bu modülü alsın, ikinci kopyayı değil
    import helm
    helm.main(ad="Göz", sayfalar=("goz",), kimlik="moorline.goz")
