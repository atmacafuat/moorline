//! D madde 2: kabuk işleri Rust'ta — veri klasörü, ayar.json (tek sahibi burası; Python yan süreci boru üzerinden
//! okur/yazar), tek örnek kilidi, helm.* köprü metotları (sayfalar, sayfa, tema, kapat). Biçim helm.py/goz.py ile aynı:
//! %APPDATA%\Moorline\ayar.json (indent 1, anahtar sırası korunur), kilit adı `Local\moorline.goz[.<port>]`.

use serde_json::{Map, Value, json};
use std::{
    ffi::c_void,
    path::PathBuf,
    sync::{LazyLock, Mutex},
};

pub fn deneme() -> bool {
    std::env::var_os("GOZ_DENEME").is_some_and(|v| !v.is_empty()) || std::env::args().any(|a| a == "--deneme")
}

pub fn port() -> u16 {
    std::env::var("GOZ_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8787)
}

/// surec.veri_klasoru ile aynı kural: MOORLINE_VERI > deneme kipinde %TEMP%\moorline-deneme-<port> > %APPDATA%\Moorline.
pub static VERI: LazyLock<PathBuf> = LazyLock::new(|| {
    let p = match std::env::var_os("MOORLINE_VERI").filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None if deneme() => std::env::temp_dir().join(format!("moorline-deneme-{}", port())),
        None => PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Moorline"),
    };
    let _ = std::fs::create_dir_all(&p);
    p
});

// ---------- ayar.json ----------

static AYAR_K: Mutex<()> = Mutex::new(());

