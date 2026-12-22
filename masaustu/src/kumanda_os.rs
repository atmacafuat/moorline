//! Kumanda çekirdeğinin Windows çağrıları (kumanda/pc/src/os.rs; Moorline içinde tepsi, simge ve ayrı arayüz yok).
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::Security::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Shutdown::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Eski kumanda.exe ile aynı kilit (8790'da); deneme portunda (KUMANDA_PORT) ayrı ad: gerçek çekirdeğe dokunmaz.
pub fn tek_ornek(port: u16) -> bool {
    let ad = wide(&format!(r"Local\KumandaCekirdek{}", if port == 8790 { String::new() } else { format!(".{port}") }));
    unsafe {
        let Ok(h) = CreateMutexW(None, false, PCWSTR(ad.as_ptr())) else { return false };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = CloseHandle(h); // açık kalırsa öbür çekirdek kapanınca kilit bizde asılı kalır, yeniden denenemez
            return false;
        }
        true // kilit bizde: tanıtıcı süreç boyunca açık kalır (bilerek kapatılmaz)
    }
}

pub fn rastgele(b: &mut [u8]) {
    unsafe {
        let _ = BCryptGenRandom(None, b, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    }
}

pub fn pc_adi() -> String {
    unsafe {
        let mut b = [0u16; 256];
        let mut n = b.len() as u32;
        if GetComputerNameExW(ComputerNameDnsHostname, Some(PWSTR(b.as_mut_ptr())), &mut n).is_ok() {
            return String::from_utf16_lossy(&b[..n as usize]);
        }
    }
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PC".into())
}

pub fn yerel_zaman() -> String {
    let t = unsafe { GetLocalTime() };
    format!("{}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

pub fn veri_dizini() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("Kumanda")
}

/// eylemler.txt: eskiden kumanda.exe'nin yanındaydı; artık %APPDATA%\Kumanda'da (exe tek dosya, kurulum klasörü yazılamaz).
/// İlk açılışta eski dosya (KUMANDA_ESKI ya da kaynak ağacındaki kumanda/pc/target/release) bir kez kopyalanır.
pub fn eylem_dosyasi() -> PathBuf {
    let yeni = veri_dizini().join("eylemler.txt");
    if !yeni.exists() {
        // Kök bulunamazsa göç yok (boş yol cwd'ye çözülmesin).
        let eski = std::env::var_os("KUMANDA_ESKI")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| crate::sayfalar::kok().map(|k| k.join(r"..\kumanda\pc\target\release")));
        let _ = std::fs::create_dir_all(veri_dizini());
        for ad in ["eylemler.txt", "eylemler.txt.yedek"] {
            if let Some(eski) = eski.as_ref().filter(|e| e.join(ad).exists()) {
                let _ = std::fs::copy(eski.join(ad), veri_dizini().join(ad));
            }
        }
    }
    yeni
}

pub fn ortam_ac(s: &str) -> String {
    let w = wide(s);
    let mut b = vec![0u16; 1024];
    let n = unsafe { ExpandEnvironmentStringsW(PCWSTR(w.as_ptr()), Some(&mut b)) } as usize;
    if n == 0 || n > b.len() {
        return s.to_string();
    }
    String::from_utf16_lossy(&b[..n - 1])
}

/// (özel bayt MB, toplam CPU süresi 100 ns biriminde)
pub fn bellek_cpu() -> (f64, u64) {
    unsafe {
        let p = GetCurrentProcess();
        let mut c = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        let _ = GetProcessMemoryInfo(p, &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, c.cb);
        let (mut a, mut b, mut k, mut u) = Default::default();
        let _ = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u);
        let ft = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
        (c.PrivateUsage as f64 / 1048576.0, ft(k) + ft(u))
    }
}

// ---------- pencereler ----------

pub struct Pencere {
    pub hwnd: HWND,
    pub exe: String,
    pub baslik: String,
}

/// Görünür, sahipsiz, başlıklı üst pencereler (çağrı anında; polling yok).
pub fn pencereler() -> Vec<Pencere> {
    let mut v: Vec<Pencere> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(pencere_cb), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

unsafe extern "system" fn pencere_cb(h: HWND, l: LPARAM) -> BOOL {
    unsafe {
        let v = &mut *(l.0 as *mut Vec<Pencere>);
        if !IsWindowVisible(h).as_bool() || !GetWindow(h, GW_OWNER).unwrap_or_default().is_invalid() {
            return TRUE;
        }
        let mut gizli = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut gizli as *mut _ as *mut c_void, 4);
        let mut t = [0u16; 256];
        let n = GetWindowTextW(h, &mut t);
        if gizli == 0 && n > 0 {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            v.push(Pencere { hwnd: h, exe: surec_adi(pid), baslik: String::from_utf16_lossy(&t[..n as usize]) });
        }
        TRUE
    }
}

