//! Moorline.exe (Tauri 2) — D madde 1: kabuk. Pencere, tepsi, moorline:// protokolü (gömülü arayüz + ilham/), köprü.
//! Arka uç şimdilik Python yan süreci (pc/yan.py): satır başına JSON, stdin/stdout. Sözleşme yan.py başında.
//! Pencere kapanınca (tepsi) WebView tamamen yok edilir; tepsiden açınca yeniden kurulur. Tek örnek: yan.py (helm.tek_ornek).
#![windows_subsystem = "windows"]

use serde_json::{Value, json};
use std::{
    borrow::Cow,
    collections::HashMap,
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{Mutex, atomic::{AtomicU64, Ordering}, mpsc},
    time::Duration,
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
    giris: Mutex<ChildStdin>,
    surec: Mutex<Child>,
    bekleyen: Mutex<HashMap<u64, mpsc::Sender<Result<Value, String>>>>,
    sayac: AtomicU64,
    veri: Mutex<PathBuf>, // ilham/ buradan (Python bildirir: goz.VERI)
    csp: Mutex<String>,   // helm.CSP + Tauri IPC
}

impl Yan {
    fn yaz(&self, v: Value) {
        let mut g = self.giris.lock().unwrap();
        let _ = writeln!(g, "{v}").and_then(|_| g.flush());
    }
}

fn yan(app: &AppHandle) -> State<'_, Yan> {
    app.state::<Yan>()
}

/// JS -> Python: window.pywebview.api.<yol>(...args); pencere etiketi hangi arka uç nesnesi olduğunu söyler.
#[tauri::command]
async fn kopru(w: WebviewWindow, yan: State<'_, Yan>, yol: String, args: Value) -> Result<Value, String> {
    let id = yan.sayac.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = mpsc::channel();
    yan.bekleyen.lock().unwrap().insert(id, tx);
    yan.yaz(json!({"id": id, "ad": w.label(), "yol": yol, "args": args}));
    tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(Err("arka uç kapandı".into())))
        .await
        .map_err(|e| e.to_string())?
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
            std::fs::read(yan(app).veri.lock().unwrap().join(yol)).ok().map(Cow::Owned)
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
    let ad = m["ad"].as_str().unwrap_or("ana").to_string();
    if let Some(w) = app.get_webview_window(&ad) {
        // açık: öne getir (tek örnek / tepsi "Aç")
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let sayi = |k: &str, d: f64| m[k].as_f64().unwrap_or(d);
    let evet = |k: &str, d: bool| m[k].as_bool().unwrap_or(d);
    // MOORLINE_GIZLI: ekransız deneme/ölçüm, pencere hiç görünmez (WebView yine kurulur)
    let gizli = evet("gizli", false) || std::env::var_os("MOORLINE_GIZLI").is_some();
    let url = format!("moorline://localhost/{}", m["url"].as_str().unwrap_or("arayuz.html"));
    let mut b = WebviewWindowBuilder::new(app, &ad, WebviewUrl::CustomProtocol(url.parse().unwrap()))
        .title(m["baslik"].as_str().unwrap_or("Moorline"))
        .inner_size(sayi("w", 1100.0), sayi("h", 720.0))
        .min_inner_size(m["min"][0].as_f64().unwrap_or(200.0), m["min"][1].as_f64().unwrap_or(100.0))
        .visible(!gizli)
        .focused(!gizli && evet("odak", true))
        .decorations(!evet("cercevesiz", false))
        .resizable(evet("boyut", true))
        .always_on_top(evet("ustte", false))
        .maximized(!gizli && evet("max", false))
        .drag_and_drop(false) // HTML5 sürükle-bırak (Kumanda sıralama, Wake kartı) WebView'de kalsın
        .initialization_script(KOPRU_JS.replace("__HARITA__", &m["harita"].to_string()))
        .on_page_load(|w, p| {
            if p.event() == PageLoadEvent::Finished {
                olay(w.app_handle(), json!({"olay": "yuklendi", "ad": w.label()}));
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
            // ana pencere: kapanma iptal, arayüz sorar (tepsi / şimdi / bitince); yer kaydı Python'da
            WindowEvent::CloseRequested { api, .. } if w2.label() == "ana" => {
                api.prevent_close();
                let s = w2.scale_factor().unwrap_or(1.0);
                let p = w2.outer_position().map(|p| p.to_logical::<f64>(s)).unwrap_or_default();
                let b = w2.inner_size().map(|b| b.to_logical::<f64>(s)).unwrap_or_default();
                olay(app, json!({"olay": "kapaniyor", "ad": "ana", "x": p.x, "y": p.y, "w": b.width, "h": b.height,
                                  "max": w2.is_maximized().unwrap_or(false)}));
            }
            WindowEvent::Destroyed => olay(app, json!({"olay": "kapandi", "ad": w2.label()})),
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
            olay(&app, json!({"olay": "birak", "ad": ad, "yollar": yollar, "x": m["payload"]["x"], "y": m["payload"]["y"]}));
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
            *yan(app).veri.lock().unwrap() = PathBuf::from(m["veri"].as_str().unwrap_or("."));
            *yan(app).csp.lock().unwrap() = m["csp"].as_str().unwrap_or("").replace(
                "connect-src 'self'",
                "connect-src 'self' ipc: http://ipc.localhost",
            );
            let a = app.clone();
            let _ = app.run_on_main_thread(move || tepsi(&a));
        }
        "ac" => pencere_ac(app, &m),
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
                "ac" => olay(app, json!({"olay": "goster"})),
                "cik" => cik(app),
                _ => {}
            })
            .on_tray_icon_event(|t, e| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                    olay(t.app_handle(), json!({"olay": "goster"}));
                }
            })
            .build(app)?;
        Ok(())
    };
    let _ = kur();
}

/// Tamamen kapat: Python kapanışı yapar (sayfalar, Kumanda) ve çıkar; okuyucu EOF görünce uygulama biter.
fn cik(app: &AppHandle) {
    olay(app, json!({"olay": "cik"}));
    let a = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(6)); // takılırsa
        let _ = yan(&a).surec.lock().unwrap().kill();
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
    let mut surec = match yan_baslat() {
        Ok(s) => s,
        Err(_) => std::process::exit(1),
    };
    let (giris, cikis) = (surec.stdin.take().unwrap(), surec.stdout.take().unwrap());
    let b = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Yan {
            giris: Mutex::new(giris),
            surec: Mutex::new(surec),
            bekleyen: Mutex::default(),
            sayac: AtomicU64::new(1),
            veri: Mutex::default(),
            csp: Mutex::default(),
        })
        .register_uri_scheme_protocol("moorline", |c, istek| sun(c.app_handle(), istek))
        .invoke_handler(tauri::generate_handler![kopru, js_sonuc])
        .setup(move |app| {
            let app = app.handle().clone();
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
                app.exit(0); // Python bitti (tek örnek ikincisi, Tamamen kapat ya da çöktü)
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
