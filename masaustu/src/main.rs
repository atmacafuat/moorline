//! Moorline.exe (Tauri 2) — D madde 1: kabuk. Pencere, tepsi, moorline:// protokolü (gömülü arayüz + ilham/), köprü.
//! Arka uç: Rust'ta yazılan köprü metotlarını Rust yanıtlar (ana_kopru), kalanı Python yan sürecine (pc/yan.py) gider:
//! satır başına JSON, stdin/stdout, sözleşme yan.py başında. Taşıma sayfa sayfa sürer, her adımda uygulama çalışır.
//! Rust'ta: kabuk (kabuk.rs: ayar.json, tek örnek, helm.*, ana pencere, kapanış), telefon sunucusu + eşleşme (sunucu.rs),
//! Bonjour duyurusu (duyuru.rs), Kumanda çekirdeği (kumanda.rs; ayrı kumanda.exe yok), Göz (goz.rs, goz_is.rs, ai.rs).
//! Pencere kapanınca (tepsi) WebView tamamen yok edilir; tepsiden açınca yeniden kurulur.
#![windows_subsystem = "windows"]

mod duyuru;
pub mod ai;
pub mod goz;
pub mod goz_is;
mod kabuk;
mod kumanda;
mod kumanda_os;
mod sunucu;
mod wake;
mod wake_sagtik;

use serde_json::{Value, json};
use std::{
    borrow::Cow,
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{Mutex, OnceLock, atomic::{AtomicBool, AtomicU64, Ordering}, mpsc},
    time::{Duration, SystemTime},
};
use tauri::{
    AppHandle, Manager, RunEvent, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
    http::{Request, Response},
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    webview::PageLoadEvent,
    window::Color,
};

include!(concat!(env!("OUT_DIR"), "/varlik.rs"));
const KOPRU_JS: &str = include_str!("kopru.js");

struct Yan {
    giris: Mutex<Option<ChildStdin>>,
    surec: Mutex<Option<Child>>,
    bekleyen: Mutex<HashMap<u64, mpsc::Sender<Result<Value, String>>>>,
    sayac: AtomicU64,
    csp: Mutex<String>, // helm.CSP + Tauri IPC
    harita: Mutex<Value>, // ana pencerenin köprü metotları (Python "hazir"da bildirir)
}

/// "Bitince kapat": Rust kuyruğu, doğrulama ve yan işler bitince kapanır; tepside de korunur.
static BITINCE: AtomicBool = AtomicBool::new(false);
static CIKIYOR: AtomicBool = AtomicBool::new(false);
static KUMANDA_BASLADI: AtomicBool = AtomicBool::new(false);
fn kumanda_baslat() {
    if (!kabuk::deneme() || std::env::var_os("MOORLINE_KUMANDA").is_some()) && !KUMANDA_BASLADI.swap(true,Ordering::SeqCst) {std::thread::spawn(kumanda::calis);}
}

impl Yan {
    fn yaz(&self, v: Value) {
        let mut g = self.giris.lock().unwrap();
        if let Some(g) = g.as_mut() { let _ = writeln!(g, "{v}").and_then(|_| g.flush()); }
    }
}

fn yan(app: &AppHandle) -> State<'_, Yan> {
    app.state::<Yan>()
}

static APP: OnceLock<AppHandle> = OnceLock::new();

/// Göz günlüğüne (goz.kayit: sunucu.log + arayüzdeki olaylar) yazar.
pub fn kayit(s: &str) {
    goz::olay_kaydet(s);
}

