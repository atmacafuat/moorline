//! Wake Windows kabuğu. Denemeler MOORLINE_SAGTIK_KOK altında izole edilir.
use crate::{kabuk, sunucu};
use std::{
    io,
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
};
use tauri::{AppHandle, Manager};
static KILIT: Mutex<()> = Mutex::new(());
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
const HKCU: isize = 0x80000001u32 as i32 as isize;
#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(h: isize, s: *const u16, o: u32, a: u32, r: *mut isize) -> i32;
    fn RegCreateKeyExW(
        h: isize,
        s: *const u16,
        r: u32,
        c: *const u16,
        o: u32,
        a: u32,
        sa: *const u8,
        k: *mut isize,
        d: *mut u32,
    ) -> i32;
    fn RegSetValueExW(h: isize, n: *const u16, r: u32, t: u32, d: *const u8, b: u32) -> i32;
    fn RegQueryValueExW(
        h: isize,
        n: *const u16,
        r: *mut u32,
        t: *mut u32,
        d: *mut u8,
        b: *mut u32,
    ) -> i32;
    fn RegCloseKey(h: isize) -> i32;
    fn RegDeleteTreeW(h: isize, s: *const u16) -> i32;
}
fn hata(c: i32) -> io::Result<()> {
    if c == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(c))
    }
}
fn kokler() -> [String; 2] {
    let on = std::env::var("MOORLINE_SAGTIK_KOK")
        .ok()
        .filter(|s| !s.is_empty());
    let kok = on.unwrap_or_else(|| {
        if kabuk::deneme() {
            r"Software\MoorlineWakeDene".into()
        } else {
            r"Software\Classes".into()
        }
    });
    [
        format!(r"{kok}\*\shell\Wake"),
        format!(r"{kok}\Directory\shell\Wake"),
    ]
}
fn var_yol(p: &str) -> bool {
    unsafe {
        let mut h = 0;
        let ok = RegOpenKeyExW(HKCU, w(p).as_ptr(), 0, 0x20019, &mut h) == 0;
        if ok {
            RegCloseKey(h);
        }
        ok
    }
}
pub fn var() -> bool {
    let p = &kokler()[0];
    var_yol(&format!(r"{p}\shell\zsec\command")) || var_yol(&format!(r"{p}\command"))
}
fn sil(p: &str) -> io::Result<()> {
    let c = unsafe { RegDeleteTreeW(HKCU, w(p).as_ptr()) };
    if c == 2 { Ok(()) } else { hata(c) }
}
fn yaz(p: &str, n: &str, v: &str) -> io::Result<()> {
    unsafe {
        let mut h = 0;
        hata(RegCreateKeyExW(
            HKCU,
            w(p).as_ptr(),
            0,
            std::ptr::null(),
            0,
            0x20006,
            std::ptr::null(),
            &mut h,
            std::ptr::null_mut(),
        ))?;
        let b = w(v);
        let r = hata(RegSetValueExW(
            h,
            w(n).as_ptr(),
            0,
            1,
            b.as_ptr().cast(),
            (b.len() * 2) as u32,
        ));
        RegCloseKey(h);
        r
    }
}
fn dword(p: &str, n: &str, v: u32) -> io::Result<()> {
    unsafe {
        let mut h = 0;
        hata(RegOpenKeyExW(HKCU, w(p).as_ptr(), 0, 2, &mut h))?;
        let r = hata(RegSetValueExW(
            h,
            w(n).as_ptr(),
            0,
            4,
            (&v as *const u32).cast(),
            4,
        ));
        RegCloseKey(h);
        r
    }
}
fn oku(p: &str, n: &str) -> Option<String> {
    unsafe {
        let mut h = 0;
        if RegOpenKeyExW(HKCU, w(p).as_ptr(), 0, 0x20019, &mut h) != 0 {
            return None;
        }
        let mut b = vec![0u16; 32768];
        let mut len = (b.len() * 2) as u32;
        let c = RegQueryValueExW(
            h,
            w(n).as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            b.as_mut_ptr().cast(),
            &mut len,
        );
        RegCloseKey(h);
        if c != 0 {
            return None;
        }
        Some(
            String::from_utf16_lossy(&b[..len as usize / 2])
                .trim_end_matches('\0')
                .into(),
        )
    }
}
fn menu_ad(s: &str) -> String {
    let s: String = s.chars().filter(|c| *c >= ' ' && *c != '\u{7f}').collect();
    let s: String = s
        .trim_start_matches(['@', ' '])
        .trim()
        .chars()
        .take(60)
        .collect();
    if s.is_empty() {
        "Cihaz".into()
    } else {
        s.replace('&', "&&")
    }
}
fn kur() -> io::Result<()> {
    let exe = std::env::current_exe()?.to_string_lossy().into_owned();
    let icons = kabuk::VERI.join("wake-onbellek");
    std::fs::create_dir_all(&icons)?;
    for (n, b) in [
        (
            "telefon.ico",
            include_bytes!("../../pc/helm/telefon.ico").as_slice(),
        ),
        ("pc.ico", include_bytes!("../../pc/helm/pc.ico").as_slice()),
    ] {
        std::fs::write(icons.join(n), b)?;
    }
    for p in kokler() {
        sil(&p)?;
        for (n, v) in [
            ("MUIVerb", "Wake"),
            ("Icon", exe.as_str()),
            ("SubCommands", ""),
            ("MultiSelectModel", "Player"),
        ] {
            yaz(&p, n, v)?
        }
        let mut i = 0;
        for c in sunucu::cihazlar().iter().filter(|c| c["onayli"] == true) {
            let cid = c["id"].as_str().unwrap_or("");
            if !crate::goz::re(r"^[a-z0-9-]{1,32}$").is_match(cid) {
                continue;
            }
            let alt = format!(r"{p}\shell\c{i:02}");
            yaz(&alt, "MUIVerb", &menu_ad(c["ad"].as_str().unwrap_or("")))?;
            yaz(
                &alt,
                "Icon",
                &icons
                    .join(if c["tur"] == "pc" {
                        "pc.ico"
                    } else {
                        "telefon.ico"
                    })
                    .to_string_lossy(),
            )?;
            yaz(&alt, "MultiSelectModel", "Player")?;
            yaz(
                &format!(r"{alt}\command"),
                "",
                &format!("\"{exe}\" --wake-gonder --cihaz {cid} \"%1\""),
            )?;
            i += 1;
        }
        let alt = format!(r"{p}\shell\zsec");
        yaz(&alt, "MUIVerb", crate::kabuk::m("Alıcı seç…", "Choose recipient…"))?;
        yaz(&alt, "MultiSelectModel", "Player")?;
        dword(&alt, "CommandFlags", if i > 0 { 0x20 } else { 0 })?;
        yaz(
            &format!(r"{alt}\command"),
            "",
            &format!("\"{exe}\" --wake-gonder \"%1\""),
        )?;
    }
    Ok(())
}
pub fn ayarla(acik: bool) -> io::Result<()> {
    let _k = KILIT.lock().unwrap();
    if acik {
        kur()
    } else {
        for p in kokler() {
            sil(&p)?
        }
        Ok(())
    }
}
pub fn yenile() {
    let _k = KILIT.lock().unwrap();
    if var() {
        if let Err(e) = kur() {
            crate::kayit(&format!("wake: sağ tık yenilenemedi: {e}"))
        }
    }
}
pub fn indirilenler() -> PathBuf {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let p = oku(
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders",
        "{374DE290-123F-4565-9164-39C4925E467B}",
    )
    .unwrap_or_else(|| format!(r"{home}\Downloads"));
    let mut p = p;
    for (k, v) in std::env::vars() {
        p = p.replace(&format!("%{k}%"), &v)
    }
    p.into()
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetDiskFreeSpaceExW(p: *const u16, a: *mut u64, t: *mut u64, f: *mut u64) -> i32;
    fn CreateEventW(a: *const std::ffi::c_void, m: i32, i: i32, n: *const u16) -> isize;
    fn WaitForSingleObject(h: isize, t: u32) -> u32;
    fn CreateMutexW(a: *const std::ffi::c_void, s: i32, n: *const u16) -> isize;
    fn ReleaseMutex(h: isize) -> i32;
    fn CloseHandle(h: isize) -> i32;
}
pub struct SpoolKilit(isize);
impl Drop for SpoolKilit {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}
pub fn spool_kilit() -> io::Result<SpoolKilit> {
    unsafe {
        let h = CreateMutexW(
            std::ptr::null(),
            0,
            w(&(kabuk::tek_ad() + ".wake-spool")).as_ptr(),
        );
        if h == 0 {
            return Err(io::Error::last_os_error());
        }
        match WaitForSingleObject(h, u32::MAX) {
            0 | 0x80 => Ok(SpoolKilit(h)),
            _ => {
                CloseHandle(h);
                Err(io::Error::last_os_error())
            }
        }
    }
}
pub fn bos_alan(p: &Path) -> io::Result<u64> {
    let b: Vec<_> = p.as_os_str().encode_wide().chain([0]).collect();
    let mut f = 0;
    if unsafe {
        GetDiskFreeSpaceExW(
            b.as_ptr(),
            &mut f,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } == 0
    {
        Err(io::Error::last_os_error())
    } else {
        Ok(f)
    }
}
pub fn bekle(f: impl Fn() + Send + 'static) {
    let h = unsafe {
        CreateEventW(
            std::ptr::null(),
            0,
            0,
            w(&(kabuk::tek_ad() + ".wake")).as_ptr(),
        )
    };
    std::thread::spawn(move || unsafe {
        while h != 0 && WaitForSingleObject(h, u32::MAX) == 0 {
            f()
        }
    });
}
#[repr(C)]
struct DosyaBilgi {
    h: isize,
    i: i32,
    a: u32,
    ad: [u16; 260],
    tur: [u16; 80],
}
#[repr(C)]
struct Islem {
    h: isize,
    f: u32,
    from: *const u16,
    to: *const u16,
    flags: u16,
    iptal: i32,
    m: isize,
    title: *const u16,
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn SHGetFileInfoW(p: *const u16, a: u32, i: *mut DosyaBilgi, b: u32, f: u32) -> usize;
    fn SHFileOperationW(i: *mut Islem) -> i32;
    fn SHQueryUserNotificationState(s: *mut i32) -> i32;
}
pub fn gorunen_ad(p: &Path) -> String {
    unsafe {
        let mut i: DosyaBilgi = std::mem::zeroed();
        let b: Vec<_> = p.as_os_str().encode_wide().chain([0]).collect();
        if SHGetFileInfoW(
            b.as_ptr(),
            0,
            &mut i,
            std::mem::size_of::<DosyaBilgi>() as u32,
            0x200,
        ) != 0
        {
            let n = i.ad.iter().position(|c| *c == 0).unwrap_or(260);
            String::from_utf16_lossy(&i.ad[..n])
        } else {
            p.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        }
    }
}
pub fn tam_ekran() -> bool {
    let mut s = 0;
    unsafe {
        SHQueryUserNotificationState(&mut s);
    }
    matches!(s, 2 | 3 | 4)
}
pub fn sessiz_goster(win: &tauri::WebviewWindow) {
    if let Ok(h) = win.hwnd() {
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::*;
            let hwnd = windows::Win32::Foundation::HWND(h.0);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let ust = if tam_ekran() {
                None
            } else {
                Some(HWND_TOPMOST)
            };
            let _ = SetWindowPos(
                hwnd,
                ust,
                0,
                0,
                0,
                0,
                SWP_NOMOVE
                    | SWP_NOSIZE
                    | SWP_NOACTIVATE
                    | SWP_SHOWWINDOW
                    | if ust.is_none() {
                        SWP_NOZORDER
                    } else {
                        SET_WINDOW_POS_FLAGS(0)
                    },
            );
            #[link(name = "dwmapi")]
            unsafe extern "system" {
                fn DwmSetWindowAttribute(h: isize, a: u32, v: *const i32, n: u32) -> i32;
            }
            DwmSetWindowAttribute(h.0 as isize, 33, &2, 4);
        }
    }
}
pub fn cop(p: &Path) -> bool {
    let b: Vec<_> = p.as_os_str().encode_wide().chain([0, 0]).collect();
    let mut i = Islem {
        h: 0,
        f: 3,
        from: b.as_ptr(),
        to: std::ptr::null(),
        flags: 0x40 | 0x10 | 0x04 | 0x400,
        iptal: 0,
        m: 0,
        title: std::ptr::null(),
    };
    unsafe { SHFileOperationW(&mut i) == 0 && i.iptal == 0 }
}
pub fn ac(p: &Path, sec: bool) -> bool {
    if sec {
        kabuk::hedef_goster(p)
    } else {
        p.to_str().is_some_and(kabuk::hedef_ac)
    }
}
pub fn kopyala(p: &Path) -> bool {
    Command::new(crate::kabuk::powershell())
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Set-Clipboard -LiteralPath $env:WAKE_YOL",
        ])
        .env("WAKE_YOL", p)
        .creation_flags(0x08000000)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .is_ok_and(|mut c| {
            let son = std::time::Instant::now() + std::time::Duration::from_secs(15);
            loop {
                match c.try_wait() {
                    Ok(Some(s)) => return s.success(),
                    Err(_) => return false,
                    _ => (),
                };
                if std::time::Instant::now() > son {
                    let _ = c.kill();
                    let _ = c.wait();
                    return false;
                }
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
        })
}
pub fn mime(p: &Path) -> &'static str {
    match p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        "ico" => "image/vnd.microsoft.icon",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "wav" => "audio/x-wav",
        "ogg" | "opus" => "audio/ogg",
        "flac" => "audio/flac",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}
