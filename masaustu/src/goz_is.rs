//! Göz alt süreçleri: yalnız iş varken, iptalde bütün süreç ağacı kapanır.
use std::{
    collections::HashMap,
    io::Write,
    os::windows::process::CommandExt,
    process::{Command, Output, Stdio},
    sync::{LazyLock, Mutex, mpsc},
    time::Duration,
};
thread_local! {static OID: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };}
static ALT: LazyLock<Mutex<HashMap<u32, String>>> = LazyLock::new(Mutex::default);
pub fn agac_oldur(pid: u32) {
    let _ = Command::new("taskkill")
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .creation_flags(0x0800_0000)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}
pub fn komut(cmd: &mut Command, input: Option<String>, sn: u64) -> Result<Output, String> {
    kontrol()?;
    kapanis()?;
    let mut p = cmd
        .creation_flags(0x0800_0000)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let pid = p.id();
    ALT.lock()
        .unwrap()
        .insert(pid, OID.with(|s| s.borrow().clone()));
    if kontrol().is_err() {
        agac_oldur(pid);
    }
    let giris = p.stdin.take();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let yaz = std::thread::spawn(move || {
            if let (Some(mut w), Some(s)) = (giris, input) {
                let _ = w.write_all(s.as_bytes());
            }
        });
        let r = p.wait_with_output();
        let _ = yaz.join();
        let _ = tx.send(r);
    });
    let r = match if sn == 0 {
        rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected)
    } else {
        rx.recv_timeout(Duration::from_secs(sn))
    } {
        Ok(v) => v,
        Err(_) => {
            agac_oldur(pid);
            rx.recv().map_err(|_| "alt süreç kapandı")?
        }
    };
    ALT.lock().unwrap().remove(&pid);
    kapanis()?; // kapanışta öldürülen süreç "başarılı ama eksik" sayılmasın
    r.map_err(|e| e.to_string())
}
fn kapanis() -> Result<(), String> {
    if D.lock().unwrap().dur { Err("kapanıyor".into()) } else { Ok(()) }
}
pub fn calistir(args: &[String], sn: u64) -> Result<Output, String> {
    let mut c = Command::new(&args[0]);
    c.args(&args[1..]);
    komut(&mut c, None, sn)
}

use crate::{
    ai,
    goz::{self, s},
    kabuk::VERI,
};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    sync::{Condvar, OnceLock},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
#[derive(Default)]
pub struct Durum {
    pub sira: VecDeque<String>,
    /// Geçici hatadan sonra vadesini bekleyenler; mesgul() saymaz (kapanışı bekletmez, açılışta yeniden sıraya girer).
    sonra: Vec<(Instant, String)>,
    deneme: HashMap<String, usize>,
    pub calisan: serde_json::Map<String, Value>,
    pub duraklat: bool,
    pub dur: bool,
    pub kaldigi: usize,
    pub sureler: Vec<f64>,
    pub son_hata: String,
    pub dogrula: usize,
    pub yan: usize,
    pub toplu: usize,
    pub toplu_calisiyor: bool,
}
pub static D: LazyLock<Mutex<Durum>> = LazyLock::new(Mutex::default);
static CV: Condvar = Condvar::new();
/// Geçici hatada yeniden deneme araları (sn); bitince hata olur, elle yeniden denenir.
const ARALIK: [f64; 6] = [60., 300., 900., 3600., 10800., 21600.];
fn aralik(n: usize) -> Option<Duration> {
    let sn = ARALIK.get(n)?;
    Some(Duration::from_secs_f64(if crate::kabuk::deneme() { 0.2 } else { *sn }))
}
pub fn simdi() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}
pub fn mesgul() -> usize {
    let d = D.lock().unwrap();
    let n = d.sira.len() + d.calisan.len() + d.dogrula + d.yan;
    if n > 0 {
        n
    } else {
        usize::from(d.toplu > 0 || d.toplu_calisiyor)
    }
}
pub fn bekleyenler() -> Vec<Value> {
    let d = D.lock().unwrap();
    d.sira.iter().map(|id|(id,false)).chain(d.sonra.iter().map(|(_,id)|(id,true))).filter_map(|(id,tekrar)|{let k=VERI.join("gelen").join(id);let m=goz::oku(k.join("meta.json"));if !m.is_object(){return None}let ad=if m["tur"]=="link"{goz::metin(k.join("veri")).trim().chars().take(200).collect::<String>()}else{s(&m["ad"]).into()};Some(json!({"oid":id,"ad":ad,"tur":m["tur"],"kaynak":m["kaynak"].as_str().unwrap_or("telefon"),"istek":m["istek"].as_str().unwrap_or(""),"tekrar":tekrar}))}).collect()
}
pub fn ekle(id: String) {
    D.lock().unwrap().sira.push_back(id);
    CV.notify_one();
}
/// Hata bekleyen öğeyi hemen sıraya alır, deneme hakkı baştan başlar. Zaten sırada ya da işleniyorsa dokunmaz.
pub fn yeniden_sirala(id: &str) {
    let mut d = D.lock().unwrap();
    if d.calisan.contains_key(id) || d.sira.iter().any(|x| x == id) {
        return;
    }
    d.sonra.retain(|x| x.1 != id);
    d.deneme.remove(id);
    d.sira.push_back(id.into());
    CV.notify_one();
}
pub fn iptal(id: &str) -> bool {
    let id: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    if id.is_empty() {
        return false;
    }
    {
        let mut d = D.lock().unwrap();
        if let Some(x) = d.calisan.get_mut(&id) {
            x["iptal"] = json!(true);
            drop(d);
            let pids: Vec<_> = ALT
                .lock()
                .unwrap()
                .iter()
                .filter(|(_, o)| **o == id)
                .map(|(p, _)| *p)
                .collect();
            for p in pids {
                agac_oldur(p)
            }
            return true;
        }
    }
    let k = VERI.join("gelen").join(&id);
    if !k.join("meta.json").exists() {
        return false;
    }
    islendi(&id, &k);
    goz::hata_cikar(&id); // hakkı biten foto/video hata listesinde de durur
    {
        let mut d = D.lock().unwrap();
        d.sira.retain(|x| x != &id);
        d.sonra.retain(|x| x.1 != id);
    }
    goz::parti_durum(&id, "iptal", None, "");
    bosta();
    true
}
pub fn sira_yonet(e: &str, id: &str) -> bool {
    match e {
        "duraklat" => D.lock().unwrap().duraklat = true,
        "devam" => {
            D.lock().unwrap().duraklat = false;
            CV.notify_all()
        }
        "one_al" => {
            let mut d = D.lock().unwrap();
            let x = if let Some(n) = d.sira.iter().position(|x| x == id) {
                d.sira.remove(n).unwrap()
            } else if let Some(n) = d.sonra.iter().position(|x| x.1 == id) {
                d.sonra.remove(n).1
            } else {
                return false;
            };
            d.sira.push_front(x);
            CV.notify_one()
        }
        "iptal" => return iptal(id),
        "hepsini_iptal" => {
            for p in goz::dizinler(VERI.join("gelen")) {
                iptal(&p.file_name().unwrap().to_string_lossy());
            }
        }
        _ => return false,
    }
    bosta();
    true
}
pub fn bosta() {
    crate::goz_bosta();
}
pub fn kapat() {
    let mut d = D.lock().unwrap();
    d.dur = true;
    drop(d);
    CV.notify_all();
    let ids: Vec<_> = ALT.lock().unwrap().keys().copied().collect();
    for p in ids {
        agac_oldur(p)
    }
}
pub fn baslat() {
    static BAS: OnceLock<()> = OnceLock::new();
    BAS.get_or_init(|| {
        let _ = fs::create_dir_all(VERI.join("gelen"));
        let _ = fs::create_dir_all(VERI.join("ilham"));
        for d in goz::dizinler(VERI.join("ilham")) {
            if goz::re(r"^\d{8}-\d{6}$").is_match(&d.file_name().unwrap().to_string_lossy())
                && !d.join("not.md").exists()
                && eski(&d, 600.)
            {
                let _ = fs::remove_dir_all(d);
            }
        }
        let mut say = 0;
        for k in goz::dizinler(VERI.join("gelen")) {
            if k.join("meta.json").exists() {
                let id: String = k.file_name().unwrap().to_string_lossy().into();
                goz::hata_cikar(&id); // hakkı biten foto/video: açılışta yeniden denenir
                ekle(id);
                say += 1
            } else if !k.join("veri.yarim").exists() || eski(&k.join("veri.yarim"), 86400.) {
                let _ = fs::remove_dir_all(k);
            }
        }
        D.lock().unwrap().kaldigi = say;
        goz::parti_toparla();
        for _ in 0..3 {
            std::thread::spawn(isci);
        }
        if !crate::kabuk::deneme() {
            std::thread::spawn(acilis_isleri);
        }
    });
}
fn eski(p: &Path, sn: f64) -> bool {
    p.metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|d| d.as_secs_f64() >= sn)
}
fn islendi(id: &str, k: &Path) {
    D.lock().unwrap().deneme.remove(id);
    let _kilit = goz::KILIT.lock().unwrap();
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(VERI.join("islenen.txt"))
    {
        let _ = write!(f, "{id}\r\n");
    }
    let _ = fs::remove_dir_all(k);
}
pub fn kontrol() -> Result<(), String> {
    let id = OID.with(|x| x.borrow().clone());
    if D.lock()
        .unwrap()
        .calisan
        .get(&id)
        .is_some_and(|x| x["iptal"] == true)
    {
        Err("iptal".into())
    } else {
        Ok(())
    }
}
pub fn adim(ad: &str, bilgi: &str, bitti: bool) -> Result<(), String> {
    kontrol()?;
    let id = OID.with(|x| x.borrow().clone());
    {
        let mut d = D.lock().unwrap();
        if let Some(x) = d.calisan.get_mut(&id) {
            x["adim"] = json!(ad);
            x["adimlar"][ad] = json!({"bilgi":bilgi,"bitti":bitti});
        }
    }
    if !bitti {
        goz::parti_durum(
            &id,
            match ad {
                "dokum" => "dinleniyor",
                "incele" => "inceleniyor",
                _ => "indiriliyor",
            },
            None,
            "",
        )
    }
    Ok(())
}
fn isci() {
    loop {
        let id = {
            let mut d = D.lock().unwrap();
            loop {
                if d.dur {
                    return;
                }
                let t = Instant::now();
                let (gelen, kalan): (Vec<_>, _) = std::mem::take(&mut d.sonra).into_iter().partition(|x| x.0 <= t);
                d.sonra = kalan;
                d.sira.extend(gelen.into_iter().map(|x| x.1));
                if !d.duraklat && !d.sira.is_empty() {
                    break;
                }
                d = match d.sonra.iter().map(|x| x.0).min() {
                    Some(v) => CV.wait_timeout(d, v - t).unwrap().0,
                    None => CV.wait(d).unwrap(),
                };
            }
            let id = d.sira.pop_front().unwrap();
            let m = goz::oku(VERI.join("gelen").join(&id).join("meta.json"));
            if !m.is_object() {
                continue;
            }
            let ad = if !s(&m["ad"]).is_empty() {
                s(&m["ad"]).to_string()
            } else if m["tur"] == "link" {
                goz::link(&goz::metin(VERI.join("gelen").join(&id).join("veri")))
                    .unwrap_or_default()
            } else {
                String::new()
            };
            d.calisan.insert(id.clone(),json!({"id":id,"tur":m["tur"],"ad":if ad.is_empty(){s(&m["tur"])}else{&ad},"istek":s(&m["istek"]),"adim":"indir","adimlar":{}}));
            id
        };
        OID.with(|x| *x.borrow_mut() = id.clone());
        let t = simdi();
        let k = VERI.join("gelen").join(&id);
        let meta = goz::oku(k.join("meta.json"));
        // İptal alt süreci öldürür; o anki hata ne olursa olsun iptaldir, yeniden denenmez.
        let sonuc = isle(&meta, &k).map_err(|e| kontrol().err().unwrap_or(e));
        // Kapanış alt süreci öldürdü: hata sayılmaz, öğe açılışta yeniden sıraya girer (iptal yine işlenir)
        if sonuc.as_ref().is_err_and(|e| e != "iptal") && D.lock().unwrap().dur {
            return;
        }
        let mut vade = None;
        match sonuc {
            Ok((klasor, tekrar)) => {
                islendi(&id, &k);
                if let Some(p) = klasor {
                    let mut d = D.lock().unwrap();
                    d.toplu += 1;
                    d.sureler.push(simdi() - t);
                    if d.sureler.len() > 20 {
                        d.sureler.remove(0);
                    }
                    drop(d);
                    goz::parti_durum(&id, "hazir", p.file_name().and_then(|s| s.to_str()), "")
                } else {
                    goz::parti_durum(&id, "tekrar", tekrar.as_deref(), "")
                }
                D.lock().unwrap().son_hata.clear();
            }
            Err(e) if e == "iptal" => {
                islendi(&id, &k);
                goz::parti_durum(&id, "iptal", None, "")
            }
            Err(e) if e.starts_with("kalici:") => {
                let sebep = e.trim_start_matches("kalici:");
                let _ = goz::hata_kaydet(&meta, &k, sebep);
                islendi(&id, &k);
                goz::parti_durum(&id, "hata", None, sebep)
            }
            Err(e) => {
                let sebep: String = e.chars().take(200).collect();
                {
                    let mut d = D.lock().unwrap();
                    d.son_hata = e.chars().take(300).collect();
                    let n = d.deneme.entry(id.clone()).or_default();
                    vade = aralik(*n);
                    *n += 1;
                }
                if vade.is_some() {
                    goz::parti_durum(&id, "bekliyor", None, &sebep)
                } else {
                    let _ = goz::hata_kaydet(&meta, &k, &sebep);
                    if meta["tur"] == "link" {
                        islendi(&id, &k)
                    } // foto/video tek kopya: dosya kalır, "Yeniden dene" ya da açılış sıraya alır
                    goz::parti_durum(&id, "hata", None, &sebep)
                }
            }
        }
        {
            let mut d = D.lock().unwrap();
            let c = d.calisan.shift_remove(&id);
            // Bu arada iptal geldiyse sıraya dönmez
            if c.is_some_and(|c| c["iptal"] == true) && k.exists() {
                drop(d);
                goz::hata_cikar(&id);
                islendi(&id, &k);
                goz::parti_durum(&id, "iptal", None, "")
            } else if let Some(v) = vade {
                d.sonra.push((Instant::now() + v, id.clone()));
                CV.notify_one()
            }
        }
        OID.with(|x| x.borrow_mut().clear());
        toplu_kontrol();
        bosta();
    }
}
pub fn toplu_kontrol() {
    let n = {
        let mut d = D.lock().unwrap();
        if !d.sira.is_empty()
            || !d.calisan.is_empty()
            || d.dogrula > 0
            || d.toplu == 0
            || d.toplu_calisiyor
        {
            return;
        }
        let n = d.toplu;
        d.toplu = 0;
        d.toplu_calisiyor = true;
        n
    };
    if !crate::kabuk::deneme() {
        if let Err(e) = oruntu_guncelle() {
            crate::kayit(&format!("örüntüler: {e}"))
        }
        let _ = goz::aktar_yaz();
        kaydet(&format!("ilham: {n} gönderi"));
    }
    D.lock().unwrap().toplu_calisiyor = false;
    bosta();
}
pub fn link_ekle(m: &str, ek: Value) -> bool {
    let Some(url) = goz::link(m) else {
        return false;
    };
    let id = crate::sunucu::yeni_id();
    let _k = goz::KILIT.lock().unwrap();
    if ek["yerine"].is_null() {
        for d in goz::dizinler(VERI.join("gelen")) {
            if goz::oku(d.join("meta.json"))["tur"] == "link"
                && goz::link_anahtari(&goz::metin(d.join("veri"))) == goz::link_anahtari(&url)
            {
                drop(_k);
                yeniden_sirala(&d.file_name().unwrap().to_string_lossy());
                return true;
            }
        }
    }
    let d = VERI.join("gelen").join(&id);
    if fs::create_dir_all(&d).is_err() || fs::write(d.join("veri"), &url).is_err() {
        return false;
    }
    let kaynak = ek["kaynak"].as_str().unwrap_or("pc");
    let parti = goz::parti_kaydet(&id, "link", &url, kaynak, "", 0);
    let mut meta = json!({"id":id,"tur":"link","ad":"","istek":goz::istek(m),"kaynak":kaynak});
    if let Some(o) = ek.as_object() {
        meta.as_object_mut().unwrap().extend(o.clone())
    }
    meta["parti"] = json!(parti);
    if goz::yaz(d.join("meta.json"), &meta).is_err() {
        return false;
    }
    drop(_k);
    ekle(id);
    true
}
fn yeni_klasor() -> Result<PathBuf, String> {
    let _k = goz::KILIT.lock().unwrap();
    static SON: Mutex<i64> = Mutex::new(0);
    let mut son = SON.lock().unwrap();
    let mut t = chrono::Local::now().timestamp().max(*son + 1);
    loop {
        let ad = chrono::DateTime::from_timestamp(t, 0)
            .unwrap()
            .with_timezone(&chrono::Local)
            .format("%Y%m%d-%H%M%S")
            .to_string();
        let p = VERI.join("ilham").join(ad);
        if !p.exists() {
            fs::create_dir_all(&p).map_err(|e| e.to_string())?;
            *son = t;
            return Ok(p);
        }
        t += 1
    }
}
pub fn isle(meta: &Value, k: &Path) -> Result<(Option<PathBuf>, Option<String>), String> {
    if meta["tur"] == "link" && meta["yerine"].is_null() {
        let u = goz::link(&goz::metin(k.join("veri"))).unwrap_or_default();
        for d in goz::dizinler(VERI.join("ilham")) {
            if d.join("not.md").exists()
                && goz::link_anahtari(s(&goz::oku(d.join("kaynak.json"))["url"]))
                    == goz::link_anahtari(&u)
            {
                return Ok((None, Some(d.file_name().unwrap().to_string_lossy().into())));
            }
        }
    }
    let d = yeni_klasor()?;
    let r = if crate::kabuk::deneme() {
        deneme_isle(meta, k, &d)
    } else {
        gercek_isle(meta, k, &d)
    };
    if r.is_err() && !d.join("not.md").exists() {
        let _ = fs::remove_dir_all(&d);
    }
    r.map(|_| (Some(d), None))
}
fn deneme_isle(meta: &Value, k: &Path, d: &Path) -> Result<(), String> {
    let u = if meta["tur"] == "link" {
        goz::link(&goz::metin(k.join("veri"))).unwrap_or_default()
    } else {
        String::new()
    };
    if u.contains("hata") {
        return Err("kalici:erişilemez".into());
    }
    let gecici = format!("{u}{}", s(&meta["ad"]));
    if gecici.contains("hep-gecici") || gecici.contains("gecici") && !D.lock().unwrap().deneme.contains_key(s(&meta["id"])) {
        return Err("ağ yok (deneme)".into());
    }
    let sn = std::env::var("GOZ_DENEME_SN")
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(1.2)
        .max(0.);
    for (a, b) in [("indir", "4 MB"), ("dokum", "6 kare"), ("incele", "not.md")] {
        adim(a, "", false)?;
        std::thread::sleep(Duration::from_secs_f64(sn));
        adim(a, b, true)?;
    }
    let kaynaklar: Vec<_> = goz::dizinler(VERI.join("ilham"))
        .into_iter()
        .filter(|p| p != d && p.join("kare1.jpg").exists())
        .collect();
    if !kaynaklar.is_empty() {
        let n = if u.is_empty() { s(&meta["id"]) } else { &u }
            .chars()
            .map(|c| c as usize)
            .sum::<usize>()
            % kaynaklar.len();
        for (i, p) in goz::dosyalar(&kaynaklar[n], "jpg")
            .into_iter()
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("kare"))
            .take(6)
            .enumerate()
        {
            let _ = fs::copy(p, d.join(format!("kare{}.jpg", i + 1)));
        }
    }
    let mut kay = json!({"tur":meta["tur"],"oge":meta["oge"].as_str().unwrap_or(s(&meta["id"])),"goruldu":false,"kaynak":meta["kaynak"].as_str().unwrap_or("telefon"),"parti":meta["parti"],"url":if u.is_empty(){Value::Null}else{json!(u)},"etiketler":["deneme"],"maliyet":{"toplam":0.0}});
    if !s(&meta["istek"]).is_empty() {
        kay["istek"] = meta["istek"].clone()
    }
    goz::yaz(d.join("kaynak.json"), &kay).map_err(|e| e.to_string())?;
    let ad = url::Url::parse(&u)
        .ok()
        .map(|u| format!("{}{}", u.host_str().unwrap_or(""), u.path()))
        .unwrap_or_default();
    goz::atomik(d.join("not.md"),format!("{}**Başlık:** Deneme {ad}\n\n**Ne anlatıyor:** [0:05] Sahte inceleme: deneme kipinde üretildi.\n\n**İşimize yarar mı:** Kısmen, Shorts fabrikası için deneme.\n",istek_basi(s(&meta["istek"])))).map_err(|e|e.to_string())
}
pub fn istek_basi(t: &str) -> String {
    if t.is_empty() {
        String::new()
    } else {
        format!("**Senin notun:** {t}\n\n")
    }
}
/// a[0] = "ffmpeg" | "ffprobe": kurulu kopya, yoksa ilk kullanımda indirilir (ffmpeg.rs).
fn ff(a: &[&str]) -> Result<Output, String> {
    let mut c = Command::new(ff_yol(a[0])?);
    c.args(&a[1..]);
    komut(&mut c, None, 0)
}
fn ff_yol(ad: &str) -> Result<PathBuf, String> {
    if crate::ffmpeg::yol(ad).is_none() {
        adim("indir", crate::kabuk::m("ffmpeg indiriliyor (bir kez, 66 MB)", "downloading ffmpeg (once, 66 MB)"), false)?;
    }
    crate::ffmpeg::hazir(ad)
}
/// yt-dlp: kurulu kopya, yoksa ilk kullanımda indirilir. Birleştirme ve kapak için ffmpeg'in yeri verilir (PATH'te olmayabilir).
fn yt(a: &[&str]) -> Result<Output, String> {
    let f = ff_yol("ffmpeg")?;
    if crate::ffmpeg::ytdlp_yol().is_none() {
        adim("indir", crate::kabuk::m("yt-dlp indiriliyor (bir kez, 24 MB)", "downloading yt-dlp (once, 24 MB)"), false)?;
    }
    let mut c = Command::new(crate::ffmpeg::ytdlp_hazir()?);
    c.arg("--ffmpeg-location").arg(f.parent().unwrap_or(&f)).args(a);
    komut(&mut c, None, 0)
}