pub fn goz_bosta() {
    if let Some(app) = APP.get() {
        bitince_kontrol(app)
    }
}
pub fn goz_ag_ac() {
    let a = sunucu::ayar().unwrap_or(sunucu::Ayar {
        port: kabuk::port(),
        yerel_port: goz::yerel_port(),
        deneme: kabuk::deneme(),
        ic_port: 0,
        ic_jeton: String::new(),
    });
    let port = a.port;
    match sunucu::ac(a) {
        Ok(()) => {
            goz::DINLEME_HATA.lock().unwrap().clear();
            if port == 8787 && !kabuk::deneme() {
                duyuru::baslat(port, sunucu::ad());
            }
        }
        Err(e) => *goz::DINLEME_HATA.lock().unwrap() = e,
    }
    goz_ag_bildir();
}
pub fn goz_ag_bildir(){if let Some(app)=APP.get(){olay(app,json!({"olay":"goz_ag","acik":sunucu::acik()}));}}
pub fn goz_baslik(p: Option<&Value>) {
    if let Some(w) = APP.get().and_then(|a| a.get_webview_window("ana")) {
        let ek = if let Some(p) =
            p.filter(|p| p["bitti"] != true && p["toplam"].as_u64().unwrap_or(0) > 1)
        {
            format!(
                " · {}/{}",
                ["hazir", "tekrar", "hata"]
                    .iter()
                    .map(|k| p["say"][*k].as_u64().unwrap_or(0))
                    .sum::<u64>(),
                p["toplam"]
            )
        } else {
            String::new()
        };
        let _ = w.set_title(&format!("Moorline{ek}"));
    }
}
pub fn goz_bildir(m: &str, tur: &str) {
    if kabuk::deneme() || std::env::var_os("MOORLINE_PENCERESIZ").is_some() {
        kayit(&format!("bildirim: {m}"));
        return;
    }
    let Some(w) = APP.get().and_then(|a| a.get_webview_window("ana")) else {
        kabuk::windows_bildirim(m, "Göz");
        return;
    };
    if w.is_focused().unwrap_or(false) && kabuk::K.lock().unwrap().sayfa == "goz" {
        let mut l = goz::BILDIRIMLER.lock().unwrap();
        l.push(json!({"id":sunucu::yeni_id().replace('-',"")[..8].to_string(),"metin":m,"tur":tur,"zaman":goz_is::simdi()}));
        if l.len() > 20 {
            l.remove(0);
        }
    } else {
        kabuk::windows_bildirim(m, "Göz");
        if let Ok(h) = w.hwnd() {
            unsafe {
                use windows::Win32::UI::WindowsAndMessaging::*;
                let f = FLASHWINFO {
                    cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
                    hwnd: windows::Win32::Foundation::HWND(h.0),
                    dwFlags: FLASHW_TRAY,
                    uCount: 3,
                    dwTimeout: 0,
                };
                let _ = FlashWindowEx(&f);
            }
        }
    }
}
pub fn goz_ac(p: &str) {
    let _ = kabuk::hedef_ac(p);
}
pub fn goz_pano(m: Option<&str>) -> String {
    use std::ffi::c_void;
    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(h: isize) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(t: u32, h: isize) -> isize;
        fn GetClipboardData(t: u32) -> isize;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(f: u32, n: usize) -> isize;
        fn GlobalLock(h: isize) -> *mut c_void;
        fn GlobalUnlock(h: isize) -> i32;
        fn GlobalFree(h: isize) -> isize;
        fn GlobalSize(h: isize) -> usize;
    }
    unsafe {
        if OpenClipboard(0) == 0 {
            return String::new();
        }
        let r = if let Some(m) = m {
            let b = m.encode_utf16().chain([0]).collect::<Vec<_>>();
            let h = GlobalAlloc(2, b.len() * 2);
            if h == 0 {
                String::new()
            } else {
                let p = GlobalLock(h);
                if p.is_null() {
                    GlobalFree(h);
                    String::new()
                } else {
                    std::ptr::copy_nonoverlapping(b.as_ptr(), p.cast::<u16>(), b.len());
                    GlobalUnlock(h);
                    EmptyClipboard();
                    if SetClipboardData(13, h) == 0 {
                        GlobalFree(h);
                        String::new()
                    } else {
                        "ok".into()
                    }
                }
            }
        } else {
            let h = GetClipboardData(13);
            if h == 0 {
                String::new()
            } else {
                let p = GlobalLock(h);
                if p.is_null() {
                    String::new()
                } else {
                    let b = std::slice::from_raw_parts(p.cast::<u16>(), GlobalSize(h) / 2);
                    let n = b.iter().position(|x| *x == 0).unwrap_or(b.len());
                    let t = String::from_utf16_lossy(&b[..n]);
                    GlobalUnlock(h);
                    t.trim().into()
                }
            }
        };
        CloseClipboard();
        r
    }
}

/// JS: window.pywebview.api.<yol>(...args); pencere etiketi hangi arka uç nesnesi olduğunu söyler.
#[tauri::command]
async fn kopru(w: WebviewWindow, yol: String, args: Value) -> Result<Value, String> {
    let (app, ad) = (w.app_handle().clone(), w.label().to_string());
    tauri::async_runtime::spawn_blocking(move || if ad == "ana" { ana_kopru(&app, &yol, args) } else if ad.starts_with('k') {wake::k_kopru(&app,&ad,&yol,&args)} else { py_cagir(&app, &ad, &yol, args) })
        .await
        .map_err(|e| e.to_string())?
}

/// Python arka ucunda metot (bloklar; yanıtı okuyucu iş parçacığı getirir).
fn py_cagir(app: &AppHandle, ad: &str, yol: &str, args: Value) -> Result<Value, String> {
    let y = yan(app);
    if y.giris.lock().unwrap().is_none(){return Err("Python arka ucu kullanılamıyor".into())}
    let id = y.sayac.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = mpsc::channel();
    y.bekleyen.lock().unwrap().insert(id, tx);
    y.yaz(json!({"id": id, "ad": ad, "yol": yol, "args": args}));
    rx.recv().unwrap_or(Err("arka uç kapandı".into()))
}

