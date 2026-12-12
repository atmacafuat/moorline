//! Kısayol ızgarası (Dalga 2, paket 2): %APPDATA%\Kumanda\deck.json, eylemler.txt'in yerine.
//! `uygulamalar` eski eylemler.txt satırlarının aynısıdır (Helm düzenleyicisi, `uygulama:<id>` izinleri ve Siri onu okur);
//! sayfalardaki tuşlar uygulamalara `{"tur":"uygulama","id"}` ile bağlanır. Bu dosya saf: dosya yolu dışarıdan gelir, Windows çağrısı yok.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;

pub const TUS_SAYI: usize = 12; // 3×4
const SAYFA_EN_COK: usize = 20;
const ADIM_EN_COK: usize = 10;
const BEKLE_TOPLAM_MS: u64 = 10_000;
const METIN_EN_COK: usize = 500;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Uygulama {
    pub id: String,
    pub ad: String,
    pub simge: String,
    pub exe: String,
    #[serde(default)]
    pub arg: String,
    #[serde(default)]
    pub surec: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one: bool,
    /// Telefonda açılacak adres (öne çıkan kart); boşsa telefonda bir şey açılmaz.
    #[serde(default)]
    pub telefon: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "tur", rename_all = "lowercase")]
pub enum Eylem {
    /// Katalogdaki uygulama: açık değilse başlat, açıksa öne getir.
    Uygulama { id: String },
    /// Dosya ya da URL (varsayılan uygulamayla). Telefondan yalnız http(s) yazılabilir.
    Ac { hedef: String },
    /// "ctrl+shift+esc" biçiminde kombinasyon.
    Tus { tuslar: String },
    Metin { metin: String },
    /// oynat, ileri, geri, ses+, ses-, sessiz
    Medya { islem: String },
    Coklu { adimlar: Vec<Eylem> },
    /// Yalnız çoklu eylemin içinde.
    Bekle { ms: u64 },
    /// Telefonda sayfa değiştirir (PC'de bir şey çalışmaz); çoklu içinde olmaz.
    Sayfa { sayfa: usize },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Tus {
    pub ad: String,
    pub simge: String,
    pub kisa: Eylem,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uzun: Option<Eylem>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Sayfa {
    #[serde(default)]
    pub ad: String,
    /// Her zaman TUS_SAYI uzunlukta; boş yer null.
    #[serde(default)]
    pub tuslar: Vec<Option<Tus>>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Deck {
    pub surum: u32,
    #[serde(default)]
    pub uygulamalar: Vec<Uygulama>,
    #[serde(default)]
    pub sayfalar: Vec<Sayfa>,
}

impl Deck {
    pub fn uygulama(&self, id: &str) -> Option<&Uygulama> {
        self.uygulamalar.iter().find(|u| u.id == id)
    }

    /// Sayfa sayısı ve tuş yerleri düzgün olsun (elle düzenlenmiş dosya).
    fn duzelt(&mut self) {
        self.sayfalar.truncate(SAYFA_EN_COK);
        if self.sayfalar.is_empty() {
            self.sayfalar.push(Sayfa::default());
        }
        for s in &mut self.sayfalar {
            s.tuslar.resize(TUS_SAYI, None);
        }
    }

    /// Tek tuş yaz/sil. `sayfa == sayfa sayısı` yeni sayfa açar; sondaki boş sayfalar düşer.
    pub fn tus_koy(&mut self, sayfa: usize, konum: usize, tus: Option<Tus>) -> Result<(), &'static str> {
        if konum >= TUS_SAYI || sayfa > self.sayfalar.len() || sayfa >= SAYFA_EN_COK {
            return Err("konum");
        }
        if let Some(t) = &tus {
            tus_dogrula(t, self)?;
        }
        if sayfa == self.sayfalar.len() {
            self.sayfalar.push(Sayfa { ad: String::new(), tuslar: vec![None; TUS_SAYI] });
        }
        self.sayfalar[sayfa].tuslar[konum] = tus;
        while self.sayfalar.len() > 1 && self.sayfalar.last().is_some_and(|s| s.tuslar.iter().all(Option::is_none)) {
            self.sayfalar.pop();
        }
        Ok(())
    }

    /// Helm'den gelen yeni katalog. Yeni uygulama ilk boş yere tuş olarak düşer (yer yoksa yeni sayfa);
    /// silinen uygulamanın tuşu kalır (basınca "bulunamadi").
    pub fn katalog_guncelle(&mut self, yeni: Vec<Uygulama>) {
        let eski: Vec<String> = self.uygulamalar.iter().map(|u| u.id.clone()).collect();
        for u in yeni.iter().filter(|u| !eski.contains(&u.id)) {
            let bos = self.sayfalar.iter().enumerate().find_map(|(s, p)| p.tuslar.iter().position(Option::is_none).map(|k| (s, k)));
            let (s, k) = match bos {
                Some(y) => y,
                None if self.sayfalar.len() < SAYFA_EN_COK => {
                    self.sayfalar.push(Sayfa { ad: String::new(), tuslar: vec![None; TUS_SAYI] });
                    (self.sayfalar.len() - 1, 0)
                }
                None => continue,
            };
            self.sayfalar[s].tuslar[k] = Some(Tus { ad: u.ad.clone(), simge: u.simge.clone(), kisa: Eylem::Uygulama { id: u.id.clone() }, uzun: None });
        }
        self.uygulamalar = yeni;
    }

    /// Telefona giden biçim: katalogdan exe/arg/surec çıkar (durum ucu gibi).
    pub fn telefona(&self) -> Value {
        let mut v = json!(self);
        for u in v["uygulamalar"].as_array_mut().into_iter().flatten() {
            if let Some(o) = u.as_object_mut() {
                for k in ["exe", "arg", "surec"] {
                    o.remove(k);
                }
            }
        }
        v
    }
}

pub fn oku(yol: &Path) -> Option<Deck> {
    let mut d: Deck = serde_json::from_slice(&std::fs::read(yol).ok()?).ok()?;
    d.duzelt();
    Some(d)
}

/// Önce geçici dosyaya, sonra yerine (yarım yazılmış deck.json kalmasın).
pub fn yaz(yol: &Path, d: &Deck) -> std::io::Result<()> {
    let gecici = yol.with_extension("json.yeni");
    std::fs::write(&gecici, serde_json::to_vec_pretty(d)?)?;
    std::fs::rename(gecici, yol)
}

// ---------- eylemler.txt içe aktarma ----------

/// eylemler.txt satırları (id|ad|simge|exe|argüman|süreç|one|telefon). `#` ve eksik satırlar atlanır.
pub fn txt_coz(s: &str) -> Vec<Uygulama> {
    s.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let p: Vec<&str> = l.split('|').map(str::trim).collect();
            let g = |i: usize| p.get(i).copied().unwrap_or("").to_string();
            if p.len() < 4 || p[0].is_empty() || p[0] == "conch" {
                return None;
            }
            Some(Uygulama {
                id: g(0),
                ad: g(1),
                simge: g(2),
                exe: g(3),
                arg: g(4),
                surec: g(5),
                one: g(6) == "1",
                // eski dosyalarda 8. sütun yok: Claude kartı önceki gibi telefonda Claude'u açar
                telefon: match g(7) {
                    t if t.is_empty() && p[0] == "claude" => "claude://".to_string(),
                    t => t,
                },
            })
        })
        .collect()
}

