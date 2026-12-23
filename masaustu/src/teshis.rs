//! Bağlantı kontrolü (Ayarlar › Bağlantı): yalnız okur; sayfa açılınca ve bir düzeltme düğmesinden sonra bir kez koşar.
//! Emin olunamayan her şey "bilinmiyor"dur, "tamam" sayılmaz. Düzeltmeler yalnız tıklamayla, hedefleri burada sabit (dışarıdan metin yok).
use serde_json::{Value, json};
use std::{net::TcpStream, time::Duration};
use windows::Win32::{
    NetworkManagement::{IpHelper::*, Ndis::NET_LUID_LH, WindowsFirewall::*},
    Networking::NetworkListManager::*,
    System::{Com::*, Ole::IEnumVARIANT, Registry::*, Threading::*, Variant::VARIANT},
    UI::{Shell::*, WindowsAndMessaging::GetForegroundWindow},
};
use windows::core::{GUID, HSTRING, Interface, PCWSTR, PWSTR, Result as Sonuc};

const PORT: u16 = 8787; // düzeltme kuralı da bu kapıya; GOZ_PORT yalnız denemede
const OZEL: i32 = NET_FW_PROFILE2_PRIVATE.0;
const ORTAK: i32 = NET_FW_PROFILE2_PUBLIC.0;

/// Satır: hal = tamam | sorun | bilinmiyor | bekle (sorun sayılmaz: isteğe bağlı ya da ilk kullanımda iner); d = kısa durum anahtarı (ayar.b_*).
fn satir(id: &str, hal: &str, d: &str, duzelt: bool) -> Value {
    json!({"id": id, "hal": hal, "d": d, "duzelt": duzelt})
}

pub fn liste() -> Value {
    let (profil, duvar) = std::thread::spawn(|| unsafe {
        // kendi iş parçacığı: COM dairesi köprü havuzuna karışmasın
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let p = ag_profili();
        let d = p.and_then(|p| duvar_oku(p).ok()).unwrap_or(Duvar::Belirsiz);
        CoUninitialize();
        (p, d)
    })
    .join()
    .unwrap_or((None, Duvar::Belirsiz));
    let ozel = profil == Some(OZEL); // eklenen kural yalnız Özel ağda işe yarar; Ortak ağda önce ağ satırı düzelir
    let inen = |var: bool| if var { ("tamam", "hazir") } else if crate::ffmpeg::indiriliyor() { ("bekle", "iniyor") } else { ("bekle", "inecek") };
    let (ff, yt) = (inen(crate::ffmpeg::yol("ffmpeg").is_some()), inen(crate::ffmpeg::ytdlp_yol().is_some()));
    // usbmuxd (Apple Devices / iTunes) 27015'te dinler: yalnız bağlan-kapat
    let apple = TcpStream::connect_timeout(&([127, 0, 0, 1], 27015).into(), Duration::from_millis(300)).is_ok();
    let kamera = anahtar_var(r"SOFTWARE\Classes\CLSID\{E496FA53-5A62-4F67-A155-F668356D0CD6}\InprocServer32");
    let var_yok = |id: &str, var: bool| if var { satir(id, "tamam", "hazir", false) } else { satir(id, "sorun", "yok", true) };
    json!([
        if crate::sunucu::acik() { satir("uc", "tamam", "dinliyor", false) } else { satir("uc", "sorun", "kapali", false) },
        match profil {
            Some(ORTAK) => satir("ag", "sorun", "ortak", true),
            Some(OZEL) => satir("ag", "tamam", "ozel", false),
            Some(_) => satir("ag", "tamam", "etki", false),
            None => satir("ag", "bilinmiyor", "bilinmiyor", false),
        },
        match duvar {
            Duvar::Acik => satir("duvar", "tamam", "izinli", false),
            Duvar::Engelli { bizim } => satir("duvar", "sorun", "engelli", ozel && bizim),
            Duvar::IzinYok => satir("duvar", "sorun", "izin_yok", ozel),
            Duvar::Belirsiz => satir("duvar", "bilinmiyor", "bilinmiyor", false),
        },
        var_yok("net", crate::sayfalar::net_var()),
        var_yok("apple", apple),
        satir("ffmpeg", ff.0, ff.1, false),
        satir("ytdlp", yt.0, yt.1, false),
        match sanal_ekran() {
            Vdd::Acik => satir("ekran", "tamam", "hazir", false),
            Vdd::Kapali => satir("ekran", "sorun", "kapali", false),
            Vdd::Yok => satir("ekran", "bekle", "kurulu_degil", false),
            Vdd::Belirsiz => satir("ekran", "bilinmiyor", "bilinmiyor", false),
        },
        if kamera { satir("kamera", "tamam", "hazir", false) } else { satir("kamera", "bekle", "kurulu_degil", false) },
    ])
}