/// Göz durumu Rust'tan; eşleşme penceresi üstüne birleştirilir. Bilinmeyen yol Python'a kalır.
fn goz_durum(app: &AppHandle, yol: &str, args: Value) -> Result<Value, String> {
    let mut r = goz::kopru(app,yol,&args).unwrap_or_else(||py_cagir(app,"ana",yol,args))?;
    if let Some(o) = r.as_object_mut() {
        o.insert("eslestirme".into(), sunucu::eslestirme_durum());
    }
    Ok(r)
}

/// Ana pencere köprüsü: Rust'ta yazılmış metot burada yanıtlanır, kalanı Python'a gider.
fn ana_kopru(app: &AppHandle, yol: &str, args: Value) -> Result<Value, String> {
    if let Some(m)=yol.strip_prefix("wake."){return wake::kopru(app,m,&args)}
    if kabuk::deneme() {if let Some((ad,m))=yol.split_once('.') {if ad.starts_with('k')&&ad[1..].chars().all(|c|c.is_ascii_digit()){return wake::k_kopru(app,ad,m,&args)}}}
    let s = |i: usize| args[i].as_str().unwrap_or("").to_string();
    let durum = || goz_durum(app, "goz.durum", json!([]));
    match yol {
        "helm.sayfalar" => Ok(kabuk::sayfalar()),
        "helm.sayfa" => {
            let ok = kabuk::sayfa(&s(0));
            if ok {
                olay(app, json!({"olay": "sayfa", "s": s(0)}));
            }
            Ok(json!(ok))
        }
        "helm.tema" => Ok(json!(kabuk::tema(&s(0)))),
        "helm.kapat" if s(0) == "tepsi" => {
            // pencere ve WebView yok edilir, tepside yalnız Moorline.exe ("bitince" seçiliyse Python'da korunur)
            if let Some(w) = app.get_webview_window("ana") {
                let _ = w.destroy();
            }
            olay(app, json!({"olay": "tepsi"}));
            Ok(json!(true))
        }
        "helm.kapat" if s(0) == "simdi" => {
            cik(app);
            Ok(json!(true))
        }
        "helm.kapat" if s(0) == "bitince" => {
            BITINCE.store(true, Ordering::SeqCst);
            bitince_kontrol(app);
            Ok(json!(true))
        }
        "helm.kapat" => {
            BITINCE.store(false, Ordering::SeqCst); // vazgeç
            Ok(json!(true))
        }
        "helm.ayarlar" => Ok(kabuk::ayarlar()),
        "helm.mesgul_ayrinti" => Ok(mesgul_ayrinti(app)),
        "helm.mesgul" => Ok(json!(goz_is::mesgul())),
        "goz.cihaz_durum" => Ok(sunucu::cihaz_durum()),
        "goz.eslestirme_ac" => {
            if !sunucu::acik() {
                goz_ag_ac(); // ağ kapalıysa açılır (telefon bağlanabilsin)
            }
            let port = sunucu::ayar().map_or_else(kabuk::port, |a| a.port);
            sunucu::eslestirme_ac(port, &sunucu::yerel_ipler(), &sunucu::ad()).map_err(|e| e.to_string())
        }
        "goz.eslestirme_kapat" => {
            sunucu::eslestirme_kapat();
            durum()
        }
        "goz.cihaz_onayla" => {
            sunucu::onayla(&s(0)).map_err(|e| e.to_string())?;
            durum()
        }
        "goz.cihaz_kaldir" => {
            sunucu::iptal(&s(0)).map_err(|e| e.to_string())?; // yazılamadıysa başarı denmez
            durum()
        }
        "goz.cihaz_izin" => {
            sunucu::izin(&s(0), &s(1), args[2].as_bool().unwrap_or(false)).map_err(|e| e.to_string())?;
            durum()
        }
        "goz.deneme_sir_bitir" if kabuk::deneme() => {
            sunucu::eslestirme_bitir();
            Ok(json!(true))
        }
        "goz.durum" | "goz.anahtar" => goz_durum(app, yol, args),
        _ if yol.starts_with("goz.") => goz::kopru(app,yol,&args).unwrap_or_else(||py_cagir(app,"ana",yol,args)),
        _ => py_cagir(app, "ana", yol, args),
    }
}

/// Kapanış kutusu: Göz Rust kuyruğundan, kalan sayfalar Python'dan.
fn mesgul_ayrinti(app: &AppHandle) -> Value {
    let sayfalar = kabuk::K.lock().unwrap().sayfalar.clone();
    let mut d = serde_json::Map::new();
    for ad in sayfalar.iter().filter(|a| *a != "ayarlar") {
        if ad=="goz"{d.insert(ad.clone(),json!(goz_is::mesgul()));continue}
        if ad=="wake"{d.insert(ad.clone(),json!(wake::mesgul()));continue}
        // mesgul'ü olmayan sayfa hata döner, atlanır
        if let Ok(v) = py_cagir(app, "ana", &format!("{ad}.mesgul"), json!([])) {
            d.insert(ad.clone(), json!(v.as_i64().unwrap_or(v.as_bool().unwrap_or(false) as i64)));
        }
    }
    Value::Object(d)
}