/// Her uygulama katalogda aynen kalır ve sırayla bir tuşa bağlanır (12'den fazlası sonraki sayfaya).
pub fn ice_aktar(uyg: Vec<Uygulama>) -> Deck {
    let mut sayfalar: Vec<Sayfa> = uyg
        .chunks(TUS_SAYI)
        .map(|p| {
            let mut tuslar: Vec<Option<Tus>> = p
                .iter()
                .map(|u| Some(Tus { ad: u.ad.clone(), simge: u.simge.clone(), kisa: Eylem::Uygulama { id: u.id.clone() }, uzun: None }))
                .collect();
            tuslar.resize(TUS_SAYI, None);
            Sayfa { ad: String::new(), tuslar }
        })
        .collect();
    if sayfalar.is_empty() {
        sayfalar.push(Sayfa { ad: String::new(), tuslar: vec![None; TUS_SAYI] });
    }
    Deck { surum: 1, uygulamalar: uyg, sayfalar }
}

// ---------- doğrulama (telefondan yazılan tuş) ----------

fn temiz(s: &str, en_cok: usize) -> bool {
    s.chars().count() <= en_cok && !s.chars().any(char::is_control)
}

pub fn tus_dogrula(t: &Tus, d: &Deck) -> Result<(), &'static str> {
    if t.ad.trim().is_empty() || !temiz(&t.ad, 40) {
        return Err("ad");
    }
    if t.simge.len() > 64 || !t.simge.chars().all(|c| c.is_ascii_alphanumeric() || c == '.') {
        return Err("simge");
    }
    eylem_dogrula(&t.kisa, d, false)?;
    if let Some(u) = &t.uzun {
        eylem_dogrula(u, d, false)?;
    }
    Ok(())
}

