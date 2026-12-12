//! Paket 8, tepsi açılır paneli: tepsi simgesine sol tık → saatin üstünde çerçevesiz küçük pencere (pc/helm/tepsi.html).
//! İçinde iPhone durumu (eşleşme + pil + Wake çevrimiçi), son aktarım (Wake giden/gelen) ve 3 hızlı eylem:
//! Gönder (Wake dosya seçici), Ekran karesi (PC ekranı → JPEG → Wake ile telefona), Kilitle (PC'yi kilitler).
//! Odak kaybedince kapanır. Ekransız görüntü kabulü: py -3.11 pc/tests/tepsi_ekran_dene.py. Yalnız yerel köprü ("tepsi" etiketli pencere); ağa yeni uç açmaz, gönderim Wake'in
//! eşleşmiş-cihaz yolundan gider. Deneme kipinde eylemler yapılmaz, sayaçla sayılır.

use serde_json::{Value, json};
use std::{
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, WindowEvent};

const AD: &str = "tepsi";
const W: f64 = 320.0;
const H: f64 = 236.0;
const KENAR: f64 = 12.0;
/// Panel açıkken simgeye tık: önce odak kaybı kapatır, ardından gelen tık yeniden açmasın.
const SEKME: Duration = Duration::from_millis(350);

static KAPANIS: Mutex<Option<Instant>> = Mutex::new(None);
/// Deneme kipi eylem sayaçları: gonder, ekran, kilitle.
pub static SAYAC: [AtomicU64; 3] = [AtomicU64::new(0), AtomicU64::new(0), AtomicU64::new(0)];

fn yeni_kapandi(kapanis: Option<Instant>, simdi: Instant) -> bool {
    kapanis.is_some_and(|k| simdi.saturating_duration_since(k) < SEKME)
}

/// Fiziksel çalışma alanı (x, y, g, y) ve tık noktası → fiziksel pencere konumu (set_position(PhysicalPosition); mantıksal konum çok monitörde yanlış ekranı seçer). Panel simgeye ortalanır,
/// çalışma alanına sıkıştırılır: görev çubuğu altta/üstte/yanda olsun, saatin yanında kalır.
fn yer(alan: (f64, f64, f64, f64), nokta: (f64, f64), olcek: f64) -> (f64, f64) {
    let s = olcek.max(0.5);
    let (ax, ay, ag, ah) = alan;
    let (pw, ph, k) = (W * s, H * s, KENAR * s);
    let sik = |v: f64, alt: f64, ust: f64| v.min(ust).max(alt);
    let x = sik(nokta.0 - pw / 2.0, ax + k, ax + ag - pw - k);
    let y = sik(nokta.1 - ph / 2.0, ay + k, ay + ah - ph - k);
    (x, y)
}

/// Tepsi sol tık (fiziksel tık noktası).
pub fn tikla(app: &AppHandle, x: f64, y: f64) {
    if let Some(w) = app.get_webview_window(AD) {
        let _ = w.destroy();
        return;
    }
    if yeni_kapandi(*KAPANIS.lock().unwrap(), Instant::now()) {
        return;
    }
    let (alan, olcek) = match app.monitor_from_point(x, y).ok().flatten().or_else(|| app.primary_monitor().ok().flatten()) {
        Some(m) => {
            let a = m.work_area();
            ((a.position.x as f64, a.position.y as f64, a.size.width as f64, a.size.height as f64), m.scale_factor())
        }
        None => ((0.0, 0.0, x + W, y + H), 1.0),
    };
    let (px, py) = yer(alan, (x, y), olcek);
    let tema = crate::kabuk::ayar_oku().get("tema").and_then(Value::as_str).unwrap_or("sistem").to_string();
    let harita = json!({"durum": 0, "gonder": 0, "ekran": 0, "kilitle": 0, "ac": 0, "kapat": 0});
    crate::pencere_ac(
        app,
        &json!({"ad": AD, "baslik": "Moorline", "url": format!("helm/tepsi.html?tema={tema}&dil={}", crate::kabuk::dil()),
                "harita": harita, "w": W, "h": H, "x": px / olcek.max(0.5), "y": py / olcek.max(0.5), "min": [W, H],
                "cercevesiz": true, "boyut": false, "ustte": true, "renk": "#0B0C0E"}),
    );
    if let Some(w) = app.get_webview_window(AD) {
        let _ = w.set_position(tauri::PhysicalPosition::new(px.round() as i32, py.round() as i32));
        let _ = w.set_skip_taskbar(true);
        let _ = w.set_focus();
        let w2 = w.clone();
        w.on_window_event(move |e| {
            // tao, odak WebView2 alt penceresine geçince de Focused(false) yollar: kısa süre sonra ön plan
            // penceresinin kökü hâlâ panelse kapatma.
            if let WindowEvent::Focused(false) = e {
                let w3 = w2.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(150));
                    use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetForegroundWindow};
                    let on = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOT) };
                    if w3.hwnd().map_or(true, |h| h.0 != on.0) {
                        kapat(&w3);
                    }
                });
            }
        });
    }
}

