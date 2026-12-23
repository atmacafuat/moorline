//! Wake: tek durum sahibi, 1 MiB akışlar, Python wake.py dosya/ağ sözleşmesi.
use crate::{goz, kabuk, sunucu};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{self, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        LazyLock, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::{AppHandle, Manager};

const PARCA: usize = 1 << 20;
const SON: usize = 50;
/// Kopan indirme bu kadar denemeye dek kendiliğinden sıraya döner; sonra "hata" + elle yeniden.
const DENEME_SINIR: u64 = 5;
static SUNUCU: Mutex<Option<sunucu::WakeDinleyici>> = Mutex::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();
static D: LazyLock<Mutex<Durum>> = LazyLock::new(|| Mutex::new(Durum::default()));
static JETON: LazyLock<String> = LazyLock::new(|| sunucu::yeni_id().replace('-', ""));
static SPOOL_K: Mutex<()> = Mutex::new(());
static CEVIR: Mutex<()> = Mutex::new(());
static ONCE: AtomicBool = AtomicBool::new(false);
static HATA: Mutex<String> = Mutex::new(String::new());
static YALNIZ: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Durum {
    giden: Vec<Value>,
    gelen: Vec<Value>,
    kural: HashMap<String, String>,
    son: Vec<String>,
    canli: HashMap<String, Value>,
    biten: HashMap<String, Value>,
    hata: HashMap<String, Value>,
    pencereler: HashMap<String, Kucuk>,
    yoklama: f64,
    sayac: u64,
}
#[derive(Clone, Default)]
struct Kucuk {
    kip: String,
    taslak: Vec<Value>,
    ids: Vec<String>,
    klasor: Option<String>,
    cihaz: String,
    dogrudan: String,
    pil: bool,
    bas: f64,
    bit: f64,
}
fn simdi() -> f64 {
    crate::goz_is::simdi()
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn n(v: &Value) -> u64 {
    v.as_u64().unwrap_or(0)
}
fn id() -> String {
    sunucu::yeni_id().replace('-', "")[..12].into()
}
fn yol(v: &Value) -> PathBuf {
    PathBuf::from(s(&v["yol"]))
}
fn uz(p: &Path) -> String {
    p.extension()
        .map(|x| format!(".{}", x.to_string_lossy().to_lowercase()))
        .unwrap_or_default()
}
fn mbs(b: u64, t: f64) -> f64 {
    (b as f64 / t.max(0.001) / 1e6 * 10.0).round() / 10.0
}
pub fn port() -> u16 {
    std::env::var("WAKE_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| {
            if kabuk::port() == 8787 {
                8791
            } else {
                kabuk::port().saturating_add(2)
            }
        })
}
fn cozum(s: &str) -> String {
    // urllib.parse.unquote: +, &, # ve ham Unicode aynen korunur.
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(a), Some(c)) = (
                (b[i + 1] as char).to_digit(16),
                (b[i + 2] as char).to_digit(16),
            ) {
                out.push((a * 16 + c) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
fn kodla(s: &str) -> String {
    s.as_bytes()
        .iter()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~/".contains(b) {
                (*b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
fn nfc(s: &str) -> String {
    #[link(name = "normaliz")]
    unsafe extern "system" {
        fn NormalizeString(f: i32, s: *const u16, n: i32, d: *mut u16, c: i32) -> i32;
    }
    let b: Vec<u16> = s.encode_utf16().collect();
    let mut o = vec![0u16; b.len() * 3 + 8];
    let n = unsafe {
        NormalizeString(
            1,
            b.as_ptr(),
            b.len() as i32,
            o.as_mut_ptr(),
            o.len() as i32,
        )
    };
    if n > 0 {
        String::from_utf16_lossy(&o[..n as usize])
    } else {
        s.into()
    }
}
pub fn ad_temizle(ad: &str) -> String {
    let ad = nfc(&cozum(ad));
    let ad = ad.rsplit(['\\', '/']).next().unwrap_or("");
    let ad: String = ad
        .chars()
        .map(|c| {
            if c < ' ' || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let ad = ad.trim().trim_end_matches(['.', ' ']);
    let (kok, uz) = ad
        .rfind('.')
        .filter(|i| *i > 0)
        .map_or((ad, ""), |i| (&ad[..i], &ad[i..]));
    let mut kok = if kok.trim_matches(['.', '_', ' ']).is_empty() {
        "dosya".into()
    } else {
        kok.to_string()
    };
    let b = kok.split('.').next().unwrap_or("").to_uppercase();
    if matches!(b.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((b.starts_with("COM") || b.starts_with("LPT"))
            && b.len() == 4
            && matches!(b.as_bytes()[3], b'1'..=b'9'))
    {
        kok.insert(0, '_')
    }
    format!(
        "{}{}",
        kok.chars().take(150).collect::<String>(),
        uz.chars().take(16).collect::<String>()
    )
}
fn alt_klasor(s: &str) -> PathBuf {
    cozum(s)
        .split(['\\', '/'])
        .filter(|p| !p.trim_matches(['.', ' ']).is_empty())
        .take(8)
        .map(ad_temizle)
        .collect()
}
pub fn indirilenler() -> PathBuf {
    if let Some(p) = std::env::var_os("WAKE_KLASOR").filter(|p| !p.is_empty()) {
        return p.into();
    }
    if kabuk::deneme() {
        return kabuk::VERI.join("wake-indirilen");
    }
    crate::wake_sagtik::indirilenler().join("Wake")
}
fn kisa(p: &Path) -> String {
    let home = PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default());
    let mut t = p
        .strip_prefix(&home)
        .unwrap_or(p)
        .to_string_lossy()
        .to_string();
    if let Ok(rel) = p.strip_prefix(&home) {
        if let Some(first) = rel.components().next() {
            let first_path = home.join(first.as_os_str());
            let rest = rel.strip_prefix(first.as_os_str()).unwrap_or(Path::new(""));
            t = crate::wake_sagtik::gorunen_ad(&first_path);
            if !rest.as_os_str().is_empty() {
                t.push('\\');
                t.push_str(&rest.to_string_lossy());
            }
        }
    }
    if p == indirilenler() {
        t = format!(
            "{}\\Wake",
            crate::wake_sagtik::gorunen_ad(p.parent().unwrap_or(p))
        )
    }
    if t.chars().count() > 28 {
        let l: Vec<_> = t.split('\\').collect();
        if l.len() > 2 {
            t = format!("…\\{}", l[l.len() - 2..].join("\\"))
        }
    }
    t
}
fn kaydet(d: &Durum) -> io::Result<()> {
    let v = json!({"giden":d.giden,"gelen":d.gelen,"kural":d.kural,"son":d.son});
    let p = kabuk::VERI.join("wake.json");
    let t = p.with_extension("tmp");
    fs::write(&t, v.to_string())?;
    fs::rename(t, p)
}
fn liste(p: &Path) -> io::Result<Vec<PathBuf>> {
    fn topla(p: &Path, l: &mut Vec<PathBuf>) -> io::Result<()> {
        for e in fs::read_dir(p)? {
            let e = e?;
            let m = e.file_type()?;
            if m.is_symlink() {
                continue;
            }
            if m.is_dir() {
                topla(&e.path(), l)?
            } else if m.is_file() {
                l.push(e.path())
            }
        }
        Ok(())
    }
    let mut l = vec![];
    topla(p, &mut l)?;
    l.sort();
    Ok(l)
}
fn oge(p: &str) -> Option<Value> {
    let p = PathBuf::from(p.trim().trim_matches('"'));
    let m = fs::metadata(&p).ok()?;
    let klasor = m.is_dir();
    if !klasor && !m.is_file() {
        return None;
    }
    let boy = if klasor {
        liste(&p)
            .ok()?
            .iter()
            .map(|p| fs::metadata(p).map_or(0, |m| m.len()))
            .sum()
    } else {
        m.len()
    };
    let ad = format!(
        "{}{}",
        p.file_name().unwrap_or_default().to_string_lossy(),
        if klasor { ".zip" } else { "" }
    );
    let mut v = json!({"yol":p,"ad":ad,"boy":boy});
    if klasor {
        v["klasor"] = json!(true)
    }
    Some(v)
}
fn ekle(d: &mut Durum, yollar: &[Value]) -> Vec<String> {
    let parti = id();
    let mut ids = vec![];
    for y in yollar {
        if let Some(mut o) = oge(s(y)) {
            let i = id();
            o["id"] = json!(i);
            o["parti"] = json!(parti);
            o["durum"] = json!("bekliyor");
            o["zaman"] = json!(simdi());
            o["hiz"] = json!(0);
            ids.push(i);
            d.giden.insert(0, o)
        }
    }
    d.giden.truncate(SON);
    if let Some(o) = d.giden.first().filter(|_| !ids.is_empty()) {
        let m = if ids.len() == 1 { s(&o["ad"]).to_string() } else { format!("{} dosya", ids.len()) };
        crate::telefon::kuyruga("dosya", "Telefona dosya", &m);
    }
    ids
}
/// Elle yeniden deneme: otomatik deneme hakkı da baştan başlar.
fn yeniden_sirala(o: &mut Value) {
    o["durum"] = json!("bekliyor");
    o["neden"] = json!("");
    o["deneme"] = json!(0);
}
fn bul<'a>(d: &'a Durum, i: &str) -> Option<(&'a Value, &'static str)> {
    d.gelen
        .iter()
        .find(|o| s(&o["id"]) == i)
        .map(|o| (o, "gelen"))
        .or_else(|| {
            d.giden
                .iter()
                .find(|o| s(&o["id"]) == i)
                .map(|o| (o, "giden"))
        })
}
fn cihazlar() -> Vec<Value> {
    sunucu::cihazlar()
        .into_iter()
        .filter(|c| c["onayli"] == true)
        .map(|c| json!({"id":c["id"],"ad":c["ad"],"tur":"telefon"}))
        .collect()
}
fn partiler(d: &Durum) -> Vec<Value> {
    let mut p: Vec<Value> = vec![];
    for o in &d.giden {
        let i = s(&o["parti"]);
        if i.is_empty() {
            continue;
        }
        let j = p.iter().position(|p| s(&p["id"]) == i).unwrap_or_else(|| {
            p.push(json!({"id":i,"toplam":0,"biten":0,"boy":0,"giden_bayt":0,"hata":0}));
            p.len() - 1
        });
        let b = n(&o["boy"]);
        let a = d.canli.get(s(&o["id"])).map_or(
            if matches!(s(&o["durum"]), "gitti" | "gidiyor") {
                b
            } else {
                0
            },
            |c| n(&c["alinan"]).min(b),
        );
        for (k, x) in [
            ("toplam", 1),
            ("biten", u64::from(o["durum"] == "gitti")),
            ("boy", b),
            ("giden_bayt", a),
            ("hata", u64::from(o["durum"] == "hata")),
        ] {
            p[j][k] = json!(n(&p[j][k]) + x)
        }
    }
    p
}
fn durum(d: &Durum) -> Value {
    let hata = HATA.lock().unwrap().clone();
    let temiz = |o: &Value| {
        let mut o = o.clone();
        if let Some(o) = o.as_object_mut() {
            for k in ["yol", "klasor", "iptal", "alt"] {
                o.remove(k);
            }
        }
        o
    };
    let gecmis = |l: &Vec<Value>| {
        l.iter()
            .take(30)
            .map(|o| {
                let mut o = o.clone();
                o.as_object_mut().unwrap().remove("yol");
                o
            })
            .collect::<Vec<_>>()
    };
    let canli: Vec<_> = d
        .canli
        .values()
        .map(|c| {
            let mut c = temiz(c);
            c["hiz"] = json!(mbs(
                n(&c["alinan"]),
                simdi() - c["bas"].as_f64().unwrap_or(simdi())
            ));
            c
        })
        .collect();
    json!({"acik":hata.is_empty()&&SUNUCU.lock().unwrap().is_some()&&sunucu::acik(),"hata":hata,"port":port(),"klasor":indirilenler(),"giden":gecmis(&d.giden),"gelen":gecmis(&d.gelen),"canli":canli,"uygulama":simdi()-d.yoklama<8.0,"sagtik":crate::wake_sagtik::var(),"simdi":simdi(),"onizle":format!("http://127.0.0.1:{}/wake/onizle/",port()),"jeton":*JETON,"eslesme":sunucu::eslesme_ozet(),"partiler":partiler(d)})
}
fn tur(p: &Path) -> &'static str {
    match uz(p).as_str() {
        ".jpg" | ".jpeg" | ".png" | ".gif" | ".webp" | ".bmp" | ".heic" | ".heif" | ".svg"
        | ".avif" | ".ico" => "resim",
        ".mp4" | ".webm" | ".mov" | ".m4v" => "video",
        ".mp3" | ".m4a" | ".wav" | ".ogg" | ".aac" | ".flac" | ".opus" => "ses",
        ".pdf" => "pdf",
        ".txt" | ".md" | ".json" | ".csv" | ".log" | ".srt" | ".xml" | ".yml" | ".yaml"
        | ".ini" | ".py" | ".js" | ".ts" | ".css" | ".html" | ".bat" | ".ps1" | ".sh" => "metin",
        _ => "diger",
    }
}
fn onizle(d: &Durum, i: &str) -> Value {
    let Some((o, yon)) = bul(d, i) else {
        return Value::Null;
    };
    let p = yol(o);
    let t = if p.is_file() {
        tur(&p)
    } else if p.is_dir() {
        "diger"
    } else {
        "yok"
    };
    let mut v = json!({"id":i,"yon":yon,"ad":o["ad"],"boy":o["boy"],"zaman":o["zaman"],"hiz":o.get("hiz").cloned().unwrap_or(json!(0)),"yer":kisa(p.parent().unwrap_or(&p)),"tur":t});
    if t == "metin" {
        let mut b = vec![];
        if File::open(&p)
            .and_then(|f| f.take(64 << 10).read_to_end(&mut b))
            .is_ok()
        {
            v["metin"] = json!(String::from_utf8_lossy(&b));
            v["kesik"] = json!(fs::metadata(&p).is_ok_and(|m| m.len() > 64 << 10))
        } else {
            v["tur"] = json!("diger")
        }
    } else if !matches!(t, "diger" | "yok") {
        v["url"] = json!(format!(
            "http://127.0.0.1:{}/wake/onizle/{i}?j={}",
            port(),
            *JETON
        ))
    }
    v
}
fn onbellek(p: &Path, kucuk: bool) -> Option<PathBuf> {
    resim_onbellek(p, kucuk, false)
}
fn kucuk_resim_uygun(p: &Path) -> bool {
    matches!(
        uz(p).as_str(),
        ".jpg" | ".jpeg" | ".png" | ".gif" | ".webp" | ".bmp" | ".heic" | ".heif"
    )
}
fn resim_onbellek(p: &Path, kucuk: bool, onz: bool) -> Option<PathBuf> {
    let kaynak = if kucuk && matches!(uz(p).as_str(), ".heic" | ".heif") {
        onbellek(p, false)?
    } else {
        p.to_path_buf()
    };
    let _k = CEVIR.lock().unwrap();
    let m = fs::metadata(p).ok()?;
    let h = ring::digest::digest(
        &ring::digest::SHA1_FOR_LEGACY_USE_ONLY,
        format!(
            "{}|{}|{}",
            p.display(),
            m.len(),
            m.modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_nanos()
        )
        .as_bytes(),
    );
    let ad: String = h.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    let kok = kabuk::VERI.join("wake-onbellek");
    fs::create_dir_all(&kok).ok()?;
    let out = kok.join(format!(
        "{}-{}.jpg",
        &ad[..20],
        if onz {
            "o"
        } else if kucuk {
            "k"
        } else {
            "b"
        }
    ));
    if out.exists() {
        return Some(out);
    }
    let tmp = out.with_extension("tmp");
    let script = if kucuk {
        include_str!("wake_resim.ps1")
    } else {
        include_str!("../../pc/helm/heic.ps1")
    };
    let ps = kok.join(if kucuk { "resim.ps1" } else { "heic.ps1" });
    fs::write(&ps, script).ok()?;
    let args = vec![
        kabuk::powershell(),
        "-NoProfile".into(),
        "-NonInteractive".into(),
        "-STA".into(),
        "-ExecutionPolicy".into(),
        "Bypass".into(),
        "-File".into(),
        ps.to_string_lossy().into_owned(),
        kaynak.to_string_lossy().into_owned(),
        tmp.to_string_lossy().into_owned(),
        if onz {
            "144"
        } else if kucuk {
            "160"
        } else {
            "2048"
        }
        .into(),
    ];
    let _ = crate::goz_is::calistir(&args, 60);
    if fs::metadata(&tmp).is_ok_and(|m| m.len() > 0) {
        fs::rename(&tmp, &out).ok()?;
    }
    let _ = fs::remove_file(&tmp);
    out.exists().then_some(out)
}
fn onz(p: &Path) -> String {
    use base64::Engine;
    if !matches!(
        uz(p).as_str(),
        ".jpg" | ".jpeg" | ".png" | ".gif" | ".webp" | ".bmp"
    ) || fs::metadata(p).map_or(true, |m| m.len() >= 60 << 20)
    {
        return String::new();
    }
    resim_onbellek(p, true, true)
        .and_then(|p| fs::read(p).ok())
        .map(|b| {
            format!(
                "data:image/jpeg;base64,{}",
                base64::engine::general_purpose::STANDARD.encode(b)
            )
        })
        .unwrap_or_default()
}

fn cevap(w: &mut impl Write, k: u16, v: &Value) {
    let b = v.to_string();
    let _=write!(w,"HTTP/1.1 {k} Wake\r\nConnection: close\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n\r\n{b}",b.len()).and_then(|_|w.flush());
}
fn at(r: &mut impl Read, i: &sunucu::Istek) {
    if let Some(b @ 1..=65536) = i.uzun() {
        let _ = io::copy(&mut r.take(b), &mut io::sink());
    }
}
pub(crate) fn http<S: Read + Write>(r: &mut BufReader<S>, i: &sunucu::Istek, kim: &str) -> bool {
    if !i.yol().starts_with("/wake/") {
        return false;
    }
    // Önizleme yalnız kendi 127.0.0.1 dinleyicisinde; yerel ana uç telefon gibi kullanılamaz.
    if !kim.starts_with("cihaz:") {
        cevap(r.get_mut(), 403, &json!({"ok":false}));
        return true;
    }
    match (i.yontem.as_str(), i.yol()) {
        ("GET", "/wake/durum") => cevap(r.get_mut(), 200, &json!({"ad":sunucu::ad()})),
        ("GET", "/wake/kuyruk") => {
            let mut d = D.lock().unwrap();
            d.yoklama = simdi();
            let l: Vec<_> = d
                .giden
                .iter()
                .rev()
                .filter(|o| {
                    !d.canli.contains_key(s(&o["id"]))
                        && (o["durum"] == "bekliyor"
                            || o["durum"] == "gidiyor"
                                && simdi() - o["bitis"].as_f64().unwrap_or(0.0) > 120.0)
                })
                .map(|o| json!({"id":o["id"],"ad":o["ad"],"boy":o["boy"]}))
                .collect();
            cevap(r.get_mut(), 200, &json!({"ogeler":l}))
        }
        ("POST", "/wake/al") => al(r, i),
        ("GET", p) if p.starts_with("/wake/dosya/") => {
            gonder(r.get_mut(), p.trim_start_matches("/wake/dosya/"))
        }
        ("POST", p) if goz::re(r"^/wake/aldim/[0-9a-f]{12}$").is_match(p) => {
            at(r, i);
            let mut d = D.lock().unwrap();
            let o = d
                .giden
                .iter_mut()
                .find(|o| s(&o["id"]) == p.trim_start_matches("/wake/aldim/"));
            let ok = o.is_some();
            if let Some(o) = o {
                o["durum"] = json!("gitti");
                o["zaman"] = json!(simdi());
            }
            let _ = kaydet(&d);
            cevap(r.get_mut(), if ok { 200 } else { 404 }, &json!({"ok":ok}));
        }
        _ => cevap(r.get_mut(), 404, &json!({"ok":false})),
    }
    bosta();
    true
}
fn yerlestir(p: &Path, ad: &str, k: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(k)?;
    let a = Path::new(ad);
    let stem = a.file_stem().unwrap_or_default().to_string_lossy();
    let ext = a
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    for i in 1..10000 {
        let h = k.join(if i == 1 {
            ad.into()
        } else {
            format!("{stem} ({i}){ext}")
        });
        // MoveFileW, rename'ın Windows'taki üstüne yazma davranışından kaçınır.
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MoveFileW(a: *const u16, b: *const u16) -> i32;
        }
        let a: Vec<_> = p.as_os_str().encode_wide().chain([0]).collect();
        let b: Vec<_> = h.as_os_str().encode_wide().chain([0]).collect();
        if unsafe { MoveFileW(a.as_ptr(), b.as_ptr()) } != 0 {
            return Ok(h);
        }
        let e = io::Error::last_os_error();
        if h.exists() {
            continue;
        }
        if e.raw_os_error() == Some(17) {
            let mut out = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&h)?;
            let result = File::open(p).and_then(|mut f| io::copy(&mut f, &mut out));
            if let Err(e) = result {
                drop(out);
                let _ = fs::remove_file(&h);
                return Err(e);
            }
            fs::remove_file(p)?;
            return Ok(h);
        }
        return Err(e);
    }
    Err(io::Error::other("ad bulunamadı"))
}
use std::os::windows::ffi::OsStrExt;
fn al<S: Read + Write>(r: &mut BufReader<S>, i: &sunucu::Istek) {
    let Some(_slot) = goz::yukleme_al() else {
        cevap(r.get_mut(), 503, &json!({"hata":"mesgul"}));
        return;
    };
    let Some(boy) = i.b("Content-Length").and_then(|v| v.parse::<u64>().ok()) else {
        cevap(r.get_mut(), 411, &json!({"ok":false}));
        return;
    };
    let mut oid: String = i
        .b("X-Id")
        .unwrap_or("")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(64)
        .collect();
    if oid.is_empty() {
        oid = id()
    }
    let ad = ad_temizle(i.b("X-Ad").unwrap_or(""));
    let alt = alt_klasor(i.b("X-Klasor").unwrap_or(""));
    let hedef = {
        let mut d = D.lock().unwrap();
        if let Some(v) = d.biten.get(&oid).cloned() {
            drop(d);
            at(r, i);
            cevap(r.get_mut(), 200, &v);
            return;
        }
        if d.canli.contains_key(&oid) {
            drop(d);
            at(r, i);
            cevap(r.get_mut(), 409, &json!({"ok":false}));
            return;
        }
        d.hata.remove(&oid);
        let k = d
            .pencereler
            .values()
            .find(|p| p.kip == "al")
            .and_then(|p| p.klasor.clone())
            .map(PathBuf::from)
            .or_else(|| {
                d.kural
                    .get(&uz(Path::new(&ad)))
                    .map(PathBuf::from)
                    .filter(|p| p.is_dir())
            })
            .unwrap_or_else(indirilenler);
        d.canli.insert(oid.clone(),json!({"id":oid,"yon":"gelen","ad":ad,"boy":boy,"alinan":0,"bas":simdi(),"klasor":k,"alt":alt}));
        k.join(&alt)
    };
    gelen_basladi(&oid);
    let yarim = hedef.join(format!(".wake-{oid}.yarim"));
    let kok = hedef
        .ancestors()
        .nth(alt.components().count())
        .unwrap_or(&hedef);
    let mut neden = crate::kabuk::m("Bağlantı koptu", "Connection lost");
    let mut status = 400;
    let sonuc = (|| -> io::Result<PathBuf> {
        alt_hedef(kok, &alt)?;
        if crate::wake_sagtik::bos_alan(&hedef)? < boy.saturating_add(64 << 20) {
            neden = "Yer yok";
            status = 507;
            return Err(io::Error::other(neden));
        }
        let mut f = File::create(&yarim)?;
        let mut kalan = boy;
        let mut b = vec![0u8; PARCA];
        while kalan > 0 {
            if D.lock()
                .unwrap()
                .canli
                .get(&oid)
                .is_some_and(|c| c["iptal"] == true)
            {
                neden = "iptal";
                return Err(io::Error::other(neden));
            }
            let cap = (kalan as usize).min(PARCA);
            let n = r.read(&mut b[..cap])?;
            if n == 0 {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            f.write_all(&b[..n])?;
            kalan -= n as u64;
            let oran = {
                let mut d = D.lock().unwrap();
                if let Some(c) = d.canli.get_mut(&oid) {
                    c["alinan"] = json!(boy - kalan)
                }
                gelen_oran(&d)
            };
            crate::toast::ilerleme(TOAST_AL, crate::kabuk::m("Telefondan alınıyor", "Receiving from phone"), &ad, oran);
        }
        drop(f);
        let d = D.lock().unwrap();
        let kok = PathBuf::from(s(&d.canli[&oid]["klasor"]));
        let k = alt_hedef(&kok, &alt)?;
        yerlestir(&yarim, &ad, &k)
    })();
    let mut d = D.lock().unwrap();
    let c = d.canli.remove(&oid).unwrap();
    let son_gelen = !d.canli.values().any(|c| c["yon"] == "gelen");
    match sonuc {
        Ok(p) => {
            let v = json!({"ok":true,"ad":p.file_name().unwrap_or_default().to_string_lossy()});
            d.biten.insert(oid.clone(), v.clone());
            d.gelen.insert(0,json!({"id":oid,"ad":v["ad"],"yol":p,"boy":boy,"zaman":simdi(),"hiz":mbs(boy,simdi()-c["bas"].as_f64().unwrap())}));
            d.gelen.truncate(SON);
            if let Err(e) = kaydet(&d) {
                crate::kayit(&format!("wake: kayıt yazılamadı: {e}"));
            }
            drop(d);
            if son_gelen {
                let dugme = p.parent().map(|k| crate::toast::Dugme::Klasor(k.into()));
                let dugmeler = dugme.into_iter().chain([crate::toast::Dugme::Dosya(p.clone())]).collect();
                crate::toast::bitti(TOAST_AL, crate::kabuk::m("Telefondan alındı", "Received from phone"), s(&v["ad"]), dugmeler);
            }
            cevap(r.get_mut(), 200, &v)
        }
        Err(_) => {
            let _ = fs::remove_file(&yarim);
            bos_altlari_sil(kok, &alt);
            let mut c = c;
            c["neden"] = json!(neden);
            d.hata.insert(oid, c);
            drop(d);
            if son_gelen && neden == "iptal" {
                crate::toast::kaldir(TOAST_AL);
            } else if son_gelen {
                // "Yer yok" arayüzün tanıdığı kod; sayfa kendisi çevirir, toast burada çevrilir
                let neden = if neden == "Yer yok" { crate::kabuk::m("Yer yok", "Not enough space") } else { neden };
                crate::toast::bitti(TOAST_AL, crate::kabuk::m("Aktarım durdu", "Transfer stopped"), &format!("{ad} · {neden}"), vec![]);
            }
            cevap(r.get_mut(), status, &json!({"ok":false}));
        }
    }
}

const TOAST_AL: &str = "wake-al";
/// Süren tüm gelen aktarımların toplam oranı (tek toast hepsini gösterir).
fn gelen_oran(d: &Durum) -> f64 {
    let (a, b) = d.canli.values().filter(|c| c["yon"] == "gelen").fold((0, 0), |(a, b), c| (a + n(&c["alinan"]), b + n(&c["boy"])));
    a as f64 / b.max(1) as f64
}

/// Yalnız boş alt dizinleri alttan sil; köke, dolu dizine ve bağlantılara dokunma.
fn bos_altlari_sil(kok: &Path, alt: &Path) {
    use std::os::windows::fs::MetadataExt;
    if alt
        .components()
        .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return;
    }
    let mut p = kok.to_path_buf();
    let mut dizinler = Vec::new();
    for c in alt.components() {
        p.push(c);
        match fs::symlink_metadata(&p) {
            Ok(m) if m.is_dir() && m.file_attributes() & 0x400 == 0 => dizinler.push(p.clone()),
            _ => break,
        }
    }
    for p in dizinler.into_iter().rev() {
        if fs::remove_dir(p).is_err() {
            break;
        }
    }
}

fn alt_hedef(kok: &Path, alt: &Path) -> io::Result<PathBuf> {
    use std::os::windows::fs::MetadataExt;
    fs::create_dir_all(kok)?;
    let mut p = kok.to_path_buf();
    for c in alt.components() {
        if !matches!(c, std::path::Component::Normal(_)) {
            return Err(io::Error::other("geçersiz klasör"));
        }
        p.push(c);
        match fs::symlink_metadata(&p) {
            Ok(m) if !m.is_dir() || m.file_attributes() & 0x400 != 0 => {
                return Err(io::Error::other("klasör bağlantısı"));
            }
            Ok(_) => (),
            Err(e) if e.kind() == io::ErrorKind::NotFound => fs::create_dir(&p)?,
            Err(e) => return Err(e),
        }
    }
    Ok(p)
}
/// Telefona giden bağlantı: yazma hatası (kopma) yerel dosya hatasından ayrılsın.
struct Soket<'a, W: Write> {
    w: &'a mut W,
    koptu: bool,
}
impl<W: Write> Write for Soket<'_, W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let r = self.w.write(b);
        self.koptu |= match &r {
            Ok(n) => *n == 0 && !b.is_empty(),
            Err(e) => e.kind() != io::ErrorKind::Interrupted,
        };
        r
    }
    fn flush(&mut self) -> io::Result<()> {
        let r = self.w.flush();
        self.koptu |= r.is_err();
        r
    }
}
struct Akis<'a, W: Write> {
    w: &'a mut W,
    oid: String,
    chunk: bool,
}
impl<W: Write> Write for Akis<'_, W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if D.lock()
            .unwrap()
            .canli
            .get(&self.oid)
            .is_none_or(|c| c["iptal"] == true)
        {
            return Err(io::Error::other("iptal"));
        }
        if self.chunk {
            write!(self.w, "{:x}\r\n", b.len())?;
        }
        self.w.write_all(b)?;
        if self.chunk {
            self.w.write_all(b"\r\n")?;
        }
        if let Some(c) = D.lock().unwrap().canli.get_mut(&self.oid) {
            c["alinan"] = json!(n(&c["alinan"]) + b.len() as u64)
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.w.flush()
    }
}
fn zip_ayar(p: &Path) -> io::Result<zip::write::SimpleFileOptions> {
    use chrono::{Datelike, Timelike};
    let m = fs::metadata(p)?;
    let t: chrono::DateTime<chrono::Local> = m.modified()?.into();
    let (y, ay, g, sa, dk, sn) = if t.year() < 1980 {
        (1980, 1, 1, 0, 0, 0)
    } else if t.year() > 2107 {
        (2107, 12, 31, 23, 59, 59)
    } else {
        (
            t.year() as u16,
            t.month() as u8,
            t.day() as u8,
            t.hour() as u8,
            t.minute() as u8,
            t.second() as u8,
        )
    };
    let tarih =
        zip::DateTime::from_date_and_time(y, ay, g, sa, dk, sn).map_err(io::Error::other)?;
    let mut izin = if m.permissions().readonly() {
        0o444
    } else {
        0o666
    };
    if matches!(uz(p).as_str(), ".exe" | ".com" | ".bat" | ".cmd") {
        izin |= 0o111;
    }
    Ok(zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored)
        .last_modified_time(tarih)
        .unix_permissions(izin)
        .large_file(m.len() >= u32::MAX as u64))
}
fn gonder(w: &mut impl Write, oid: &str) {
    let (o, mut f, boy, klasor) = {
        let mut d = D.lock().unwrap();
        let Some(o) = d.giden.iter().find(|o| s(&o["id"]) == oid).cloned() else {
            cevap(w, 404, &json!({"ok":false}));
            return;
        };
        if matches!(s(&o["durum"]), "gitti" | "hata") || d.canli.contains_key(oid) {
            cevap(w, 409, &json!({"ok":false}));
            return;
        }
        let kl = o["klasor"] == true;
        let p = yol(&o);
        let file = if kl { None } else { File::open(&p).ok() };
        if kl && !p.is_dir() || !kl && file.is_none() {
            let o = d.giden.iter_mut().find(|o| s(&o["id"]) == oid).unwrap();
            o["durum"] = json!("hata");
            o["neden"] = json!(if p.exists() {
                crate::kabuk::m("Dosya açılmadı", "Could not open file")
            } else {
                crate::kabuk::m("Dosya yok", "File missing")
            });
            let _ = kaydet(&d);
            cevap(w, 410, &json!({"ok":false}));
            return;
        }
        let boy = if kl {
            n(&o["boy"])
        } else {
            file.as_ref()
                .and_then(|f| f.metadata().ok())
                .map_or(n(&o["boy"]), |m| m.len())
        };
        d.canli.insert(
            oid.into(),
            json!({"id":oid,"yon":"giden","ad":o["ad"],"boy":boy,"alinan":0,"bas":simdi()}),
        );
        let x = d.giden.iter_mut().find(|o| s(&o["id"]) == oid).unwrap();
        x["durum"] = json!("gidiyor");
        x["boy"] = json!(boy);
        (o, file, boy, kl)
    };
    let _uyanik = crate::uyanik::Tut::yeni();
    let mut w = Soket { w, koptu: false };
    let result = (|| -> io::Result<()> {
        write!(
            w,
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Type: {}\r\nX-Ad: {}\r\n",
            if klasor {
                "application/zip"
            } else {
                "application/octet-stream"
            },
            kodla(s(&o["ad"]))
        )?;
        if klasor {
            write!(w, "Transfer-Encoding: chunked\r\n\r\n")?;
            let out = Akis {
                w: &mut w,
                oid: oid.into(),
                chunk: true,
            };
            let mut zip = zip::ZipWriter::new_stream(out);
            let p = yol(&o);
            for f in liste(&p)? {
                let name = PathBuf::from(p.file_name().unwrap_or_default())
                    .join(f.strip_prefix(&p).map_err(io::Error::other)?)
                    .to_string_lossy()
                    .replace('\\', "/");
                zip.start_file(name, zip_ayar(&f)?)?;
                let mut src = File::open(f)?;
                let mut b = vec![0u8; PARCA];
                loop {
                    let n = src.read(&mut b)?;
                    if n == 0 {
                        break;
                    }
                    zip.write_all(&b[..n])?;
                }
            }
            let mut out = zip.finish()?.into_inner();
            out.w.write_all(b"0\r\n\r\n")?;
            out.flush()
        } else {
            write!(w, "Content-Length: {boy}\r\n\r\n")?;
            let mut out = Akis {
                w: &mut w,
                oid: oid.into(),
                chunk: false,
            };
            let mut b = vec![0u8; PARCA];
            let mut count = 0;
            loop {
                let n = f.as_mut().unwrap().read(&mut b)?;
                if n == 0 {
                    break;
                }
                out.write_all(&b[..n])?;
                count += n as u64
            }
            if count != boy {
                return Err(io::Error::other("Dosya değişti"));
            }
            out.flush()
        }
    })();
    let mut d = D.lock().unwrap();
    let c = d.canli.remove(oid).unwrap();
    let iptal = c["iptal"] == true;
    if iptal {
        d.giden.retain(|o| s(&o["id"]) != oid)
    } else if let Some(o) = d.giden.iter_mut().find(|o| s(&o["id"]) == oid) {
        if o["durum"] == "gidiyor" {
            if result.is_ok() {
                o["hiz"] = json!(mbs(n(&c["alinan"]), simdi() - c["bas"].as_f64().unwrap()));
                o["bitis"] = json!(simdi());
            } else {
                let degisti = result
                    .err()
                    .is_some_and(|e| e.to_string() == "Dosya değişti");
                // yalnız kopan bağlantı yeniden denenir; okunamayan dosya hemen hatadır
                let deneme = n(&o["deneme"]) + u64::from(w.koptu);
                o["deneme"] = json!(deneme);
                if w.koptu && deneme < DENEME_SINIR {
                    o["durum"] = json!("bekliyor"); // telefon sonraki yoklamada baştan alır
                } else {
                    o["durum"] = json!("hata");
                    o["neden"] = json!(if degisti {
                        crate::kabuk::m("Dosya değişti", "File changed")
                    } else if !w.koptu {
                        crate::kabuk::m("Dosya açılmadı", "Could not open file")
                    } else {
                        crate::kabuk::m("Bağlantı koptu", "Connection lost")
                    });
                }
            }
        }
    }
    let _ = kaydet(&d);
}