/// "Bitince kapat" yalnız Göz işini bekler (Kamera ve İkinci ekran kendiliğinden bitmez).
fn bitince_kontrol(app: &AppHandle) {
    if BITINCE.load(Ordering::SeqCst) && goz_is::mesgul()==0 {
        BITINCE.store(false, Ordering::SeqCst);
        cik(app);
    }
}

/// X: yer kaydı yapıldı; arayüz sorar (iş sürüyorsa "bitince" de). Arayüz yoksa doğrudan kapanır.
fn kapanis_sor(app: &AppHandle) {
    let m = mesgul_ayrinti(app);
    match app.get_webview_window("ana") {
        Some(w) => {
            let _ = w.eval(format!("window.Helm ? Helm.kapanisSor({m}) : pywebview.api.helm.kapat('simdi')"));
        }
        None => cik(app),
    }
}

/// Ana pencere (helm ana_ac): yoksa kurulur (tepsiden "Aç", ikinci örnek, eşleşme isteği), varsa öne gelir.
fn ana_ac(app: &AppHandle) {
    wake::tam_helm();
    kumanda_baslat();
    static V: OnceLock<u64> = OnceLock::new(); // arayüz dosyaları exe'ye gömülü: sürüm sorgusu süreç başına bir kez
    let v = V.get_or_init(|| SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs()));
    let yer = kabuk::pencere_yeri();
    let m = json!({"ad": "ana", "baslik": "Moorline", "url": format!("arayuz.html?v={v}"),
                   "harita": yan(app).harita.lock().unwrap().clone(), "w": yer["w"], "h": yer["h"], "x": yer["x"], "y": yer["y"],
                   "max": yer["max"], "min": [820, 560], "renk": "#0B0C0E"});
    pencere_ac(app, &m);
}

/// Python'un evaluate_js isteğinin sonucu (yalnız ifade; pywebview'deki gibi söz beklenir).
#[tauri::command]
fn js_sonuc(yan: State<'_, Yan>, no: u64, r: Value) {
    yan.yaz(json!({"cevap": no, "r": r}));
}

fn olay(app: &AppHandle, v: Value) {
    yan(app).yaz(v);
}

// ---------- moorline:// (Windows'ta http://moorline.localhost) ----------

fn tur(yol: &str) -> &'static str {
    match yol.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff2" => "font/woff2",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "md" | "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn sun(app: &AppHandle, istek: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let yol = istek.uri().path().trim_start_matches('/');
    let govde: Option<Cow<'static, [u8]>> = match VARLIK.iter().find(|(a, _)| *a == yol) {
        Some((_, b)) => Some(Cow::Borrowed(*b)),
        // kareler kullanıcı verisinde (bugünkü bottle static_file ezmesiyle aynı): yalnız ilham/ altı, kaçış yok
        None if yol.starts_with("ilham/")
            && !yol.split('/').any(|p| p.is_empty() || p == ".." || p.contains([':', '\\', '%'])) =>
        {
            std::fs::read(kabuk::VERI.join(yol)).ok().map(Cow::Owned)
        }
        None => None,
    };
    let csp = yan(app).csp.lock().unwrap().clone();
    let r = Response::builder()
        .header("Content-Security-Policy", csp)
        .header("Cache-Control", "no-store")
        .header("X-Content-Type-Options", "nosniff");
    match govde {
        Some(b) => r.header("Content-Type", tur(yol)).body(b),
        None => r.status(404).body(Cow::Borrowed(&b"404"[..])),
    }
    .unwrap()
}

// ---------- pencereler (Python ister: {"t":"ac", ...}) ----------

fn renk(s: &str) -> Option<Color> {
    let h = u32::from_str_radix(s.strip_prefix('#')?, 16).ok()?;
    Some(Color((h >> 16) as u8, (h >> 8) as u8, h as u8, 255))
}

