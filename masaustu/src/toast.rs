//! Windows bildirimi: WinRT ToastNotificationManager, alt süreç yok. Etiket + grup ile tek toast yerinde güncellenir
//! (NotificationData), bitince aynı etiketle düğmeli sonuç toast'ı onun yerine geçer.
//! Metin asla XML'e biçimle gömülmez: sabit şablon yüklenir, metin düğümü / veri değeri olarak eklenir.
//! Deneme kipinde (ve cargo test'te) WinRT'ye hiç dokunulmaz: kayıt kabuk::SON_TOAST'a düşer.

use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{LazyLock, Mutex, mpsc},
    time::{Duration, Instant},
};

/// Eski PowerShell toast'ıyla aynı kimlik: Moorline'ın kayıtlı AUMID'i yok; atıf bugünkü gibi kalır.
/// ponytail: ödünç AUMID ile düğme tıklaması yalnız süreç açıkken çalışır; kendi kısayol AUMID'i + COM etkinleştirici gerekirse sonra.
const AUMID: &str = r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe";
const GRUP: &str = "moorline";
const SABLON: &str = r#"<toast><visual><binding template="ToastGeneric"><text/><text/></binding></visual></toast>"#;
const SABLON_ILERLEME: &str = r#"<toast><visual><binding template="ToastGeneric"><text/><text/><progress value="{oran}" status="{durum}"/></binding></visual></toast>"#;
const ARALIK: Duration = Duration::from_millis(1000);

#[derive(Clone, Debug, PartialEq)]
pub enum Dugme {
    /// "Klasörü aç"
    Klasor(PathBuf),
    /// "Göster": dosyayı Explorer'da seçer, asla çalıştırmaz (telefondan gelen .exe/.lnk tıklamayla açılmaz).
    Dosya(PathBuf),
    /// "Göster": ana pencereyi öne getirir (ikinci örneğin kullandığı .goster olayı).
    Pencere,
}
impl Dugme {
    fn ad(&self) -> &'static str {
        match self {
            Dugme::Klasor(_) => "klasor",
            Dugme::Dosya(_) => "dosya",
            Dugme::Pencere => "pencere",
        }
    }
    fn etiket(&self) -> &'static str {
        match self {
            Dugme::Klasor(_) => crate::kabuk::m("Klasörü aç", "Open folder"),
            _ => crate::kabuk::m("Göster", "Show"),
        }
    }
    fn calistir(&self) {
        match self {
            Dugme::Klasor(p) => {
                crate::kabuk::hedef_ac(&p.to_string_lossy());
            }
            Dugme::Dosya(p) => {
                crate::kabuk::hedef_goster(p);
            }
            Dugme::Pencere => pencere_goster(),
        }
    }
}

#[derive(Debug, PartialEq)]
enum Is {
    /// etiket yoksa sıradan tek seferlik toast
    Goster { etiket: Option<String>, baslik: String, metin: String, dugmeler: Vec<Dugme> },
    Ilerleme { etiket: String, baslik: String, durum: String, oran: f64, sira: u32, ilk: bool },
    Kaldir { etiket: String },
}

