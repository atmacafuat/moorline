//! Pano geçmişi (telefon: GET /telefon/pano/gecmis, cihaz başına "pano" izni): PC'de ve telefonlarda kopyalanan son 20 metin.
//! Yalnız bellekte, diske yazılmaz. AddClipboardFormatListener ile olay gelince okunur; yoklama yok.
//! Parola yöneticisi kopyası (ExcludeClipboardContentFromMonitorProcessing, Clipboard Viewer Ignore,
//! CanIncludeInClipboardHistory=0 ya da CanUploadToCloudClipboard=0) listeye girmez. Telefonun yolladığı metin kaynağıyla girer ve başka telefona verilmez.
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

struct Oge {
    id: u64,
    metin: String,
    zaman: i64,
    kaynak: String, // cihaz kimliği; "" = PC (telefon.rs PANO ile aynı)
    cihaz: String,
}

/// (son id, en yeni başta öğeler)
static GECMIS: Mutex<(u64, VecDeque<Oge>)> = Mutex::new((0, VecDeque::new()));
/// Telefonun PC panosuna yazdığı son pano sıra numaraları: dinleyici bunları PC kopyası saymaz.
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

/// Telefonun pano yazması (telefon.rs pano_ver): `yaz` başarılıysa metin telefonun adıyla listeye girer, yazma sonrası sıra numarası döner.
/// Kilit yazma boyunca tutulur; dinleyici `ekle` bu sırayı kaydedilmeden göremez.
pub(crate) fn telefondan(cid: &str, cihaz: &str, m: &str, yaz: impl FnOnce() -> Option<u32>) -> Option<u32> {
    let mut t = TELEFONDAN.lock().unwrap();
    let s = yaz()?;
    t.push_back(s);
    if t.len() > TELEFONDAN_EN_COK {
        t.pop_front();
    }
    koy(m.split('\0').next().unwrap_or("").into(), cid, cihaz); // pano ilk NUL'da biter
    Some(s)
}

/// Listeye alındıysa true.
pub(crate) fn ekle(h: Ham) -> bool {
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
    h.metin.is_some_and(|m| koy(m, "", ""))
}

/// Satır sonu farkı sayılmaz: telefonun \n'i PC'de yapıştırılıp yeniden kopyalanınca \r\n olur, metin yine telefonundur.
fn ayni(a: &str, b: &str) -> bool {
    a.chars().filter(|c| *c != '\r').eq(b.chars().filter(|c| *c != '\r'))
}

/// Aynı kaynağın aynı metni başa geçer. Telefonun metni PC'de yeniden kopyalanınca (Pano sayfası) telefonun kalır, PC'nin olmaz.
fn koy(metin: String, kaynak: &str, cihaz: &str) -> bool {
    if metin.trim().is_empty() || metin.len() > UZUN {
        return false;
    }
    let mut g = GECMIS.lock().unwrap();
    let (mut kaynak, mut cihaz) = (kaynak.to_string(), cihaz.to_string());
    let i = g.1.iter().position(|o| ayni(&o.metin, &metin) && o.kaynak == kaynak);
    let i = i.or_else(|| g.1.iter().position(|o| ayni(&o.metin, &metin) && kaynak.is_empty()));
    if let Some(eski) = i.and_then(|i| g.1.remove(i)).filter(|_| kaynak.is_empty()) {
        (kaynak, cihaz) = (eski.kaynak, eski.cihaz);
    }
    g.0 += 1;
    let id = g.0;
    g.1.push_front(Oge { id, metin, zaman: crate::goz_is::simdi() as i64, kaynak, cihaz });
    g.1.truncate(EN_COK);
    true
}

/// Metin yalnız bir telefondan geldiyse o cihazın kimliği; PC'de de kopyalandıysa ya da listede yoksa "".
pub(crate) fn sahibi(m: &str) -> String {
    let g = GECMIS.lock().unwrap();
    let mut l = g.1.iter().filter(|o| ayni(&o.metin, m));
    let ilk = l.next().map_or("", |o| &o.kaynak);
    if l.any(|o| o.kaynak.is_empty()) { String::new() } else { ilk.into() }
}

