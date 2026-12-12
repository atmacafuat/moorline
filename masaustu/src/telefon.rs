//! C paketi: telefon uçları (docs/C-PROTOKOL.md). Kimlik/onay sunucu.rs'te geçti; burada yalnız veri.
//! Yoklama yok: pano sürümü yalnız GET /telefon/pano gelince GetClipboardSequenceNumber ile tembel hesaplanır.
use crate::kabuk;
use serde_json::{Map, Value, json};
use std::{
    collections::{HashMap, VecDeque},
    io::{BufReader, Read, Write},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

const PANO_SINIR: u64 = 256 << 10;
const SINIR: u64 = 8 << 10;

// ---------- ayar (Ayarlar › Bildirimler; ayar.json "bildirim") ----------

const TEL_PC: [&str; 5] = ["inceleme", "pil", "conch", "dosya", "pano"];
const PC_TEL: [&str; 2] = ["inceleme", "dosya"];

/// {"tel_pc":{"acik":true,"tur":{..}},"pc_tel":{"acik":false,"tur":{..}}}; eksik alan varsayılanı alır.
pub fn bildirim_ayar(yeni: Option<&Value>) -> Value {
    let mut a = kabuk::ayar_oku().get("bildirim").cloned().unwrap_or(json!({}));
    if let Some(y) = yeni.filter(|y| y.is_object()) {
        a = y.clone();
    }
    let mut o = Map::new();
    for (yon, turler, acik) in [("tel_pc", &TEL_PC[..], true), ("pc_tel", &PC_TEL[..], false)] {
        let v = &a[yon];
        let tur: Map<String, Value> = turler.iter().map(|t| (t.to_string(), json!(v["tur"][t].as_bool().unwrap_or(true)))).collect();
        o.insert(yon.into(), json!({"acik": v["acik"].as_bool().unwrap_or(acik), "tur": tur}));
    }
    let o = Value::Object(o);
    if yeni.is_some() {
        kabuk::ayar_yaz(Map::from_iter([("bildirim".into(), o.clone())]));
    }
    o
}

fn izinli(yon: &str, tur: &str) -> bool {
    let a = bildirim_ayar(None);
    a[yon]["acik"] == true && a[yon]["tur"][tur] == true
}

// ---------- PC → telefon kuyruğu ----------

/// ponytail: tek kuyruk, bütün onaylı telefonlar aynı listeyi okur (imleç telefonda); cihaza özel hedef gerekirse cihaz alanı eklenir.
/// Sayaç 1'den başlar: boş kuyrukta imleç 1 döner, telefon sonra `/1` sorar (0 "yalnız imleç" demek, ilk öğe kaçmasın).
static KUYRUK: Mutex<(u64, VecDeque<Value>)> = Mutex::new((1, VecDeque::new()));

pub fn kuyruga(tur: &str, baslik: &str, metin: &str) {
    if izinli("pc_tel", tur) {
        zorla(tur, baslik, metin);
    }
}

/// Ayar süzgeci olmadan (kullanıcının PC düğmesi: telefonu çaldır).
pub fn zorla(tur: &str, baslik: &str, metin: &str) {
    let mut k = KUYRUK.lock().unwrap();
    k.0 += 1;
    let o = json!({"id": k.0, "tur": tur, "baslik": kes(baslik, 60), "metin": kes(metin, 200), "zaman": crate::goz_is::simdi() as i64});
    k.1.push_back(o);
    if k.1.len() > 50 {
        k.1.pop_front();
    }
}

fn kes(s: &str, n: usize) -> String {
    s.chars().filter(|c| !c.is_control() || *c == '\n').take(n).collect()
}

// ---------- pil ----------

static PIL: LazyLock<Mutex<HashMap<String, Value>>> = LazyLock::new(Mutex::default);

pub fn pil(cid: &str) -> Value {
    PIL.lock().unwrap().get(cid).cloned().unwrap_or(Value::Null)
}

// ---------- pano ----------

#[link(name = "user32")]
unsafe extern "system" {
    fn OpenClipboard(h: isize) -> i32;
    fn CloseClipboard() -> i32;
    fn GetClipboardData(t: u32) -> isize;
    fn IsClipboardFormatAvailable(t: u32) -> i32;
    fn RegisterClipboardFormatW(ad: *const u16) -> u32;
    fn GetClipboardSequenceNumber() -> u32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalLock(h: isize) -> *mut std::ffi::c_void;
    fn GlobalUnlock(h: isize) -> i32;
    fn GlobalSize(h: isize) -> usize;
}

enum Icerik {
    Metin(String),
    Yok,
    Gizli,
    Acilamadi,
}

/// Deneme kipinde gerçek pano yerine bu (sıra, metin, gizli); testler goz.deneme_pano ile sürer.
static SAHTE: Mutex<(u32, Option<String>, bool)> = Mutex::new((0, None, false));

pub fn deneme_pano(metin: Option<String>, gizli: bool) -> Value {
    let mut s = SAHTE.lock().unwrap();
    if metin.is_some() || gizli {
        *s = (s.0 + 1, metin, gizli);
    }
    json!({"metin": s.1})
}

fn sira() -> u32 {
    if kabuk::deneme() { SAHTE.lock().unwrap().0 } else { unsafe { GetClipboardSequenceNumber() } }
}

fn oku() -> Icerik {
    if kabuk::deneme() {
        let s = SAHTE.lock().unwrap();
        return if s.2 { Icerik::Gizli } else { s.1.clone().map_or(Icerik::Yok, Icerik::Metin) };
    }
    let bicim = |ad: &str| unsafe { RegisterClipboardFormatW(ad.encode_utf16().chain([0]).collect::<Vec<_>>().as_ptr()) };
    unsafe {
        if OpenClipboard(0) == 0 {
            return Icerik::Acilamadi; // sırayı tüketme, sonraki istekte yeniden oku
        }
        let (dis, gecmis) = (bicim("ExcludeClipboardContentFromMonitorProcessing"), bicim("CanIncludeInClipboardHistory"));
        let gecmis_yok = IsClipboardFormatAvailable(gecmis) != 0 && {
            let h = GetClipboardData(gecmis);
            let p = if h == 0 { std::ptr::null_mut() } else { GlobalLock(h) };
            let sifir = !p.is_null() && GlobalSize(h) >= 4 && std::ptr::read_unaligned(p.cast::<u32>()) == 0;
            if !p.is_null() {
                GlobalUnlock(h);
            }
            sifir
        };
        let r = if IsClipboardFormatAvailable(dis) != 0 || gecmis_yok {
            Icerik::Gizli
        } else {
            let h = GetClipboardData(13); // CF_UNICODETEXT
            let p = if h == 0 { std::ptr::null_mut() } else { GlobalLock(h) };
            if p.is_null() {
                Icerik::Yok
            } else {
                let b = std::slice::from_raw_parts(p.cast::<u16>(), GlobalSize(h) / 2);
                let n = b.iter().position(|x| *x == 0).unwrap_or(b.len());
                let t = String::from_utf16_lossy(&b[..n]);
                GlobalUnlock(h);
                Icerik::Metin(t)
            }
        };
        CloseClipboard();
        r
    }
}

fn yaz(m: &str) -> bool {
    if kabuk::deneme() {
        let mut s = SAHTE.lock().unwrap();
        *s = (s.0 + 1, Some(m.into()), false);
        return true;
    }
    crate::goz_pano(Some(m)) == "ok"
}

/// (son görülen pano sırası, sürüm, metin, kaynak cihaz; "" = PC)
static PANO: Mutex<(Option<u32>, u64, Option<String>, String)> = Mutex::new((None, 0, None, String::new()));

fn pano_al(cid: &str) -> Value {
    let mut p = PANO.lock().unwrap();
    let s = sira();
    if p.0 != Some(s) {
        p.0 = Some(s);
        let yeni = match oku() {
            Icerik::Gizli => None,
            Icerik::Acilamadi => {
                p.0 = None;
                None
            }
            Icerik::Metin(m) => Some(Some(m)),
            Icerik::Yok => Some(None),
        };
        if let Some(y) = yeni.filter(|y| *y != p.2) {
            p.1 += 1;
            p.2 = y;
            p.3.clear();
        }
    }
    pano_yanit(p.1, &p.2, &p.3, cid)
}

/// Kaynak başka bir telefonsa metin verilmez (A'nın panosu B'ye geçmez).
fn pano_yanit(surum: u64, metin: &Option<String>, kaynak: &str, cid: &str) -> Value {
    let telefon = !kaynak.is_empty();
    let ver = !telefon || kaynak == cid;
    json!({"surum": surum, "metin": if ver { metin.clone() } else { None }, "kaynak": if telefon { "telefon" } else { "pc" }})
}

fn pano_ver(cid: &str, m: &str) -> Option<u64> {
    let mut p = PANO.lock().unwrap();
    if !yaz(m) {
        return None;
    }
    p.0 = Some(sira());
    p.1 += 1;
    p.2 = Some(m.into());
    p.3 = cid.into();
    Some(p.1)
}

// ---------- bildirim hız sınırı ----------

static HIZ: LazyLock<Mutex<HashMap<String, VecDeque<Instant>>>> = LazyLock::new(Mutex::default);

fn hiz_tamam(cid: &str) -> bool {
    let mut h = HIZ.lock().unwrap();
    let l = h.entry(cid.into()).or_default();
    let t = Instant::now();
    while l.front().is_some_and(|x| t - *x > Duration::from_secs(60)) {
        l.pop_front();
    }
    if l.len() >= 10 {
        return false;
    }
    l.push_back(t);
    true
}

// ---------- HTTP ----------

/// /telefon/* (onaylı cihaz). Gövde sınırı okumadan önce.
pub(crate) fn http<S: Read + Write>(r: &mut BufReader<S>, i: &crate::sunucu::Istek, yol: &str, c: &Value) {
    let cid = c["id"].as_str().unwrap_or("");
    let iz = |ad: &str| c["izinler"].as_array().is_some_and(|l| l.iter().any(|x| x == ad));
    let yanit = |r: &mut BufReader<S>, k: u16, v: Value| crate::sunucu::yanit(r.get_mut(), k, &v);
    let Some(n) = i.uzun() else { return yanit(r, 400, json!({"hata": "govde"})) };
    if n > if yol == "/telefon/pano" { PANO_SINIR } else { SINIR } {
        return yanit(r, 413, json!({"hata": "buyuk"}));
    }
    let mut b = Vec::new();
    if r.by_ref().take(n).read_to_end(&mut b).is_err() || (b.len() as u64) < n {
        return yanit(r, 400, json!({"hata": "govde"}));
    }
    let g = || serde_json::from_slice::<Value>(&b).ok().filter(Value::is_object);
    let bos = json!({});
    match (i.yontem.as_str(), yol) {
        (_, "/telefon/pano") if !iz("pano") => yanit(r, 403, json!({"hata": "izin"})),
        ("GET", "/telefon/pano") => yanit(r, 200, pano_al(cid)),
        ("POST", "/telefon/pano") => match g().and_then(|g| g["metin"].as_str().map(String::from)) {
            None => yanit(r, 400, json!({"hata": "govde"})),
            Some(m) => match pano_ver(cid, &m) {
                Some(s) => yanit(r, 200, json!({"surum": s})),
                None => yanit(r, 503, json!({"hata": "pano"})),
            },
        },
        ("POST", "/telefon/pil") => {
            let g = g().unwrap_or_default();
            match (g["seviye"].as_u64().filter(|s| *s <= 100), g["sarj"].as_bool(), g["dolu"].as_bool()) {
                (Some(s), Some(sarj), Some(dolu)) => {
                    PIL.lock().unwrap().insert(cid.into(), json!({"seviye": s, "sarj": sarj, "dolu": dolu, "zaman": crate::goz_is::simdi() as i64}));
                    yanit(r, 200, bos)
                }
                _ => yanit(r, 400, json!({"hata": "govde"})),
            }
        }
        ("POST", "/telefon/bildirim") => {
            let g = g().unwrap_or_default();
            let (tur, baslik) = (g["tur"].as_str().unwrap_or(""), g["baslik"].as_str());
            let metin = g.get("metin").map_or(Some(""), Value::as_str);
            let (Some(baslik), Some(metin)) = (baslik, metin) else { return yanit(r, 400, json!({"hata": "govde"})) };
            if !TEL_PC.contains(&tur) {
                return yanit(r, 400, json!({"hata": "govde"}));
            }
            if !hiz_tamam(cid) {
                return yanit(r, 429, json!({"hata": "cok"}));
            }
            if izinli("tel_pc", tur) {
                kabuk::windows_bildirim(&kes(metin, 200), &kes(baslik, 60));
            }
            yanit(r, 200, bos)
        }
        ("GET", y) if y.starts_with("/telefon/bildirimler/") => {
            let Ok(son) = y["/telefon/bildirimler/".len()..].parse::<u64>() else { return yanit(r, 400, json!({"hata": "govde"})) };
            let k = KUYRUK.lock().unwrap();
            let l: Vec<&Value> = if son == 0 { vec![] } else { k.1.iter().filter(|o| o["id"].as_u64().unwrap_or(0) > son).take(20).collect() };
            yanit(r, 200, json!({"son": k.0, "ogeler": l}))
        }
        _ => yanit(r, 404, json!({"hata": "yok"})),
    }
}

#[cfg(test)]
mod pano_dene {
    use super::pano_yanit;

    #[test]
    fn baska_telefonun_metni_gecmez() {
        let m = Some("gizli".to_string());
        assert_eq!(pano_yanit(3, &m, "a", "a")["metin"], "gizli");
        let b = pano_yanit(3, &m, "a", "b");
        assert!(b["metin"].is_null());
        assert_eq!((b["surum"].as_u64(), b["kaynak"].as_str()), (Some(3), Some("telefon")));
        let pc = pano_yanit(2, &m, "", "b");
        assert_eq!((pc["metin"].as_str(), pc["kaynak"].as_str()), (Some("gizli"), Some("pc")));
    }
}