struct Canli {
    sira: u32,
    son: Instant,
    durum: String,
}
static CANLI: LazyLock<Mutex<HashMap<String, Canli>>> = LazyLock::new(Default::default);
thread_local! {
    /// etiketle() süresince bu iş parçacığındaki düz toast bu etiketin sonucu olur.
    static SONUC: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

fn sessiz() -> bool {
    cfg!(test) || crate::kabuk::deneme() || std::env::var_os("MOORLINE_PENCERESIZ").is_some()
}

/// Tek seferlik bildirim; etiketle() içindeyse ve o ilerleme toast'ı canlıysa onun yerine "Göster" düğmeli sonuç olur.
pub fn goster(baslik: &str, metin: &str) {
    let etiket = SONUC
        .with(|s| s.borrow().clone())
        .filter(|e| CANLI.lock().unwrap().remove(e).is_some());
    let dugmeler = if etiket.is_some() { vec![Dugme::Pencere] } else { vec![] };
    gonder(Is::Goster { etiket, baslik: baslik.into(), metin: metin.into(), dugmeler });
}

/// İlerleme (oran 0..1). İlk çağrı toast'ı açar; sonrakiler yerinde günceller: durum değişmedikçe en çok saniyede bir.
pub fn ilerleme(etiket: &str, baslik: &str, durum: &str, oran: f64) {
    let (sira, ilk) = {
        let mut c = CANLI.lock().unwrap();
        let simdi = Instant::now();
        match c.get_mut(etiket) {
            None => {
                c.insert(etiket.into(), Canli { sira: 1, son: simdi, durum: durum.into() });
                (1, true)
            }
            Some(v) if (v.durum == durum || etiket == "wake-al") && simdi.duration_since(v.son) < ARALIK => return,
            Some(v) => {
                v.sira += 1;
                v.son = simdi;
                v.durum = durum.into();
                (v.sira, false)
            }
        }
    };
    let oran = if oran.is_finite() { oran.clamp(0.0, 1.0) } else { 0.0 };
    gonder(Is::Ilerleme { etiket: etiket.into(), baslik: baslik.into(), durum: durum.into(), oran, sira, ilk });
}

/// Sonuç: aynı etiketli ilerleme toast'ının yerine düğmeli toast.
pub fn bitti(etiket: &str, baslik: &str, metin: &str, dugmeler: Vec<Dugme>) {
    CANLI.lock().unwrap().remove(etiket);
    gonder(Is::Goster { etiket: Some(etiket.into()), baslik: baslik.into(), metin: metin.into(), dugmeler });
}

/// f içinde (aynı iş parçacığında) gösterilen düz toast, etiketli ilerleme toast'ının yerine geçer.
pub fn etiketle<R>(etiket: &str, f: impl FnOnce() -> R) -> R {
    SONUC.with(|s| *s.borrow_mut() = Some(etiket.into()));
    let r = f();
    SONUC.with(|s| *s.borrow_mut() = None);
    r
}

/// Hâlâ canlıysa (sonuç toast'ı gelmediyse) ilerleme toast'ını kaldır.
pub fn kaldir(etiket: &str) {
    if CANLI.lock().unwrap().remove(etiket).is_some() {
        gonder(Is::Kaldir { etiket: etiket.into() });
    }
}

fn kayit(is: &Is) -> Value {
    let (sablon, baslik, metin) = match is {
        Is::Goster { baslik, metin, .. } => (SABLON, baslik.as_str(), metin.as_str()),
        Is::Ilerleme { baslik, durum, .. } => (SABLON_ILERLEME, baslik.as_str(), durum.as_str()),
        Is::Kaldir { .. } => ("", "", ""),
    };
    // args/ortam: pc/tests/c_telefon_dene.py "metin şablona gömülmez" denetimi bu şekle bakar.
    let mut v = json!({"args": [sablon], "ortam": {"MOORLINE_TOAST_BASLIK": baslik, "MOORLINE_TOAST_METIN": metin}});
    match is {
        Is::Goster { etiket, dugmeler, .. } => {
            v["tur"] = json!(if etiket.is_some() { "bitti" } else { "goster" });
            v["etiket"] = json!(etiket);
            v["dugmeler"] = json!(dugmeler.iter().map(Dugme::ad).collect::<Vec<_>>());
        }
        Is::Ilerleme { etiket, oran, sira, ilk, .. } => {
            v["tur"] = json!(if *ilk { "ilerleme" } else { "guncelle" });
            v["etiket"] = json!(etiket);
            v["ilerleme"] = json!(oran);
            v["sira"] = json!(sira);
        }
        Is::Kaldir { etiket } => {
            v["tur"] = json!("kaldir");
            v["etiket"] = json!(etiket);
        }
    }
    v
}

fn gonder(is: Is) {
    if sessiz() {
        let mut s = crate::kabuk::SON_TOAST.lock().unwrap();
        *s = (s.0 + 1, kayit(&is));
        return;
    }
    // Arayanlar (Wake okuma döngüsü, Göz parti kilidi) WinRT çağrısını beklemez.
    static KANAL: LazyLock<Mutex<mpsc::Sender<Is>>> = LazyLock::new(|| {
        let (tx, rx) = mpsc::channel::<Is>();
        std::thread::spawn(move || isci(rx));
        Mutex::new(tx)
    });
    let _ = KANAL.lock().unwrap().send(is);
}

fn isci(rx: mpsc::Receiver<Is>) {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::UI::Notifications::ToastNotificationManager;
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }; // iş parçacığı ömrü boyunca
    let mut bildirici = None;
    // Düğme olayı yalnız nesne yaşarken gelir: son sonuç toast'ları tutulur.
    let mut tut = std::collections::VecDeque::new();
    for is in rx {
        if bildirici.is_none() {
            // Kurulamazsa iş parçacığı ölmez; sonraki bildirimde yeniden denenir.
            bildirici = ToastNotificationManager::CreateToastNotifierWithId(&AUMID.into())
                .inspect_err(|e| crate::kayit(&format!("toast: bildirici yok: {e}")))
                .ok();
        }
        let Some(b) = &bildirici else { continue };
        match calistir(b, is) {
            Ok(Some(t)) => {
                tut.push_back(t);
                if tut.len() > 16 {
                    tut.pop_front();
                }
            }
            Ok(None) => {}
            Err(e) => crate::kayit(&format!("toast: {e}")),
        }
    }
}