const BICIM: &str = "bv*[height<=360]+wa[protocol^=http]/b[height<=360]/wv*+wa/w";
const KUCUK_BICIM: &str = "wv*[height>=144]+wa/w[height<=360]/w";
fn yol(p: &Path) -> String {
    p.to_string_lossy().into()
}
pub fn hata_sinifi(stderr: &str) -> (&'static str, String) {
    let l = stderr
        .lines()
        .rev()
        .find(|l| l.starts_with("ERROR"))
        .unwrap_or(stderr.trim());
    let k = l.to_lowercase();
    // "Unable to download webpage: HTTP Error 404" geçici değildir; öteki kalıcı kalıplar 503 "Service Unavailable" ile karışır, sonra bakılır
    let sinif = if ["http error 404", "http error 410"].iter().any(|s| k.contains(s)) {
        "erisilemez"
    } else if [
        "timed out",
        "unable to download webpage",
        "getaddrinfo",
        "connection",
        "temporarily",
        "http error 5",
        "network",
    ]
    .iter()
    .any(|s| k.contains(s))
    {
        "gecici"
    } else if [
        "not available",
        "unavailable",
        "private",
        "removed",
        "does not exist",
        "deleted",
        "has been terminated",
    ]
    .iter()
    .any(|s| k.contains(s))
    {
        "erisilemez"
    } else if [
        "login",
        "logged-in",
        "sign in",
        "cookies",
        "authentication",
        "age-restricted",
        "confirm your age",
    ]
    .iter()
    .any(|s| k.contains(s))
    {
        "giris"
    } else {
        "sayfa"
    };
    (sinif, l.into())
}
/// Dönen: (kare sayısı, Python ya da gallery-dl eksik mi).
fn galeri(u: &str, d: &Path, n: usize) -> Result<(usize, bool), String> {
    let ham = d.join("galeri");
    let mut c = python();
    c.args(["-m", "gallery_dl", "-D"]).arg(&ham).args([
        "--range",
        &format!("1-{n}"),
        "-o",
        "videos=false",
        u,
    ]);
    let eksik = match komut(&mut c, None, 0) {
        Ok(o) => python_eksik(&o),
        Err(_) => {
            kontrol()?;
            true
        }
    };
    if u.contains("instagram.com") && fs::read_dir(&ham).map_or(true, |mut i| i.next().is_none()) {
        let r = goz::re(r"instagram\.com/(?:[^/]+/)?(p|reel|tv)/([\w-]+)");
        if let Some(m) = r.captures(u) {
            if let Ok(b) = ai::indir(
                &format!(
                    "https://www.instagram.com/{}/{}/embed/captioned/",
                    &m[1], &m[2]
                ),
                6_000_000,
            ) {
                let t = String::from_utf8_lossy(&b);
                if let Some(i) = t.find("edge_sidecar_to_children") {
                    let _ = fs::create_dir_all(&ham);
                    let r = goz::re(r#"display_url\\":\\"(.*?)\\""#);
                    for (i, c) in r.captures_iter(&t[i..]).take(n).enumerate() {
                        let decode = |s: &str| serde_json::from_str::<String>(&format!("\"{s}\""));
                        if let Ok(a) = decode(&c[1]) {
                            if let Ok(u) = decode(&a) {
                                if let Ok(b) = ai::indir(&u, 12_000_000) {
                                    let _ = fs::write(ham.join(format!("{:02}.jpg", i + 1)), b);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let mut images: Vec<_> = fs::read_dir(&ham)
        .into_iter()
        .flatten()
        .flatten()
        .map(|x| x.path())
        .collect();
    images.sort();
    let mut say = 0;
    for p in images {
        if ["jpg", "jpeg", "png", "webp"].contains(
            &p.extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
                .as_str(),
        ) && say < n
        {
            say += 1;
            ff(&[
                "ffmpeg",
                "-y",
                "-loglevel",
                "error",
                "-i",
                &yol(&p),
                "-vf",
                "scale='min(480,iw)':-2",
                &yol(&d.join(format!("kare{say}.jpg"))),
            ])?;
        }
    }
    let _ = fs::remove_dir_all(ham);
    Ok((say, eksik))
}
/// py -3.13 bulunamadı ("No suitable Python runtime" / "No runtime installed") ya da gallery_dl kurulu değil.
fn python_eksik(o: &Output) -> bool {
    let h = String::from_utf8_lossy(&o.stderr);
    !o.status.success() && (["No module named", "No suitable Python runtime", "No runtime"].iter().any(|s| h.contains(s)))
}
// Küçük HTML ayrıştırıcı: script/style ve gezinme içeriğini atlar, meta + paragraf metnini toplar.
fn html_unescape(t: &str) -> String {
    static TABLO: LazyLock<Value> =
        LazyLock::new(|| serde_json::from_str(HTML_TABLO).expect("HTML5 tablosu"));
    goz::re(r"&(#[0-9]+;?|#[xX][0-9a-fA-F]+;?|[^\t\n\x0c <&#;]{1,32};?)")
        .replace_all(t, |c: &regex::Captures| {
            let ad = &c[1];
            if let Some(n) = ad.strip_prefix('#') {
                let n = n.trim_end_matches(';');
                let n = if n.starts_with(['x', 'X']) {
                    u32::from_str_radix(&n[1..], 16)
                } else {
                    n.parse()
                }
                .unwrap_or(u32::MAX);
                if let Some(v) = TABLO["ozel"][n.to_string()].as_str() {
                    return v.to_string();
                }
                if TABLO["gecersiz"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|v| v.as_u64() == Some(n as u64))
                {
                    return String::new();
                }
                return char::from_u32(n).unwrap_or('\u{fffd}').to_string();
            }
            if let Some(v) = TABLO["adlar"][ad].as_str() {
                return v.to_string();
            }
            for (i, _) in ad.char_indices().rev() {
                if i > 1 {
                    if let Some(v) = TABLO["adlar"][&ad[..i]].as_str() {
                        return format!("{v}{}", &ad[i..]);
                    }
                }
            }
            format!("&{ad}")
        })
        .into_owned()
}
fn html_coz(t: &str) -> (Value, String) {
    let tag = goz::re(r#"(?s)<!--.*?-->|<(?:[^'">]|'[^']*'|"[^"]*")*>|[^<]+"#);
    let attrs = goz::re(r#"([\w:-]+)\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))"#);
    let mut meta = serde_json::Map::new();
    let (mut baslik, mut parca, mut icinde, mut derin) =
        (String::new(), vec![], String::new(), 0usize);
    let mut ana = None;
    let decode = html_unescape;
    for m in tag.find_iter(t) {
        let v = m.as_str();
        if v.starts_with('<') {
            if v.starts_with("<!") || v.starts_with("<?") {
                continue;
            }
            let kapan = v.starts_with("</");
            let ad = v
                .trim_start_matches(['<', '/'])
                .split(|c: char| c.is_whitespace() || c == '/' || c == '>')
                .next()
                .unwrap_or("")
                .to_lowercase();
            let atla = [
                "script", "style", "noscript", "svg", "nav", "footer", "header", "form", "button",
                "aside",
            ]
            .contains(&ad.as_str());
            if kapan {
                if atla {
                    derin = derin.saturating_sub(1)
                }
            } else {
                if atla {
                    derin += 1
                }
                if ["article", "main"].contains(&ad.as_str()) && ana.is_none() {
                    ana = Some(parca.len())
                }
                if ad == "meta" {
                    let mut a = std::collections::HashMap::new();
                    for c in attrs.captures_iter(v) {
                        a.insert(
                            c[1].to_lowercase(),
                            decode(
                                c.get(2)
                                    .or_else(|| c.get(3))
                                    .or_else(|| c.get(4))
                                    .unwrap()
                                    .as_str(),
                            ),
                        );
                    }
                    if let (Some(k), Some(v)) = (
                        a.get("property").or_else(|| a.get("name")),
                        a.get("content"),
                    ) {
                        if !k.is_empty() && !v.is_empty() {
                            meta.insert(k.to_lowercase(), json!(v));
                        }
                    }
                }
                icinde = ad;
            }
        } else if derin == 0 {
            let v = decode(v).split_whitespace().collect::<Vec<_>>().join(" ");
            if v.is_empty() {
                continue;
            }
            if icinde == "title" && baslik.is_empty() {
                baslik = v
            } else if [
                "p",
                "h1",
                "h2",
                "h3",
                "li",
                "td",
                "pre",
                "code",
                "blockquote",
            ]
            .contains(&icinde.as_str())
                && v.chars().count() > 2
            {
                parca.push(v)
            }
        }
    }
    let mut m = Value::Object(meta);
    if m["og:title"].is_null() {
        m["og:title"] = json!(baslik)
    }
    let metin = parca[ana.unwrap_or(0)..]
        .join("\n")
        .chars()
        .take(9000)
        .collect();
    (m, metin)
}
fn sayfa(u: &str, d: &Path) -> Result<(Value, usize, String), String> {
    use std::io::Read;
    let mut r = ai::istemci(20)?
        .get(u)
        .header("User-Agent", "Mozilla/5.0 (compatible; Goz/1.0)")
        .header("Accept-Language", "tr,en;q=0.8")
        .send()
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| match e.status().map(|k| k.as_u16()) {
            Some(404 | 410) => "kalici:erişilemez".into(),
            _ => e.to_string(),
        })?;
    let tip = r
        .headers()
        .get("Content-Type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("html")
        .to_string();
    if !tip.contains("html") {
        return Ok((json!({}), 0, String::new()));
    }
    let charset = goz::re(r#"(?i)charset\s*=\s*["']?([^\s;"']+)"#)
        .captures(&tip)
        .map(|c| c[1].to_lowercase())
        .unwrap_or_else(|| "utf-8".into());
    let mut b = vec![];
    (&mut r)
        .take(3_000_000)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    let t = if ["iso-8859-1", "latin-1", "latin1"].contains(&charset.as_str()) {
        b.iter().map(|b| *b as char).collect()
    } else {
        let enc = encoding_rs::Encoding::for_label(charset.as_bytes())
            .ok_or("sayfa kodlaması desteklenmiyor")?;
        enc.decode_without_bom_handling(&b).0.into_owned()
    };
    let (m, t) = html_coz(&t);
    let url = url::Url::parse(u).map_err(|e| e.to_string())?;
    let mut n = 0;
    if let Some(img) = m["og:image"].as_str() {
        if let Ok(img) = url.join(img) {
            if let Ok(b) = ai::indir(img.as_str(), 6_000_000) {
                let p = d.join("kapak.img");
                fs::write(&p, b).map_err(|e| e.to_string())?;
                let _ = ff(&[
                    "ffmpeg",
                    "-y",
                    "-loglevel",
                    "error",
                    "-i",
                    &yol(&p),
                    "-vf",
                    "scale='min(480,iw)':-2",
                    &yol(&d.join("kare1.jpg")),
                ]);
                n = usize::from(d.join("kare1.jpg").exists());
                let _ = fs::remove_file(p);
            }
        }
    }
    let desc = m
        .get("og:description")
        .or_else(|| m.get("description"))
        .cloned()
        .unwrap_or(Value::Null);
    if t.chars().count() < 200 && s(&desc).is_empty() {
        return Ok((json!({}), n, String::new()));
    }
    goz::atomik(d.join("sayfa.txt"), t).map_err(|e| e.to_string())?;
    let host = url.host_str().unwrap_or("");
    let tur = if ["github.com", "gitlab.com", "codeberg.org"]
        .iter()
        .any(|h| host.ends_with(h))
        && url.path().split('/').filter(|s| !s.is_empty()).count() == 2
    {
        "Repo"
    } else {
        "Makale"
    };
    Ok((
        json!({"title":m["og:title"],"description":desc,"site":m["og:site_name"].as_str().unwrap_or(host.trim_start_matches("www."))}),
        n,
        tur.into(),
    ))
}
fn gercek_isle(meta: &Value, k: &Path, d: &Path) -> Result<(), String> {
    let tur = s(&meta["tur"]);
    let yerine = s(&meta["yerine"]);
    let mut hafif = tur == "link"
        && yerine.is_empty()
        && crate::kabuk::ayar_oku()
            .get("tasarruf")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    let istek = if !s(&meta["istek"]).is_empty() {
        s(&meta["istek"]).into()
    } else if tur == "link" {
        goz::istek(&goz::metin(k.join("veri")))
    } else {
        String::new()
    };
    let mut kay = json!({"tur":tur,"oge":meta["oge"].as_str().unwrap_or(s(&meta["id"])),"goruldu":false,"kaynak":meta["kaynak"].as_str().unwrap_or("telefon"),"parti":meta["parti"]});
    if !istek.is_empty() {
        kay["istek"] = json!(istek)
    }
    if hafif {
        kay["hafif"] = json!(true)
    }
    let (mut bilgi, mut video, mut n, mut sayfa_tip) = (json!({}), None, 0usize, String::new());
    adim("indir", "", false)?;
    if tur == "link" {
        let u = goz::link(&goz::metin(k.join("veri"))).ok_or("link bulunamadı")?;
        kay["url"] = json!(u);
        let host = url::Url::parse(&u)
            .ok()
            .and_then(|u| {
                u.host_str()
                    .map(|s| s.trim_start_matches("www.").to_string())
            })
            .unwrap_or_default();
        let out = yol(&d.join("video.%(ext)s"));
        let mut eksik = false;
        if ["github.com", "gitlab.com", "codeberg.org"].contains(&host.as_str()) {
            sayfa_tip = "dogrudan".into()
        } else if u.contains("/p/") {
        } else if hafif {
            yt(
                &[
                    "-f",
                    KUCUK_BICIM,
                    "--match-filter",
                    "duration<=180",
                    "--merge-output-format",
                    "mp4",
                    "--write-info-json",
                    "-o",
                    &out,
                    &u,
                ],
            )?;
            if d.join("video.mp4").exists() {
                video = Some(d.join("video.mp4"));
                hafif = false;
                kay.as_object_mut().unwrap().shift_remove("hafif");
                kay["kucuk"] = json!(true)
            } else {
                for p in fs::read_dir(d)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.file_name()
                            .unwrap()
                            .to_string_lossy()
                            .starts_with("video.")
                    })
                {
                    let _ = fs::remove_file(p);
                }
                yt(
                    &[
                        "--skip-download",
                        "--write-info-json",
                        "--write-thumbnail",
                        "--convert-thumbnails",
                        "jpg",
                        "-o",
                        &out,
                        &u,
                    ],
                )?;
                for uz in ["jpg", "webp", "png"] {
                    let p = d.join(format!("video.{uz}"));
                    if p.exists() {
                        ff(&[
                            "ffmpeg",
                            "-y",
                            "-loglevel",
                            "error",
                            "-i",
                            &yol(&p),
                            "-vf",
                            "scale='min(480,iw)':-2",
                            &yol(&d.join("kare1.jpg")),
                        ])?;
                        let _ = fs::remove_file(p);
                        break;
                    }
                }
                n = usize::from(d.join("kare1.jpg").exists());
                if !d.join("video.info.json").exists() {
                    sayfa_tip = "sayfa".into()
                }
            }
        } else {
            let r = yt(
                &[
                    "-f",
                    BICIM,
                    "--merge-output-format",
                    "mp4",
                    "--write-info-json",
                    "-o",
                    &out,
                    &u,
                ],
            )?;
            if d.join("video.mp4").exists() {
                video = Some(d.join("video.mp4"))
            } else {
                let (sinif, l) = hata_sinifi(&String::from_utf8_lossy(&r.stderr));
                if sinif == "gecici" {
                    return Err(format!("{}: {l}", crate::kabuk::m("indirilemedi (ağ)", "download failed (network)")));
                }
                if sinif == "erisilemez" {
                    return Err("kalici:erişilemez".into());
                }
                sayfa_tip = sinif.into();
            }
        }
        if sayfa_tip != "dogrudan"
            && video.is_none()
            && !(hafif && !u.contains("/p/") && sayfa_tip.is_empty())
        {
            (n, eksik) = galeri(
                &u,
                d,
                if u.contains("/p/") {
                    10
                } else if hafif {
                    1
                } else {
                    6
                },
            )?;
            if n > 0 {
                sayfa_tip.clear()
            }
        }
        if !sayfa_tip.is_empty() || (video.is_none() && n == 0 && !hafif) {
            let (b, k, t) = sayfa(&u, d)?;
            if b.as_object().is_none_or(|o| o.is_empty()) {
                return Err(format!(
                    "kalici:{}",
                    if sayfa_tip == "giris" {
                        "giriş istiyor"
                    } else if eksik {
                        crate::kabuk::m("Python 3.13 + gallery-dl gerekli", "Needs Python 3.13 + gallery-dl")
                    } else {
                        "desteklenmiyor"
                    }
                ));
            }
            bilgi = b;
            n = k;
            kay["sayfa"] = json!(t);
            if sayfa_tip == "giris" {
                kay["not"] = json!("video giriş istiyor; sayfa bilgisiyle incelendi")
            }
        }
        let p = d.join("video.info.json");
        if p.exists() {
            let b = goz::oku(&p);
            for k in [
                "title",
                "uploader",
                "channel",
                "duration",
                "view_count",
                "like_count",
                "description",
            ] {
                bilgi[k] = b[k].clone()
            }
            let _ = fs::remove_file(p);
        }
    } else if tur == "foto" {
        fs::copy(k.join("veri"), d.join("kare1.jpg")).map_err(|e| e.to_string())?;
        n = 1
    } else if tur == "video" {
        let ad = Path::new(s(&meta["ad"]));
        let uz = ad
            .extension()
            .and_then(|s| s.to_str())
            .filter(|s| {
                !s.is_empty() && s.len() <= 16 && s.bytes().all(|b| b.is_ascii_alphanumeric())
            })
            .unwrap_or("mp4");
        let p = d.join(format!("video.{uz}"));
        fs::copy(k.join("veri"), &p).map_err(|e| e.to_string())?;
        video = Some(p)
    } else {
        return Err(format!("bilinmeyen tür: {tur}"));
    }
    let boy = fs::read_dir(d)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum::<u64>();
    adim(
        "indir",
        &if boy > 1_000_000 {
            format!("{:.0} MB", boy as f64 / 1e6)
        } else {
            format!("{} KB", boy / 1000)
        },
        true,
    )?;
    adim("dokum", "", false)?;
    let (mut sure, mut uzun, mut dokum) = (0., false, "(ses yok)".to_string());
    if let Some(v) = &video {
        let r = ff(&[
            "ffprobe",
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
            &yol(v),
        ])?;
        sure = String::from_utf8_lossy(&r.stdout)
            .trim()
            .parse()
            .unwrap_or(30.);
        uzun = sure > 90.;
        n = if uzun { 10 } else { 6 };
        for i in 0..n {
            ff(&[
                "ffmpeg",
                "-y",
                "-loglevel",
                "error",
                "-ss",
                &format!("{:.2}", sure * (i as f64 + 0.5) / n as f64),
                "-i",
                &yol(v),
                "-frames:v",
                "1",
                "-vf",
                "scale=480:-2",
                &yol(&d.join(format!("kare{}.jpg", i + 1))),
            ])?;
        }
        dokum = dokum_cikar(v, uzun);
        kay["uzun"] = json!(uzun)
    }
    if tur != "foto" && !hafif && kay["sayfa"].is_null() {
        goz::atomik(d.join("dokum.txt"), dokum).map_err(|e| e.to_string())?
    }
    adim(
        "dokum",
        &if hafif || !kay["sayfa"].is_null() {
            "atlandı".into()
        } else {
            format!("{n} kare")
        },
        true,
    )?;
    goz::yaz(d.join("kaynak.json"), &kay).map_err(|e| e.to_string())?;
    goz::yaz(d.join("bilgi.json"), &bilgi).map_err(|e| e.to_string())?;
    adim("incele", "", false)?;
    let mut dos = format!(
        "- {}: gönderiden alınmış görseller{}",
        if n > 1 {
            format!("kare1.jpg ... kare{n}.jpg")
        } else {
            "kare1.jpg".into()
        },
        if video.is_some() {
            format!(" (video {:.0} sn, eşit aralıklı kareler)", sure)
        } else {
            String::new()
        }
    );
    if hafif {
        dos="- HAFİF İNCELEME: veri tasarrufu için video indirilmedi; yalnız başlık/açıklama ve kapak var. Videoyu görmüş gibi yazma; bilmediğin yerde \"videoya bakılmadı\" de.".into();
        if n > 0 {
            dos.push_str("\n- kare1.jpg: kapak görseli")
        }
    } else if !kay["sayfa"].is_null() {
        dos = format!(
            "- SAYFA MODU ({}): video yok; \"Sayfa metni\" sayfanın okunabilir metni{}. Biçim bölümünü atla.{}",
            s(&kay["sayfa"]),
            if n > 0 {
                ", kare1.jpg sayfanın kapak görseli"
            } else {
                ""
            },
            if !kay["not"].is_null() {
                " Video giriş istediği için alınamadı; videoyu görmüş gibi yazma."
            } else {
                ""
            }
        )
    } else if tur != "foto" {
        dos.push_str("\n- dokum.txt: konuşma dökümü (\"(ses yok)\" ise gönderide ses yok)")
    }
    if uzun {
        dos.push_str(&format!("\n- UZUN VİDEO ({:.0} sn): döküm \"[m:ss] metin\" bölümlerinde. \"Ne anlatıyor\" bölümünü zaman damgalı ana noktalar olarak yaz: en çok 6 nokta, her biri \"[m:ss] nokta\", aralarında \" · \".",sure))
    }
    dos.push_str(&istek_satiri(&istek));
    for p in fs::read_dir(d)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("video.")
        })
    {
        let _ = fs::remove_file(p);
    }
    let (not, ku, et, iddia) = incele_api(d, tur, &dos, n)?;
    kontrol()?;
    kay["etiketler"] = json!(et);
    kay["maliyet"] = json!({"toplam":ku["dolar"]});
    if !iddia.is_empty() {
        kay["dogrulaniyor"] = json!(true)
    }
    goz::yaz(d.join("kaynak.json"), &kay).map_err(|e| e.to_string())?;
    goz::atomik(
        d.join("not.md"),
        format!(
            "{}{}{}",
            if hafif {
                "_Hafif inceleme (video indirilmedi)._\n\n"
            } else {
                ""
            },
            istek_basi(&istek),
            not
        ),
    )
    .map_err(|e| e.to_string())?;
    goz::yaz(d.join("kullanim.json"), &ku).map_err(|e| e.to_string())?;
    {
        let _p = goz::PROFIL_KILIT.lock().unwrap();
        if !yerine.is_empty() {
            goz::profilden_cikar(yerine)?
        }
        let b = goz::notu_coz(&not);
        goz::gonderilen_ekle(
            d.file_name().unwrap().to_str().unwrap(),
            &goz::kanal(&kay, &bilgi),
            &if s(&b["baslik"]).is_empty() {
                s(&b["konu"]).chars().take(80).collect::<String>()
            } else {
                s(&b["baslik"]).to_string()
            },
        )?;
    }
    if goz::gecerli_id(yerine) && d != VERI.join("ilham").join(yerine) {
        let _ = fs::remove_dir_all(VERI.join("ilham").join(yerine));
    }
    if !iddia.is_empty() {
        dogrulama_ekle(d.to_path_buf(), iddia)
    }
    adim("incele", "not.md", true)
}
pub fn istek_satiri(t: &str) -> String {
    if t.is_empty() {
        String::new()
    } else {
        format!(
            "\n- KULLANICININ NOTU (gönderirken yazdı): \"{t}\". İncelemeyi buna göre yap: bu noktayı gönderide ara ve \"Ne anlatıyor\"da ona ayrıca yer ver; \"İşimize yarar mı\" bu notu doğrudan ele alsın (ne yapacağız, nasıl). Gönderide bu konu yoksa bunu açıkça söyle."
        )
    }
}
pub fn incele_api(
    d: &Path,
    tur: &str,
    dosyalar: &str,
    n: usize,
) -> Result<(String, Value, Vec<String>, String), String> {
    use base64::Engine;
    let mut icerik = vec![];
    for i in 1..=n {
        if let Ok(b) = fs::read(d.join(format!("kare{i}.jpg"))) {
            icerik.push(json!({"type":"image","source":{"type":"base64","media_type":"image/jpeg","data":base64::engine::general_purpose::STANDARD.encode(b)}}));
        }
    }
    let id = d.file_name().unwrap().to_string_lossy();
    let mut et = std::collections::BTreeSet::new();
    for k in goz::dizinler(VERI.join("ilham")) {
        for e in goz::oku(k.join("kaynak.json"))["etiketler"]
            .as_array()
            .into_iter()
            .flatten()
        {
            et.insert(s(e).to_string());
        }
    }
    let ek = |f: &str, bas: &str| {
        if d.join(f).exists() {
            format!("{bas}:\n{}\n\n", goz::metin(d.join(f)))
        } else {
            String::new()
        }
    };
    let orun = goz::oruntuler();
    let bilgi = goz::metin(d.join("bilgi.json"));
    icerik.push(json!({"type":"text","text":format!("Tür: {tur}\nTarih: {}-{}-{}\nKlasör adı: {id}\n{dosyalar}\n\nbilgi.json:\n{}\n\n{}{}{} — ilgi örüntüleri:\n{}\n\nVar olan konu etiketleri (uyanı kullan, gerekirse yenisini aç): {}",&id[..4],&id[4..6],&id[6..8],if bilgi.is_empty(){"{}"}else{&bilgi},ek("dokum.txt","Döküm"),ek("sayfa.txt","Sayfa metni"),goz::kim(),if orun.is_empty(){"(henüz yok)"}else{&orun},if et.is_empty(){"(yok)".into()}else{et.into_iter().collect::<Vec<_>>().join(", ")})}));
    let p = include_str!("../../pc/prompts/inceleme.md")
        .replace("{ad}", &goz::kim())
        .replace(
            "{projeler}",
            &goz::kisi()["projeler"]
                .as_array()
                .unwrap()
                .iter()
                .map(goz::s)
                .collect::<Vec<_>>()
                .join(", "),
        )
        .replace("{dil}", goz::dil());
    let y = ai::cagir(
        json!({"model":ai::MODEL,"max_tokens":8000,"output_config":{"effort":"low"},"betas":["server-side-fallback-2026-07-01"],"fallbacks":"default","system":[{"type":"text","text":p,"cache_control":{"type":"ephemeral"}}],"messages":[{"role":"user","content":icerik}]}),
    )?;
    let m = ai::metin(&y);
    let blok = |ad: &str| {
        goz::re(&format!("(?s)<{ad}>\\s*(.*?)\\s*</{ad}>"))
            .captures(&m)
            .map(|c| c[1].to_string())
    };
    let nt = blok("not_md").ok_or("API yanıtı beklenen biçimde değil")?;
    let et = blok("etiketler")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .take(3)
        .map(String::from)
        .collect();
    let mut iddia = blok("dogrula").unwrap_or_default();
    if ["yok", "-", "none", ""].contains(&iddia.to_lowercase().trim_matches('.')) {
        iddia.clear()
    }
    Ok((
        nt + "\n",
        ai::maliyet(&[y], false),
        et,
        iddia.chars().take(300).collect(),
    ))
}

fn python() -> Command {
    if let Some(p) = std::env::var_os("MOORLINE_WHISPER_PY") {
        let p = PathBuf::from(p);
        let normal = p.with_file_name("python.exe");
        Command::new(if normal.exists() { normal } else { p })
    } else {
        let mut c = Command::new("py");
        c.arg("-3.13");
        c
    }
}
struct Whisper {
    p: std::process::Child,
    cikis: mpsc::Receiver<String>,
    son: f64,
}
static WHISPER: Mutex<Option<Whisper>> = Mutex::new(None);
pub fn dokum_cikar(p: &Path, zaman: bool) -> String {
    use std::io::{BufRead, BufReader};
    let mut w = WHISPER.lock().unwrap();
    if w.as_mut()
        .is_none_or(|w| w.p.try_wait().ok().flatten().is_some())
    {
        let mut c = python();
        if let Some(f) = crate::ffmpeg::yol("ffmpeg") {
            c.env("MOORLINE_FFMPEG", f);
        }
        let r = c
            .args(["-u", "-c", WHISPER_BETIK])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000)
            .spawn();
        let Ok(mut p) = r else {
            return "(döküm çıkarılamadı: Python yok)".into();
        };
        let stdout = p.stdout.take().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for l in BufReader::new(stdout).lines() {
                let Ok(l) = l else { break };
                if tx.send(l).is_err() {
                    break;
                }
            }
        });
        *w = Some(Whisper {
            p,
            cikis: rx,
            son: simdi(),
        });
    }
    let x = w.as_mut().unwrap();
    let pid = x.p.id();
    ALT.lock()
        .unwrap()
        .insert(pid, OID.with(|o| o.borrow().clone()));
    let r = (|| {
        writeln!(
            x.p.stdin.as_mut().unwrap(),
            "{}",
            json!({"video":p,"zaman":zaman})
        )
        .map_err(|_| ())?;
        x.p.stdin.as_mut().unwrap().flush().map_err(|_| ())?;
        let l = x
            .cikis
            .recv_timeout(Duration::from_secs(if zaman { 900 } else { 300 }))
            .map_err(|_| ())?;
        serde_json::from_str::<Value>(&l).map_err(|_| ())
    })();
    ALT.lock().unwrap().remove(&pid);
    let m = match r {
        Ok(v) => v["metin"]
            .as_str()
            .map(String::from)
            .unwrap_or_else(|| format!("(döküm çıkarılamadı: {})", s(&v["hata"]))),
        Err(_) => {
            agac_oldur(pid);
            *w = None;
            "(döküm çıkarılamadı: zaman aşımı)".into()
        }
    };
    if let Some(w) = w.as_mut() {
        w.son = simdi()
    }
    drop(w);
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(301));
        if let Ok(mut w) = WHISPER.try_lock() {
            if w.as_ref().is_some_and(|x| simdi() - x.son >= 300.) {
                if let Some(mut x) = w.take() {
                    agac_oldur(x.p.id());
                    let _ = x.p.wait();
                }
            }
        }
    });
    m
}
pub fn dogru_degistir(m: &str, yeni: &str) -> String {
    let mut sonuc = String::new();
    let mut atla = false;
    let mut degisti = false;
    for l in m.split_inclusive('\n') {
        if !degisti && l.starts_with("**Doğru mu:**") {
            sonuc.push_str(&format!("**Doğru mu:** {yeni}"));
            if l.ends_with('\n') {
                sonuc.push('\n')
            }
            atla = true;
            degisti = true;
        } else if atla && !l.trim().is_empty() && !l.starts_with("**") {
        } else {
            atla = false;
            sonuc.push_str(l)
        }
    }
    sonuc
}
pub fn dogrulama_ekle(d: PathBuf, iddia: String) {
    type Is = (PathBuf, String);
    static TX: OnceLock<mpsc::Sender<Is>> = OnceLock::new();
    let tx = TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Is>();
        let rx = std::sync::Arc::new(Mutex::new(rx));
        for _ in 0..2 {
            let rx = rx.clone();
            std::thread::spawn(move || {
                loop {
                    let Ok((d, iddia)) = rx.lock().unwrap().recv() else {
                        break;
                    };
                    dogrula(&d, &iddia);
                    D.lock().unwrap().dogrula -= 1;
                    toplu_kontrol();
                    bosta();
                }
            });
        }
        tx
    });
    D.lock().unwrap().dogrula += 1;
    if tx.send((d, iddia)).is_err() {
        D.lock().unwrap().dogrula -= 1;
    }
}
fn dogrula(d: &Path, iddia: &str) {
    let sonuc = (|| -> Result<(), String> {
        let not = goz::metin(d.join("not.md"));
        let istem = format!(
            "Bir sosyal medya gönderisinin incelemesi aşağıda. Doğrulanacak iddia/araç: {iddia}\nweb_search ile doğrula (en çok 2 arama). {} 2-4 cümlelik tek paragraf yaz: doğru mu, abartı/eksik var mı, emin değilsen \"doğrulanmadı\". Paragrafın sonuna \"Kaynaklar: <url>, <url>\" ekle (en çok 3, yalnız gerçekten dayandığın sayfalar). Yalnız paragrafı yaz, başlık ya da etiket yazma.\n\nİnceleme:\n{not}",
            goz::dil()
        );
        let mut mesaj = vec![json!({"role":"user","content":istem})];
        let mut ys = vec![];
        for _ in 0..3 {
            let y = ai::cagir(
                json!({"model":ai::HAIKU,"max_tokens":3000,"tools":[{"type":"web_search_20250305","name":"web_search","max_uses":2}],"messages":mesaj}),
            )?;
            let pause = y["stop_reason"] == "pause_turn";
            mesaj.push(json!({"role":"assistant","content":y["content"]}));
            ys.push(y);
            if !pause {
                break;
            }
        }
        let mut yeni = ai::metin(ys.last().unwrap())
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        yeni = goz::re(r"^\**Doğru mu:?\**:?\s*")
            .replace(&yeni, "")
            .into_owned();
        if !yeni.contains("Kaynaklar:") {
            let mut atif = vec![];
            let mut sonuc = vec![];
            for y in &ys {
                for b in y["content"].as_array().into_iter().flatten() {
                    for c in b["citations"].as_array().into_iter().flatten() {
                        if let Some(u) = c["url"].as_str() {
                            atif.push(u.to_string())
                        }
                    }
                    if b["type"] == "web_search_tool_result" {
                        for c in b["content"].as_array().into_iter().flatten() {
                            if let Some(u) = c["url"].as_str() {
                                sonuc.push(u.to_string())
                            }
                        }
                    }
                }
            }
            if atif.is_empty() {
                atif = sonuc.into_iter().take(2).collect()
            }
            let mut unique = vec![];
            for a in atif {
                if !unique.contains(&a) {
                    unique.push(a)
                }
            }
            unique.truncate(3);
            if !unique.is_empty() {
                yeni.push_str(&format!(" Kaynaklar: {}", unique.join(", ")))
            }
        }
        if !yeni.is_empty() && d.join("not.md").exists() {
            goz::atomik(
                d.join("not.md"),
                dogru_degistir(&goz::metin(d.join("not.md")), &yeni),
            )
            .map_err(|e| e.to_string())?
        }
        let kd = ai::maliyet(&ys, true);
        let mut k = goz::oku(d.join("kullanim.json"));
        if k.is_object() {
            k["dogrulama_dolar"] = kd["dolar"].clone();
            k["arama"] = kd["arama"].clone();
            k["dogrulama_giris"] = kd["giris"].clone();
            k["dolar"] = json!(goz::yuvarla(
                k["dolar"].as_f64().unwrap_or(0.) + kd["dolar"].as_f64().unwrap_or(0.)
            ));
            goz::yaz(d.join("kullanim.json"), &k).map_err(|e| e.to_string())?;
            goz::toplam_guncelle(d, k["dolar"].as_f64(), 0.)?;
        }
        Ok(())
    })();
    if let Err(e) = sonuc {
        crate::kayit(&format!("doğrulama: {e}"))
    }
    let _ = goz::kaynak_guncelle(d, json!({"dogrulaniyor":null}));
}
pub fn yeniden_incele(id: &str) -> bool {
    if !goz::gecerli_id(id) {
        return false;
    }
    let d = VERI.join("ilham").join(id);
    let k = goz::oku(d.join("kaynak.json"));
    if !s(&k["url"]).is_empty() {
        return link_ekle(
            s(&k["url"]),
            json!({"yerine":id,"oge":k["oge"],"istek":k["istek"].as_str().unwrap_or("")}),
        );
    }
    if crate::kabuk::deneme() {
        return false;
    }
    D.lock().unwrap().yan += 1;
    std::thread::spawn(move || {
        let r = (|| -> Result<(), String> {
            let n = goz::dosyalar(&d, "jpg")
                .iter()
                .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("kare"))
                .count();
            let dos = format!(
                "- kare1.jpg ... kare{n}.jpg: gönderiden alınmış görseller{}{}",
                if d.join("dokum.txt").exists() {
                    "\n- dokum.txt: konuşma dökümü"
                } else {
                    ""
                },
                istek_satiri(s(&k["istek"]))
            );
            let (m, ku, et, iddia) = incele_api(&d, k["tur"].as_str().unwrap_or("foto"), &dos, n)?;
            goz::atomik(d.join("not.md"), istek_basi(s(&k["istek"])) + &m)
                .map_err(|e| e.to_string())?;
            goz::kaynak_guncelle(&d, json!({"etiketler":et}))?;
            goz::toplam_guncelle(&d, ku["dolar"].as_f64(), 0.)?;
            goz::yaz(d.join("kullanim.json"), &ku).map_err(|e| e.to_string())?;
            if !iddia.is_empty() {
                goz::kaynak_guncelle(&d, json!({"dogrulaniyor":true}))?;
                dogrulama_ekle(d.clone(), iddia)
            }
            D.lock().unwrap().toplu += 1;
            Ok(())
        })();
        if let Err(e) = r {
            D.lock().unwrap().son_hata = e
        }
        D.lock().unwrap().yan -= 1;
        toplu_kontrol();
        bosta();
    });
    true
}
pub fn oruntu_guncelle() -> Result<(), String> {
    let liste: Vec<_> = goz::incelemeler()
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["geri"] != "yanlis" && i["gizli"] != true)
        .take(60)
        .cloned()
        .collect();
    if liste.is_empty() {
        return Ok(());
    }
    let ad = goz::kim();
    let satirlar = liste
        .iter()
        .map(|i| {
            format!(
                "- {} | etiket: {}{} | {}",
                s(&i["baslik"]),
                i["etiketler"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(goz::s)
                    .collect::<Vec<_>>()
                    .join(", "),
                match s(&i["geri"]) {
                    "ilham" => format!(" | {ad}: İLHAM VERDİ (ağırlık x3)"),
                    "yarar" => format!(" | {ad}: İŞE YARAR (ağırlık x3)"),
                    _ => String::new(),
                },
                s(i["bolum"]
                    .get("konu")
                    .or_else(|| i["bolum"].get("ne"))
                    .unwrap_or(&Value::Null))
                .chars()
                .take(160)
                .collect::<String>()
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let istem = format!(
        "{ad} adlı kullanıcının Göz ilham hattına gönderdiği gönderiler aşağıda (yeniden eskiye). Zevk profilinin \"Örüntüler\" listesini {} yeniden yaz (madde adları dahil): kullanıcının ilgi alanları (hangi konular, hangi araçlar, hangi sorunlar); biçim ikinci planda. Her madde \"- \" ile başlar, kısa adla (en çok 5 kelime), sonra \" — \" ve açıklama, sonunda \"(N gönderi)\". En çok 8 madde, tek gönderiden kesin hüküm çıkarma (\"olası\" de). Yalnız madde listesini yaz, başka metin yok.\n\nMevcut örüntüler:\n{}\n\nGönderiler:\n{satirlar}",
        goz::dil(),
        if goz::oruntuler().is_empty() {
            "(yok)".into()
        } else {
            goz::oruntuler()
        }
    );
    let y = ai::cagir(
        json!({"model":ai::MODEL,"max_tokens":3000,"output_config":{"effort":"low"},"messages":[{"role":"user","content":istem}]}),
    )?;
    let m = ai::metin(&y)
        .lines()
        .filter(|l| l.starts_with("- "))
        .collect::<Vec<_>>()
        .join("\n");
    if m.is_empty() {
        return Ok(());
    }
    let _k = goz::PROFIL_KILIT.lock().unwrap();
    let eski = goz::metin(VERI.join("profil.md"));
    let eski = if eski.is_empty() {
        goz::profil_basligi()
    } else {
        eski
    };
    let (bas, son) = eski.split_once("## Örüntüler").unwrap_or((&eski, "\n"));
    let kalan = son
        .split_once("\n## ")
        .map(|p| p.1)
        .unwrap_or("Gönderilenler\n");
    goz::atomik(
        VERI.join("profil.md"),
        format!("{bas}## Örüntüler\n{m}\n\n## {kalan}"),
    )
    .map_err(|e| e.to_string())
}
pub fn kaydet(m: &str) {
    if crate::kabuk::deneme()
        || std::env::var_os("GOZ_KAYIT_YOK").is_some()
        || goz::kisi()["git_esitle"] != true
        || !VERI.join(".git").exists()
    {
        return;
    }
    for a in [
        vec!["add", "ilham", "profil.md", "isler.md", "ozet"],
        vec!["commit", "-m", m],
    ] {
        let mut c = Command::new("git");
        c.args(a).current_dir(&*VERI);
        let _ = komut(&mut c, None, 60);
    }
    // Yalnız kullanıcının kayıtlı git_esitle tercihiyle; denemede bu kola girilmez.
    let mut c = Command::new("git");
    c.arg("push").current_dir(&*VERI);
    if komut(&mut c, None, 0).is_ok_and(|o| !o.status.success()) {
        let mut c = Command::new("git");
        c.args(["pull", "--rebase"]).current_dir(&*VERI);
        let _ = komut(&mut c, None, 0);
        let mut c = Command::new("git");
        c.arg("push").current_dir(&*VERI);
        let _ = komut(&mut c, None, 0);
    }
}
fn acilis_isleri() {
    if ai::api_anahtari().is_empty() {
        return;
    }
    D.lock().unwrap().yan += 1;
    let r = (|| -> Result<(), String> {
        ai::anahtar_gor(&ai::api_anahtari());
        let etiket_eksik = goz::incelemeler()
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["etiketler"].as_array().is_none_or(|v| v.is_empty()));
        etiketle_eski()?;
        let son = goz::ozet();
        let eski = chrono::NaiveDate::parse_from_str(s(&son["tarih"]), "%Y-%m-%d")
            .map_or(true, |d| {
                (chrono::Local::now().date_naive() - d).num_days() >= 7
            });
        let ozet_yeni = eski && !hafta().is_empty();
        if ozet_yeni {
            ozet_uret()?;
        }
        if etiket_eksik || ozet_yeni {
            kaydet("özet/etiket");
        }
        Ok(())
    })();
    if let Err(e) = r {
        crate::kayit(&format!("açılış işi: {e}"))
    }
    D.lock().unwrap().yan -= 1;
    bosta();
}
fn hafta() -> Vec<Value> {
    let sinir = (chrono::Local::now() - chrono::Duration::days(7))
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string();
    goz::incelemeler()
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| s(&i["tarih"]) >= sinir.as_str())
        .cloned()
        .collect()
}
pub fn ozet_uret() -> Result<(), String> {
    let l = hafta();
    if l.is_empty() {
        return Ok(());
    }
    let satir = l
        .iter()
        .map(|i| {
            format!(
                "- {} · {} · {} · etiket: {}\n  Ne: {}\n  Yarar: {}",
                s(&i["tarih"]).get(..10).unwrap_or(""),
                s(&i["kanal"]),
                s(&i["baslik"]),
                i["etiketler"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(goz::s)
                    .collect::<Vec<_>>()
                    .join(", "),
                s(i["bolum"]
                    .get("konu")
                    .or_else(|| i["bolum"].get("ne"))
                    .unwrap_or(&Value::Null))
                .chars()
                .take(400)
                .collect::<String>(),
                s(i["bolum"]
                    .get("yarar")
                    .or_else(|| i["bolum"].get("fikir"))
                    .unwrap_or(&Value::Null))
                .chars()
                .take(400)
                .collect::<String>()
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let orun = goz::profil()["oruntuler"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| format!("- {}", s(&o["ayrinti"])))
        .collect::<Vec<_>>()
        .join("\n");
    let istem = format!(
        "{} adlı kullanıcının Göz ilham hattına bu hafta gönderdikleri aşağıda. {}, kısa, emoji yok, en çok 14 satır markdown yaz:\n**Bu hafta:** kaç gönderi, hangi konular (tek cümle)\n**Öne çıkan 3 fikir:** 3 madde, her biri somut eylem + hangi proje\n**İlgi yönü:** profildeki örüntülere göre ne değişiyor (1-2 cümle; değişim yoksa öyle de)\nYalnız markdown metni yaz.\n\nGönderiler:\n{satir}\n\nMevcut örüntüler:\n{}",
        goz::kim(),
        goz::dil(),
        if orun.is_empty() { "(yok)" } else { &orun }
    );
    let y = ai::cagir(
        json!({"model":ai::MODEL,"max_tokens":4000,"output_config":{"effort":"low"},"messages":[{"role":"user","content":istem}]}),
    )?;
    fs::create_dir_all(VERI.join("ozet")).map_err(|e| e.to_string())?;
    goz::atomik(
        VERI.join("ozet")
            .join(format!("{}.md", chrono::Local::now().format("%Y-%m-%d"))),
        ai::metin(&y).trim().to_string() + "\n",
    )
    .map_err(|e| e.to_string())
}
fn etiketle_eski() -> Result<(), String> {
    let eksik: Vec<_> = goz::incelemeler()
        .as_array()
        .unwrap()
        .iter()
        .filter(|i| i["etiketler"].as_array().is_none_or(|e| e.is_empty()))
        .cloned()
        .collect();
    if eksik.is_empty() {
        return Ok(());
    }
    let liste = eksik
        .iter()
        .map(|i| {
            format!(
                "{} | {} | {}",
                s(&i["id"]),
                s(&i["baslik"]),
                s(i["bolum"]
                    .get("konu")
                    .or_else(|| i["bolum"].get("ne"))
                    .unwrap_or(&Value::Null))
                .chars()
                .take(300)
                .collect::<String>()
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let mut et = std::collections::BTreeSet::new();
    for i in goz::incelemeler().as_array().unwrap() {
        for e in i["etiketler"].as_array().into_iter().flatten() {
            et.insert(s(e).to_string());
        }
    }
    let istem = format!(
        "Her gönderi için 1-3 kısa {} konu etiketi ver (ör. \"AI araçları\", \"kodla animasyon\", \"3D/Blender\"). Benzer gönderilerde aynı etiketi kullan. Var olan etiketler: {}\nYalnız şu biçimde, her gönderi bir satır, başka metin yok:\n<id>: etiket1, etiket2\n\nGönderiler (id | başlık | özet):\n{liste}",
        goz::dil(),
        if et.is_empty() {
            "(yok)".into()
        } else {
            et.into_iter().collect::<Vec<_>>().join(", ")
        }
    );
    let y = ai::cagir(
        json!({"model":ai::HAIKU,"max_tokens":2000,"messages":[{"role":"user","content":istem}]}),
    )?;
    for c in goz::re(r"(?m)^\s*(\d{8}-\d{6})\s*:\s*(.+)$").captures_iter(&ai::metin(&y)) {
        let d = VERI.join("ilham").join(&c[1]);
        if d.join("kaynak.json").exists() {
            goz::kaynak_guncelle(
                &d,
                json!({"etiketler":c[2].split(',').map(str::trim).filter(|s|!s.is_empty()).take(3).collect::<Vec<_>>()}),
            )?;
        }
    }
    Ok(())
}

const WHISPER_BETIK: &str = r####"
import json, os, subprocess, sys, numpy as np
model = None
FFMPEG = os.environ.get("MOORLINE_FFMPEG", "ffmpeg")
for satir in sys.stdin:
    try:
        is_ = json.loads(satir)
        ham = subprocess.run([FFMPEG, "-loglevel", "error", "-i", is_["video"], "-f", "s16le", "-ac", "1", "-ar", "16000", "-"],
                             capture_output=True, creationflags=0x08000000).stdout
        ses = np.frombuffer(ham, np.int16).astype(np.float32) / 32768
        if not len(ses):
            metin = "(ses yok)"
        elif float(np.sqrt(np.mean(ses ** 2))) < 0.004:  # neredeyse sessiz: model hiç çalışmaz
            metin = "(konuşma yok)"
        else:
            if model is None:
                from faster_whisper import WhisperModel
                model = WhisperModel("small", device="cpu", compute_type="int8", local_files_only=True)
            try:
                parcalar, _ = model.transcribe(ses, vad_filter=True)
                parcalar = list(parcalar)
            except Exception:  # VAD varlığı yoksa düz çalış
                parcalar = list(model.transcribe(ses)[0])
            parcalar = [p for p in parcalar if any(c.isalnum() for c in p.text)]  # müzikte "..." bölümleri
            if not parcalar:
                metin = "(konuşma yok)"
            elif is_.get("zaman"):  # uzun video: "[m:ss] metin" satırları
                metin = "\n".join(f"[{int(p.start) // 60}:{int(p.start) % 60:02d}] {p.text.strip()}" for p in parcalar)
            else:
                metin = " ".join(p.text.strip() for p in parcalar)
        print(json.dumps({"metin": metin}), flush=True)
    except Exception as e:
        print(json.dumps({"hata": str(e)[:200]}), flush=True)
"####;

#[cfg(test)]
mod dene {
    use super::*;
    #[test]
    fn dogrulama_ve_hata_sozlesmesi() {
        assert_eq!(
            html_unescape("&copy; &#x20AC; &#128; &NotEqualTilde;"),
            "© € € ≂̸"
        );
        let (meta, t) = html_coz(
            "<title>A &amp; B</title><main><p title='a>b'>İçerik &copy;<!-- gizli --> devam</p><script>yok</script></main>",
        );
        assert_eq!(meta["og:title"], "A & B");
        assert_eq!(t, "İçerik ©\ndevam");
        assert_eq!(
            dogru_degistir(
                "**Başlık:** B\n\n**Doğru mu:** Eski.\nDevam.\n\n**İşimize yarar mı:** Y\n",
                "Yeni."
            ),
            "**Başlık:** B\n\n**Doğru mu:** Yeni.\n\n**İşimize yarar mı:** Y\n"
        );
        assert_eq!(hata_sinifi("ERROR: Video unavailable").0, "erisilemez");
        assert_eq!(hata_sinifi("ERROR: timed out").0, "gecici");
        for (kod, sinif) in [("404: Not Found", "erisilemez"), ("410: Gone", "erisilemez"), ("503: Service Unavailable", "gecici")] {
            let l = format!("WARNING: x\nERROR: [generic] Unable to download webpage: HTTP Error {kod} (caused by <HTTPError {kod}>)\n");
            assert_eq!(hata_sinifi(&l).0, sinif, "{l}");
        }
        let cikti = |kod: u32, e: &str| Output {
            status: std::os::windows::process::ExitStatusExt::from_raw(kod),
            stdout: vec![],
            stderr: e.into(),
        };
        assert!(python_eksik(&cikti(103, "No suitable Python runtime found")));
        assert!(python_eksik(&cikti(1, "python.exe: No module named gallery_dl")));
        assert!(python_eksik(&cikti(103, "[ERROR] No runtime installed that matches 3.13")));
        assert!(!python_eksik(&cikti(1, "RuntimeError: cannot schedule new futures")));
        assert!(!python_eksik(&cikti(4, "[instagram][error] HttpError: 404")) && !python_eksik(&cikti(0, "")));
        assert_eq!(hata_sinifi("ERROR: logged-in cookies").0, "giris");
    }
}

// Python html.unescape ile ayni HTML5 tablosu (stdlib verisi).
const HTML_TABLO: &str = r####"{"adlar":{"Aacute":"Á","aacute":"á","Aacute;":"Á","aacute;":"á","Abreve;":"Ă","abreve;":"ă","ac;":"∾","acd;":"∿","acE;":"∾̳","Acirc":"Â","acirc":"â","Acirc;":"Â","acirc;":"â","acute":"´","acute;":"´","Acy;":"А","acy;":"а","AElig":"Æ","aelig":"æ","AElig;":"Æ","aelig;":"æ","af;":"⁡","Afr;":"𝔄","afr;":"𝔞","Agrave":"À","agrave":"à","Agrave;":"À","agrave;":"à","alefsym;":"ℵ","aleph;":"ℵ","Alpha;":"Α","alpha;":"α","Amacr;":"Ā","amacr;":"ā","amalg;":"⨿","AMP":"&","amp":"&","AMP;":"&","amp;":"&","And;":"⩓","and;":"∧","andand;":"⩕","andd;":"⩜","andslope;":"⩘","andv;":"⩚","ang;":"∠","ange;":"⦤","angle;":"∠","angmsd;":"∡","angmsdaa;":"⦨","angmsdab;":"⦩","angmsdac;":"⦪","angmsdad;":"⦫","angmsdae;":"⦬","angmsdaf;":"⦭","angmsdag;":"⦮","angmsdah;":"⦯","angrt;":"∟","angrtvb;":"⊾","angrtvbd;":"⦝","angsph;":"∢","angst;":"Å","angzarr;":"⍼","Aogon;":"Ą","aogon;":"ą","Aopf;":"𝔸","aopf;":"𝕒","ap;":"≈","apacir;":"⩯","apE;":"⩰","ape;":"≊","apid;":"≋","apos;":"'","ApplyFunction;":"⁡","approx;":"≈","approxeq;":"≊","Aring":"Å","aring":"å","Aring;":"Å","aring;":"å","Ascr;":"𝒜","ascr;":"𝒶","Assign;":"≔","ast;":"*","asymp;":"≈","asympeq;":"≍","Atilde":"Ã","atilde":"ã","Atilde;":"Ã","atilde;":"ã","Auml":"Ä","auml":"ä","Auml;":"Ä","auml;":"ä","awconint;":"∳","awint;":"⨑","backcong;":"≌","backepsilon;":"϶","backprime;":"‵","backsim;":"∽","backsimeq;":"⋍","Backslash;":"∖","Barv;":"⫧","barvee;":"⊽","Barwed;":"⌆","barwed;":"⌅","barwedge;":"⌅","bbrk;":"⎵","bbrktbrk;":"⎶","bcong;":"≌","Bcy;":"Б","bcy;":"б","bdquo;":"„","becaus;":"∵","Because;":"∵","because;":"∵","bemptyv;":"⦰","bepsi;":"϶","bernou;":"ℬ","Bernoullis;":"ℬ","Beta;":"Β","beta;":"β","beth;":"ℶ","between;":"≬","Bfr;":"𝔅","bfr;":"𝔟","bigcap;":"⋂","bigcirc;":"◯","bigcup;":"⋃","bigodot;":"⨀","bigoplus;":"⨁","bigotimes;":"⨂","bigsqcup;":"⨆","bigstar;":"★","bigtriangledown;":"▽","bigtriangleup;":"△","biguplus;":"⨄","bigvee;":"⋁","bigwedge;":"⋀","bkarow;":"⤍","blacklozenge;":"⧫","blacksquare;":"▪","blacktriangle;":"▴","blacktriangledown;":"▾","blacktriangleleft;":"◂","blacktriangleright;":"▸","blank;":"␣","blk12;":"▒","blk14;":"░","blk34;":"▓","block;":"█","bne;":"=⃥","bnequiv;":"≡⃥","bNot;":"⫭","bnot;":"⌐","Bopf;":"𝔹","bopf;":"𝕓","bot;":"⊥","bottom;":"⊥","bowtie;":"⋈","boxbox;":"⧉","boxDL;":"╗","boxDl;":"╖","boxdL;":"╕","boxdl;":"┐","boxDR;":"╔","boxDr;":"╓","boxdR;":"╒","boxdr;":"┌","boxH;":"═","boxh;":"─","boxHD;":"╦","boxHd;":"╤","boxhD;":"╥","boxhd;":"┬","boxHU;":"╩","boxHu;":"╧","boxhU;":"╨","boxhu;":"┴","boxminus;":"⊟","boxplus;":"⊞","boxtimes;":"⊠","boxUL;":"╝","boxUl;":"╜","boxuL;":"╛","boxul;":"┘","boxUR;":"╚","boxUr;":"╙","boxuR;":"╘","boxur;":"└","boxV;":"║","boxv;":"│","boxVH;":"╬","boxVh;":"╫","boxvH;":"╪","boxvh;":"┼","boxVL;":"╣","boxVl;":"╢","boxvL;":"╡","boxvl;":"┤","boxVR;":"╠","boxVr;":"╟","boxvR;":"╞","boxvr;":"├","bprime;":"‵","Breve;":"˘","breve;":"˘","brvbar":"¦","brvbar;":"¦","Bscr;":"ℬ","bscr;":"𝒷","bsemi;":"⁏","bsim;":"∽","bsime;":"⋍","bsol;":"\\","bsolb;":"⧅","bsolhsub;":"⟈","bull;":"•","bullet;":"•","bump;":"≎","bumpE;":"⪮","bumpe;":"≏","Bumpeq;":"≎","bumpeq;":"≏","Cacute;":"Ć","cacute;":"ć","Cap;":"⋒","cap;":"∩","capand;":"⩄","capbrcup;":"⩉","capcap;":"⩋","capcup;":"⩇","capdot;":"⩀","CapitalDifferentialD;":"ⅅ","caps;":"∩︀","caret;":"⁁","caron;":"ˇ","Cayleys;":"ℭ","ccaps;":"⩍","Ccaron;":"Č","ccaron;":"č","Ccedil":"Ç","ccedil":"ç","Ccedil;":"Ç","ccedil;":"ç","Ccirc;":"Ĉ","ccirc;":"ĉ","Cconint;":"∰","ccups;":"⩌","ccupssm;":"⩐","Cdot;":"Ċ","cdot;":"ċ","cedil":"¸","cedil;":"¸","Cedilla;":"¸","cemptyv;":"⦲","cent":"¢","cent;":"¢","CenterDot;":"·","centerdot;":"·","Cfr;":"ℭ","cfr;":"𝔠","CHcy;":"Ч","chcy;":"ч","check;":"✓","checkmark;":"✓","Chi;":"Χ","chi;":"χ","cir;":"○","circ;":"ˆ","circeq;":"≗","circlearrowleft;":"↺","circlearrowright;":"↻","circledast;":"⊛","circledcirc;":"⊚","circleddash;":"⊝","CircleDot;":"⊙","circledR;":"®","circledS;":"Ⓢ","CircleMinus;":"⊖","CirclePlus;":"⊕","CircleTimes;":"⊗","cirE;":"⧃","cire;":"≗","cirfnint;":"⨐","cirmid;":"⫯","cirscir;":"⧂","ClockwiseContourIntegral;":"∲","CloseCurlyDoubleQuote;":"”","CloseCurlyQuote;":"’","clubs;":"♣","clubsuit;":"♣","Colon;":"∷","colon;":":","Colone;":"⩴","colone;":"≔","coloneq;":"≔","comma;":",","commat;":"@","comp;":"∁","compfn;":"∘","complement;":"∁","complexes;":"ℂ","cong;":"≅","congdot;":"⩭","Congruent;":"≡","Conint;":"∯","conint;":"∮","ContourIntegral;":"∮","Copf;":"ℂ","copf;":"𝕔","coprod;":"∐","Coproduct;":"∐","COPY":"©","copy":"©","COPY;":"©","copy;":"©","copysr;":"℗","CounterClockwiseContourIntegral;":"∳","crarr;":"↵","Cross;":"⨯","cross;":"✗","Cscr;":"𝒞","cscr;":"𝒸","csub;":"⫏","csube;":"⫑","csup;":"⫐","csupe;":"⫒","ctdot;":"⋯","cudarrl;":"⤸","cudarrr;":"⤵","cuepr;":"⋞","cuesc;":"⋟","cularr;":"↶","cularrp;":"⤽","Cup;":"⋓","cup;":"∪","cupbrcap;":"⩈","CupCap;":"≍","cupcap;":"⩆","cupcup;":"⩊","cupdot;":"⊍","cupor;":"⩅","cups;":"∪︀","curarr;":"↷","curarrm;":"⤼","curlyeqprec;":"⋞","curlyeqsucc;":"⋟","curlyvee;":"⋎","curlywedge;":"⋏","curren":"¤","curren;":"¤","curvearrowleft;":"↶","curvearrowright;":"↷","cuvee;":"⋎","cuwed;":"⋏","cwconint;":"∲","cwint;":"∱","cylcty;":"⌭","Dagger;":"‡","dagger;":"†","daleth;":"ℸ","Darr;":"↡","dArr;":"⇓","darr;":"↓","dash;":"‐","Dashv;":"⫤","dashv;":"⊣","dbkarow;":"⤏","dblac;":"˝","Dcaron;":"Ď","dcaron;":"ď","Dcy;":"Д","dcy;":"д","DD;":"ⅅ","dd;":"ⅆ","ddagger;":"‡","ddarr;":"⇊","DDotrahd;":"⤑","ddotseq;":"⩷","deg":"°","deg;":"°","Del;":"∇","Delta;":"Δ","delta;":"δ","demptyv;":"⦱","dfisht;":"⥿","Dfr;":"𝔇","dfr;":"𝔡","dHar;":"⥥","dharl;":"⇃","dharr;":"⇂","DiacriticalAcute;":"´","DiacriticalDot;":"˙","DiacriticalDoubleAcute;":"˝","DiacriticalGrave;":"`","DiacriticalTilde;":"˜","diam;":"⋄","Diamond;":"⋄","diamond;":"⋄","diamondsuit;":"♦","diams;":"♦","die;":"¨","DifferentialD;":"ⅆ","digamma;":"ϝ","disin;":"⋲","div;":"÷","divide":"÷","divide;":"÷","divideontimes;":"⋇","divonx;":"⋇","DJcy;":"Ђ","djcy;":"ђ","dlcorn;":"⌞","dlcrop;":"⌍","dollar;":"$","Dopf;":"𝔻","dopf;":"𝕕","Dot;":"¨","dot;":"˙","DotDot;":"⃜","doteq;":"≐","doteqdot;":"≑","DotEqual;":"≐","dotminus;":"∸","dotplus;":"∔","dotsquare;":"⊡","doublebarwedge;":"⌆","DoubleContourIntegral;":"∯","DoubleDot;":"¨","DoubleDownArrow;":"⇓","DoubleLeftArrow;":"⇐","DoubleLeftRightArrow;":"⇔","DoubleLeftTee;":"⫤","DoubleLongLeftArrow;":"⟸","DoubleLongLeftRightArrow;":"⟺","DoubleLongRightArrow;":"⟹","DoubleRightArrow;":"⇒","DoubleRightTee;":"⊨","DoubleUpArrow;":"⇑","DoubleUpDownArrow;":"⇕","DoubleVerticalBar;":"∥","DownArrow;":"↓","Downarrow;":"⇓","downarrow;":"↓","DownArrowBar;":"⤓","DownArrowUpArrow;":"⇵","DownBreve;":"̑","downdownarrows;":"⇊","downharpoonleft;":"⇃","downharpoonright;":"⇂","DownLeftRightVector;":"⥐","DownLeftTeeVector;":"⥞","DownLeftVector;":"↽","DownLeftVectorBar;":"⥖","DownRightTeeVector;":"⥟","DownRightVector;":"⇁","DownRightVectorBar;":"⥗","DownTee;":"⊤","DownTeeArrow;":"↧","drbkarow;":"⤐","drcorn;":"⌟","drcrop;":"⌌","Dscr;":"𝒟","dscr;":"𝒹","DScy;":"Ѕ","dscy;":"ѕ","dsol;":"⧶","Dstrok;":"Đ","dstrok;":"đ","dtdot;":"⋱","dtri;":"▿","dtrif;":"▾","duarr;":"⇵","duhar;":"⥯","dwangle;":"⦦","DZcy;":"Џ","dzcy;":"џ","dzigrarr;":"⟿","Eacute":"É","eacute":"é","Eacute;":"É","eacute;":"é","easter;":"⩮","Ecaron;":"Ě","ecaron;":"ě","ecir;":"≖","Ecirc":"Ê","ecirc":"ê","Ecirc;":"Ê","ecirc;":"ê","ecolon;":"≕","Ecy;":"Э","ecy;":"э","eDDot;":"⩷","Edot;":"Ė","eDot;":"≑","edot;":"ė","ee;":"ⅇ","efDot;":"≒","Efr;":"𝔈","efr;":"𝔢","eg;":"⪚","Egrave":"È","egrave":"è","Egrave;":"È","egrave;":"è","egs;":"⪖","egsdot;":"⪘","el;":"⪙","Element;":"∈","elinters;":"⏧","ell;":"ℓ","els;":"⪕","elsdot;":"⪗","Emacr;":"Ē","emacr;":"ē","empty;":"∅","emptyset;":"∅","EmptySmallSquare;":"◻","emptyv;":"∅","EmptyVerySmallSquare;":"▫","emsp13;":" ","emsp14;":" ","emsp;":" ","ENG;":"Ŋ","eng;":"ŋ","ensp;":" ","Eogon;":"Ę","eogon;":"ę","Eopf;":"𝔼","eopf;":"𝕖","epar;":"⋕","eparsl;":"⧣","eplus;":"⩱","epsi;":"ε","Epsilon;":"Ε","epsilon;":"ε","epsiv;":"ϵ","eqcirc;":"≖","eqcolon;":"≕","eqsim;":"≂","eqslantgtr;":"⪖","eqslantless;":"⪕","Equal;":"⩵","equals;":"=","EqualTilde;":"≂","equest;":"≟","Equilibrium;":"⇌","equiv;":"≡","equivDD;":"⩸","eqvparsl;":"⧥","erarr;":"⥱","erDot;":"≓","Escr;":"ℰ","escr;":"ℯ","esdot;":"≐","Esim;":"⩳","esim;":"≂","Eta;":"Η","eta;":"η","ETH":"Ð","eth":"ð","ETH;":"Ð","eth;":"ð","Euml":"Ë","euml":"ë","Euml;":"Ë","euml;":"ë","euro;":"€","excl;":"!","exist;":"∃","Exists;":"∃","expectation;":"ℰ","ExponentialE;":"ⅇ","exponentiale;":"ⅇ","fallingdotseq;":"≒","Fcy;":"Ф","fcy;":"ф","female;":"♀","ffilig;":"ﬃ","fflig;":"ﬀ","ffllig;":"ﬄ","Ffr;":"𝔉","ffr;":"𝔣","filig;":"ﬁ","FilledSmallSquare;":"◼","FilledVerySmallSquare;":"▪","fjlig;":"fj","flat;":"♭","fllig;":"ﬂ","fltns;":"▱","fnof;":"ƒ","Fopf;":"𝔽","fopf;":"𝕗","ForAll;":"∀","forall;":"∀","fork;":"⋔","forkv;":"⫙","Fouriertrf;":"ℱ","fpartint;":"⨍","frac12":"½","frac12;":"½","frac13;":"⅓","frac14":"¼","frac14;":"¼","frac15;":"⅕","frac16;":"⅙","frac18;":"⅛","frac23;":"⅔","frac25;":"⅖","frac34":"¾","frac34;":"¾","frac35;":"⅗","frac38;":"⅜","frac45;":"⅘","frac56;":"⅚","frac58;":"⅝","frac78;":"⅞","frasl;":"⁄","frown;":"⌢","Fscr;":"ℱ","fscr;":"𝒻","gacute;":"ǵ","Gamma;":"Γ","gamma;":"γ","Gammad;":"Ϝ","gammad;":"ϝ","gap;":"⪆","Gbreve;":"Ğ","gbreve;":"ğ","Gcedil;":"Ģ","Gcirc;":"Ĝ","gcirc;":"ĝ","Gcy;":"Г","gcy;":"г","Gdot;":"Ġ","gdot;":"ġ","gE;":"≧","ge;":"≥","gEl;":"⪌","gel;":"⋛","geq;":"≥","geqq;":"≧","geqslant;":"⩾","ges;":"⩾","gescc;":"⪩","gesdot;":"⪀","gesdoto;":"⪂","gesdotol;":"⪄","gesl;":"⋛︀","gesles;":"⪔","Gfr;":"𝔊","gfr;":"𝔤","Gg;":"⋙","gg;":"≫","ggg;":"⋙","gimel;":"ℷ","GJcy;":"Ѓ","gjcy;":"ѓ","gl;":"≷","gla;":"⪥","glE;":"⪒","glj;":"⪤","gnap;":"⪊","gnapprox;":"⪊","gnE;":"≩","gne;":"⪈","gneq;":"⪈","gneqq;":"≩","gnsim;":"⋧","Gopf;":"𝔾","gopf;":"𝕘","grave;":"`","GreaterEqual;":"≥","GreaterEqualLess;":"⋛","GreaterFullEqual;":"≧","GreaterGreater;":"⪢","GreaterLess;":"≷","GreaterSlantEqual;":"⩾","GreaterTilde;":"≳","Gscr;":"𝒢","gscr;":"ℊ","gsim;":"≳","gsime;":"⪎","gsiml;":"⪐","GT":">","gt":">","GT;":">","Gt;":"≫","gt;":">","gtcc;":"⪧","gtcir;":"⩺","gtdot;":"⋗","gtlPar;":"⦕","gtquest;":"⩼","gtrapprox;":"⪆","gtrarr;":"⥸","gtrdot;":"⋗","gtreqless;":"⋛","gtreqqless;":"⪌","gtrless;":"≷","gtrsim;":"≳","gvertneqq;":"≩︀","gvnE;":"≩︀","Hacek;":"ˇ","hairsp;":" ","half;":"½","hamilt;":"ℋ","HARDcy;":"Ъ","hardcy;":"ъ","hArr;":"⇔","harr;":"↔","harrcir;":"⥈","harrw;":"↭","Hat;":"^","hbar;":"ℏ","Hcirc;":"Ĥ","hcirc;":"ĥ","hearts;":"♥","heartsuit;":"♥","hellip;":"…","hercon;":"⊹","Hfr;":"ℌ","hfr;":"𝔥","HilbertSpace;":"ℋ","hksearow;":"⤥","hkswarow;":"⤦","hoarr;":"⇿","homtht;":"∻","hookleftarrow;":"↩","hookrightarrow;":"↪","Hopf;":"ℍ","hopf;":"𝕙","horbar;":"―","HorizontalLine;":"─","Hscr;":"ℋ","hscr;":"𝒽","hslash;":"ℏ","Hstrok;":"Ħ","hstrok;":"ħ","HumpDownHump;":"≎","HumpEqual;":"≏","hybull;":"⁃","hyphen;":"‐","Iacute":"Í","iacute":"í","Iacute;":"Í","iacute;":"í","ic;":"⁣","Icirc":"Î","icirc":"î","Icirc;":"Î","icirc;":"î","Icy;":"И","icy;":"и","Idot;":"İ","IEcy;":"Е","iecy;":"е","iexcl":"¡","iexcl;":"¡","iff;":"⇔","Ifr;":"ℑ","ifr;":"𝔦","Igrave":"Ì","igrave":"ì","Igrave;":"Ì","igrave;":"ì","ii;":"ⅈ","iiiint;":"⨌","iiint;":"∭","iinfin;":"⧜","iiota;":"℩","IJlig;":"Ĳ","ijlig;":"ĳ","Im;":"ℑ","Imacr;":"Ī","imacr;":"ī","image;":"ℑ","ImaginaryI;":"ⅈ","imagline;":"ℐ","imagpart;":"ℑ","imath;":"ı","imof;":"⊷","imped;":"Ƶ","Implies;":"⇒","in;":"∈","incare;":"℅","infin;":"∞","infintie;":"⧝","inodot;":"ı","Int;":"∬","int;":"∫","intcal;":"⊺","integers;":"ℤ","Integral;":"∫","intercal;":"⊺","Intersection;":"⋂","intlarhk;":"⨗","intprod;":"⨼","InvisibleComma;":"⁣","InvisibleTimes;":"⁢","IOcy;":"Ё","iocy;":"ё","Iogon;":"Į","iogon;":"į","Iopf;":"𝕀","iopf;":"𝕚","Iota;":"Ι","iota;":"ι","iprod;":"⨼","iquest":"¿","iquest;":"¿","Iscr;":"ℐ","iscr;":"𝒾","isin;":"∈","isindot;":"⋵","isinE;":"⋹","isins;":"⋴","isinsv;":"⋳","isinv;":"∈","it;":"⁢","Itilde;":"Ĩ","itilde;":"ĩ","Iukcy;":"І","iukcy;":"і","Iuml":"Ï","iuml":"ï","Iuml;":"Ï","iuml;":"ï","Jcirc;":"Ĵ","jcirc;":"ĵ","Jcy;":"Й","jcy;":"й","Jfr;":"𝔍","jfr;":"𝔧","jmath;":"ȷ","Jopf;":"𝕁","jopf;":"𝕛","Jscr;":"𝒥","jscr;":"𝒿","Jsercy;":"Ј","jsercy;":"ј","Jukcy;":"Є","jukcy;":"є","Kappa;":"Κ","kappa;":"κ","kappav;":"ϰ","Kcedil;":"Ķ","kcedil;":"ķ","Kcy;":"К","kcy;":"к","Kfr;":"𝔎","kfr;":"𝔨","kgreen;":"ĸ","KHcy;":"Х","khcy;":"х","KJcy;":"Ќ","kjcy;":"ќ","Kopf;":"𝕂","kopf;":"𝕜","Kscr;":"𝒦","kscr;":"𝓀","lAarr;":"⇚","Lacute;":"Ĺ","lacute;":"ĺ","laemptyv;":"⦴","lagran;":"ℒ","Lambda;":"Λ","lambda;":"λ","Lang;":"⟪","lang;":"⟨","langd;":"⦑","langle;":"⟨","lap;":"⪅","Laplacetrf;":"ℒ","laquo":"«","laquo;":"«","Larr;":"↞","lArr;":"⇐","larr;":"←","larrb;":"⇤","larrbfs;":"⤟","larrfs;":"⤝","larrhk;":"↩","larrlp;":"↫","larrpl;":"⤹","larrsim;":"⥳","larrtl;":"↢","lat;":"⪫","lAtail;":"⤛","latail;":"⤙","late;":"⪭","lates;":"⪭︀","lBarr;":"⤎","lbarr;":"⤌","lbbrk;":"❲","lbrace;":"{","lbrack;":"[","lbrke;":"⦋","lbrksld;":"⦏","lbrkslu;":"⦍","Lcaron;":"Ľ","lcaron;":"ľ","Lcedil;":"Ļ","lcedil;":"ļ","lceil;":"⌈","lcub;":"{","Lcy;":"Л","lcy;":"л","ldca;":"⤶","ldquo;":"“","ldquor;":"„","ldrdhar;":"⥧","ldrushar;":"⥋","ldsh;":"↲","lE;":"≦","le;":"≤","LeftAngleBracket;":"⟨","LeftArrow;":"←","Leftarrow;":"⇐","leftarrow;":"←","LeftArrowBar;":"⇤","LeftArrowRightArrow;":"⇆","leftarrowtail;":"↢","LeftCeiling;":"⌈","LeftDoubleBracket;":"⟦","LeftDownTeeVector;":"⥡","LeftDownVector;":"⇃","LeftDownVectorBar;":"⥙","LeftFloor;":"⌊","leftharpoondown;":"↽","leftharpoonup;":"↼","leftleftarrows;":"⇇","LeftRightArrow;":"↔","Leftrightarrow;":"⇔","leftrightarrow;":"↔","leftrightarrows;":"⇆","leftrightharpoons;":"⇋","leftrightsquigarrow;":"↭","LeftRightVector;":"⥎","LeftTee;":"⊣","LeftTeeArrow;":"↤","LeftTeeVector;":"⥚","leftthreetimes;":"⋋","LeftTriangle;":"⊲","LeftTriangleBar;":"⧏","LeftTriangleEqual;":"⊴","LeftUpDownVector;":"⥑","LeftUpTeeVector;":"⥠","LeftUpVector;":"↿","LeftUpVectorBar;":"⥘","LeftVector;":"↼","LeftVectorBar;":"⥒","lEg;":"⪋","leg;":"⋚","leq;":"≤","leqq;":"≦","leqslant;":"⩽","les;":"⩽","lescc;":"⪨","lesdot;":"⩿","lesdoto;":"⪁","lesdotor;":"⪃","lesg;":"⋚︀","lesges;":"⪓","lessapprox;":"⪅","lessdot;":"⋖","lesseqgtr;":"⋚","lesseqqgtr;":"⪋","LessEqualGreater;":"⋚","LessFullEqual;":"≦","LessGreater;":"≶","lessgtr;":"≶","LessLess;":"⪡","lesssim;":"≲","LessSlantEqual;":"⩽","LessTilde;":"≲","lfisht;":"⥼","lfloor;":"⌊","Lfr;":"𝔏","lfr;":"𝔩","lg;":"≶","lgE;":"⪑","lHar;":"⥢","lhard;":"↽","lharu;":"↼","lharul;":"⥪","lhblk;":"▄","LJcy;":"Љ","ljcy;":"љ","Ll;":"⋘","ll;":"≪","llarr;":"⇇","llcorner;":"⌞","Lleftarrow;":"⇚","llhard;":"⥫","lltri;":"◺","Lmidot;":"Ŀ","lmidot;":"ŀ","lmoust;":"⎰","lmoustache;":"⎰","lnap;":"⪉","lnapprox;":"⪉","lnE;":"≨","lne;":"⪇","lneq;":"⪇","lneqq;":"≨","lnsim;":"⋦","loang;":"⟬","loarr;":"⇽","lobrk;":"⟦","LongLeftArrow;":"⟵","Longleftarrow;":"⟸","longleftarrow;":"⟵","LongLeftRightArrow;":"⟷","Longleftrightarrow;":"⟺","longleftrightarrow;":"⟷","longmapsto;":"⟼","LongRightArrow;":"⟶","Longrightarrow;":"⟹","longrightarrow;":"⟶","looparrowleft;":"↫","looparrowright;":"↬","lopar;":"⦅","Lopf;":"𝕃","lopf;":"𝕝","loplus;":"⨭","lotimes;":"⨴","lowast;":"∗","lowbar;":"_","LowerLeftArrow;":"↙","LowerRightArrow;":"↘","loz;":"◊","lozenge;":"◊","lozf;":"⧫","lpar;":"(","lparlt;":"⦓","lrarr;":"⇆","lrcorner;":"⌟","lrhar;":"⇋","lrhard;":"⥭","lrm;":"‎","lrtri;":"⊿","lsaquo;":"‹","Lscr;":"ℒ","lscr;":"𝓁","Lsh;":"↰","lsh;":"↰","lsim;":"≲","lsime;":"⪍","lsimg;":"⪏","lsqb;":"[","lsquo;":"‘","lsquor;":"‚","Lstrok;":"Ł","lstrok;":"ł","LT":"<","lt":"<","LT;":"<","Lt;":"≪","lt;":"<","ltcc;":"⪦","ltcir;":"⩹","ltdot;":"⋖","lthree;":"⋋","ltimes;":"⋉","ltlarr;":"⥶","ltquest;":"⩻","ltri;":"◃","ltrie;":"⊴","ltrif;":"◂","ltrPar;":"⦖","lurdshar;":"⥊","luruhar;":"⥦","lvertneqq;":"≨︀","lvnE;":"≨︀","macr":"¯","macr;":"¯","male;":"♂","malt;":"✠","maltese;":"✠","Map;":"⤅","map;":"↦","mapsto;":"↦","mapstodown;":"↧","mapstoleft;":"↤","mapstoup;":"↥","marker;":"▮","mcomma;":"⨩","Mcy;":"М","mcy;":"м","mdash;":"—","mDDot;":"∺","measuredangle;":"∡","MediumSpace;":" ","Mellintrf;":"ℳ","Mfr;":"𝔐","mfr;":"𝔪","mho;":"℧","micro":"µ","micro;":"µ","mid;":"∣","midast;":"*","midcir;":"⫰","middot":"·","middot;":"·","minus;":"−","minusb;":"⊟","minusd;":"∸","minusdu;":"⨪","MinusPlus;":"∓","mlcp;":"⫛","mldr;":"…","mnplus;":"∓","models;":"⊧","Mopf;":"𝕄","mopf;":"𝕞","mp;":"∓","Mscr;":"ℳ","mscr;":"𝓂","mstpos;":"∾","Mu;":"Μ","mu;":"μ","multimap;":"⊸","mumap;":"⊸","nabla;":"∇","Nacute;":"Ń","nacute;":"ń","nang;":"∠⃒","nap;":"≉","napE;":"⩰̸","napid;":"≋̸","napos;":"ŉ","napprox;":"≉","natur;":"♮","natural;":"♮","naturals;":"ℕ","nbsp":" ","nbsp;":" ","nbump;":"≎̸","nbumpe;":"≏̸","ncap;":"⩃","Ncaron;":"Ň","ncaron;":"ň","Ncedil;":"Ņ","ncedil;":"ņ","ncong;":"≇","ncongdot;":"⩭̸","ncup;":"⩂","Ncy;":"Н","ncy;":"н","ndash;":"–","ne;":"≠","nearhk;":"⤤","neArr;":"⇗","nearr;":"↗","nearrow;":"↗","nedot;":"≐̸","NegativeMediumSpace;":"​","NegativeThickSpace;":"​","NegativeThinSpace;":"​","NegativeVeryThinSpace;":"​","nequiv;":"≢","nesear;":"⤨","nesim;":"≂̸","NestedGreaterGreater;":"≫","NestedLessLess;":"≪","NewLine;":"\n","nexist;":"∄","nexists;":"∄","Nfr;":"𝔑","nfr;":"𝔫","ngE;":"≧̸","nge;":"≱","ngeq;":"≱","ngeqq;":"≧̸","ngeqslant;":"⩾̸","nges;":"⩾̸","nGg;":"⋙̸","ngsim;":"≵","nGt;":"≫⃒","ngt;":"≯","ngtr;":"≯","nGtv;":"≫̸","nhArr;":"⇎","nharr;":"↮","nhpar;":"⫲","ni;":"∋","nis;":"⋼","nisd;":"⋺","niv;":"∋","NJcy;":"Њ","njcy;":"њ","nlArr;":"⇍","nlarr;":"↚","nldr;":"‥","nlE;":"≦̸","nle;":"≰","nLeftarrow;":"⇍","nleftarrow;":"↚","nLeftrightarrow;":"⇎","nleftrightarrow;":"↮","nleq;":"≰","nleqq;":"≦̸","nleqslant;":"⩽̸","nles;":"⩽̸","nless;":"≮","nLl;":"⋘̸","nlsim;":"≴","nLt;":"≪⃒","nlt;":"≮","nltri;":"⋪","nltrie;":"⋬","nLtv;":"≪̸","nmid;":"∤","NoBreak;":"⁠","NonBreakingSpace;":" ","Nopf;":"ℕ","nopf;":"𝕟","not":"¬","Not;":"⫬","not;":"¬","NotCongruent;":"≢","NotCupCap;":"≭","NotDoubleVerticalBar;":"∦","NotElement;":"∉","NotEqual;":"≠","NotEqualTilde;":"≂̸","NotExists;":"∄","NotGreater;":"≯","NotGreaterEqual;":"≱","NotGreaterFullEqual;":"≧̸","NotGreaterGreater;":"≫̸","NotGreaterLess;":"≹","NotGreaterSlantEqual;":"⩾̸","NotGreaterTilde;":"≵","NotHumpDownHump;":"≎̸","NotHumpEqual;":"≏̸","notin;":"∉","notindot;":"⋵̸","notinE;":"⋹̸","notinva;":"∉","notinvb;":"⋷","notinvc;":"⋶","NotLeftTriangle;":"⋪","NotLeftTriangleBar;":"⧏̸","NotLeftTriangleEqual;":"⋬","NotLess;":"≮","NotLessEqual;":"≰","NotLessGreater;":"≸","NotLessLess;":"≪̸","NotLessSlantEqual;":"⩽̸","NotLessTilde;":"≴","NotNestedGreaterGreater;":"⪢̸","NotNestedLessLess;":"⪡̸","notni;":"∌","notniva;":"∌","notnivb;":"⋾","notnivc;":"⋽","NotPrecedes;":"⊀","NotPrecedesEqual;":"⪯̸","NotPrecedesSlantEqual;":"⋠","NotReverseElement;":"∌","NotRightTriangle;":"⋫","NotRightTriangleBar;":"⧐̸","NotRightTriangleEqual;":"⋭","NotSquareSubset;":"⊏̸","NotSquareSubsetEqual;":"⋢","NotSquareSuperset;":"⊐̸","NotSquareSupersetEqual;":"⋣","NotSubset;":"⊂⃒","NotSubsetEqual;":"⊈","NotSucceeds;":"⊁","NotSucceedsEqual;":"⪰̸","NotSucceedsSlantEqual;":"⋡","NotSucceedsTilde;":"≿̸","NotSuperset;":"⊃⃒","NotSupersetEqual;":"⊉","NotTilde;":"≁","NotTildeEqual;":"≄","NotTildeFullEqual;":"≇","NotTildeTilde;":"≉","NotVerticalBar;":"∤","npar;":"∦","nparallel;":"∦","nparsl;":"⫽⃥","npart;":"∂̸","npolint;":"⨔","npr;":"⊀","nprcue;":"⋠","npre;":"⪯̸","nprec;":"⊀","npreceq;":"⪯̸","nrArr;":"⇏","nrarr;":"↛","nrarrc;":"⤳̸","nrarrw;":"↝̸","nRightarrow;":"⇏","nrightarrow;":"↛","nrtri;":"⋫","nrtrie;":"⋭","nsc;":"⊁","nsccue;":"⋡","nsce;":"⪰̸","Nscr;":"𝒩","nscr;":"𝓃","nshortmid;":"∤","nshortparallel;":"∦","nsim;":"≁","nsime;":"≄","nsimeq;":"≄","nsmid;":"∤","nspar;":"∦","nsqsube;":"⋢","nsqsupe;":"⋣","nsub;":"⊄","nsubE;":"⫅̸","nsube;":"⊈","nsubset;":"⊂⃒","nsubseteq;":"⊈","nsubseteqq;":"⫅̸","nsucc;":"⊁","nsucceq;":"⪰̸","nsup;":"⊅","nsupE;":"⫆̸","nsupe;":"⊉","nsupset;":"⊃⃒","nsupseteq;":"⊉","nsupseteqq;":"⫆̸","ntgl;":"≹","Ntilde":"Ñ","ntilde":"ñ","Ntilde;":"Ñ","ntilde;":"ñ","ntlg;":"≸","ntriangleleft;":"⋪","ntrianglelefteq;":"⋬","ntriangleright;":"⋫","ntrianglerighteq;":"⋭","Nu;":"Ν","nu;":"ν","num;":"#","numero;":"№","numsp;":" ","nvap;":"≍⃒","nVDash;":"⊯","nVdash;":"⊮","nvDash;":"⊭","nvdash;":"⊬","nvge;":"≥⃒","nvgt;":">⃒","nvHarr;":"⤄","nvinfin;":"⧞","nvlArr;":"⤂","nvle;":"≤⃒","nvlt;":"<⃒","nvltrie;":"⊴⃒","nvrArr;":"⤃","nvrtrie;":"⊵⃒","nvsim;":"∼⃒","nwarhk;":"⤣","nwArr;":"⇖","nwarr;":"↖","nwarrow;":"↖","nwnear;":"⤧","Oacute":"Ó","oacute":"ó","Oacute;":"Ó","oacute;":"ó","oast;":"⊛","ocir;":"⊚","Ocirc":"Ô","ocirc":"ô","Ocirc;":"Ô","ocirc;":"ô","Ocy;":"О","ocy;":"о","odash;":"⊝","Odblac;":"Ő","odblac;":"ő","odiv;":"⨸","odot;":"⊙","odsold;":"⦼","OElig;":"Œ","oelig;":"œ","ofcir;":"⦿","Ofr;":"𝔒","ofr;":"𝔬","ogon;":"˛","Ograve":"Ò","ograve":"ò","Ograve;":"Ò","ograve;":"ò","ogt;":"⧁","ohbar;":"⦵","ohm;":"Ω","oint;":"∮","olarr;":"↺","olcir;":"⦾","olcross;":"⦻","oline;":"‾","olt;":"⧀","Omacr;":"Ō","omacr;":"ō","Omega;":"Ω","omega;":"ω","Omicron;":"Ο","omicron;":"ο","omid;":"⦶","ominus;":"⊖","Oopf;":"𝕆","oopf;":"𝕠","opar;":"⦷","OpenCurlyDoubleQuote;":"“","OpenCurlyQuote;":"‘","operp;":"⦹","oplus;":"⊕","Or;":"⩔","or;":"∨","orarr;":"↻","ord;":"⩝","order;":"ℴ","orderof;":"ℴ","ordf":"ª","ordf;":"ª","ordm":"º","ordm;":"º","origof;":"⊶","oror;":"⩖","orslope;":"⩗","orv;":"⩛","oS;":"Ⓢ","Oscr;":"𝒪","oscr;":"ℴ","Oslash":"Ø","oslash":"ø","Oslash;":"Ø","oslash;":"ø","osol;":"⊘","Otilde":"Õ","otilde":"õ","Otilde;":"Õ","otilde;":"õ","Otimes;":"⨷","otimes;":"⊗","otimesas;":"⨶","Ouml":"Ö","ouml":"ö","Ouml;":"Ö","ouml;":"ö","ovbar;":"⌽","OverBar;":"‾","OverBrace;":"⏞","OverBracket;":"⎴","OverParenthesis;":"⏜","par;":"∥","para":"¶","para;":"¶","parallel;":"∥","parsim;":"⫳","parsl;":"⫽","part;":"∂","PartialD;":"∂","Pcy;":"П","pcy;":"п","percnt;":"%","period;":".","permil;":"‰","perp;":"⊥","pertenk;":"‱","Pfr;":"𝔓","pfr;":"𝔭","Phi;":"Φ","phi;":"φ","phiv;":"ϕ","phmmat;":"ℳ","phone;":"☎","Pi;":"Π","pi;":"π","pitchfork;":"⋔","piv;":"ϖ","planck;":"ℏ","planckh;":"ℎ","plankv;":"ℏ","plus;":"+","plusacir;":"⨣","plusb;":"⊞","pluscir;":"⨢","plusdo;":"∔","plusdu;":"⨥","pluse;":"⩲","PlusMinus;":"±","plusmn":"±","plusmn;":"±","plussim;":"⨦","plustwo;":"⨧","pm;":"±","Poincareplane;":"ℌ","pointint;":"⨕","Popf;":"ℙ","popf;":"𝕡","pound":"£","pound;":"£","Pr;":"⪻","pr;":"≺","prap;":"⪷","prcue;":"≼","prE;":"⪳","pre;":"⪯","prec;":"≺","precapprox;":"⪷","preccurlyeq;":"≼","Precedes;":"≺","PrecedesEqual;":"⪯","PrecedesSlantEqual;":"≼","PrecedesTilde;":"≾","preceq;":"⪯","precnapprox;":"⪹","precneqq;":"⪵","precnsim;":"⋨","precsim;":"≾","Prime;":"″","prime;":"′","primes;":"ℙ","prnap;":"⪹","prnE;":"⪵","prnsim;":"⋨","prod;":"∏","Product;":"∏","profalar;":"⌮","profline;":"⌒","profsurf;":"⌓","prop;":"∝","Proportion;":"∷","Proportional;":"∝","propto;":"∝","prsim;":"≾","prurel;":"⊰","Pscr;":"𝒫","pscr;":"𝓅","Psi;":"Ψ","psi;":"ψ","puncsp;":" ","Qfr;":"𝔔","qfr;":"𝔮","qint;":"⨌","Qopf;":"ℚ","qopf;":"𝕢","qprime;":"⁗","Qscr;":"𝒬","qscr;":"𝓆","quaternions;":"ℍ","quatint;":"⨖","quest;":"?","questeq;":"≟","QUOT":"\"","quot":"\"","QUOT;":"\"","quot;":"\"","rAarr;":"⇛","race;":"∽̱","Racute;":"Ŕ","racute;":"ŕ","radic;":"√","raemptyv;":"⦳","Rang;":"⟫","rang;":"⟩","rangd;":"⦒","range;":"⦥","rangle;":"⟩","raquo":"»","raquo;":"»","Rarr;":"↠","rArr;":"⇒","rarr;":"→","rarrap;":"⥵","rarrb;":"⇥","rarrbfs;":"⤠","rarrc;":"⤳","rarrfs;":"⤞","rarrhk;":"↪","rarrlp;":"↬","rarrpl;":"⥅","rarrsim;":"⥴","Rarrtl;":"⤖","rarrtl;":"↣","rarrw;":"↝","rAtail;":"⤜","ratail;":"⤚","ratio;":"∶","rationals;":"ℚ","RBarr;":"⤐","rBarr;":"⤏","rbarr;":"⤍","rbbrk;":"❳","rbrace;":"}","rbrack;":"]","rbrke;":"⦌","rbrksld;":"⦎","rbrkslu;":"⦐","Rcaron;":"Ř","rcaron;":"ř","Rcedil;":"Ŗ","rcedil;":"ŗ","rceil;":"⌉","rcub;":"}","Rcy;":"Р","rcy;":"р","rdca;":"⤷","rdldhar;":"⥩","rdquo;":"”","rdquor;":"”","rdsh;":"↳","Re;":"ℜ","real;":"ℜ","realine;":"ℛ","realpart;":"ℜ","reals;":"ℝ","rect;":"▭","REG":"®","reg":"®","REG;":"®","reg;":"®","ReverseElement;":"∋","ReverseEquilibrium;":"⇋","ReverseUpEquilibrium;":"⥯","rfisht;":"⥽","rfloor;":"⌋","Rfr;":"ℜ","rfr;":"𝔯","rHar;":"⥤","rhard;":"⇁","rharu;":"⇀","rharul;":"⥬","Rho;":"Ρ","rho;":"ρ","rhov;":"ϱ","RightAngleBracket;":"⟩","RightArrow;":"→","Rightarrow;":"⇒","rightarrow;":"→","RightArrowBar;":"⇥","RightArrowLeftArrow;":"⇄","rightarrowtail;":"↣","RightCeiling;":"⌉","RightDoubleBracket;":"⟧","RightDownTeeVector;":"⥝","RightDownVector;":"⇂","RightDownVectorBar;":"⥕","RightFloor;":"⌋","rightharpoondown;":"⇁","rightharpoonup;":"⇀","rightleftarrows;":"⇄","rightleftharpoons;":"⇌","rightrightarrows;":"⇉","rightsquigarrow;":"↝","RightTee;":"⊢","RightTeeArrow;":"↦","RightTeeVector;":"⥛","rightthreetimes;":"⋌","RightTriangle;":"⊳","RightTriangleBar;":"⧐","RightTriangleEqual;":"⊵","RightUpDownVector;":"⥏","RightUpTeeVector;":"⥜","RightUpVector;":"↾","RightUpVectorBar;":"⥔","RightVector;":"⇀","RightVectorBar;":"⥓","ring;":"˚","risingdotseq;":"≓","rlarr;":"⇄","rlhar;":"⇌","rlm;":"‏","rmoust;":"⎱","rmoustache;":"⎱","rnmid;":"⫮","roang;":"⟭","roarr;":"⇾","robrk;":"⟧","ropar;":"⦆","Ropf;":"ℝ","ropf;":"𝕣","roplus;":"⨮","rotimes;":"⨵","RoundImplies;":"⥰","rpar;":")","rpargt;":"⦔","rppolint;":"⨒","rrarr;":"⇉","Rrightarrow;":"⇛","rsaquo;":"›","Rscr;":"ℛ","rscr;":"𝓇","Rsh;":"↱","rsh;":"↱","rsqb;":"]","rsquo;":"’","rsquor;":"’","rthree;":"⋌","rtimes;":"⋊","rtri;":"▹","rtrie;":"⊵","rtrif;":"▸","rtriltri;":"⧎","RuleDelayed;":"⧴","ruluhar;":"⥨","rx;":"℞","Sacute;":"Ś","sacute;":"ś","sbquo;":"‚","Sc;":"⪼","sc;":"≻","scap;":"⪸","Scaron;":"Š","scaron;":"š","sccue;":"≽","scE;":"⪴","sce;":"⪰","Scedil;":"Ş","scedil;":"ş","Scirc;":"Ŝ","scirc;":"ŝ","scnap;":"⪺","scnE;":"⪶","scnsim;":"⋩","scpolint;":"⨓","scsim;":"≿","Scy;":"С","scy;":"с","sdot;":"⋅","sdotb;":"⊡","sdote;":"⩦","searhk;":"⤥","seArr;":"⇘","searr;":"↘","searrow;":"↘","sect":"§","sect;":"§","semi;":";","seswar;":"⤩","setminus;":"∖","setmn;":"∖","sext;":"✶","Sfr;":"𝔖","sfr;":"𝔰","sfrown;":"⌢","sharp;":"♯","SHCHcy;":"Щ","shchcy;":"щ","SHcy;":"Ш","shcy;":"ш","ShortDownArrow;":"↓","ShortLeftArrow;":"←","shortmid;":"∣","shortparallel;":"∥","ShortRightArrow;":"→","ShortUpArrow;":"↑","shy":"­","shy;":"­","Sigma;":"Σ","sigma;":"σ","sigmaf;":"ς","sigmav;":"ς","sim;":"∼","simdot;":"⩪","sime;":"≃","simeq;":"≃","simg;":"⪞","simgE;":"⪠","siml;":"⪝","simlE;":"⪟","simne;":"≆","simplus;":"⨤","simrarr;":"⥲","slarr;":"←","SmallCircle;":"∘","smallsetminus;":"∖","smashp;":"⨳","smeparsl;":"⧤","smid;":"∣","smile;":"⌣","smt;":"⪪","smte;":"⪬","smtes;":"⪬︀","SOFTcy;":"Ь","softcy;":"ь","sol;":"/","solb;":"⧄","solbar;":"⌿","Sopf;":"𝕊","sopf;":"𝕤","spades;":"♠","spadesuit;":"♠","spar;":"∥","sqcap;":"⊓","sqcaps;":"⊓︀","sqcup;":"⊔","sqcups;":"⊔︀","Sqrt;":"√","sqsub;":"⊏","sqsube;":"⊑","sqsubset;":"⊏","sqsubseteq;":"⊑","sqsup;":"⊐","sqsupe;":"⊒","sqsupset;":"⊐","sqsupseteq;":"⊒","squ;":"□","Square;":"□","square;":"□","SquareIntersection;":"⊓","SquareSubset;":"⊏","SquareSubsetEqual;":"⊑","SquareSuperset;":"⊐","SquareSupersetEqual;":"⊒","SquareUnion;":"⊔","squarf;":"▪","squf;":"▪","srarr;":"→","Sscr;":"𝒮","sscr;":"𝓈","ssetmn;":"∖","ssmile;":"⌣","sstarf;":"⋆","Star;":"⋆","star;":"☆","starf;":"★","straightepsilon;":"ϵ","straightphi;":"ϕ","strns;":"¯","Sub;":"⋐","sub;":"⊂","subdot;":"⪽","subE;":"⫅","sube;":"⊆","subedot;":"⫃","submult;":"⫁","subnE;":"⫋","subne;":"⊊","subplus;":"⪿","subrarr;":"⥹","Subset;":"⋐","subset;":"⊂","subseteq;":"⊆","subseteqq;":"⫅","SubsetEqual;":"⊆","subsetneq;":"⊊","subsetneqq;":"⫋","subsim;":"⫇","subsub;":"⫕","subsup;":"⫓","succ;":"≻","succapprox;":"⪸","succcurlyeq;":"≽","Succeeds;":"≻","SucceedsEqual;":"⪰","SucceedsSlantEqual;":"≽","SucceedsTilde;":"≿","succeq;":"⪰","succnapprox;":"⪺","succneqq;":"⪶","succnsim;":"⋩","succsim;":"≿","SuchThat;":"∋","Sum;":"∑","sum;":"∑","sung;":"♪","sup1":"¹","sup1;":"¹","sup2":"²","sup2;":"²","sup3":"³","sup3;":"³","Sup;":"⋑","sup;":"⊃","supdot;":"⪾","supdsub;":"⫘","supE;":"⫆","supe;":"⊇","supedot;":"⫄","Superset;":"⊃","SupersetEqual;":"⊇","suphsol;":"⟉","suphsub;":"⫗","suplarr;":"⥻","supmult;":"⫂","supnE;":"⫌","supne;":"⊋","supplus;":"⫀","Supset;":"⋑","supset;":"⊃","supseteq;":"⊇","supseteqq;":"⫆","supsetneq;":"⊋","supsetneqq;":"⫌","supsim;":"⫈","supsub;":"⫔","supsup;":"⫖","swarhk;":"⤦","swArr;":"⇙","swarr;":"↙","swarrow;":"↙","swnwar;":"⤪","szlig":"ß","szlig;":"ß","Tab;":"\t","target;":"⌖","Tau;":"Τ","tau;":"τ","tbrk;":"⎴","Tcaron;":"Ť","tcaron;":"ť","Tcedil;":"Ţ","tcedil;":"ţ","Tcy;":"Т","tcy;":"т","tdot;":"⃛","telrec;":"⌕","Tfr;":"𝔗","tfr;":"𝔱","there4;":"∴","Therefore;":"∴","therefore;":"∴","Theta;":"Θ","theta;":"θ","thetasym;":"ϑ","thetav;":"ϑ","thickapprox;":"≈","thicksim;":"∼","ThickSpace;":"  ","thinsp;":" ","ThinSpace;":" ","thkap;":"≈","thksim;":"∼","THORN":"Þ","thorn":"þ","THORN;":"Þ","thorn;":"þ","Tilde;":"∼","tilde;":"˜","TildeEqual;":"≃","TildeFullEqual;":"≅","TildeTilde;":"≈","times":"×","times;":"×","timesb;":"⊠","timesbar;":"⨱","timesd;":"⨰","tint;":"∭","toea;":"⤨","top;":"⊤","topbot;":"⌶","topcir;":"⫱","Topf;":"𝕋","topf;":"𝕥","topfork;":"⫚","tosa;":"⤩","tprime;":"‴","TRADE;":"™","trade;":"™","triangle;":"▵","triangledown;":"▿","triangleleft;":"◃","trianglelefteq;":"⊴","triangleq;":"≜","triangleright;":"▹","trianglerighteq;":"⊵","tridot;":"◬","trie;":"≜","triminus;":"⨺","TripleDot;":"⃛","triplus;":"⨹","trisb;":"⧍","tritime;":"⨻","trpezium;":"⏢","Tscr;":"𝒯","tscr;":"𝓉","TScy;":"Ц","tscy;":"ц","TSHcy;":"Ћ","tshcy;":"ћ","Tstrok;":"Ŧ","tstrok;":"ŧ","twixt;":"≬","twoheadleftarrow;":"↞","twoheadrightarrow;":"↠","Uacute":"Ú","uacute":"ú","Uacute;":"Ú","uacute;":"ú","Uarr;":"↟","uArr;":"⇑","uarr;":"↑","Uarrocir;":"⥉","Ubrcy;":"Ў","ubrcy;":"ў","Ubreve;":"Ŭ","ubreve;":"ŭ","Ucirc":"Û","ucirc":"û","Ucirc;":"Û","ucirc;":"û","Ucy;":"У","ucy;":"у","udarr;":"⇅","Udblac;":"Ű","udblac;":"ű","udhar;":"⥮","ufisht;":"⥾","Ufr;":"𝔘","ufr;":"𝔲","Ugrave":"Ù","ugrave":"ù","Ugrave;":"Ù","ugrave;":"ù","uHar;":"⥣","uharl;":"↿","uharr;":"↾","uhblk;":"▀","ulcorn;":"⌜","ulcorner;":"⌜","ulcrop;":"⌏","ultri;":"◸","Umacr;":"Ū","umacr;":"ū","uml":"¨","uml;":"¨","UnderBar;":"_","UnderBrace;":"⏟","UnderBracket;":"⎵","UnderParenthesis;":"⏝","Union;":"⋃","UnionPlus;":"⊎","Uogon;":"Ų","uogon;":"ų","Uopf;":"𝕌","uopf;":"𝕦","UpArrow;":"↑","Uparrow;":"⇑","uparrow;":"↑","UpArrowBar;":"⤒","UpArrowDownArrow;":"⇅","UpDownArrow;":"↕","Updownarrow;":"⇕","updownarrow;":"↕","UpEquilibrium;":"⥮","upharpoonleft;":"↿","upharpoonright;":"↾","uplus;":"⊎","UpperLeftArrow;":"↖","UpperRightArrow;":"↗","Upsi;":"ϒ","upsi;":"υ","upsih;":"ϒ","Upsilon;":"Υ","upsilon;":"υ","UpTee;":"⊥","UpTeeArrow;":"↥","upuparrows;":"⇈","urcorn;":"⌝","urcorner;":"⌝","urcrop;":"⌎","Uring;":"Ů","uring;":"ů","urtri;":"◹","Uscr;":"𝒰","uscr;":"𝓊","utdot;":"⋰","Utilde;":"Ũ","utilde;":"ũ","utri;":"▵","utrif;":"▴","uuarr;":"⇈","Uuml":"Ü","uuml":"ü","Uuml;":"Ü","uuml;":"ü","uwangle;":"⦧","vangrt;":"⦜","varepsilon;":"ϵ","varkappa;":"ϰ","varnothing;":"∅","varphi;":"ϕ","varpi;":"ϖ","varpropto;":"∝","vArr;":"⇕","varr;":"↕","varrho;":"ϱ","varsigma;":"ς","varsubsetneq;":"⊊︀","varsubsetneqq;":"⫋︀","varsupsetneq;":"⊋︀","varsupsetneqq;":"⫌︀","vartheta;":"ϑ","vartriangleleft;":"⊲","vartriangleright;":"⊳","Vbar;":"⫫","vBar;":"⫨","vBarv;":"⫩","Vcy;":"В","vcy;":"в","VDash;":"⊫","Vdash;":"⊩","vDash;":"⊨","vdash;":"⊢","Vdashl;":"⫦","Vee;":"⋁","vee;":"∨","veebar;":"⊻","veeeq;":"≚","vellip;":"⋮","Verbar;":"‖","verbar;":"|","Vert;":"‖","vert;":"|","VerticalBar;":"∣","VerticalLine;":"|","VerticalSeparator;":"❘","VerticalTilde;":"≀","VeryThinSpace;":" ","Vfr;":"𝔙","vfr;":"𝔳","vltri;":"⊲","vnsub;":"⊂⃒","vnsup;":"⊃⃒","Vopf;":"𝕍","vopf;":"𝕧","vprop;":"∝","vrtri;":"⊳","Vscr;":"𝒱","vscr;":"𝓋","vsubnE;":"⫋︀","vsubne;":"⊊︀","vsupnE;":"⫌︀","vsupne;":"⊋︀","Vvdash;":"⊪","vzigzag;":"⦚","Wcirc;":"Ŵ","wcirc;":"ŵ","wedbar;":"⩟","Wedge;":"⋀","wedge;":"∧","wedgeq;":"≙","weierp;":"℘","Wfr;":"𝔚","wfr;":"𝔴","Wopf;":"𝕎","wopf;":"𝕨","wp;":"℘","wr;":"≀","wreath;":"≀","Wscr;":"𝒲","wscr;":"𝓌","xcap;":"⋂","xcirc;":"◯","xcup;":"⋃","xdtri;":"▽","Xfr;":"𝔛","xfr;":"𝔵","xhArr;":"⟺","xharr;":"⟷","Xi;":"Ξ","xi;":"ξ","xlArr;":"⟸","xlarr;":"⟵","xmap;":"⟼","xnis;":"⋻","xodot;":"⨀","Xopf;":"𝕏","xopf;":"𝕩","xoplus;":"⨁","xotime;":"⨂","xrArr;":"⟹","xrarr;":"⟶","Xscr;":"𝒳","xscr;":"𝓍","xsqcup;":"⨆","xuplus;":"⨄","xutri;":"△","xvee;":"⋁","xwedge;":"⋀","Yacute":"Ý","yacute":"ý","Yacute;":"Ý","yacute;":"ý","YAcy;":"Я","yacy;":"я","Ycirc;":"Ŷ","ycirc;":"ŷ","Ycy;":"Ы","ycy;":"ы","yen":"¥","yen;":"¥","Yfr;":"𝔜","yfr;":"𝔶","YIcy;":"Ї","yicy;":"ї","Yopf;":"𝕐","yopf;":"𝕪","Yscr;":"𝒴","yscr;":"𝓎","YUcy;":"Ю","yucy;":"ю","yuml":"ÿ","Yuml;":"Ÿ","yuml;":"ÿ","Zacute;":"Ź","zacute;":"ź","Zcaron;":"Ž","zcaron;":"ž","Zcy;":"З","zcy;":"з","Zdot;":"Ż","zdot;":"ż","zeetrf;":"ℨ","ZeroWidthSpace;":"​","Zeta;":"Ζ","zeta;":"ζ","Zfr;":"ℨ","zfr;":"𝔷","ZHcy;":"Ж","zhcy;":"ж","zigrarr;":"⇝","Zopf;":"ℤ","zopf;":"𝕫","Zscr;":"𝒵","zscr;":"𝓏","zwj;":"‍","zwnj;":"‌"},"ozel":{"0":"�","13":"\r","128":"€","129":"","130":"‚","131":"ƒ","132":"„","133":"…","134":"†","135":"‡","136":"ˆ","137":"‰","138":"Š","139":"‹","140":"Œ","141":"","142":"Ž","143":"","144":"","145":"‘","146":"’","147":"“","148":"”","149":"•","150":"–","151":"—","152":"˜","153":"™","154":"š","155":"›","156":"œ","157":"","158":"ž","159":"Ÿ"},"gecersiz":[1,2,3,4,5,6,7,8,11,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,127,128,129,130,131,132,133,134,135,136,137,138,139,140,141,142,143,144,145,146,147,148,149,150,151,152,153,154,155,156,157,158,159,64976,64977,64978,64979,64980,64981,64982,64983,64984,64985,64986,64987,64988,64989,64990,64991,64992,64993,64994,64995,64996,64997,64998,64999,65000,65001,65002,65003,65004,65005,65006,65007,65534,65535,131070,131071,196606,196607,262142,262143,327678,327679,393214,393215,458750,458751,524286,524287,589822,589823,655358,655359,720894,720895,786430,786431,851966,851967,917502,917503,983038,983039,1048574,1048575,1114110,1114111]}"####;