fn oniz_http<S: Read + Write>(r: &mut BufReader<S>, i: &sunucu::Istek) {
    let q = url::Url::parse(&format!("http://localhost{}", i.hedef)).ok();
    let j = q
        .as_ref()
        .and_then(|u| {
            u.query_pairs()
                .find(|(k, _)| k == "j")
                .map(|(_, v)| v.into_owned())
        })
        .unwrap_or_default();
    if j.len() != JETON.len() || !sunucu::esit(j.as_bytes(), JETON.as_bytes()) {
        cevap(r.get_mut(), 403, &json!({"ok":false}));
        return;
    }
    let oid = i.yol().trim_start_matches("/wake/onizle/");
    let p = {
        let d = D.lock().unwrap();
        bul(&d, oid).map(|(o, _)| yol(o))
    };
    let Some(mut p) = p.filter(|p| p.is_file()) else {
        cevap(r.get_mut(), 404, &json!({"ok":false}));
        return;
    };
    let k = q
        .as_ref()
        .is_some_and(|u| u.query_pairs().any(|(k, v)| k == "k" && v == "1"));
    if k && !kucuk_resim_uygun(&p) {
        cevap(r.get_mut(), 404, &json!({"ok":false}));
        return;
    }
    if k || matches!(uz(&p).as_str(), ".heic" | ".heif") {
        let Some(out) = onbellek(&p, k) else {
            cevap(r.get_mut(), 404, &json!({"ok":false}));
            return;
        };
        p = out
    }
    let Ok(mut f) = File::open(&p) else { return };
    let boy = f.metadata().map_or(0, |m| m.len());
    let (mut a, mut b) = (0, boy.saturating_sub(1));
    let mut partial = false;
    if let Some(c) = i
        .b("Range")
        .and_then(|s| goz::re(r"^bytes=(\d*)-(\d*)$").captures(s))
    {
        if !c[1].is_empty() || !c[2].is_empty() {
            partial = true;
            if c[1].is_empty() {
                a = boy.saturating_sub(c[2].parse().unwrap_or(0))
            } else {
                a = c[1].parse().unwrap_or(u64::MAX);
                if !c[2].is_empty() {
                    b = c[2].parse::<u64>().unwrap_or(u64::MAX).min(b)
                }
            }
        }
    }
    if partial && (a > b || boy == 0) {
        cevap(r.get_mut(), 416, &json!({"ok":false}));
        return;
    }
    let len = if boy == 0 { 0 } else { b - a + 1 };
    let w = r.get_mut();
    let _ = (|| -> io::Result<()> {
        write!(
            w,
            "HTTP/1.1 {} OK\r\nConnection: close\r\nContent-Type: {}\r\nContent-Length: {len}\r\nAccept-Ranges: bytes\r\nCache-Control: no-store\r\n",
            if partial { 206 } else { 200 },
            crate::wake_sagtik::mime(&p)
        )?;
        if partial {
            write!(w, "Content-Range: bytes {a}-{b}/{boy}\r\n")?
        }
        write!(w, "\r\n")?;
        f.seek(SeekFrom::Start(a))?;
        io::copy(&mut f.take(len), w)?;
        w.flush()
    })();
}

