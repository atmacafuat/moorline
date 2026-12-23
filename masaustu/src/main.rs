//! Moorline.exe (Tauri 2) — D madde 1: kabuk. Pencere, tepsi, moorline:// protokolü (gömülü arayüz + ilham/), köprü.
//! Tüm sayfa köprüleri Rust içinde; C# araçları yalnız kullanımda başsız alt süreçtir.
#![windows_subsystem = "windows"]

pub mod ai;
mod duyuru;
mod dokunmatik;
mod ekran_karesi;
mod ffmpeg;
pub mod goz;
pub mod goz_is;
mod kabuk;
mod deck;
mod kumanda;
mod kumanda_os;
mod pano_gecmis;
mod sayfalar;
mod sistem;
mod yakinlik;
mod smb_rehber;
mod sunucu;
mod tepsi_panel;
mod telefon;
mod teshis;
mod uyandir;
mod uyanik;
mod toast;
mod wake;
mod wake_sagtik;

use serde_json::{Value, json};
use std::{
    borrow::Cow,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::SystemTime,
};
use tauri::{
    AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
    http::{Request, Response},
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    webview::PageLoadEvent,
    window::Color,
};

include!(concat!(env!("OUT_DIR"), "/varlik.rs"));
const KOPRU_JS: &str = include_str!("kopru.js");

/// "Bitince kapat": Rust kuyruğu, doğrulama ve yan işler bitince kapanır; tepside de korunur.
static BITINCE: AtomicBool = AtomicBool::new(false);
static CIKIYOR: AtomicBool = AtomicBool::new(false);
static KUMANDA_BASLADI: AtomicBool = AtomicBool::new(false);
fn kumanda_baslat() {
    if (!kabuk::deneme() || std::env::var_os("MOORLINE_KUMANDA").is_some())
        && !KUMANDA_BASLADI.swap(true, Ordering::SeqCst)
    {
        std::thread::spawn(|| {
            kumanda::calis(); // yalnız başlayamayınca döner (port ya da kilit başkasında)
            KUMANDA_BASLADI.store(false, Ordering::SeqCst); // "Başlat" yeniden denesin
        });
    }
}

static APP: OnceLock<AppHandle> = OnceLock::new();

fn ag_adini_bildir() {
    // goz.AD = platform.node(): NetBIOS ortam adı kısalabilir; DNS adı korunur.
    sunucu::ad_bildir(&kumanda_os::pc_adi());
}

// Yalnız deneme HTTP ucunun JS sonucu; üretim köprüsü ve Python ile ilişkisi yok.
static EVAL_BEKLEYEN: std::sync::LazyLock<
    Mutex<std::collections::HashMap<u64, std::sync::mpsc::Sender<Value>>>,
