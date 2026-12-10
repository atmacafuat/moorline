//! Ayarlar › "Dosyalar'da aç": PC'nin smb:// adresi + Windows paylaşım ayarlarını açma. Yalnız rehber; paylaşımı Windows yapar.
use serde_json::{json, Value};

/// helm.smb_adres → {"ip","url"}; helm.smb_ayar → Windows ağ gelişmiş ayarları (sabit URI, dışarıdan değer yok).
pub fn kopru(m: &str) -> Option<Result<Value, String>> {
    Some(match m {
        "smb_adres" => {
            let ip = crate::kumanda_os::lan_ip();
            let url = if ip.parse::<std::net::Ipv4Addr>().is_ok() { format!("smb://{ip}") } else { String::new() };
            Ok(json!({"ip": ip, "url": url}))
        }
        "smb_ayar" => Ok(json!(std::process::Command::new("explorer.exe")
            .arg("ms-settings:network-advancedsettings")
            .spawn()
            .is_ok())),
        _ => return None,
    })
}
