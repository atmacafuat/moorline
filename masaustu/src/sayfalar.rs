//! D4/P3: sayfa köprüleri ve yalnız kullanımda açılan satır JSON araçları.
use crate::{kabuk, kumanda, kumanda_os};
use serde_json::{Map, Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Condvar, LazyLock, Mutex},
    time::{Duration, Instant},
};

pub const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: http://127.0.0.1:*; media-src 'self' blob: http://127.0.0.1:*; connect-src 'self' ipc: http://ipc.localhost http://127.0.0.1:*; font-src 'self' data:; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
const SES: &[&str] = &[
    "durum",
    "mesgul",
    "yol",
    "ayar",
    "medya",
    "kapak",
    "bt_baglan",
    "bt_kes",
    "kapat",
];
const EKRAN: &[&str] = &[
    "durum", "ac", "durdur", "ayar", "ayir", "deneme", "mesgul", "kapat",
];
const KAMERA: &[&str] = &["durum", "mesgul", "ac", "kapat", "komut", "lut_sec"];
const KUMANDA: &[&str] = &[
    "durum",
    "baslat",
    "cihazlar",
    "eylemler",
    "eylemler_yaz",
    "calistir",
    "vazgec",
    "ses",
    "parlaklik",
    "medya",
    "medya_durum",
    "kayit",
    "exe_sec",
];
pub fn harita() -> Value {
    let mut h = crate::goz::harita();
    h["wake"] = crate::wake::harita();
    for (ad, l) in [
        ("ses", SES),
        ("ekran", EKRAN),
        ("kamera", KAMERA),
        ("kumanda", KUMANDA),
    ] {
        h[ad] = json!(
            l.iter()
                .map(|k| (k.to_string(), json!(0)))
                .collect::<Map<_, _>>()
        );
    }
    for k in ["mesgul", "mesgul_ayrinti", "bagimliliklar", "surum", "bildirim", "guncel", "guncel_indir", "guncel_kur", "smb_adres", "smb_ayar", "kilit_ayar", "telefon_caldir", "teshis_duzelt", "pano_gecmis", "pano_kopyala"] {
        h["helm"][k] = json!(0);
    }
    h
}
/// pc/ kökü: MOORLINE_PC (geliştirme/test) ya da çalışan exe'den türetilir; derleme-zamanı yolu yok.
/// Bulunamazsa None: C# araçları "eksik" görünür.
pub(crate) fn kok() -> Option<PathBuf> {
    if let Some(v) = std::env::var_os("MOORLINE_PC").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(v));
    }
    kok_bul(&temiz_exe(&std::fs::canonicalize(std::env::current_exe().ok()?).ok()?)?)
}
/// UNC (ağ paylaşımı) reddedilir; `\?\C:\` öneki soyulur.
fn temiz_exe(p: &Path) -> Option<PathBuf> {
    let s = p.to_str()?;
    if s.starts_with(r"\?\UNC\") {
        return None;
    }
    match s.strip_prefix(r"\?\") {
        Some(r) if r.as_bytes().get(1) == Some(&b':') => Some(PathBuf::from(r)),
        _ => Some(p.to_path_buf()),
    }
}
/// Yalnız iki düzen: exe yanı pc/ (kurulum) ya da <depo>/masaustu/target/[<hedef>/]<profil>/exe → <depo>/pc.
/// Serbest yukarı tarama yok: C:\pc gibi herkesin yazabildiği bir üst klasör seçilmesin.
fn kok_bul(exe: &Path) -> Option<PathBuf> {
    let d = exe.parent()?;
    let depo = d
        .ancestors()
        .take(3)
        .find(|a| a.file_name() == Some("target".as_ref()))
        .and_then(Path::parent)
        .filter(|m| m.file_name() == Some("masaustu".as_ref()))
        .and_then(Path::parent);
    [Some(d), depo].into_iter().flatten().map(|a| a.join("pc")).find(|p| p.is_dir())
}
fn exe(ad: &str) -> PathBuf {
    let (env, rel) = match ad {
        "ses" => (
            "SES_EXE",
            r"ses\bin\Release\net10.0-windows10.0.19041.0\ses.exe",
        ),
        "ekran" => (
            "FLUX_EXE",
            r"..\flux\pc\bin\Release\net10.0-windows\Flux.exe",
        ),
        _ => (
            "ODAK_EXE",
            r"..\odak\panel\bin\Release\net10.0-windows\Odak.exe",
        ),
    };
    std::env::var_os(env)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| kok().map(|k| k.join(rel)))
        .unwrap_or_default()
}
/// Üç C# aracı da .NET 10 Desktop Runtime ister; yoksa Windows kendi hata penceresini açar, o yüzden önceden bakılır.
pub(crate) fn net_var() -> bool {
    let pf = std::env::var_os("ProgramFiles").unwrap_or_else(|| r"C:\Program Files".into());
    [std::env::var_os("DOTNET_ROOT").map(PathBuf::from), Some(PathBuf::from(pf).join("dotnet"))].into_iter().flatten().any(|k| {
        std::fs::read_dir(k.join(r"shared\Microsoft.WindowsDesktop.App"))
            .is_ok_and(|d| d.flatten().any(|d| d.file_name().to_string_lossy().starts_with("10.")))
    })
}
fn eksik(ad: &str) -> bool {
    !exe(ad).exists() || !net_var()
}
fn kamera_bos(asama: &str) -> Value {
    json!({"asama":asama,"durum":"","bagli":false,"sanal":false,"fps":0,"mbps":0,"onizleme":"","ayar":{},"caps":null,"state":null,"setler":[],"hata":"","olay":[],"no":0})
}
struct Alt {
    p: Child,
    is: isize,
}
// İş tutamacı taşınabilir Windows çekirdek tutamacıdır; bütün erişim sayfa kilidi altında.
impl Drop for Alt {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.is);
        }
    }
}
#[repr(C)]
#[derive(Default)]
struct Temel {
    surec: i64,
    is: i64,
    flags: u32,
    min: usize,
    max: usize,
    aktif: u32,
    affinity: usize,
    priority: u32,
    scheduling: u32,
}
#[repr(C)]
#[derive(Default)]
struct Genis {
    temel: Temel,
    io: [u64; 6],
    memory: usize,
    job_memory: usize,
    peak: usize,
    job_peak: usize,
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateJobObjectW(a: *const u8, n: *const u16) -> isize;
    fn SetInformationJobObject(h: isize, c: i32, p: *const Genis, n: u32) -> i32;
    fn AssignProcessToJobObject(j: isize, p: isize) -> i32;
    fn CloseHandle(h: isize) -> i32;
}
#[link(name = "ntdll")]
unsafe extern "system" {
    fn NtResumeProcess(p: isize) -> i32;
}
fn baslat_alt(ad: &str, arg: &str) -> Result<(Alt, std::io::PipeReader), String> {
    let e = exe(ad);
    let (out, yazici) = std::io::pipe().map_err(|e| e.to_string())?;
    let hata = if ad == "ekran" {
        Stdio::from(yazici.try_clone().map_err(|e| e.to_string())?)
    } else {
        Stdio::null()
    };
    // Askıda başlat: ilk komutundan önce işe atanır, atama başarısızsa çalıştırılmaz.
    let mut c = Command::new(&e);
    if let Some(f) = crate::ffmpeg::yol("ffmpeg") {
        c.env("MOORLINE_FFMPEG", f); // Flux/Odak önce buna bakar
    }
    c.env("MOORLINE_DIL", kabuk::dil()); // ses.exe bildirimi
    let mut p = c
        .arg(arg)
        .current_dir(e.parent().ok_or("eksik")?)
        .creation_flags(0x08000004)
        .stdin(Stdio::piped())
        .stdout(Stdio::from(yazici))
        .stderr(hata)
        .spawn()
        .map_err(|e| e.to_string())?;
    let h = p.as_raw_handle() as isize;
    unsafe {
        let j = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        let bilgi = Genis {
            temel: Temel {
                // KILL_ON_JOB_CLOSE; BREAKAWAY_OK yok: ses/Flux/Odak'ın alt süreçleri (ffmpeg) işten kaçamaz.
                flags: 0x2000,
                ..Default::default()
            },
            ..Default::default()
        };
        if j == 0
            || SetInformationJobObject(j, 9, &bilgi, std::mem::size_of::<Genis>() as u32) == 0
            || AssignProcessToJobObject(j, h) == 0
            || NtResumeProcess(h) < 0
        {
            let e = std::io::Error::last_os_error().to_string();
            let _ = p.kill();
            let _ = p.wait();
            if j != 0 {
                CloseHandle(j);
            }
            return Err(e);
        }
        Ok((Alt { p, is: j }, out))
    }
}
struct D {
    alt: Option<Alt>,
    s: Value,
    ayar: Value,
    bekleyen: Map<String, Value>,
    hata: String,
    ham: String,
    merhaba: bool,
    zaten: bool,
    cikis: String,
    olay: u64,
    kesildi: bool,
    /// ffmpeg iniyor; bitince araç kendiliğinden başlar (kapat() vazgeçirir)
    iniyor: bool,
    kapak: Value,
    sahte: Value,
}
struct Sayfa {
    ad: &'static str,
    d: Mutex<D>,
    cv: Condvar,
    islem: Mutex<()>,
}
impl Sayfa {
    fn yeni(ad: &'static str) -> Self {
        Self {
            ad,
            d: Mutex::new(D {
                alt: None,
                s: if ad == "kamera" {
                    kamera_bos("kapali")
                } else {
                    json!({})
                },
                ayar: Value::Null,
                bekleyen: Map::new(),
                hata: String::new(),
                ham: String::new(),
                merhaba: false,
                zaten: false,
                cikis: String::new(),
                olay: 0,
                kesildi: false,
                iniyor: false,
                kapak: json!({"no":0,"url":""}),
                sahte: Value::Null,
            }),
            cv: Condvar::new(),
            islem: Mutex::new(()),
        }
    }
    fn acik(d: &mut D) -> bool {
        d.alt
            .as_mut()
            .is_some_and(|p| p.p.try_wait().ok().flatten().is_none())
    }
    fn yaz(d: &mut D, m: Value) -> bool {
        d.alt
            .as_mut()
            .and_then(|a| a.p.stdin.as_mut())
            .is_some_and(|w| writeln!(w, "{m}").and_then(|_| w.flush()).is_ok())
    }
    fn durum(&self) -> Value {
        let mut d = self.d.lock().unwrap();
        let acik = Self::acik(&mut d);
        match self.ad {
            "ses" => {
                json!({"surec":acik,"eksik":eksik("ses"),"net_yok":!net_var(),"ayar":ses_ayar(),"s":d.s,"hata":d.hata})
            }
            "kamera" => {
                let mut s = d.s.clone();
                s["eksik"] = json!(eksik("kamera"));
                s["net_yok"] = json!(!net_var());
                s
            }
            _ => {
                let mut a = if acik && d.ayar.is_object() {
                    d.ayar.clone()
                } else {
                    ekran_ayar()
                };
                if !acik {
                    a.as_object_mut().unwrap().extend(d.bekleyen.clone());
                }
                let mut s = json!({"asama":"kapali","metin":"","telefon":"","ms":0,"fps":0,"mbps":0,"guvenli":false,"link":a["mode"],"cozunurluk":"","ayar":a,"eksik":[],"olay":d.olay,"deneme":kabuk::deneme(),"surec":acik||d.iniyor});
                if d.iniyor {
                    s["asama"] = json!("basliyor");
                    s["metin"] = json!("indiriliyor");
                } else if acik {
                    let m = d.s["durum"].as_str().unwrap_or("");
                    for k in [
                        "telefon",
                        "ms",
                        "fps",
                        "mbps",
                        "guvenli",
                        "link",
                        "cozunurluk",
                    ] {
                        if let Some(v) = d.s.get(k) {
                            s[k] = v.clone();
                        }
                    }
                    s["metin"] = json!(m);
                    s["asama"] = json!(if !d.merhaba
                        || d.s.as_object().is_none_or(|o| o.is_empty())
                        || m == "kapali"
                    {
                        "basliyor"
                    } else if d.s["canli"] == true {
                        "canli"
                    } else if m.starts_with("hata_") {
                        "hata"
                    } else {
                        "bekliyor"
                    });
                } else if d.zaten {
                    s["asama"] = json!("zaten");
                    s["metin"] = json!("zaten acik");
                } else if !d.cikis.is_empty() {
                    s["asama"] = json!("hata");
                    s["metin"] = json!(d.cikis);
                } else {
                    let e = ekran_eksik();
                    if !e.is_empty() {
                        s["asama"] = json!("eksik");
                    }
                    s["eksik"] = json!(e);
                }
                if let Some(o) = d.sahte.as_object() {
                    s.as_object_mut().unwrap().extend(o.clone());
                }
                s
            }
        }
    }
    fn ac(self: &Arc<Self>) {
        let mut d = self.d.lock().unwrap();
        if Self::acik(&mut d) || d.iniyor {
            return;
        }
        if eksik(self.ad) {
            if self.ad == "kamera" {
                d.s = kamera_bos("eksik");
            } else {
                d.zaten = false;
                d.cikis.clear();
            }
            return;
        }
        d.hata.clear();
        d.ham.clear();
        d.cikis.clear();
        d.zaten = false;
        // Flux/Odak ffmpeg yolunu açılışta bir kez alır: yoksa önce indirilir, bitince burası yeniden çağrılır.
        if self.ad != "ses" && crate::ffmpeg::yol("ffmpeg").is_none() {
            d.iniyor = true;
            if self.ad == "kamera" {
                d.s = kamera_bos("basliyor");
                d.s["durum"] = json!("indiriliyor");
            }
            let a = self.clone();
            std::thread::spawn(move || {
                let _ = crate::ffmpeg::hazir("ffmpeg");
                let _islem = a.islem.lock().unwrap();
                let mut d = a.d.lock().unwrap();
                if !std::mem::take(&mut d.iniyor) {
                    return; // bu arada durduruldu
                }
                if crate::ffmpeg::yol("ffmpeg").is_some() {
                    drop(d);
                    a.ac();
                } else if a.ad == "kamera" {
                    d.s = kamera_bos("hata");
                    d.s["hata"] = json!("indirilemedi");
                } else {
                    d.cikis = "indirilemedi".into();
                }
            });
            return;
        }
        d.merhaba = false;
        d.ayar = Value::Null;
        d.s = if self.ad == "kamera" {
            kamera_bos("basliyor")
        } else {
            json!({})
        };
        let (alt, out) = match baslat_alt(self.ad, "--headless") {
            Ok(v) => v,
            Err(e) => {
                d.hata = if crate::kabuk::dil() == "en" { format!("failed to start: {e}") } else { format!("başlamadı: {e}") };
                if self.ad == "kamera" {
                    d.s = kamera_bos("hata");
                    d.s["hata"] = json!(d.hata);
                } else {
                    d.cikis = d.hata.clone();
                }
                return;
            }
        };
        let pid = alt.p.id();
        d.alt = Some(alt);
        if self.ad == "ekran" {
            if !d.bekleyen.is_empty() {
                let mut m = std::mem::take(&mut d.bekleyen);
                m.insert("komut".into(), json!("ayar"));
                Self::yaz(&mut d, Value::Object(m));
            }
            Self::yaz(&mut d, json!({"komut":"baglan"}));
        }
        let a = self.clone();
        std::thread::spawn(move || {
            let mut r = BufReader::new(out);
            loop {
                // Bozuk araç stdout'u da sınırlı: bir satır en çok 8 MiB (kapak dahil).
                let mut line = Vec::new();
                let mut uzun = false;
                loop {
                    let b = match r.fill_buf() {
                        Ok(b) => b,
                        Err(_) => &[],
                    };
                    if b.is_empty() {
                        break;
                    }
                    let n = b
                        .iter()
                        .position(|x| *x == b'\n')
                        .map_or(b.len(), |n| n + 1);
                    let son = b[n - 1] == b'\n';
                    if line.len() + n <= 8 << 20 {
                        line.extend_from_slice(&b[..n]);
                    } else {
                        uzun = true;
                    }
                    r.consume(n);
                    if son {
                        break;
                    }
                }
                if line.is_empty() {
                    break;
                }
                let mut d = a.d.lock().unwrap();
                if d.alt.as_ref().is_none_or(|v| v.p.id() != pid) {
                    break;
                }
                if !uzun {
                    match serde_json::from_slice::<Value>(&line) {
                        Ok(m) => a.isle(&mut d, m),
                        Err(_) => {
                            d.ham = String::from_utf8_lossy(&line)
                                .trim()
                                .chars()
                                .take(240)
                                .collect()
                        }
                    }
                }
                a.cv.notify_all();
            }
            let mut d = a.d.lock().unwrap();
            if d.alt.as_ref().is_some_and(|v| v.p.id() == pid) {
                let mut alt = d.alt.take().unwrap();
                if alt.p.try_wait().ok().flatten().is_none() {
                    let _ = alt.p.kill();
                }
                let kod = alt.p.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
                let kod = format!("{} {kod}", kabuk::m("kod", "code"));
                if a.ad == "ses" {
                    d.hata = kod;
                    d.s = json!({});
                } else if a.ad == "kamera" {
                    if d.s["asama"] != "zaten" {
                        d.s = kamera_bos("hata");
                        d.s["hata"] = json!(kod);
                    }
                } else if !d.zaten {
                    // kalıcı hata kodu (Flux Link.Olum) → sayfa çevirir; değilse beklenmedik çıkış, varsa son ham satırıyla
                    d.cikis = if d.hata.starts_with("hata_") {
                        d.hata.clone()
                    } else {
                        format!("{kod} {}", d.ham).trim().into()
                    };
                    d.s = json!({});
                }
            }
            a.cv.notify_all();
        });
    }
    fn isle(&self, d: &mut D, m: Value) {
        let t = m["tur"].as_str().unwrap_or("");
        match self.ad {
            "ses" => match t {
                "merhaba" => {
                    let a = ses_ayar();
                    for c in [
                        json!({"komut":"tampon","ms":a["tampon"]}),
                        json!({"komut":"seviye","v":a["seviye"]}),
                        json!({"komut":"sessiz","v":a["sessiz"]}),
                        json!({"komut":"denge","v":a["denge"]}),
                        json!({"komut":"bt_oto","v":a["oto"]}),
                        kisayol(&a),
                        json!({"komut":"medya_tus","v":a["medya_tus"]}),
                        json!({"komut":"yol","yol":a["yol"]}),
                    ] {
                        Self::yaz(d, c);
                    }
                    if a["yol"] == "bt"
                        && !a["bt_id"].as_str().unwrap_or("").is_empty()
                        && !d.kesildi
                    {
                        Self::yaz(d, json!({"komut":"bt_baglan","id":a["bt_id"]}));
                    }
                }
                "durum" => {
                    if m["kisa_no"].as_u64().unwrap_or(0) != d.s["kisa_no"].as_u64().unwrap_or(0) {
                        ses_kaydet(json!({"seviye":m["seviye"],"sessiz":m["sessiz"]}));
                    }
                    d.s = m;
                }
                "olay" if m["ad"] == "kapak" => {
                    let v = m["veri"].as_str().unwrap_or("");
                    let tip = m["tip"]
                        .as_str()
                        .filter(|s| s.starts_with("image/"))
                        .unwrap_or("image/png");
                    d.kapak = json!({"no":m["no"].as_u64().unwrap_or(0),"url":if v.is_empty(){String::new()}else{format!("data:{tip};base64,{v}")}});
                }
                "hata" => d.hata = m["mesaj"].as_str().unwrap_or("").into(),
                _ => {}
            },
            "ekran" => match t {
                "merhaba" => {
                    d.merhaba = true;
                    if m["ayar"].is_object() {
                        d.ayar = m["ayar"].clone();
                    }
                }
                "durum" => d.s = m,
                "olay" if m["ad"] == "ayar" => {
                    if m["ayar"].is_object() {
                        d.ayar = m["ayar"].clone();
                    }
                    d.olay += 1;
                }
                "hata" => {
                    d.hata = m["mesaj"].as_str().unwrap_or("").into();
                    if d.hata == "zaten acik" {
                        d.zaten = true;
                    }
                }
                _ => {}
            },
            _ => match t {
                "merhaba" => {
                    d.s["asama"] = json!("acik");
                    d.s["onizleme"] = m.get("onizleme").cloned().unwrap_or(json!(""));
                    d.s["ayar"] = m.get("ayar").cloned().unwrap_or(json!({}));
                    Self::yaz(d, json!({"komut":"set_listele"}));
                    Self::yaz(d, json!({"komut":"baglan"}));
                }
                "durum" => {
                    for k in ["durum", "bagli", "sanal", "fps", "mbps"] {
                        d.s[k] = m.get(k).cloned().unwrap_or(match k {
                            "durum" => json!(""),
                            "bagli" | "sanal" => json!(false),
                            _ => json!(0),
                        });
                    }
                    if d.s["bagli"] != true {
                        d.s["caps"] = Value::Null;
                        d.s["state"] = Value::Null;
                    } else if kamera_ornek() && d.s["caps"].is_null() {
                        d.s["caps"] = ornek("ORNEK_CAPS");
                        d.s["state"] = ornek("ORNEK_STATE");
                    }
                }
                "olay" => {
                    let ad = m["ad"].as_str().unwrap_or("");
                    if ["caps", "state", "ayar", "setler"].contains(&ad) {
                        d.s[ad] = m.get("veri").cloned().unwrap_or(if ad == "setler" {
                            json!([])
                        } else {
                            json!({})
                        });
                    }
                }
                "hata" => {
                    let msg = m["mesaj"].as_str().unwrap_or("");
                    if msg == "zaten acik" {
                        d.s["asama"] = json!("zaten");
                        d.s["hata"] = json!(msg);
                    } else {
                        let no = d.s["no"].as_u64().unwrap_or(0) + 1;
                        d.s["no"] = json!(no);
                        let o = d.s["olay"].as_array_mut().unwrap();
                        o.push(json!([no, msg]));
                        if o.len() > 4 {
                            o.remove(0);
                        }
                    }
                }
                _ => {}
            },
        }
    }
    fn kapat(&self) {
        let mut alt = {
            let mut d = self.d.lock().unwrap();
            let p = d.alt.take();
            d.s = if self.ad == "kamera" {
                kamera_bos("kapali")
            } else {
                json!({})
            };
            d.zaten = false;
            d.iniyor = false;
            d.cikis.clear();
            p
        };
        if let Some(a) = alt.as_mut() {
            // Boruyu okumayan araç kapanışı kilitleyemez; EOF/cik yazıcısı ayrı bekler.
            if let Some(mut w) = a.p.stdin.take() {
                std::thread::spawn(move || {
                    let _ = writeln!(w, "{{\"komut\":\"cik\"}}").and_then(|_| w.flush());
                });
            }
            let son = Instant::now() + Duration::from_millis(2500);
            while a.p.try_wait().ok().flatten().is_none() {
                if Instant::now() >= son {
                    let _ = a.p.kill();
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let _ = a.p.wait();
        }
    }
}
static SAYFALAR: LazyLock<[Arc<Sayfa>; 3]> =
    LazyLock::new(|| ["ses", "ekran", "kamera"].map(|a| Arc::new(Sayfa::yeni(a))));
fn sayfa(ad: &str) -> Option<&'static Arc<Sayfa>> {
    SAYFALAR.iter().find(|s| s.ad == ad)
}
pub fn mesgul(ad: &str) -> usize {
    let Some(s) = sayfa(ad) else { return 0 };
    let mut d = s.d.lock().unwrap();
    usize::from(
        Sayfa::acik(&mut d)
            && (ad != "ses"
                || d.s["bt"]["asama"] == "bagli"
                || d.s["yayin"]["link"].as_str().is_some_and(|s| !s.is_empty())),
    )
}
pub fn baslat() {
    let a = ses_ayar();
    if a["yol"] != "kapali" {
        ses_kaydet(json!({"yol":"kapali"}));
    }
    if std::env::temp_dir().join("flux.canli").exists() {
        std::thread::spawn(|| {
            if let Ok((mut p, mut out)) = baslat_alt("ekran", "--ayir") {
                std::thread::spawn(move || {
                    let _ = std::io::copy(&mut out, &mut std::io::sink());
                });
                let son = Instant::now() + Duration::from_secs(15);
                while p.p.try_wait().ok().flatten().is_none() && Instant::now() < son {
                    std::thread::sleep(Duration::from_millis(50));
                }
                let _ = p.p.kill();
                let _ = p.p.wait();
            }
        });
    }
}
pub fn kapat() {
    let (tx, rx) = std::sync::mpsc::channel();
    for s in SAYFALAR.iter() {
        let s = s.clone();
        let tx = tx.clone();
        std::thread::spawn(move || {
            s.kapat();
            let _ = tx.send(());
        });
    }
    drop(tx);
    let son = Instant::now() + Duration::from_secs(3);
    for _ in 0..3 {
        if rx
            .recv_timeout(son.saturating_duration_since(Instant::now()))
            .is_err()
        {
            break;
        }
    }
}
/// Kumanda `conch` eylemi: Conch'u (ses aracı) Bluetooth alıcı yolunda açar; kopru "ses.yol" "bt" ile aynı yol.
/// Kuru kipte süreç açılmaz, yalnız ayar yazılır (basladi/zaten yine anlamlı).
pub fn conch(kuru: bool) -> Value {
    let s = sayfa("ses").unwrap();
    let _islem = s.islem.lock().unwrap();
    let acik = Sayfa::acik(&mut s.d.lock().unwrap());
    if ses_ayar()["yol"] == "bt" && (acik || kuru) {
        return json!({"durum":"zaten"});
    }
    if !kuru && eksik("ses") {
        return json!({"durum":"hata","neden":"bulunamadi"});
    }
    ses_kaydet(json!({"yol":"bt"}));
    if !kuru {
        let mut d = s.d.lock().unwrap();
        d.kesildi = false;
        if Sayfa::acik(&mut d) {
            Sayfa::yaz(&mut d, json!({"komut":"yol","yol":"bt"}));
        } else {
            drop(d);
            s.ac();
        }
    }
    json!({"durum":"basladi"})
}
fn ses_ayar() -> Value {
    let mut a = json!({"yol":"kapali","bt_id":"","oto":true,"seviye":1.0,"sessiz":false,"denge":0.0,"tampon":40,"kisayol":true,"kisayol_mod":"ctrl+alt","medya_tus":true});
    if let Some(o) = kabuk::ayar_oku().get("ses").and_then(Value::as_object) {
        a.as_object_mut().unwrap().extend(o.clone());
    }
    a
}
fn ses_kaydet(v: Value) {
    let mut a = ses_ayar();
    a.as_object_mut()
        .unwrap()
        .extend(v.as_object().unwrap().clone());
    kabuk::ayar_yaz(Map::from_iter([("ses".into(), a)]));
}
const MODLAR: &[&str] = &[
    "ctrl+alt",
    "ctrl+alt+shift",
    "ctrl+shift",
    "alt+shift",
    "win+alt",
];
fn kisayol(a: &Value) -> Value {
    json!({"komut":"kisayol","v":a["kisayol"],"mod":a["kisayol_mod"].as_str().filter(|v|MODLAR.contains(v)).unwrap_or(MODLAR[0])})
}
fn ekran_eksik() -> Vec<String> {
    let mut e = vec![];
    if !exe("ekran").exists() {
        e.push("Flux.exe".into());
    }
    if !net_var() {
        e.push(".NET 10".into());
    }
    e
}
fn ekran_ayar() -> Value {
    let p =
        PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Flux\settings.json");
    let t = std::fs::read_to_string(p).unwrap_or_default();
    let c: Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).unwrap_or_default();
    // Wi-Fi v1'de kapalı (Flux Link.WifiEnabled): eski kayıttaki "wifi" araç gibi usb sayılır
    json!({"mode":"usb","ip":c["Ip"].as_str().unwrap_or(""),"code":c["Code"].as_str().unwrap_or(""),"res":(["retina","dengeli","buyuk"].iter().position(|v|c["Res"]==*v).unwrap_or(0)),"mbps":c["UsbMbps"].as_i64().filter(|v|*v!=0).unwrap_or(60),"rot":i32::from(c["Rot"]==1),"pos":c["Pos"].as_u64().filter(|p|*p<=2).unwrap_or(2)})
}
fn ekran_temiz(v: &Value) -> Map<String, Value> {
    let mut o = Map::new();
    for k in ["mode", "ip", "code"] {
        if let Some(v) = v[k].as_str() {
            o.insert(
                k.into(),
                json!(v.trim().chars().take(40).collect::<String>()),
            );
        }
    }
    for k in ["res", "mbps", "rot", "pos"] {
        if let Some(v) = v[k].as_f64() {
            let n = v as i64;
            o.insert(
                k.into(),
                json!(if k == "mbps" { n.clamp(10, 150) } else { n }),
            );
        }
    }
    o
}
fn kamera_ornek() -> bool {
    kabuk::deneme() && std::env::var("HELM_KAMERA_ORNEK").as_deref() == Ok("1")
}
fn ornek(ad: &str) -> Value {
    let v: Value = serde_json::from_str(include_str!("sayfa_ornek.json")).unwrap();
    v[ad].clone()
}