// ---------- ağ + güvenlik duvarı ----------

/// Telefonun geldiği bağdaştırıcının profili (varsayılan rota). CurrentProfileTypes bütün bağdaştırıcıları karıştırır: sanal ağ Ortak'sa Wi-Fi de öyle görünürdü.
/// ponytail: varsayılan rota VPN'deyse onun profili okunur; gerekirse yerel_ipler'in her biri ayrı bakılır.
unsafe fn ag_profili() -> Option<i32> {
    unsafe {
        let (mut no, mut luid, mut id) = (0u32, NET_LUID_LH::default(), GUID::default());
        // 192.0.2.1 (belge adresi): paket gitmez, yalnız rota seçilir
        if GetBestInterface(u32::from_ne_bytes([192, 0, 2, 1]), &mut no) != 0
            || ConvertInterfaceIndexToLuid(no, &mut luid).is_err()
            || ConvertInterfaceLuidToGuid(&luid, &mut id).is_err()
        {
            return None;
        }
        let m: INetworkListManager = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).ok()?;
        let l = m.GetNetworkConnections().ok()?;
        loop {
            let (mut c, mut n) = ([None], 0u32);
            l.Next(&mut c, Some(&mut n)).ok()?;
            let c = c[0].take()?; // liste bitti: bağdaştırıcı yok
            if c.GetAdapterId().ok()? == id {
                return match c.GetNetwork().ok()?.GetCategory().ok()? {
                    NLM_NETWORK_CATEGORY_PUBLIC => Some(ORTAK),
                    NLM_NETWORK_CATEGORY_PRIVATE => Some(OZEL),
                    NLM_NETWORK_CATEGORY_DOMAIN_AUTHENTICATED => Some(NET_FW_PROFILE2_DOMAIN.0),
                    _ => None,
                };
            }
        }
    }
}

#[derive(Debug, PartialEq)]
enum Duvar {
    Acik,
    /// bizim: engelleyen kuralların hepsi tam bu exe'ye bağlı (düzeltme onları kaldırır)
    Engelli { bizim: bool },
    IzinYok,
    Belirsiz,
}

/// Etkin, gelen, TCP'yi kapsayan ve etkin profildeki kural.
#[derive(Clone, Default)]
struct Kural {
    izin: bool,
    kapi: String,
    exe: String,
    uzak: String,
    /// yerel adres, uzak kapı, arayüz, kullanıcı ya da IPsec sınırı var: sonucu kesin söylenemez
    sinirli: bool,
}

fn kapi_uyar(s: &str) -> bool {
    s.is_empty()
        || s.split(',').map(str::trim).any(|p| match p.split_once('-') {
            Some((a, b)) => a.parse().is_ok_and(|a: u16| a <= PORT) && b.parse().is_ok_and(|b: u16| PORT <= b),
            None => p == "*" || p.parse() == Ok(PORT),
        })
}