fn eylem_dogrula(e: &Eylem, d: &Deck, ic: bool) -> Result<(), &'static str> {
    match e {
        Eylem::Uygulama { id } => d.uygulama(id).map(|_| ()).ok_or("uygulama"),
        Eylem::Ac { hedef } => {
            // dosya/exe yalnız PC'de (katalog ya da elle deck.json); protokol işleyicileri saldırı yüzeyi
            let ok = crate::kabuk::dis_url_gecerli(hedef) && temiz(hedef, 2000);
            ok.then_some(()).ok_or("hedef")
        }
        Eylem::Tus { tuslar } => tus_dizisi(tuslar).map(|_| ()).ok_or("tuslar"),
        Eylem::Metin { metin } => (!metin.is_empty() && metin.chars().count() <= METIN_EN_COK).then_some(()).ok_or("metin"),
        Eylem::Medya { islem } => MEDYA.contains(&islem.as_str()).then_some(()).ok_or("islem"),
        Eylem::Sayfa { sayfa } => (!ic && *sayfa < SAYFA_EN_COK).then_some(()).ok_or("sayfa"),
        Eylem::Bekle { ms } => (ic && *ms <= BEKLE_TOPLAM_MS).then_some(()).ok_or("bekle"),
        Eylem::Coklu { adimlar } => {
            let toplam = adimlar.iter().try_fold(0u64, |t, a| if let Eylem::Bekle { ms } = a { t.checked_add(*ms) } else { Some(t) });
            if ic || adimlar.is_empty() || adimlar.len() > ADIM_EN_COK || toplam.is_none_or(|t| t > BEKLE_TOPLAM_MS) {
                return Err("coklu");
            }
            adimlar.iter().try_for_each(|a| eylem_dogrula(a, d, true))
        }
    }
}

pub const MEDYA: [&str; 6] = ["oynat", "ileri", "geri", "ses+", "ses-", "sessiz"];

/// medya işlemi → (ses tuşu mu, kumanda_os::ses_tus / medya_tus argümanı).
pub fn medya_tusu(islem: &str) -> Option<(bool, &'static str)> {
    Some(match islem {
        "oynat" => (false, "oynat"),
        "ileri" => (false, "ileri"),
        "geri" => (false, "geri"),
        "ses+" => (true, "+"),
        "ses-" => (true, "-"),
        "sessiz" => (true, "sessiz"),
        _ => return None,
    })
}

