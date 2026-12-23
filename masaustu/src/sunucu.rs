//! D madde 3: telefon sunucusu + eşleşme — guven.py ve goz.py'deki TlsSunucu/Isleyici güvenlik katmanının karşılığı.
//! Sözleşme docs/PROTOCOL-V2.md, kararlar docs/SECURITY-DECISIONS.md; iOS tarafı (ios/Ortak/Guven.swift, Esles.swift,
//! KumandaAg.swift) değişmez. Veri guven.py ile aynı yerde ve biçimde: <VERI>/guven/{pc.crt,pc.key,cihazlar.json,yerel.jeton,surum}.
//!
//! TLS 0.0.0.0:PORT (deneme kipinde loopback), yerel 127.0.0.1:YEREL_PORT.
//! Kimlik/onay/HMAC burada; Göz ve Wake iş uçları doğrudan Rust modüllerinde.
//! Bilinmeyen uç 404 döner; başka arka uca aktarım yok.

use base64::Engine;
use ring::{
    digest, hmac,
    rand::{SecureRandom, SystemRandom},
    signature::{self, EcdsaKeyPair, KeyPair},
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
use serde_json::{Map, Value, json};
use std::{
    collections::{HashMap, HashSet},
    io::{self, BufRead, BufReader, Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket},
    os::windows::io::AsRawSocket,
    path::PathBuf,
    sync::{
        Arc, LazyLock, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use crate::kabuk::VERI;

const SIR_SN: f64 = 120.0;
pub const YANLIS_EN_COK: u32 = 5;
const PENCERE_SN: f64 = 30.0;
const IZINLER: [&str; 12] = ["ses", "kilitle", "uyku", "guc", "pano", "conch", "ekran", "deck", "deck_duzen", "caldir", "dokunmatik", "ac"];
const EN_COK_BAGLANTI: usize = 64;

fn simdi() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64()
}

fn rastgele(n: usize) -> Vec<u8> {
    let mut b = vec![0; n];
    SystemRandom::new().fill(&mut b).expect("rastgele");
    b
}

pub fn yeni_id() -> String {
    let mut b = rastgele(16); b[6] = b[6] & 15 | 64; b[8] = b[8] & 63 | 128;
    let h = hex(&b); format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hex_coz(s: &str) -> Option<Vec<u8>> {
    (s.len() % 2 == 0).then_some(())?;
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

/// hmac.compare_digest karşılığı: çift HMAC (rastgele anahtar), son karşılaştırma ring'in sabit zamanlı hmac::verify'ı.
/// (ring::constant_time kullanımdan kalktı; uzunluk da sızmaz.)
pub(crate) fn esit(a: &[u8], b: &[u8]) -> bool {
    let k = hmac::Key::new(hmac::HMAC_SHA256, &rastgele(32));
    hmac::verify(&k, b, hmac::sign(&k, a).as_ref()).is_ok()
}

/// "Authorization: Bearer <jeton>" → jeton. Önek bayt olarak denetlenir: başlık latin-1'den çözüldüğü için
/// 7. bayt bir karakterin ortasına düşebilir (str dilimi orada panikler, release'te panic=abort süreci düşürür).
fn bearer(auth: &str) -> &str {
    match auth.as_bytes().get(..7) {
        Some(p) if p.eq_ignore_ascii_case(b"bearer ") => auth[7..].trim(), // ilk 7 bayt ASCII: 7 karakter sınırı
        _ => "",
    }
}

fn b64() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::STANDARD
}

fn b64url() -> base64::engine::GeneralPurpose {
    use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
    GeneralPurpose::new(
        &base64::alphabet::URL_SAFE,
        GeneralPurposeConfig::new().with_encode_padding(false).with_decode_padding_mode(DecodePaddingMode::Indifferent),
    )
}

/// str.isprintable() yaklaşığı: denetim/biçim karakterleri ve boşluk dışı ayırıcılar düşer.
fn yazilir(c: char) -> bool {
    !(c.is_control()
        || (c.is_whitespace() && c != ' ')
        || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'))
}

// ---------- klasör, sertifika ----------

fn klasor() -> PathBuf {
    VERI.join("guven")
}

static KILIT: Mutex<()> = Mutex::new(()); // guven.KILIT: kayıt dosyası ve sertifika üretimi

static ACL_TAMAM: AtomicBool = AtomicBool::new(false);

/// Klasör yalnız bu kullanıcının mı: miras kesilir, tek izin bu kullanıcıya; sonra ACL okunup yabancı girdi aranır.
/// Var olan klasöre de (sürecin ilk kullanımında bir kez) uygulanır.
fn acl(k: &std::path::Path) -> io::Result<()> {
    // DACL tek seferde yeniden yazılır: yalnız bu kullanıcı (SID), korumalı (miras yok), alt öğelere geçer.
    // icacls /grant:r açık yabancı girdileri (ör. CI'da NT AUTHORITY\SYSTEM, yetim SID) silmiyordu.
    dacl_yalniz_ben(k)?;
    dacl_denetle(k)
}

fn dacl_hata(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(format!("DACL: {e}"))
}

/// Bu sürecin kullanıcısı: TOKEN_USER arabelleği (SID onun içini gösterir; hizası için u64).
fn kullanici() -> io::Result<Vec<u64>> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TokenUser, TOKEN_QUERY};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut tok = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut tok).map_err(dacl_hata)?;
        let mut n = 0u32;
        let _ = GetTokenInformation(tok, TokenUser, None, 0, &mut n);
        let mut buf = vec![0u64; (n as usize).div_ceil(8).max(1)];
        let r = GetTokenInformation(tok, TokenUser, Some(buf.as_mut_ptr().cast()), n, &mut n);
        let _ = CloseHandle(tok);
        r.map_err(dacl_hata)?;
        Ok(buf)
    }
}

fn kullanici_sid(buf: &[u64]) -> windows::Win32::Security::PSID {
    unsafe { (*(buf.as_ptr() as *const windows::Win32::Security::TOKEN_USER)).User.Sid }
}

/// Yalnız okur: DACL korumalı, dolu ve her girdisi bu kullanıcının izin girdisi olmalı. SID ile karşılaştırılır; hesap adı metni
/// (icacls çıktısı OEM kod sayfasında) ASCII dışı adlarda hiç eşleşmiyordu.
fn dacl_denetle(k: &std::path::Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
    use windows::Win32::Security::{
        EqualSid, GetAce, GetSecurityDescriptorControl, ACCESS_ALLOWED_ACE, ACL, DACL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
        SE_DACL_PROTECTED,
    };
    let ben = kullanici()?;
    let yol: Vec<u16> = k.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        let (mut acl, mut sd) = (std::ptr::null_mut::<ACL>(), PSECURITY_DESCRIPTOR::default());
        let e = GetNamedSecurityInfoW(PCWSTR(yol.as_ptr()), SE_FILE_OBJECT, DACL_SECURITY_INFORMATION, None, None, Some(&mut acl), None, &mut sd);
        if e.0 != 0 {
            return Err(dacl_hata(format!("GetNamedSecurityInfoW {}", e.0)));
        }
        let denetle = || -> io::Result<()> {
            let (mut kontrol, mut surum) = (0u16, 0u32);
            GetSecurityDescriptorControl(sd, &mut kontrol, &mut surum).map_err(dacl_hata)?;
            if acl.is_null() || (*acl).AceCount == 0 {
                return Err(dacl_hata("izin listesi yok")); // boş işaretçi = herkese açık
            }
            if kontrol & SE_DACL_PROTECTED.0 == 0 {
                return Err(dacl_hata("miras açık"));
            }
            for i in 0..u32::from((*acl).AceCount) {
                let mut ace = std::ptr::null_mut();
                GetAce(acl, i, &mut ace).map_err(dacl_hata)?;
                let ace = ace as *const ACCESS_ALLOWED_ACE;
                // AceType 0 = ACCESS_ALLOWED; başka tür (ret, nesne) bizim yazdığımız liste değil
                if (*ace).Header.AceType != 0 || EqualSid(PSID((&raw const (*ace).SidStart).cast_mut().cast()), kullanici_sid(&ben)).is_err() {
                    return Err(dacl_hata("yabancı girdi"));
                }
            }
            Ok(())
        };
        let r = denetle();
        let _ = LocalFree(Some(HLOCAL(sd.0)));
        r
    }
}