pub fn yer(al: bool, w: i32, h: i32, scale: Option<f64>) -> (f64, f64) {
    use windows::Win32::{
        Foundation::POINT,
        Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
        UI::WindowsAndMessaging::GetCursorPos,
    };
    unsafe {
        let mut pt = POINT::default();
        if !al {
            let _ = GetCursorPos(&mut pt);
        }
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let _ = GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST), &mut mi);
        let r = mi.rcWork;
        #[link(name = "user32")]
        unsafe extern "system" {
            fn GetDpiForSystem() -> u32;
        }
        let s = scale.unwrap_or(GetDpiForSystem() as f64 / 96.0).max(1.0);
        let x = if al {
            r.right as f64
        } else {
            pt.x as f64 + 14.0 * s
        };
        let y = if al {
            r.bottom as f64
        } else {
            pt.y as f64 + 10.0 * s
        };
        (
            (x.min(r.right as f64 - w as f64 * s - 16.0 * s)
                .max(r.left as f64 + 16.0 * s))
                / s,
            (y.min(r.bottom as f64 - h as f64 * s - 16.0 * s)
                .max(r.top as f64 + 16.0 * s))
                / s,
        )
    }
}
pub fn boyut(app: &AppHandle, ad: &str, al: bool, b: (i32, i32)) {
    if let Some(w) = app.get_webview_window(ad) {
        let s = w.scale_factor().unwrap_or(1.0);
        let (x, y) = yer(al, b.0, b.1, Some(s));
        if let Ok(h) = w.hwnd() {
            unsafe {
                use windows::Win32::UI::WindowsAndMessaging::*;
                let _ = SetWindowPos(
                    windows::Win32::Foundation::HWND(h.0),
                    None,
                    (x * s) as i32,
                    (y * s) as i32,
                    (b.0 as f64 * s) as i32,
                    (b.1 as f64 * s) as i32,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
        }
    }
}