/// Windows kuralı: engel izinden önce gelir; hiç kural yoksa profilin varsayılanı.
fn karar(kurallar: &[Kural], exe: &str, varsayilan_izin: bool) -> Duvar {
    let (mut izin, mut sinirli_izin, mut sinirli_engel, mut engel) = (false, false, false, None);
    for k in kurallar.iter().filter(|k| kapi_uyar(&k.kapi) && (k.exe.is_empty() || k.exe.eq_ignore_ascii_case(exe))) {
        let yerel_ag = k.uzak.is_empty() || k.uzak.split(',').any(|u| u.trim() == "*" || u.trim().eq_ignore_ascii_case("LocalSubnet"));
        if k.sinirli || !yerel_ag {
            // sınırlı izin kesin bir izni bozmaz; sınırlı engel bozabilir
            if k.izin { sinirli_izin = true } else { sinirli_engel = true }
        } else if k.izin {
            izin = true;
        } else {
            engel = Some(engel.unwrap_or(true) && !k.exe.is_empty());
        }
    }
    match engel {
        Some(bizim) => Duvar::Engelli { bizim },
        None if sinirli_engel => Duvar::Belirsiz,
        None if izin || varsayilan_izin => Duvar::Acik,
        None if sinirli_izin => Duvar::Belirsiz,
        None => Duvar::IzinYok,
    }
}

unsafe fn duvar_oku(profil: i32) -> Sonuc<Duvar> {
    unsafe {
        let p: INetFwPolicy2 = CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)?;
        let tur = NET_FW_PROFILE_TYPE2(profil);
        if p.LocalPolicyModifyState()? == NET_FW_MODIFY_STATE_GP_OVERRIDE {
            return Ok(Duvar::Belirsiz); // kuralları kurum yönetiyor, yerel liste eksik
        }
        if !p.get_FirewallEnabled(tur)?.as_bool() {
            // Windows'unki kapalı: başka güvenlik ürünü yönetiyorsa onun kararını bilemeyiz
            let u: INetFwProducts = CoCreateInstance(&NetFwProducts, None, CLSCTX_INPROC_SERVER)?;
            return Ok(if u.Count()? == 0 { Duvar::Acik } else { Duvar::Belirsiz });
        }
        if p.get_BlockAllInboundTraffic(tur)?.as_bool() {
            return Ok(Duvar::Engelli { bizim: false });
        }
        let en: IEnumVARIANT = p.Rules()?._NewEnum()?.cast()?;
        let mut l = Vec::new();
        loop {
            let (mut v, mut n) = ([VARIANT::default()], 0u32);
            en.Next(&mut v, &mut n).ok()?;
            if n == 0 {
                break;
            }
            let k: INetFwRule3 = IDispatch::try_from(&v[0])?.cast()?;
            if !k.Enabled()?.as_bool() || k.Direction()? != NET_FW_RULE_DIR_IN || k.Profiles()? & profil == 0 {
                continue;
            }
            let protokol = k.Protocol()?;
            // Mağaza uygulaması ve hizmet kuralları bize uygulanmaz (çoğunun exe'si boş: yanlış "açık" görünürdü)
            if !matches!(protokol, 6 | 256) || !k.LocalAppPackageId()?.is_empty() || !k.ServiceName()?.is_empty() {
                continue;
            }
            let kullanici = kullanici_uyar(&k.LocalUserAuthorizedList()?.to_string());
            if kullanici == Some(false) {
                continue; // başka hesabın kuralı (ör. korumalı alan kullanıcıları)
            }
            let uzak_kapi = if protokol == 6 { k.RemotePorts()?.to_string() } else { String::new() };
            let (yerel, tip) = (k.LocalAddresses()?.to_string(), k.InterfaceTypes()?.to_string());
            l.push(Kural {
                izin: k.Action()? == NET_FW_ACTION_ALLOW,
                kapi: if protokol == 6 { k.LocalPorts()?.to_string() } else { String::new() },
                exe: ac_ortam(&k.ApplicationName()?.to_string()),
                uzak: k.RemoteAddresses()?.to_string(),
                sinirli: !(yerel.is_empty() || yerel == "*")
                    || !(uzak_kapi.is_empty() || uzak_kapi == "*")
                    || !(tip.is_empty() || tip.eq_ignore_ascii_case("All"))
                    || !k.Interfaces()?.is_empty()
                    || k.SecureFlags()? != 0
                    || kullanici.is_none(),
            });
        }
        let exe = std::env::current_exe().unwrap_or_default().to_string_lossy().trim_start_matches(r"\\?\").to_string();
        Ok(karar(&l, &exe, p.get_DefaultInboundAction(tur)? == NET_FW_ACTION_ALLOW))
    }
}