fn pencere_ac(app: &AppHandle, m: &Value) {
    if std::env::var_os("MOORLINE_PENCERESIZ").is_some() {
        return; // ekransız deneme/ölçüm: WebView hiç kurulmaz (tepsideki hal), köprü /deneme/kopru'dan
    }
    let ad = m["ad"].as_str().unwrap_or("ana").to_string();
    if let Some(w) = app.get_webview_window(&ad) {
        // açık: öne getir (tek örnek / tepsi "Aç"); ekransız denemede (MOORLINE_GIZLI) asla görünmez
        if std::env::var_os("MOORLINE_GIZLI").is_some() {
            return;
        }
        let gizliydi = !w.is_visible().unwrap_or(true);
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        if gizliydi && ad == "ana" {
            olay(app, json!({"olay": "durum", "ad": ad, "kucuk": false, "max": w.is_maximized().unwrap_or(false)}));
        }
        return;
    }
    let sayi = |k: &str, d: f64| m[k].as_f64().unwrap_or(d);
    let evet = |k: &str, d: bool| m[k].as_bool().unwrap_or(d);
    // MOORLINE_GIZLI: ekransız deneme/ölçüm, pencere hiç görünmez (WebView yine kurulur)
    let gizli = evet("gizli", false) || std::env::var_os("MOORLINE_GIZLI").is_some();
    let sessiz=evet("wake_sessiz",false);
    let url = format!("moorline://localhost/{}", m["url"].as_str().unwrap_or("arayuz.html"));
    let mut b = WebviewWindowBuilder::new(app, &ad, WebviewUrl::CustomProtocol(url.parse().unwrap()))
        .title(m["baslik"].as_str().unwrap_or("Moorline"))
        .inner_size(sayi("w", 1100.0), sayi("h", 720.0))
        .min_inner_size(m["min"][0].as_f64().unwrap_or(200.0), m["min"][1].as_f64().unwrap_or(100.0))
        .visible(!gizli && !sessiz)
        .focused(!gizli && !sessiz && evet("odak", true))
        .decorations(!evet("cercevesiz", false))
        .resizable(evet("boyut", true))
        .always_on_top(evet("ustte", false))
        .maximized(!gizli && evet("max", false))
        .drag_and_drop(false) // HTML5 sürükle-bırak (Kumanda sıralama, Wake kartı) WebView'de kalsın
        .initialization_script(KOPRU_JS.replace("__HARITA__", &m["harita"].to_string()))
        .on_page_load(move |w, p| {
            if p.event() == PageLoadEvent::Finished {
                if sessiz&&!gizli {wake_sagtik::sessiz_goster(&w);}
                olay(w.app_handle(), json!({"olay": "yuklendi", "ad": w.label()}));
                if gizli && w.label() == "ana" {
                    // WebView gizli pencerede de "visible" der: arayüz görünmediğini bilsin (animasyonlar durur)
                    olay(w.app_handle(), json!({"olay": "durum", "ad": w.label(), "kucuk": true, "max": false}));
                }
            }
        });
    if let Some(c) = m["renk"].as_str().and_then(renk) {
        b = b.background_color(c);
    }
    b = match (m["x"].as_f64(), m["y"].as_f64()) {
        (Some(x), Some(y)) => b.position(x, y),
        _ => b.center(),
    };
    let w = match b.build() {
        Ok(w) => w,
        Err(e) => return olay(app, json!({"olay": "kapandi", "ad": ad, "hata": e.to_string()})),
    };
    birak_bagla(&w);
    let hwnd = w.hwnd().map(|h| h.0 as i64).unwrap_or(0);
    olay(app, json!({"olay": "gosterildi", "ad": ad, "hwnd": hwnd}));
    let (w2, son) = (w.clone(), Mutex::new((false, false)));
    w.on_window_event(move |e| {
        let app = w2.app_handle();
        match e {
            // ana pencere: kapanma iptal, yer kaydı burada, arayüz sorar (tepsi / şimdi / bitince; iş durumu Python'dan)
            WindowEvent::CloseRequested { api, .. } if w2.label() == "ana" => {
                api.prevent_close();
                let s = w2.scale_factor().unwrap_or(1.0);
                let p = w2.outer_position().map(|p| p.to_logical::<f64>(s)).unwrap_or_default();
                let b = w2.inner_size().map(|b| b.to_logical::<f64>(s)).unwrap_or_default();
                kabuk::pencere_yeri_yaz(p.x, p.y, b.width, b.height, w2.is_maximized().unwrap_or(false));
                let a = app.clone();
                std::thread::spawn(move || kapanis_sor(&a));
            }
            WindowEvent::Destroyed => {if w2.label().starts_with('k'){wake::kapandi(w2.label());}olay(app, json!({"olay": "kapandi", "ad": w2.label()}));},
            WindowEvent::Resized(_) if w2.label() == "ana" => {
                let yeni = (w2.is_minimized().unwrap_or(false), w2.is_maximized().unwrap_or(false));
                let mut s = son.lock().unwrap();
                if *s != yeni {
                    *s = yeni;
                    olay(app, json!({"olay": "durum", "ad": "ana", "kucuk": yeni.0, "max": yeni.1}));
                }
            }
            _ => {}
        }
    });
}

