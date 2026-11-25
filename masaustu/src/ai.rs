//! İş sırasında kurulan HTTP istemcisi; Anthropic → Codex → Gemini. Denemede dış çağrı yok.
use crate::goz::{self, s};
use base64::Engine;
use serde_json::{Value, json};
use std::{
    fs,
    io::Read,
    path::PathBuf,
    process::Command,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
pub const MODEL: &str = "claude-sonnet-5-5";
pub const HAIKU: &str = "claude-haiku-5-5";
pub static API_HATA: Mutex<String> = Mutex::new(String::new());
static KREDI_YOK: AtomicBool = AtomicBool::new(false);
pub fn ortam(k: &str) -> String {
    let v = std::env::var(k).unwrap_or_default();
    if !v.is_empty() {
        return v.trim().into();
    }
    use windows::{Win32::System::Registry::*, core::HSTRING};
    unsafe {
        let mut b = [0u16; 8192];
        let mut n = (b.len() * 2) as u32;
        if RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from("Environment"),
            &HSTRING::from(k),
            RRF_RT_REG_SZ,
            None,
            Some(b.as_mut_ptr().cast()),
            Some(&mut n),
        )
        .is_ok()
        {
            return String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)])
                .trim()
                .into();
        }
    }
    String::new()
}
// keyring Windows backend: TargetName=Moorline, UserName=anthropic, blob UTF-16LE.
#[repr(C)]
struct Cred {
    flags: u32,
    tip: u32,
    hedef: *mut u16,
    aciklama: *mut u16,
    zaman: u64,
    boy: u32,
    veri: *mut u8,
    kalici: u32,
    adet: u32,
    ozellik: *mut std::ffi::c_void,
    takma: *mut u16,
    kullanici: *mut u16,
}
#[link(name = "advapi32")]
unsafe extern "system" {
    fn CredReadW(h: *const u16, t: u32, f: u32, c: *mut *mut Cred) -> i32;
    fn CredFree(p: *mut std::ffi::c_void);
    fn CredWriteW(c: *const Cred, f: u32) -> i32;
    fn CredDeleteW(h: *const u16, t: u32, f: u32) -> i32;
}
fn genis(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn api_anahtari() -> String {
    if crate::kabuk::deneme() {
        return String::new();
    }
    unsafe {
        let mut c = std::ptr::null_mut();
        if CredReadW(genis("Moorline").as_ptr(), 1, 0, &mut c) != 0 {
            let b = std::slice::from_raw_parts((*c).veri, (*c).boy as usize);
            let w: Vec<_> = b
                .chunks_exact(2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .collect();
            let k = String::from_utf16_lossy(&w);
            CredFree(c.cast());
            if !k.trim().is_empty() {
                return k.trim().into();
            }
        }
    }
    ortam("CLAUDE_KREDI_API_KEY")
}
pub fn anahtar_kaydet(k: &str) -> bool {
    let mut h = genis("Moorline");
    let mut u = genis("anthropic");
    let mut b: Vec<u8> = k.trim().encode_utf16().flat_map(u16::to_le_bytes).collect();
    let ok = unsafe {
        if b.is_empty() {
            CredDeleteW(h.as_ptr(), 1, 0) != 0
        } else {
            let c = Cred {
                flags: 0,
                tip: 1,
                hedef: h.as_mut_ptr(),
                aciklama: std::ptr::null_mut(),
                zaman: 0,
                boy: b.len() as u32,
                veri: b.as_mut_ptr(),
                kalici: 2,
                adet: 0,
                ozellik: std::ptr::null_mut(),
                takma: std::ptr::null_mut(),
                kullanici: u.as_mut_ptr(),
            };
            CredWriteW(&c, 0) != 0
        }
    };
    b.fill(0);
    if ok {
        KREDI_YOK.store(false, Ordering::SeqCst);
        API_HATA.lock().unwrap().clear()
    }
    ok
}
pub fn anahtar_gor(k: &str) {
    let iz = ring::digest::digest(&ring::digest::SHA256, k.as_bytes())
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>()[..8]
        .to_string();
    let a = crate::kabuk::ayar_oku();
    if a.get("anahtar_iz").and_then(Value::as_str) != Some(iz.as_str()) {
        crate::kabuk::ayar_yaz(serde_json::Map::from_iter([
            ("anahtar_iz".into(), json!(iz)),
            (
                "anahtar_ilk".into(),
                json!(chrono::Local::now().format("%Y-%m-%d").to_string()),
            ),
        ]));
    }
}
pub fn codex_yolu() -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .flat_map(|p| [p.join("codex.exe"), p.join("codex.cmd"), p.join("codex")])
        .find(|p| p.is_file())
}
pub fn codex_var() -> bool {
    codex_yolu().is_some()
}
pub fn istemci(sn: u64) -> Result<reqwest::blocking::Client, String> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(sn))
        .build()
        .map_err(|e| e.to_string())
}
pub fn indir(u: &str, sinir: u64) -> Result<Vec<u8>, String> {
    let mut r = istemci(20)?
        .get(u)
        .header("User-Agent", "Mozilla/5.0 (compatible; Goz/1.0)")
        .header("Accept-Language", "tr,en;q=0.8")
        .send()
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    let mut b = vec![];
    (&mut r)
        .take(sinir)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    Ok(b)
}
pub fn cagir(mut g: Value) -> Result<Value, String> {
    if crate::kabuk::deneme() {
        return Err(crate::kabuk::m("API anahtarı yok (deneme)", "No API key (trial)").into());
    }
    let a = goz::kisi();
    if a["ai_saglayici"] == "kapali" {
        return Err(crate::kabuk::m("AI kapalı (Ayarlar > AI)", "AI is off (Settings > AI)").into());
    }
    let t = a["aylik_tavan_dolar"]
        .as_f64()
        .or_else(|| a["aylik_tavan_dolar"].as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(0.);
    let tavan = t > 0. && goz::ilham_sayimi().1 >= t;
    let k = api_anahtari();
    if a["ai_saglayici"] == "codex" || k.is_empty() || KREDI_YOK.load(Ordering::SeqCst) || tavan {
        if tavan && !codex_var() {
            return Err(if crate::kabuk::dil() == "en" {
                format!("Monthly API cap (${t}) reached; raise it in Settings")
            } else {
                format!("Aylık API tavanı (${t}) aşıldı; Ayarlar'dan yükselt")
            });
        }
        if k.is_empty() && a["ai_saglayici"] != "codex" {
            *API_HATA.lock().unwrap() = crate::kabuk::m("API anahtarı yok, Codex ile", "No API key, using Codex").into();
        }
        if tavan {
            *API_HATA.lock().unwrap() = crate::kabuk::m("Aylık API tavanı aşıldı, Codex ile", "Monthly API cap reached, using Codex").into();
        }
        return yedek(&g);
    }
    let beta = g
        .as_object_mut()
        .unwrap()
        .shift_remove("betas")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(",");
    anahtar_gor(&k);
    let client = istemci(300)?;
    for tekrar in 0..3 {
        let mut req = client
            .post("https://api.anthropic.com/v1/messages")
            .header("x-api-key", &k)
            .header("anthropic-version", "2023-06-01")
            .json(&g);
        if !beta.is_empty() {
            req = req.header("anthropic-beta", &beta)
        }
        let r = req.send();
        let r = match r {
            Ok(r) => r,
            Err(_) if tekrar < 2 => {
                std::thread::sleep(Duration::from_millis(500 * (1 << tekrar)));
                continue;
            }
            Err(_) => return Err(crate::kabuk::m("API ulaşılamadı (bağlantı)", "API unreachable (connection)").into()),
        };
        let kod = r.status().as_u16();
        let v: Value = r.json().map_err(|_| crate::kabuk::m("API yanıtı çözülemedi", "Could not parse API response"))?;
        if kod == 401
            || kod == 403
            || (kod == 400 && s(&v["error"]["message"]).to_lowercase().contains("credit"))
        {
            KREDI_YOK.store(true, Ordering::SeqCst);
            *API_HATA.lock().unwrap() = if kod == 400 {
                crate::kabuk::m("API kredisi bitti, Codex ile", "API credit ran out, using Codex")
            } else {
                crate::kabuk::m(
                    "API anahtarı geçersiz ya da süresi doldu (CLAUDE_KREDI_API_KEY), Codex ile",
                    "API key invalid or expired (CLAUDE_KREDI_API_KEY), using Codex",
                )
            }
            .into();
            return yedek(&g);
        }
        if (kod == 429 || kod >= 500) && tekrar < 2 {
            std::thread::sleep(Duration::from_millis(500 * (1 << tekrar)));
            continue;
        }
        if kod >= 400 {
            return Err(if crate::kabuk::dil() == "en" { format!("API unreachable: HTTP {kod}") } else { format!("API ulaşılamadı: HTTP {kod}") });
        }
        if v["stop_reason"] == "refusal" {
            return Err(crate::kabuk::m("API isteği reddetti", "API refused the request").into());
        }
        API_HATA.lock().unwrap().clear();
        return Ok(v);
    }
    Err(crate::kabuk::m("API ulaşılamadı", "API unreachable").into())
}
fn yedek(g: &Value) -> Result<Value, String> {
    match codex(g) {
        Ok(v) => Ok(v),
        Err(e) => {
            let k = ortam("GEMINI_API_KEY");
            if k.is_empty() {
                Err(e)
            } else {
                crate::kayit("Codex düştü, Gemini ile");
                gemini(g, &k)
            }
        }
    }
}
fn sifir(model: &str, t: String) -> Value {
    json!({"content":[{"type":"text","text":t}],"usage":{"input_tokens":0,"output_tokens":0,"cache_read_input_tokens":0,"cache_creation_input_tokens":0},"model":model,"stop_reason":"end_turn"})
}
pub fn metin(v: &Value) -> String {
    v["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["type"] == "text")
        .map(|b| s(&b["text"]))
        .collect()
}
fn sistem(g: &Value) -> String {
    if let Some(t) = g["system"].as_str() {
        t.into()
    } else {
        g["system"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|b| s(&b["text"]))
            .collect::<Vec<_>>()
            .join("\n")
    }
}
fn bloklar(g: &Value) -> Vec<Value> {
    g["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|m| {
            if let Some(t) = m["content"].as_str() {
                vec![json!({"type":"text","text":t})]
            } else {
                m["content"].as_array().cloned().unwrap_or_default()
            }
        })
        .collect()
}
fn codex(g: &Value) -> Result<Value, String> {
    let dir = std::env::temp_dir().join(format!("moorline-ai-{}", crate::sunucu::yeni_id()));
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let sonuc = (|| {
        let mut parca = vec![sistem(g)];
        let mut resim = vec![];
        for b in bloklar(g) {
            if b["type"] == "text" {
                parca.push(s(&b["text"]).into())
            } else if b["type"] == "image" {
                let p = dir.join(format!("kare{}.jpg", resim.len() + 1));
                fs::write(
                    &p,
                    base64::engine::general_purpose::STANDARD
                        .decode(s(&b["source"]["data"]))
                        .map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
                resim.push(p)
            }
        }
        parca.push(format!("Dosya okuma, komut çalıştırma ya da düzenleme yapma; yalnız istenen metni yanıt olarak yaz.{}",if g.get("tools").is_some(){" Gerekirse web araması yap."}else{""}));
        let c = codex_yolu().ok_or(crate::kabuk::m("Codex bulunamadı", "Codex not found"))?;
        let mut cmd = Command::new(&c);
        cmd.args([
            "exec",
            "--skip-git-repo-check",
            "--ephemeral",
            "-s",
            "read-only",
            "-c",
            "model_reasoning_effort=low",
            "-C",
        ])
        .arg(&dir)
        .arg("-o")
        .arg(dir.join("yanit.txt"))
        .arg("-");
        for p in resim {
            cmd.arg("-i").arg(p);
        }
        let out = crate::goz_is::komut(&mut cmd, Some(parca.join("\n\n")), 600)?;
        let m = goz::metin(dir.join("yanit.txt")).trim().to_string();
        if !out.status.success() || m.is_empty() {
            return Err(crate::kabuk::m("Codex yedeği başarısız", "Codex fallback failed").into());
        }
        Ok(sifir("codex", m))
    })();
    let _ = fs::remove_dir_all(dir);
    sonuc
}
fn gemini(g: &Value, k: &str) -> Result<Value, String> {
    let parca:Vec<_>=bloklar(g).into_iter().filter_map(|b|match s(&b["type"]){"text"=>Some(json!({"text":b["text"]})),"image"=>Some(json!({"inline_data":{"mime_type":b["source"]["media_type"],"data":b["source"]["data"]}})),_=>None}).collect();
    let mut body = json!({"contents":[{"role":"user","parts":parca}]});
    let sys = sistem(g);
    if !sys.is_empty() {
        body["system_instruction"] = json!({"parts":[{"text":sys}]})
    }
    let r=istemci(180)?.post("https://generativelanguage.googleapis.com/v1beta/models/gemini-flash-lite-latest:generateContent").header("x-goog-api-key",k).json(&body).send().map_err(|_|crate::kabuk::m("Gemini bağlantısı başarısız", "Gemini connection failed"))?;
    if !r.status().is_success() {
        return Err(format!("Gemini {}", r.status().as_u16()));
    }
    let v: Value = r.json().map_err(|_| crate::kabuk::m("Gemini yanıtı çözülemedi", "Could not parse Gemini response"))?;
    let m = v["candidates"][0]["content"]["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| s(&p["text"]))
        .collect::<String>();
    if m.trim().is_empty() {
        Err(crate::kabuk::m("Gemini boş yanıt", "Gemini returned an empty response").into())
    } else {
        API_HATA.lock().unwrap().clear();
        Ok(sifir("gemini", m.trim().into()))
    }
}
pub fn maliyet(ys: &[Value], haiku: bool) -> Value {
    let mut k = json!({"model":ys.last().map(|v|v["model"].clone()).unwrap_or(Value::Null),"giris":0,"cikis":0,"onbellek_okuma":0,"onbellek_yazma":0,"arama":0});
    for y in ys {
        for (a, b) in [
            ("giris", "input_tokens"),
            ("cikis", "output_tokens"),
            ("onbellek_okuma", "cache_read_input_tokens"),
            ("onbellek_yazma", "cache_creation_input_tokens"),
        ] {
            k[a] = json!(k[a].as_u64().unwrap_or(0) + y["usage"][b].as_u64().unwrap_or(0));
        }
        k["arama"] = json!(
            k["arama"].as_u64().unwrap_or(0)
                + y["usage"]["server_tool_use"]["web_search_requests"]
                    .as_u64()
                    .unwrap_or(0)
        );
    }
    let f = if haiku {
        [0.1, 0.5, 0.01, 0.125]
    } else {
        [2., 10., 0.2, 2.5]
    };
    let toplam = ["giris", "cikis", "onbellek_okuma", "onbellek_yazma"]
        .iter()
        .zip(f)
        .map(|(k1, f)| k[*k1].as_f64().unwrap_or(0.) * f)
        .sum::<f64>()
        / 1e6
        + k["arama"].as_f64().unwrap_or(0.) * 0.01;
    k["dolar"] = json!(goz::yuvarla(toplam));
    k
}

#[cfg(test)]
mod dene {
    use super::*;
    #[test]
    fn kullanim_maliyeti() {
        let y = json!({"model":MODEL,"usage":{"input_tokens":1000000,"output_tokens":1000000,"cache_read_input_tokens":1000000,"cache_creation_input_tokens":1000000,"server_tool_use":{"web_search_requests":2}}});
        assert_eq!(maliyet(&[y.clone()], false)["dolar"], 14.72);
        assert_eq!(maliyet(&[y], true)["dolar"], 0.755);
        assert_eq!(maliyet(&[sifir("codex", "x".into())], false)["dolar"], 0.0);
    }
}