fn surec_adi(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let mut b = [0u16; 520];
        let mut n = b.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        if !ok {
            return String::new();
        }
        let yol = String::from_utf16_lossy(&b[..n as usize]);
        yol.rsplit('\\').next().unwrap_or("").to_lowercase()
    }
}

/// Eşleşen pencere: "x.exe" → süreç adı, aksi halde tam pencere başlığı.
pub fn bul<'a>(ps: &'a [Pencere], surec: &str) -> Option<&'a Pencere> {
    if surec.is_empty() {
        return None;
    }
    let s = surec.to_lowercase();
    if s.ends_with(".exe") {
        ps.iter().find(|p| p.exe == s)
    } else {
        ps.iter().find(|p| p.baslik == surec)
    }
}

pub fn one_getir(h: HWND) {
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        // Arka plandaki süreç ön plan hakkını Alt basımıyla kazanır.
        tus(VK_MENU);
        let _ = SetForegroundWindow(h);
    }
}

fn tus(vk: VIRTUAL_KEY) {
    let k = |f| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: f, ..Default::default() } },
    };
    unsafe {
        SendInput(&[k(KEYBD_EVENT_FLAGS(0)), k(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32);
    }
}

/// Kabuksuz başlatma, normal öncelik. `arg` olduğu gibi geçer.
/// Helm'in iş nesnesinden ayrılır (Helm kapanınca açılan uygulama ölmez); iş izin vermezse bayraksız dener.
pub fn baslat(exe: &str, arg: &str) -> bool {
    let mut c = std::process::Command::new(exe);
    c.creation_flags(NORMAL_PRIORITY_CLASS.0 | CREATE_BREAKAWAY_FROM_JOB.0);
    // Hub kipinde stdin Helm borusu: miras kalırsa çocuk, bekleyen ReadFile yüzünden açılışta takılır.
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    if let Some(d) = Path::new(exe).parent() {
        c.current_dir(d);
    }
    if !arg.is_empty() {
        c.raw_arg(arg);
    }
    match c.spawn() {
        Err(e) if e.raw_os_error() == Some(ERROR_ACCESS_DENIED.0 as i32) => {
            c.creation_flags(NORMAL_PRIORITY_CLASS.0);
            c.spawn().is_ok()
        }
        r => r.is_ok(),
    }
}

/// LAN arayüz adresi. UDP connect paket göndermez; yalnız yönlendirme tablosundan seçer.
pub fn lan_ip() -> String {
    std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| s.connect("8.8.8.8:80").and(s.local_addr()))
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "—".into())
}

// ---------- güç ----------

fn kapatma_yetkisi() {
    unsafe {
        let mut tok = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut tok).is_err() {
            return;
        }
        let mut luid = LUID::default();
        if LookupPrivilegeValueW(None, SE_SHUTDOWN_NAME, &mut luid).is_ok() {
            let tp = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }],
            };
            let _ = AdjustTokenPrivileges(tok, false, Some(&tp), 0, None, None);
        }
        let _ = CloseHandle(tok);
    }
}

pub fn kilitle() {
    unsafe {
        let _ = LockWorkStation();
    }
}

pub fn uyku() {
    kapatma_yetkisi();
    unsafe {
        let _ = SetSuspendState(false, false, false);
    }
}

/// Zorlamadan kapat/yeniden başlat (açık uygulamalar kaydetmeyi sorabilir).
pub fn kapat(yeniden: bool) {
    kapatma_yetkisi();
    let f = if yeniden { EWX_REBOOT } else { EWX_SHUTDOWN | EWX_POWEROFF };
    unsafe {
        let _ = ExitWindowsEx(f, SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_FLAG_PLANNED);
    }
}

// ---------- ses ----------

pub fn ses_tus(islem: &str) -> bool {
    let vk = match islem {
        "+" => VK_VOLUME_UP,
        "-" => VK_VOLUME_DOWN,
        "sessiz" => VK_VOLUME_MUTE,
        _ => return false,
    };
    tus(vk);
    true
}

pub fn medya_tus(islem: &str) -> bool {
    let vk = match islem {
        "oynat" => VK_MEDIA_PLAY_PAUSE,
        "ileri" => VK_MEDIA_NEXT_TRACK,
        "geri" => VK_MEDIA_PREV_TRACK,
        _ => return false,
    };
    tus(vk);
    true
}

fn ses_uc() -> Option<IAudioEndpointVolume> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let d = en.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        d.Activate(CLSCTX_ALL, None).ok()
    }
}