/// kopru.js'in 'drop' mesajı: ek nesnelerdeki dosyaların tam yolu + bırakma noktası -> Python {"olay":"birak"}.
fn birak_bagla(w: &WebviewWindow) {
    use webview2_com::{Microsoft::Web::WebView2::Win32::*, WebMessageReceivedEventHandler, take_pwstr};
    use windows_core::{Interface, PWSTR};
    let (app, ad) = (w.app_handle().clone(), w.label().to_string());
    let _ = w.with_webview(move |pw| unsafe {
        let Ok(core) = pw.controller().CoreWebView2() else { return };
        let isle = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut p = PWSTR::null();
            if args.TryGetWebMessageAsString(&mut p).is_err() {
                return Ok(());
            }
            let m: Value = serde_json::from_str(&take_pwstr(p)).unwrap_or_default();
            if m["__TAURI_INVOKE_KEY__"] != "moorline-birak" {
                return Ok(());
            }
            let l = args.cast::<ICoreWebView2WebMessageReceivedEventArgs2>()?.AdditionalObjects()?;
            let mut n = 0u32;
            l.Count(&mut n)?;
            let mut yollar = vec![];
            for i in 0..n {
                if let Ok(f) = l.GetValueAtIndex(i)?.cast::<ICoreWebView2File>() {
                    let mut p = PWSTR::null();
                    f.Path(&mut p)?;
                    yollar.push(take_pwstr(p));
                }
            }
            if ad.starts_with('k') {wake::birak(&app,&ad,&yollar);} else {
                let js=format!("if(document.elementFromPoint({},{})?.closest('.sayfa[data-sayfa=\"wake\"] .w-birak'))window.__TAURI_INTERNALS__.invoke('kopru',{{yol:'wake.ekle',args:[{}]}})",m["payload"]["x"],m["payload"]["y"],json!(yollar));
                if let Some(w)=app.get_webview_window(&ad){let _=w.eval(js);}
                olay(&app, json!({"olay": "birak", "ad": ad, "yollar": yollar, "x": m["payload"]["x"], "y": m["payload"]["y"]}));
            }
            Ok(())
        }));
        let mut belirtec = Default::default();
        let _ = core.add_WebMessageReceived(&isle, &mut belirtec);
    });
}

fn diyalog(app: &AppHandle, m: &Value) -> Value {
    use tauri_plugin_dialog::DialogExt;
    let mut d = app.dialog().file();
    if let Some(w) = app.get_webview_window(m["ad"].as_str().unwrap_or("ana")) {
        d = d.set_parent(&w);
    }
    if let Some(k) = m["dizin"].as_str().filter(|k| !k.is_empty()) {
        d = d.set_directory(k);
    }
    for t in m["turler"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        // pywebview biçimi: "LUT (*.cube)" / "Uygulama (*.exe;*.bat)"
        let (ad, desen) = t.split_once(" (").unwrap_or((t, "*.*)"));
        let uz: Vec<&str> = desen.trim_end_matches(')').split([';', ' ']).map(|p| p.trim_start_matches("*.")).collect();
        d = d.add_filter(ad, &uz);
    }
    let yol = |p: tauri_plugin_dialog::FilePath| p.to_string();
    match (m["tur"].as_u64(), m["coklu"].as_bool().unwrap_or(false)) {
        (Some(20), _) => d.blocking_pick_folder().map(|p| json!([yol(p)])),
        (Some(30), _) => d.blocking_save_file().map(|p| json!([yol(p)])),
        (_, true) => d.blocking_pick_files().map(|l| json!(l.into_iter().map(yol).collect::<Vec<_>>())),
        _ => d.blocking_pick_file().map(|p| json!([yol(p)])),
    }
    .unwrap_or(Value::Null)
}