/// Eylemin (ve adımlarının) bağlandığı uygulama kimlikleri: proxy `uygulama:<id>` iznine bakar.
pub fn uygulama_idleri(e: &Eylem) -> Vec<&str> {
    match e {
        Eylem::Uygulama { id } => vec![id.as_str()],
        Eylem::Coklu { adimlar } => adimlar.iter().flat_map(uygulama_idleri).collect(),
        _ => Vec::new(),
    }
}

// ---------- klavye girdisi (SendInput'a giden dizi) ----------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Girdi {
    Vk { vk: u16, yukari: bool, ext: bool },
    Uni { k: u16, yukari: bool },
}

/// (vk, genişletilmiş tuş mu)
fn vk(ad: &str) -> Option<(u16, bool)> {
    let a = ad.to_ascii_lowercase();
    let b = a.as_bytes();
    if b.len() == 1 && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit()) {
        return Some((b[0].to_ascii_uppercase() as u16, false));
    }
    if let Some(n) = a.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=24).contains(n)) {
        return Some((0x6F + n, false));
    }
    Some(match a.as_str() {
        "ctrl" | "control" => (0x11, false),
        "shift" => (0x10, false),
        "alt" => (0x12, false),
        "win" | "cmd" => (0x5B, true),
        "enter" => (0x0D, false),
        "tab" => (0x09, false),
        "esc" | "escape" => (0x1B, false),
        "space" => (0x20, false),
        "backspace" => (0x08, false),
        "delete" | "del" => (0x2E, true),
        "insert" | "ins" => (0x2D, true),
        "home" => (0x24, true),
        "end" => (0x23, true),
        "pgup" | "pageup" => (0x21, true),
        "pgdn" | "pagedown" => (0x22, true),
        "left" => (0x25, true),
        "up" => (0x26, true),
        "right" => (0x27, true),
        "down" => (0x28, true),
        "printscreen" | "prtsc" => (0x2C, true),
        _ => return None,
    })
}

const DEGISTIRICI: [&str; 6] = ["ctrl", "control", "shift", "alt", "win", "cmd"];

/// "ctrl+shift+esc" → basışlar sırayla, bırakışlar ters sırayla. Son tuş dışındakiler değiştirici olmalı.
pub fn tus_dizisi(s: &str) -> Option<Vec<Girdi>> {
    let p: Vec<&str> = s.split('+').map(str::trim).collect();
    if p.is_empty() || p.len() > 5 || p.iter().any(|x| x.is_empty()) {
        return None;
    }
    if !p[..p.len() - 1].iter().all(|x| DEGISTIRICI.contains(&x.to_ascii_lowercase().as_str())) {
        return None;
    }
    let v: Vec<(u16, bool)> = p.iter().map(|x| vk(x)).collect::<Option<_>>()?;
    let mut g: Vec<Girdi> = v.iter().map(|&(vk, ext)| Girdi::Vk { vk, yukari: false, ext }).collect();
    g.extend(v.iter().rev().map(|&(vk, ext)| Girdi::Vk { vk, yukari: true, ext }));
    Some(g)
}

/// KEYEVENTF_UNICODE: UTF-16 birimi başına bas/bırak (vekil çift iki birim). Satır sonu Enter.
pub fn metin_dizisi(s: &str) -> Vec<Girdi> {
    let mut g = Vec::new();
    for c in s.chars().filter(|&c| c != '\r') {
        if c == '\n' {
            g.push(Girdi::Vk { vk: 0x0D, yukari: false, ext: false });
            g.push(Girdi::Vk { vk: 0x0D, yukari: true, ext: false });
            continue;
        }
        let mut b = [0u16; 2];
        for &k in c.encode_utf16(&mut b).iter() {
            g.push(Girdi::Uni { k, yukari: false });
            g.push(Girdi::Uni { k, yukari: true });
        }
    }
    g
}

#[cfg(test)]
mod test {
    use super::*;