/// (seviye 0-100, sessiz) — okunamazsa None.
pub fn ses_oku() -> Option<(u32, bool)> {
    let v = ses_uc()?;
    unsafe {
        let s = v.GetMasterVolumeLevelScalar().ok()?;
        let m = v.GetMute().ok()?.as_bool();
        Some(((s * 100.0).round() as u32, m))
    }
}

/// Seviye (0-100) ve/veya sessiz ayarı; uç yoksa false.
pub fn ses_ayarla(seviye: Option<u32>, sessiz: Option<bool>) -> bool {
    let Some(v) = ses_uc() else { return false };
    unsafe {
        let a = seviye.is_none_or(|s| v.SetMasterVolumeLevelScalar(s.min(100) as f32 / 100.0, std::ptr::null()).is_ok());
        let b = sessiz.is_none_or(|m| v.SetMute(m, std::ptr::null()).is_ok());
        a && b
    }
}

// ---------- parlaklık (DDC/CI, birincil ekran) ----------

/// Birincil ekranın fiziksel monitörüne `f` uygulanır; DDC/CI desteklemeyen ekranda None.
fn monitor<T>(f: impl Fn(HANDLE) -> Option<T>) -> Option<T> {
    use windows::Win32::Devices::Display::*;
    unsafe {
        let hm = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut n = 0u32;
        GetNumberOfPhysicalMonitorsFromHMONITOR(hm, &mut n).ok()?;
        if n == 0 {
            return None;
        }
        let mut v = vec![PHYSICAL_MONITOR::default(); n as usize];
        GetPhysicalMonitorsFromHMONITOR(hm, &mut v).ok()?;
        let r = v.iter().find_map(|m| f(m.hPhysicalMonitor));
        let _ = DestroyPhysicalMonitors(&v);
        r
    }
}

// Dizüstü iç panel: WMI root\WMI WmiMonitorBrightness(Methods).
fn wmi() -> Option<windows::Win32::System::Wmi::IWbemServices> {
    use windows::Win32::System::Wmi::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        // Süreçte bir kez geçerli; ikinci çağrının hatası önemsiz.
        let _ = CoInitializeSecurity(None, -1, None, None, RPC_C_AUTHN_LEVEL_DEFAULT, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE, None);
        let l: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
        l.ConnectServer(&BSTR::from("ROOT\\WMI"), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None).ok()
    }
}

fn wmi_ilk(s: &windows::Win32::System::Wmi::IWbemServices, sorgu: &str) -> Option<windows::Win32::System::Wmi::IWbemClassObject> {
    use windows::Win32::System::Wmi::*;
    unsafe {
        let en = s.ExecQuery(&BSTR::from("WQL"), &BSTR::from(sorgu), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None).ok()?;
        let mut o = [None];
        let mut n = 0u32;
        let _ = en.Next(WBEM_INFINITE, &mut o, &mut n);
        o[0].take()
    }
}

fn wmi_oku() -> Option<u32> {
    let s = wmi()?;
    let o = wmi_ilk(&s, "SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active=TRUE")?;
    unsafe {
        let mut v = VARIANT::default();
        o.Get(w!("CurrentBrightness"), 0, &mut v, None, None).ok()?;
        windows::Win32::System::Variant::VariantToUInt32(&v).ok().map(|x| x.min(100))
    }
}

fn wmi_ayarla(p: u32) -> bool {
    use windows::Win32::System::Wmi::*;
    let f = || -> Option<()> {
        let s = wmi()?;
        let o = wmi_ilk(&s, "SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE")?;
        unsafe {
            let mut yol = VARIANT::default();
            o.Get(w!("__PATH"), 0, &mut yol, None, None).ok()?;
            let yol = BSTR::try_from(&yol).ok()?;
            let mut sinif = None;
            s.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), WBEM_GENERIC_FLAG_TYPE(0), None, Some(&mut sinif), None).ok()?;
            let mut m = None;
            sinif?.GetMethod(w!("WmiSetBrightness"), 0, &mut m, std::ptr::null_mut()).ok()?;
            let g = m?.SpawnInstance(0).ok()?;
            g.Put(w!("Timeout"), 0, &VARIANT::from(0i32), 0).ok()?;
            g.Put(w!("Brightness"), 0, &VARIANT::from(p.min(100) as i32), 0).ok()?;
            s.ExecMethod(&yol, &BSTR::from("WmiSetBrightness"), WBEM_GENERIC_FLAG_TYPE(0), None, &g, None, None).ok()
        }
    };
    f().is_some()
}

