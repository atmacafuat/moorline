// --kur / --kaldir: oturum açılışı görevi + güvenlik duvarı kuralı (yönetici ister).
use crate::os::wide;
use std::os::windows::process::CommandExt;
use std::process::Command;
use windows::core::*;
use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::*;

const GOREV: &str = "Kumanda";
const PENCERESIZ: u32 = 0x0800_0000; // CREATE_NO_WINDOW

fn calistir(exe: &str, satir: &str) -> bool {
    Command::new(exe).raw_arg(satir).creation_flags(PENCERESIZ).status().is_ok_and(|s| s.success())
}

fn yukselt(arg: &str) -> bool {
    if unsafe { IsUserAnAdmin() }.as_bool() {
        return false;
    }
    let exe = wide(&std::env::current_exe().unwrap_or_default().to_string_lossy());
    let a = wide(arg);
    unsafe { ShellExecuteW(None, w!("runas"), PCWSTR(exe.as_ptr()), PCWSTR(a.as_ptr()), None, SW_HIDE) };
    true
}

fn bildir(ok: bool, ne: &str) {
    let m = wide(&format!("{ne}: {}", if ok { "tamam" } else { "hata" }));
    unsafe { MessageBoxW(None, PCWSTR(m.as_ptr()), w!("Kumanda"), if ok { MB_ICONINFORMATION } else { MB_ICONWARNING }) };
}

pub fn kur() {
    if yukselt("--kur") {
        return;
    }
    let exe = std::env::current_exe().unwrap_or_default().to_string_lossy().to_string();
    let kullanici = format!("{}\\{}", std::env::var("USERDOMAIN").unwrap_or_default(), std::env::var("USERNAME").unwrap_or_default());
    let g = calistir("schtasks.exe", &format!(r#"/Create /F /TN {GOREV} /SC ONLOGON /RL LIMITED /IT /RU "{kullanici}" /TR "\"{exe}\"""#));
    calistir("netsh.exe", &format!("advfirewall firewall delete rule name={GOREV}"));
    let f = calistir(
        "netsh.exe",
        &format!(r#"advfirewall firewall add rule name={GOREV} dir=in action=allow protocol=TCP localport=8790 remoteip=LocalSubnet profile=any program="{exe}""#),
    );
    bildir(g && f, "Kurulum");
}

pub fn kaldir() {
    if yukselt("--kaldir") {
        return;
    }
    let g = calistir("schtasks.exe", &format!("/Delete /F /TN {GOREV}"));
    let f = calistir("netsh.exe", &format!("advfirewall firewall delete rule name={GOREV}"));
    bildir(g && f, "Kaldırma");
}