/// None: PC'nin kendi Pano sayfası, hepsi. Telefon yalnız PC'ninkileri ve kendi yolladıklarını görür; cihaz kimliği çıkmaz.
pub(crate) fn liste(cid: Option<&str>) -> Value {
    let g = GECMIS.lock().unwrap();
    let l = g.1.iter().filter(|o| o.kaynak.is_empty() || cid.is_none_or(|c| c == o.kaynak));
    json!({"ogeler": l.map(|o| json!({"id": o.id, "metin": o.metin, "zaman": o.zaman,
        "kaynak": if o.kaynak.is_empty() { "pc" } else { "telefon" }, "cihaz": o.cihaz})).collect::<Vec<_>>()})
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
        assert_eq!(telefondan("a", "A", "tel-a", || Some(s + 1)), Some(s + 1));
        assert_eq!(telefondan("b", "B", "tel-b\0x", || Some(s + 2)), Some(s + 2));
        assert_eq!(telefondan("a", "A", "olmadi", || None), None); // başarısız yazma iz bırakmaz
        let k = |sira, m: &str| ekle(Ham { dis: false, gecmis: None, bulut: None, sira, metin: Some(m.into()) });
        assert!(!k(s + 2, "tel-b\0x"));
        assert!(!k(s + 1, "tel-a"));
        assert!(k(s + 3, "kullanici"));
        assert!(k(s + 1, "tel-a-yeniden")); // eşleşme bir kez tüketilir
        let l = liste(None);
        let kim = |m: &str| l["ogeler"].as_array().unwrap().iter().filter(|o| o["metin"] == m).map(|o| o["cihaz"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!((kim("tel-a"), kim("tel-b"), kim("olmadi").len()), (vec!["A".into()], vec!["B".into()], 0));
    }

    /// Telefon A'nın metni B'ye geçmez; PC'de geri kopyalansa da.
    fn telefonlar_birbirini_gormez() {
        let var = |cid: Option<&str>, m: &str| liste(cid)["ogeler"].as_array().unwrap().iter().any(|o| o["metin"] == m);
        for _ in 0..2 {
            assert!(var(None, "tel-a") && var(Some("a"), "tel-a") && !var(Some("b"), "tel-a") && !var(Some(""), "tel-a"));
            assert_eq!(sahibi("tel-a"), "a");
            assert!(kopya(false, None, "tel-a")); // Pano sayfasından geri kopya: dinleyiciden PC kopyası gibi gelir
        }
        // Not Defteri'ne yapıştırılıp yeniden kopyalanan çok satırlı metin \r\n ile gelir: yine telefonun
        assert!(koy("bir\niki".into(), "a", "A") && kopya(false, None, "bir\r\niki"));
        assert!(!var(Some("b"), "bir\r\niki") && sahibi("bir\niki") == "a");
        // PC'nin kendi kopyasını telefon da yollarsa PC'ninki durur, öteki telefon görmeye devam eder.
        assert!(kopya(false, None, "ortak"));
        assert!(koy("ortak".into(), "a", "A"));
        assert!(var(Some("b"), "ortak") && sahibi("ortak").is_empty());
        assert!(!koy("x".repeat(UZUN + 1), "a", "A") && !koy(" ".into(), "a", "A"));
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
        telefonlar_birbirini_gormez();
        // Yinelenen başa geçer, en çok 20.
        assert!(kopya(false, None, "normal"));
        for i in 0..30 {
            kopya(false, None, &format!("k{i}"));
        }
        let l = liste(None);
        let o = l["ogeler"].as_array().unwrap();
        assert_eq!(o.len(), EN_COK);
        assert_eq!((&o[0]["metin"], &o[0]["kaynak"]), (&json!("k29"), &json!("pc")));
        let s = l.to_string();
        assert!(!s.contains("parola"));
    }
}