fn kapat(w: &tauri::WebviewWindow) {
    *KAPANIS.lock().unwrap() = Some(Instant::now());
    let _ = w.destroy();
}

/// iPhone durumu + son aktarım: eşleşme özeti (sunucu::cihaz_durum()["eslesme"]) ve Wake durumu birleşir.
fn ozet(e: &Value, w: &Value) -> Value {
    let son = ["giden", "gelen"]
        .iter()
        .filter_map(|k| w[*k].get(0).map(|o| (*k, o)))
        .max_by(|a, b| a.1["zaman"].as_f64().unwrap_or(0.0).total_cmp(&b.1["zaman"].as_f64().unwrap_or(0.0)));
    json!({
        "var": e["var"] == true,
        "ad": e["kimlik"].as_str().unwrap_or(""),
        "pil": e["pil"]["seviye"],
        "sarj": e["pil"]["sarj"] == true,
        "cevrim": w["uygulama"] == true,
        "son": son.map(|(yon, o)| json!({"yon": yon, "ad": o["ad"], "boy": o["boy"],
            "durum": o["durum"].as_str().unwrap_or("tamam"), "zaman": o["zaman"]})),
        "simdi": w["simdi"],
    })
}

/// Eylem: deneme kipinde (ve birim testte) yalnız sayaç artar; gerçekte panel önce kapanır (ekran karesine girmesin).
fn eylem(app: Option<&AppHandle>, m: &str) -> Result<Value, String> {
    let i = match m {
        "gonder" => 0,
        "ekran" => 1,
        "kilitle" => 2,
        _ => return Err(format!("bilinmeyen tepsi eylemi: {m}")),
    };
    if cfg!(test) || crate::kabuk::deneme() {
        return Ok(json!(SAYAC[i].fetch_add(1, Ordering::SeqCst) + 1));
    }
    let Some(app) = app else { return Ok(json!(false)) };
    if let Some(w) = app.get_webview_window(AD) {
        kapat(&w);
    }
    match i {
        0 => crate::wake::kopru(app, "sec", &json!([])).map(|_| json!(true)),
        1 => {
            std::thread::sleep(Duration::from_millis(250)); // panel ekrandan silinsin
            let p = ekran_dosyasi().ok_or("yakalama")?;
            crate::wake::kopru(app, "ekle", &json!([[p]])).map(|_| json!(true))
        }
        _ => {
            crate::kumanda_os::kilitle();
            Ok(json!(true))
        }
    }
}