pub fn baslat(app: &AppHandle) {
    let _ = APP.set(app.clone());
    if ONCE.swap(true, Ordering::SeqCst) {
        return;
    }
    {
        let v = goz::oku(kabuk::VERI.join("wake.json"));
        let mut d = D.lock().unwrap();
        d.giden = v["giden"].as_array().cloned().unwrap_or_default();
        d.giden.truncate(SON);
        d.gelen = v["gelen"].as_array().cloned().unwrap_or_default();
        d.gelen.truncate(SON);
        d.kural = serde_json::from_value(v["kural"].clone()).unwrap_or_default();
        d.son = serde_json::from_value(v["son"].clone()).unwrap_or_default();
        d.son.truncate(4);
        for o in &mut d.giden {
            if o["durum"] == "gidiyor" {
                o["durum"] = json!("bekliyor")
            }
        }
    }
    for e in fs::read_dir(indirilenler()).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.starts_with(".wake-") && n.ends_with(".yarim") {
            let _ = fs::remove_file(e.path());
        }
    }
    match sunucu::wake_dinle(port()) {
        Ok(s) => *SUNUCU.lock().unwrap() = Some(s),
        Err(e) => {
            *HATA.lock().unwrap() = if crate::kabuk::dil() == "en" { format!("{} in use", port()) } else { format!("{} kullanımda", port()) };
            crate::kayit(&format!("wake: açılamadı: {e}"));
        }
    }
    crate::wake_sagtik::bekle(|| {
        spool_isle();
    });
    if !kabuk::deneme() {
        std::thread::spawn(crate::wake_sagtik::yenile);
    }
    YALNIZ.store(
        std::env::args().any(|a| a == "--wake" || a == "--wake-gonder"),
        Ordering::SeqCst,
    );
    spool_isle();
    bosta();
}
pub(crate) fn oniz_istek<S: Read + Write>(r: &mut BufReader<S>, i: &sunucu::Istek) {
    if i.yontem == "GET" && i.yol().starts_with("/wake/onizle/") {
        oniz_http(r, i)
    } else {
        cevap(r.get_mut(), 403, &json!({"ok":false}))
    }
}
pub fn mesgul() -> usize {
    let d = D.lock().unwrap();
    d.canli.len() + d.pencereler.len()
}
fn bosta() {
    if YALNIZ.load(Ordering::SeqCst) && mesgul() == 0 {
        if let Some(a) = APP.get() {
            crate::cik(a)
        }
    }
}
pub fn tam_helm() {
    YALNIZ.store(false, Ordering::SeqCst);
}
pub fn kapandi(ad: &str) {
    D.lock().unwrap().pencereler.remove(ad);
    bosta();
}
pub fn harita() -> Value {
    let mut h = json!({});
    for m in [
        "durum",
        "ekle",
        "sec",
        "bagla",
        "iptal",
        "yeniden",
        "klasor",
        "ac",
        "goster",
        "onizle",
        "kopyala",
        "kaldir",
        "sil",
        "sagtik",
        "mesgul",
        "kapat",
        "gelen_basladi",
        "sagtik_geldi",
    ] {
        h[m] = json!(0)
    }
    h
}
fn k_harita() -> Value {
    let mut h = json!({});
    for m in [
        "durum",
        "gonder",
        "vazgec",
        "yeniden",
        "klasor_sec",
        "kural",
        "dosya_ac",
        "klasor_ac",
        "kucul",
        "buyut",
        "kapat",
    ] {
        h[m] = json!(0)
    }
    h
}