pub fn ayar_oku() -> Map<String, Value> {
    std::fs::read_to_string(VERI.join("ayar.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

/// goz.ayar_yaz: oku, alanları üstüne yaz, json.dumps(indent=1, ensure_ascii=False) biçiminde geri yaz.
pub fn ayar_yaz(alan: Map<String, Value>) -> Map<String, Value> {
    let _k = AYAR_K.lock().unwrap();
    let mut a = ayar_oku();
    a.extend(alan);
    let mut b = Vec::new();
    let mut s = serde_json::Serializer::with_formatter(&mut b, serde_json::ser::PrettyFormatter::with_indent(b" "));
    if serde::Serialize::serialize(&a, &mut s).is_ok() {
        let t = VERI.join("ayar.json.tmp");
        if std::fs::write(&t, &b).is_ok() {
            let _ = std::fs::rename(&t, VERI.join("ayar.json"));
        }
    }
    a
}

// ---------- tek örnek (helm.tek_ornek ile aynı adlar: eski Python Helm ile de karşılıklı) ----------

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(a: *const c_void, sahip: i32, ad: *const u16) -> isize;
    fn GetLastError() -> u32;
    fn CreateEventW(a: *const c_void, elle: i32, ilk: i32, ad: *const u16) -> isize;
    fn OpenEventW(erisim: u32, miras: i32, ad: *const u16) -> isize;
    fn SetEvent(h: isize) -> i32;
    fn WaitForSingleObject(h: isize, ms: u32) -> u32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn AllowSetForegroundWindow(pid: u32) -> i32;
}

fn genis(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

pub fn tek_ad() -> String {
    let p = port();
    format!(r"Local\moorline.goz{}", if p == 8787 { String::new() } else { format!(".{p}") })
}

/// Kilit bizdeyse true. Değilse açık örneğe olayla haber verilir (o pencereyi kendisi getirir), false.
/// ponytail: çok eski Göz'ün (olaysız) penceresini başlıkla bulup öne getirme yok; o sürüm artık dağıtılmıyor.
pub fn tek_ornek() -> bool {
    let ad = tek_ad();
    unsafe {
        let _kilit = CreateMutexW(std::ptr::null(), 0, genis(&ad).as_ptr()); // süreç boyunca açık kalır
        if GetLastError() != 183 {
            return true; // ERROR_ALREADY_EXISTS değil
        }
        let olay = if std::env::args().any(|a| a == "--wake") { ".wake" } else { ".goster" };
        let ev = OpenEventW(0x0002, 0, genis(&(ad + olay)).as_ptr());
        if ev != 0 {
            AllowSetForegroundWindow(u32::MAX); // ASFW_ANY
            SetEvent(ev);
        }
    }
    false
}

/// İkinci örnek `.goster` olayını tetikleyince f (pencere tepsideyken de geri gelir).
pub fn goster_bekle(f: impl Fn() + Send + 'static) {
    let ad = tek_ad() + ".goster";
    std::thread::spawn(move || unsafe {
        let h = CreateEventW(std::ptr::null(), 0, 0, genis(&ad).as_ptr());
        while h != 0 && WaitForSingleObject(h, u32::MAX) == 0 {
            f();
        }
    });
}

// ---------- helm.* köprüsü ----------

pub struct Kabuk {
    pub sayfalar: Vec<String>, // arka ucu yüklenen sayfalar (Python bildirir) + "ayarlar"
    pub sayfa: String,
}

pub static K: Mutex<Kabuk> = Mutex::new(Kabuk { sayfalar: Vec::new(), sayfa: String::new() });

/// Python "hazir" dedi: yüklenen sayfalar belli; kayıtlı sayfa geçerliyse o, değilse goz (helm.main ile aynı).
pub fn hazir(arka: &[String]) {
    let mut k = K.lock().unwrap();
    k.sayfalar = arka.iter().cloned().chain(["ayarlar".to_string()]).collect();
    let kayitli = ayar_oku().get("sayfa").and_then(Value::as_str).unwrap_or("").to_string();
    k.sayfa = if k.sayfalar.contains(&kayitli) { kayitli } else { "goz".into() };
}

pub fn sayfalar() -> Value {
    let k = K.lock().unwrap();
    json!({"ad": "Moorline", "sayfalar": k.sayfalar, "sayfa": k.sayfa,
           "tema": ayar_oku().get("tema").cloned().unwrap_or(json!("")),
           "tema_zorla": std::env::var("GOZ_TEMA").unwrap_or_default()})
}

/// Arayüz sayfa değiştirdi. true ise Python'a da bildirilir (Göz "önde mi" kararını P["sayfa"]'dan verir).
pub fn sayfa(ad: &str) -> bool {
    let mut k = K.lock().unwrap();
    if !k.sayfalar.iter().any(|s| s == ad) {
        return false;
    }
    k.sayfa = ad.into();
    drop(k);
    ayar_yaz(Map::from_iter([("sayfa".into(), json!(ad))]));
    true
}

pub fn tema(t: &str) -> bool {
    if !matches!(t, "sistem" | "acik" | "koyu") {
        return false;
    }
    ayar_yaz(Map::from_iter([("tema".into(), json!(t))]));
    true
}

/// X ile kapanırken pencere yeri (helm.main kapaniyor ile aynı: maksimizeyken önceki normal boyut korunur).
pub fn pencere_yeri_yaz(x: f64, y: f64, w: f64, h: f64, max: bool) {
    let mut yeni = if max {
        ayar_oku().get("pencere").and_then(Value::as_object).cloned().unwrap_or_default()
    } else {
        Map::from_iter([("x", x), ("y", y), ("w", w), ("h", h)].map(|(k, v)| (k.to_string(), json!(v as i64))))
    };
    yeni.insert("max".into(), json!(max));
    ayar_yaz(Map::from_iter([("pencere".into(), Value::Object(yeni))]));
}

#[cfg(test)]
mod dene {
    #[test]
    fn ayar_bicimi() {
        // json.dumps(indent=1, ensure_ascii=False) ile aynı çıktı, sıra korunur
        let v: serde_json::Value = serde_json::from_str(r#"{"z":1,"a":{"b":"ğ"},"l":[1,2]}"#).unwrap();
        let mut b = Vec::new();
        let mut s = serde_json::Serializer::with_formatter(&mut b, serde_json::ser::PrettyFormatter::with_indent(b" "));
        serde::Serialize::serialize(&v, &mut s).unwrap();
        assert_eq!(String::from_utf8(b).unwrap(), "{\n \"z\": 1,\n \"a\": {\n  \"b\": \"ğ\"\n },\n \"l\": [\n  1,\n  2\n ]\n}");
    }
}
