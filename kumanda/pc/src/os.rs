// Windows çağrıları: tek örnek, süreç/pencere, güç, ses, mDNS, tepsi, simge.
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::NetworkManagement::Dns::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::Security::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::SetSuspendState;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Shutdown::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn tek_ornek() -> bool {
    // Tanıtıcı süreç boyunca açık kalır (bilerek kapatılmaz).
    unsafe { CreateMutexW(None, false, w!("Local\\KumandaCekirdek")).is_ok() && GetLastError() != ERROR_ALREADY_EXISTS }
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

pub fn exe_dizini() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default()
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

pub fn arayuz_ac() {
    if let Ok(e) = std::env::current_exe() {
        let _ = std::process::Command::new(e).arg("--ui").spawn();
    }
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

// ---------- mDNS ----------

pub fn mdns(port: u16) {
    unsafe {
        let ad = pc_adi();
        let ornek = wide(&format!("{ad}._kumanda._tcp.local"));
        let host = wide(&format!("{ad}.local"));
        // IP verilmez: Windows kendi host.local kaydını yanıtlar, DHCP değişse de doğru kalır.
        let i = DnsServiceConstructInstance(PCWSTR(ornek.as_ptr()), PCWSTR(host.as_ptr()), None, None, port, 0, 0, 0, std::ptr::null(), std::ptr::null());
        if i.is_null() {
            return;
        }
        let r = Box::leak(Box::new(DNS_SERVICE_REGISTER_REQUEST {
            Version: DNS_QUERY_REQUEST_VERSION1.0,
            InterfaceIndex: 0,
            pServiceInstance: i,
            pRegisterCompletionCallback: Some(mdns_cb),
            pQueryContext: std::ptr::null_mut(),
            hCredentials: HANDLE::default(),
            unicastEnabled: false.into(),
        }));
        DnsServiceRegister(r, None);
    }
}

unsafe extern "system" fn mdns_cb(_s: u32, _c: *const c_void, i: *const DNS_SERVICE_INSTANCE) {
    if !i.is_null() {
        DnsServiceFreeInstance(i);
    }
}

// ---------- tepsi ----------

static TEPSI: AtomicIsize = AtomicIsize::new(0);
static GOREV_CUBUGU: AtomicU32 = AtomicU32::new(0);
const TEPSI_MSG: u32 = WM_APP + 1;

/// Simge açıkken gizli pencere GetMessage'da bekler: boşta 0 CPU.
pub fn tepsi(acik: bool) {
    if acik {
        if TEPSI.load(Ordering::SeqCst) == 0 {
            TEPSI.store(-1, Ordering::SeqCst);
            std::thread::spawn(|| unsafe { tepsi_dongu() });
        }
    } else {
        let h = TEPSI.swap(0, Ordering::SeqCst);
        if h > 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut c_void)), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

unsafe fn tepsi_dongu() {
    let hi: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
    let wc = WNDCLASSW { lpfnWndProc: Some(tepsi_proc), hInstance: hi, lpszClassName: w!("KumandaTepsi"), ..Default::default() };
    RegisterClassW(&wc);
    GOREV_CUBUGU.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::SeqCst);
    let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("KumandaTepsi"), w!("Kumanda"), WS_OVERLAPPED, 0, 0, 0, 0, None, None, Some(hi), None) else {
        TEPSI.store(0, Ordering::SeqCst);
        return;
    };
    if TEPSI.compare_exchange(-1, h.0 as isize, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        let _ = DestroyWindow(h); // bu arada kapatıldı
        return;
    }
    simge_ekle(h, NIM_ADD);
    let mut m = MSG::default();
    while GetMessageW(&mut m, None, 0, 0).as_bool() {
        DispatchMessageW(&m);
    }
}

unsafe fn simge_ekle(h: HWND, islem: NOTIFY_ICON_MESSAGE) {
    let mut d = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: h,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TEPSI_MSG,
        hIcon: simge(32),
        ..Default::default()
    };
    for (i, c) in "Kumanda".encode_utf16().enumerate() {
        d.szTip[i] = c;
    }
    let _ = Shell_NotifyIconW(islem, &d);
}

unsafe extern "system" fn tepsi_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        TEPSI_MSG => {
            let e = (l.0 & 0xFFFF) as u32;
            if e == WM_LBUTTONUP || e == WM_RBUTTONUP {
                arayuz_ac();
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, ..Default::default() };
            let _ = Shell_NotifyIconW(NIM_DELETE, &d);
            let _ = DestroyWindow(h);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ if m != 0 && m == GOREV_CUBUGU.load(Ordering::SeqCst) => {
            simge_ekle(h, NIM_ADD); // Explorer yeniden başladı
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

/// Mürekkep kare + kemik rengi ekran çizgisi; kaynak dosyası gerektirmez.
pub fn simge(n: i32) -> HICON {
    let s = n as f32 / 32.0;
    let mut px = vec![0u32; (n * n) as usize];
    let kutu = |x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32| x >= x0 * s && x < x1 * s && y >= y0 * s && y < y1 * s;
    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // yuvarlatılmış kare kapsaması (r = 8)
            let r = 8.0 * s;
            let cx = fx.clamp(r, n as f32 - r);
            let cy = fy.clamp(r, n as f32 - r);
            let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
            let a = (r - d + 0.5).clamp(0.0, 1.0);
            if a <= 0.0 {
                continue;
            }
            let ekran = (kutu(fx, fy, 7.0, 8.0, 25.0, 21.0) && !kutu(fx, fy, 9.0, 10.0, 23.0, 19.0))
                || kutu(fx, fy, 15.0, 21.0, 17.0, 24.0)
                || kutu(fx, fy, 11.0, 24.0, 21.0, 26.0);
            let (r_, g, b) = if ekran { (0xF4, 0xEF, 0xE7) } else { (0x0E, 0x0F, 0x12) };
            let al = (a * 255.0) as u32;
            let pm = |c: u32| c * al / 255;
            px[(y * n + x) as usize] = (al << 24) | (pm(r_) << 16) | (pm(g) << 8) | pm(b);
        }
    }
    unsafe {
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: n,
                biHeight: -n,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = std::ptr::null_mut();
        let Ok(renk) = CreateDIBSection(None, &bi, DIB_RGB_COLORS, &mut bits, None, 0) else { return HICON::default() };
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u32, px.len());
        let maske = CreateBitmap(n, n, 1, 1, None);
        let ii = ICONINFO { fIcon: TRUE, xHotspot: 0, yHotspot: 0, hbmMask: maske, hbmColor: renk };
        let h = CreateIconIndirect(&ii).unwrap_or_default();
        let _ = DeleteObject(renk.into());
        let _ = DeleteObject(maske.into());
        h
    }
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