// Küçük pencere metotları da aynı durum kilidini kullanır; diyalog/kabuk kilit dışındadır.
fn k_durum(d: &mut Durum, ad: &str) -> Value {
    let Some(k) = d.pencereler.get(ad).cloned() else {
        return Value::Null;
    };
    let mut l = vec![];
    if k.kip == "gonder" && k.ids.is_empty() {
        for o in &k.taslak {
            l.push(json!({"id":"","ad":o["ad"],"boy":o["boy"],"yol":o["yol"],"alinan":0,"durum":"hazir","klasor":o["klasor"]==true,"onz":""}));
        }
    } else {
        for i in &k.ids {
            let c = d.canli.get(i);
            if k.kip == "gonder" {
                if let Some(o) = d.giden.iter().find(|o| s(&o["id"]) == i) {
                    let hal = if c.is_some() {
                        "gidiyor"
                    } else {
                        match s(&o["durum"]) {
                            "gitti" => "tamam",
                            "gidiyor" => "kaydediliyor",
                            x => x,
                        }
                    };
                    l.push(json!({"id":i,"ad":o["ad"],"boy":o["boy"],"alinan":c.map_or(if matches!(hal,"tamam"|"kaydediliyor"){n(&o["boy"])}else{0},|c|n(&c["alinan"])),"durum":hal,"neden":o.get("neden").unwrap_or(&json!("")),"hiz":c.map_or(o["hiz"].as_f64().unwrap_or(0.0),|c|mbs(n(&c["alinan"]),simdi()-c["bas"].as_f64().unwrap())),"klasor":o["klasor"]==true,"onz":""}));
                }
            } else if let Some(c) = c {
                let mut c = c.clone();
                c["durum"] = json!("iniyor");
                c["hiz"] = json!(mbs(n(&c["alinan"]), simdi() - c["bas"].as_f64().unwrap()));
                c["klasor"] = json!(false);
                c["onz"] = json!("");
                l.push(c)
            } else if let Some(o) = d.gelen.iter().find(|o| s(&o["id"]) == i) {
                let mut o = o.clone();
                o["alinan"] = o["boy"].clone();
                o["durum"] = json!("tamam");
                o["klasor"] = json!(false);
                o["onz"] = json!("");
                l.push(o)
            } else if let Some(e) = d.hata.get(i).filter(|e| e["neden"] != "iptal") {
                let mut e = e.clone();
                e["durum"] = json!("hata");
                e["hiz"] = json!(0);
                e["onz"] = json!("");
                l.push(e)
            }
        }
    }
    let hal = if k.kip == "gonder" && k.ids.is_empty() {
        "hazir"
    } else if l.iter().any(|o| {
        matches!(
            s(&o["durum"]),
            "gidiyor" | "iniyor" | "bekliyor" | "kaydediliyor"
        )
    }) {
        "aktarim"
    } else if l.iter().any(|o| o["durum"] == "hata") {
        "hata"
    } else {
        "bitti"
    };
    if hal == "bitti" && k.bit == 0.0 {
        d.pencereler.get_mut(ad).unwrap().bit = simdi()
    }
    let toplam: u64 = l.iter().map(|o| n(&o["boy"])).sum();
    let biten: u64 = l.iter().map(|o| n(&o["alinan"]).min(n(&o["boy"]))).sum();
    let hiz: f64 = l
        .iter()
        .filter(|o| matches!(s(&o["durum"]), "gidiyor" | "iniyor"))
        .map(|o| o["hiz"].as_f64().unwrap_or(0.0))
        .sum();
    let klasor = k
        .klasor
        .clone()
        .or_else(|| {
            k.ids
                .first()
                .and_then(|i| d.canli.get(i))
                .map(|c| s(&c["klasor"]).into())
                .filter(|s: &String| !s.is_empty())
        })
        .or_else(|| {
            k.ids
                .first()
                .and_then(|i| d.gelen.iter().find(|o| s(&o["id"]) == i))
                .and_then(|o| yol(o).parent().map(|p| p.to_string_lossy().into_owned()))
        })
        .unwrap_or_else(|| indirilenler().to_string_lossy().into_owned());
    let mut uzlar: Vec<_> = l
        .iter()
        .map(|o| uz(Path::new(s(&o["ad"]))))
        .filter(|s| !s.is_empty())
        .collect();
    uzlar.sort();
    uzlar.dedup();
    let cihaz: Vec<_> = cihazlar()
        .into_iter()
        .map(|mut c| {
            c["cevrim"] = json!(simdi() - d.yoklama < 8.0);
            c
        })
        .collect();
    let mut secenek = vec![indirilenler().to_string_lossy().into_owned()];
    for p in &d.son {
        if !secenek.contains(p) {
            secenek.push(p.clone())
        }
    }
    let bit = d.pencereler[ad].bit;
    json!({"kip":k.kip,"hal":hal,"pil":k.pil,"ogeler":l,"toplam":toplam,"biten":biten,"hiz":(hiz*10.0).round()/10.0,"kalan":if hiz>0.0{Some(((toplam-biten)as f64/(hiz*1e6))as u64+1)}else{None},"sure":if k.bas>0.0{(((if bit>0.0{bit}else{simdi()})-k.bas)*10.0).round()/10.0}else{0.0},"cihazlar":cihaz,"alici":cihaz.iter().find(|c|s(&c["id"])==k.cihaz),"dogrudan":!k.dogrudan.is_empty(),"klasor":klasor,"klasor_kisa":kisa(Path::new(&klasor)),"secenek":secenek.iter().map(|p|json!({"yol":p,"ad":kisa(Path::new(p))})).collect::<Vec<_>>(),"turler":uzlar.iter().map(|u|u[1..].to_uppercase()).collect::<Vec<_>>(),"kural":!uzlar.is_empty()&&uzlar.iter().all(|u|d.kural.get(u)==Some(&klasor))})
}
fn k_snapshot(ad: &str) -> Value {
    let v = {
        let mut d = D.lock().unwrap();
        k_durum(&mut d, ad)
    };
    k_oniz(v)
}
fn k_oniz(mut v: Value) -> Value {
    if let Some(l) = v["ogeler"].as_array_mut() {
        for o in l {
            let p = if !s(&o["yol"]).is_empty() {
                Some(yol(o))
            } else {
                let d = D.lock().unwrap();
                bul(&d, s(&o["id"])).map(|(o, _)| yol(o))
            };
            if let Some(p) = p {
                o["onz"] = json!(onz(&p));
            }
            if let Some(m) = o.as_object_mut() {
                for k in ["yol", "bas", "alt", "iptal"] {
                    m.remove(k);
                }
            }
        }
    }
    v
}
fn k_ac(ad: &str) {
    if let Some(a) = APP.get() {
        let k = D.lock().unwrap().pencereler.get(ad).cloned();
        if let Some(k) = k {
            let (w, h) = if k.pil {
                (240, 52)
            } else if k.kip == "al" {
                (360, 420)
            } else {
                (600, 360)
            };
            let al = k.kip == "al" || !k.dogrudan.is_empty();
            let (x, y) = crate::wake_sagtik::yer(al, w, h, None);
            let tema = kabuk::ayar_oku()
                .get("tema")
                .and_then(Value::as_str)
                .unwrap_or("sistem")
                .to_string();
            crate::pencere_ac(
                a,
                &json!({"ad":ad,"baslik":"Wake","url":format!("helm/wake-kucuk.html?kip={}&tema={tema}&dil={}",k.kip,crate::kabuk::dil()),"harita":k_harita(),"w":w,"h":h,"x":x,"y":y,"min":[240,52],"cercevesiz":true,"boyut":false,"ustte":!crate::wake_sagtik::tam_ekran(),"odak":!al,"wake_sessiz":al,"renk":"#0B0C0E"}),
            );
        }
    }
}
fn yeni_k(d: &mut Durum, kip: &str, yollar: &[Value], cihaz: &str) -> String {
    d.sayac += 1;
    let ad = format!("k{}", d.sayac);
    let mut seen = HashSet::new();
    let taslak = yollar
        .iter()
        .filter_map(|p| oge(s(p)))
        .filter(|o| seen.insert(s(&o["yol"]).to_string()))
        .collect();
    d.pencereler.insert(
        ad.clone(),
        Kucuk {
            kip: kip.into(),
            taslak,
            dogrudan: cihaz.into(),
            pil: !cihaz.is_empty(),
            ..Default::default()
        },
    );
    ad
}
fn gelen_basladi(i: &str) {
    let (ad, yeni) = {
        let mut d = D.lock().unwrap();
        let found = d
            .pencereler
            .iter()
            .find(|(_, k)| k.kip == "al")
            .map(|(a, _)| a.clone());
        let yeni = found.is_none();
        let ad = found.unwrap_or_else(|| yeni_k(&mut d, "al", &[], ""));
        let k = d.pencereler.get_mut(&ad).unwrap();
        k.bas = if k.bas == 0.0 { simdi() } else { k.bas };
        k.bit = 0.0;
        if !k.ids.iter().any(|x| x == i) {
            k.ids.push(i.into())
        }
        (ad, yeni)
    };
    if yeni {
        k_ac(&ad)
    }
}
fn vazgec(d: &mut Durum, ids: &[String]) {
    for i in ids {
        if let Some(c) = d.canli.get_mut(i) {
            c["iptal"] = json!(true)
        }
    }
    d.giden.retain(|o| {
        !ids.iter().any(|i| i == s(&o["id"])) || !matches!(s(&o["durum"]), "bekliyor" | "hata")
    });
}
pub fn k_kopru(app: &AppHandle, ad: &str, m: &str, args: &Value) -> Result<Value, String> {
    let k = D
        .lock()
        .unwrap()
        .pencereler
        .get(ad)
        .cloned()
        .ok_or("Wake penceresi yok")?;
    let st = |j: usize| s(&args[j]);
    if m == "kapat" {
        kapandi(ad);
        if let Some(w) = app.get_webview_window(ad) {
            let _ = w.destroy();
        }
        return Ok(json!(true));
    }
    if matches!(m, "kucul" | "buyut") {
        let pil = m == "kucul";
        D.lock().unwrap().pencereler.get_mut(ad).unwrap().pil = pil;
        crate::wake_sagtik::boyut(
            app,
            ad,
            k.kip == "al" || !k.dogrudan.is_empty(),
            if pil {
                (240, 52)
            } else if k.kip == "al" {
                (360, 420)
            } else {
                (600, 360)
            },
        );
        return Ok(json!(true));
    }
    if matches!(m, "dosya_ac" | "klasor_ac") {
        let p = {
            let d = D.lock().unwrap();
            k.ids
                .iter()
                .find_map(|i| d.gelen.iter().find(|o| s(&o["id"]) == i))
                .map(yol)
        };
        if let Some(p) = p.filter(|p| p.exists()) {
            return Ok(json!(crate::wake_sagtik::ac(&p, m == "klasor_ac")));
        }
        if m == "klasor_ac" {
            let v = k_durum(&mut D.lock().unwrap(), ad);
            let p = Path::new(s(&v["klasor"]));
            fs::create_dir_all(p).map_err(|e| e.to_string())?;
            return Ok(json!(crate::wake_sagtik::ac(p, false)));
        }
        return Ok(json!(false));
    }
    let mut selected = st(0).to_string();
    if m == "klasor_sec" && selected.is_empty() {
        let ilk={let mut d=D.lock().unwrap();k_durum(&mut d,ad)["klasor"].clone()};
        let v = crate::diyalog(app, &json!({"ad":ad,"tur":20,"dizin":ilk}));
        selected = s(&v[0]).into();
        if selected.is_empty() {
            return Ok(k_snapshot(ad));
        }
    }
    let mut d = D.lock().unwrap();
    match m {
        "durum" => (),
        "gonder" => {
            let c = if selected.is_empty() {
                cihazlar()
                    .first()
                    .map(|c| s(&c["id"]).to_string())
                    .unwrap_or_default()
            } else {
                selected
            };
            if k.ids.is_empty() && cihazlar().iter().any(|v| s(&v["id"]) == c) {
                let ys: Vec<_> = k.taslak.iter().map(|t| t["yol"].clone()).collect();
                let ids = ekle(&mut d, &ys);
                let k = d.pencereler.get_mut(ad).unwrap();
                k.ids = ids;
                k.cihaz = c;
                k.bas = simdi();
            }
        }
        "vazgec" => vazgec(&mut d, &k.ids),
        "yeniden" => {
            for o in &mut d.giden {
                if k.ids.iter().any(|i| i == s(&o["id"])) && o["durum"] == "hata" {
                    yeniden_sirala(o)
                }
            }
            d.pencereler.get_mut(ad).unwrap().bit = 0.0;
        }
        "klasor_sec" => {
            let old = k_durum(&mut d, ad);
            d.pencereler.get_mut(ad).unwrap().klasor = Some(selected.clone());
            for i in &k.ids {
                if let Some(c) = d.canli.get_mut(i) {
                    c["klasor"] = json!(selected)
                } else if let Some(o) = d.gelen.iter_mut().find(|o| s(&o["id"]) == i) {
                    let p = yol(o);
                    if p.exists() && p.parent() != Some(Path::new(&selected)) {
                        match yerlestir(&p, s(&o["ad"]), Path::new(&selected)) {
                            Ok(p) => {
                                o["yol"] = json!(p);
                                o["ad"] =
                                    json!(p.file_name().unwrap_or_default().to_string_lossy());
                            }
                            Err(e) => crate::kayit(&format!("wake: taşınamadı: {e}")),
                        }
                    }
                }
            }
            if Path::new(&selected) != indirilenler() {
                d.son.retain(|p| p != &selected);
                d.son.insert(0, selected.clone());
                d.son.truncate(4)
            }
            if old["kural"] == true {
                for u in old["turler"].as_array().unwrap() {
                    d.kural
                        .insert(format!(".{}", s(u).to_lowercase()), selected.clone());
                }
            }
        }
        "kural" => {
            let v = k_durum(&mut d, ad);
            for u in v["turler"].as_array().unwrap() {
                let u = format!(".{}", s(u).to_lowercase());
                if args[0] == true {
                    d.kural.insert(u, s(&v["klasor"]).into());
                } else {
                    d.kural.remove(&u);
                }
            }
        }
        _ => return Err(format!("Bilinmeyen Wake metodu: {m}")),
    }
    if m != "durum" {
        kaydet(&d).map_err(|e| e.to_string())?
    }
    let v = k_durum(&mut d, ad);
    drop(d);
    Ok(k_oniz(v))
}
pub fn kopru(app: &AppHandle, m: &str, args: &Value) -> Result<Value, String> {
    let st = |j: usize| s(&args[j]);
    if m == "mesgul" {
        return Ok(json!(mesgul()));
    }
    if m == "kapat" {
        kapat();
        return Ok(Value::Null);
    }
    if m == "bagla" {
        return Ok(json!(true));
    }
    if m == "sagtik" {
        crate::wake_sagtik::ayarla(args[0] == true).map_err(|e| e.to_string())?;
        return Ok(json!(crate::wake_sagtik::var()));
    }
    if m == "sagtik_geldi" {
        spool_isle();
        return Ok(Value::Null);
    }
    if m == "gelen_basladi" {
        gelen_basladi(st(0));
        return Ok(Value::Null);
    }
    if m == "sec" {
        let v = crate::diyalog(app, &json!({"ad":"ana","coklu":true}));
        return kopru(app, "ekle", &json!([v]));
    }
    if m == "klasor" {
        let k = indirilenler();
        fs::create_dir_all(&k).map_err(|e| e.to_string())?;
        return Ok(json!(crate::wake_sagtik::ac(&k, false)));
    }
    if matches!(m, "ac" | "goster" | "kopyala" | "sil") {
        let p = {
            let d = D.lock().unwrap();
            bul(&d, st(0))
                .filter(|(_, yon)| m != "sil" || *yon == "gelen")
                .map(|(o, _)| yol(o))
        };
        let Some(p) = p else {
            return Ok(if m == "sil" {
                durum(&D.lock().unwrap())
            } else {
                json!(false)
            });
        };
        if m == "sil" {
            if !p.exists() || crate::wake_sagtik::cop(&p) {
                let mut d = D.lock().unwrap();
                d.gelen.retain(|o| s(&o["id"]) != st(0));
                kaydet(&d).map_err(|e| e.to_string())?;
            }
            return Ok(durum(&D.lock().unwrap()));
        }
        return Ok(json!(
            p.exists()
                && if m == "kopyala" {
                    crate::wake_sagtik::kopyala(&p)
                } else {
                    crate::wake_sagtik::ac(&p, m == "goster")
                }
        ));
    }
    let mut d = D.lock().unwrap();
    match m {
        "durum" => (),
        "onizle" => return Ok(onizle(&d, st(0))),
        "ekle" => {
            ekle(&mut d, args[0].as_array().map_or(&[], |v| v.as_slice()));
        }
        "iptal" => vazgec(&mut d, &[st(0).into()]),
        "yeniden" => {
            if let Some(o) = d
                .giden
                .iter_mut()
                .find(|o| s(&o["id"]) == st(0) && o["durum"] == "hata")
            {
                yeniden_sirala(o);
            }
        }
        "kaldir" => {
            if !d.canli.contains_key(st(0)) {
                d.giden.retain(|o| s(&o["id"]) != st(0));
            }
        }
        _ => return Err(format!("Bilinmeyen Wake metodu: {m}")),
    }
    if m != "durum" {
        kaydet(&d).map_err(|e| e.to_string())?
    }
    Ok(durum(&d))
}
pub fn birak(app: &AppHandle, ad: &str, yollar: &[String]) {
    let v: Vec<_> = yollar.iter().map(|s| json!(s)).collect();
    if ad == "ana" {
        let _ = kopru(app, "ekle", &json!([v]));
    } else {
        let mut d = D.lock().unwrap();
        if let Some(k) = d.pencereler.get_mut(ad) {
            if k.ids.is_empty() {
                let mut seen: HashSet<_> =
                    k.taslak.iter().map(|o| s(&o["yol"]).to_string()).collect();
                for y in yollar {
                    if let Some(o) = oge(y) {
                        if seen.insert(s(&o["yol"]).into()) {
                            k.taslak.push(o)
                        }
                    }
                }
            }
        }
    }
}
pub fn spool_yaz(yollar: &[String], cihaz: &str) -> io::Result<()> {
    let _s = crate::wake_sagtik::spool_kilit()?;
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(kabuk::VERI.join("wake-giden.txt"))?;
    let mut text = String::new();
    for y in yollar {
        if !y.contains(['\r', '\n', '\t']) {
            let p = std::path::absolute(y)?;
            text.push_str(cihaz);
            if !cihaz.is_empty() {
                text.push('\t')
            }
            text.push_str(&p.to_string_lossy());
            text.push('\n');
        }
    }
    f.write_all(text.as_bytes())
}
fn spool_isle() {
    let _s = SPOOL_K.lock().unwrap();
    let Ok(_dosya) = crate::wake_sagtik::spool_kilit() else {
        return;
    };
    let p = kabuk::VERI.join("wake-giden.txt");
    let t = p.with_extension("alindi");
    if !t.exists() && fs::rename(&p, &t).is_err() {
        return;
    }
    let Ok(text) = fs::read_to_string(&t) else {
        return;
    };
    if fs::remove_file(&t).is_err() {
        return;
    }
    let mut seen = HashSet::new();
    let bilinen = cihazlar();
    let mut gruplar: Vec<(String, Vec<Value>)> = vec![];
    for l in text.lines().filter(|s| !s.trim().is_empty()) {
        if !seen.insert(l) {
            continue;
        }
        let (c, y) = l.split_once('\t').unwrap_or(("", l));
        if y.contains('\t') {
            continue;
        }
        let c = if bilinen.iter().any(|v| s(&v["id"]) == c) {
            c
        } else {
            ""
        };
        let n = gruplar.iter().position(|(k, _)| k == c).unwrap_or_else(|| {
            gruplar.push((c.into(), vec![]));
            gruplar.len() - 1
        });
        gruplar[n].1.push(json!(y));
    }
    for (c, ys) in gruplar {
        let (ad, yeni) = {
            let mut d = D.lock().unwrap();
            let eski = d
                .pencereler
                .iter()
                .find(|(_, k)| {
                    if k.kip != "gonder" {
                        return false;
                    }
                    if c.is_empty() {
                        return k.ids.is_empty();
                    }
                    k.dogrudan == c
                        && k.ids.iter().any(|i| {
                            d.giden.iter().any(|o| {
                                s(&o["id"]) == i && matches!(s(&o["durum"]), "bekliyor" | "gidiyor")
                            })
                        })
                })
                .map(|(a, _)| a.clone());
            let yeni = eski.is_none();
            let ad = eski.unwrap_or_else(|| yeni_k(&mut d, "gonder", &ys, &c));
            if !yeni {
                let k = d.pencereler.get_mut(&ad).unwrap();
                let mut seen: HashSet<_> =
                    k.taslak.iter().map(|v| s(&v["yol"]).to_string()).collect();
                for y in &ys {
                    if let Some(o) = oge(s(y)) {
                        if seen.insert(s(&o["yol"]).into()) {
                            k.taslak.push(o)
                        }
                    }
                }
            }
            if !c.is_empty() {
                let ids = ekle(&mut d, &ys);
                let k = d.pencereler.get_mut(&ad).unwrap();
                k.ids.extend(ids);
                k.cihaz = c;
                k.bas = simdi();
            }
            let _ = kaydet(&d);
            (ad, yeni)
        };
        if yeni {
            k_ac(&ad)
        }
    }
}