/// Python'dan gelen komut (yanıt satırları dışında her şey).
fn komut(app: &AppHandle, m: Value) {
    let ad = m["ad"].as_str().unwrap_or("ana");
    match m["t"].as_str().unwrap_or("") {
        "hazir" => {
            goz_is::baslat();
            let mut arka: Vec<String> = m["sayfalar"].as_array().into_iter().flatten().filter_map(|s| s.as_str().map(String::from)).collect();
            if !arka.iter().any(|s|s=="wake"){arka.push("wake".into());}
            kabuk::hazir(&arka);
            sunucu::ad_bildir(m["ad"].as_str().unwrap_or(""));
            *yan(app).csp.lock().unwrap() = m["csp"].as_str().unwrap_or("").replace(
                "connect-src 'self'",
                "connect-src 'self' ipc: http://ipc.localhost",
            );
            *yan(app).harita.lock().unwrap() = m["harita"].clone();
            yan(app).harita.lock().unwrap()["wake"]=wake::harita();
            let a = app.clone();
            let _ = app.run_on_main_thread(move || tepsi(&a));
            if !std::env::args().any(|a|a=="--wake"||a=="--wake-gonder"){ana_ac(app);}
        }
        "ac" => pencere_ac(app, &m),
        "ana_ac" => ana_ac(app), // Python (eşleşme isteği vb.) pencereyi istedi
        "bosta" => {
            // Göz işi bitmiş olabilir; py_cagir bu okuyucu iş parçacığında beklenemez
            let a = app.clone();
            std::thread::spawn(move || bitince_kontrol(&a));
        }
        "kapat" => {
            if let Some(w) = app.get_webview_window(ad) {
                let _ = w.destroy(); // gizleme değil: WebView ve süreçleri gider
            }
        }
        "baslik" => {
            if let Some(w) = app.get_webview_window(ad) {
                let _ = w.set_title(m["s"].as_str().unwrap_or("Moorline"));
            }
        }
        "js" => {
            let no = m["no"].as_u64().unwrap_or(0);
            let kod = m["kod"].as_str().unwrap_or("null");
            match app.get_webview_window(ad) {
                Some(w) => {
                    let _ = w.eval(format!(
                        "(async()=>{{let r=null;try{{r=await ({kod})}}catch(e){{}}\
                         window.__TAURI_INTERNALS__.invoke('js_sonuc',{{no:{no},r:r===undefined?null:r}})}})()"
                    ));
                }
                None => olay(app, json!({"cevap": no, "r": null})),
            }
        }
        // ayar.json'un tek sahibi burası: Python goz.ayar_oku / ayar_yaz buraya sorar
        "ayar" => {
            let r = match m["yaz"].as_object() {
                Some(a) => kabuk::ayar_yaz(a.clone()),
                None => kabuk::ayar_oku(),
            };
            olay(app, json!({"cevap": m["no"], "r": r}));
        }
        // Göz dinleyicisi açıldı/kapandı: ağ uçlarını burası dinler, iş uçları Python iç sunucusunda
        "sunucu" => {
            let r = if m["ac"].as_bool() == Some(true) {
                let p = |k: &str| m[k].as_u64().unwrap_or(0) as u16;
                sunucu::ad_bildir(m["ad"].as_str().unwrap_or(""));
                let a = sunucu::Ayar {
                    port: p("port"),
                    yerel_port: p("yerel_port"),
                    deneme: m["deneme"].as_bool().unwrap_or(false),
                    ic_port: p("ic_port"),
                    ic_jeton: m["ic_jeton"].as_str().unwrap_or("").into(),
                };
                let (port, deneme) = (a.port, a.deneme);
                match sunucu::ac(a) {
                    Ok(()) => {
                        if port == 8787 && !deneme {
                            // deneme / başka portta Bonjour yok: telefon gerçek Göz'ü bulsun
                            duyuru::baslat(port, sunucu::ad());
                        }
                        json!({"ok": true})
                    }
                    Err(h) => json!({"hata": h}),
                }
            } else {
                duyuru::dur();
                sunucu::kapat();
                json!({"ok": true})
            };
            olay(app, json!({"cevap": m["no"], "r": r}));
        }
        "dialog" => {
            let a = app.clone();
            std::thread::spawn(move || {
                let r = diyalog(&a, &m);
                olay(&a, json!({"cevap": m["no"], "r": r}));
            });
        }
        _ => {}
    }
}

// ---------- tepsi ----------

fn tepsi(app: &AppHandle) {
    let kur = || -> tauri::Result<()> {
        let menu = Menu::with_items(app, &[
            &MenuItem::with_id(app, "ac", "Aç", true, None::<&str>)?,
            &MenuItem::with_id(app, "cik", "Tamamen kapat", true, None::<&str>)?,
        ])?;
        TrayIconBuilder::with_id("tepsi")
            .icon(app.default_window_icon().cloned().unwrap())
            .tooltip("Moorline")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, e| match e.id().as_ref() {
                "ac" => ana_ac(app),
                "cik" => cik(app),
                _ => {}
            })
            .on_tray_icon_event(|t, e| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                    ana_ac(t.app_handle());
                }
            })
            .build(app)?;
        Ok(())
    };
    let _ = kur();
}

/// Tamamen kapat: Python kapanışı yapar (sayfalar, Kumanda) ve çıkar; okuyucu EOF görünce uygulama biter.
fn cik(app: &AppHandle) {
    if CIKIYOR.swap(true, Ordering::SeqCst) { return; }
    let a = app.clone();
    std::thread::spawn(move || {
        wake::kapat();goz_is::kapat();sunucu::kapat();
        duyuru::dur(); // Bonjour kaydı süreçten önce silinsin
        if yan(&a).giris.lock().unwrap().is_none(){a.exit(0);return}
        olay(&a, json!({"olay": "cik"}));
        std::thread::sleep(Duration::from_secs(6)); // takılırsa
        if let Some(p)=yan(&a).surec.lock().unwrap().as_mut(){let _=p.kill();}
        a.exit(0);
    });
}

// ---------- yan süreç ----------

fn yan_baslat() -> std::io::Result<Child> {
    // Geçici (madde 3'e kadar): pc/ ve Python. MOORLINE_PC / MOORLINE_PY ezer.
    let kok = std::env::var_os("MOORLINE_PC")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "\\..\\pc")));
    let py = std::env::var_os("MOORLINE_PY").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
            .join(r"Microsoft\WindowsApps\PythonSoftwareFoundation.Python.3.13_qbz5n2kfra8p0\pythonw.exe")
    });
    Command::new(py)
        .env("MOORLINE_GOZ_RUST","1")
        .env("MOORLINE_WAKE_RUST","1")
        .arg(kok.join("yan.py"))
        .args(std::env::args().skip(1)) // --deneme vb.
        .current_dir(&kok)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn()
}