/// Parlaklık 0-100: önce WMI (dizüstü), sonra DDC/CI (harici monitör); desteklenmiyorsa None.
pub fn parlaklik_oku() -> Option<u32> {
    use windows::Win32::Devices::Display::GetMonitorBrightness;
    if let Some(p) = wmi_oku() {
        return Some(p);
    }
    monitor(|h| unsafe {
        let (mut a, mut c, mut b) = (0u32, 0u32, 0u32);
        if GetMonitorBrightness(h, &mut a, &mut c, &mut b) == 0 || b <= a {
            return None;
        }
        Some(((c.clamp(a, b) - a) * 100 + (b - a) / 2) / (b - a))
    })
}

pub fn parlaklik_ayarla(p: u32) -> bool {
    use windows::Win32::Devices::Display::{GetMonitorBrightness, SetMonitorBrightness};
    if wmi_ayarla(p) {
        return true;
    }
    monitor(|h| unsafe {
        let (mut a, mut c, mut b) = (0u32, 0u32, 0u32);
        if GetMonitorBrightness(h, &mut a, &mut c, &mut b) == 0 || b <= a {
            return None;
        }
        (SetMonitorBrightness(h, a + (b - a) * p.min(100) / 100) != 0).then_some(())
    })
    .is_some()
}

/// Çalan medya (WinRT GSMTC): (başlık, sanatçı, oynuyor mu, uygulama). Oturum yoksa None.
pub fn medya_oku() -> Option<(String, String, bool, String)> {
    use windows::Media::Control::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let s = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok()?.join().ok()?.GetCurrentSession().ok()?;
    let p = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let oynuyor = s.GetPlaybackInfo().and_then(|b| b.PlaybackStatus()).ok() == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
    let uyg = uygulama_adi(&s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default());
    Some((p.Title().ok()?.to_string(), p.Artist().map(|h| h.to_string()).unwrap_or_default(), oynuyor, uyg))
}

/// "Spotify.exe" → "Spotify", "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic" → "ZuneMusic".
pub fn uygulama_adi(a: &str) -> String {
    let a = a.rsplit('!').next().unwrap_or(a);
    let a = a.strip_suffix(".exe").or_else(|| a.strip_suffix(".EXE")).unwrap_or(a);
    a.rsplit('.').next().unwrap_or(a).to_string()
}

// ---------- kısayol ızgarası ----------

/// deck::Girdi dizisini tek SendInput çağrısıyla gönderir (yönetici pencerelerine UIPI yüzünden ulaşmaz).
pub fn gonder(g: &[crate::deck::Girdi]) -> bool {
    use crate::deck::Girdi;
    let v: Vec<INPUT> = g
        .iter()
        .map(|x| {
            let ki = match *x {
                Girdi::Vk { vk, yukari, ext } => KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    dwFlags: KEYBD_EVENT_FLAGS(if yukari { KEYEVENTF_KEYUP.0 } else { 0 } | if ext { KEYEVENTF_EXTENDEDKEY.0 } else { 0 }),
                    ..Default::default()
                },
                Girdi::Uni { k, yukari } => KEYBDINPUT {
                    wScan: k,
                    dwFlags: KEYBD_EVENT_FLAGS(KEYEVENTF_UNICODE.0 | if yukari { KEYEVENTF_KEYUP.0 } else { 0 }),
                    ..Default::default()
                },
            };
            INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki } }
        })
        .collect();
    unsafe { SendInput(&v, size_of::<INPUT>() as i32) as usize == v.len() }
}

/// Dosya ya da URL varsayılan uygulamayla (kabuk komutu yok).
/// URL telefondan yazılabilir: ortam değişkeni genişletilmez (`%API_KEY%` sızmasın), Explorer argv'sine girmez
/// (ShellExecute, lpParameters NULL). Yerel yol yalnız PC'de yazılır (deck.json); `%USERPROFILE%` gibi açılır.
pub fn dosya_ac(hedef: &str) -> bool {
    if hedef.starts_with("http://") || hedef.starts_with("https://") {
        return crate::kabuk::hedef_ac(hedef);
    }
    baslat(&ortam_ac(r"%SystemRoot%\explorer.exe"), &format!("\"{}\"", ortam_ac(hedef).replace('"', "")))
}

#[cfg(test)]
mod dene {
    #[test]
    fn url_explorer_argvine_girmez() {
        // Geçersiz URL ShellExecute'a varmadan düşer (eskiden Explorer'a ham argüman olarak gidip "açıldı" dönerdi).
        for h in [r#"https://a.com/"/select,C:\"#, "https://a.com/,/root,C:\\", "https://a.com/x <y>", "http://a\u{7}b"] {
            assert!(!super::dosya_ac(h), "{h}");
        }
    }
}