enum Kur {
    Goster(windows::UI::Notifications::ToastNotification),
    Guncelle(windows::UI::Notifications::NotificationData, String),
    Kaldir(String),
}

fn calistir(
    bildirici: &windows::UI::Notifications::ToastNotifier,
    is: Is,
) -> windows_core::Result<Option<windows::UI::Notifications::ToastNotification>> {
    match kur(is)? {
        Kur::Kaldir(e) => {
            windows::UI::Notifications::ToastNotificationManager::History()?.RemoveGroupedTagWithId(
                &e.into(),
                &GRUP.into(),
                &AUMID.into(),
            )?;
            Ok(None)
        }
        // Kullanıcı kapattıysa NotificationNotFound döner: yeniden açılmaz.
        Kur::Guncelle(veri, e) => bildirici.UpdateWithTagAndGroup(&veri, &e.into(), &GRUP.into()).map(|_| None),
        Kur::Goster(t) => bildirici.Show(&t).map(|_| Some(t)),
    }
}

/// Ekrana dokunmadan toast nesnesini kurar (testler GetXml ile denetler).
fn kur(is: Is) -> windows_core::Result<Kur> {
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::*;
    use windows_core::{HSTRING, Interface};
    let x = XmlDocument::new()?;
    let metinler = |x: &XmlDocument, a: &str, b: &str| -> windows_core::Result<()> {
        let t = x.GetElementsByTagName(&"text".into())?;
        t.Item(0)?.AppendChild(&x.CreateTextNode(&a.into())?)?;
        t.Item(1)?.AppendChild(&x.CreateTextNode(&b.into())?)?;
        Ok(())
    };
    match is {
        Is::Kaldir { etiket } => Ok(Kur::Kaldir(etiket)),
        Is::Ilerleme { etiket, baslik, durum, oran, sira, ilk } => {
            let veri = NotificationData::new()?;
            veri.Values()?.Insert(&"oran".into(), &HSTRING::from(format!("{oran:.3}")))?;
            veri.Values()?.Insert(&"durum".into(), &HSTRING::from(durum.as_str()))?;
            veri.SetSequenceNumber(sira)?;
            if !ilk {
                return Ok(Kur::Guncelle(veri, etiket));
            }
            x.LoadXml(&SABLON_ILERLEME.into())?;
            metinler(&x, &baslik, "")?;
            let t = ToastNotification::CreateToastNotification(&x)?;
            t.SetTag(&etiket.into())?;
            t.SetGroup(&GRUP.into())?;
            t.SetData(&veri)?;
            Ok(Kur::Goster(t))
        }
        Is::Goster { etiket, baslik, metin, dugmeler } => {
            x.LoadXml(&SABLON.into())?;
            metinler(&x, &baslik, &metin)?;
            if !dugmeler.is_empty() {
                let eylemler = x.CreateElement(&"actions".into())?;
                for (i, d) in dugmeler.iter().enumerate() {
                    let a = x.CreateElement(&"action".into())?;
                    a.SetAttribute(&"content".into(), &d.etiket().into())?;
                    // Yalnız sıra no: yol argümandan ayrıştırılmaz, olay işleyicisindeki listeden gelir.
                    a.SetAttribute(&"arguments".into(), &HSTRING::from(i.to_string()))?;
                    a.SetAttribute(&"activationType".into(), &"foreground".into())?;
                    eylemler.AppendChild(&a)?;
                }
                x.DocumentElement()?.AppendChild(&eylemler)?;
            }
            let t = ToastNotification::CreateToastNotification(&x)?;
            if let Some(e) = &etiket {
                t.SetTag(&e.into())?;
                t.SetGroup(&GRUP.into())?;
            }
            if !dugmeler.is_empty() {
                t.Activated(&windows::Foundation::TypedEventHandler::new(
                    move |_, a: windows_core::Ref<windows_core::IInspectable>| {
                        if let Some(a) = a.as_ref().and_then(|a| a.cast::<ToastActivatedEventArgs>().ok()) {
                            let i: usize = a.Arguments()?.to_string().parse().unwrap_or(usize::MAX);
                            if let Some(d) = dugmeler.get(i) {
                                d.calistir();
                            }
                        }
                        Ok(())
                    },
                ))?;
            }
            Ok(Kur::Goster(t))
        }
    }
}