/// Kuralın kullanıcı listesi (SDDL) bu hesabı kapsıyor mu; boş liste herkes. Yalnız düz "izin ver" satırları çözülür, gerisi None (belirsiz).
fn kullanici_uyar(sddl: &str) -> Option<bool> {
    use windows::Win32::{Foundation::{HLOCAL, LocalFree}, Security::{Authorization::ConvertStringSidToSidW, CheckTokenMembership, PSID}};
    if sddl.is_empty() {
        return Some(true);
    }
    let mut uyar = false;
    for satir in sddl.split_once("D:")?.1.split_terminator(')') {
        let sid = satir.strip_prefix("(A;;CC;;;")?;
        unsafe {
            let (mut p, mut uye) = (PSID::default(), Default::default());
            ConvertStringSidToSidW(&HSTRING::from(sid), &mut p).ok()?;
            let r = CheckTokenMembership(None, p, &mut uye);
            LocalFree(Some(HLOCAL(p.0)));
            r.ok()?;
            uyar |= uye.as_bool();
        }
    }
    Some(uyar)
}

/// %ProgramFiles%\... biçimindeki kural yolları
fn ac_ortam(s: &str) -> String {
    if !s.contains('%') {
        return s.into();
    }
    let mut b = [0u16; 1024];
    let n = unsafe { windows::Win32::System::Environment::ExpandEnvironmentStringsW(&HSTRING::from(s), Some(&mut b)) } as usize;
    if (1..=b.len()).contains(&n) { String::from_utf16_lossy(&b[..n - 1]) } else { s.into() }
}

// ---------- sürücüler ----------

fn anahtar_var(yol: &str) -> bool {
    unsafe {
        let mut h = HKEY::default();
        let ok = RegOpenKeyExW(HKEY_LOCAL_MACHINE, &HSTRING::from(yol), None, KEY_READ, &mut h).is_ok();
        if ok {
            let _ = RegCloseKey(h);
        }
        ok
    }
}

enum Vdd {
    Acik,
    Kapali,
    Yok,
    Belirsiz,
}

/// ROOT\DISPLAY\* içinde Root\MttVDD donanım kimliği + aygıtın durumu. Masaüstünden ayrık olması olağan (Flux kullanırken takar).
fn sanal_ekran() -> Vdd {
    #[link(name = "cfgmgr32")]
    unsafe extern "system" {
        fn CM_Locate_DevNodeW(dn: *mut u32, id: *const u16, bayrak: u32) -> u32;
        fn CM_Get_DevNode_Status(durum: *mut u32, sorun: *mut u32, dn: u32, bayrak: u32) -> u32;
    }
    let kok = r"SYSTEM\CurrentControlSet\Enum\ROOT\DISPLAY";
    unsafe {
        let mut h = HKEY::default();
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, &HSTRING::from(kok), None, KEY_READ, &mut h).is_err() {
            return Vdd::Yok;
        }
        let mut sonuc = Vdd::Yok;
        for i in 0.. {
            let mut ad = [0u16; 256];
            let mut n = ad.len() as u32;
            if RegEnumKeyExW(h, i, Some(PWSTR(ad.as_mut_ptr())), &mut n, None, None, None, None).is_err() {
                break;
            }
            let ad = String::from_utf16_lossy(&ad[..n as usize]);
            let mut b = [0u16; 2048];
            let mut bayt = (b.len() * 2) as u32;
            if RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(format!(r"{kok}\{ad}")), &HSTRING::from("HardwareID"), RRF_RT_REG_MULTI_SZ, None, Some(b.as_mut_ptr().cast()), Some(&mut bayt)).is_err()
                || !String::from_utf16_lossy(&b[..bayt as usize / 2]).to_lowercase().contains("mttvdd")
            {
                continue;
            }
            let (mut dn, mut durum, mut sorun) = (0u32, 0u32, 0u32);
            if CM_Locate_DevNodeW(&mut dn, HSTRING::from(format!(r"ROOT\DISPLAY\{ad}")).as_ptr(), 0) != 0 {
                continue; // kaldırılmış aygıtın kalıntısı
            }
            sonuc = match CM_Get_DevNode_Status(&mut durum, &mut sorun, dn, 0) {
                0 if durum & 0x8 != 0 => Vdd::Acik, // DN_STARTED
                0 if sorun == 22 => Vdd::Kapali,    // CM_PROB_DISABLED
                _ => Vdd::Belirsiz,
            };
            if matches!(sonuc, Vdd::Acik) {
                break;
            }
        }
        let _ = RegCloseKey(h);
        sonuc
    }
}

