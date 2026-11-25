//! Kabuk işleri Rust'ta — veri klasörü, ayar.json (tek sahibi burası), tek örnek kilidi, helm.* köprü metotları (sayfalar, sayfa, tema, kapat). Biçim helm.py/goz.py ile aynı:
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

/// Göz ve diğer sayfaların ortak sessiz Windows bildirimi. Yalnız bildirim sırasında alt süreç.
/// Metin betiğe gömülmez: başlık/metin ortam değişkeniyle gider, metin düğümü olarak eklenir (PowerShell ve XML kaçışı gerekmez).
const TOAST_PS: &str = "[Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]>$null;$x=New-Object Windows.Data.Xml.Dom.XmlDocument;$x.LoadXml('<toast><visual><binding template=\"ToastGeneric\"><text/><text/></binding></visual></toast>');$t=$x.GetElementsByTagName('text');$t.Item(0).AppendChild($x.CreateTextNode($env:MOORLINE_TOAST_BASLIK))>$null;$t.Item(1).AppendChild($x.CreateTextNode($env:MOORLINE_TOAST_METIN))>$null;[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe').Show([Windows.UI.Notifications.ToastNotification]::new($x))";

/// Deneme kipinde gösterilmeyen toast'lar: (sayı, son komut + ortam) — testler goz.deneme_toast ile okur.
pub static SON_TOAST: Mutex<(u64, Value)> = Mutex::new((0, Value::Null));

pub fn windows_bildirim(metin: &str, baslik: &str) {
    use base64::Engine;
    let b: Vec<u8> = TOAST_PS.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let args = vec![
        powershell(),
        "-NoProfile".into(),
        "-NonInteractive".into(),
        "-EncodedCommand".into(),
        base64::engine::general_purpose::STANDARD.encode(b),
    ];
    let ortam = [("MOORLINE_TOAST_BASLIK", baslik.to_string()), ("MOORLINE_TOAST_METIN", metin.to_string())];
    if deneme() || std::env::var_os("MOORLINE_PENCERESIZ").is_some() {
        let mut s = SON_TOAST.lock().unwrap();
        *s = (s.0 + 1, json!({"args": args, "ortam": {ortam[0].0: ortam[0].1, ortam[1].0: ortam[1].1}}));
        return;
    }
    std::thread::spawn(move || {
        let mut c = std::process::Command::new(&args[0]);
        c.args(&args[1..]).envs(ortam);
        let _ = crate::goz_is::komut(&mut c, None, 30);
    });
}

/// PATH'e bakmadan sistem PowerShell'i (PATH yalnız System32 iken ya da PATH'e konan sahte powershell.exe'ye karşı).
pub fn powershell() -> String {
    let kok = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    std::path::Path::new(&kok)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
        .to_string_lossy()
        .into_owned()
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
    fn GetUserDefaultUILanguage() -> u16;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn AllowSetForegroundWindow(pid: u32) -> i32;
}