/// Klasörün DACL'ini yalnız bu sürecin kullanıcısına (tam yetki, alt klasör+dosyaya miras) ayarlar; miras korumalı.
fn dacl_yalniz_ben(k: &std::path::Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Authorization::{
        SetEntriesInAclW, SetNamedSecurityInfoW, EXPLICIT_ACCESS_W, SET_ACCESS, SE_FILE_OBJECT, TRUSTEE_IS_SID, TRUSTEE_IS_USER, TRUSTEE_W,
    };
    use windows::Win32::Security::{
        ACL, DACL_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, SUB_CONTAINERS_AND_OBJECTS_INHERIT,
    };
    const FILE_ALL_ACCESS: u32 = 0x001F_01FF;
    let ben = kullanici()?;
    unsafe {
        let ea = EXPLICIT_ACCESS_W {
            grfAccessPermissions: FILE_ALL_ACCESS,
            grfAccessMode: SET_ACCESS,
            grfInheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
            Trustee: TRUSTEE_W { TrusteeForm: TRUSTEE_IS_SID, TrusteeType: TRUSTEE_IS_USER, ptstrName: PWSTR(kullanici_sid(&ben).0 as *mut u16), ..Default::default() },
        };
        let mut acl: *mut ACL = std::ptr::null_mut();
        let e = SetEntriesInAclW(Some(&[ea]), None, &mut acl);
        if e.0 != 0 {
            return Err(dacl_hata(format!("SetEntriesInAclW {}", e.0)));
        }
        let yol: Vec<u16> = k.as_os_str().encode_wide().chain(Some(0)).collect();
        let e = SetNamedSecurityInfoW(
            PCWSTR(yol.as_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
            None,
            None,
            Some(acl),
            None,
        );
        let _ = LocalFree(Some(HLOCAL(acl.cast())));
        if e.0 != 0 {
            return Err(dacl_hata(format!("SetNamedSecurityInfoW {}", e.0)));
        }
    }
    Ok(())
}

/// guven._hazirla: klasör (yalnız bu kullanıcı ACL'si) + bir kezlik sert geçiş (eski eslesme.txt silinir).
/// ACL kurulamazsa hata: çağıran sır (anahtar, jeton, cihaz kaydı) üretmez/yazmaz.
fn hazirla() -> io::Result<()> {
    let k = klasor();
    std::fs::create_dir_all(&k)?;
    if !ACL_TAMAM.load(Ordering::SeqCst) {
        if let Err(e) = acl(&k) {
            crate::kayit(&format!("guven: ACL kurulamadı, sır üretilmiyor: {e}"));
            return Err(e);
        }
        ACL_TAMAM.store(true, Ordering::SeqCst);
    }
    let surum = k.join("surum");
    if !surum.exists() {
        let _ = std::fs::remove_file(VERI.join("eslesme.txt"));
        let _ = std::fs::write(surum, "2");
    }
    Ok(())
}

fn der(etiket: u8, ic: &[u8]) -> Vec<u8> {
    let mut v = vec![etiket];
    let n = ic.len();
    if n < 128 {
        v.push(n as u8);
    } else {
        let b = n.to_be_bytes();
        let b = &b[b.iter().position(|&x| x != 0).unwrap()..];
        v.push(0x80 | b.len() as u8);
        v.extend(b);
    }
    v.extend(ic);
    v
}

fn dizi(p: &[&[u8]]) -> Vec<u8> {
    der(0x30, &p.concat())
}

/// X.509 zamanı: 2050'den önce UTCTime, sonra GeneralizedTime.
fn x509_zaman(t: i64) -> Vec<u8> {
    let (gun, sn) = (t.div_euclid(86400), t.rem_euclid(86400));
    // civil_from_days (H. Hinnant)
    let z = gun + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let saat = format!("{m:02}{d:02}{:02}{:02}{:02}Z", sn / 3600, sn / 60 % 60, sn % 60);
    if y < 2050 { der(0x17, format!("{:02}{saat}", y % 100).as_bytes()) } else { der(0x18, format!("{y:04}{saat}").as_bytes()) }
}

/// guven.sertifika'nın karşılığı: öz imzalı EC P-256, CN "Moorline PC", 20 yıl, BasicConstraints CA:FALSE (kritik).
fn sertifika_uret() -> io::Result<()> {
    let rng = SystemRandom::new();
    let alg = &signature::ECDSA_P256_SHA256_ASN1_SIGNING;
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(alg, &rng).map_err(|_| io::Error::other("anahtar"))?;
    let k = EcdsaKeyPair::from_pkcs8(alg, pkcs8.as_ref(), &rng).map_err(|_| io::Error::other("anahtar"))?;
    let ecdsa_sha256 = der(0x06, &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x04, 0x03, 0x02]);
    let ad = dizi(&[&der(0x31, &dizi(&[&der(0x06, &[0x55, 0x04, 0x03]), &der(0x0C, b"Moorline PC")]))]);
    let mut seri = rastgele(16);
    seri[0] = seri[0] & 0x7F | 0x40; // pozitif, baştaki sıfır yok
    let t = simdi() as i64;
    let tbs = dizi(&[
        &der(0xA0, &der(0x02, &[2])),
        &der(0x02, &seri),
        &dizi(&[&ecdsa_sha256]),
        &ad,
        &dizi(&[&x509_zaman(t - 86400), &x509_zaman(t + 86400 * 365 * 20)]),
        &ad,
        &dizi(&[
            &dizi(&[
                &der(0x06, &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x02, 0x01]),
                &der(0x06, &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x03, 0x01, 0x07]),
            ]),
            &der(0x03, &[&[0u8][..], k.public_key().as_ref()].concat()),
        ]),
        &der(0xA3, &dizi(&[&dizi(&[&der(0x06, &[0x55, 0x1D, 0x13]), &der(0x01, &[0xFF]), &der(0x04, &dizi(&[]))])])),
    ]);
    let imza = k.sign(&rng, &tbs).map_err(|_| io::Error::other("imza"))?;
    let sert = dizi(&[&tbs, &dizi(&[&ecdsa_sha256]), &der(0x03, &[&[0u8][..], imza.as_ref()].concat())]);
    let pem = |tur: &str, b: &[u8]| {
        let s = b64().encode(b);
        let satir: Vec<&str> = s.as_bytes().chunks(64).map(|c| std::str::from_utf8(c).unwrap()).collect();
        format!("-----BEGIN {tur}-----\n{}\n-----END {tur}-----\n", satir.join("\n"))
    };
    std::fs::write(klasor().join("pc.key"), pem("PRIVATE KEY", pkcs8.as_ref()))?;
    std::fs::write(klasor().join("pc.crt"), pem("CERTIFICATE", &sert))?;
    crate::kayit("guven: yeni PC sertifikası");
    Ok(())
}

fn sertifika() -> io::Result<(CertificateDer<'static>, PrivateKeyDer<'static>)> {
    let _k = KILIT.lock().unwrap();
    hazirla()?;
    let (s, a) = (klasor().join("pc.crt"), klasor().join("pc.key"));
    if !(s.exists() && a.exists()) {
        sertifika_uret()?;
    }
    let hata = |e: rustls::pki_types::pem::Error| io::Error::other(e.to_string());
    Ok((CertificateDer::from_pem_file(&s).map_err(hata)?, PrivateKeyDer::from_pem_file(&a).map_err(hata)?))
}

/// Sabit: tüm DER sertifikanın SHA-256'sı, küçük harf hex.
pub fn parmak_izi() -> io::Result<String> {
    Ok(hex(digest::digest(&digest::SHA256, &sertifika()?.0).as_ref()))
}

// ---------- yerel jeton ----------

pub fn yerel_jeton() -> String {
    let _k = KILIT.lock().unwrap();
    if hazirla().is_err() {
        return String::new(); // boş jeton hiçbir yerel isteği geçirmez
    }
    let y = klasor().join("yerel.jeton");
    if !y.exists() {
        let _ = std::fs::write(&y, hex(&rastgele(32)));
    }
    std::fs::read_to_string(y).unwrap_or_default().trim().to_string()
}

// ---------- cihaz kaydı ----------