    const ESKI: &str = "# id|ad|simge|exe|argüman|süreç adı|one|telefon\n\
        claude|Claude|sparkle|C:\\Windows\\explorer.exe|shell:AppsFolder\\Claude_pzs8sxrjxfjjc!Claude|Claude.exe|1\n\
        # anydesk|AnyDesk|display.2|C:\\x\\AnyDesk.exe||AnyDesk.exe|\n\
        not|Not | doc |C:\\Windows\\notepad.exe|\"C:\\a b.txt\"|notepad.exe||https://ornek.com\n\
        conch|Conch|x|C:\\c.exe\n\
        kisa|Kısa|x\n\
        \n\
        obs|OBS|record.circle|%ProgramFiles%\\obs\\obs64.exe|--startreplaybuffer|Kayıt penceresi|0|\n";

    #[test]
    fn eski_dosya_kayipsiz() {
        let u = txt_coz(ESKI);
        assert_eq!(u.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["claude", "not", "obs"]);
        assert_eq!(
            u[0],
            Uygulama {
                id: "claude".into(),
                ad: "Claude".into(),
                simge: "sparkle".into(),
                exe: r"C:\Windows\explorer.exe".into(),
                arg: r"shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude".into(),
                surec: "Claude.exe".into(),
                one: true,
                telefon: "claude://".into(),
            }
        );
        assert_eq!((u[1].ad.as_str(), u[1].simge.as_str(), u[1].arg.as_str()), ("Not", "doc", "\"C:\\a b.txt\""));
        assert_eq!((u[1].one, u[1].telefon.as_str()), (false, "https://ornek.com"));
        assert_eq!((u[2].surec.as_str(), u[2].telefon.as_str()), ("Kayıt penceresi", ""));

        let d = ice_aktar(u.clone());
        assert_eq!(d.uygulamalar, u, "katalog aynen taşınır");
        assert_eq!(d.sayfalar.len(), 1);
        assert_eq!(d.sayfalar[0].tuslar.len(), TUS_SAYI);
        let t = d.sayfalar[0].tuslar[1].as_ref().unwrap();
        assert_eq!((t.ad.as_str(), &t.kisa), ("Not", &Eylem::Uygulama { id: "not".into() }));
        assert!(d.sayfalar[0].tuslar[3..].iter().all(Option::is_none));

        // diske yaz + oku: aynı
        let yol = std::env::temp_dir().join(format!("moorline-deck-test-{}.json", std::process::id()));
        yaz(&yol, &d).unwrap();
        assert_eq!(oku(&yol).as_ref(), Some(&d));
        let _ = std::fs::remove_file(&yol);
    }

    #[test]
    fn tasma_ve_bos() {
        let u: Vec<Uygulama> = (0..13).map(|i| Uygulama { id: format!("u{i}"), ad: "A".into(), exe: "x".into(), ..Default::default() }).collect();
        let d = ice_aktar(u);
        assert_eq!(d.sayfalar.len(), 2);
        assert!(d.sayfalar[1].tuslar[0].is_some() && d.sayfalar[1].tuslar[1].is_none());
        assert_eq!(ice_aktar(Vec::new()).sayfalar.len(), 1);
    }