fn genis(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Dış bağlantı yalnız HTTP(S); virgül Explorer seçenek ayırıcılarına dönüşemez.
pub(crate) fn dis_url_gecerli(s:&str)->bool {
    !s.chars().any(char::is_control)&&crate::goz::re(r#"^https?://[^\s,"<>\\]+$"#).is_match(s)
}
fn yerel_yol(p:&std::path::Path)->Option<String> {
    let s=p.to_str()?;
    if !p.is_absolute()||s.chars().any(|c|c.is_control()||c=='"'){return None}
    let p=p.canonicalize().ok()?;
    let s=p.to_str()?;
    Some(if let Some(s)=s.strip_prefix(r"\\?\UNC\"){format!(r"\\{s}")}else{s.strip_prefix(r"\\?\").unwrap_or(s).to_string()})
}
pub(crate) fn ac_hedefi(p:&str)->Option<String> {
    if p.chars().any(char::is_control){return None}
    if p.starts_with("http://")||p.starts_with("https://") {
        return dis_url_gecerli(p).then(||p.to_string())
    }
    yerel_yol(std::path::Path::new(p))
}
/// lpFile tek hedef, lpParameters NULL: hiçbir URL/yol seçenek gibi ayrıştırılmaz.
pub(crate) fn hedef_ac(p:&str)->bool {
    let Some(p)=ac_hedefi(p)else{return false};
    #[link(name="shell32")]
    unsafe extern "system" {fn ShellExecuteW(h:isize,op:*const u16,file:*const u16,args:*const u16,dir:*const u16,show:i32)->isize;}
    unsafe{ShellExecuteW(0,genis("open").as_ptr(),genis(&p).as_ptr(),std::ptr::null(),std::ptr::null(),1)>32}
}
/// Explorer /select argv'si yerine PIDL: virgüllü dosya adı da tek gerçek dosyadır.
pub(crate) fn hedef_goster(p:&std::path::Path)->bool {
    let Some(p)=yerel_yol(p)else{return false};
    use std::ffi::c_void;
    #[link(name="shell32")]
    unsafe extern "system" {
        fn SHParseDisplayName(s:*const u16,ctx:*const c_void,id:*mut *mut c_void,attr:u32,out:*mut u32)->i32;
        fn SHOpenFolderAndSelectItems(id:*const c_void,n:u32,children:*const *const c_void,flags:u32)->i32;
    }
    #[link(name="ole32")]
    unsafe extern "system" {fn CoInitializeEx(p:*const c_void,mode:u32)->i32;fn CoUninitialize();fn CoTaskMemFree(p:*const c_void);}
    unsafe{
        let init=CoInitializeEx(std::ptr::null(),2); // STA; mevcut COM dairesi varsa korunur.
        if init<0&&init!=0x80010106u32 as i32{return false}
        let mut id=std::ptr::null_mut();
        let r=SHParseDisplayName(genis(&p).as_ptr(),std::ptr::null(),&mut id,0,std::ptr::null_mut());
        let ok=r>=0&&!id.is_null()&&SHOpenFolderAndSelectItems(id,0,std::ptr::null(),0)>=0;
        if !id.is_null(){CoTaskMemFree(id)}if init>=0{CoUninitialize()}ok
    }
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
        let olay = if std::env::args().any(|a| a == "--wake" || a == "--wake-gonder") { ".wake" } else { ".goster" };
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
    pub sayfalar: Vec<String>, // yerel arka uç sayfaları + "ayarlar"
    pub sayfa: String,
}

pub static K: Mutex<Kabuk> = Mutex::new(Kabuk { sayfalar: Vec::new(), sayfa: String::new() });

/// Yerel sayfalar hazır; kayıtlı sayfa geçerliyse o, değilse goz (helm.main ile aynı).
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
           "dil": dil(), "dil_secim": ayar_oku().get("arayuz_dili").cloned().unwrap_or(json!("")),
           "tema_zorla": std::env::var("GOZ_TEMA").unwrap_or_default()})
}

/// Arayüz sayfa değiştirdi; Göz önde mi kararı bu durumdan verilir.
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

/// Arayüz dili: ayar.json "arayuz_dili" (tr/en), yoksa Windows görüntü dili (Türkçe ise tr, değilse en).
pub fn dil() -> &'static str {
    match ayar_oku().get("arayuz_dili").and_then(Value::as_str) {
        Some("tr") => "tr",
        Some("en") => "en",
        _ if std::env::var("MOORLINE_DIL").is_ok_and(|d| d == "en") => "en",
        _ if std::env::var("MOORLINE_DIL").is_ok_and(|d| d == "tr") => "tr",
        _ if unsafe { GetUserDefaultUILanguage() } & 0x3ff == 0x1f => "tr",
        _ => "en",
    }
}

/// Rust'taki kullanıcıya görünen metin: Türkçe ya da İngilizce.
pub fn m(tr: &'static str, en: &'static str) -> &'static str {
    if dil() == "en" { en } else { tr }
}

/// "sistem" seçimi kaydı siler (Windows diline döner).
pub fn dil_yaz(d: &str) -> bool {
    if !matches!(d, "sistem" | "tr" | "en") {
        return false;
    }
    ayar_yaz(Map::from_iter([("arayuz_dili".into(), json!(if d == "sistem" { "" } else { d }))]));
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

/// Kayıtlı pencere yeri (helm.pencere_yeri): ekran değiştiyse ve görünür alanın dışındaysa ortaya alınır (x/y yok).
pub fn pencere_yeri() -> Value {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetSystemMetrics(i: i32) -> i32;
    }
    let p = ayar_oku().get("pencere").and_then(Value::as_object).cloned().unwrap_or_default();
    let s = |k: &str| p.get(k).and_then(Value::as_f64);
    let (w, h) = (s("w").filter(|&v| v != 0.0).unwrap_or(1100.0).max(820.0), s("h").filter(|&v| v != 0.0).unwrap_or(720.0).max(560.0));
    let [sx, sy, sw, sh] = [76, 77, 78, 79].map(|i| unsafe { GetSystemMetrics(i) } as f64); // sanal ekran (tüm monitörler)
    let (x, y) = match (s("x"), s("y")) {
        (Some(x), Some(y)) if sx - w + 120.0 <= x && x <= sx + sw - 120.0 && sy <= y && y <= sy + sh - 80.0 => (json!(x), json!(y)),
        _ => (Value::Null, Value::Null),
    };
    json!({"x": x, "y": y, "w": w.min(sw), "h": h.min(sh), "max": p.get("max").and_then(Value::as_bool).unwrap_or(false)})
}

