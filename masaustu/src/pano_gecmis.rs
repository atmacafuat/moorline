//! Pano geçmişi (telefon: GET /telefon/pano/gecmis, cihaz başına "pano" izni): PC'deki son 20 metin kopyası.
//! Yalnız bellekte, diske yazılmaz. AddClipboardFormatListener ile olay gelince okunur; yoklama yok.
//! Parola yöneticisi kopyası (ExcludeClipboardContentFromMonitorProcessing, Clipboard Viewer Ignore,
//! CanIncludeInClipboardHistory=0 ya da CanUploadToCloudClipboard=0) ve telefondan gelen metin listeye girmez.
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    sync::Mutex,
    time::Duration,
};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

const EN_COK: usize = 20;
const UZUN: usize = 256 << 10; // telefon panosu sınırı

/// (son id, en yeni başta (id, metin, zaman))
static GECMIS: Mutex<(u64, VecDeque<(u64, String, i64)>)> = Mutex::new((0, VecDeque::new()));
/// Telefonun PC panosuna yazdığı son pano sıra numaraları: dinleyici bunları görünce listeye almaz.
/// Metin değil sıra numarası: ardışık yazmalarda ya da geciken WM_CLIPBOARDUPDATE'te de eşleşir.
static TELEFONDAN: Mutex<VecDeque<u32>> = Mutex::new(VecDeque::new());
const TELEFONDAN_EN_COK: usize = 16;

#[link(name = "user32")]
unsafe extern "system" {
    fn OpenClipboard(h: isize) -> i32;
    fn CloseClipboard() -> i32;
    fn GetClipboardData(t: u32) -> isize;
    fn IsClipboardFormatAvailable(t: u32) -> i32;
    fn RegisterClipboardFormatW(ad: *const u16) -> u32;
    fn AddClipboardFormatListener(h: isize) -> i32;
    fn GetClipboardSequenceNumber() -> u32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalLock(h: isize) -> *mut std::ffi::c_void;
    fn GlobalUnlock(h: isize) -> i32;
    fn GlobalSize(h: isize) -> usize;
}

/// Panodan okunan: dışla biçimi var mı, CanIncludeInClipboardHistory / CanUploadToCloudClipboard değeri,
/// pano sıra numarası, metin (gizliyse okunmaz).
pub(crate) struct Ham {
    pub dis: bool,
    pub gecmis: Option<u32>,
    pub bulut: Option<u32>,
    pub sira: u32,
    pub metin: Option<String>,
}

/// KeePass, Bitwarden, 1Password vb. işareti: izleyicilerden dışla, Windows pano geçmişine ya da buluta alma.
pub(crate) fn gizli(h: &Ham) -> bool {
    h.dis || h.gecmis == Some(0) || h.bulut == Some(0)
}

/// Biçim panoda varsa değeri; var ama okunamadıysa güvenli tarafta 0 (= gizli) sayılır.
fn isaret(var: bool, oku: impl FnOnce() -> Option<u32>) -> Option<u32> {
    var.then(|| oku().unwrap_or(0))
}

/// Biçimin verisi kilitlenip `f` ile okunur; veri yoksa ya da kilitlenemezse None. Pano açıkken çağrılır.
unsafe fn veri<T>(t: u32, f: impl FnOnce(*mut std::ffi::c_void, usize) -> Option<T>) -> Option<T> {
    unsafe {
        let h = GetClipboardData(t);
        let p = if h == 0 { std::ptr::null_mut() } else { GlobalLock(h) };
        if p.is_null() {
            return None;
        }
        let r = f(p, GlobalSize(h));
        GlobalUnlock(h);
        r
    }
}

/// Pano açılamazsa None (başka uygulama tutuyor).
pub(crate) fn ham_oku() -> Option<Ham> {
    let bicim = |ad: &str| unsafe { RegisterClipboardFormatW(ad.encode_utf16().chain([0]).collect::<Vec<_>>().as_ptr()) };
    let (dis_b, izle_b) = (bicim("ExcludeClipboardContentFromMonitorProcessing"), bicim("Clipboard Viewer Ignore"));
    let (gecmis_b, bulut_b) = (bicim("CanIncludeInClipboardHistory"), bicim("CanUploadToCloudClipboard"));
    unsafe {
        if OpenClipboard(0) == 0 {
            return None;
        }
        let sira = GetClipboardSequenceNumber(); // pano açıkken: okunan içerikle aynı sürüm
        let dis = IsClipboardFormatAvailable(dis_b) != 0 || IsClipboardFormatAvailable(izle_b) != 0;
        let dword = |t: u32| isaret(IsClipboardFormatAvailable(t) != 0, || veri(t, |p, n| (n >= 4).then(|| std::ptr::read_unaligned(p.cast::<u32>()))));
        let (gecmis, bulut) = (dword(gecmis_b), dword(bulut_b));
        let mut h = Ham { dis, gecmis, bulut, sira, metin: None };
        if !gizli(&h) {
            // CF_UNICODETEXT
            h.metin = veri(13, |p, n| {
                let b = std::slice::from_raw_parts(p.cast::<u16>(), n / 2);
                let son = b.iter().position(|x| *x == 0).unwrap_or(b.len());
                Some(String::from_utf16_lossy(&b[..son]))
            });
        }
        CloseClipboard();
        Some(h)
    }
}

/// Telefonun pano yazması (telefon.rs pano_ver): `yaz` başarılıysa yazma sonrası sıra numarasını döner.
/// Kilit yazma boyunca tutulur; dinleyici `ekle` bu sırayı kaydedilmeden göremez.
pub(crate) fn telefondan(yaz: impl FnOnce() -> Option<u32>) -> Option<u32> {
    let mut t = TELEFONDAN.lock().unwrap();
    let s = yaz()?;
    t.push_back(s);
    if t.len() > TELEFONDAN_EN_COK {
        t.pop_front();
    }
    Some(s)
}