fn oku() -> Vec<Value> {
    std::fs::read_to_string(klasor().join("cihazlar.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v.get("cihazlar")?.as_array().cloned())
        .unwrap_or_default()
}

/// guven._yaz: hata yukarı çıkar (iptal/izin kaldırma diske yazılamadıysa başarı bildirilmez).
fn yaz(l: Vec<Value>) -> io::Result<()> {
    hazirla()?;
    let t = klasor().join("cihazlar.tmp");
    let mut b = Vec::new();
    let mut s = serde_json::Serializer::with_formatter(&mut b, serde_json::ser::PrettyFormatter::with_indent(b" "));
    serde::Serialize::serialize(&json!({"surum": 2, "cihazlar": l}), &mut s).map_err(io::Error::other)?;
    std::fs::write(&t, b)?;
    std::fs::rename(t, klasor().join("cihazlar.json"))
}

/// İptal edilen cihazlar (bu süreç boyunca): kayıt diske yazılamasa da jetonu hemen geçersiz.
static IPTAL: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

static HABER: OnceLock<Box<dyn Fn(Value) + Send + Sync>> = OnceLock::new();

/// Cihaz listesi değişti / yeni eşleşme: native onay kartı ve Wake menüsüne haber.
pub fn haber_bagla(f: impl Fn(Value) + Send + Sync + 'static) {
    let _ = HABER.set(Box::new(f));
}

fn haber(istek: Option<Value>) {
    if let Some(f) = HABER.get() {
        f(json!({"olay": "cihaz", "istek": istek}));
    }
}

pub fn cihazlar() -> Vec<Value> {
    let _k = KILIT.lock().unwrap();
    oku()
        .iter()
        .map(|c| Value::Object(["id", "ad", "onayli", "izinler", "olusma", "son", "ip"].iter().map(|k| (k.to_string(), c[k].clone())).collect()))
        .collect()
}

/// iOS Eslestirici.kod ile aynı: kayıttaki "jeton" zaten SHA256(jeton) hex'i; ilk 4 bayt BE % 1e6.
fn eslesme_kodu(hash_hex: &str) -> String {
    let n = hash_hex.get(..8).and_then(|h| u32::from_str_radix(h, 16).ok()).unwrap_or(0) % 1_000_000;
    format!("{n:06}")
}

pub fn eslesme_ozet() -> Value {
    let l = cihazlar();
    let kodlar: std::collections::HashMap<String, String> = {
        let _k = KILIT.lock().unwrap();
        oku().iter().map(|c| (c["id"].as_str().unwrap_or("").to_string(), eslesme_kodu(c["jeton"].as_str().unwrap_or("")))).collect()
    };
    let on: Vec<&Value> = l.iter().filter(|c| c["onayli"].as_bool().unwrap_or(false)).collect();
    let mut son: Option<&Value> = None;
    for c in &on {
        if son.is_none_or(|s| c["son"].as_f64().unwrap_or(0.0) > s["son"].as_f64().unwrap_or(0.0)) {
            son = Some(c);
        }
    }
    json!({"var": !on.is_empty(),
           "kimlik": on.iter().map(|c| c["ad"].as_str().unwrap_or("")).collect::<Vec<_>>().join(", "),
           "zaman": son.map(|s| s["son"].clone()), "ip": son.map(|s| s["ip"].clone()),
           "bekleyen": l.iter().filter(|c| !c["onayli"].as_bool().unwrap_or(false))
               .map(|c| json!({"id": c["id"], "ad": c["ad"], "ip": c["ip"], "olusma": c["olusma"], "kod": kodlar.get(c["id"].as_str().unwrap_or(""))})).collect::<Vec<_>>()})
}

struct Eslesme {
    sir: Vec<u8>,
    bitis: f64,
    yanlis: u32,
}

static ESLESME: Mutex<Option<Eslesme>> = Mutex::new(None);

/// urllib.parse.quote (safe="/").
fn quote(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.' | b'-' | b'~' | b'/' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn qr_svg(metin: &str) -> io::Result<String> {
    use qrcodegen::{QrCode, QrCodeEcc, QrSegment, Version};
    let q = QrCode::encode_segments_advanced(&[QrSegment::make_bytes(metin.as_bytes())], QrCodeEcc::Medium, Version::MIN, Version::MAX, None, false)
        .map_err(|_| io::Error::other("QR için metin uzun"))?;
    let n = q.size() + 8;
    let mut yol = String::new();
    for y in 0..q.size() {
        for x in 0..q.size() {
            if q.get_module(x, y) {
                yol += &format!("M{} {}h1v1h-1z", x + 4, y + 4);
            }
        }
    }
    Ok(format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {n} {n}" shape-rendering="crispEdges"><rect width="{n}" height="{n}" fill="#fff"/><path d="{yol}" fill="#000"/></svg>"##
    ))
}

/// PC'de kullanıcı açar: yeni sır (eskisi geçersiz), QR metni + SVG + kalan sn.
pub fn eslestirme_ac(port: u16, ipler: &[String], ad: &str) -> io::Result<Value> {
    let iz = parmak_izi()?;
    let sir = rastgele(16);
    let metin = format!("moorline://pair?v=2&h={}&p={port}&f={iz}&s={}&n={}", ipler.join(","), b64url().encode(&sir), quote(ad));
    let svg = qr_svg(&metin)?;
    *ESLESME.lock().unwrap() = Some(Eslesme { sir, bitis: simdi() + SIR_SN, yanlis: 0 });
    Ok(json!({"metin": metin, "svg": svg, "kalan": SIR_SN as i64}))
}

pub fn eslestirme_kapat() {
    *ESLESME.lock().unwrap() = None;
}

/// Yalnız deneme kipinde (test_guvenlik: süresi geçmiş sır).
pub fn eslestirme_bitir() {
    if let Some(e) = ESLESME.lock().unwrap().as_mut() {
        e.bitis = simdi() - 1.0;
    }
}

pub fn eslestirme_durum() -> Value {
    let mut e = ESLESME.lock().unwrap();
    let kalan = e.as_ref().map_or(0, |e| (e.bitis - simdi()) as i64);
    if kalan <= 0 {
        *e = None;
    }
    json!({"acik": kalan > 0, "kalan": kalan.max(0)})
}

pub fn cihaz_durum() -> Value {
    let mut l = cihazlar();
    for c in &mut l {
        c["pil"] = crate::telefon::pil(c["id"].as_str().unwrap_or(""));
    }
    let mut e = eslesme_ozet();
    // çip en son görülen onaylı cihazın pilini gösterir
    e["pil"] = l.iter().filter(|c| c["onayli"] == true).max_by_key(|c| c["son"].as_i64().unwrap_or(0)).map_or(Value::Null, |c| c["pil"].clone());
    json!({"eslesme": e, "cihazlar": l, "eslestirme": eslestirme_durum()})
}

/// POST /eslestir: doğru sır → onaysız yeni cihaz + jeton + Kumanda anahtarı (yalnız bu yanıtta ağa çıkar).
fn eslestir(sir: &str, ad: &str, ip: &str) -> (u16, Value) {
    let verilen = b64url().decode(sir.trim_end_matches('=')).unwrap_or_default();
    let (jeton, anahtar, c) = {
        let mut e = ESLESME.lock().unwrap();
        let Some(es) = e.as_mut().filter(|es| simdi() <= es.bitis) else {
            *e = None;
            return (401, json!({"hata": "sir"}));
        };
        if !esit(&verilen, &es.sir) {
            es.yanlis += 1;
            if es.yanlis >= YANLIS_EN_COK {
                *e = None; // kısıtlı deneme: pencere kapanır, kullanıcı yeniden açar
            }
            return (401, json!({"hata": "sir"}));
        }
        *e = None; // tek kullanımlık
        let (jeton, anahtar) = (b64url().encode(rastgele(32)), rastgele(32));
        let ad: String = ad.chars().filter(|&c| yazilir(c) && !"|<>".contains(c)).take(40).collect();
        let ad = match ad.trim() {
            "" => "Telefon".to_string(),
            a => a.to_string(),
        };
        let c = json!({"id": hex(&rastgele(4)), "ad": ad, "jeton": hex(digest::digest(&digest::SHA256, jeton.as_bytes()).as_ref()),
                       "anahtar": hex(&anahtar), "onayli": false, "izinler": [], "olusma": simdi() as i64, "son": null, "ip": ip});
        let _k = KILIT.lock().unwrap();
        let mut l = oku();
        l.push(c.clone());
        if let Err(h) = yaz(l) {
            crate::kayit(&format!("guven: cihaz kaydı yazılamadı: {h}"));
            return (503, json!({"hata": "kayit"})); // kaydedilmeyen jeton verilmez
        }
        (jeton, anahtar, c)
    };
    crate::kayit(&format!("guven: eşleşme isteği {} {ip}", c["ad"].as_str().unwrap_or("")));
    haber(Some(json!({"id": c["id"], "ad": c["ad"], "ip": ip})));
    (200, json!({"cihaz": c["id"], "jeton": jeton, "kumanda": b64().encode(anahtar), "ad": self::ad(), "durum": "bekliyor", "ag": crate::uyandir::bilgi()}))
}

/// Bearer jetonun cihazı (onaysız da döner; onay denetimi çağıranda).
fn bul(jeton: &str) -> Option<Value> {
    if jeton.is_empty() {
        return None;
    }
    let oz = hex(digest::digest(&digest::SHA256, jeton.as_bytes()).as_ref());
    let _k = KILIT.lock().unwrap();
    let iptal = IPTAL.lock().unwrap();
    oku()
        .into_iter()
        .find(|c| esit(c["jeton"].as_str().unwrap_or("").as_bytes(), oz.as_bytes()))
        .filter(|c| !iptal.contains(c["id"].as_str().unwrap_or("")))
}

fn gorundu(cid: &str, ip: &str) {
    let _k = KILIT.lock().unwrap();
    let mut l = oku();
    let t = simdi();
    if let Some(c) = l.iter_mut().find(|c| c["id"] == cid) {
        let son = c["son"].as_f64();
        if son.is_none_or(|s| t - s > 30.0) || c["ip"].as_str() != Some(ip) {
            c["son"] = json!(t as i64);
            c["ip"] = json!(ip);
            let _ = yaz(l); // yalnız "son görülme"
        }
    }
}

/// f false dönerse cihaz silinir. Ok(false): cihaz yok; Err: kayıt diske yazılamadı.
fn degistir(cid: &str, f: impl FnOnce(&mut Value) -> bool) -> io::Result<bool> {
    let r = {
        let _k = KILIT.lock().unwrap();
        let mut l = oku();
        let Some(i) = l.iter().position(|c| c["id"] == cid) else { return Ok(false) };
        if !f(&mut l[i]) {
            l.remove(i);
        }
        yaz(l)
    };
    haber(None);
    r.map(|_| true)
}

pub fn onayla(cid: &str) -> io::Result<bool> {
    degistir(cid, |c| {
        c["onayli"] = json!(true);
        true
    })
}

pub fn izin(cid: &str, ad: &str, acik: bool) -> io::Result<bool> {
    let n = ad.chars().count();
    if !IZINLER.contains(&ad) && !(ad.starts_with("uygulama:") && 9 < n && n <= 64) {
        return Ok(false);
    }
    degistir(cid, |c| {
        let mut s: Vec<String> = c["izinler"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
        s.retain(|x| x != ad);
        if acik {
            s.push(ad.into());
        }
        s.sort();
        c["izinler"] = json!(s);
        true
    })
}

/// Jeton + Kumanda anahtarı birlikte gider, açık bağlantılar kapanır (reddetmek de bu).
/// Bellekte hemen geçersiz; diske yazılamazsa Err (kullanıcıya başarı denmez, bu süreç boyunca yine geçersiz kalır).
pub fn iptal(cid: &str) -> io::Result<bool> {
    IPTAL.lock().unwrap().insert(cid.to_string());
    let r = degistir(cid, |_| false);
    for s in OTURUM.lock().unwrap().remove(cid).unwrap_or_default().into_values() {
        let _ = s.shutdown(Shutdown::Both);
    }
    match &r {
        Ok(ok) => {
            IPTAL.lock().unwrap().remove(cid); // diskte de yok
            if *ok {
                crate::kayit(&format!("guven: cihaz kaldırıldı {cid}"));
            }
        }
        Err(e) => crate::kayit(&format!("guven: cihaz kaldırılamadı (kayıt yazılamadı) {cid}: {e}")),
    }
    r
}

/// Onaylı, iptal edilmemiş cihazda `ad` izni açık mı (uzun ömürlü kanalların yeniden denetimi).
pub(crate) fn izinli(cid: &str, ad: &str) -> bool {
    let _k = KILIT.lock().unwrap();
    !IPTAL.lock().unwrap().contains(cid)
        && oku().iter().any(|c| c["id"] == cid && c["onayli"] == true && c["izinler"].as_array().is_some_and(|a| a.iter().any(|x| x == ad)))
}

static OTURUM: LazyLock<Mutex<HashMap<String, HashMap<u64, TcpStream>>>> = LazyLock::new(Mutex::default);
static NONCE: LazyLock<Mutex<HashMap<String, f64>>> = LazyLock::new(Mutex::default);

fn izin_adi(eylem: &str) -> String {
    match eylem {
        "kilitle" => "kilitle".into(),
        "uyku" => "uyku".into(),
        "conch" => "conch".into(),
        "yeniden" | "kapat" => "guc".into(),
        e => format!("uygulama:{e}"),
    }
}

/// Kumanda isteği: HMAC-SHA256(anahtar, METHOD\nPATH\nX-Zaman\nX-Nonce\nGÖVDE). Hata adı ya da "".
fn imza_dogrula(c: &Value, yontem: &str, yol: &str, zaman: &str, nonce: &str, imza: &str, govde: &[u8]) -> &'static str {
    match zaman.trim().parse::<i64>() {
        Ok(z) if (simdi() - z as f64).abs() <= PENCERE_SN => {}
        _ => return "zaman",
    }
    if nonce.len() != 32 || !nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
        return "nonce";
    }
    let Some(a) = c["anahtar"].as_str().and_then(hex_coz) else { return "imza" };
    let ileti = [format!("{yontem}\n{yol}\n{zaman}\n{nonce}\n").as_bytes(), govde].concat();
    let verilen = hex_coz(imza).unwrap_or_default();
    if hmac::verify(&hmac::Key::new(hmac::HMAC_SHA256, &a), &ileti, &verilen).is_err() {
        return "imza";
    }
    let mut n = NONCE.lock().unwrap();
    let t = simdi();
    n.retain(|_, z| t - *z <= 2.0 * PENCERE_SN);
    if n.insert(nonce.to_lowercase(), t).is_some() {
        return "tekrar";
    }
    ""
}