> = std::sync::LazyLock::new(Mutex::default);
#[tauri::command]
fn native_eval_sonuc(w: WebviewWindow, no: u64, r: Value) {
    if kabuk::deneme() && w.label() == "ana" {
        if let Some(tx) = EVAL_BEKLEYEN.lock().unwrap().remove(&no) {
            let _ = tx.send(r);
        }
    }
}
pub(crate) fn deneme_js(kod: &str) -> Value {
    if !kabuk::deneme() {
        return Value::Null;
    }
    let Some(w) = APP.get().and_then(|a| a.get_webview_window("ana")) else {
        return Value::Null;
    };
    static SAY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let no = SAY.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = std::sync::mpsc::channel();
    EVAL_BEKLEYEN.lock().unwrap().insert(no, tx);
    let _=w.eval(format!("(async()=>{{let r=null;try{{r=await ({kod})}}catch(e){{}}window.__TAURI_INTERNALS__.invoke('native_eval_sonuc',{{no:{no},r:r===undefined?null:r}})}})()"));
    let r = rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap_or(Value::Null);
    EVAL_BEKLEYEN.lock().unwrap().remove(&no);
    r
}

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
pub fn goz_ag_bildir() {
    if let Some(app) = APP.get() {
        olay(app, json!({"olay":"goz_ag","acik":sunucu::acik()}));
    }
}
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
/// Başka uygulama panoyu kısa süre tutabilir: en çok 11 deneme, aralarda 50 ms (toplam ~500 ms).
fn yeniden_dene(mut f: impl FnMut() -> bool) -> bool {
    (0..11).any(|i| {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        f()
    })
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
        if !yeniden_dene(|| OpenClipboard(0) != 0) {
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
    tauri::async_runtime::spawn_blocking(move || {
        if ad == "ana" {
            ana_kopru(&app, &yol, args)
        } else if ad == "tepsi" {
            tepsi_panel::kopru(&app, &yol)
        } else if ad.starts_with('k') {
            wake::k_kopru(&app, &ad, &yol, &args)
        } else {
            Err("bilinmeyen pencere".into())
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Göz durumu Rust'tan; eşleşme penceresi üstüne birleştirilir. Bilinmeyen yol açık hata döner.
fn goz_durum(app: &AppHandle, yol: &str, args: Value) -> Result<Value, String> {
    let mut r =
        goz::kopru(app, yol, &args).unwrap_or_else(|| Err(format!("bilinmeyen köprü: {yol}")))?;
    if let Some(o) = r.as_object_mut() {
        o.insert("eslestirme".into(), sunucu::eslestirme_durum());
    }
    Ok(r)
}

/// Ana pencere köprüsü: Rust'ta yazılmış metot burada yanıtlanır, bilinmeyen metot reddedilir.
fn ana_kopru(app: &AppHandle, yol: &str, args: Value) -> Result<Value, String> {
    if let Some(r) = sayfalar::kopru(app, yol, &args) {
        return r;
    }
    if let Some(m) = yol.strip_prefix("wake.") {
        return wake::kopru(app, m, &args);
    }
    if kabuk::deneme() {
        if let Some((ad, m)) = yol.split_once('.') {
            if ad.starts_with('k') && ad[1..].chars().all(|c| c.is_ascii_digit()) {
                return wake::k_kopru(app, ad, m, &args);
            }
        }
    }
    if let Some(r) = yol.strip_prefix("helm.").and_then(|m| smb_rehber::kopru(m).or_else(|| yakinlik::kopru(m))) {
        return r;
    }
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
        "helm.dil" => {
            let ok = kabuk::dil_yaz(&s(0));
            if ok {
                tepsi_menu(app);
            }
            Ok(json!({"ok": ok, "dil": kabuk::dil()}))
        }
        "helm.kapat" if s(0) == "tepsi" => {
            // pencere ve WebView yok edilir, tepside yalnız Moorline.exe (bitince durumu Rust'ta korunur)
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
        "helm.teshis_duzelt" => Ok(teshis::duzelt(&s(0))),
        "helm.mesgul_ayrinti" => Ok(mesgul_ayrinti(app)),
        "helm.mesgul" => Ok(json!(goz_is::mesgul())),
        "helm.bagimliliklar" => Ok(kabuk::ayarlar()["bagimlilik"].clone()),
        "helm.surum" => Ok(json!(kabuk::surum())),
        "helm.guncel" => Ok(guncel_durum()),
        // Pano sayfası: PC'nin ve telefonların son 20 metin kopyası (yalnız bellek) ve geri kopyalama; yerel köprü, ağ ucu yok
        "helm.pano_gecmis" => Ok(pano_gecmis::liste(None)),
        "helm.pano_kopyala" => Ok(json!(goz_pano(Some(&s(0))) == "ok")),
        #[cfg(feature = "guncelleme")]
        "helm.guncel_indir" => Ok(json!(guncel_indir(app))),
        #[cfg(feature = "guncelleme")]
        "helm.guncel_denetle" => Ok(guncel_denetle(app)),
        #[cfg(feature = "guncelleme")]
        "helm.guncel_kur" if GUNCEL.lock().unwrap().is_some() => {
            YENIDEN.store(true, Ordering::SeqCst);
            cik(app);
            Ok(json!(true))
        }
        "goz.cihaz_durum" => Ok(sunucu::cihaz_durum()),
        "goz.eslestirme_ac" => {
            if !sunucu::acik() {
                goz_ag_ac(); // ağ kapalıysa açılır (telefon bağlanabilsin)
            }
            let port = sunucu::ayar().map_or_else(kabuk::port, |a| a.port);
            sunucu::eslestirme_ac(port, &sunucu::yerel_ipler(), &sunucu::ad())
                .map_err(|e| e.to_string())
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
            sunucu::izin(&s(0), &s(1), args[2].as_bool().unwrap_or(false))
                .map_err(|e| e.to_string())?;
            durum()
        }
        "helm.bildirim" => Ok(telefon::bildirim_ayar(args.get(0).filter(|a| a.is_object()))),
        "goz.deneme_pano" if kabuk::deneme() => Ok(telefon::deneme_pano(args[0].as_str().map(String::from), args[1] == true)),
        "goz.deneme_ac" if kabuk::deneme() => Ok(telefon::deneme_ac()),
        "goz.deneme_toast" if kabuk::deneme() => {
            let t = kabuk::SON_TOAST.lock().unwrap();
            Ok(json!({"sayi": t.0, "son": t.1}))
        }
        "goz.deneme_sir_bitir" if kabuk::deneme() => {
            sunucu::eslestirme_bitir();
            Ok(json!(true))
        }
        "goz.durum" | "goz.anahtar" => goz_durum(app, yol, args),
        _ if yol.starts_with("goz.") => {
            goz::kopru(app, yol, &args).unwrap_or_else(|| Err(format!("bilinmeyen köprü: {yol}")))
        }
        _ => Err(format!("bilinmeyen köprü: {yol}")),
    }
}

/// Kapanış kutusu: bütün sayfaların yerel durumundan.
fn mesgul_ayrinti(app: &AppHandle) -> Value {
    let sayfalar = kabuk::K.lock().unwrap().sayfalar.clone();
    let mut d = serde_json::Map::new();
    for ad in sayfalar.iter().filter(|a| *a != "ayarlar") {
        if ad == "kumanda" {
            continue;
        } // Python Sayfa'da mesgul yok; JSON biçimi korunur.
        if ad == "goz" {
            d.insert(ad.clone(), json!(goz_is::mesgul()));
            continue;
        }
        if ad == "wake" {
            // yalnız süren aktarım: wake::mesgul açık küçük pencereleri de sayar
            let n = wake::kopru(app, "durum", &json!([])).map_or(0, |v| v["canli"].as_array().map_or(0, Vec::len));
            d.insert(ad.clone(), json!(n));
            continue;
        }
        d.insert(ad.clone(), json!(sayfalar::mesgul(ad)));
    }
    Value::Object(d)
}

/// "Bitince kapat" yalnız Göz işini bekler (Kamera ve İkinci ekran kendiliğinden bitmez).
fn bitince_kontrol(app: &AppHandle) {
    if BITINCE.load(Ordering::SeqCst) && goz_is::mesgul() == 0 {
        BITINCE.store(false, Ordering::SeqCst);
        cik(app);
    }
}

/// X: yer kaydı yapıldı; arayüz sorar (iş sürüyorsa "bitince" de). Arayüz yoksa doğrudan kapanır.
fn kapanis_sor(app: &AppHandle) {
    let m = mesgul_ayrinti(app);
    match app.get_webview_window("ana") {
        Some(w) => {
            let _ = w.eval(format!(
                "window.Helm ? Helm.kapanisSor({m}) : pywebview.api.helm.kapat('simdi')"
            ));
        }
        None => cik(app),
    }
}

/// Ana pencere (helm ana_ac): yoksa kurulur (tepsiden "Aç", ikinci örnek, eşleşme isteği), varsa öne gelir.
fn ana_ac(app: &AppHandle) {
    wake::tam_helm();
    kumanda_baslat();
    static V: OnceLock<u64> = OnceLock::new(); // arayüz dosyaları exe'ye gömülü: sürüm sorgusu süreç başına bir kez
    let v = V.get_or_init(|| {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    });
    let yer = kabuk::pencere_yeri();
    let mut harita = sayfalar::harita();
    if cfg!(feature = "guncelleme") {
        harita["helm"]["guncel_denetle"] = json!(0); // yoksa Ayarlar'daki denetle satırı da yok
    }
    let m = json!({"ad": "ana", "baslik": "Moorline", "url": format!("arayuz.html?v={v}&dil={}", kabuk::dil()),
                   "harita": harita, "w": yer["w"], "h": yer["h"], "x": yer["x"], "y": yer["y"],
                   "max": yer["max"], "min": [820, 560], "renk": "#0B0C0E"});
    pencere_ac(app, &m);
}

/// Pencere olayları doğrudan native görünürlük bildirimine dönüşür.
fn olay(app: &AppHandle, v: Value) {
    if v["olay"] == "cihaz" && v["istek"].is_object() {
        let onde = app
            .get_webview_window("ana")
            .is_some_and(|w| w.is_focused().unwrap_or(false));
        if !onde {
            ana_ac(app);
        }
        if let Some(w) = app.get_webview_window("ana") {
            let _ = w.eval("window.Helm&&Helm.cihazIstek&&Helm.cihazIstek()");
            if !onde {
                if let Ok(h) = w.hwnd() {
                    unsafe {
                        use windows::Win32::UI::WindowsAndMessaging::*;
                        let _ = FlashWindowEx(&FLASHWINFO {
                            cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
                            hwnd: windows::Win32::Foundation::HWND(h.0),
                            dwFlags: FLASHW_TRAY,
                            uCount: 6,
                            dwTimeout: 0,
                        });
                    }
                }
            }
        }
        if !onde {
            kabuk::windows_bildirim(
                &format!(
                    "{} · {}",
                    v["istek"]["ad"].as_str().unwrap_or(""),
                    v["istek"]["ip"].as_str().unwrap_or("")
                ),
                kabuk::m("Telefon bağlanmak istiyor", "Phone wants to connect"),
            );
        }
    }
    if v["ad"].as_str().unwrap_or("ana") != "ana" {
        return;
    }
    let acik = match v["olay"].as_str().unwrap_or("") {
        "gosterildi" => Some(true),
        "tepsi" | "kapandi" => Some(false),
        "durum" => Some(!v["kucuk"].as_bool().unwrap_or(false)),
        _ => None,
    };
    if let (Some(acik), Some(w)) = (acik, app.get_webview_window("ana")) {
        let _ = w.eval(format!("window.Helm&&Helm.pencere({acik})"));
    }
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

fn sun(_app: &AppHandle, istek: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let yol = istek.uri().path().trim_start_matches('/');
    let govde: Option<Cow<'static, [u8]>> = match VARLIK.iter().find(|(a, _)| *a == yol) {
        Some((_, b)) => Some(Cow::Borrowed(*b)),
        // kareler kullanıcı verisinde (bugünkü bottle static_file ezmesiyle aynı): yalnız ilham/ altı, kaçış yok
        None if yol.starts_with("ilham/")
            && !yol
                .split('/')
                .any(|p| p.is_empty() || p == ".." || p.contains([':', '\\', '%'])) =>
        {
            std::fs::read(kabuk::VERI.join(yol)).ok().map(Cow::Owned)
        }
        None => None,
    };
    let csp = sayfalar::CSP;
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

// ---------- pencereler (yerel kabuk) ----------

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
            olay(
                app,
                json!({"olay": "durum", "ad": ad, "kucuk": false, "max": w.is_maximized().unwrap_or(false)}),
            );
        }
        return;
    }
    let sayi = |k: &str, d: f64| m[k].as_f64().unwrap_or(d);
    let evet = |k: &str, d: bool| m[k].as_bool().unwrap_or(d);
    // MOORLINE_GIZLI: ekransız deneme/ölçüm, pencere hiç görünmez (WebView yine kurulur)
    let gizli = evet("gizli", false) || std::env::var_os("MOORLINE_GIZLI").is_some();
    let sessiz = evet("wake_sessiz", false);
    let url = format!(
        "moorline://localhost/{}",
        m["url"].as_str().unwrap_or("arayuz.html")
    );
    let mut b =
        WebviewWindowBuilder::new(app, &ad, WebviewUrl::CustomProtocol(url.parse().unwrap()))
            .title(m["baslik"].as_str().unwrap_or("Moorline"))
            .inner_size(sayi("w", 1100.0), sayi("h", 720.0))
            .min_inner_size(
                m["min"][0].as_f64().unwrap_or(200.0),
                m["min"][1].as_f64().unwrap_or(100.0),
            )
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
                    if sessiz && !gizli {
                        wake_sagtik::sessiz_goster(&w);
                    }
                    olay(w.app_handle(), json!({"olay": "yuklendi", "ad": w.label()}));
                    if gizli && w.label() == "ana" {
                        // WebView gizli pencerede de "visible" der: arayüz görünmediğini bilsin (animasyonlar durur)
                        olay(
                            w.app_handle(),
                            json!({"olay": "durum", "ad": w.label(), "kucuk": true, "max": false}),
                        );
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
        Err(e) => {
            return olay(
                app,
                json!({"olay": "kapandi", "ad": ad, "hata": e.to_string()}),
            );
        }
    };
    birak_bagla(&w);
    let hwnd = w.hwnd().map(|h| h.0 as i64).unwrap_or(0);
    olay(app, json!({"olay": "gosterildi", "ad": ad, "hwnd": hwnd}));
    let (w2, son) = (w.clone(), Mutex::new((false, false)));
    w.on_window_event(move |e| {
        let app = w2.app_handle();
        match e {
            // ana pencere: kapanma iptal, yer kaydı burada, arayüz sorar (tepsi / şimdi / bitince; iş durumu Rust'tan)
            WindowEvent::CloseRequested { api, .. } if w2.label() == "ana" => {
                api.prevent_close();
                let s = w2.scale_factor().unwrap_or(1.0);
                let p = w2
                    .outer_position()
                    .map(|p| p.to_logical::<f64>(s))
                    .unwrap_or_default();
                let b = w2
                    .inner_size()
                    .map(|b| b.to_logical::<f64>(s))
                    .unwrap_or_default();
                kabuk::pencere_yeri_yaz(
                    p.x,
                    p.y,
                    b.width,
                    b.height,
                    w2.is_maximized().unwrap_or(false),
                );
                let a = app.clone();
                std::thread::spawn(move || kapanis_sor(&a));
            }
            WindowEvent::Destroyed => {
                if w2.label().starts_with('k') {
                    wake::kapandi(w2.label());
                }
                olay(app, json!({"olay": "kapandi", "ad": w2.label()}));
            }
            WindowEvent::Resized(_) if w2.label() == "ana" => {
                let yeni = (
                    w2.is_minimized().unwrap_or(false),
                    w2.is_maximized().unwrap_or(false),
                );
                let mut s = son.lock().unwrap();
                if *s != yeni {
                    *s = yeni;
                    olay(
                        app,
                        json!({"olay": "durum", "ad": "ana", "kucuk": yeni.0, "max": yeni.1}),
                    );
                }
            }
            _ => {}
        }
    });
}

/// kopru.js'in 'drop' mesajı: ek nesnelerdeki dosyaların tam yolu + bırakma noktası -> yerel Wake köprüsü.
fn birak_bagla(w: &WebviewWindow) {
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::*, WebMessageReceivedEventHandler, take_pwstr,
    };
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
    if std::env::var_os("MOORLINE_PENCERESIZ").is_some() {
        return Value::Null;
    }
    use tauri_plugin_dialog::DialogExt;
    let mut d = app.dialog().file();
    if let Some(w) = app.get_webview_window(m["ad"].as_str().unwrap_or("ana")) {
        d = d.set_parent(&w);
    }
    if let Some(k) = m["dizin"].as_str().filter(|k| !k.is_empty()) {
        d = d.set_directory(k);
    }
    for t in m["turler"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        // pywebview biçimi: "LUT (*.cube)" / "Uygulama (*.exe;*.bat)"
        let (ad, desen) = t.split_once(" (").unwrap_or((t, "*.*)"));
        let uz: Vec<&str> = desen
            .trim_end_matches(')')
            .split([';', ' '])
            .map(|p| p.trim_start_matches("*."))
            .collect();
        d = d.add_filter(ad, &uz);
    }
    let yol = |p: tauri_plugin_dialog::FilePath| p.to_string();
    match (m["tur"].as_u64(), m["coklu"].as_bool().unwrap_or(false)) {
        (Some(20), _) => d.blocking_pick_folder().map(|p| json!([yol(p)])),
        (Some(30), _) => d.blocking_save_file().map(|p| json!([yol(p)])),
        (_, true) => d
            .blocking_pick_files()
            .map(|l| json!(l.into_iter().map(yol).collect::<Vec<_>>())),
        _ => d.blocking_pick_file().map(|p| json!([yol(p)])),
    }
    .unwrap_or(Value::Null)
}

// ---------- tepsi ----------

fn menu_kur(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let m = kabuk::m;
    let ac = MenuItem::with_id(app, "ac", m("Aç", "Open"), true, None::<&str>)?;
    let cik = MenuItem::with_id(app, "cik", m("Tamamen kapat", "Quit"), true, None::<&str>)?;
    #[cfg(feature = "guncelleme")]
    if let Some((u, _)) = GUNCEL.lock().unwrap().as_ref() {
        let ad = format!("{} ({})", m("Güncelle ve yeniden başlat", "Update and restart"), u.version);
        let g = MenuItem::with_id(app, "guncelle", ad, true, None::<&str>)?;
        return Menu::with_items(app, &[&ac, &g, &cik]);
    }
    Menu::with_items(app, &[&ac, &cik])
}

/// Dil değişince tepsi menüsü yeni dille kurulur.
fn tepsi_menu(app: &AppHandle) {
    if let (Some(t), Ok(menu)) = (app.tray_by_id("tepsi"), menu_kur(app)) {
        let _ = t.set_menu(Some(menu));
    }
}

fn tepsi(app: &AppHandle) {
    let kur = || -> tauri::Result<()> {
        let menu = menu_kur(app)?;
        TrayIconBuilder::with_id("tepsi")
            .icon(app.default_window_icon().cloned().unwrap())
            .tooltip("Moorline")
            .menu(&menu)
            .show_menu_on_left_click(false)
            .on_menu_event(|app, e| match e.id().as_ref() {
                "ac" => ana_ac(app),
                "cik" => cik(app),
                #[cfg(feature = "guncelleme")]
                "guncelle" => {
                    let a = app.clone();
                    std::thread::spawn(move || tepsi_guncelle(&a)); // iş sorgusu ana iş parçacığını bekletmesin
                }
                _ => {}
            })
            .on_tray_icon_event(|t, e| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    position,
                    ..
                } = e
                {
                    tepsi_panel::tikla(t.app_handle(), position.x, position.y);
                }
            })
            .build(app)?;
        Ok(())
    };
    let _ = kur();
}