    #[test]
    fn sema() {
        let j = r#"{"surum":1,"uygulamalar":[{"id":"obs","ad":"OBS","simge":"record.circle","exe":"C:\\obs.exe"}],
            "sayfalar":[{"tuslar":[
              {"ad":"OBS","simge":"record.circle","kisa":{"tur":"uygulama","id":"obs"},"uzun":{"tur":"tus","tuslar":"ctrl+shift+r"}},
              null,
              {"ad":"Selam","simge":"text.bubble","kisa":{"tur":"coklu","adimlar":[{"tur":"tus","tuslar":"win+r"},{"tur":"bekle","ms":300},{"tur":"metin","metin":"notepad\n"}]}},
              {"ad":"2","simge":"chevron.right","kisa":{"tur":"sayfa","sayfa":1}}]}]}"#;
        let mut d: Deck = serde_json::from_str(j).unwrap();
        d.duzelt();
        assert_eq!(d.sayfalar[0].tuslar.len(), TUS_SAYI);
        let t = d.sayfalar[0].tuslar[0].clone().unwrap();
        assert_eq!(t.uzun, Some(Eylem::Tus { tuslar: "ctrl+shift+r".into() }));
        assert!(tus_dogrula(&t, &d).is_ok());
        assert!(tus_dogrula(d.sayfalar[0].tuslar[2].as_ref().unwrap(), &d).is_ok());
        // gidiş-dönüş
        let geri: Deck = serde_json::from_value(json!(d)).unwrap();
        assert_eq!(geri, d);
        // telefona exe gitmez
        let tel = d.telefona();
        assert!(tel["uygulamalar"][0].get("exe").is_none() && tel["uygulamalar"][0]["ad"] == "OBS");
        assert_eq!(uygulama_idleri(&t.kisa), ["obs"]);
    }

    #[test]
    fn dogrulama() {
        let d = ice_aktar(vec![Uygulama { id: "obs".into(), ad: "OBS".into(), exe: "x".into(), ..Default::default() }]);
        let t = |kisa: Eylem| Tus { ad: "A".into(), simge: "star".into(), kisa, uzun: None };
        let ok = |e: Eylem| tus_dogrula(&t(e), &d).is_ok();
        assert!(ok(Eylem::Ac { hedef: "https://ornek.com/a?b=1".into() }));
        assert!(!ok(Eylem::Ac { hedef: r"C:\Windows\System32\cmd.exe".into() }), "telefondan exe yok");
        assert!(!ok(Eylem::Ac { hedef: "ms-settings:".into() }));
        for h in ["https://a.com/\\x", "https://a.com/,/select", "https://a.com/<x>", "https://a.com/\"", "https://a b"] {
            assert!(!ok(Eylem::Ac { hedef: h.into() }), "{h}");
        }
        assert!(!ok(Eylem::Uygulama { id: "yok".into() }));
        assert!(!ok(Eylem::Tus { tuslar: "ctrl+q+w".into() }));
        assert!(!ok(Eylem::Medya { islem: "x".into() }));
        assert!(!ok(Eylem::Metin { metin: "x".repeat(501) }));
        assert!(!ok(Eylem::Bekle { ms: 10 }), "bekle tek başına olmaz");
        let coklu = |a: Vec<Eylem>| Eylem::Coklu { adimlar: a };
        assert!(ok(coklu(vec![Eylem::Bekle { ms: 5000 }, Eylem::Medya { islem: "oynat".into() }])));
        assert!(!ok(coklu(vec![Eylem::Bekle { ms: 6000 }, Eylem::Bekle { ms: 6000 }])), "toplam bekleme sınırı");
        assert!(!ok(coklu(vec![Eylem::Bekle { ms: u64::MAX }, Eylem::Bekle { ms: 1 }])), "taşma panik değil red");
        assert!(!ok(coklu(vec![Eylem::Sayfa { sayfa: 0 }])));
        assert!(!ok(coklu(vec![coklu(vec![Eylem::Metin { metin: "a".into() }])])), "iç içe yok");
        assert!(!ok(coklu(vec![Eylem::Metin { metin: "a".into() }; 11])));
        assert!(tus_dogrula(&Tus { ad: "a\nb".into(), ..t(Eylem::Medya { islem: "geri".into() }) }, &d).is_err());
        assert!(tus_dogrula(&Tus { simge: "a b".into(), ..t(Eylem::Medya { islem: "geri".into() }) }, &d).is_err());
    }

    #[test]
    fn tus_koy_sayfa() {
        let mut d = ice_aktar(Vec::new());
        let t = Tus { ad: "A".into(), simge: "star".into(), kisa: Eylem::Medya { islem: "oynat".into() }, uzun: None };
        assert_eq!(d.tus_koy(0, 12, Some(t.clone())), Err("konum"));
        assert_eq!(d.tus_koy(2, 0, Some(t.clone())), Err("konum"));
        d.tus_koy(1, 11, Some(t.clone())).unwrap();
        assert_eq!(d.sayfalar.len(), 2);
        d.tus_koy(1, 11, None).unwrap();
        assert_eq!(d.sayfalar.len(), 1, "sondaki boş sayfa düşer");
        d.tus_koy(0, 0, None).unwrap();
        assert_eq!(d.sayfalar.len(), 1, "ilk sayfa kalır");
    }

    #[test]
    fn medya_esleme() {
        for m in MEDYA {
            let (ses, k) = medya_tusu(m).unwrap();
            let gecerli: &[&str] = if ses { &["+", "-", "sessiz"] } else { &["oynat", "ileri", "geri"] };
            assert!(gecerli.contains(&k), "{m}");
        }
        assert_eq!(medya_tusu("sessiz"), Some((true, "sessiz")));
        assert!(medya_tusu("x").is_none());
    }

    #[test]
    fn helm_yeni_uygulama_tusa_duser() {
        let u = |id: &str| Uygulama { id: id.into(), ad: id.into(), exe: "x".into(), ..Default::default() };
        let mut d = ice_aktar((0..12).map(|i| u(&format!("u{i}"))).collect());
        d.sayfalar[0].tuslar[3] = None; // kullanıcı bir tuşu silmiş
        let mut yeni: Vec<Uygulama> = d.uygulamalar[1..].to_vec(); // u0 silindi
        yeni.extend([u("a"), u("b")]);
        d.katalog_guncelle(yeni.clone());
        assert_eq!(d.uygulamalar, yeni);
        assert_eq!(d.sayfalar[0].tuslar[3].as_ref().unwrap().kisa, Eylem::Uygulama { id: "a".into() });
        assert_eq!(d.sayfalar.len(), 2);
        assert_eq!(d.sayfalar[1].tuslar[0].as_ref().unwrap().kisa, Eylem::Uygulama { id: "b".into() });
        assert_eq!(d.sayfalar[0].tuslar[0].as_ref().unwrap().kisa, Eylem::Uygulama { id: "u0".into() }, "silinen uygulamanın tuşu kalır");
        d.katalog_guncelle(yeni.clone());
        assert_eq!(d.sayfalar.len(), 2, "var olan uygulama yeniden eklenmez");
    }

    #[test]
    fn klavye() {
        use Girdi::Vk;
        assert_eq!(
            tus_dizisi("Ctrl+Shift+Esc").unwrap(),
            [
                Vk { vk: 0x11, yukari: false, ext: false },
                Vk { vk: 0x10, yukari: false, ext: false },
                Vk { vk: 0x1B, yukari: false, ext: false },
                Vk { vk: 0x1B, yukari: true, ext: false },
                Vk { vk: 0x10, yukari: true, ext: false },
                Vk { vk: 0x11, yukari: true, ext: false },
            ]
        );
        assert_eq!(tus_dizisi("win+d").unwrap()[0], Vk { vk: 0x5B, yukari: false, ext: true });
        assert_eq!(tus_dizisi("alt+f4").unwrap()[1], Vk { vk: 0x73, yukari: false, ext: false });
        assert_eq!(tus_dizisi("ctrl+right").unwrap()[1], Vk { vk: 0x27, yukari: false, ext: true });
        assert_eq!(tus_dizisi("f13").unwrap().len(), 2);
        for k in ["", "ctrl+", "a+ctrl", "f25", "ctrl+çx", "a+b", "ctrl+alt+shift+win+cmd+a"] {
            assert!(tus_dizisi(k).is_none(), "{k}");
        }
        let m = metin_dizisi("aş😀\r\n");
        assert_eq!(m.len(), 2 + 2 + 4 + 2, "emoji iki UTF-16 birimi, CR atlanır");
        assert_eq!(m[2], Girdi::Uni { k: 'ş' as u16, yukari: false });
        assert_eq!(m[8], Vk { vk: 0x0D, yukari: false, ext: false });
    }
}