/// Kumanda çekirdeği 127.0.0.1:8790/yerel/* (KUMANDA_PORT ezer). (durum kodu, JSON); bağlantı yoksa (0, {}).
fn kumanda_istek(yol: &str, govde: Option<&Value>, sn: f64, cihaz_ad: &str) -> (u16, Value) {
    let bos = (0, json!({}));
    let port: u16 = std::env::var("KUMANDA_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8790);
    let apd = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default();
    let Ok(j) = std::fs::read_to_string(apd.join("Kumanda").join("yerel.jeton")) else { return bos };
    let sure = Duration::from_secs_f64(sn);
    let Ok(mut s) = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), sure) else { return bos };
    let _ = (s.set_read_timeout(Some(sure)), s.set_write_timeout(Some(sure)));
    let b = govde.map(|g| g.to_string()).unwrap_or_default();
    let mut bas = format!(
        "{} {yol} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Yerel: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
        if govde.is_some() { "POST" } else { "GET" },
        j.trim(),
        b.len()
    )
    .into_bytes();
    if !cihaz_ad.is_empty() {
        // http.client gibi latin-1; dışındaki karakter düşer (Python orada hata verip bağlantıyı düşürüyordu)
        bas.extend(b"X-Cihaz-Ad: ");
        bas.extend(cihaz_ad.chars().filter(|&c| yazilir(c) && c != '|' && (c as u32) < 256).take(40).map(|c| c as u8));
        bas.extend(b"\r\n");
    }
    bas.extend(b"\r\n");
    bas.extend(b.as_bytes());
    let mut r = Vec::new();
    if s.write_all(&bas).is_err() || s.read_to_end(&mut r).is_err() && r.is_empty() {
        return bos;
    }
    let Some(ayrim) = r.windows(4).position(|w| w == b"\r\n\r\n") else { return bos };
    let bas = String::from_utf8_lossy(&r[..ayrim]);
    let Some(kod) = bas.split(' ').nth(1).and_then(|k| k.parse().ok()) else { return bos };
    let mut govde = &r[ayrim + 4..];
    if let Some(n) = bas.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("content-length")).and_then(|(_, v)| v.trim().parse::<usize>().ok())) {
        govde = &govde[..n.min(govde.len())];
    }
    let g = if govde.is_empty() { json!({}) } else { serde_json::from_slice(govde).unwrap_or(json!({})) };
    (kod, g)
}

// ---------- HTTP ----------

pub(crate) struct Istek {
    pub(crate) yontem: String,
    pub(crate) hedef: String,
    pub(crate) basliklar: Vec<(String, String)>,
}

impl Istek {
    pub(crate) fn b(&self, ad: &str) -> Option<&str> {
        self.basliklar.iter().find(|(k, _)| k.eq_ignore_ascii_case(ad)).map(|(_, v)| v.as_str())
    }
    pub(crate) fn yol(&self) -> &str {
        self.hedef.split('?').next().unwrap_or("")
    }
    /// Content-Length: yoksa 0, bozuksa None.
    pub(crate) fn uzun(&self) -> Option<u64> {
        self.b("Content-Length").map_or(Some(0), |v| v.trim().parse().ok())
    }
}

/// İstek satırı + başlıklar (BaseHTTPRequestHandler sınırları: satır 64 KB, en çok 100 başlık). Bozuksa None.
fn satir(mut r: &mut dyn BufRead) -> Option<String> {
    let mut b = Vec::new();
    (&mut r).take(65537).read_until(b'\n', &mut b).ok()?;
    (b.ends_with(b"\n") && b.len() <= 65536).then_some(())?;
    // http.server başlıkları latin-1 çözer; aynı baytlar aynı karaktere
    Some(b.iter().map(|&c| c as char).collect::<String>().trim_end_matches(['\r', '\n']).to_string())
}