#[cfg(test)]
mod dene {
    use super::*;
    use std::{
        io::Cursor,
        os::windows::{fs::OpenOptionsExt, process::CommandExt},
        process::Command,
    };
    #[test]
    fn kucuk_resim_yalniz_foto_heic() {
        for uz in ["jpg", "JPEG", "png", "gif", "webp", "bmp", "HEIC", "heif"] {
            assert!(kucuk_resim_uygun(Path::new(&format!("resim.{uz}"))));
        }
        for ad in [
            "resim.svg",
            "resim.avif",
            "resim.ico",
            "film.mp4",
            "belge.pdf",
            "x.txt",
            "x.bin",
            "dosya",
            "x.jpg.exe",
        ] {
            assert!(!kucuk_resim_uygun(Path::new(ad)), "{ad}");
        }
    }
    #[test]
    fn yarim_sonrasi_yalniz_bos_altlar_silinir() {
        let kok = std::env::temp_dir().join(format!("wake-bos-alt-{}", sunucu::yeni_id()));
        fs::create_dir_all(kok.join("Hata/Alt")).unwrap();
        bos_altlari_sil(&kok, Path::new("Hata/Alt"));
        assert!(!kok.join("Hata").exists());
        assert!(kok.is_dir());
        fs::create_dir_all(kok.join("Koru/Bos")).unwrap();
        fs::write(kok.join("Koru/dosya.txt"), b"koru").unwrap();
        bos_altlari_sil(&kok, Path::new("Koru/Bos"));
        assert!(!kok.join("Koru/Bos").exists());
        assert_eq!(fs::read(kok.join("Koru/dosya.txt")).unwrap(), b"koru");
        bos_altlari_sil(&kok, Path::new("Koru/../Koru"));
        bos_altlari_sil(&kok, &kok);
        bos_altlari_sil(&kok, Path::new(""));
        assert!(kok.is_dir() && kok.join("Koru/dosya.txt").is_file());
        fs::create_dir_all(kok.join("Kismi")).unwrap();
        bos_altlari_sil(&kok, Path::new("Kismi/Yok"));
        assert!(!kok.join("Kismi").exists());
        fs::remove_file(kok.join("Koru/dosya.txt")).unwrap();
        bos_altlari_sil(&kok, Path::new("Koru"));
        fs::remove_dir(kok).unwrap();
    }
    struct Hat {
        g: Cursor<Vec<u8>>,
        c: Vec<u8>,
    }
    impl Read for Hat {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            self.g.read(b)
        }
    }
    impl Write for Hat {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.c.extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    /// Bu kadar bayttan sonra kopan bağlantı.
    struct KopukHat(usize);
    impl Write for KopukHat {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            if self.0 == 0 {
                return Err(io::ErrorKind::ConnectionReset.into());
            }
            let n = b.len().min(self.0);
            self.0 -= n;
            Ok(n)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    fn http_al(body: Vec<u8>, headers: Vec<(&str, String)>) -> Vec<u8> {
        let i = sunucu::Istek {
            yontem: "POST".into(),
            hedef: "/wake/al".into(),
            basliklar: headers.into_iter().map(|(k, v)| (k.into(), v)).collect(),
        };
        let mut r = BufReader::new(Hat {
            g: Cursor::new(body),
            c: vec![],
        });
        assert!(http(&mut r, &i, "cihaz:fixture"));
        r.into_inner().c
    }
    fn getir(i: &str) -> Vec<u8> {
        let mut w = vec![];
        gonder(&mut w, i);
        w
    }
    fn govde(b: &[u8]) -> &[u8] {
        let i = b.windows(4).position(|s| s == b"\r\n\r\n").unwrap();
        &b[i + 4..]
    }
    fn aldim(i: &str) {
        let req = sunucu::Istek {
            yontem: "POST".into(),
            hedef: format!("/wake/aldim/{i}"),
            basliklar: vec![],
        };
        let mut r = BufReader::new(Hat {
            g: Cursor::new(vec![]),
            c: vec![],
        });
        assert!(http(&mut r, &req, "cihaz:fixture"));
        assert!(r.into_inner().c.starts_with(b"HTTP/1.1 200"));
    }
    #[test]
    fn dosya_akis_ve_c5() {
        let kok = std::env::temp_dir().join(format!("wake-rust-fixture-{}", sunucu::yeni_id()));
        fs::create_dir_all(&kok).unwrap();
        let out = Command::new(std::env::current_exe().unwrap())
            .args([
                "wake::dene::fixture_alt",
                "--exact",
                "--ignored",
                "--nocapture",
            ])
            .env("MOORLINE_VERI", &kok)
            .env("WAKE_KLASOR", kok.join("Wake"))
            .env("GOZ_DENEME", "1")
            .env("WAKE_FIXTURE", "1")
            .creation_flags(0x08000000)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        fs::remove_dir_all(kok).unwrap();
    }
    #[test]
    #[ignore = "yalnız izole alt süreç, gerçek veriye yazmaz"]
    fn fixture_alt() {
        assert_eq!(std::env::var("WAKE_FIXTURE").as_deref(), Ok("1"));
        for (a, b) in [
            ("..%2F..%2Fx.dll", "x.dll"),
            ("CON.txt", "_CON.txt"),
            ("nul", "_nul"),
            ("", "dosya"),
            ("..", "dosya"),
            ("a:b*?.jpg", "a_b__.jpg"),
            ("e%CC%81.txt", "é.txt"),
            ("a&b#c+ç.txt", "a&b#c+ç.txt"),
        ] {
            assert_eq!(ad_temizle(a), b)
        }
        assert_eq!(alt_klasor("../../a/./b%2F..%2Fc"), PathBuf::from("a/b/c"));
        assert_eq!(alt_klasor("C:\\x"), PathBuf::from("C_/x"));
        let b = vec![73u8; 3 * PARCA + 129];
        let h = vec![
            ("Content-Length", b.len().to_string()),
            ("X-Ad", "ilk.bin".into()),
            ("X-Id", "ilk".into()),
            ("X-Klasor", "Tatil/G%C3%BCn%201".into()),
        ];
        let r = http_al(b.clone(), h.clone());
        assert!(r.starts_with(b"HTTP/1.1 200"));
        let p = indirilenler().join("Tatil/Gün 1/ilk.bin");
        assert_eq!(fs::read(&p).unwrap(), b);
        let r2 = http_al(b.clone(), h);
        assert_eq!(govde(&r), govde(&r2));
        assert!(!p.with_file_name("ilk (2).bin").exists());
        assert_eq!(D.lock().unwrap().gelen.len(), 1);
        let r = http_al(
            vec![1; 8192],
            vec![
                ("Content-Length", "999999".into()),
                ("X-Ad", "kopuk.bin".into()),
                ("X-Id", "kopuk".into()),
                ("X-Klasor", "Hata/Alt".into()),
            ],
        );
        assert!(r.starts_with(b"HTTP/1.1 400"));
        assert!(!indirilenler().join(".wake-kopuk.yarim").exists());
        assert!(!indirilenler().join("Hata/Alt/.wake-kopuk.yarim").exists());
        assert!(!indirilenler().join("Hata").exists());
        assert!(indirilenler().is_dir());
        assert_eq!(D.lock().unwrap().hata["kopuk"]["alinan"], 8192);
        let r = http_al(
            vec![],
            vec![
                ("Content-Length", u64::MAX.to_string()),
                ("X-Ad", "buyuk.bin".into()),
                ("X-Id", "yeryok".into()),
                ("X-Klasor", "YerYok/Alt".into()),
            ],
        );
        assert!(r.starts_with(b"HTTP/1.1 507"));
        assert!(!indirilenler().join("YerYok").exists());
        assert!(indirilenler().is_dir());
        let r = http_al(vec![], vec![("X-Ad", "x".into())]);
        assert!(r.starts_with(b"HTTP/1.1 411"));
        let slot: Vec<_> = (0..4).map(|_| goz::yukleme_al().unwrap()).collect();
        assert!(http_al(vec![], vec![("Content-Length", "0".into())]).starts_with(b"HTTP/1.1 503"));
        drop(slot);
        let kl = kabuk::VERI.join("Klasör");
        fs::create_dir_all(kl.join("Alt")).unwrap();
        fs::write(kl.join("a.txt"), b"merhaba").unwrap();
        fs::OpenOptions::new().write(true).open(kl.join("a.txt"))
            .unwrap()
            .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_580_000_000))
            .unwrap();
        fs::write(kl.join("Alt/b.bin"), &b).unwrap();
        let zi = {
            let mut d = D.lock().unwrap();
            ekle(&mut d, &[json!(kl)])[0].clone()
        };
        let out = getir(&zi);
        assert!(out.starts_with(b"HTTP/1.1 200"));
        assert!(String::from_utf8_lossy(&out[..150]).contains("chunked"));
        let mut ch = govde(&out);
        let mut zip = vec![];
        loop {
            let e = ch.windows(2).position(|b| b == b"\r\n").unwrap();
            let len = usize::from_str_radix(std::str::from_utf8(&ch[..e]).unwrap(), 16).unwrap();
            ch = &ch[e + 2..];
            if len == 0 {
                break;
            }
            zip.extend_from_slice(&ch[..len]);
            ch = &ch[len + 2..];
        }
        let mut z = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
        assert_eq!(z.len(), 2);
        assert_eq!(
            z.by_name("Klasör/a.txt")
                .unwrap()
                .last_modified()
                .unwrap()
                .year(),
            2020
        );
        let mut data = vec![];
        z.by_name("Klasör/Alt/b.bin")
            .unwrap()
            .read_to_end(&mut data)
            .unwrap();
        assert_eq!(data, b);
        assert_eq!(
            z.by_index(0).unwrap().compression(),
            zip::CompressionMethod::Stored
        );
        aldim(&zi);
        let files: Vec<_> = (0..5)
            .map(|i| {
                let p = kabuk::VERI.join(format!("c5-{i}.txt"));
                fs::write(&p, [i; 13]).unwrap();
                json!(p)
            })
            .collect();
        let ids = {
            let mut d = D.lock().unwrap();
            ekle(&mut d, &files)
        };
        let locked = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(Path::new(s(&files[2])))
            .unwrap();
        for (j, i) in ids.iter().enumerate() {
            let out = getir(i);
            if j == 2 {
                assert!(out.starts_with(b"HTTP/1.1 410"))
            } else {
                assert!(out.starts_with(b"HTTP/1.1 200"));
                assert_eq!(govde(&out), &[j as u8; 13]);
                aldim(i);
            }
        }
        {
            let d = D.lock().unwrap();
            let p = partiler(&d).into_iter().find(|p| p["toplam"] == 5).unwrap();
            assert_eq!(p["biten"], 4);
            assert_eq!(p["hata"], 1);
            assert_eq!(p["giden_bayt"], 52);
            assert_eq!(p["boy"], 65);
        }
        drop(locked);
        {
            let mut d = D.lock().unwrap();
            let o = d.giden.iter_mut().find(|o| o["id"] == ids[2]).unwrap();
            assert_eq!(o["durum"], "hata");
            o["durum"] = json!("bekliyor");
        }
        assert!(getir(&ids[2]).starts_with(b"HTTP/1.1 200"));
        aldim(&ids[2]);
        // Kopan indirme kendiliğinden sıraya döner; sınırda "hata", elle yeniden deneme hakkı sıfırlar.
        let p2 = kabuk::VERI.join("kopan.bin");
        fs::write(&p2, &b).unwrap();
        let ki = ekle(&mut D.lock().unwrap(), &[json!(p2)])[0].clone();
        let hal = || bul(&D.lock().unwrap(), &ki).unwrap().0["durum"].clone();
        for tur in 0..2 {
            for i in 1..=DENEME_SINIR {
                gonder(&mut KopukHat(PARCA + 512), &ki);
                assert_eq!(hal(), if i < DENEME_SINIR { "bekliyor" } else { "hata" }, "{tur}/{i}");
            }
            assert!(getir(&ki).starts_with(b"HTTP/1.1 409"));
            yeniden_sirala(D.lock().unwrap().giden.iter_mut().find(|o| o["id"] == ki.as_str()).unwrap());
        }
        assert_eq!(govde(&getir(&ki)), b);
        aldim(&ki);
        assert_eq!(hal(), "gitti");
        // Klasörde okunamayan dosya: bağlantı sağlam, ilk denemede hata. Kopan klasör aktarımı yine sıraya döner.
        let ky = ekle(&mut D.lock().unwrap(), &[json!(kl)])[0].clone();
        let klh = || bul(&D.lock().unwrap(), &ky).unwrap().0.clone();
        gonder(&mut KopukHat(PARCA + 512), &ky);
        assert_eq!(klh()["durum"], "bekliyor");
        let kilit = fs::OpenOptions::new().read(true).share_mode(0).open(kl.join("Alt/b.bin")).unwrap();
        getir(&ky);
        assert_eq!((&klh()["durum"], &klh()["neden"]), (&json!("hata"), &json!(kabuk::m("Dosya açılmadı", "Could not open file"))));
        drop(kilit);
        yeniden_sirala(D.lock().unwrap().giden.iter_mut().find(|o| o["id"] == ky.as_str()).unwrap());
        assert!(getir(&ky).ends_with(b"0\r\n\r\n"));
        aldim(&ky);
        {
            let d = D.lock().unwrap();
            let p = partiler(&d).into_iter().find(|p| p["toplam"] == 5).unwrap();
            assert_eq!(p["biten"], 5);
            assert_eq!(p["giden_bayt"], p["boy"]);
            kaydet(&d).unwrap();
        }
        let v = goz::oku(kabuk::VERI.join("wake.json"));
        assert_eq!(Path::new(s(&v["gelen"][0]["yol"])), p);
        let oid = ids[0].clone();
        let req = sunucu::Istek {
            yontem: "GET".into(),
            hedef: format!("/wake/onizle/{oid}?j={}", *JETON),
            basliklar: vec![("Range".into(), "bytes=1-5".into())],
        };
        let mut r = BufReader::new(Hat {
            g: Cursor::new(vec![]),
            c: vec![],
        });
        oniz_istek(&mut r, &req);
        let out = r.into_inner().c;
        assert!(out.starts_with(b"HTTP/1.1 206"));
        assert_eq!(govde(&out), &[0; 5]);
        let kucuk = sunucu::Istek {
            yontem: "GET".into(),
            hedef: format!("/wake/onizle/{oid}?j={}&k=1", *JETON),
            basliklar: vec![],
        };
        let mut r = BufReader::new(Hat {
            g: Cursor::new(vec![]),
            c: vec![],
        });
        oniz_istek(&mut r, &kucuk);
        assert!(r.into_inner().c.starts_with(b"HTTP/1.1 404"));
        assert!(!kabuk::VERI.join("wake-onbellek").exists());
        let req = sunucu::Istek {
            hedef: format!("/wake/onizle/{oid}"),
            ..req
        };
        let mut r = BufReader::new(Hat {
            g: Cursor::new(vec![]),
            c: vec![],
        });
        oniz_istek(&mut r, &req);
        assert!(r.into_inner().c.starts_with(b"HTTP/1.1 403"));
        println!(
            "Wake fixture: ad/NFC, 3 MiB+129 akış, X-Klasor, yinelenme, yarım/411/4 slot, stored chunked zip, kilitli C5 4+1/yeniden, disk kaydı ve Range/jeton geçti"
        );
    }
}

pub fn kapat() {
    if let Some(s) = SUNUCU.lock().unwrap().take() {
        s.kapat();
    }
}
