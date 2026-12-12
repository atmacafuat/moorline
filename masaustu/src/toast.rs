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
    baslik: String,
}
static CANLI: LazyLock<Mutex<HashMap<String, Canli>>> = LazyLock::new(Default::default);

fn sessiz() -> bool {
    cfg!(test) || crate::kabuk::deneme() || std::env::var_os("MOORLINE_PENCERESIZ").is_some()
}

/// Tek seferlik bildirim. Aynı başlıklı canlı bir ilerleme toast'ı varsa onun yerine geçer (Göz partisi bitince "Göster").
pub fn goster(baslik: &str, metin: &str) {
    let etiket = {
        let mut c = CANLI.lock().unwrap();
        let e = c.iter().find(|(_, v)| v.baslik == baslik).map(|(k, _)| k.clone());
        if let Some(e) = &e {
            c.remove(e);
        }
        e
    };
    let dugmeler = if etiket.is_some() { vec![Dugme::Pencere] } else { vec![] };
    gonder(Is::Goster { etiket, baslik: baslik.into(), metin: metin.into(), dugmeler });
}

/// İlerleme (oran 0..1). İlk çağrı toast'ı açar; sonrakiler en çok saniyede bir yerinde günceller.
pub fn ilerleme(etiket: &str, baslik: &str, durum: &str, oran: f64) {
    let (sira, ilk) = {
        let mut c = CANLI.lock().unwrap();
        let simdi = Instant::now();
        match c.get_mut(etiket) {
            None => {
                c.insert(etiket.into(), Canli { sira: 1, son: simdi, baslik: baslik.into() });
                (1, true)
            }
            Some(v) if simdi.duration_since(v.son) < ARALIK => return,
            Some(v) => {
                v.sira += 1;
                v.son = simdi;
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
    use windows::UI::Notifications::ToastNotificationManager;
    let Ok(bildirici) = ToastNotificationManager::CreateToastNotifierWithId(&AUMID.into()) else {
        crate::kayit("toast: bildirici yok");
        return;
    };
    // Düğme olayı yalnız nesne yaşarken gelir: son sonuç toast'ları tutulur.
    let mut tut = std::collections::VecDeque::new();
    for is in rx {
        match calistir(&bildirici, is) {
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

fn calistir(
    bildirici: &windows::UI::Notifications::ToastNotifier,
    is: Is,
) -> windows_core::Result<Option<windows::UI::Notifications::ToastNotification>> {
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
        Is::Kaldir { etiket } => {
            ToastNotificationManager::History()?.RemoveGroupedTagWithId(&etiket.into(), &GRUP.into(), &AUMID.into())?;
            Ok(None)
        }
        Is::Ilerleme { etiket, baslik, durum, oran, sira, ilk } => {
            let veri = NotificationData::new()?;
            veri.Values()?.Insert(&"oran".into(), &HSTRING::from(format!("{oran:.3}")))?;
            veri.Values()?.Insert(&"durum".into(), &HSTRING::from(durum.as_str()))?;
            veri.SetSequenceNumber(sira)?;
            if !ilk {
                // Kullanıcı kapattıysa NotificationNotFound: yeniden açılmaz.
                bildirici.UpdateWithTagAndGroup(&veri, &etiket.into(), &GRUP.into())?;
                return Ok(None);
            }
            x.LoadXml(&SABLON_ILERLEME.into())?;
            metinler(&x, &baslik, "")?;
            let t = ToastNotification::CreateToastNotification(&x)?;
            t.SetTag(&etiket.into())?;
            t.SetGroup(&GRUP.into())?;
            t.SetData(&veri)?;
            bildirici.Show(&t)?;
            Ok(None)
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
            bildirici.Show(&t)?;
            Ok(Some(t))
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
    fn ayni_baslikli_duz_toast_ilerlemenin_yerine_gecer() {
        let _k = K.lock().unwrap();
        ilerleme("test-goz", "Göz-test", "1/3", 0.33);
        goster("Göz-test", "3 gönderi hazır");
        let (_, v) = son();
        assert_eq!((v["tur"].as_str(), v["etiket"].as_str()), (Some("bitti"), Some("test-goz")));
        assert_eq!(v["dugmeler"], json!(["pencere"]));
        goster("Göz-test", "tekrar");
        let (_, v) = son();
        assert_eq!((v["tur"].as_str(), v["etiket"].clone()), (Some("goster"), Value::Null));
        assert_eq!(v["dugmeler"], json!([]));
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
}