fn bas_oku(r: &mut impl BufRead) -> Option<Istek> {
    let ilk = satir(r)?;
    let mut p = ilk.split(' ');
    let (yontem, hedef, surum) = (p.next()?.to_string(), p.next()?.to_string(), p.next()?);
    if !surum.starts_with("HTTP/") || p.next().is_some() {
        return None;
    }
    let mut basliklar = Vec::new();
    loop {
        let s = satir(r)?;
        if s.is_empty() {
            break;
        }
        let (k, v) = s.split_once(':')?;
        basliklar.push((k.trim().to_string(), v.trim().to_string()));
        if basliklar.len() > 100 {
            return None;
        }
    }
    Some(Istek { yontem, hedef, basliklar })
}

/// Wake önizlemesi: yalnız loopback; telefon uçları burada hiçbir zaman açılmaz.
pub(crate) struct WakeDinleyici {dur:Arc<AtomicBool>,port:u16}
impl WakeDinleyici {
    pub(crate) fn kapat(&self){self.dur.store(true,Ordering::SeqCst);let _=TcpStream::connect_timeout(&SocketAddr::from(([127,0,0,1],self.port)),Duration::from_millis(500));}
}
pub(crate) fn wake_dinle(port:u16)->io::Result<WakeDinleyici> {
    let l=bagla(SocketAddr::from(([127,0,0,1],port)))?;
    let dur=Arc::new(AtomicBool::new(false));let dur2=dur.clone();
    std::thread::spawn(move||{
        let say=Arc::new(AtomicUsize::new(0));
        for s in l.incoming(){
            if dur2.load(Ordering::SeqCst){break}
            let Ok(mut s)=s else{continue};
            if say.fetch_add(1,Ordering::SeqCst)>=EN_COK_BAGLANTI{say.fetch_sub(1,Ordering::SeqCst);continue}
            let say=say.clone();
            std::thread::spawn(move||{
                let _=(s.set_read_timeout(Some(Duration::from_secs(60))),s.set_write_timeout(Some(Duration::from_secs(60))));
                let mut r=BufReader::new(&mut s);
                if let Some(i)=bas_oku(&mut r){crate::wake::oniz_istek(&mut r,&i)}
                say.fetch_sub(1,Ordering::SeqCst);
            });
        }
    });Ok(WakeDinleyici{dur,port})
}

fn neden(kod: u16) -> &'static str {
    match kod {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        413 => "Request Entity Too Large",
        429 => "Too Many Requests",
        503 => "Service Unavailable",
        _ => "",
    }
}

pub(crate) fn yanit(w: &mut impl Write, kod: u16, g: &Value) {
    let b = g.to_string();
    let _ = write!(
        w,
        "HTTP/1.0 {kod} {}\r\nServer: Moorline\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n\r\n{b}",
        neden(kod),
        b.len()
    )
    .and_then(|_| w.flush());
}

/// Reddedilen isteğin küçük gövdesini oku (okunmamış veriyle kapanan bağlantı RST olur, yanıt istemciye ulaşmaz).
fn at(r: &mut impl Read, i: &Istek) {
    if let Some(n @ 1..=65536) = i.uzun() {
        let _ = io::copy(&mut r.by_ref().take(n), &mut io::sink());
    }
}

/// Onaylı telefon isteğinin Python'a akabilecek en büyük gövdesi (uç bazlı; goz.py/wake.py'deki sınırların üstü değil).
fn govde_siniri(yontem: &str, yol: &str) -> u64 {
    match (yontem, yol) {
        ("POST", "/oge") => 500 << 20, // goz.SINIR
        ("POST", "/wake/al") => u64::MAX, // Wake dosya aktarımı: boyut sınırı yok (disk), aynı anda 4 slot Python'da
        _ => 1 << 16,                  // JSON uçları en çok 20000 bayt okur
    }
}

fn json_oku(r: &mut impl Read, i: &Istek, sinir: u64) -> Map<String, Value> {
    match i.uzun() {
        Some(n @ 1..) if n <= sinir => {
            let mut b = Vec::new();
            let _ = r.by_ref().take(n).read_to_end(&mut b);
            serde_json::from_slice::<Value>(&b).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default()
        }
        _ => Map::new(),
    }
}

fn metin(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        v => v.to_string(),
    }
}

// ---------- dinleyiciler ----------

#[derive(Clone)]
pub struct Ayar {
    pub port: u16,
    pub yerel_port: u16,
    pub deneme: bool,
}

struct Acik {
    dur: Arc<AtomicBool>,
    adresler: [SocketAddr; 2],
}

static ACIK: Mutex<Option<Acik>> = Mutex::new(None);
static AYAR: Mutex<Option<Ayar>> = Mutex::new(None);
static AD: Mutex<String> = Mutex::new(String::new());
static KOPRU: OnceLock<Box<dyn Fn(&str, Value) -> Result<Value, String> + Send + Sync>> = OnceLock::new();

/// PC'nin ağ adı (goz.AD = platform.node()); native başlangıç Windows DNS adını bildirir.
pub fn ad_bildir(ad: &str) {
    *AD.lock().unwrap() = ad.into();
}

pub fn ad() -> String {
    AD.lock().unwrap().clone()
}

/// Deneme kipinde yerel uçtan köprü çağrısı (POST /deneme/kopru): testler arayüz yerine bununla sürer.
pub fn kopru_bagla(f: impl Fn(&str, Value) -> Result<Value, String> + Send + Sync + 'static) {
    let _ = KOPRU.set(Box::new(f));
}

pub fn acik() -> bool {
    ACIK.lock().unwrap().is_some()
}

pub fn ayar() -> Option<Ayar> {
    AYAR.lock().unwrap().clone()
}

/// SO_EXCLUSIVEADDRUSE ile bağla (Windows'ta başka süreç SO_REUSEADDR ile aynı porta binemesin; TekSunucu ile aynı).
fn bagla(a: SocketAddr) -> io::Result<TcpListener> {
    use socket2::{Domain, Socket, Type};
    #[link(name = "ws2_32")]
    unsafe extern "system" {
        fn setsockopt(s: usize, seviye: i32, ad: i32, d: *const i32, n: i32) -> i32;
    }
    let s = Socket::new(Domain::IPV4, Type::STREAM, None)?;
    unsafe { setsockopt(s.as_raw_socket() as usize, 0xffff, !4, &1, 4) }; // SOL_SOCKET, SO_EXCLUSIVEADDRUSE
    s.bind(&a.into())?;
    s.listen(128)?;
    Ok(s.into())
}

pub fn ac(a: Ayar) -> Result<(), String> {
    let mut acik = ACIK.lock().unwrap();
    *AYAR.lock().unwrap() = Some(a.clone());
    if acik.is_some() {
        return Ok(());
    }
    let (sert, anahtar) = sertifika().map_err(|e| format!("sertifika: {e}"))?;
    let cfg = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])
        .map_err(|e| e.to_string())?
        .with_no_client_auth()
        .with_single_cert(vec![sert], anahtar)
        .map_err(|e| format!("sertifika: {e}"))?;
    let cfg = Arc::new(cfg);
    let ip = if a.deneme { [127, 0, 0, 1] } else { [0, 0, 0, 0] };
    let (tls, yerel) = match (bagla(SocketAddr::from((ip, a.port))), bagla(SocketAddr::from(([127, 0, 0, 1], a.yerel_port)))) {
        (Ok(t), Ok(y)) => (t, y),
        (Err(e), _) | (_, Err(e)) => return Err(format!("{}/{} kullanımda: {e}", a.port, a.yerel_port)),
    };
    let dur = Arc::new(AtomicBool::new(false));
    let adresler = [tls.local_addr().map_err(|e| e.to_string())?, yerel.local_addr().map_err(|e| e.to_string())?];
    for (l, tls_mi) in [(tls, true), (yerel, false)] {
        let (dur, cfg) = (dur.clone(), cfg.clone());
        std::thread::spawn(move || dinle(l, dur, tls_mi.then_some(cfg)));
    }
    *acik = Some(Acik { dur, adresler });
    crate::kayit(&format!("dinliyor: {} (Moorline.exe)", a.port));
    Ok(())
}

pub fn kapat() {
    if let Some(a) = ACIK.lock().unwrap().take() {
        a.dur.store(true, Ordering::SeqCst);
        for ad in a.adresler {
            let _ = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], ad.port())), Duration::from_millis(300));
        }
        crate::kayit("kapandı (Moorline.exe)");
    }
}