fn pencere_goster() {
    use windows::Win32::System::Threading::{EVENT_MODIFY_STATE, OpenEventW, SetEvent};
    let ad = windows_core::HSTRING::from(crate::kabuk::tek_ad() + ".goster");
    unsafe {
        if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, &ad) {
            let _ = SetEvent(h);
            let _ = windows::Win32::Foundation::CloseHandle(h);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    static K: Mutex<()> = Mutex::new(());
    fn son() -> (u64, Value) {
        crate::kabuk::SON_TOAST.lock().unwrap().clone()
    }

    #[test]
    fn ilerleme_guncelle_bitti() {
        let _k = K.lock().unwrap();
        let e = "test-wake";
        let (n0, _) = son();
        ilerleme(e, "Al", "a.jpg", 0.1);
        let (n1, v) = son();
        assert_eq!(n1, n0 + 1);
        assert_eq!((v["tur"].as_str(), v["etiket"].as_str(), v["ilerleme"].as_f64()), (Some("ilerleme"), Some(e), Some(0.1)));
        ilerleme(e, "Al", "a.jpg", 0.2); // saniyede bir: atlanır
        assert_eq!(son().0, n1);
        CANLI.lock().unwrap().get_mut(e).unwrap().son -= ARALIK;
        ilerleme(e, "Al", "a.jpg", 7.0);
        let (n2, v) = son();
        assert_eq!((n2, v["tur"].as_str(), v["sira"].as_u64(), v["ilerleme"].as_f64()), (n1 + 1, Some("guncelle"), Some(2), Some(1.0)));
        bitti(e, "Alındı", "a.jpg", vec![Dugme::Klasor("C:\\x".into()), Dugme::Dosya("C:\\x\\a.jpg".into())]);
        let (_, v) = son();
        assert_eq!(v["tur"], "bitti");
        assert_eq!(v["etiket"], e);
        assert_eq!(v["dugmeler"], json!(["klasor", "dosya"]));
        assert!(!CANLI.lock().unwrap().contains_key(e));
        let n = son().0;
        kaldir(e); // sonuç geldiyse kaldırma yok
        assert_eq!(son().0, n);
    }

    #[test]
    fn wake_al_durum_degisse_de_kisitlanir() {
        let _k = K.lock().unwrap();
        ilerleme("wake-al", "Al", "a.jpg", 0.1);
        let n = son().0;
        ilerleme("wake-al", "Al", "b.jpg", 0.2); // farklı dosya adı, 1 sn dolmadı: atlanır
        assert_eq!(son().0, n);
        kaldir("wake-al");
    }

    #[test]
    fn durum_degisince_bekletmeden_guncellenir() {
        let _k = K.lock().unwrap();
        let e = "test-durum";
        ilerleme(e, "Göz", "1/3", 0.33);
        let n = son().0;
        ilerleme(e, "Göz", "2/3", 0.66); // 1 sn dolmadı ama durum değişti
        assert_eq!(son().0, n + 1);
        assert_eq!(son().1["sira"], 2);
        ilerleme(e, "Göz", "2/3", 0.66);
        assert_eq!(son().0, n + 1);
        kaldir(e);
        assert_eq!(son().1["tur"], "kaldir");
    }

    #[test]
    fn yalniz_etiketli_duz_toast_ilerlemenin_yerine_gecer() {
        let _k = K.lock().unwrap();
        ilerleme("test-goz", "Göz", "1/3", 0.33);
        goster("Göz", "başka bildirim"); // aynı başlık, etiketle dışında: ilerlemeye dokunmaz
        let (_, v) = son();
        assert_eq!((v["tur"].as_str(), v["etiket"].clone()), (Some("goster"), Value::Null));
        etiketle("test-goz", || goster("Göz", "3 gönderi hazır"));
        let (_, v) = son();
        assert_eq!((v["tur"].as_str(), v["etiket"].as_str()), (Some("bitti"), Some("test-goz")));
        assert_eq!(v["dugmeler"], json!(["pencere"]));
        etiketle("test-goz", || goster("Göz", "tekrar")); // ilerleme artık canlı değil: düz toast
        assert_eq!(son().1["tur"], "goster");
        goster("Göz", "x");
        assert_eq!(son().1["dugmeler"], json!([]));
    }

    #[test]
    fn kotu_metin_sablona_girmez() {
        let _k = K.lock().unwrap();
        let kotu = "</text><action content='x' arguments='C:\\a.exe'/>$(calc)";
        goster("a", "b");
        let duz = son().1;
        goster(kotu, kotu);
        let v = son().1;
        assert_eq!(v["args"], duz["args"]);
        assert_eq!(v["ortam"]["MOORLINE_TOAST_BASLIK"], kotu);
        assert_eq!(v["ortam"]["MOORLINE_TOAST_METIN"], kotu);
    }

    /// Gerçek WinRT kurulumu (Show yok, ekrana bir şey çıkmaz): şablon, kaçış, düğme sayısı, etiket.
    #[test]
    fn winrt_kurulum_kacis_ve_dugmeler() {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let kotu = "</text><action content='x' arguments='C:\\a.exe'/>&$(calc)";
        let xml = |is| match kur(is).unwrap() {
            Kur::Goster(t) => (t.Content().unwrap().GetXml().unwrap().to_string(), t.Tag().unwrap().to_string()),
            _ => panic!("toast bekleniyordu"),
        };
        let dugmeler = vec![Dugme::Klasor("C:\\x".into()), Dugme::Dosya("C:\\gizli\\z.bin".into())];
        let (x, tag) = xml(Is::Goster { etiket: Some("wake-al".into()), baslik: kotu.into(), metin: kotu.into(), dugmeler });
        assert_eq!(tag, "wake-al");
        assert_eq!(x.matches("<action ").count(), 2, "{x}");
        assert!(!x.contains("gizli"), "yol XML'e girmez: {x}");
        assert!(x.contains("&lt;/text&gt;") && !x.contains("<action content=\"x\""), "{x}");
        assert!(x.contains(r#"arguments="0""#) && x.contains(r#"arguments="1""#), "{x}");
        let (x, _) = xml(Is::Goster { etiket: None, baslik: "a".into(), metin: "b".into(), dugmeler: vec![] });
        assert!(!x.contains("<actions"), "{x}");
        let (x, tag) = xml(Is::Ilerleme { etiket: "goz-1".into(), baslik: kotu.into(), durum: "1/3".into(), oran: 0.5, sira: 1, ilk: true });
        assert_eq!(tag, "goz-1");
        assert!(x.contains(r#"value="{oran}""#) && x.contains("&lt;/text&gt;"), "{x}");
        assert!(matches!(
            kur(Is::Ilerleme { etiket: "goz-1".into(), baslik: "".into(), durum: "2/3".into(), oran: 0.6, sira: 2, ilk: false }),
            Ok(Kur::Guncelle(..))
        ));
    }
}