fn main() {
    let args:Vec<String>=std::env::args().skip(1).collect();
    if args.first().is_some_and(|a|a=="--wake-gonder") {
        let (cihaz,yollar)=if args.get(1).is_some_and(|a|a=="--cihaz") {
            let Some(c)=args.get(2).filter(|s|goz::re(r"^[a-z0-9-]{1,32}$").is_match(s))else{return};(c.as_str(),&args[3..])
        }else{("",&args[1..])};
        if wake::spool_yaz(yollar,cihaz).is_err(){return}
    }
    if !kabuk::tek_ornek() {
        return; // başka Moorline/Helm açık: o öne geldi
    }
    let mut surec = yan_baslat().ok();
    let giris=surec.as_mut().and_then(|s|s.stdin.take());let cikis=surec.as_mut().and_then(|s|s.stdout.take());
    let b = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Yan {
            giris: Mutex::new(giris),
            surec: Mutex::new(surec),
            bekleyen: Mutex::default(),
            sayac: AtomicU64::new(1),
            csp: Mutex::default(),
            harita: Mutex::new(json!({})),
        })
        .register_uri_scheme_protocol("moorline", |c, istek| sun(c.app_handle(), istek))
        .invoke_handler(tauri::generate_handler![kopru, js_sonuc])
        .setup(move |app| {
            let app = app.handle().clone();
            let _ = APP.set(app.clone());
            // Kumanda her zaman Moorline'la başlar, Moorline'la biter (deneme kipinde yok; MOORLINE_KUMANDA denemede açar)
            if !std::env::args().any(|a|a=="--wake"||a=="--wake-gonder") {kumanda_baslat();}
            let a = app.clone();
            kabuk::goster_bekle(move || ana_ac(&a));
            let a = app.clone();
            sunucu::haber_bagla(move |v| {olay(&a, v);std::thread::spawn(wake_sagtik::yenile);});
            let a = app.clone();
            sunucu::kopru_bagla(move |yol, args| ana_kopru(&a, yol, args));
            sunucu::ad_bildir(&std::env::var("COMPUTERNAME").unwrap_or_else(|_|"pc".into()));
            goz_is::baslat();goz_ag_ac();
            wake::baslat(&app);
            if cikis.is_none(){
                kabuk::hazir(&["goz".into(),"wake".into()]);sunucu::ad_bildir(&std::env::var("COMPUTERNAME").unwrap_or_else(|_|"pc".into()));
                let y=yan(&app);*y.csp.lock().unwrap()="default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: http://127.0.0.1:*; media-src 'self' blob: http://127.0.0.1:*; connect-src 'self' ipc: http://ipc.localhost http://127.0.0.1:*; font-src 'self' data:; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'".into();
                *y.harita.lock().unwrap()=goz::harita();y.harita.lock().unwrap()["wake"]=wake::harita();drop(y);goz_ag_ac();goz_is::baslat();tepsi(&app);if !std::env::args().any(|a|a=="--wake"||a=="--wake-gonder"){ana_ac(&app);}return Ok(())
            }
            let cikis=cikis.unwrap();
            std::thread::spawn(move || {
                for satir in BufReader::new(cikis).lines() {
                    let Ok(m) = satir.map(|s| serde_json::from_str::<Value>(&s).unwrap_or_default()) else { break };
                    if let Some(id) = m.get("id").and_then(Value::as_u64) {
                        let tx = yan(&app).bekleyen.lock().unwrap().remove(&id);
                        if let Some(tx) = tx {
                            let _ = tx.send(match m.get("h") {
                                Some(h) => Err(h.as_str().unwrap_or("hata").to_string()),
                                None => Ok(m.get("r").cloned().unwrap_or_default()),
                            });
                        }
                    } else {
                        komut(&app, m);
                    }
                }
                *yan(&app).giris.lock().unwrap()=None;
                yan(&app).bekleyen.lock().unwrap().clear();
                if CIKIYOR.load(Ordering::SeqCst){app.exit(0);return}
                goz_ag_ac();
                kayit("Python arka ucu kapandı; Rust Göz çalışmaya devam ediyor");
            });
            Ok(())
        });
    // D madde 6: imzalı güncelleme (tauri.conf.json plugins.updater pubkey + endpoints gerekir)
    #[cfg(feature = "guncelleme")]
    let b = b.plugin(tauri_plugin_updater::Builder::new().build());
    b.build(tauri::generate_context!())
        .expect("tauri")
        .run(|_, e| {
            if let RunEvent::ExitRequested { code: None, api, .. } = e {
                api.prevent_exit(); // son pencere kapandı: tepside kal
            }
        });
}