// ---------- düzeltmeler (yalnız tıklamayla) ----------

/// Yönetici PowerShell'de koşan sabit betik (kural pc/tools/guvenlik_duvari.ps1 ile aynı); tek değişen parça bu sürecin numarası.
/// Yol metin olarak geçmez, süreçten okunur. PSModulePath: kullanıcının modül klasörü yönetici oturumuna karışmasın. Çift tırnak kullanma.
const DUVAR_BETIK: &str = "$ErrorActionPreference='Stop';$env:PSModulePath=$PSHOME+'\\Modules';\
$exe=(Get-Process -Id {PID}).Path;$ad='Moorline Goz (TLS 8787)';\
Get-NetFirewallRule -DisplayName $ad -ErrorAction SilentlyContinue|Remove-NetFirewallRule;\
New-NetFirewallRule -DisplayName $ad -Direction Inbound -Action Allow -Protocol TCP -LocalPort 8787 -RemoteAddress LocalSubnet -Profile Private|Out-Null;\
if($exe){Get-NetFirewallRule -Direction Inbound -Action Block|Where-Object{($_|Get-NetFirewallApplicationFilter).Program -eq $exe}|Remove-NetFirewallRule}";

fn duvar_arg() -> String {
    format!("-NoProfile -NonInteractive -WindowStyle Hidden -Command \"{}\"", DUVAR_BETIK.replace("{PID}", &std::process::id().to_string()))
}

/// helm.teshis_duzelt(id) → {"ok"}; deneme kipinde {"kayit"} da döner ve hiçbir şey açılmaz.
pub fn duzelt(id: &str) -> Value {
    match id {
        "duvar" => calistir("runas", &crate::kabuk::powershell(), &duvar_arg()),
        "ag" => calistir("open", "ms-settings:network-status", ""),
        "net" => calistir("open", "https://dotnet.microsoft.com/download/dotnet/10.0", ""),
        "apple" => calistir("open", "ms-windows-store://pdp/?ProductId=9NP83LWLPZ9K", ""),
        _ => json!({"ok": false}),
    }
}

fn calistir(fiil: &str, hedef: &str, arg: &str) -> Value {
    if cfg!(test) || crate::kabuk::deneme() || std::env::var_os("MOORLINE_PENCERESIZ").is_some() {
        return json!({"ok": true, "kayit": [fiil, hedef, arg]});
    }
    let (f, h, a) = (HSTRING::from(fiil), HSTRING::from(hedef), HSTRING::from(arg));
    unsafe {
        let mut s = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
            hwnd: GetForegroundWindow(), // az önce tıklanan pencere: UAC sorusu arkada kalmasın
            lpVerb: PCWSTR(f.as_ptr()),
            lpFile: PCWSTR(h.as_ptr()),
            lpParameters: if arg.is_empty() { PCWSTR::null() } else { PCWSTR(a.as_ptr()) },
            nShow: if fiil == "runas" { 0 } else { 1 },
            ..Default::default()
        };
        if ShellExecuteExW(&mut s).is_err() {
            return json!({"ok": false}); // UAC'ye "Hayır" da (1223) buraya düşer: satır olduğu gibi kalır
        }
        if !s.hProcess.is_invalid() {
            if fiil == "runas" {
                WaitForSingleObject(s.hProcess, 60_000); // kural yazılmadan yeniden bakılmasın
            }
            let _ = windows::Win32::Foundation::CloseHandle(s.hProcess);
        }
        json!({"ok": true})
    }
}

#[cfg(test)]
mod dene {
    use super::*;

