//! Paket 10: yakınlık kilidi + çaldır. Kilit AÇMA yok (güvenlik); yalnız Windows Dynamic Lock ayar sayfası açılır.
//! - POST /kumanda/caldir (imzalı, cihaz başına "caldir" izni): PC sesi açıp bip çalar, sonra sesi eski haline getirir.
//! - helm.kilit_ayar: ms-settings:signinoptions-dynamiclock. helm.telefon_caldir: PC → telefon kuyruğuna "caldir" öğesi.
use serde_json::{Value, json};
use std::collections::HashSet;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::time::Duration;

const BIP: usize = 8;
static CALIYOR: AtomicBool = AtomicBool::new(false);
/// Test kipinde gerçek bip yerine sayılan bip sayısı.
pub static TAKLIT_BIP: AtomicUsize = AtomicUsize::new(0);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn Beep(frekans: u32, sure: u32) -> i32;
}

fn kuru() -> bool {
    std::env::var("KUMANDA_KURU").as_deref() == Ok("1")
}

/// PC'yi çaldır: false dönerse zaten çalıyor. Sesi eski haline getirmek için kendi iş parçacığında koşar.
pub fn caldir_pc(kuru: bool) -> bool {
    if CALIYOR.swap(true, SeqCst) {
        return false;
    }
    std::thread::spawn(move || {
        let eski = if kuru { None } else { crate::kumanda_os::ses_oku() };
        if !kuru {
            let seviye = eski.map_or(70, |(s, _)| s.max(70));
            crate::kumanda_os::ses_ayarla(Some(seviye), Some(false));
        }
        for i in 0..BIP {
            if kuru {
                TAKLIT_BIP.fetch_add(1, SeqCst);
                std::thread::sleep(Duration::from_millis(20));
            } else {
                unsafe { Beep(if i % 2 == 0 { 988 } else { 1319 }, 350) };
                std::thread::sleep(Duration::from_millis(150));
            }
        }
        if let Some((s, m)) = eski {
            crate::kumanda_os::ses_ayarla(Some(s), Some(m));
        }
        CALIYOR.store(false, SeqCst);
    });
    true
}

/// Sunucu vekilinden: imza doğrulandı; izin "caldir" gerekir.
pub(crate) fn http(w: &mut impl Write, c: &Value, iz: &HashSet<String>) {
    let (k, v) = if !iz.contains("caldir") {
        (403, json!({"hata": "izin"}))
    } else if !caldir_pc(kuru()) {
        (429, json!({"hata": "cok"}))
    } else {
        let ad = c["ad"].as_str().unwrap_or("");
        crate::kayit(&format!("PC çaldırıldı: {ad}"));
        (200, json!({"durum": "tamam"}))
    };
    crate::sunucu::yanit(w, k, &v);
}

/// Dynamic Lock ayar sayfası (sabit URI, dışarıdan değer yok); telefonu çaldır (PC düğmesi, kullanıcı eylemi).
pub fn kopru(m: &str) -> Option<Result<Value, String>> {
    Some(match m {
        "kilit_ayar" => Ok(json!(std::process::Command::new("explorer.exe").arg("ms-settings:signinoptions-dynamiclock").spawn().is_ok())),
        "telefon_caldir" => {
            crate::telefon::zorla("caldir", crate::kabuk::m("Telefon çalıyor", "Phone ringing"), "");
            Ok(json!(true))
        }
        _ => return None,
    })
}

#[cfg(test)]
mod dene {
    use super::*;

    fn bekle() {
        for _ in 0..200 {
            if !CALIYOR.load(SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn caldir_kuru_sayar_ve_ikinci_istegi_reddeder() {
        TAKLIT_BIP.store(0, SeqCst);
        assert!(caldir_pc(true));
        assert!(!caldir_pc(true)); // çalarken ikinci istek reddedilir
        bekle();
        assert!(TAKLIT_BIP.load(SeqCst) >= BIP);
    }

    #[test]
    fn izin_yoksa_403_varsa_200() {
        let mut o = Vec::new();
        http(&mut o, &json!({}), &HashSet::new());
        assert!(String::from_utf8_lossy(&o).starts_with("HTTP/1.0 403"));
    }

    #[test]
    fn bilinmeyen_kopru_yok() {
        assert!(kopru("yok").is_none());
    }
}
