//! Göz veri sözleşmesi: <VERI> altındaki dosyalar ve alan adları (eski Python sürümüyle aynı biçim).
use crate::kabuk::VERI;
use serde_json::{Map, Value, json};
use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

pub static KILIT: Mutex<()> = Mutex::new(());
pub static PROFIL_KILIT: Mutex<()> = Mutex::new(());
pub static PARTI_KILIT: Mutex<()> = Mutex::new(());
pub fn re(s: &str) -> regex::Regex {
    regex::Regex::new(s).expect("sabit desen")
}
pub fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
pub fn metin(p: impl AsRef<Path>) -> String {
    fs::read_to_string(p)
        .unwrap_or_default()
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}
pub fn oku(p: impl AsRef<Path>) -> Value {
    serde_json::from_str(&metin(p)).unwrap_or(Value::Null)
}
pub fn dizinler(p: impl AsRef<Path>) -> Vec<PathBuf> {
    let mut l: Vec<_> = fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    l.sort();
    l
}
pub fn dosyalar(p: impl AsRef<Path>, uz: &str) -> Vec<PathBuf> {
    let mut l: Vec<_> = fs::read_dir(p)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == uz))
        .collect();
    l.sort();
    l
}
pub fn atomik(p: impl AsRef<Path>, b: impl AsRef<[u8]>) -> io::Result<()> {
    let p = p.as_ref();
    let t = p.with_file_name(format!(
        "{}.tmp",
        p.file_name().unwrap_or_default().to_string_lossy()
    ));
    let b = b.as_ref();
    let text = std::str::from_utf8(b).ok().map(|s| s.replace("\n", "\r\n"));
    fs::write(&t, text.as_ref().map_or(b, |s| s.as_bytes()))?;
    fs::rename(t, p)
}
pub fn yaz(p: impl AsRef<Path>, v: &Value) -> io::Result<()> {
    let mut b = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(
        &mut b,
        serde_json::ser::PrettyFormatter::with_indent(b" "),
    );
    serde::Serialize::serialize(v, &mut ser).map_err(io::Error::other)?;
    atomik(p, b)
}
pub fn kisalt(m: &str, n: usize) -> String {
    let m = m.split_whitespace().collect::<Vec<_>>().join(" ");
    if m.chars().count() <= n {
        return m;
    }
    let k: String = m.chars().take(n).collect();
    if let Some(i) = [". ", "! ", "? ", ".)"]
        .iter()
        .filter_map(|p| k.rfind(p))
        .max()
        .filter(|i| k[..*i].chars().count() > n / 3)
    {
        return k[..i + 1].into();
    }
    let k = k
        .rsplit_once(' ')
        .map_or_else(
            || {
                let n = k.char_indices().last().map(|p| p.0).unwrap_or(0);
                &k[..n]
            },
            |p| p.0,
        )
        .trim_end_matches([',', ';', ':']);
    format!(
        "{k}{}",
        if k.ends_with(['.', '!', '?']) {
            ""
        } else {
            "…"
        }
    )
}
pub fn link(m: &str) -> Option<String> {
    re(r"https?://\S+")
        .find(m)
        .map(|m| m.as_str().trim_end_matches([')', '.', ',']).to_string())
}
pub fn istek(m: &str) -> String {
    re(r"https?://\S+")
        .replace_all(m, " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(500)
        .collect()
}
pub fn link_anahtari(u: &str) -> String {
    let Ok(u) = url::Url::parse(u) else {
        return String::new();
    };
    let host = u.host_str().unwrap_or("").to_lowercase();
    let host = host.trim_start_matches("www.").trim_start_matches("m.");
    format!(
        "{host}{}{}",
        u.path().trim_end_matches('/'),
        u.query_pairs()
            .find(|(k, _)| k == "v")
            .map(|(_, v)| format!("?v={v}"))
            .unwrap_or_default()
    )
}
pub fn notu_coz(m: &str) -> Value {
    let etiketler = [
        ("ne anlatıyor", "konu"),
        ("senin notun", "istek"),
        ("tek somut", "fikir"),
        ("işimize", "yarar"),
        ("anlatım", "anlatim"),
        ("başlık", "baslik"),
        ("görsel", "gorsel"),
        ("biçim", "bicim"),
        ("neden", "neden"),
        ("somut", "fikir"),
        ("bizim", "fikir"),
        ("doğru", "dogru"),
        ("kanca", "kanca"),
        ("ne", "ne"),
    ];
    let bold = re(r"^\s*[-*]?\s*\*\*(.+?):?\*\*:?\s*(.*)");
    let h = re(r"^#{1,3}\s+(.+?):?\s*()$");
    let mut b = Map::new();
    let mut anahtar: Option<&str> = None;
    for satir in m.lines() {
        if let Some(c) = bold.captures(satir).or_else(|| h.captures(satir)) {
            let ad = c[1]
                .trim()
                .replace('İ', "i")
                .replace('I', "ı")
                .to_lowercase();
            anahtar = etiketler
                .iter()
                .find(|(k, _)| ad.starts_with(k))
                .map(|(_, v)| *v);
            if let Some(k) = anahtar {
                b.insert(k.into(), json!(c[2].trim()));
            }
        } else if let Some(k) = anahtar.filter(|_| !satir.trim().is_empty()) {
            b.insert(
                k.into(),
                json!(
                    format!(
                        "{} {}",
                        b.get(k).and_then(Value::as_str).unwrap_or(""),
                        satir.trim()
                    )
                    .trim()
                ),
            );
        }
    }
    Value::Object(b)
}
pub fn tur_adi(k: &Value) -> String {
    if !s(&k["sayfa"]).is_empty() {
        return s(&k["sayfa"]).into();
    }
    match s(&k["tur"]) {
        "foto" => return "Foto".into(),
        "video" => return "Video".into(),
        _ => {}
    }
    for (p, t) in [
        ("/reel", "Reel"),
        ("/shorts", "Short"),
        ("tiktok.", "TikTok"),
        ("/p/", "Gönderi"),
    ] {
        if s(&k["url"]).contains(p) {
            return t.into();
        }
    }
    "Video".into()
}
pub fn kanal(k: &Value, b: &Value) -> String {
    for a in ["uploader", "channel"] {
        if !s(&b[a]).is_empty() {
            return s(&b[a]).into();
        }
    }
    if let Some(a) = s(&b["title"]).strip_prefix("Video by ") {
        return a.into();
    }
    if let Ok(u) = url::Url::parse(s(&k["url"])) {
        return u.host_str().unwrap_or("").trim_start_matches("www.").into();
    }
    if k["tur"] == "foto" {
        "Fotoğraf".into()
    } else {
        "Video".into()
    }
}
pub fn incelemeler() -> Value {
    incelemeler_kok(&VERI)
}
pub fn incelemeler_kok(kok: &Path) -> Value {
    let mut l = Vec::new();
    for d in dizinler(kok.join("ilham")).into_iter().rev() {
        if !d.join("not.md").exists() {
            continue;
        }
        let (k, b) = (oku(d.join("kaynak.json")), oku(d.join("bilgi.json")));
        if (d.join("kaynak.json").exists() && k.is_null())
            || (d.join("bilgi.json").exists() && b.is_null())
        {
            continue;
        }
        let m = metin(d.join("not.md"));
        let mut bolum = notu_coz(&m);
        if s(&bolum["baslik"]).is_empty() {
            let ne = [s(&bolum["ne"]), s(&bolum["konu"]), "İnceleme"]
                .into_iter()
                .find(|s| !s.is_empty())
                .unwrap();
            bolum["baslik"] = json!(
                ne.split([',', '.', ';', ':', '—', '('])
                    .next()
                    .unwrap_or("")
                    .trim()
                    .chars()
                    .take(60)
                    .collect::<String>()
            );
        }
        let id = d.file_name().unwrap().to_string_lossy();
        let Ok(t) = chrono::NaiveDateTime::parse_from_str(&id, "%Y%m%d-%H%M%S") else {
            continue;
        };
        let kare = dosyalar(&d, "jpg")
            .iter()
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("kare"))
            .count();
        let sorular = oku(d.join("sorular.json"));
        l.push(json!({"id":id,"tarih":t.format("%Y-%m-%dT%H:%M:%S").to_string(),"tur":tur_adi(&k),"kanal":kanal(&k,&b),"baslik":bolum["baslik"],"url":k["url"],"oge":k["oge"],"kare":kare,"bolum":bolum,"not":m,"hafif":k["hafif"].as_bool().unwrap_or(false),"uzun":k["uzun"].as_bool().unwrap_or(false),"etiketler":k["etiketler"].as_array().cloned().unwrap_or_default(),"dogrulaniyor":k["dogrulaniyor"].as_bool().unwrap_or(false),"geri":k["geri"].as_str().unwrap_or(""),"gizli":k["gizli"].as_bool().unwrap_or(false),"yeni":k["goruldu"]==false,"kaynak":k["kaynak"].as_str().filter(|s|!s.is_empty()).unwrap_or("telefon"),"parti":k["parti"],"sorular":sorular.as_array().cloned().unwrap_or_default()}));
    }
    json!(l)
}
pub fn profil() -> Value {
    profil_kok(&VERI)
}
pub fn profil_kok(kok: &Path) -> Value {
    let m = metin(kok.join("profil.md"));
    let mut orun = vec![];
    let mut gon = vec![];
    let mut bolum = String::new();
    for l in m.lines() {
        if let Some(b) = l.strip_prefix("## ") {
            bolum = b.trim().to_lowercase();
        } else if let Some(t) = l.strip_prefix("- ") {
            if bolum == "örüntüler" {
                let n = re(r"\((\d+)\s*gönderi")
                    .captures(l)
                    .and_then(|c| c[1].parse::<usize>().ok())
                    .unwrap_or(1);
                let ad = re(r"\s+—\s+|\s+\(").split(t).next().unwrap_or("").trim();
                orun.push(json!({"ad":ad,"sayi":n,"ayrinti":t.trim()}));
            } else if bolum == "gönderilenler" {
                let p: Vec<_> = t.split('·').map(str::trim).collect();
                let ne = if p.len() > 2 {
                    p[1..p.len() - 1].join(" · ")
                } else {
                    String::new()
                };
                gon.push(json!({"tarih":p[0],"ne":if ne.is_empty(){p[0]}else{&ne},"id":if p.len()>2{p[p.len()-1]}else{""}}));
            }
        }
    }
    let l = incelemeler_kok(kok);
    let mut say: Vec<(String, usize)> = vec![];
    for i in l.as_array().unwrap() {
        if i["gizli"] == true {
            continue;
        }
        let ad = s(&i["kanal"]);
        if let Some(x) = say.iter_mut().find(|x| x.0 == ad) {
            x.1 += 1
        } else {
            say.push((ad.into(), 1))
        }
    }
    say.sort_by(|a, b| b.1.cmp(&a.1));
    gon.reverse();
    json!({"toplam":l.as_array().unwrap().len(),"oruntuler":orun,"kanallar":say.into_iter().take(5).map(|(ad,n)|json!({"ad":ad,"sayi":n})).collect::<Vec<_>>(),"gonderilenler":gon,"metin":m})
}
pub fn isler() -> Value {
    isler_kok(&VERI)
}
pub fn isler_kok(kok: &Path) -> Value {
    let r = re(
        r"^- \[( |x)\] (\d{4}-\d{2}-\d{2}) · (.*?)(?: · \[inceleme\]\(ilham/(\d{8}-\d{6})/not\.md\))? <!-- (\w+) -->$",
    );
    let mut l = vec![];
    let mut proje = Value::Null;
    for satir in metin(kok.join("isler.md")).lines() {
        if let Some(p) = satir.strip_prefix("## ") {
            proje = json!(p.trim())
        } else if let Some(c) = r.captures(satir.trim()) {
            l.push(json!({"id":&c[5],"proje":proje,"tarih":&c[2],"metin":&c[3],"inceleme":c.get(4).map_or("",|m|m.as_str()),"yapildi":&c[1]=="x"}));
        }
    }
    json!(l)
}
pub fn hatalar() -> Value {
    let mut l = oku(VERI.join("hatalar.json"))
        .as_array()
        .cloned()
        .unwrap_or_default();
    for h in &mut l {
        h["eylem"] = json!(match s(&h["sebep"]) {
            "erişilemez" => crate::kabuk::m("Erişilemez: gönderi silinmiş ya da gizli", "Unavailable: post was deleted or is private"),
            "giriş istiyor" => crate::kabuk::m("Giriş istiyor: ekran görüntüsünü fotoğraf olarak gönder", "Needs login: send a screenshot as a photo"),
            "desteklenmiyor" => crate::kabuk::m("Desteklenmiyor: ekran görüntüsünü fotoğraf olarak gönder", "Not supported: send a screenshot as a photo"),
            s => s,
        });
    }
    json!(l)
}
pub fn ozet() -> Value {
    match dosyalar(VERI.join("ozet"), "md").last() {
        Some(p) => json!({"tarih":p.file_stem().unwrap().to_string_lossy(),"metin":metin(p)}),
        None => json!({}),
    }
}
pub fn kisi() -> Value {
    let mut a = json!({"ad":"","projeler":["Genel"],"dil":"tr","ai_saglayici":"","aylik_tavan_dolar":0,"git_esitle":false,"aktar_klasoru":""});
    for (k, v) in crate::kabuk::ayar_oku() {
        if a.get(&k).is_some() {
            a[&k] = v
        }
    }
    if !["anthropic", "codex", "kapali"].contains(&s(&a["ai_saglayici"])) {
        a["ai_saglayici"] = json!(if !crate::ai::api_anahtari().is_empty() {
            "anthropic"
        } else if crate::ai::codex_var() {
            "codex"
        } else {
            "kapali"
        });
    }
    let p: Vec<_> = a["projeler"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(String::from)
        .collect();
    a["projeler"] = if p.is_empty() {
        json!(["Genel"])
    } else {
        json!(p)
    };
    a
}
pub fn kim() -> String {
    kisi()["ad"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("kullanıcı")
        .into()
}
pub fn dil() -> &'static str {
    if kisi()["dil"] == "en" {
        "English"
    } else {
        "Türkçe"
    }
}
pub fn oruntuler() -> String {
    let m = metin(VERI.join("profil.md"));
    m.split_once("## Örüntüler")
        .map(|(_, s)| s.split("\n## ").next().unwrap_or("").trim().into())
        .unwrap_or_default()
}
pub fn inceleme_maliyeti(d: &Path) -> f64 {
    let k = oku(d.join("kaynak.json"));
    if k.get("maliyet").is_some() {
        k["maliyet"]["toplam"].as_f64().unwrap_or(0.)
    } else {
        oku(d.join("kullanim.json"))["dolar"].as_f64().unwrap_or(0.)
    }
}
pub fn ilham_sayimi() -> (usize, f64) {
    let ay = chrono::Local::now().format("%Y%m").to_string();
    let (mut n, mut para) = (0, 0.);
    for d in dizinler(VERI.join("ilham")) {
        if !d.join("not.md").exists() {
            continue;
        }
        let k = oku(d.join("kaynak.json"));
        if k["goruldu"] == false && k["gizli"] != true {
            n += 1
        }
        if d.file_name().unwrap().to_string_lossy().starts_with(&ay) {
            para += inceleme_maliyeti(&d)
        }
    }
    (n, yuvarla(para))
}
pub fn yuvarla(x: f64) -> f64 {
    (x * 10000.).round() / 10000.
}
pub fn gecerli_id(id: &str) -> bool {
    re(r"^\d{8}-\d{6}$").is_match(id) && VERI.join("ilham").join(id).join("not.md").is_file()
}

pub struct Cevap {
    pub kod: u16,
    pub tip: &'static str,
    pub govde: Vec<u8>,
}
pub fn json_cevap(kod: u16, v: Value) -> Cevap {
    Cevap {
        kod,
        tip: "application/json; charset=utf-8",
        govde: v.to_string().into_bytes(),
    }
}
pub fn http_get(yol: &str) -> Option<Cevap> {
    Some(match yol {
        // uygulama_surum: telefon ana.alt sürümünü kendisininkiyle karşılaştırır; alan yoksa PC eski demektir
        "/durum" => json_cevap(200, json!({"ad":crate::sunucu::ad(),"uygulama_surum":env!("CARGO_PKG_VERSION")})),
        "/canli" => json_cevap(200, canli()),
        "/incelemeler" => json_cevap(
            200,
            json!({"incelemeler":incelemeler().as_array().unwrap().iter().filter(|i|i["gizli"]!=true).collect::<Vec<_>>(),"hatalar":hatalar()}),
        ),
        "/profil" => json_cevap(200, profil()),
        "/isler" => json_cevap(200, json!({"projeler":kisi()["projeler"],"isler":isler()})),
        "/ozet" => json_cevap(200, ozet()),
        _ if yol.starts_with("/kare/") => {
            let r = re(r"^/kare/(\d{8}-\d{6})/([1-9]|10)$");
            if let Some(c) = r.captures(yol) {
                match fs::read(
                    VERI.join("ilham")
                        .join(&c[1])
                        .join(format!("kare{}.jpg", &c[2])),
                ) {
                    Ok(b) => Cevap {
                        kod: 200,
                        tip: "image/jpeg",
                        govde: b,
                    },
                    Err(_) => json_cevap(404, json!({"ok":false})),
                }
            } else {
                json_cevap(404, json!({"ok":false}))
            }
        }
        _ => return None,
    })
}

fn parti_oku_kilitsiz() -> Vec<Value> {
    let p = VERI.join("partiler.json");
    let t = metin(&p);
    if t.is_empty() && !p.exists() {
        return vec![];
    }
    let Ok(Value::Array(l)) = serde_json::from_str::<Value>(&t) else {
        let _ = fs::rename(&p, VERI.join("partiler.bozuk.json"));
        return vec![];
    };
    let (mut iyi, mut bozuk) = (vec![], vec![]);
    for p in l {
        if p["id"].is_string()
            && p["son"].is_number()
            && p["basla"].is_number()
            && p["ogeler"].as_array().is_some_and(|l| {
                l.iter().all(|x| {
                    x["oid"].is_string() && x["durum"].is_string() && x["kaynak"].is_string()
                })
            })
        {
            iyi.push(p)
        } else {
            bozuk.push(p)
        }
    }
    if !bozuk.is_empty() {
        let _ = yaz(VERI.join("partiler.bozuk.json"), &json!(bozuk));
        let _ = yaz(p, &json!(iyi));
    }
    iyi
}
pub fn partiler_oku() -> Vec<Value> {
    let _k = PARTI_KILIT.lock().unwrap();
    parti_oku_kilitsiz()
}
pub fn son_parti(l: &[Value]) -> Option<&Value> {
    l.iter()
        .enumerate()
        .max_by(|(ia, a), (ib, b)| {
            a["son"]
                .as_f64()
                .unwrap_or(0.)
                .total_cmp(&b["son"].as_f64().unwrap_or(0.))
                .then(ia.cmp(ib))
        })
        .map(|(_, p)| p)
}
pub fn parti_hesapla(p: &mut Value, t: f64, ort: f64, maliyet: bool) {
    let o = p["ogeler"].as_array().cloned().unwrap_or_default();
    let n = |ds: &[&str]| o.iter().filter(|x| ds.contains(&s(&x["durum"]))).count();
    p["say"] = json!({"geldi":n(&["geldi","bekliyor"]),"isleniyor":n(&["indiriliyor","dinleniyor","inceleniyor"]),"hazir":n(&["hazir"]),"tekrar":n(&["tekrar"]),"hata":n(&["hata"]),"iptal":n(&["iptal"])});
    let xt = p["x_toplam"].as_u64().unwrap_or(0) as usize;
    p["toplam"] = json!(xt.max(o.len()));
    let mut ks: Vec<_> = o.iter().map(|x| s(&x["kaynak"])).collect();
    ks.sort();
    ks.dedup();
    let kay = if ks.len() == 1 {
        ks[0]
    } else if !ks.is_empty() {
        "karisik"
    } else {
        p["kaynak"].as_str().unwrap_or("pc")
    }
    .to_string();
    p["kaynak"] = json!(kay);
    let aktif = n(&["geldi", "indiriliyor", "dinleniyor", "inceleniyor"]);
    let bitti = aktif == 0 && (o.len() >= xt || t - p["son"].as_f64().unwrap_or(0.) > 60.);
    p["bitti"] = json!(bitti);
    let kalan = aktif + xt.saturating_sub(o.len());
    p["kalan_sn"] = if bitti || kalan == 0 {
        Value::Null
    } else {
        json!((kalan as f64 * ort / (3.min(kalan).max(1)) as f64) as u64)
    };
    if maliyet {
        p["maliyet"] = json!(yuvarla(
            o.iter()
                .filter(|x| x["durum"] == "hazir" && !s(&x["inceleme"]).is_empty())
                .map(|x| inceleme_maliyeti(&VERI.join("ilham").join(s(&x["inceleme"]))))
                .sum()
        ));
    }
}
pub fn parti_islem(f: impl FnOnce(&mut Vec<Value>, f64)) -> Vec<Value> {
    let ort = {
        let d = crate::goz_is::D.lock().unwrap();
        if d.sureler.is_empty() {
            90.
        } else {
            d.sureler.iter().sum::<f64>() / d.sureler.len() as f64
        }
    };
    let mut biten = vec![];
    let l = {
        let _k = PARTI_KILIT.lock().unwrap();
        let mut l = parti_oku_kilitsiz();
        let once = json!(l);
        let t = crate::goz_is::simdi();
        f(&mut l, t);
        let n = l.len();
        for (i, p) in l.iter_mut().enumerate() {
            parti_hesapla(p, t, ort, i + 2 >= n);
            if p["bitti"] == true && p["bildirildi"] != true {
                p["bildirildi"] = json!(true);
                biten.push(p.clone());
            }
        }
        if l.len() > 30 {
            l.drain(..l.len() - 30);
        }
        if json!(l) != once {
            if let Err(e) = yaz(VERI.join("partiler.json"), &json!(l)) {
                crate::kayit(&format!("parti: {e}"));
                return parti_oku_kilitsiz();
            }
        }
        l
    };
    crate::goz_baslik(son_parti(&l));
    if let Some(p) = son_parti(&l).filter(|p| p["bitti"] != true && p["bildirildi"] != true && p["toplam"].as_u64().unwrap_or(0) > 1) {
        let (biten, toplam) = (["hazir", "tekrar", "hata"].iter().map(|k| p["say"][*k].as_u64().unwrap_or(0)).sum::<u64>(), p["toplam"].as_u64().unwrap_or(1));
        crate::toast::ilerleme(&parti_etiket(&p["id"]), "Göz", &format!("{biten}/{toplam}"), biten as f64 / toplam as f64);
    }
    for p in biten {
        let say = &p["say"];
        let mut m = vec![];
        for (k, etiket) in [
            ("hazir", crate::kabuk::m("gönderi hazır", "posts ready")),
            ("tekrar", crate::kabuk::m("tekrar", "retrying")),
            ("hata", crate::kabuk::m("hata", "failed")),
        ] {
            let n = say[k].as_u64().unwrap_or(0);
            if n > 0 {
                m.push(format!("{n} {etiket}"));
            }
        }
        if !m.is_empty() && p["ogeler"].as_array().is_some_and(|o| o.iter().any(|x| x["kaynak"] == "telefon")) {
            crate::telefon::kuyruga("inceleme", crate::kabuk::m("İnceleme bitti", "Review finished"), &m.join(" · "));
        }
        let etiket = format!("goz-{}", s(&p["id"]));
        if !m.is_empty() {
            // Pencere öne değilse goz_bildir'in toast'ı ilerleme toast'ının yerine geçer.
            crate::toast::etiketle(&etiket, || crate::goz_bildir(
                &m.join(" · "),
                if say["hata"].as_u64().unwrap_or(0) > 0 && say["hazir"] == 0 {
                    "hata"
                } else {
                    "hazir"
                },
            ));
        }
        crate::toast::kaldir(&etiket); // sonuç toast'ı gelmediyse (pencere öndeyse)
    }
    l
}
pub fn parti_kaydet(
    oid: &str,
    tur: &str,
    ad: &str,
    kaynak: &str,
    pid: &str,
    toplam: usize,
) -> String {
    let mut sonuc = String::new();
    parti_islem(|l, t| {
        if let Some(p) = l.iter().find(|p| {
            p["ogeler"]
                .as_array()
                .unwrap()
                .iter()
                .any(|x| x["oid"] == oid)
        }) {
            sonuc = s(&p["id"]).into();
            return;
        }
        let i = if !pid.is_empty() {
            l.iter().position(|p| p["id"] == pid)
        } else {
            son_parti(l)
                .filter(|p| t - p["son"].as_f64().unwrap_or(0.) <= 30.)
                .and_then(|p| l.iter().position(|x| x["id"] == p["id"]))
        };
        let i = match i {
            Some(i) => i,
            None => {
                l.push(json!({"id":if pid.is_empty(){crate::sunucu::yeni_id()}else{pid.into()},"basla":t,"son":t,"toplam":0,"kaynak":kaynak,"bitti":false,"ogeler":[],"say":{},"kalan_sn":null,"maliyet":0.0}));
                l.len() - 1
            }
        };
        let p = &mut l[i];
        p["ogeler"].as_array_mut().unwrap().push(json!({"oid":oid,"tur":tur,"ad":ad,"kaynak":kaynak,"durum":"geldi","inceleme":null,"sebep":""}));
        p["son"] = json!(t);
        p["x_toplam"] = json!(p["x_toplam"].as_u64().unwrap_or(0).max(toplam as u64));
        p["bildirildi"] = json!(false);
        sonuc = s(&p["id"]).into();
    });
    sonuc
}
pub fn parti_durum(oid: &str, durum: &str, inceleme: Option<&str>, sebep: &str) {
    parti_islem(|l, _| {
        for p in l.iter_mut().rev() {
            for x in p["ogeler"].as_array_mut().unwrap() {
                if x["oid"] == oid {
                    x["durum"] = json!(durum);
                    x["sebep"] = json!(sebep);
                    if let Some(i) = inceleme {
                        x["inceleme"] = json!(i)
                    }
                    if ["hazir", "hata"].contains(&durum) {
                        p["bildirildi"] = json!(false) // bekleyen öğe partiyi bitirip bildirtmiş olabilir: asıl sonuç da bildirilir
                    }
                    return;
                }
            }
        }
    });
}
pub fn parti_toparla() {
    parti_islem(|l, _| {
        for p in l {
            for x in p["ogeler"].as_array_mut().unwrap() {
                if [
                    "geldi",
                    "indiriliyor",
                    "dinleniyor",
                    "inceleniyor",
                    "bekliyor",
                ]
                .contains(&s(&x["durum"]))
                {
                    x["durum"] = json!(if VERI
                        .join("gelen")
                        .join(s(&x["oid"]))
                        .join("meta.json")
                        .exists()
                    {
                        "geldi"
                    } else {
                        "iptal"
                    });
                }
            }
            p["bildirildi"] = json!(
                !p["ogeler"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|x| x["durum"] == "geldi")
            );
        }
    });
}
pub fn hata_kaydet(meta: &Value, d: &Path, sebep: &str) -> io::Result<()> {
    let _k = KILIT.lock().unwrap();
    let mut l = hatalar().as_array().cloned().unwrap_or_default();
    l.retain(|h| h["id"] != meta["id"]);
    l.insert(0,json!({"id":meta["id"],"oge":meta["oge"].as_str().unwrap_or(s(&meta["id"])),"url":if meta["tur"]=="link"{link(&metin(d.join("veri"))).unwrap_or_default()}else{String::new()},"dosya":meta["tur"]!="link","sebep":sebep,"tarih":chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()}));
    l.truncate(50);
    yaz(VERI.join("hatalar.json"), &json!(l))
}

pub fn kaynak_guncelle(d: &Path, alan: Value) -> Result<(), String> {
    let _k = KILIT.lock().unwrap();
    let mut k = oku(d.join("kaynak.json"));
    if !k.is_object() {
        k = json!({})
    }
    for (a, v) in alan.as_object().unwrap() {
        if v.is_null() {
            k.as_object_mut().unwrap().shift_remove(a);
        } else {
            k[a] = v.clone()
        }
    }
    yaz(d.join("kaynak.json"), &k).map_err(|e| e.to_string())
}
pub fn toplam_guncelle(d: &Path, ana: Option<f64>, soru: f64) -> Result<(), String> {
    let _k = KILIT.lock().unwrap();
    let mut k = oku(d.join("kaynak.json"));
    if !k.is_object() {
        k = json!({})
    }
    let m = &k["maliyet"];
    let once = m["soru"].as_f64().unwrap_or(0.);
    let ana = ana.unwrap_or_else(|| {
        m["ana"]
            .as_f64()
            .unwrap_or(m["toplam"].as_f64().unwrap_or(0.) - once)
    });
    let soru = yuvarla(once + soru);
    k["maliyet"] = json!({"ana":ana,"soru":soru,"toplam":yuvarla(ana+soru)});
    yaz(d.join("kaynak.json"), &k).map_err(|e| e.to_string())
}
pub fn profil_basligi() -> String {
    format!(
        "# {} — zevk profili\n\n## Örüntüler\n\n## Gönderilenler\n",
        kim()
    )
}
pub fn profilden_cikar(id: &str) -> Result<(), String> {
    let p = VERI.join("profil.md");
    if !p.exists() {
        return Ok(());
    }
    atomik(
        &p,
        metin(&p)
            .split_inclusive('\n')
            .filter(|l| !(l.starts_with("- ") && l.trim_end().ends_with(id)))
            .collect::<String>(),
    )
    .map_err(|e| e.to_string())
}
pub fn gonderilen_ekle(id: &str, kanal: &str, ne: &str) -> Result<(), String> {
    let p = VERI.join("profil.md");
    let m = if p.exists() {
        metin(&p)
    } else {
        profil_basligi()
    };
    let m = if m.contains("## Gönderilenler") {
        m
    } else {
        format!("{}\n\n## Gönderilenler\n", m.trim_end())
    };
    let (bas, son) = m.split_once("## Gönderilenler").unwrap();
    let (govde, kalan) = son.split_once("\n## ").unwrap_or((son, ""));
    atomik(
        p,
        format!(
            "{bas}## Gönderilenler{}\n- {}-{}-{} · {kanal}: {} · {id}\n{}",
            govde.trim_end(),
            &id[..4],
            &id[4..6],
            &id[6..8],
            ne.split_whitespace().collect::<Vec<_>>().join(" "),
            if kalan.is_empty() {
                String::new()
            } else {
                format!("\n## {kalan}")
            }
        ),
    )
    .map_err(|e| e.to_string())
}
pub fn goruldu(idler: &Value, hepsi: bool) -> bool {
    let ids: Vec<_> = if hepsi {
        dizinler(VERI.join("ilham"))
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect()
    } else {
        idler
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect()
    };
    for id in ids {
        if gecerli_id(&id) {
            let d = VERI.join("ilham").join(&id);
            if oku(d.join("kaynak.json"))["goruldu"] == false {
                let _ = kaynak_guncelle(&d, json!({"goruldu":true}));
            }
        }
    }
    true
}
/// Yalnız listeden çıkarır; listede yoksa false.
pub fn hata_cikar(id: &str) -> bool {
    let _k = KILIT.lock().unwrap();
    let mut l = hatalar().as_array().cloned().unwrap_or_default();
    let n = l.len();
    l.retain(|x| x["id"] != id);
    l.len() != n && yaz(VERI.join("hatalar.json"), &json!(l)).is_ok()
}
pub fn hata_sil(id: &str) -> bool {
    if hata_cikar(id) {
        crate::goz_is::iptal(id); // hakkı biten foto/videonun bekletilen dosyası
    }
    true
}
pub fn hata_tekrar(id: &str) -> bool {
    // Satır yazıldı ama işçi öğeyi henüz bırakmadı: şimdi sıraya alınamaz, satır kalır
    if crate::goz_is::D.lock().unwrap().calisan.contains_key(id) {
        return false;
    }
    let l = hatalar();
    let Some(h) = l
        .as_array()
        .unwrap()
        .iter()
        .find(|h| h["id"] == id)
    else {
        return false;
    };
    if h["dosya"] == true {
        if !VERI.join("gelen").join(id).join("meta.json").exists() {
            return false;
        }
        let ok = hata_cikar(id);
        crate::goz_is::yeniden_sirala(id);
        return ok;
    }
    !s(&h["url"]).is_empty() && crate::goz_is::link_ekle(s(&h["url"]), json!({"oge":h["oge"]})) && hata_cikar(id)
}
pub fn gizle(id: &str, gizli: bool) -> bool {
    gecerli_id(id)
        && kaynak_guncelle(
            &VERI.join("ilham").join(id),
            json!({"gizli":if gizli{json!(true)}else{Value::Null}}),
        )
        .is_ok()
}
pub fn geri_bildirim(id: &str, tur: &str) -> bool {
    if !gecerli_id(id) || !["", "ilham", "yarar", "yanlis"].contains(&tur) {
        return false;
    }
    let d = VERI.join("ilham").join(id);
    let once = oku(d.join("kaynak.json"));
    if kaynak_guncelle(
        &d,
        json!({"geri":if tur.is_empty()||once["geri"]==tur{Value::Null}else{json!(tur)}}),
    )
    .is_err()
    {
        return false;
    }
    crate::goz_is::D.lock().unwrap().toplu += 1;
    std::thread::spawn(crate::goz_is::toplu_kontrol);
    true
}
pub fn inceleme_sil(id: &str) -> bool {
    if !gecerli_id(id) {
        return false;
    }
    let _p = PROFIL_KILIT.lock().unwrap();
    if profilden_cikar(id).is_err() {
        return false;
    }
    fs::remove_dir_all(VERI.join("ilham").join(id)).is_ok()
}
pub fn tam_incele(id: &str) -> bool {
    if !gecerli_id(id) {
        return false;
    }
    let k = oku(VERI.join("ilham").join(id).join("kaynak.json"));
    !s(&k["url"]).is_empty()
        && crate::goz_is::link_ekle(
            s(&k["url"]),
            json!({"yerine":id,"oge":k["oge"],"istek":k["istek"].as_str().unwrap_or("")}),
        )
}
pub fn is_ekle(
    proje: &str,
    t: &str,
    inceleme: &str,
    id: &str,
    tarih: &str,
    yapildi: bool,
) -> Option<String> {
    let t = kisalt(t, 400).replace("<!--", "");
    if !kisi()["projeler"].as_array()?.iter().any(|p| p == proje)
        || t.is_empty()
        || (!inceleme.is_empty() && !re(r"^\d{8}-\d{6}$").is_match(inceleme))
    {
        return None;
    }
    let id = if id.is_empty() {
        crate::sunucu::yeni_id().replace('-', "")[..8].to_string()
    } else {
        id.into()
    };
    let tarih = if tarih.is_empty() {
        chrono::Local::now().format("%Y-%m-%d").to_string()
    } else {
        tarih.into()
    };
    let madde = format!(
        "- [{}] {tarih} · {t}{} <!-- {id} -->",
        if yapildi { "x" } else { " " },
        if inceleme.is_empty() {
            String::new()
        } else {
            format!(" · [inceleme](ilham/{inceleme}/not.md)")
        }
    );
    let _k = KILIT.lock().unwrap();
    let p = VERI.join("isler.md");
    let mut l = if p.exists() {
        metin(&p).lines().map(String::from).collect::<Vec<_>>()
    } else {
        vec!["# İşler".into(), String::new()]
    };
    let bas = format!("## {proje}");
    if let Some(mut i) = l.iter().position(|s| s == &bas) {
        i += 1;
        while i < l.len() && !l[i].starts_with("## ") && !l[i].trim().is_empty() {
            i += 1
        }
        l.insert(i, madde)
    } else {
        if l.last().is_some_and(|s| !s.trim().is_empty()) {
            l.push(String::new())
        }
        l.push(bas);
        l.push(madde)
    }
    atomik(p, l.join("\n") + "\n").ok()?;
    Some(id)
}
pub fn is_duzenle(id: &str, t: Option<&str>, proje: Option<&str>, sil: bool) -> bool {
    let l = isler();
    let Some(i) = l.as_array().unwrap().iter().find(|x| x["id"] == id) else {
        return false;
    };
    if proje.is_some_and(|p| {
        !p.is_empty()
            && !kisi()["projeler"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v == p)
    }) {
        return false;
    }
    {
        let _k = KILIT.lock().unwrap();
        let p = VERI.join("isler.md");
        let m = metin(&p)
            .lines()
            .filter(|l| !l.trim_end().ends_with(&format!("<!-- {id} -->")))
            .collect::<Vec<_>>()
            .join("\n")
            + "\n";
        if atomik(p, m).is_err() {
            return false;
        }
    }
    sil || is_ekle(
        proje.filter(|s| !s.is_empty()).unwrap_or(s(&i["proje"])),
        t.unwrap_or(s(&i["metin"])),
        s(&i["inceleme"]),
        id,
        s(&i["tarih"]),
        i["yapildi"] == true,
    )
    .is_some()
}
pub fn is_isaretle(id: &str, b: bool) -> bool {
    let _k = KILIT.lock().unwrap();
    let p = VERI.join("isler.md");
    if !p.exists() {
        return false;
    }
    let m = metin(&p);
    let r = re(&format!(
        r"(?m)^- \[[ x]\](.*<!-- {} -->)$",
        regex::escape(id)
    ));
    let n = r
        .replace_all(&m, |c: &regex::Captures| {
            format!("- [{}]{}", if b { "x" } else { " " }, &c[1])
        })
        .into_owned();
    n != m && atomik(p, n).is_ok()
}
pub fn kisi_yaz(alan: &Value) {
    let mut t = Map::new();
    if let Some(ad) = alan["ad"].as_str() {
        t.insert(
            "ad".into(),
            json!(ad.trim().chars().take(40).collect::<String>()),
        );
    }
    if let Some(p) = alan.get("projeler") {
        let l = if let Some(s) = p.as_str() {
            s.split(',').map(String::from).collect::<Vec<_>>()
        } else {
            p.as_array()
                .into_iter()
                .flatten()
                .map(|v| {
                    v.as_str()
                        .map(String::from)
                        .unwrap_or_else(|| v.to_string())
                })
                .collect()
        };
        let mut p = vec![];
        for v in l {
            let v = v.trim().chars().take(40).collect::<String>();
            if !v.is_empty() && !p.contains(&v) && p.len() < 12 {
                p.push(v)
            }
        }
        t.insert(
            "projeler".into(),
            if p.is_empty() {
                json!(["Genel"])
            } else {
                json!(p)
            },
        );
    }
    for (k, izin) in [
        ("dil", &["tr", "en"][..]),
        ("ai_saglayici", &["anthropic", "codex", "kapali"][..]),
    ] {
        if izin.contains(&s(&alan[k])) {
            t.insert(k.into(), alan[k].clone());
        }
    }
    if let Some(v) = alan.get("aylik_tavan_dolar") {
        if let Some(n) = v
            .as_f64()
            .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
        {
            if n.is_finite() {
                t.insert("aylik_tavan_dolar".into(), json!(n.max(0.)));
            }
        }
    }
    if let Some(b) = alan.get("git_esitle") {
        t.insert("git_esitle".into(), json!(b.as_bool().unwrap_or(false)));
    }
    if let Some(p) = alan["aktar_klasoru"].as_str() {
        t.insert("aktar_klasoru".into(), json!(p.trim()));
    }
    crate::kabuk::ayar_yaz(t);
}
pub fn soru(id: &str, t: &str) -> Value {
    let t = t.trim().chars().take(1000).collect::<String>();
    if !gecerli_id(id) || t.is_empty() {
        return json!({"ok":false,"hata":crate::kabuk::m("geçersiz istek", "invalid request")});
    }
    let d = VERI.join("ilham").join(id);
    let dok = metin(d.join("dokum.txt"))
        .chars()
        .take(12000)
        .collect::<String>();
    let istem = format!(
        "Bir sosyal medya gönderisinin incelemesi (kare açıklamalarıyla) ve varsa konuşma dökümü aşağıda. Kullanıcının ({}) sorusunu bunlara dayanarak {}, en çok 6 cümleyle cevapla; gönderide yoksa \"gönderide yok\" de.\n\nİnceleme:\n{}\n\n{}Soru: {t}",
        kim(),
        dil(),
        metin(d.join("not.md")),
        if dok.is_empty() {
            String::new()
        } else {
            format!("Döküm:\n{dok}\n\n")
        }
    );
    crate::goz_is::D.lock().unwrap().yan += 1;
    let sonuc = (|| -> Result<Value, String> {
        let y = crate::ai::cagir(
            json!({"model":crate::ai::HAIKU,"max_tokens":1000,"messages":[{"role":"user","content":istem}]}),
        )?;
        let cevap = crate::ai::metin(&y).trim().to_string();
        let dolar = crate::ai::maliyet(&[y], true)["dolar"]
            .as_f64()
            .unwrap_or(0.);
        {
            let _k = KILIT.lock().unwrap();
            let mut l = oku(d.join("sorular.json"))
                .as_array()
                .cloned()
                .unwrap_or_default();
            l.push(json!({"soru":t,"cevap":cevap,"tarih":chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()}));
            yaz(d.join("sorular.json"), &json!(l)).map_err(|e| e.to_string())?;
        }
        toplam_guncelle(&d, None, dolar)?;
        Ok(json!({"ok":true,"cevap":cevap,"maliyet":dolar}))
    })();
    crate::goz_is::D.lock().unwrap().yan -= 1;
    crate::goz_is::bosta();
    sonuc.unwrap_or_else(|e| json!({"ok":false,"hata":e.chars().take(200).collect::<String>()}))
}
pub fn profil_disa() -> Result<String, String> {
    use std::io::Write;
    let hedef = if crate::kabuk::deneme() {
        VERI.clone()
    } else {
        PathBuf::from(std::env::var_os("USERPROFILE").unwrap_or_default()).join("Downloads")
    };
    fs::create_dir_all(&hedef).map_err(|e| e.to_string())?;
    let hedef = hedef.join(format!(
        "moorline-profil-{}.zip",
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    ));
    let mut z = zip::ZipWriter::new(fs::File::create(&hedef).map_err(|e| e.to_string())?);
    let opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let mut dos = vec![VERI.join("profil.md"), VERI.join("isler.md")];
    dos.extend(dosyalar(VERI.join("ozet"), "md"));
    for d in dizinler(VERI.join("ilham")) {
        dos.push(d.join("not.md"));
        dos.push(d.join("kaynak.json"))
    }
    for p in dos {
        if p.is_file() {
            z.start_file(
                p.strip_prefix(&*VERI)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
                opts,
            )
            .map_err(|e| e.to_string())?;
            z.write_all(&fs::read(p).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        }
    }
    z.finish().map_err(|e| e.to_string())?;
    if !crate::kabuk::deneme() {
        crate::goz_ac(&hedef.parent().unwrap().to_string_lossy());
    }
    Ok(hedef.to_string_lossy().into())
}
pub fn aktar_yaz() -> Result<(), String> {
    let a = kisi();
    let p = PathBuf::from(s(&a["aktar_klasoru"]));
    if s(&a["aktar_klasoru"]).is_empty() || !p.is_dir() {
        return Ok(());
    }
    let l = incelemeler()
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["gizli"] != true && i["geri"] != "yanlis")
        .cloned()
        .collect::<Vec<_>>();
    let is = isler();
    let puan = |i: &Value| match s(&i["geri"]) {
        "yarar" => 0,
        "ilham" => 1,
        _ => 2,
    };
    let yarar = |i: &Value| {
        s(i["bolum"]
            .get("yarar")
            .or_else(|| i["bolum"].get("fikir"))
            .unwrap_or(&Value::Null))
        .to_string()
    };
    let mut acik = l
        .iter()
        .filter(|i| {
            !is.as_array()
                .unwrap()
                .iter()
                .any(|j| j["inceleme"] == i["id"])
                && !yarar(i).is_empty()
                && !s(&i["bolum"]["yarar"])
                    .to_lowercase()
                    .starts_with("yaramaz")
        })
        .cloned()
        .collect::<Vec<_>>();
    acik.sort_by(|a, b| puan(a).cmp(&puan(b)).then(s(&a["id"]).cmp(s(&b["id"]))));
    acik.truncate(20);
    acik.sort_by(|a, b| puan(a).cmp(&puan(b)).then(s(&b["id"]).cmp(s(&a["id"]))));
    acik.truncate(5);
    let bag = |id: &str| {
        let hedef = VERI.join("ilham").join(id).join("not.md");
        let a: Vec<_> = p.components().collect();
        let b: Vec<_> = hedef.components().collect();
        if a.first() != b.first() {
            return url::Url::from_file_path(hedef)
                .map(|u| u.to_string())
                .unwrap_or_default();
        }
        let n = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
        let mut rel = PathBuf::new();
        for _ in n..a.len() {
            rel.push("..")
        }
        for c in &b[n..] {
            rel.push(c.as_os_str())
        }
        rel.to_string_lossy().replace('\\', "/")
    };
    let mut t = vec![
        format!("# Göz: {} — zevk profili", kim()),
        String::new(),
        format!(
            "Göz ilham hattından otomatik ({}). Kaynak: `{}`; elle düzenleme, Göz bir sonraki toplu işte üzerine yazar.",
            chrono::Local::now().format("%Y-%m-%d %H:%M"),
            VERI.display()
        ),
        String::new(),
        "## Örüntüler".into(),
        if oruntuler().is_empty() {
            "(henüz yok)".into()
        } else {
            oruntuler()
        },
        String::new(),
        "## En değerli 5 açık fikir".into(),
    ];
    if acik.is_empty() {
        t.push("(yok)".into())
    } else {
        for i in acik {
            t.push(format!(
                "- [{}]({}): {}",
                s(&i["baslik"]),
                bag(s(&i["id"])),
                kisalt(&yarar(&i), 220)
            ))
        }
    }
    t.extend([String::new(), "## Son 10 gönderi".into()]);
    for i in l.iter().take(10) {
        t.push(format!(
            "- {} · [{}]({}) · {}",
            s(&i["tarih"]).get(..10).unwrap_or(""),
            s(&i["baslik"]),
            bag(s(&i["id"])),
            s(&i["kanal"])
        ))
    }
    atomik(p.join("goz-zevk-profili.md"), t.join("\n") + "\n").map_err(|e| e.to_string())
}

pub fn harita() -> Value {
    let adlar = "durum durum_v10 canli partiler sira_eylem goruldu soru mesgul anahtar incelemeler link_ekle pano tam_incele isler hatalar hata_sil hata_tekrar geri_bildirim gizle inceleme_sil yeniden_incele iptal is_duzenle is_sil panoya ayar klasoru_ac is_ekle is_isaretle ozet disari tasarruf profil ac kisi kisi_yaz anahtar_kaydet profil_sifirla profil_disa tum_veriyi_sil eklenti_jetonu bildirim_al kapat cihaz_durum eslestirme_ac eslestirme_kapat cihaz_onayla cihaz_kaldir cihaz_izin";
    json!({"goz":adlar.split_whitespace().map(|k|(k.to_string(),json!(0))).collect::<Map<_,_>>(),"helm":(["sayfalar","sayfa","tema","kapat","ayarlar"].into_iter().map(|k|(k.to_string(),json!(0))).collect::<Map<_,_>>())})
}
static EKLENTI: Mutex<Option<f64>> = Mutex::new(None);
pub static BILDIRIMLER: Mutex<Vec<Value>> = Mutex::new(Vec::new());
static OLAYLAR: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub fn olay_kaydet(m: &str) {
    use std::io::Write;
    let l = format!("{} {m}", chrono::Local::now().format("%d.%m %H:%M:%S"));
    let mut o = OLAYLAR.lock().unwrap();
    o.push(l.clone());
    if o.len() > 50 {
        o.remove(0);
    }
    drop(o);
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(VERI.join("sunucu.log"))
    {
        let _ = write!(f, "{l}\r\n");
    }
}
pub fn canli() -> Value {
    let l = parti_islem(|_, _| {});
    let (yeni, ay) = ilham_sayimi();
    let d = crate::goz_is::D.lock().unwrap();
    let islenen=d.calisan.values().map(|x|json!({"oid":x["id"],"ad":x["ad"].as_str().unwrap_or(""),"tur":x["tur"],"durum":match s(&x["adim"]){"dokum"=>"dinleniyor","incele"=>"inceleniyor",_=>"indiriliyor"},"adim_bilgi":x["adimlar"][s(&x["adim"])]["bilgi"].as_str().unwrap_or("")})).collect::<Vec<_>>();
    let duraklat = d.duraklat;
    drop(d);
    let z = *EKLENTI.lock().unwrap();
    json!({"acik":crate::sunucu::acik(),"parti":son_parti(&l),"partiler":l.iter().rev().take(5).map(|p|Value::Object(p.as_object().unwrap().iter().filter(|(k,_)|k.as_str()!="ogeler").map(|(k,v)|(k.clone(),v.clone())).collect())).collect::<Vec<_>>(),"islenenler":islenen,"bekleyenler":crate::goz_is::bekleyenler(),"duraklatildi":duraklat,"ay_maliyet":ay,"yeni":yeni,"eklenti":{"bagli":z.is_some_and(|t|crate::goz_is::simdi()-t<180.),"zaman":z}})
}
pub fn durum_v10() -> Value {
    let l = parti_islem(|_, _| {});
    let d = crate::goz_is::D.lock().unwrap();
    let (duraklat, kaldigi) = (d.duraklat, d.kaldigi);
    drop(d);
    let z = *EKLENTI.lock().unwrap();
    json!({"bildirimler":*BILDIRIMLER.lock().unwrap(),"parti":son_parti(&l),"duraklatildi":duraklat,"eklenti":{"bagli":z.is_some_and(|t|crate::goz_is::simdi()-t<180.),"zaman":z},"kaldigi_yer":kaldigi,"ay_maliyet":(ilham_sayimi().1*100.).round()/100.})
}
pub fn durum() -> Value {
    let a = crate::kabuk::ayar_oku();
    let acik = crate::sunucu::acik();
    let d = crate::goz_is::D.lock().unwrap();
    let mut v = json!({"acik":acik,"ad":crate::sunucu::ad(),"port":crate::kabuk::port(),"ipler":if acik{crate::sunucu::yerel_ipler()}else{vec![]},"yerel_port":yerel_port(),"islenenler":d.calisan.values().collect::<Vec<_>>(),"hata":*DINLEME_HATA.lock().unwrap(),"son_hata":d.son_hata,"dogrulama":d.dogrula,"sira":d.sira.len(),"olaylar":OLAYLAR.lock().unwrap().iter().rev().take(40).rev().collect::<Vec<_>>(),"ayar":a.iter().filter(|(k,_)|["sekme","tema"].contains(&k.as_str())).map(|(k,v)|(k.clone(),v.clone())).collect::<Map<_,_>>(),"kurulum":!a.contains_key("ad"),"tema":std::env::var("GOZ_TEMA").unwrap_or_default(),"api":*crate::ai::API_HATA.lock().unwrap(),"anahtar_kalan":anahtar_kalan(),"tasarruf":{"acik":a.get("tasarruf").and_then(Value::as_bool).unwrap_or(false),"oto":false,"neden":"","elle":a.get("tasarruf").and_then(Value::as_bool).unwrap_or(false)}});
    drop(d);
    v.as_object_mut()
        .unwrap()
        .extend(crate::sunucu::cihaz_durum().as_object().unwrap().clone());
    v.as_object_mut()
        .unwrap()
        .extend(durum_v10().as_object().unwrap().clone());
    v["bekleyenler"] = json!(
        crate::goz_is::bekleyenler()
            .into_iter()
            .map(|mut x| {
                x["id"] = x["oid"].clone();
                x
            })
            .collect::<Vec<_>>()
    );
    v
}
pub fn yerel_port() -> u16 {
    std::env::var("GOZ_YEREL_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(crate::kabuk::port() + 1)
}
pub static DINLEME_HATA: Mutex<String> = Mutex::new(String::new());
pub fn anahtar_kalan() -> Value {
    let a = crate::kabuk::ayar_oku();
    chrono::NaiveDate::parse_from_str(
        a.get("anahtar_ilk").and_then(Value::as_str).unwrap_or(""),
        "%Y-%m-%d",
    )
    .ok()
    .map(|d| json!(30 - (chrono::Local::now().date_naive() - d).num_days()))
    .unwrap_or(Value::Null)
}
pub fn panoya_metni(m: &str) -> String {
    let r = re(r"^(?:\*\*|#+ *)\w+ neden payla");
    let mut out = String::new();
    let mut atla = false;
    for l in m.split_inclusive('\n') {
        if r.is_match(l) {
            atla = true;
            continue;
        }
        if atla && (l.starts_with("**") || l.starts_with('#')) {
            atla = false
        }
        if !atla {
            out.push_str(l)
        }
    }
    out.trim_end().to_string() + "\n"
}
pub fn kopru(app: &tauri::AppHandle, yol: &str, args: &Value) -> Option<Result<Value, String>> {
    let a = |i: usize| args.get(i).cloned().unwrap_or(Value::Null);
    let text = |i: usize| args[i].as_str().unwrap_or("");
    let b = |i: usize, default: bool| args[i].as_bool().unwrap_or(default);
    let r: Result<Value, String> = (|| {
        Ok(match yol.trim_start_matches("goz.") {
            "durum" => durum(),
            "durum_v10" => durum_v10(),
            "canli" => canli(),
            "partiler" => json!(parti_islem(|_, _| {}).into_iter().rev().collect::<Vec<_>>()),
            "mesgul" => json!(crate::goz_is::mesgul()),
            "incelemeler" => incelemeler(),
            "isler" => json!({"projeler":kisi()["projeler"],"isler":isler()}),
            "profil" => profil(),
            "hatalar" => hatalar(),
            "ozet" => ozet(),
            "kisi" => {
                let mut k = kisi();
                k["anahtar"] = json!(!crate::ai::api_anahtari().is_empty());
                k["codex"] = json!(crate::ai::codex_var());
                k["veri"] = json!(VERI.to_string_lossy());
                k
            }
            "kisi_yaz" => {
                kisi_yaz(&a(0));
                return kopru(app, "goz.kisi", &json!([])).unwrap();
            }
            "sira_eylem" => json!(crate::goz_is::sira_yonet(text(0), text(1))),
            "iptal" => json!(crate::goz_is::iptal(text(0))),
            "link_ekle" => json!(crate::goz_is::link_ekle(text(0), json!({}))),
            "tam_incele" => json!(tam_incele(text(0))),
            "yeniden_incele" => json!(crate::goz_is::yeniden_incele(text(0))),
            "goruldu" => json!(goruldu(&a(0), b(1, false))),
            "soru" => soru(text(0), text(1)),
            "hata_sil" => json!(hata_sil(text(0))),
            "hata_tekrar" => json!(hata_tekrar(text(0))),
            "geri_bildirim" => json!(geri_bildirim(text(0), text(1))),
            "gizle" => json!(gizle(text(0), b(1, true))),
            "inceleme_sil" => json!(inceleme_sil(text(0))),
            "is_ekle" => json!(is_ekle(text(0), text(1), text(2), "", "", false).is_some()),
            "is_isaretle" => json!(is_isaretle(text(0), b(1, false))),
            "is_duzenle" => json!(is_duzenle(
                text(0),
                args[1].as_str(),
                args[2].as_str(),
                false
            )),
            "is_sil" => json!(is_duzenle(text(0), None, None, true)),
            "anahtar" => {
                if b(0, false) {
                    crate::goz_ag_ac();
                } else {
                    crate::duyuru::dur();
                    crate::sunucu::kapat();
                    crate::goz_ag_bildir();
                }
                durum()
            }
            "tasarruf" => {
                crate::kabuk::ayar_yaz(Map::from_iter([("tasarruf".into(), json!(b(0, false)))]));
                durum()
            }
            "ayar" => {
                let ok = ["sekme", "tema"].contains(&text(0))
                    && args[1].is_string()
                    && text(1).chars().count() < 20;
                if ok {
                    crate::kabuk::ayar_yaz(Map::from_iter([(text(0).to_string(), a(1))]));
                }
                json!(ok)
            }
            "anahtar_kaydet" => json!(crate::ai::anahtar_kaydet(text(0))),
            "profil_sifirla" => {
                let _k = PROFIL_KILIT.lock().unwrap();
                let p = VERI.join("profil.md");
                json!(!p.exists() || fs::remove_file(p).is_ok())
            }
            "profil_disa" => json!(profil_disa()?),
            "tum_veriyi_sil" => {
                crate::goz_is::sira_yonet("hepsini_iptal", "");
                crate::duyuru::dur();
                crate::sunucu::kapat();
                let _ = fs::remove_dir_all(&*VERI);
                for p in [VERI.clone(), VERI.join("ilham"), VERI.join("gelen")] {
                    let _ = fs::create_dir_all(p);
                }
                OLAYLAR.lock().unwrap().clear();
                json!(true)
            }
            "pano" => json!(crate::goz_pano(None)),
            "panoya" => {
                let m = panoya_metni(text(0));
                json!(crate::goz_pano(Some(&m)) == "ok")
            }
            "eklenti_jetonu" => json!(crate::goz_pano(Some(&crate::sunucu::yerel_jeton())) == "ok"),
            "klasoru_ac" => {
                crate::goz_ac(&VERI.to_string_lossy());
                Value::Null
            }
            "disari" => {
                if crate::kabuk::dis_url_gecerli(text(0)) {
                    crate::goz_ac(text(0))
                }
                Value::Null
            }
            "ac" => {
                if re(r"^(ilham/\d{8}-\d{6}/not\.md|profil\.md|isler\.md|ozet/\d{4}-\d{2}-\d{2}\.md)$").is_match(text(0)){crate::goz_ac(&VERI.join(text(0)).to_string_lossy())}
                Value::Null
            }
            "bildirim_al" => {
                BILDIRIMLER.lock().unwrap().retain(|x| x["id"] != text(0));
                json!(true)
            }
            "kapat" => {
                crate::goz_is::kapat();
                crate::duyuru::dur();
                crate::sunucu::kapat();
                Value::Null
            }
            _ => return Err("__goz_bilinmeyen__".into()),
        })
    })();
    if r.as_ref().is_err_and(|e| e == "__goz_bilinmeyen__") {
        None
    } else {
        Some(r)
    }
}

static YUKLENEN: std::sync::LazyLock<Mutex<std::collections::HashSet<String>>> =
    std::sync::LazyLock::new(Mutex::default);
static YUKLEME: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Yükleme sürdükçe PC boşta uyumaz (/oge ve /wake/al).
pub struct Yukleme(#[allow(dead_code)] crate::uyanik::Tut);
impl Drop for Yukleme {
    fn drop(&mut self) {
        YUKLEME.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}
pub fn yukleme_al() -> Option<Yukleme> {
    YUKLEME
        .try_update(
            std::sync::atomic::Ordering::SeqCst,
            std::sync::atomic::Ordering::SeqCst,
            |n| if n < 4 { Some(n + 1) } else { None },
        )
        .ok()
        .map(|_| Yukleme(crate::uyanik::Tut::yeni()))
}
struct OgeKilit(String);
impl Drop for OgeKilit {
    fn drop(&mut self) {
        YUKLENEN.lock().unwrap().remove(&self.0);
    }
}
/// POST ve HEAD tek kimlik sözleşmesi; Windows aygıt adları dizin olamaz.
fn oge_id_gecerli(id: &str) -> bool {
    if !re(r"^[A-Za-z0-9-]{1,64}$").is_match(id) {
        return false;
    }
    let ust = id.to_ascii_uppercase();
    !matches!(ust.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !(ust.len() == 4
            && (ust.starts_with("COM") || ust.starts_with("LPT"))
            && matches!(ust.as_bytes()[3], b'1'..=b'9'))
}
struct BosYarimTemizle(std::path::PathBuf);
impl Drop for BosYarimTemizle {
    fn drop(&mut self) {
        let p = self.0.join("veri.yarim");
        match fs::symlink_metadata(&p) {
            Ok(m) if m.is_file() && m.len() == 0 => {
                if fs::remove_file(&p).is_err() {
                    return;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            _ => return,
        }
        // Yalnız boş dizin: devam baytları, tamamlanmış öğe ve başka kayıt silinmez.
        let _ = fs::remove_dir(&self.0);
    }
}
pub fn oge_tamam(id: &str) -> bool {
    VERI.join("gelen").join(id).join("meta.json").exists()
        || metin(VERI.join("islenen.txt"))
            .split_whitespace()
            .any(|x| x == id)
}
fn bosalt(r: &mut impl std::io::Read, i: &crate::sunucu::Istek) {
    use std::io::Read;
    if let Some(n) = i.uzun().filter(|n| *n <= 65536) {
        let _ = io::copy(&mut r.take(n), &mut io::sink());
    }
}
pub(crate) fn http<S: std::io::Read + std::io::Write>(
    r: &mut std::io::BufReader<S>,
    i: &crate::sunucu::Istek,
    kim: &str,
) -> bool {
    use std::io::Read;
    let yol = i.yol();
    let get = [
        "/durum",
        "/canli",
        "/incelemeler",
        "/profil",
        "/isler",
        "/ozet",
    ]
    .contains(&yol)
        || yol.starts_with("/kare/");
    let post = [
        "/oge",
        "/is",
        "/geri",
        "/sira",
        "/inceleme",
        "/hata",
        "/soru",
        "/goruldu",
        "/kalp",
    ]
    .contains(&yol);
    if !(i.yontem == "GET" && get
        || i.yontem == "POST" && post
        || i.yontem == "HEAD" && yol.starts_with("/oge/")
        || i.yontem == "OPTIONS" && !yol.starts_with("/wake/"))
    {
        return false;
    }
    let origin = i.b("Origin").unwrap_or("");
    let eklenti = kim.starts_with("yerel")
        && (origin.starts_with("chrome-extension://") || origin.starts_with("extension://"));
    let cors = if eklenti {
        format!("Access-Control-Allow-Origin: {origin}\r\n")
    } else {
        String::new()
    };
    if i.yontem == "OPTIONS" {
        let b = if eklenti {
            format!(
                "HTTP/1.0 204 No Content\r\n{cors}Access-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: X-Yerel-Jeton, X-Tur, X-Id, X-Ad, X-Not, X-Parti, X-Toplam, X-Kaynak, Content-Type\r\nAccess-Control-Max-Age: 600\r\nContent-Length: 0\r\n\r\n"
            )
        } else {
            "HTTP/1.0 403 Forbidden\r\nContent-Length: 0\r\n\r\n".into()
        };
        let _ = r.get_mut().write_all(b.as_bytes());
        return true;
    }
    let mut extra = String::new();
    let cevap = if yol == "/kalp" && kim != "yerel" {
        bosalt(r, i);
        json_cevap(403, json!({"ok":false}))
    } else if kim != "yerel" && !kim.starts_with("cihaz:") {
        bosalt(r, i);
        json_cevap(
            if kim.starts_with("onaysiz:") {
                403
            } else {
                401
            },
            json!({"hata":if kim.starts_with("onaysiz:"){"onay"}else{"jeton"}}),
        )
    } else if i.yontem == "GET" {
        http_get(yol).unwrap_or_else(|| json_cevap(404, json!({"ok":false})))
    } else if i.yontem == "HEAD" {
        if let Some(id) = yol.strip_prefix("/oge/").filter(|id| oge_id_gecerli(id)) {
            let alinan = if oge_tamam(id) {
                -1
            } else {
                fs::metadata(VERI.join("gelen").join(id).join("veri.yarim"))
                    .map(|m| m.len() as i64)
                    .unwrap_or(0)
            };
            extra = format!("X-Alinan: {alinan}\r\n");
            Cevap {
                kod: 200,
                tip: "text/plain",
                govde: vec![],
            }
        } else {
            Cevap {
                kod: 404,
                tip: "text/plain",
                govde: vec![],
            }
        }
    } else if yol == "/oge" {
        match yukleme_al() {
            Some(_slot) => oge_al(r, i, kim == "yerel", eklenti)
                .unwrap_or_else(|_| json_cevap(500, json!({"ok":false}))),
            None => json_cevap(503, json!({"hata":"mesgul"})),
        }
    } else {
        let sinir = if yol == "/is" {
            10000
        } else if yol == "/geri" {
            2000
        } else {
            20000
        };
        let mut b = vec![];
        if let Some(n) = i.uzun().filter(|n| *n > 0 && *n <= sinir) {
            let _ = r.by_ref().take(n).read_to_end(&mut b);
        }
        let g = serde_json::from_slice::<Value>(&b)
            .ok()
            .filter(Value::is_object)
            .unwrap_or(json!({}));
        let id = s(&g["id"]);
        let e = s(&g["eylem"]);
        if yol == "/kalp" {
            *EKLENTI.lock().unwrap() = Some(crate::goz_is::simdi());
            json_cevap(200, json!({"ok":true,"acik":crate::sunucu::acik()}))
        } else if yol == "/soru" {
            let y = soru(id, s(&g["soru"]));
            json_cevap(if y["ok"] == true { 200 } else { 400 }, y)
        } else if yol == "/is" {
            let id = is_ekle(
                s(&g["proje"]),
                s(&g["metin"]),
                s(&g["inceleme"]),
                "",
                "",
                false,
            );
            json_cevap(
                if id.is_some() { 200 } else { 400 },
                json!({"ok":id.is_some(),"id":id}),
            )
        } else {
            let ok = match yol {
                "/geri" => geri_bildirim(id, s(&g["tur"])),
                "/sira" => crate::goz_is::sira_yonet(e, s(&g["oid"])),
                "/goruldu" => goruldu(&g["idler"], g["hepsi"] == true),
                "/hata" => match e {
                    "tekrar" => hata_tekrar(id),
                    "sil" => hata_sil(id),
                    _ => false,
                },
                "/inceleme" => match e {
                    "sil" => inceleme_sil(id),
                    "gizle" => gizle(id, true),
                    "goster" => gizle(id, false),
                    "tam" => tam_incele(id),
                    "yeniden" => crate::goz_is::yeniden_incele(id),
                    _ => false,
                },
                _ => false,
            };
            json_cevap(if ok { 200 } else { 400 }, json!({"ok":ok}))
        }
    };
    let _ = write!(
        r.get_mut(),
        "HTTP/1.0 {} Goz\r\nContent-Type: {}\r\nContent-Length: {}\r\n{cors}{extra}\r\n",
        cevap.kod,
        cevap.tip,
        cevap.govde.len()
    )
    .and_then(|_| r.get_mut().write_all(&cevap.govde))
    .and_then(|_| r.get_mut().flush());
    true
}
fn oge_al(
    r: &mut impl std::io::Read,
    i: &crate::sunucu::Istek,
    yerel: bool,
    eklenti: bool,
) -> io::Result<Cevap> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let oid = i.b("X-Id").unwrap_or("").to_string();
    let tur = i.b("X-Tur").unwrap_or("");
    let Some(uzun) = i.b("Content-Length").and_then(|s| s.parse::<u64>().ok()) else {
        return Ok(json_cevap(411, json!({"ok":false})));
    };
    if !oge_id_gecerli(&oid) || !["link", "foto", "video"].contains(&tur) {
        return Ok(json_cevap(400, json!({"ok":false})));
    }
    if uzun > 500 << 20 {
        return Ok(json_cevap(413, json!({"ok":false})));
    }
    let bas = i
        .b("X-Baslangic")
        .unwrap_or("0")
        .parse::<i64>()
        .unwrap_or(-1);
    if bas < 0 || bas as u64 + uzun > 500 << 20 {
        return Ok(json_cevap(
            if bas < 0 { 400 } else { 413 },
            json!({"ok":false}),
        ));
    }
    let bas = bas as u64;
    let d = VERI.join("gelen").join(&oid);
    let yarim = d.join("veri.yarim");
    let (var, mesgul, mevcut) = {
        let _k = KILIT.lock().unwrap();
        let var = oge_tamam(&oid);
        let mut yuk = YUKLENEN.lock().unwrap();
        let mesgul = yuk.contains(&oid);
        let mevcut = yarim.metadata().map(|m| m.len()).unwrap_or(0);
        if !var && !mesgul && bas <= mevcut {
            fs::create_dir_all(&d)?;
            yuk.insert(oid.clone());
        }
        (var, mesgul, mevcut)
    };
    if var || mesgul || bas > mevcut {
        io::copy(&mut r.take(uzun), &mut io::sink())?;
        return Ok(if var {
            json_cevap(200, json!({"ok":true}))
        } else {
            json_cevap(409, json!({"ok":false,"alinan":mevcut}))
        });
    }
    let _rez = OgeKilit(oid.clone());
    let _bos_temizle = BosYarimTemizle(d.clone());
    {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&yarim)?;
        f.set_len(bas)?;
        f.seek(SeekFrom::Start(bas))?;
        let n = io::copy(&mut r.take(uzun), &mut f)?;
        f.flush()?;
        if n != uzun {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "yükleme yarıda kesildi",
            ));
        }
    }
    fs::rename(yarim, d.join("veri"))?;
    let decode = |s: &str| {
        let b = s.as_bytes();
        let mut out = vec![];
        let mut n = 0;
        while n < b.len() {
            if b[n] == b'%' && n + 2 < b.len() {
                if let Some((a, c)) = (b[n + 1] as char)
                    .to_digit(16)
                    .zip((b[n + 2] as char).to_digit(16))
                {
                    out.push((a * 16 + c) as u8);
                    n += 3;
                    continue;
                }
            }
            out.push(b[n]);
            n += 1
        }
        String::from_utf8_lossy(&out).into_owned()
    };
    let ad = decode(i.b("X-Ad").unwrap_or(""));
    let istek = decode(i.b("X-Not").unwrap_or(""))
        .trim()
        .chars()
        .take(500)
        .collect::<String>();
    let kaynak = i.b("X-Kaynak").unwrap_or("").trim().to_lowercase();
    let kaynak = if ["telefon", "chrome", "pc"].contains(&kaynak.as_str()) {
        kaynak
    } else if !yerel {
        "telefon".into()
    } else if eklenti {
        "chrome".into()
    } else {
        "pc".into()
    };
    let pid = i
        .b("X-Parti")
        .unwrap_or("")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .take(64)
        .collect::<String>();
    let toplam = i
        .b("X-Toplam")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0)
        .clamp(0, 500) as usize;
    let parti = parti_kaydet(
        &oid,
        tur,
        &if ad.is_empty() && tur == "link" {
            link(&metin(d.join("veri"))).unwrap_or_default()
        } else {
            ad.clone()
        },
        &kaynak,
        &pid,
        toplam,
    );
    yaz(
        d.join("meta.json"),
        &json!({"id":oid,"tur":tur,"ad":ad,"istek":istek,"kaynak":kaynak,"parti":parti}),
    )?;
    crate::goz_is::ekle(oid);
    Ok(json_cevap(200, json!({"ok":true})))
}

/// Toast etiketi: WinRT SetTag 64 karakter üstünü reddeder ("goz-" + en çok 60).
fn parti_etiket(id: &Value) -> String {
    format!("goz-{}", s(id).chars().take(60).collect::<String>())
}

#[cfg(test)]
mod dene {
    use super::*;
    #[test]
    fn parti_etiketi_64u_asmaz() {
        assert_eq!(parti_etiket(&json!("a".repeat(200))).len(), 64);
        assert_eq!(parti_etiket(&json!("p1")), "goz-p1");
    }
    #[test]
    fn disari_ve_wake_acma_guvenli() {
        let saldiri = r"https://a,/root,C:\Windows";
        for url in [
            saldiri,
            "https://a,b/",
            "https://a/\0x",
            "https://a/\nx",
            "file:///C:/Windows",
            "shell:AppsFolder",
        ] {
            assert!(!crate::kabuk::dis_url_gecerli(url));
            assert!(crate::kabuk::ac_hedefi(url).is_none());
            assert!(!crate::kabuk::hedef_ac(url));
            assert!(!crate::wake_sagtik::ac(std::path::Path::new(url), false));
            assert!(!crate::wake_sagtik::ac(std::path::Path::new(url), true));
        }
        assert_eq!(
            crate::kabuk::ac_hedefi("https://example.org/a?x=1&y=2").as_deref(),
            Some("https://example.org/a?x=1&y=2")
        );
        // Virgül gerçek dosya adında geçerlidir; açma hazırlığı Shell çağırmadan sınanır.
        let d = std::env::temp_dir().join(format!("moorline-acma-{}", crate::sunucu::yeni_id()));
        fs::create_dir(&d).unwrap();
        let p = d.join("a,b.txt");
        fs::write(&p, b"x").unwrap();
        assert!(
            crate::kabuk::ac_hedefi(p.to_str().unwrap())
                .unwrap()
                .ends_with("a,b.txt")
        );
        fs::remove_file(p).unwrap();
        fs::remove_dir(d).unwrap();
    }
    #[test]
    fn oge_id_head_post_ayni_sinir() {
        for id in [
            "", "a_b", "a/b", "a,b", "é", "CON", "con", "NUL", "PRN", "aux", "COM1", "lpt9",
        ] {
            assert!(!oge_id_gecerli(id), "{id}");
        }
        assert!(oge_id_gecerli("fixture-1"));
        assert!(oge_id_gecerli(&"a".repeat(64)));
        assert!(!oge_id_gecerli(&"a".repeat(65)));
        assert!(oge_id_gecerli("CON-1"));
    }
    #[test]
    fn bos_kesik_yukleme_temizlenir() {
        let d =
            std::env::temp_dir().join(format!("moorline-bos-yarim-{}", crate::sunucu::yeni_id()));
        fs::create_dir(&d).unwrap();
        fs::write(d.join("veri.yarim"), []).unwrap();
        drop(BosYarimTemizle(d.clone()));
        assert!(!d.exists());
        fs::create_dir(&d).unwrap();
        fs::write(d.join("veri.yarim"), b"devam").unwrap();
        drop(BosYarimTemizle(d.clone()));
        assert_eq!(fs::read(d.join("veri.yarim")).unwrap(), b"devam");
        fs::remove_file(d.join("veri.yarim")).unwrap();
        fs::write(d.join("meta.json"), b"{}").unwrap();
        drop(BosYarimTemizle(d.clone()));
        assert!(d.join("meta.json").exists());
        fs::remove_file(d.join("meta.json")).unwrap();
        drop(BosYarimTemizle(d.clone()));
        assert!(!d.exists());
    }
    #[test]
    fn metin_sozlesmesi() {
        assert_eq!(
            notu_coz("# Ne\nbir\n\n**Başlık:** Kısa ad\n**Görsel dil:** a\nb"),
            json!({"ne":"bir","baslik":"Kısa ad","gorsel":"a b"})
        );
        assert_eq!(
            link("Bak https://x.com/a/)."),
            Some("https://x.com/a/".into())
        );
        assert_eq!(
            link_anahtari("https://www.youtube.com/watch?v=A&si=x"),
            "youtube.com/watch?v=A"
        );
        assert_eq!(kisalt("a b c", 400), "a b c");
    }
    #[test]
    fn dosya_ve_http_sozlesmesi() {
        use std::{os::windows::process::CommandExt, process::Command};
        let kok = std::env::temp_dir().join(format!("goz-rust-is-{}", crate::sunucu::yeni_id()));
        fs::create_dir_all(&kok).unwrap();
        let out = Command::new(std::env::current_exe().unwrap())
            .args([
                "goz::dene::fixture_alt",
                "--exact",
                "--ignored",
                "--nocapture",
            ])
            .env("MOORLINE_VERI", &kok)
            .env("GOZ_DENEME", "1")
            .env("GOZ_DENEME_SN", "0.02")
            .env("MOORLINE_FIXTURE_ALT", "1")
            .creation_flags(0x0800_0000)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{} {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    #[test]
    #[ignore = "yalnız izole alt test sürecinde"]
    fn fixture_alt() {
        use std::io::{BufReader, Cursor, Read, Write};
        if std::env::var("MOORLINE_FIXTURE_ALT").as_deref() != Ok("1") {
            return;
        }
        struct Akis {
            g: Cursor<Vec<u8>>,
            c: Vec<u8>,
        }
        impl Read for Akis {
            fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
                self.g.read(b)
            }
        }
        impl Write for Akis {
            fn write(&mut self, b: &[u8]) -> io::Result<usize> {
                self.c.extend(b);
                Ok(b.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let iste =
            |method: &str, path: &str, body: Vec<u8>, headers: Vec<(&str, String)>, kim: &str| {
                let i = crate::sunucu::Istek {
                    yontem: method.into(),
                    hedef: path.into(),
                    basliklar: headers.into_iter().map(|(a, b)| (a.into(), b)).collect(),
                };
                let mut r = BufReader::new(Akis {
                    g: Cursor::new(body),
                    c: vec![],
                });
                assert!(http(&mut r, &i, kim));
                String::from_utf8_lossy(&r.into_inner().c).into_owned()
            };
        assert!(iste("POST", "/oge", vec![], vec![], "yerel-anon").starts_with("HTTP/1.0 401"));
        assert!(iste("GET", "/durum", vec![], vec![], "yerel").contains(&format!("\"uygulama_surum\":\"{}\"", env!("CARGO_PKG_VERSION"))));
        // Gerçek yönlendirme: geçersiz kimlikler iki uçta da reddedilir, dizin açılmaz.
        for id in ["CON".to_string(), "a".repeat(65), "bad/id".into()] {
            let h = vec![
                ("X-Id", id.clone()),
                ("X-Tur", "video".into()),
                ("Content-Length", "0".into()),
            ];
            assert!(iste("POST", "/oge", vec![], h, "yerel").starts_with("HTTP/1.0 400"));
            assert!(
                iste("HEAD", &format!("/oge/{id}"), vec![], vec![], "yerel")
                    .starts_with("HTTP/1.0 404")
            );
        }
        assert!(
            iste(
                "POST",
                "/oge",
                vec![],
                vec![
                    ("X-Id", "bos-kopuk".into()),
                    ("X-Tur", "video".into()),
                    ("Content-Length", "100".into())
                ],
                "yerel"
            )
            .starts_with("HTTP/1.0 500")
        );
        assert!(!VERI.join("gelen/bos-kopuk").exists());
        let h = |bas: u64, n: usize| {
            vec![
                ("X-Id", "fixture-1".into()),
                ("X-Tur", "video".into()),
                ("Content-Length", n.to_string()),
                ("X-Baslangic", bas.to_string()),
            ]
        };
        assert!(
            iste("POST", "/oge", vec![7; 4000], h(0, 10240), "yerel").starts_with("HTTP/1.0 500")
        );
        assert!(iste("HEAD", "/oge/fixture-1", vec![], vec![], "yerel").contains("X-Alinan: 4000"));
        assert!(
            iste("POST", "/oge", vec![8; 100], h(6000, 100), "yerel").starts_with("HTTP/1.0 409")
        );
        assert!(
            iste("POST", "/oge", vec![8; 7240], h(3000, 7240), "yerel").starts_with("HTTP/1.0 200")
        );
        let b = fs::read(VERI.join("gelen/fixture-1/veri")).unwrap();
        assert_eq!(b.len(), 10240);
        assert!(b[..3000].iter().all(|b| *b == 7));
        assert!(b[3000..].iter().all(|b| *b == 8));
        assert!(iste("HEAD", "/oge/fixture-1", vec![], vec![], "yerel").contains("X-Alinan: -1"));
        assert_eq!(partiler_oku()[0]["ogeler"][0]["durum"], "geldi");
        for path in ["/kare/../profil.md/1", "/kare/%2e%2e/1", "/kare/C:/1"] {
            assert!(iste("GET", path, vec![], vec![], "yerel").starts_with("HTTP/1.0 404"));
        }
        assert!(crate::goz_is::sira_yonet("duraklat", ""));
        assert!(crate::goz_is::sira_yonet("iptal", "fixture-1"));
        assert_eq!(crate::goz_is::mesgul(), 0);
        let id = is_ekle("Genel", "Türkçe iş", "", "a1b2c3d4", "2026-11-24", false).unwrap();
        assert_eq!(id, "a1b2c3d4");
        assert_eq!(
            metin(VERI.join("isler.md")),
            "# İşler\n\n## Genel\n- [ ] 2026-11-24 · Türkçe iş <!-- a1b2c3d4 -->\n"
        );
        assert!(is_isaretle(&id, true));
        assert!(is_duzenle(&id, Some("Yeni"), Some("Genel"), false));
        assert_eq!(isler()[0]["metin"], "Yeni");
        assert_eq!(isler()[0]["yapildi"], true);
        let slots: Vec<_> = (0..4).map(|_| yukleme_al().unwrap()).collect();
        assert!(yukleme_al().is_none());
        drop(slots);
        assert!(yukleme_al().is_some());
        crate::goz_is::baslat();
        for n in 0..3 {
            assert!(crate::goz_is::link_ekle(
                &format!("https://example.org/{n}"),
                json!({})
            ));
        }
        assert_eq!(crate::goz_is::mesgul(), 3);
        crate::goz_is::sira_yonet("devam", "");
        let son = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while crate::goz_is::mesgul() > 0 && std::time::Instant::now() < son {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(crate::goz_is::mesgul(), 0);
        assert_eq!(incelemeler().as_array().unwrap().len(), 3);
        assert!(
            incelemeler()
                .as_array()
                .unwrap()
                .iter()
                .all(|i| i["yeni"] == true)
        );
        assert!(goruldu(&json!([]), true));
        assert!(
            incelemeler()
                .as_array()
                .unwrap()
                .iter()
                .all(|i| i["yeni"] == false)
        );
        let id = incelemeler()[0]["id"].as_str().unwrap().to_string();
        assert!(gizle(&id, true));
        assert!(inceleme_sil(&id));
        assert_eq!(incelemeler().as_array().unwrap().len(), 2);
        // Geçici hata: kendiliğinden yeniden denenir; aynı link yeniden eklenince tek iş olarak hemen sıraya döner.
        let olana = |ad: &str, f: &dyn Fn() -> bool| {
            let son = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while !f() {
                assert!(std::time::Instant::now() < son, "{ad}");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let durumu = |oid: &str| {
            partiler_oku().iter().flat_map(|p| p["ogeler"].as_array().unwrap().clone()).find(|x| x["oid"] == oid).unwrap()["durum"].clone()
        };
        let bekleyen = || crate::goz_is::bekleyenler().into_iter().find(|x| x["tekrar"] == true);
        assert!(crate::goz_is::link_ekle("https://example.org/gecici", json!({})));
        olana("kendiliğinden", &|| incelemeler().as_array().unwrap().len() == 3);
        assert!(crate::goz_is::link_ekle("https://example.org/hep-gecici", json!({})));
        olana("beklemeye geçer", &|| bekleyen().is_some());
        let oid = s(&bekleyen().unwrap()["oid"]).to_string();
        assert_eq!(crate::goz_is::mesgul(), 0); // bekleyen kapanışı tutmaz
        crate::goz_is::sira_yonet("duraklat", "");
        assert!(crate::goz_is::link_ekle("https://example.org/hep-gecici", json!({})));
        let l = crate::goz_is::bekleyenler();
        assert!(l.len() == 1 && l[0]["oid"] == oid.as_str() && l[0]["tekrar"] == false, "{l:?}");
        crate::goz_is::sira_yonet("devam", "");
        olana("sınırda hata", &|| !hatalar().as_array().unwrap().is_empty());
        olana("parti hata", &|| durumu(&oid) == "hata" && crate::goz_is::mesgul() == 0);
        assert!(!VERI.join("gelen").join(&oid).exists() && hatalar()[0]["url"] == "https://example.org/hep-gecici");
        // Beklerken iptal: geri gelmez. (Elle yeniden deneme yeni öğe açar.)
        assert!(hata_tekrar(&oid) && hatalar().as_array().unwrap().is_empty());
        olana("yeniden bekler", &|| bekleyen().is_some());
        let oid = s(&bekleyen().unwrap()["oid"]).to_string();
        crate::goz_is::iptal(&oid);
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(crate::goz_is::bekleyenler().is_empty() && hatalar().as_array().unwrap().is_empty());
        assert_eq!(durumu(&oid), "iptal");
        // Foto/video tek kopya: hak bitince dosya kalır, elle yeniden denenir, hatayı kaldırmak dosyayı da siler.
        let h = vec![("X-Id", "foto-1".into()), ("X-Tur", "foto".into()), ("X-Ad", "hep-gecici.jpg".into()), ("Content-Length", "3".into())];
        assert!(iste("POST", "/oge", vec![1; 3], h, "yerel").starts_with("HTTP/1.0 200"));
        let foto = VERI.join("gelen/foto-1/veri");
        for _ in 0..2 {
            olana("foto hata", &|| !hatalar().as_array().unwrap().is_empty() && durumu("foto-1") == "hata" && crate::goz_is::mesgul() == 0);
            assert!(foto.exists() && hatalar()[0]["dosya"] == true);
            // İşçi öğeyi bırakmadan basılırsa satır kaybolmaz
            crate::goz_is::D.lock().unwrap().calisan.insert("foto-1".into(), json!({}));
            assert!(!hata_tekrar("foto-1") && hatalar()[0]["id"] == "foto-1");
            crate::goz_is::D.lock().unwrap().calisan.shift_remove("foto-1");
            assert!(hata_tekrar("foto-1") && hatalar().as_array().unwrap().is_empty());
        }
        olana("foto hata", &|| !hatalar().as_array().unwrap().is_empty() && durumu("foto-1") == "hata");
        assert!(hata_sil("foto-1") && !foto.exists() && hatalar().as_array().unwrap().is_empty());
        let h = vec![("X-Id", "foto-2".into()), ("X-Tur", "foto".into()), ("X-Ad", "hep-gecici.jpg".into()), ("Content-Length", "3".into())];
        assert!(iste("POST", "/oge", vec![1; 3], h, "yerel").starts_with("HTTP/1.0 200"));
        olana("foto-2 hata", &|| !hatalar().as_array().unwrap().is_empty() && durumu("foto-2") == "hata");
        crate::goz_is::sira_yonet("hepsini_iptal", "");
        assert!(!VERI.join("gelen/foto-2").exists() && hatalar().as_array().unwrap().is_empty());
        crate::goz_is::kapat();
    }
}