    const EXE: &str = r"C:\Moorline\Moorline.exe";
    fn k(izin: bool, kapi: &str, exe: &str, uzak: &str) -> Kural {
        Kural { izin, kapi: kapi.into(), exe: exe.into(), uzak: uzak.into(), sinirli: false }
    }

    #[test]
    fn duvar_karari() {
        let izin = k(true, "8787", "", "LocalSubnet");
        let engel = k(false, "*", r"c:\moorline\moorline.exe", "*");
        assert_eq!(karar(&[], EXE, false), Duvar::IzinYok);
        assert_eq!(karar(&[], EXE, true), Duvar::Acik);
        assert_eq!(karar(&[izin.clone()], EXE, false), Duvar::Acik);
        assert_eq!(karar(&[k(true, "", EXE, "*")], EXE, false), Duvar::Acik);
        // engel izinden üstün; başkasının exe'si ve başka kapı sayılmaz
        assert_eq!(karar(&[izin.clone(), engel.clone()], EXE, true), Duvar::Engelli { bizim: true });
        assert_eq!(karar(&[engel.clone(), k(false, "8000-9000", "", "*")], EXE, false), Duvar::Engelli { bizim: false });
        assert_eq!(karar(&[izin.clone(), k(false, "*", r"C:\baska.exe", "*"), k(false, "80,443", "", "*")], EXE, false), Duvar::Acik);
        assert_eq!(karar(&[k(true, "8788", "", "*")], EXE, false), Duvar::IzinYok);
        // yalnız bir adrese ya da sınırlı kural: kesin değil, "açık" denmez
        assert_eq!(karar(&[k(true, "8787", "", "10.0.0.5/255.255.255.255")], EXE, false), Duvar::Belirsiz);
        assert_eq!(karar(&[izin.clone(), Kural { sinirli: true, ..engel }], EXE, false), Duvar::Belirsiz);
        assert_eq!(karar(&[izin.clone(), Kural { sinirli: true, ..izin }], EXE, false), Duvar::Acik); // sınırlı ek izin, kesin izni bozmaz
    }

    #[test]
    fn kural_kullanicisi() {
        assert_eq!(kullanici_uyar(""), Some(true));
        assert_eq!(kullanici_uyar("O:LSD:(A;;CC;;;WD)"), Some(true)); // herkes
        assert_eq!(kullanici_uyar("O:LSD:(A;;CC;;;S-1-5-21-1-2-3-1006)"), Some(false));
        assert_eq!(kullanici_uyar("O:LSD:(D;;CC;;;WD)(A;;CC;;;WD)"), None);
        assert_eq!(kullanici_uyar("bozuk"), None);
    }

    /// Bu PC'nin gerçek durumu, salt okuma:  cargo test duvar_oku_gercek -- --ignored --nocapture
    #[test]
    #[ignore]
    fn duvar_oku_gercek() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let p = ag_profili();
            println!("profil {p:?} · {:?}", p.map(|p| duvar_oku(p)));
        }
    }

    #[test]
    fn kapi_araligi() {
        for s in ["", "*", "8787", "80, 8787", "8000-9000"] {
            assert!(kapi_uyar(s), "{s}");
        }
        for s in ["80", "8788-9000", "RPC", "x-y"] {
            assert!(!kapi_uyar(s), "{s}");
        }
    }

    /// Düzeltmeler denemede yalnız kaydedilir; yönetici betiğinde değişen tek parça süreç numarası.
    #[test]
    fn duzeltme_yalniz_kayit() {
        let r = duzelt("duvar");
        assert_eq!(r["kayit"][0], "runas");
        let a = r["kayit"][2].as_str().unwrap();
        assert_eq!(a.matches('"').count(), 2, "betikte çift tırnak olmaz");
        assert!(a.contains("-LocalPort 8787 -RemoteAddress LocalSubnet -Profile Private") && a.contains(&format!("-Id {})", std::process::id())));
        assert_eq!(duzelt("ag")["kayit"][1], "ms-settings:network-status");
        assert_eq!(duzelt("calc.exe"), json!({"ok": false}));
    }
}