/// Listeye alındıysa true.
fn ekle(h: Ham) -> bool {
    if gizli(&h) {
        return false;
    }
    {
        let mut t = TELEFONDAN.lock().unwrap();
        if let Some(i) = t.iter().position(|s| *s == h.sira) {
            t.remove(i);
            return false;
        }
    }
    let Some(m) = h.metin.filter(|m| !m.trim().is_empty() && m.len() <= UZUN) else { return false };
    let mut g = GECMIS.lock().unwrap();
    g.1.retain(|k| k.1 != m); // aynı metin yeniden kopyalanınca başa geçer
    g.0 += 1;
    let id = g.0;
    g.1.push_front((id, m, crate::goz_is::simdi() as i64));
    g.1.truncate(EN_COK);
    true
}

pub(crate) fn liste() -> Value {
    let g = GECMIS.lock().unwrap();
    json!({"ogeler": g.1.iter().map(|(id, m, z)| json!({"id": id, "metin": m, "zaman": z})).collect::<Vec<_>>()})
}

unsafe extern "system" fn pencere(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_CLIPBOARDUPDATE {
        for _ in 0..5 {
            if let Some(ham) = ham_oku() {
                ekle(ham);
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(h, m, w, l) }
}

/// Uygulama açılışında bir kez: yalnız mesaj penceresi + pano dinleyicisi. Deneme kipinde başlamaz.
pub fn baslat() {
    if crate::kabuk::deneme() {
        return;
    }
    std::thread::spawn(|| unsafe {
        let ad = w!("MoorlinePanoGecmisi");
        let ornek: HINSTANCE = GetModuleHandleW(None).map(Into::into).unwrap_or_default();
        let s = WNDCLASSW { lpfnWndProc: Some(pencere), hInstance: ornek, lpszClassName: ad, ..Default::default() };
        RegisterClassW(&s);
        let Ok(p) = CreateWindowExW(WINDOW_EX_STYLE(0), ad, w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(ornek), None) else {
            return crate::kayit("pano geçmişi: pencere açılamadı");
        };
        if AddClipboardFormatListener(p.0 as isize) == 0 {
            return crate::kayit("pano geçmişi: dinleyici eklenemedi");
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
    });
}

#[cfg(test)]
mod test {
    use super::*;

    fn kopya(dis: bool, gecmis: Option<u32>, m: &str) -> bool {
        ekle(Ham { dis, gecmis, bulut: None, sira: 0, metin: Some(m.into()) })
    }

    #[test]
    fn okunamayan_isaret_gizli_sayilir() {
        // Biçim var ama okunamadı (1 bayt, GlobalLock hatası): güvenli tarafta 0.
        assert_eq!(isaret(true, || None), Some(0));
        assert_eq!(isaret(true, || Some(1)), Some(1));
        assert_eq!(isaret(false, || Some(0)), None);
        let h = |gecmis, bulut| Ham { dis: false, gecmis, bulut, sira: 0, metin: Some("p".into()) };
        assert!(gizli(&h(isaret(true, || None), None)));
        assert!(gizli(&h(None, Some(0)))); // CanUploadToCloudClipboard=0
        assert!(!gizli(&h(Some(1), Some(1))));
    }

    /// GECMIS paylaşıldığı için ayrı #[test] değil; parola testinden sırayla çağrılır.
    fn telefon_yazmasi_sira_ile_elenir() {
        // Ardışık iki telefon yazması, dinleyici gecikmeli ve sırasız işler; metin eşleşmesine bakılmaz.
        let s = 0xF000_0000;
        assert_eq!(telefondan(|| Some(s + 1)), Some(s + 1));
        assert_eq!(telefondan(|| Some(s + 2)), Some(s + 2));
        assert_eq!(telefondan(|| None), None); // başarısız yazma iz bırakmaz
        let k = |sira, m: &str| ekle(Ham { dis: false, gecmis: None, bulut: None, sira, metin: Some(m.into()) });
        assert!(!k(s + 2, "tel-b\0x"));
        assert!(!k(s + 1, "tel-a"));
        assert!(k(s + 3, "kullanici"));
        assert!(k(s + 1, "tel-a-yeniden")); // eşleşme bir kez tüketilir
        assert!(!liste().to_string().contains("tel-b"));
    }

    #[test]
    fn parola_yoneticisi_listeye_girmez() {
        // KeePass: iki biçim birden; Bitwarden/1Password: CanIncludeInClipboardHistory=0; yalnız dışla biçimi.
        assert!(!kopya(true, Some(0), "keepass-parola"));
        assert!(!kopya(false, Some(0), "bitwarden-parola"));
        assert!(!kopya(true, None, "dis-parola"));
        // Geçmişe izin veren (1) ya da işaretsiz kopya girer.
        assert!(kopya(false, Some(1), "izinli"));
        assert!(kopya(false, None, "normal"));
        assert!(!kopya(false, None, "  "));
        telefon_yazmasi_sira_ile_elenir();
        // Yinelenen başa geçer, en çok 20.
        assert!(kopya(false, None, "normal"));
        for i in 0..30 {
            kopya(false, None, &format!("k{i}"));
        }
        let l = liste();
        let o = l["ogeler"].as_array().unwrap();
        assert_eq!(o.len(), EN_COK);
        assert_eq!(o[0]["metin"], "k29");
        let s = l.to_string();
        assert!(!s.contains("parola"));
    }
}