/// Tepsiden "Güncelle ve yeniden başlat": iş sürüyorsa arayüz sorar (pencere yeni kuruluyorsa "sor"u helm.guncel ile okur).
#[cfg(feature = "guncelleme")]
fn tepsi_guncelle(app: &AppHandle) {
    let s = GUNCEL.lock().unwrap().as_ref().map(|(u, _)| u.version.clone());
    let mesgul = mesgul_ayrinti(app).as_object().is_some_and(|m| m.values().any(|n| n.as_u64() > Some(0)));
    if let (Some(s), true) = (s, mesgul) {
        let vardi = app.get_webview_window("ana").is_some();
        guncel_yaz(app, json!({"d": "hazir", "s": s, "sor": true}));
        if vardi {
            guncel_durum(); // soruldu: sayfa yenilenince bir daha sorulmasın
        }
        return ana_ac(app);
    }
    YENIDEN.store(true, Ordering::SeqCst);
    cik(app)
}

/// Tamamen kapat: sayfalar en çok üç saniyede kapanır; iş tutamaçları çocukları götürür.
fn cik(app: &AppHandle) {
    if CIKIYOR.swap(true, Ordering::SeqCst) {
        return;
    }
    let a = app.clone();
    std::thread::spawn(move || {
        wake::kapat();
        goz_is::kapat();
        sunucu::kapat();
        duyuru::dur(); // Bonjour kaydı süreçten önce silinsin
        sayfalar::kapat();
        #[cfg(feature = "guncelleme")]
        guncelleme_kur(&a); // indirilmiş sürüm varsa kurar; kurulum süreci kapatır
        a.exit(0);
    });
}