fn dinle(l: TcpListener, dur: Arc<AtomicBool>, tls: Option<Arc<rustls::ServerConfig>>) {
    let yer = Arc::new(AtomicUsize::new(0)); // aynı anda en çok 64 bağlantı (doğrulanmamışlar dahil)
    for s in l.incoming() {
        if dur.load(Ordering::SeqCst) {
            break;
        }
        let Ok(s) = s else { continue };
        if yer.fetch_add(1, Ordering::SeqCst) >= EN_COK_BAGLANTI {
            yer.fetch_sub(1, Ordering::SeqCst);
            continue; // düşer
        }
        let (yer, tls) = (yer.clone(), tls.clone());
        std::thread::spawn(move || {
            match tls {
                Some(cfg) => tls_baglanti(s, cfg),
                None => {
                    let _ = (s.set_read_timeout(Some(Duration::from_secs(60))), s.set_write_timeout(Some(Duration::from_secs(60))));
                    let k = s.try_clone().ok();
                    isle(&mut &s, None, k);
                    yavas_kapat(&s);
                }
            }
            yer.fetch_sub(1, Ordering::SeqCst);
        });
    }
}

/// El sıkışma için soket: her okuma/yazma yalnız mutlak son süreye kalan kadar bekler (damla damla veri süreyi uzatamaz).
struct Sureli<'a> {
    s: &'a TcpStream,
    son: Instant,
}

impl Sureli<'_> {
    fn kalan(&self) -> io::Result<()> {
        let k = self.son.saturating_duration_since(Instant::now());
        if k.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        self.s.set_read_timeout(Some(k))?;
        self.s.set_write_timeout(Some(k))
    }
}

impl Read for Sureli<'_> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.kalan()?;
        self.s.read(b)
    }
}

impl Write for Sureli<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.kalan()?;
        self.s.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn tls_baglanti(tcp: TcpStream, cfg: Arc<rustls::ServerConfig>) {
    // el sıkışma kabul döngüsünde değil burada, toplam 10 sn: düz HTTP, takılan, yavaş ya da bozuk el sıkışma yanıtsız kapanır
    let Ok(mut c) = rustls::ServerConnection::new(cfg) else { return };
    let mut t = Sureli { s: &tcp, son: Instant::now() + Duration::from_secs(10) };
    while c.is_handshaking() {
        match c.complete_io(&mut t) {
            Ok((0, 0)) | Err(_) => return,
            Ok(_) => {}
        }
    }
    let _ = tcp.set_nodelay(true); // dokunmatik kanalı: küçük çerçeveler Nagle beklemesine takılmasın
    let _ = (tcp.set_read_timeout(Some(Duration::from_secs(60))), tcp.set_write_timeout(Some(Duration::from_secs(60))));
    let ip = tcp.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    let k = tcp.try_clone().ok();
    let mut s = rustls::StreamOwned::new(c, tcp);
    isle(&mut s, Some(ip), k);
    s.conn.send_close_notify();
    let _ = s.flush();
    yavas_kapat(&s.sock);
}

/// Erken yanıtta (503 meşgul, 4xx) gövde okunmamış kalır; soket öyle kapanırsa Windows RST yollar ve
/// istemci zaten gelmiş yanıtı da kaybeder (10054). Yazma yönü kapatılır, gelen kısa süre okunup atılır
/// (en çok 1 sn / 1 MiB; büyük gövdeyi sonuna kadar beklemez).
fn yavas_kapat(tcp: &TcpStream) {
    let _ = tcp.shutdown(Shutdown::Write);
    let _ = tcp.set_read_timeout(Some(Duration::from_millis(250)));
    let son = Instant::now() + Duration::from_secs(1);
    let (mut b, mut top) = ([0u8; 16384], 0);
    while top < 1 << 20 && Instant::now() < son {
        match (&*tcp).read(&mut b) {
            Ok(0) | Err(_) => break,
            Ok(n) => top += n,
        }
    }
}

/// Bağlantı başına bir istek (HTTP/1.0 gibi); yanıttan sonra kapanır. tls: telefonun IP'si (yerel uçta None).
fn isle<S: Read + Write>(s: &mut S, tls: Option<String>, ham: Option<TcpStream>) {
    let mut r = BufReader::new(s);
    let Some(i) = bas_oku(&mut r) else {
        return yanit(r.get_mut(), 400, &json!({"ok": false}));
    };
    let Some(a) = ayar() else { return };
    let yol = i.yol().to_string();
    let Some(ip) = tls else {
        let host = i.b("Host").unwrap_or("");
        let jeton = i.b("X-Yerel-Jeton").unwrap_or("");
        let gecer = [format!("127.0.0.1:{}", a.yerel_port), format!("localhost:{}", a.yerel_port)].iter().any(|h| h == host)
            && !jeton.is_empty()
            && esit(jeton.as_bytes(), yerel_jeton().as_bytes());
        if gecer && a.deneme && yol=="/deneme/js" && i.yontem=="POST" {
            let mut b=Vec::new();
            if let Some(n @ 1..=20000)=i.uzun() {let _=r.by_ref().take(n).read_to_end(&mut b);}
            let kod=String::from_utf8(b).unwrap_or_default();
            return yanit(r.get_mut(),200,&json!({"sonuc":if kod.is_empty(){Value::Null}else{crate::deneme_js(&kod)}}));
        }
        if gecer && a.deneme && yol == "/deneme/kopru" && i.yontem == "POST" {
            let g = json_oku(&mut r, &i, 1 << 20);
            let y = match KOPRU.get().map(|f| f(g.get("yol").and_then(Value::as_str).unwrap_or(""), g.get("args").cloned().unwrap_or(json!([])))) {
                Some(Ok(v)) => json!({"r": v}),
                Some(Err(h)) => json!({"h": h}),
                None => json!({"h": "köprü yok"}),
            };
            return yanit(r.get_mut(), 200, &y);
        }
        if !gecer && i.uzun().is_none_or(|n| n > 1 << 16) {
            return yanit(r.get_mut(), 401, &json!({"hata": "jeton"})); // jetonsuzun büyük gövdesi Python'a akmaz
        }
        let kim=if gecer { "yerel" } else { "yerel-anon" };
        if crate::wake::http(&mut r,&i,kim)||crate::goz::http(&mut r,&i,kim){return}
        return aktar(&mut r, &i, kim, "127.0.0.1", &a);
    };
    if yol == "/eslestir" && i.yontem == "POST" {
        let g = json_oku(&mut r, &i, 2000);
        let (k, y) = eslestir(&metin(g.get("sir").unwrap_or(&Value::Null)), &metin(g.get("ad").unwrap_or(&Value::Null)), &ip);
        if k == 200 {
            crate::kayit(&format!("eşleşme isteği: {ip} (PC'de onay bekliyor)"));
        }
        return yanit(r.get_mut(), k, &y);
    }
    // /eslestir dışında her telefon isteği onaylı jeton ister: red burada, gövde Python'a hiç akmaz
    let Some(c) = bul(bearer(i.b("Authorization").unwrap_or(""))) else {
        crate::kayit(&format!("jetonsuz istek reddedildi: {ip} {yol}"));
        at(&mut r, &i);
        return yanit(r.get_mut(), 401, &json!({"hata": "jeton"}));
    };
    if !c["onayli"].as_bool().unwrap_or(false) {
        at(&mut r, &i);
        return yanit(r.get_mut(), 403, &json!({"hata": "onay"}));
    }
    // açık bağlantı kaydı: iptalde kapatılır
    static SAYAC: AtomicU64 = AtomicU64::new(0);
    let cid = c["id"].as_str().unwrap_or("").to_string();
    let oturum = ham.map(|h| {
        let no = SAYAC.fetch_add(1, Ordering::Relaxed);
        OTURUM.lock().unwrap().entry(cid.clone()).or_default().insert(no, h);
        no
    });
    gorundu(&cid, &ip);
    if yol.starts_with("/kumanda/") {
        kumanda(&mut r, &i, &c, &yol);
    } else if yol.starts_with("/telefon/") {
        crate::telefon::http(&mut r, &i, &yol, &c);
    } else if (i.yontem.as_str(), yol.as_str()) == ("GET", "/durum") {
        // uygulama_surum: telefon kendi sürümüyle karşılaştırır (alan yoksa PC uygulaması eski)
        yanit(r.get_mut(), 200, &json!({"ad": ad(), "uygulama_surum": env!("CARGO_PKG_VERSION")}));
    } else if i.uzun().is_some_and(|n| n > govde_siniri(&i.yontem, &yol)) {
        yanit(r.get_mut(), 413, &json!({"hata": "buyuk"}));
    } else {
        if !crate::wake::http(&mut r,&i,&format!("cihaz:{cid}")) && !crate::goz::http(&mut r,&i,&format!("cihaz:{cid}")) {
            aktar(&mut r, &i, &format!("cihaz:{cid}"), &ip, &a);
        }
    }
    if let Some(no) = oturum {
        let mut o = OTURUM.lock().unwrap();
        if let Some(m) = o.get_mut(&cid) {
            m.remove(&no);
            if m.is_empty() {
                o.remove(&cid);
            }
        }
    }
}