/// Tüm sanal masaüstü → JPEG → %APPDATA%\Moorline\ekran-kareleri\Moorline-YYYYMMDD-HHMMSS.jpg (Wake buradan gönderir).
fn ekran_dosyasi() -> Option<String> {
    use crate::ekran_karesi::{jpeg, sanal, yakala};
    let (b, _, _) = yakala(sanal()).and_then(|(g, h, p)| jpeg(g, h, &p))?;
    let k = crate::kabuk::VERI.join("ekran-kareleri");
    std::fs::create_dir_all(&k).ok()?;
    let p = k.join(format!("Moorline-{}.jpg", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    std::fs::write(&p, b).ok()?;
    crate::kayit(&format!("tepsi: ekran karesi telefona sıraya girdi {}", p.display()));
    Some(p.to_string_lossy().into_owned())
}

/// "tepsi" penceresinin köprüsü (main.rs kopru komutu etikete göre yönlendirir).
pub fn kopru(app: &AppHandle, m: &str) -> Result<Value, String> {
    match m {
        "durum" => {
            let w = crate::wake::kopru(app, "durum", &json!([]))?;
            Ok(ozet(&crate::sunucu::cihaz_durum()["eslesme"], &w))
        }
        "ac" => {
            if let Some(w) = app.get_webview_window(AD) {
                kapat(&w);
            }
            crate::ana_ac(app);
            Ok(json!(true))
        }
        "kapat" => {
            if let Some(w) = app.get_webview_window(AD) {
                kapat(&w);
            }
            Ok(json!(true))
        }
        _ => eylem(Some(app), m),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sekme_tiki_yeniden_acmaz() {
        let t = Instant::now();
        assert!(!yeni_kapandi(None, t));
        assert!(yeni_kapandi(Some(t), t + Duration::from_millis(100)));
        assert!(!yeni_kapandi(Some(t), t + Duration::from_millis(400)));
    }

    #[test]
    fn konum_saatin_ustunde() {
        // 1920x1080, alt görev çubuğu 48 px, saat (1850, 1056) → sağ alt köşe, alanın içinde
        let (x, y) = yer((0.0, 0.0, 1920.0, 1032.0), (1850.0, 1056.0), 1.0);
        assert_eq!((x, y), (1920.0 - W - KENAR, 1032.0 - H - KENAR));
        // üst görev çubuğu: üstte
        let (_, y) = yer((0.0, 48.0, 1920.0, 1032.0), (1850.0, 20.0), 1.0);
        assert_eq!(y, 48.0 + KENAR);
        // sol görev çubuğu: solda, tık yüksekliğine ortalı
        let (x, y) = yer((60.0, 0.0, 1860.0, 1080.0), (30.0, 900.0), 1.0);
        assert_eq!((x, y), (60.0 + KENAR, 900.0 - H / 2.0));
        // %150 ölçek: sonuç fiziksel, panel (ölçekli boyut) alan içinde
        let (x, y) = yer((0.0, 0.0, 2880.0, 1548.0), (2800.0, 1580.0), 1.5);
        assert_eq!((x, y), (2880.0 - (W + KENAR) * 1.5, 1548.0 - (H + KENAR) * 1.5));
        // ikinci monitör negatif koordinatta
        let (x, _) = yer((-1920.0, 0.0, 1920.0, 1040.0), (-40.0, 1060.0), 1.0);
        assert_eq!(x, -W - KENAR);
    }

    #[test]
    fn ozet_son_aktarim_en_yeni() {
        let e = json!({"var": true, "kimlik": "iPhone", "pil": {"seviye": 81, "sarj": true, "dolu": false}});
        let w = json!({"uygulama": true, "simdi": 100.0,
            "giden": [{"ad": "a.pdf", "boy": 10, "durum": "gitti", "zaman": 50.0}],
            "gelen": [{"ad": "IMG_1.HEIC", "boy": 20, "zaman": 90.0}]});
        let o = ozet(&e, &w);
        assert_eq!(o["ad"], "iPhone");
        assert_eq!(o["pil"], 81);
        assert_eq!(o["sarj"], true);
        assert_eq!(o["cevrim"], true);
        assert_eq!(o["son"]["yon"], "gelen");
        assert_eq!(o["son"]["ad"], "IMG_1.HEIC");
        assert_eq!(o["son"]["durum"], "tamam");
        let bos = ozet(&json!({"var": false, "kimlik": "", "pil": null}), &json!({"giden": [], "gelen": []}));
        assert_eq!(bos["var"], false);
        assert!(bos["son"].is_null() && bos["pil"].is_null());
    }

    #[test]
    fn eylemler_denemede_sayilir() {
        let once: Vec<u64> = SAYAC.iter().map(|s| s.load(Ordering::SeqCst)).collect();
        for m in ["gonder", "ekran", "kilitle", "kilitle"] {
            assert!(eylem(None, m).is_ok());
        }
        assert!(eylem(None, "kapat-pc").is_err());
        let sonra: Vec<u64> = SAYAC.iter().map(|s| s.load(Ordering::SeqCst)).collect();
        assert_eq!([sonra[0] - once[0], sonra[1] - once[1], sonra[2] - once[2]], [1, 1, 2]);
    }
}