// ---------- güncelleme (D madde 6) ----------
// Akış: açılıştan 15 sn sonra ve 12 saatte bir yalnız denetle (Ayarlar'dan elle de) → arayüzde küçük düğme (Helm.guncel) → basınca indir (ilerleme olayla)
// → "Yeniden başlat" kurar ve açar; "Sonra" hazır bekler, tepsiden Tamamen kapat kurar (açmadan).

/// Denetimde bulunan sürüm (henüz inmedi).
#[cfg(feature = "guncelleme")]
static BULUNAN: Mutex<Option<tauri_plugin_updater::Update>> = Mutex::new(None);
/// İndirilmiş güncelleme: çıkışta ya da "Yeniden başlat" ile kurulur.
#[cfg(feature = "guncelleme")]
static GUNCEL: Mutex<Option<(tauri_plugin_updater::Update, Vec<u8>)>> = Mutex::new(None);
/// "Yeniden başlat" seçildi: kurulumdan sonra açılsın.
#[cfg(feature = "guncelleme")]
static YENIDEN: AtomicBool = AtomicBool::new(false);
/// Arayüzün gördüğü durum: null | {d: var|iniyor|hazir|hata, s: sürüm, p: 0-100, k: hata türü (yok = indirme, kur, gecici), sor: bir kez sor}.
#[cfg(feature = "guncelleme")]
static GDURUM: Mutex<Value> = Mutex::new(Value::Null);