/// Kumanda vekili: cihazın Kumanda anahtarıyla imza + izin (varsayılan hiçbiri), sonra yerel çekirdek.
fn kumanda<S: Read + Write>(r: &mut BufReader<S>, i: &Istek, c: &Value, yol: &str) {
    let uzun = i.uzun().filter(|n| *n <= 8192);
    let Some(uzun) = uzun else {
        return yanit(r.get_mut(), 413, &json!({"hata": "buyuk"}));
    };
    let mut govde = Vec::new();
    let _ = r.by_ref().take(uzun).read_to_end(&mut govde);
    let h = |k| i.b(k).unwrap_or("");
    let e = imza_dogrula(c, &i.yontem, yol, h("X-Zaman"), h("X-Nonce"), h("X-Imza"), &govde);
    if !e.is_empty() {
        return yanit(r.get_mut(), 401, &json!({"hata": e}));
    }
    if (i.yontem.as_str(), yol) == ("GET", "/kumanda/ag") {
        return yanit(r.get_mut(), 200, &crate::uyandir::bilgi()); // WoL bilgisi (MAC, yayın): salt okuma, imzalı + onaylı her cihaza açık
    }
    if (i.yontem.as_str(), yol) == ("GET", "/kumanda/sistem") {
        return yanit(r.get_mut(), 200, &crate::sistem::oku()); // salt okuma: imzalı + onaylı her cihaza açık, izin gerekmez
    }
    let j = serde_json::from_slice::<Value>(if govde.is_empty() { b"{}" } else { &govde })
        .ok()
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let iz: HashSet<String> = c["izinler"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
    let kapali = json!({"hata": "kapali"});
    if (i.yontem.as_str(), yol) == ("GET", "/kumanda/durum") {
        let (s, e) = kumanda_istek("/yerel/eylemler", None, 1.0, "");
        if s != 200 {
            return yanit(r.get_mut(), 503, &kapali);
        }
        let l: Vec<Value> = e["eylemler"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|x| iz.contains(&izin_adi(&metin(&x["id"]))))
            .map(|x| Value::Object(x.as_object().cloned().unwrap_or_default().into_iter().filter(|(k, _)| !matches!(k.as_str(), "exe" | "arg" | "surec")).collect()))
            .collect();
        let ses = if iz.contains("ses") {
            Some(kumanda_istek("/yerel/ses", None, 1.0, "").1).filter(|s| s.as_object().is_some_and(|o| !o.is_empty()))
        } else {
            None
        };
        let mut l = l;
        if iz.contains("conch") {
            let yer = l.iter().position(|x| x["tur"] == "guc").unwrap_or(l.len());
            l.insert(yer, json!({"id": "conch", "ad": "Conch", "simge": "hifispeaker", "tur": "uygulama"}));
        }
        let mut izl: Vec<&String> = iz.iter().collect();
        izl.sort();
        return yanit(r.get_mut(), 200, &json!({"ad": ad(), "eylemler": l, "ses": ses, "izinler": izl}));
    }
    if (i.yontem.as_str(), yol) == ("POST", "/kumanda/caldir") {
        return crate::yakinlik::http(r.get_mut(), c, &iz);
    }
    if (i.yontem.as_str(), yol) == ("GET", "/kumanda/ekran-karesi") {
        return crate::ekran_karesi::http(r.get_mut(), &i.hedef, c, &iz);
    }
    // Kısayol ızgarası: okuma + basma "deck", tuş yazma "deck_duzen" (tuşla Win+R yazılabilir: ayrı izin, varsayılan kapalı).
    // Uygulamaya bağlı tuş ayrıca `uygulama:<id>` ister; çekirdek bunu vekilin ilettiği izin listesine bakarak denetler.
    match (i.yontem.as_str(), yol) {
        ("GET", "/kumanda/deck") | ("POST", "/kumanda/deck/bas") if !iz.contains("deck") => {
            return yanit(r.get_mut(), 403, &json!({"hata": "izin"}));
        }
        ("POST", "/kumanda/deck/tus") if !iz.contains("deck") || !iz.contains("deck_duzen") => {
            return yanit(r.get_mut(), 403, &json!({"hata": "izin"}));
        }
        ("GET", "/kumanda/deck") => {
            let (s, d) = kumanda_istek("/yerel/deck", None, 1.0, "");
            if s == 0 {
                return yanit(r.get_mut(), 503, &kapali);
            }
            return yanit(r.get_mut(), s, &deck_suz(d, &iz));
        }
        ("POST", "/kumanda/deck/bas") | ("POST", "/kumanda/deck/tus") => {
            let mut g = Value::Object(j.clone());
            let mut izl: Vec<&String> = iz.iter().collect();
            izl.sort();
            g["izinler"] = json!(izl); // telefonun gönderdiği "izinler" ezilir; tus da yalnız izinli uygulamaya bağlanır
            let (s, cevap) = kumanda_istek(&format!("/yerel/deck/{}", yol.rsplit('/').next().unwrap()), Some(&g), 2.0, c["ad"].as_str().unwrap_or(""));
            return if s == 0 { yanit(r.get_mut(), 503, &kapali) } else { yanit(r.get_mut(), s, &deck_suz(cevap, &iz)) };
        }
        _ => {}
    }
    if (i.yontem.as_str(), yol) == ("GET", "/kumanda/dokunmatik") {
        return crate::dokunmatik::http(r, i, c, &iz); // WebSocket, bağlantı kapanana dek
    }
    if i.yontem != "POST" || !matches!(yol, "/kumanda/calistir" | "/kumanda/vazgec" | "/kumanda/ses") {
        return yanit(r.get_mut(), 404, &json!({"hata": "yok"}));
    }
    let (eid, islem) = (metin(j.get("id").unwrap_or(&Value::Null)), metin(j.get("islem").unwrap_or(&Value::Null)));
    let gerek = match yol {
        "/kumanda/calistir" => izin_adi(&eid),
        "/kumanda/vazgec" => "guc".into(),
        _ => "ses".into(),
    };
    if (yol == "/kumanda/calistir" && eid.is_empty()) || !iz.contains(&gerek) {
        return yanit(r.get_mut(), 403, &json!({"hata": "izin"}));
    }
    if yol == "/kumanda/ses" && !matches!(islem.as_str(), "+" | "-" | "sessiz") {
        return yanit(r.get_mut(), 400, &json!({"hata": "islem"}));
    }
    let g = match yol {
        "/kumanda/calistir" => json!({"id": eid, "kuru": false}),
        "/kumanda/vazgec" => json!({}),
        _ => json!({"islem": islem}),
    };
    let (s, cevap) = kumanda_istek(&format!("/yerel/{}", yol.rsplit('/').next().unwrap()), Some(&g), 2.0, c["ad"].as_str().unwrap_or(""));
    if s == 0 { yanit(r.get_mut(), 503, &kapali) } else { yanit(r.get_mut(), s, &cevap) }
}

/// Telefona giden deck: katalogda yalnız izinli uygulamalar, exe/arg/surec yok (durum ucunun kuralı).
/// Sayfalarda izinsiz uygulamaya bağlı tuş boş görünür, yerel dosya yolu (URL olmayan `ac.hedef`) gizlenir.
/// Deck olmayan yanıt (hata, basma sonucu) olduğu gibi geçer.
fn deck_suz(mut d: Value, iz: &HashSet<String>) -> Value {
    if let Some(l) = d.get_mut("uygulamalar").and_then(Value::as_array_mut) {
        l.retain(|u| iz.contains(&format!("uygulama:{}", metin(&u["id"]))));
        for u in l.iter_mut().filter_map(Value::as_object_mut) {
            u.retain(|k, _| !matches!(k.as_str(), "exe" | "arg" | "surec"));
        }
    }
    fn izinli(e: &Value, iz: &HashSet<String>) -> bool {
        match e["tur"].as_str() {
            Some("uygulama") => iz.contains(&format!("uygulama:{}", metin(&e["id"]))),
            Some("coklu") => e["adimlar"].as_array().into_iter().flatten().all(|a| izinli(a, iz)),
            _ => true,
        }
    }
    fn yol_gizle(e: &mut Value) {
        match e["tur"].as_str() {
            Some("ac") if !e["hedef"].as_str().is_some_and(crate::kabuk::dis_url_gecerli) => e["hedef"] = json!(""),
            Some("coklu") => e["adimlar"].as_array_mut().into_iter().flatten().for_each(yol_gizle),
            _ => {}
        }
    }
    let tuslar = d.get_mut("sayfalar").and_then(Value::as_array_mut).into_iter().flatten().filter_map(|s| s.get_mut("tuslar")?.as_array_mut());
    for t in tuslar.flatten() {
        if t.is_null() {
            continue;
        }
        if !izinli(&t["kisa"], iz) || !izinli(&t["uzun"], iz) {
            *t = Value::Null;
            continue;
        }
        for k in ["kisa", "uzun"] {
            if let Some(e) = t.get_mut(k) {
                yol_gizle(e);
            }
        }
    }
    d
}

/// Tüm iş uçları native; bilinmeyen uç başka sürece aktarılmaz.
fn aktar<S: Read + Write>(r: &mut BufReader<S>, _i: &Istek, _kim: &str, _ip: &str, _a: &Ayar) {
    yanit(r.get_mut(), 404, &json!({"hata":"yok"}));
}

// ---------- IP'ler (goz.yerel_ipler) ----------

pub fn yerel_ipler() -> Vec<String> {
    let mut ipler: HashSet<String> = (ad().as_str(), 0)
        .to_socket_addrs()
        .map(|l| l.filter(SocketAddr::is_ipv4).map(|a| a.ip().to_string()).collect())
        .unwrap_or_default();
    // varsayılan rota arayüzünün IP'si; aynı ağa iki arayüzle bağlıysak (iPhone hem erişim noktası hem USB) yalnız o
    let ana = UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("192.0.2.1:9").and_then(|_| s.local_addr())).ok().map(|a| a.ip().to_string());
    if let Some(ana) = ana {
        let ag = format!("{}.", ana.rsplit_once('.').map_or("", |p| p.0));
        ipler.insert(ana.clone());
        ipler.retain(|i| *i == ana || !i.starts_with(&ag));
    }
    let mut l: Vec<String> = ipler.into_iter().filter(|i| !i.starts_with("127.") && !i.starts_with("169.254.") && i != "0.0.0.0").collect();
    l.sort();
    l
}