pub fn kopru(app: &tauri::AppHandle, yol: &str, args: &Value) -> Option<Result<Value, String>> {
    let (ad, m) = yol.split_once('.')?;
    if ad == "kumanda" {
        return Some(kumanda_kopru(app, m, args));
    }
    let s = sayfa(ad)?;
    let liste = match ad {
        "ses" => SES,
        "ekran" => EKRAN,
        _ => KAMERA,
    };
    if !liste.contains(&m) {
        return Some(Err(format!("bilinmeyen köprü: {yol}")));
    }
    Some((|| {
        let _islem = s.islem.lock().unwrap();
        let a = &args[0];
        let text = a.as_str().unwrap_or("");
        if m == "durum" {
            return Ok(s.durum());
        }
        if m == "mesgul" {
            return Ok(json!(mesgul(ad)));
        }
        if m == "kapat" || m == "durdur" {
            s.kapat();
            return Ok(if ad == "ekran" && m == "kapat" {
                Value::Null
            } else {
                s.durum()
            });
        }
        if m == "ac" {
            s.ac();
            return Ok(s.durum());
        }
        if ad == "ses" {
            match m {
                "kapak" => return Ok(s.d.lock().unwrap().kapak.clone()),
                "yol" => {
                    if ["kapali", "bt", "yayin"].contains(&text) {
                        ses_kaydet(json!({"yol":text}));
                        if text == "kapali" {
                            s.kapat()
                        } else {
                            let mut d = s.d.lock().unwrap();
                            if Sayfa::acik(&mut d) {
                                Sayfa::yaz(&mut d, json!({"komut":"yol","yol":text}));
                            } else {
                                drop(d);
                                s.ac();
                            }
                        }
                    }
                }
                "bt_baglan" if !text.is_empty() => {
                    ses_kaydet(json!({"bt_id":text,"yol":"bt"}));
                    let mut d = s.d.lock().unwrap();
                    d.kesildi = false;
                    if Sayfa::acik(&mut d) {
                        Sayfa::yaz(&mut d, json!({"komut":"bt_baglan","id":text}));
                    } else {
                        drop(d);
                        s.ac();
                    }
                }
                "bt_kes" => {
                    let mut d = s.d.lock().unwrap();
                    d.kesildi = true;
                    Sayfa::yaz(&mut d, json!({"komut":"bt_kes"}));
                }
                "medya" => {
                    if ["oynat", "gec", "geri"].contains(&text) {
                        Sayfa::yaz(
                            &mut s.d.lock().unwrap(),
                            json!({"komut":"medya","eylem":text}),
                        );
                    }
                }
                "ayar" if a.is_object() => {
                    let mut temiz = Map::new();
                    for (k, alt, ust) in [
                        ("seviye", 0., 1.),
                        ("denge", -1., 1.),
                        ("tampon", 10., 200.),
                    ] {
                        if let Some(v) = a[k].as_f64() {
                            temiz.insert(
                                k.into(),
                                if k == "tampon" {
                                    json!(v.clamp(alt, ust) as i64)
                                } else {
                                    json!(v.clamp(alt, ust))
                                },
                            );
                        }
                    }
                    for k in ["sessiz", "oto", "kisayol", "medya_tus"] {
                        if a[k].is_boolean() {
                            temiz.insert(k.into(), a[k].clone());
                        }
                    }
                    if a["kisayol_mod"]
                        .as_str()
                        .is_some_and(|s| MODLAR.contains(&s))
                    {
                        temiz.insert("kisayol_mod".into(), a["kisayol_mod"].clone());
                    }
                    ses_kaydet(json!(temiz));
                    let ayar = ses_ayar();
                    let mut d = s.d.lock().unwrap();
                    for (k, v) in temiz {
                        let c = match k.as_str() {
                            "tampon" => json!({"komut":"tampon","ms":v}),
                            "oto" => json!({"komut":"bt_oto","v":v}),
                            "kisayol" | "kisayol_mod" => kisayol(&ayar),
                            _ => json!({"komut":k,"v":v}),
                        };
                        Sayfa::yaz(&mut d, c);
                    }
                }
                _ => {}
            }
            return Ok(s.durum());
        }
        if ad == "ekran" {
            match m {
                "ayir" => {
                    return Ok(json!(Sayfa::yaz(
                        &mut s.d.lock().unwrap(),
                        json!({"komut":"ayir"})
                    )));
                }
                "deneme" => {
                    if !kabuk::deneme() {
                        return Ok(json!(false));
                    }
                    s.d.lock().unwrap().sahte = ornek("SAHTE")[text].clone();
                    return Ok(json!(true));
                }
                "ayar" => {
                    let temiz = ekran_temiz(a);
                    let mut ok = false;
                    let mut hata = String::new();
                    if temiz.is_empty() {
                        hata = crate::kabuk::m("geçersiz", "invalid").into();
                    } else {
                        let mut d = s.d.lock().unwrap();
                        if !Sayfa::acik(&mut d) {
                            if temiz.contains_key("mode") && !temiz.contains_key("mbps") {
                                d.bekleyen.remove("mbps");
                            }
                            d.bekleyen.extend(temiz);
                            ok = true;
                        } else {
                            let n = d.olay;
                            let h0 = std::mem::take(&mut d.hata);
                            let mut c = temiz;
                            c.insert("komut".into(), json!("ayar"));
                            Sayfa::yaz(&mut d, json!(c));
                            let (mut d, _) =
                                s.cv.wait_timeout_while(d, Duration::from_millis(1500), |d| {
                                    d.olay == n && d.hata.is_empty()
                                })
                                .unwrap();
                            ok = d.olay != n;
                            hata = d.hata.clone();
                            if d.hata.is_empty() {
                                d.hata = h0;
                            }
                        }
                    }
                    let mut v = s.durum();
                    v["ok"] = json!(ok);
                    v["hata"] = json!(hata);
                    return Ok(v);
                }
                _ => {}
            }
            return Ok(Value::Null);
        }
        match m {
            "lut_sec" => {
                let r =
                    crate::diyalog(app, &json!({"ad":"ana","tur":10,"turler":["LUT (*.cube)"]}));
                Ok(json!(r[0].as_str().unwrap_or("")))
            }
            "komut" => {
                let mut d = s.d.lock().unwrap();
                if !a.is_object()
                    || !a["komut"].as_str().is_some_and(|m| {
                        [
                            "set",
                            "goruntu",
                            "ayna",
                            "baglanti",
                            "set_listele",
                            "set_kaydet",
                            "set_yukle",
                            "set_sil",
                            "onizleme",
                        ]
                        .contains(&m)
                    })
                {
                    return Ok(json!(false));
                }
                if kamera_ornek() && d.s["caps"] == ornek("ORNEK_CAPS") && a["komut"] == "set" {
                    let k = a["key"].as_str().unwrap_or("");
                    let v = &a["value"];
                    let st = &mut d.s["state"];
                    if k == "format" && v.is_object() {
                        for k in ["w", "h", "fps"] {
                            st[k] = v[k].clone();
                        }
                    } else if k == "focus_point" {
                        st["af"] = json!("auto");
                    } else if st.get(k).is_some() || k == "camera" {
                        st[k] = v.clone();
                    } else {
                        return Ok(json!(false));
                    }
                    match k {
                        "iso" | "exposure_ns" => st["ae"] = json!("manual"),
                        "kelvin" | "tint" => st["awb"] = json!("manual"),
                        "lens_position" => st["af"] = json!("manual"),
                        _ => {}
                    }
                    return Ok(json!(true));
                }
                Ok(json!(Sayfa::yaz(&mut d, a.clone())))
            }
            _ => Ok(Value::Null),
        }
    })())
}