/// Özellik kapalıyken null: arayüz düğmeyi hiç göstermez.
fn guncel_durum() -> Value {
    #[cfg(feature = "guncelleme")]
    {
        let mut d = GDURUM.lock().unwrap();
        let v = d.clone();
        if let Some(o) = d.as_object_mut() {
            o.remove("sor");
        }
        v
    }
    #[cfg(not(feature = "guncelleme"))]
    Value::Null
}

#[cfg(feature = "guncelleme")]
fn guncel_yaz(app: &AppHandle, v: Value) {
    *GDURUM.lock().unwrap() = v.clone();
    guncel_bildir(app, &v);
}

/// Yalnız arayüze söyler; GDURUM'u kilit altında yazan yer bunu kullanır (sonradan ikinci yazış araya gireni ezerdi).
#[cfg(feature = "guncelleme")]
fn guncel_bildir(app: &AppHandle, v: &Value) {
    if let Some(w) = app.get_webview_window("ana") {
        let _ = w.eval(format!("window.Helm&&Helm.guncel&&Helm.guncel({v})"));
    }
}

/// Açılıştan 15 sn sonra, sonra 12 saatte bir denetler; indirmez. Ağ yoksa yalnız günlüğe yazar (düğme çıkmaz).
#[cfg(feature = "guncelleme")]
fn guncelleme_denetle(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Some(p) = gecici_kurulum() {
            kayit(&format!("kurulum yeri geçici klasörde: {}", p.display()));
        }
        std::thread::sleep(std::time::Duration::from_secs(15));
        loop {
            guncel_denetle(&app);
            std::thread::sleep(std::time::Duration::from_secs(12 * 3600));
        }
    });
}