/// helm.ayarlar: Ayarlar sayfası açılınca bir kez. Araçların dış gereksinimleri yalnız okunur (kurma yok).
pub fn ayarlar() -> Value {
    use std::{net::TcpStream, time::Duration};
    use windows::Win32::System::Registry::*;
    use windows::core::{HSTRING, PWSTR};
    let ortam = |k: &str| PathBuf::from(std::env::var_os(k).unwrap_or_default());
    let pf = std::env::var_os("ProgramFiles").map_or_else(|| PathBuf::from(r"C:\Program Files"), PathBuf::from);
    let net = std::fs::read_dir(pf.join(r"dotnet\shared\Microsoft.WindowsDesktop.App"))
        .is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("10.")));
    let ff = ortam("LOCALAPPDATA").join(r"Microsoft\WinGet\Packages\Gyan.FFmpeg_Microsoft.Winget.Source_8wekyb3d8bbwe\ffmpeg-9.0-full_build\bin\ffmpeg.exe");
    let ffmpeg = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|d| d.join("ffmpeg.exe").is_file()) || ff.exists();
    // usbmuxd (Apple Devices / iTunes) 27015'te dinler: yalnız bağlan-kapat
    let apple = TcpStream::connect_timeout(&([127, 0, 0, 1], 27015).into(), Duration::from_millis(300)).is_ok();
    let anahtar_var = |yol: &str| unsafe {
        let mut h = HKEY::default();
        let ok = RegOpenKeyExW(HKEY_LOCAL_MACHINE, &HSTRING::from(yol), None, KEY_READ, &mut h).is_ok();
        if ok {
            let _ = RegCloseKey(h);
        }
        ok
    };
    // ROOT\DISPLAY\* içinde Root\MttVDD donanım kimliği
    let vdd = || unsafe {
        let kok = r"SYSTEM\CurrentControlSet\Enum\ROOT\DISPLAY";
        let mut h = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, &HSTRING::from(kok), None, KEY_READ, &mut h).is_err() {
            return false;
        }
        let mut bulundu = false;
        for i in 0.. {
            let mut ad = [0u16; 256];
            let mut n = ad.len() as u32;
            if RegEnumKeyExW(h, i, Some(PWSTR(ad.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            let alt = format!(r"{kok}\{}", String::from_utf16_lossy(&ad[..n as usize]));
            let mut b = [0u16; 2048];
            let mut bayt = (b.len() * 2) as u32;
            if RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(alt), &HSTRING::from("HardwareID"), RRF_RT_REG_MULTI_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut bayt)).is_ok()
                && String::from_utf16_lossy(&b[..bayt as usize / 2]).to_lowercase().contains("mttvdd")
            {
                bulundu = true;
                break;
            }
        }
        let _ = RegCloseKey(h);
        bulundu
    };
    json!({"surum": surum(), "bagimlilik": [
        {"ad": ".NET 10", "kim": "İkinci ekran · Kamera", "var": net},
        {"ad": "ffmpeg", "kim": "İkinci ekran · Kamera", "var": ffmpeg},
        {"ad": "Apple Devices", "kim": "USB bağlantısı", "var": apple},
        {"ad": "Sanal ekran sürücüsü", "kim": "İkinci ekran", "var": vdd()},
        {"ad": "Sanal kamera", "kim": "Kamera", "var": anahtar_var(r"SOFTWARE\Classes\CLSID\{E496FA53-5A62-4F67-A155-F668356D0CD6}\InprocServer32")},
    ]})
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

/// Python helm.surum ile aynı: git çalıştırmadan pc/.git okunur; yoksa 1.0.
pub fn surum()->String {
    let oku=||->Option<String>{let g=crate::sayfalar::kok()?.join(".git");let mut r=std::fs::read_to_string(g.join("HEAD")).ok()?.trim().to_string();if let Some(ad)=r.strip_prefix("ref: "){r=std::fs::read_to_string(g.join(ad)).ok().or_else(||std::fs::read_to_string(g.join("packed-refs")).ok()?.lines().find(|l|l.ends_with(&format!(" {ad}"))).and_then(|l|l.split_whitespace().next()).map(String::from))?.trim().to_string();}Some(format!("1.0 · {}",r.chars().take(7).collect::<String>()))};
    oku().unwrap_or_else(||"1.0".into())
}