fn kumanda_kopru(app: &tauri::AppHandle, m: &str, args: &Value) -> Result<Value, String> {
    if !KUMANDA.contains(&m) {
        return Err(format!("bilinmeyen köprü: kumanda.{m}"));
    }
    let t = Instant::now();
    let a = &args[0];
    let s = a.as_str().unwrap_or("");
    if m == "cihazlar" {
        return Ok(crate::sunucu::cihaz_durum()["cihazlar"].clone());
    }
    if m == "exe_sec" {
        let r = crate::diyalog(
            app,
            &json!({"ad":"ana","tur":10,"turler":[crate::kabuk::m("Uygulama (*.exe)", "Application (*.exe)"),crate::kabuk::m("Tüm dosyalar (*.*)", "All files (*.*)")]}),
        );
        return Ok(r[0].as_str().map_or(Value::Null,|p|{let p=PathBuf::from(p);json!({"exe":p,"ad":exe_adi(&p),"surec":p.file_name().unwrap_or_default().to_string_lossy()})}));
    }
    let (y, g) = match m {
        "baslat" => {
            crate::kumanda_baslat();
            return Ok(json!(kumanda::hazir()));
        }
        "durum" => ("durum", None),
        "eylemler" => ("eylemler", None),
        "eylemler_yaz" => {
            let f = kumanda::deck_yolu();
            let y = f.with_file_name("deck.json.yedek");
            if f.exists() && !y.exists() && std::fs::copy(&f, y).is_err() {
                return Ok(json!({"hata":"yedek"}));
            }
            ("eylemler", Some(json!({"eylemler":a})))
        }
        "calistir" => (
            "calistir",
            Some(json!({"id":s,"kuru":args[1].as_bool().unwrap_or(true)})),
        ),
        "vazgec" => ("vazgec", Some(json!({}))),
        "ses" => {
            let mut g = Map::new();
            if let Some(v) = a.as_f64() {
                g.insert("seviye".into(), json!((v as i64).clamp(0, 100)));
            }
            if !args[1].is_null() {
                g.insert("sessiz".into(), json!(args[1].as_bool().unwrap_or(false)));
            }
            ("ses", if g.is_empty() { None } else { Some(json!(g)) })
        }
        "parlaklik" => (
            "parlaklik",
            a.as_f64()
                .map(|v| json!({"seviye":(v as i64).clamp(0,100)})),
        ),
        "medya" => ("medya", Some(json!({"islem":s}))),
        "medya_durum" => ("medya", None),
        "kayit" => ("kayit", None),
        _ => return Err("bilinmeyen metot".into()),
    };
    let (kod, mut v) = kumanda::dogrudan(y, g.as_ref());
    if m == "durum" {
        if kod != 200 {
            return Ok(json!({"hazir":false,"hal":"kapali"}));
        }
        v["hazir"] = json!(true);
        v["hal"] = json!("canli");
        v["ms"] = json!((t.elapsed().as_secs_f64() * 10000.).round() / 10.);
        v["cihazlar"] = json!(
            crate::sunucu::cihaz_durum()["cihazlar"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|c| c["onayli"] == true)
                .map(|c| json!({"id":c["id"],"cihaz":c["ad"],"son":"—"}))
                .collect::<Vec<_>>()
        );
    }
    if m == "medya" {
        return Ok(json!(kod == 200));
    }
    if m == "eylemler_yaz" && kod == 413 {
        v["bayt"] = json!(g.unwrap().to_string().len());
    }
    if kod == 0 {
        return Ok(if m == "eylemler_yaz" {
            json!({"hata":"kapali"})
        } else if m == "calistir" {
            json!({"durum":"hata","neden":"kapali"})
        } else {
            Value::Null
        });
    }
    Ok(v)
}
fn exe_adi(p: &std::path::Path) -> String {
    #[link(name = "version")]
    unsafe extern "system" {
        fn GetFileVersionInfoSizeW(p: *const u16, h: *mut u32) -> u32;
        fn GetFileVersionInfoW(p: *const u16, h: u32, n: u32, b: *mut u8) -> i32;
        fn VerQueryValueW(b: *const u8, s: *const u16, p: *mut *const u8, n: *mut u32) -> i32;
    }
    let fallback = || {
        p.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .take(40)
            .collect()
    };
    unsafe {
        let w = kumanda_os::wide(&p.to_string_lossy());
        let n = GetFileVersionInfoSizeW(w.as_ptr(), std::ptr::null_mut());
        if n == 0 || n > 16 << 20 {
            return fallback();
        }
        let mut b = vec![0; n as usize];
        if GetFileVersionInfoW(w.as_ptr(), 0, n, b.as_mut_ptr()) == 0 {
            return fallback();
        }
        let mut v = std::ptr::null();
        let mut n = 0;
        if VerQueryValueW(
            b.as_ptr(),
            kumanda_os::wide(r"\VarFileInfo\Translation").as_ptr(),
            &mut v,
            &mut n,
        ) == 0
            || n < 4
        {
            return fallback();
        }
        let tr = std::slice::from_raw_parts(v.cast::<u16>(), 2);
        let key = format!(
            r"\StringFileInfo\{:04x}{:04x}\FileDescription",
            tr[0], tr[1]
        );
        if VerQueryValueW(b.as_ptr(), kumanda_os::wide(&key).as_ptr(), &mut v, &mut n) == 0
            || n == 0
        {
            return fallback();
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(v.cast::<u16>(), n as usize));
        let s = s.trim_matches('\0').trim();
        if s.is_empty() {
            fallback()
        } else {
            s.chars().take(40).collect()
        }
    }
}