/// Tek denetim (zamanlayıcı ve Ayarlar düğmesi): {d: yok|denetlenemedi} ya da arayüz durumu. İnen/inmiş sürüme dokunmaz.
#[cfg(feature = "guncelleme")]
fn guncel_denetle(app: &AppHandle) -> Value {
    use tauri_plugin_updater::UpdaterExt;
    // Denetim toplam 30 sn; indirmede toplam sınır yok, 30 sn hiç veri gelmezse kopmuş sayılır (ayar Update'e de geçer)
    let sn = std::time::Duration::from_secs(30);
    let kur = app.updater_builder().timeout(sn).configure_client(move |c| c.connect_timeout(sn).read_timeout(sn)).build();
    let u = match tauri::async_runtime::block_on(async { kur?.check().await }) {
        Ok(u) => u,
        Err(e) => {
            kayit(&format!("güncelleme denetlenemedi: {e}"));
            return json!({"d": "denetlenemedi"});
        }
    };
    // Geçen çıkışta kurulmaya çalışılan sürüm yine bulunduysa kurulum yarıda kalmıştır: bir kez söylenir
    let denenen = kabuk::ayar_oku().get("guncel_denenen").and_then(Value::as_str).unwrap_or("").to_string();
    if !denenen.is_empty() {
        denenen_yaz("");
    }
    let Some(u) = u else { return json!({"d": "yok"}) };
    let mut v = json!({"d": "var", "s": u.version});
    if denenen == u.version {
        kayit(&format!("güncelleme kurulmamış: {denenen}"));
        v = json!({"d": "hata", "s": u.version, "k": "kur"});
    }
    {
        let mut d = GDURUM.lock().unwrap();
        if matches!(d["d"].as_str(), Some("iniyor" | "hazir")) {
            return d.clone();
        }
        kayit(&format!("güncelleme var: {}", u.version));
        *BULUNAN.lock().unwrap() = Some(u);
        *d = v.clone();
    }
    guncel_bildir(app, &v);
    v
}

#[cfg(feature = "guncelleme")]
fn denenen_yaz(s: &str) {
    kabuk::ayar_yaz(serde_json::Map::from_iter([("guncel_denenen".into(), json!(s))]));
}

/// p, kok'un içinde mi (büyük/küçük harf ve kısa ad farkı önemsiz; klasör silinmişse yazıldığı gibi karşılaştırılır).
#[cfg(any(test, feature = "guncelleme"))]
fn icinde(p: &std::path::Path, kok: &std::path::Path) -> bool {
    let duz = |p: &std::path::Path| {
        let p = p.canonicalize().unwrap_or_else(|_| p.into());
        std::path::PathBuf::from(p.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase())
    };
    duz(p).starts_with(duz(kok))
}