#[cfg(test)]
mod dene {
    use std::os::windows::process::CommandExt;
    use super::*;

    #[test]
    fn native_ag_adi_python_node_ile_ayni() {
        let Some(py) = std::env::var_os("MOORLINE_TEST_PY") else {
            eprintln!("ATLANDI: ad karşılaştırması için MOORLINE_TEST_PY verilmeli");
            return;
        };
        let out = std::process::Command::new(py)
            .args(["-c", "import platform,sys;sys.stdout.buffer.write((platform.node() or 'pc').encode('utf-8'))"])
            .creation_flags(0x08000000)
            .output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        crate::ag_adini_bildir();
        assert_eq!(ad(), String::from_utf8(out.stdout).unwrap());
    }

    #[test]
    fn x509_zamani() {
        assert_eq!(x509_zaman(0), der(0x17, b"700101000000Z"));
        assert_eq!(x509_zaman(2524608000), der(0x18, b"20500101000000Z")); // 2050-01-01
        assert_eq!(x509_zaman(951782400 + 3661), der(0x17, b"000229010101Z")); // 2000-02-29 01:01:01
    }

    #[test]
    fn deck_telefona_suzulur() {
        let iz: HashSet<String> = ["deck".to_string(), "uygulama:obs".to_string()].into();
        let d = json!({"uygulamalar":[{"id":"obs","ad":"OBS","exe":"C:\\o.exe","arg":"-x","surec":"obs64.exe"},{"id":"gizli","ad":"G","exe":"g"}],"sayfalar":[]});
        assert_eq!(deck_suz(d, &iz), json!({"uygulamalar":[{"id":"obs","ad":"OBS"}],"sayfalar":[]}));
        assert_eq!(deck_suz(json!({"durum":"basladi"}), &iz), json!({"durum":"basladi"}));
        let d = json!({"uygulamalar":[],"sayfalar":[{"tuslar":[
            {"ad":"G","kisa":{"tur":"uygulama","id":"gizli"}},
            {"ad":"C","kisa":{"tur":"medya","islem":"oynat"},"uzun":{"tur":"coklu","adimlar":[{"tur":"uygulama","id":"gizli"}]}},
            {"ad":"D","kisa":{"tur":"ac","hedef":"C:\\Users\\a\\gizli.docx"},"uzun":{"tur":"coklu","adimlar":[{"tur":"ac","hedef":"%USERPROFILE%\\x"}]}},
            {"ad":"U","kisa":{"tur":"ac","hedef":"https://ornek.com/a"}},
            {"ad":"O","kisa":{"tur":"uygulama","id":"obs"}},
            null]}]});
        let t = deck_suz(d, &iz)["sayfalar"][0]["tuslar"].clone();
        assert!(t[0].is_null() && t[1].is_null(), "izinsiz uygulama tuşu boş");
        assert_eq!(t[2]["kisa"]["hedef"], "");
        assert_eq!(t[2]["uzun"]["adimlar"][0]["hedef"], "");
        assert_eq!(t[3]["kisa"]["hedef"], "https://ornek.com/a");
        assert_eq!(t[4]["kisa"]["id"], "obs");
        assert!(t[5].is_null());
    }

    #[test]
    fn kucukler() {
        assert_eq!(quote("Ada'nın PC/1 a"), "Ada%27n%C4%B1n%20PC/1%20a");
        assert_eq!(izin_adi("kapat"), "guc");
        assert_eq!(izin_adi("obs"), "uygulama:obs");
        assert_eq!(b64url().decode("AAECAwQFBgcICQoLDA0ODw").unwrap(), (0..16).collect::<Vec<u8>>());
        assert_eq!(b64url().decode("AAECAwQFBgcICQoLDA0ODw==").unwrap().len(), 16);
        assert!(qr_svg("moorline://pair?v=2").unwrap().starts_with("<svg"));
        assert!(qr_svg(&"x".repeat(5000)).is_err()); // panik değil hata
        assert!(!yazilir('\u{200e}') && !yazilir('\n') && yazilir(' ') && yazilir('ı'));
    }

    /// B1: 7. bayt karakter ortasında (latin-1 0xE9 → 'é' iki bayt) panik yok.
    #[test]
    fn bearer_onek() {
        let latin1 = |b: &[u8]| b.iter().map(|&c| c as char).collect::<String>();
        assert_eq!(bearer(&latin1(b"Bearer\xe9x")), "");
        assert_eq!(bearer(&latin1(b"\xe9\xe9\xe9\xe9")), "");
        assert_eq!(bearer("bEaReR  abc "), "abc");
        assert_eq!(bearer("Bearer"), "");
        assert_eq!(bearer(""), "");
    }

    #[test]
    fn sabit_zamanli() {
        assert!(esit(b"abc", b"abc") && !esit(b"abc", b"abd") && !esit(b"abc", b"ab") && esit(b"", b""));
        let anahtar = [7u8; 32];
        let c = json!({"anahtar": hex(&anahtar)});
        let (z, n) = ((simdi() as i64).to_string(), "0123456789abcdef0123456789abcdef");
        let m = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, &anahtar), format!("POST\n/k\n{z}\n{n}\nG").as_bytes());
        assert_eq!(imza_dogrula(&c, "POST", "/k", &z, n, "00", b"G"), "imza");
        assert_eq!(imza_dogrula(&c, "POST", "/k", &z, n, &hex(m.as_ref()).to_uppercase(), b"G"), "");
        assert_eq!(imza_dogrula(&c, "POST", "/k", &z, n, &hex(m.as_ref()), b"G"), "tekrar");
    }
}

#[cfg(test)]
mod acl_dene {
    use super::{acl, dacl_denetle};

    fn icacls(k: &std::path::Path, args: &[&str]) {
        use std::os::windows::process::CommandExt;
        let o = std::process::Command::new("icacls").arg(k).args(args).creation_flags(0x0800_0000).output().unwrap();
        assert!(o.status.success());
    }

    #[test]
    fn ascii_disi_klasor_ve_yabanci_girdi() {
        let k = std::env::temp_dir().join(format!("moorline-acl-Özgür-ığş-{}", std::process::id()));
        std::fs::create_dir_all(&k).unwrap();
        assert!(dacl_denetle(&k).is_err()); // yeni klasör: miras açık
        acl(&k).unwrap();
        dacl_denetle(&k).unwrap();
        icacls(&k, &["/grant", "*S-1-1-0:(R)"]); // Everyone, korumalı listede tek yabancı
        assert!(dacl_denetle(&k).unwrap_err().to_string().contains("yabancı"));
        acl(&k).unwrap(); // yeniden yazınca yabancı girdi gider
        icacls(&k, &["/deny", "*S-1-1-0:(WO)"]);
        assert!(dacl_denetle(&k).is_err());
        acl(&k).unwrap();
        icacls(&k, &["/inheritance:e"]);
        assert!(dacl_denetle(&k).unwrap_err().to_string().contains("miras"));
        std::fs::remove_dir_all(&k).unwrap();
    }
}

#[cfg(test)]
mod eslesme_kodu_testi {
    #[test]
    fn ios_ile_ayni() {
        // iOS vektörü: jeton "abc" -> "432319"; kayıt SHA256("abc") hex'ini saklar.
        assert_eq!(super::eslesme_kodu("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"), "432319");
    }
}