#[cfg(test)]
mod dene {
    use super::*;

    #[test]
    fn exe_yolu_temizle() {
        assert_eq!(temiz_exe(Path::new(r"\?\UNC\srv\p\Moorline.exe")), None);
        assert_eq!(temiz_exe(Path::new(r"\?\C:\a\Moorline.exe")), Some(PathBuf::from(r"C:\a\Moorline.exe")));
        assert_eq!(temiz_exe(Path::new(r"C:\a\Moorline.exe")), Some(PathBuf::from(r"C:\a\Moorline.exe")));
    }

    #[test]
    fn kok_exe_yolundan() {
        let t = std::env::temp_dir().join(format!("moorline-kok-{}", std::process::id()));
        let r = t.join("depo/masaustu/target/x86_64-pc-windows-msvc/release");
        std::fs::create_dir_all(&r).unwrap();
        assert_eq!(kok_bul(&r.join("Moorline.exe")), None);
        std::fs::create_dir_all(t.join(r"depo\pc")).unwrap();
        assert_eq!(kok_bul(&r.join("Moorline.exe")), Some(t.join(r"depo\pc")));
        // kurulum düzeni: exe yanı pc/
        let k = t.join("kur");
        std::fs::create_dir_all(k.join("pc")).unwrap();
        assert_eq!(kok_bul(&k.join("Moorline.exe")), Some(k.join("pc")));
        // masaustu altında olmayan target sayılmaz; serbest yukarı tarama yok
        let y = t.join("x/target/release");
        std::fs::create_dir_all(&y).unwrap();
        std::fs::create_dir_all(t.join(r"pc")).unwrap();
        assert_eq!(kok_bul(&y.join("Moorline.exe")), None);
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn ekran_tur_ve_sinir_sozlesmesi() {
        let v = ekran_temiz(
            &json!({"mode":" wifi ","ip":" x ","code":"a".repeat(50),"mbps":999,"rot":true,"res":1.9,"pos":-1,"yabanci":3}),
        );
        assert_eq!(v["mode"], "wifi");
        assert_eq!(v["mbps"], 150);
        assert_eq!(v["res"], 1);
        assert_eq!(v["pos"], -1);
        assert_eq!(v["code"].as_str().unwrap().len(), 40);
        assert!(!v.contains_key("rot") && !v.contains_key("yabanci"));
        assert!(ekran_temiz(&json!(null)).is_empty());
    }

    #[test]
    fn ekran_json_olay_sirasi() {
        let s = Sayfa::yeni("ekran");
        let mut d = s.d.lock().unwrap();
        s.isle(&mut d, json!({"tur":"merhaba","ayar":{"mbps":60}}));
        s.isle(&mut d, json!({"tur":"durum","durum":"canli","canli":true}));
        s.isle(&mut d, json!({"tur":"olay","ad":"ayar","ayar":{"mbps":40}}));
        assert!(d.merhaba);
        assert_eq!(d.s["canli"], true);
        assert_eq!(d.olay, 1);
        assert_eq!(d.ayar["mbps"], 40);
        s.isle(&mut d, json!({"tur":"hata","mesaj":"zaten acik"}));
        assert!(d.zaten);
    }

    #[test]
    fn kamera_bildirim_ve_kopma_sozlesmesi() {
        let s = Sayfa::yeni("kamera");
        let mut d = s.d.lock().unwrap();
        for i in 0..6 {
            s.isle(&mut d, json!({"tur":"hata","mesaj":format!("hata {i}")}));
        }
        assert_eq!(d.s["olay"].as_array().unwrap().len(), 4);
        assert_eq!(d.s["no"], 6);
        s.isle(
            &mut d,
            json!({"tur":"olay","ad":"caps","veri":{"iso_min":32}}),
        );
        assert_eq!(d.s["caps"]["iso_min"], 32);
        s.isle(&mut d, json!({"tur":"durum","bagli":true,"sanal":true}));
        assert_eq!(d.s["sanal"], true);
        s.isle(&mut d, json!({"tur":"durum","bagli":false}));
        assert_eq!(d.s["sanal"], false);
        assert!(d.s["caps"].is_null() && d.s["state"].is_null());
        s.isle(&mut d, json!({"tur":"hata","mesaj":"zaten acik"}));
        assert_eq!(d.s["asama"], "zaten");
    }

    #[test]
    fn ses_kapak_ve_harita_sozlesmesi() {
        let s = Sayfa::yeni("ses");
        let mut d = s.d.lock().unwrap();
        s.isle(
            &mut d,
            json!({"tur":"olay","ad":"kapak","no":3,"veri":"eA==","tip":"text/html"}),
        );
        assert_eq!(d.kapak, json!({"no":3,"url":"data:image/png;base64,eA=="}));
        s.isle(&mut d, json!({"tur":"olay","ad":"kapak","no":4,"veri":""}));
        assert_eq!(d.kapak["url"], "");
        let h = harita();
        for (ad, n) in [("ses", 9), ("ekran", 8), ("kamera", 6), ("kumanda", 13)] {
            assert_eq!(h[ad].as_object().unwrap().len(), n);
            assert!(h[ad].as_object().unwrap().values().all(|v| v == 0));
        }
        // yakinlik::kopru metotlari kopru.js'te olusmali (ayarlar.js cagirir)
        assert!(h["helm"]["kilit_ayar"] == 0 && h["helm"]["telefon_caldir"] == 0);
    }
}