/// Çalışan exe ya da kurucunun kayıtlı yeri (güncelleme oraya kurar) %TEMP% içindeyse o klasör.
#[cfg(feature = "guncelleme")]
fn gecici_kurulum() -> Option<std::path::PathBuf> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    let mut b = [0u16; 1024];
    let mut n = (b.len() * 2) as u32;
    // NSIS kurucusunun yazdığı anahtar: Software\<publisher>\<productName> (tauri.conf.json)
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, windows::core::w!(r"Software\optifor\Moorline"), None, RRF_RT_REG_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut n))
    };
    let kayitli = r.is_ok().then(|| String::from_utf16_lossy(&b[..n as usize / 2]).trim_end_matches('\0').trim_matches('"').into());
    [std::env::current_exe().ok(), kayitli].into_iter().flatten().find(|p| icinde(p, &std::env::temp_dir()))
}

/// Arayüzdeki düğme: bulunan sürümü indirir (var/hata durumunda; iniyor/hazırken bir şey yapmaz).
#[cfg(feature = "guncelleme")]
fn guncel_indir(app: &AppHandle) -> bool {
    let Some(u) = BULUNAN.lock().unwrap().clone() else { return false };
    {
        let mut d = GDURUM.lock().unwrap();
        if !matches!(d["d"].as_str(), Some("var" | "hata")) {
            return false;
        }
        if let Some(p) = gecici_kurulum() {
            kayit(&format!("güncelleme reddedildi, kurulum yeri geçici: {}", p.display()));
            let v = json!({"d": "hata", "s": u.version, "k": "gecici"});
            *d = v.clone();
            drop(d);
            guncel_bildir(app, &v);
            return false;
        }
        *d = json!({"d": "iniyor", "s": u.version, "p": 0});
    }
    guncel_bildir(app, &json!({"d": "iniyor", "s": u.version, "p": 0}));
    let app = app.clone();
    std::thread::spawn(move || {
        let s = u.version.clone();
        let (mut alinan, mut son) = (0u64, 0u64);
        let r = tauri::async_runtime::block_on(u.download(
            |n, t| {
                alinan += n as u64;
                let p = t.filter(|&t| t > 0).map_or(0, |t| (alinan * 100 / t).min(99));
                if p != son {
                    son = p;
                    guncel_yaz(&app, json!({"d": "iniyor", "s": s, "p": p}));
                }
            },
            || {},
        ));
        match r {
            Ok(b) => {
                kayit(&format!("güncelleme indi: {s}"));
                *GUNCEL.lock().unwrap() = Some((u, b));
                guncel_yaz(&app, json!({"d": "hazir", "s": s}));
                tepsi_menu(&app);
            }
            Err(e) => {
                kayit(&format!("güncelleme indirilemedi: {e}"));
                guncel_yaz(&app, json!({"d": "hata", "s": s}));
            }
        }
    });
    true
}

#[cfg(feature = "guncelleme")]
fn guncelleme_kur(app: &AppHandle) {
    if let Some((u, b)) = GUNCEL.lock().unwrap().take() {
        let yeniden = YENIDEN.load(Ordering::SeqCst);
        denenen_yaz(&u.version); // kurucu süreci kapatır: sonucu sonraki açılışta guncel_denetle görür
        if let Err(e) = u.restart_after_install(yeniden).install(b) {
            kayit(&format!("güncelleme kurulamadı: {e}"));
            denenen_yaz("");
            if std::env::var_os("MOORLINE_PENCERESIZ").is_none() {
                use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
                app.dialog()
                    .message(kabuk::m("Güncelleme kurulamadı", "Update could not be installed"))
                    .title("Moorline")
                    .kind(MessageDialogKind::Error)
                    .blocking_show(); // sayfalar kapandı: arayüz yerine sistem kutusu
            }
            if yeniden {
                // Eski sürüm yeniden açılır: tek örnek kilidi için stdin borusunun (bu sürecin) kapanmasını bekler
                let c = std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--yeniden").stdin(std::process::Stdio::piped()).spawn());
                std::mem::forget(c);
            }
        }
    }
}

/// Panik günlük satırı: yer + ileti, tek satır. Kullanıcı metni taşıyabilen kuyruk (dilimlenen metin, hata içindeki "…") kesilir.
fn panik_satiri(yer: &str, ileti: &str) -> String {
    let son = [" of `", "slicing `", "\""].iter().filter_map(|k| ileti.find(k)).min().unwrap_or(ileti.len());
    let ileti: String = ileti[..son].chars().map(|c| if c.is_control() { ' ' } else { c }).take(200).collect();
    format!("panik {yer}: {}", ileti.trim())
}

/// Çökme iz bıraksın. kayit() değil: onun kilidi panikleyen iş parçacığında olabilir.
fn panik_kaydi() {
    let onceki = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        use std::io::Write;
        let yer = p.location().map_or_else(String::new, |l| format!("{}:{}", l.file(), l.line()));
        let s = panik_satiri(&yer, p.payload_as_str().unwrap_or("?"));
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(kabuk::VERI.join("sunucu.log")) {
            let _ = write!(f, "{} {s}\r\n", chrono::Local::now().format("%d.%m %H:%M:%S"));
        }
        onceki(p);
    }));
}

#[cfg(test)]
mod dene {
    use super::*;

    #[test]
    fn pano_denemesi_sinirli() {
        let mut n = 0;
        assert!(yeniden_dene(|| { n += 1; n == 3 }));
        assert_eq!(n, 3);
        n = 0;
        let bas = std::time::Instant::now();
        assert!(!yeniden_dene(|| { n += 1; false }));
        assert_eq!(n, 11);
        assert!(bas.elapsed().as_millis() >= 500);
    }

    #[test]
    fn panik_kullanici_metni_yazmaz() {
        let ileti = |f: fn()| {
            let e = std::panic::catch_unwind(f).unwrap_err();
            e.downcast_ref::<String>().cloned().unwrap_or_default()
        };
        let a = panik_satiri("a.rs:1", &ileti(|| { let _ = &std::hint::black_box("ğizli metin")[1..]; }));
        assert!(a.starts_with("panik a.rs:1: ") && a.contains("char boundary") && !a.contains("izli"), "{a}");
        let b = panik_satiri("b.rs:2", &ileti(|| { Err::<(), _>("gizli".to_string()).unwrap() }));
        assert!(b.contains("Result::unwrap()") && !b.contains("gizli"), "{b}");
        assert_eq!(panik_satiri("c.rs:3", "iki\r\nsatır"), "panik c.rs:3: iki  satır");
    }

    #[test]
    fn gecici_yol() {
        let t = std::env::temp_dir();
        assert!(icinde(&t.join("yok-boyle-klasor"), &t.canonicalize().unwrap()) || t.to_string_lossy().contains('~'));
        assert!(icinde(std::path::Path::new(&t.to_string_lossy().to_uppercase()), &t));
        assert!(!icinde(std::path::Path::new(r"C:\Program Files\Moorline"), &t));
        assert!(!icinde(std::path::Path::new(r"C:\TempX\Moorline"), std::path::Path::new(r"C:\Temp")));
    }
}

fn main() {
    panik_kaydi();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--wake-gonder") {
        let (cihaz, yollar) = if args.get(1).is_some_and(|a| a == "--cihaz") {
            let Some(c) = args
                .get(2)
                .filter(|s| goz::re(r"^[a-z0-9-]{1,32}$").is_match(s))
            else {
                return;
            };
            (c.as_str(), &args[3..])
        } else {
            ("", &args[1..])
        };
        if wake::spool_yaz(yollar, cihaz).is_err() {
            return;
        }
    }
    if args.first().is_some_and(|a| a == "--yeniden") {
        let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
        std::thread::sleep(std::time::Duration::from_millis(500)); // boru kapandı, kilit de bırakılsın
    }
    if !kabuk::tek_ornek() {
        return; // başka Moorline/Helm açık: o öne geldi
    }
    let b = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("moorline", |c, istek| sun(c.app_handle(), istek))
        .invoke_handler(tauri::generate_handler![kopru, native_eval_sonuc])
        .setup(move |app| {
            let app = app.handle().clone();
            let _ = APP.set(app.clone());
            // Kumanda her zaman Moorline'la başlar, Moorline'la biter (deneme kipinde yok; MOORLINE_KUMANDA denemede açar)
            if !std::env::args().any(|a| a == "--wake" || a == "--wake-gonder") {
                kumanda_baslat();
            }
            let a = app.clone();
            kabuk::goster_bekle(move || ana_ac(&a));
            let a = app.clone();
            sunucu::haber_bagla(move |v| {
                olay(&a, v);
                std::thread::spawn(wake_sagtik::yenile);
            });
            let a = app.clone();
            sunucu::kopru_bagla(move |yol, args| ana_kopru(&a, yol, args));
            ag_adini_bildir();
            goz_is::baslat();
            pano_gecmis::baslat();
            goz_ag_ac();
            wake::baslat(&app);
            sayfalar::baslat();
            kabuk::hazir(&["bugun", "goz", "wake", "pano", "kumanda", "ekran", "kamera", "ses"].map(String::from));
            tepsi(&app);
            #[cfg(feature = "guncelleme")]
            guncelleme_denetle(&app);
            if !std::env::args().any(|a| a == "--wake" || a == "--wake-gonder") {
                ana_ac(&app);
            }
            Ok(())
        });
    // D madde 6: imzalı güncelleme (tauri.conf.json plugins.updater pubkey + endpoints gerekir)
    #[cfg(feature = "guncelleme")]
    let b = b.plugin(tauri_plugin_updater::Builder::new().build());
    b.build(tauri::generate_context!())
        .expect("tauri")
        .run(|_, e| {
            if let RunEvent::ExitRequested {
                code: None, api, ..
            } = e
            {
                api.prevent_exit(); // son pencere kapandı: tepside kal
            }
        });
}
