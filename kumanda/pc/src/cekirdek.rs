// Çekirdek: tek bloklayan istek döngüsü, timer yok. Durum bu döngünün sahibidir.
use crate::os;
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tiny_http::{Header, Response, Server};

pub const PORT: u16 = 8790;
const KOD_OMRU: u64 = 60;
const KILIT: u64 = 60;
const PENCERE_SN: i64 = 30;
const ONAY_SN: u64 = 5;

struct Cihaz {
    id: String,
    anahtar: Vec<u8>,
    ad: String,
    son: Option<(String, Instant)>,
}

struct Eylem {
    id: String,
    ad: String,
    simge: String,
    exe: String,
    arg: String,
    surec: String,
    one: bool,
}

struct Basliklar {
    cihaz: String,
    zaman: String,
    nonce: String,
    imza: String,
}

struct Durum {
    cihazlar: Vec<Cihaz>,
    kod: Option<(String, Instant)>,
    yanlis: u32,
    kilit: Option<Instant>,
    nonce: HashMap<String, Instant>,
    uyanma: Vec<Instant>,
    cpu_son: (u64, Instant),
    bekleyen: Arc<Mutex<Option<(String, u64)>>>,
    sira: u64,
    kuru: bool,
    hub: bool,
}

/// `hub`: Helm'in alt süreci. Tepsi yok; stdin kapanınca (ebeveyn öldü) çıkar.
pub fn calis(hub: bool) {
    let Ok(server) = Server::http(("0.0.0.0", PORT)) else { return };
    os::mdns(PORT);
    eylem_dosyasi_hazirla();
    if hub {
        // Accept döngüsüne dokunmadan: ayrı iş parçacığı stdin EOF/hatasında süreci bitirir.
        std::thread::spawn(|| {
            let mut b = [0u8; 64];
            while matches!(std::io::stdin().read(&mut b), Ok(n) if n > 0) {}
            std::process::exit(0);
        });
    } else if ayar_oku().get("kapanis").map(String::as_str) == Some("tepsi") {
        os::tepsi(true);
    }
    let mut d = Durum {
        cihazlar: cihazlari_yukle(),
        kod: None,
        yanlis: 0,
        kilit: None,
        nonce: HashMap::new(),
        uyanma: Vec::new(),
        cpu_son: (os::bellek_cpu().1, Instant::now()),
        bekleyen: Arc::new(Mutex::new(None)),
        sira: 0,
        kuru: std::env::var("KUMANDA_KURU").as_deref() == Ok("1"),
        hub,
    };
    let json_baslik = Header::from_bytes("Content-Type", "application/json; charset=utf-8").unwrap();

    for mut istek in server.incoming_requests() {
        let ip = istek.remote_addr().map(|a| a.ip());
        if !ip.is_some_and(ozel) {
            continue; // yanıtsız düşür
        }
        let yol = istek.url().split('?').next().unwrap_or("").to_string();
        let m = istek.method().as_str().to_string();
        let b = |ad: &'static str| {
            istek.headers().iter().find(|h| h.field.equiv(ad)).map(|h| h.value.as_str().to_string()).unwrap_or_default()
        };
        let h = Basliklar { cihaz: b("X-Cihaz"), zaman: b("X-Zaman"), nonce: b("X-Nonce"), imza: b("X-Imza") };
        // Host da yerel olmalı: DNS rebinding ile aynı kökene geçen sayfa X-Yerel'i gönderebilir.
        let host = b("Host");
        let host_yerel = matches!(host.rsplit_once(':').map_or(host.as_str(), |(a, _)| a), "127.0.0.1" | "localhost" | "[::1]");
        let yerel_baslik = b("X-Yerel") == "1" && host_yerel;
        let mut ham = Vec::new();
        let _ = istek.as_reader().take(8193).read_to_end(&mut ham);
        let buyuk = ham.len() > 8192;
        ham.truncate(8192); // imzalı uçlar için eski davranış: 8192'de kes
        let govde = String::from_utf8(ham).unwrap_or_default();

        let mut cik = false;
        let (kod, cevap) = if let Some(y) = yol.strip_prefix("/yerel/") {
            if !ip.is_some_and(|i| i.is_loopback()) {
                (404, json!({"hata":"yok"}))
            } else if !yerel_baslik {
                // Tarayıcı sayfası özel başlığı ön istek olmadan gönderemez.
                (403, json!({"hata":"baslik"}))
            } else if buyuk {
                (413, json!({"hata":"buyuk","sinir":8192}))
            } else {
                cik = y == "cik" && m == "POST";
                d.yerel(&m, y, &govde)
            }
        } else {
            d.uzak(&m, &yol, &h, &govde)
        };
        let r = Response::from_string(cevap.to_string()).with_status_code(kod).with_header(json_baslik.clone());
        let _ = istek.respond(r);
        if cik {
            os::tepsi(false);
            std::thread::sleep(Duration::from_millis(100));
            std::process::exit(0);
        }
    }
}

fn ozel(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            o[0] == 10 || o[0] == 127 || (o[0] == 172 && (16..32).contains(&o[1])) || (o[0] == 192 && o[1] == 168) || (o[0] == 169 && o[1] == 254)
        }
        IpAddr::V6(a) => a.is_loopback() || a.to_ipv4_mapped().is_some_and(|v| ozel(IpAddr::V4(v))),
    }
}

impl Durum {
    fn uzak(&mut self, m: &str, yol: &str, h: &Basliklar, govde: &str) -> (u16, Value) {
        let simdi = Instant::now();
        self.uyanma.retain(|t| simdi - *t < Duration::from_secs(60));
        self.uyanma.push(simdi);
        if m == "POST" && yol == "/eslestir" {
            return self.eslestir(govde);
        }
        let ci = match self.dogrula(m, yol, h, govde) {
            Ok(i) => i,
            Err(e) => return (401, json!({ "hata": e })),
        };
        let j: Value = serde_json::from_str(govde).unwrap_or(Value::Null);
        let s = |k: &str| j[k].as_str().unwrap_or("").to_string();
        match (m, yol) {
            ("GET", "/durum") => (200, self.durum()),
            ("POST", "/calistir") => (200, self.calistir(Some(ci), &s("id"))),
            ("POST", "/vazgec") => {
                let mut b = self.bekleyen.lock().unwrap();
                if b.as_ref().is_some_and(|(id, _)| *id == s("id")) {
                    *b = None;
                    drop(b);
                    self.kaydet(Some(ci), &format!("{} · vazgeçildi", s("id")));
                    (200, json!({"durum":"iptal"}))
                } else {
                    (200, json!({"durum":"hata","neden":"bekleyen yok"}))
                }
            }
            ("POST", "/ses") => {
                let islem = s("islem");
                if !matches!(islem.as_str(), "+" | "-" | "sessiz") {
                    return (400, json!({"hata":"islem"}));
                }
                self.kaydet(Some(ci), &format!("ses {islem}"));
                if !self.kuru {
                    os::ses_tus(&islem);
                    std::thread::sleep(Duration::from_millis(60)); // seviye tuştan sonra güncellenir
                }
                (200, ses_json())
            }
            _ => (404, json!({"hata":"yok"})),
        }
    }

    fn dogrula(&mut self, m: &str, yol: &str, h: &Basliklar, govde: &str) -> Result<usize, &'static str> {
        let i = self.cihazlar.iter().position(|c| c.id == h.cihaz && !h.cihaz.is_empty()).ok_or("cihaz")?;
        let z: i64 = h.zaman.parse().map_err(|_| "zaman")?;
        if (unix() - z).abs() > PENCERE_SN {
            return Err("zaman");
        }
        if h.nonce.len() != 32 || !h.nonce.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("nonce");
        }
        let imza = hex_coz(&h.imza).ok_or("imza")?;
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.cihazlar[i].anahtar).unwrap();
        mac.update(format!("{m}\n{yol}\n{}\n{}\n{govde}", h.zaman, h.nonce).as_bytes());
        mac.verify_slice(&imza).map_err(|_| "imza")?;
        let simdi = Instant::now();
        // ±30 sn penceresi → 60 sn'den eski nonce zaten zaman kontrolüne takılır.
        self.nonce.retain(|_, t| simdi - *t < Duration::from_secs(60));
        if self.nonce.insert(h.nonce.to_lowercase(), simdi).is_some() {
            return Err("tekrar");
        }
        Ok(i)
    }

    fn eslestir(&mut self, govde: &str) -> (u16, Value) {
        let simdi = Instant::now();
        if let Some(t) = self.kilit {
            if t > simdi {
                return (429, json!({"hata":"kilit","sure": (t - simdi).as_secs() + 1}));
            }
            self.kilit = None;
        }
        let j: Value = serde_json::from_str(govde).unwrap_or(Value::Null);
        let kod = j["kod"].as_str().unwrap_or("");
        let gecerli = matches!(&self.kod, Some((k, t)) if t.elapsed().as_secs() < KOD_OMRU && k == kod);
        if !gecerli {
            self.yanlis += 1;
            if self.yanlis >= 5 {
                self.yanlis = 0;
                self.kilit = Some(simdi + Duration::from_secs(KILIT));
            }
            return (401, json!({"hata":"kod"}));
        }
        self.kod = None; // tek kullanımlık
        self.yanlis = 0;
        let ad: String = j["cihaz"].as_str().unwrap_or("Telefon").chars().filter(|c| !c.is_control() && *c != '|').take(40).collect();
        let mut b = [0u8; 35];
        os::rastgele(&mut b);
        let id = hex(&b[..3]);
        let anahtar = b[3..].to_vec();
        let cevap = json!({"id": id, "anahtar": base64(&anahtar), "ad": os::pc_adi()});
        self.cihazlar.retain(|c| c.id != id);
        self.cihazlar.push(Cihaz { id, anahtar, ad, son: None });
        self.cihazlari_yaz();
        (200, cevap)
    }

    fn durum(&self) -> Value {
        json!({"ad": os::pc_adi(), "eylemler": self.eylem_listesi(false), "ses": ses_json()})
    }

    /// İmzalı /durum listesi; `ham` iken uygulamalara düzenleme alanları eklenir.
    fn eylem_listesi(&self, ham: bool) -> Vec<Value> {
        let ps = os::pencereler();
        let mut v: Vec<Value> = eylemleri_oku()
            .iter()
            .map(|e| {
                let mut o = json!({"id":e.id,"ad":e.ad,"simge":e.simge,"tur":"uygulama","acik": os::bul(&ps, &e.surec).is_some()});
                if e.one {
                    o["one"] = json!(true);
                }
                if ham {
                    o["exe"] = json!(e.exe);
                    o["arg"] = json!(e.arg);
                    o["surec"] = json!(e.surec);
                }
                o
            })
            .collect();
        for (id, ad, simge, onay) in [
            ("kilitle", "Kilitle", "lock", false),
            ("uyku", "Uyku", "moon", false),
            ("yeniden", "Yeniden", "arrow.clockwise", true),
            ("kapat", "Kapat", "power", true),
        ] {
            let mut o = json!({"id":id,"ad":ad,"simge":simge,"tur":"guc"});
            if onay {
                o["onay"] = json!(true);
            }
            v.push(o);
        }
        v
    }

    /// `ci`: imzalı istekte cihaz sırası; PC'den (/yerel) gelirse None.
    fn calistir(&mut self, ci: Option<usize>, id: &str) -> Value {
        match id {
            "kilitle" | "uyku" => {
                self.kaydet(ci, id);
                if !self.kuru {
                    let uyku = id == "uyku";
                    // Yanıt telefona ulaşsın diye kısa gecikme (tek seferlik, periyodik değil).
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(300));
                        if uyku { os::uyku() } else { os::kilitle() }
                    });
                }
                json!({"durum":"basladi"})
            }
            "yeniden" | "kapat" => {
                self.sira += 1;
                let jeton = self.sira;
                *self.bekleyen.lock().unwrap() = Some((id.to_string(), jeton));
                self.kaydet(ci, &format!("{id} · bekliyor"));
                let (b, kuru, yeniden) = (self.bekleyen.clone(), self.kuru, id == "yeniden");
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(ONAY_SN));
                    let mut g = b.lock().unwrap();
                    if g.as_ref().is_some_and(|(_, j)| *j == jeton) {
                        *g = None;
                        drop(g);
                        kayit_yaz(&format!("{} | uygulandı", if yeniden { "yeniden" } else { "kapat" }), kuru);
                        if !kuru {
                            os::kapat(yeniden);
                        }
                    }
                });
                json!({"durum":"bekliyor","sure":ONAY_SN})
            }
            _ => {
                let Some(e) = eylemleri_oku().into_iter().find(|e| e.id == id) else {
                    return json!({"durum":"hata","neden":"bulunamadi"});
                };
                self.kaydet(ci, id);
                let ps = os::pencereler();
                if let Some(p) = os::bul(&ps, &e.surec) {
                    if !self.kuru {
                        os::one_getir(p.hwnd);
                    }
                    return json!({"durum":"zaten"});
                }
                let exe = os::ortam_ac(&e.exe);
                if !PathBuf::from(&exe).exists() {
                    return json!({"durum":"hata","neden":"bulunamadi"});
                }
                if self.kuru || os::baslat(&exe, &os::ortam_ac(&e.arg)) {
                    json!({"durum":"basladi"})
                } else {
                    json!({"durum":"hata","neden":"baslatilamadi"})
                }
            }
        }
    }

    fn kaydet(&mut self, ci: Option<usize>, ne: &str) {
        let Some(c) = ci.and_then(|i| self.cihazlar.get_mut(i)) else {
            kayit_yaz(&format!("{ne} | PC"), self.kuru);
            return;
        };
        c.son = Some((ne.split(" · ").next().unwrap_or(ne).to_string(), Instant::now()));
        kayit_yaz(&format!("{ne} | {}", c.ad), self.kuru);
    }

    fn kod_json(&self) -> Value {
        match &self.kod {
            Some((k, t)) if t.elapsed().as_secs() < KOD_OMRU => json!({"kod": k, "kalan": KOD_OMRU - t.elapsed().as_secs()}),
            _ => json!({"kod": "", "kalan": 0}),
        }
    }

    fn yerel(&mut self, m: &str, y: &str, govde: &str) -> (u16, Value) {
        let j: Value = serde_json::from_str(govde).unwrap_or(Value::Null);
        match (m, y) {
            ("GET", "durum") => {
                let k = self.kod_json(); // GET kod üretmez; yalnız POST /yerel/kod
                let simdi = Instant::now();
                self.uyanma.retain(|t| simdi - *t < Duration::from_secs(60));
                let (mb, cpu) = os::bellek_cpu();
                let (c0, t0) = std::mem::replace(&mut self.cpu_son, (cpu, simdi));
                let gecen = (simdi - t0).as_secs_f64().max(0.001) * 1e7;
                let yuzde = (cpu - c0) as f64 / gecen * 100.0;
                let cihazlar: Vec<Value> = self
                    .cihazlar
                    .iter()
                    .map(|c| {
                        let son = match &c.son {
                            Some((ne, t)) => format!("{ne} · {}", once(t.elapsed().as_secs())),
                            None => "—".into(),
                        };
                        json!({"id":c.id,"cihaz":c.ad,"son":son})
                    })
                    .collect();
                (200, json!({
                    "kod": k["kod"], "kalan": k["kalan"], "ad": os::pc_adi(), "ip": os::lan_ip(),
                    "cihazlar": cihazlar,
                    "cpu": (yuzde * 10.0).round() / 10.0, "ram_mb": (mb * 10.0).round() / 10.0,
                    "uyanma_dk": self.uyanma.len(), "ses": ses_json()
                }))
            }
            ("POST", "kaldir") => {
                let id = j["id"].as_str().unwrap_or("");
                self.cihazlar.retain(|c| c.id != id);
                self.cihazlari_yaz();
                (200, json!({"durum":"tamam"}))
            }
            ("POST", "kod") => {
                let mut b = [0u8; 4];
                os::rastgele(&mut b);
                self.kod = Some((format!("{:06}", u32::from_le_bytes(b) % 1_000_000), Instant::now()));
                (200, self.kod_json())
            }
            ("GET", "eylemler") => (200, json!({"eylemler": self.eylem_listesi(true)})),
            ("POST", "eylemler") => match eylemleri_yaz(&j) {
                Ok(n) => (200, json!({"durum":"tamam","sayi":n})),
                Err(i) => (400, json!({"hata":"gecersiz","sira":i})),
            },
            ("POST", "calistir") => {
                let id = j["id"].as_str().unwrap_or("");
                if j["kuru"].as_bool() == Some(false) {
                    (200, self.calistir(None, id))
                } else {
                    (200, kuru_calistir(id))
                }
            }
            ("GET", "kayit") => {
                let s = std::fs::read_to_string(os::veri_dizini().join("kayit.txt")).unwrap_or_default();
                let v: Vec<&str> = s.lines().collect();
                (200, json!({"satirlar": &v[v.len().saturating_sub(200)..]}))
            }
            ("POST", "tepsi") => {
                if !self.hub {
                    os::tepsi(j["acik"].as_bool().unwrap_or(false));
                }
                (200, json!({"durum":"tamam"}))
            }
            ("POST", "cik") => (200, json!({"durum":"tamam"})),
            ("POST", "vazgec") => {
                // PC'de tek sayaç Kumanda'nınki: hangi güç eylemi bekliyorsa iptal.
                let b = self.bekleyen.lock().unwrap().take();
                match b {
                    Some((id, _)) => {
                        self.kaydet(None, &format!("{id} · vazgeçildi"));
                        (200, json!({"durum":"iptal","id":id}))
                    }
                    None => (200, json!({"durum":"hata","neden":"bekleyen yok"})),
                }
            }
            ("GET", "ses") => (200, ses_json()),
            ("POST", "ses") => {
                let seviye = j["seviye"].as_u64().map(|s| s.min(100) as u32);
                let sessiz = j["sessiz"].as_bool();
                if seviye.is_none() && sessiz.is_none() {
                    return (400, json!({"hata":"alan"}));
                }
                self.kaydet(None, &format!("ses {}", seviye.map_or_else(|| if sessiz == Some(true) { "sessiz".into() } else { "sesli".into() }, |s| s.to_string())));
                if !self.kuru && !os::ses_ayarla(seviye, sessiz) {
                    return (200, json!({"seviye": null, "sessiz": false, "neden": "yok"}));
                }
                (200, ses_json())
            }
            ("GET", "parlaklik") => (200, parlaklik_json()),
            ("POST", "parlaklik") => {
                let Some(p) = j["seviye"].as_u64() else { return (400, json!({"hata":"alan"})) };
                let p = p.min(100) as u32;
                if self.kuru {
                    self.kaydet(None, &format!("parlaklık {p}"));
                    return (200, parlaklik_json());
                }
                if !os::parlaklik_ayarla(p) {
                    return (200, json!({"seviye": null, "neden": "yok"}));
                }
                self.kaydet(None, &format!("parlaklık {p}"));
                (200, json!({"seviye": p}))
            }
            ("GET", "medya") => (200, match os::medya_oku() {
                Some((b, s, o, u)) if !b.is_empty() => json!({"baslik": b, "sanatci": s, "oynuyor": o, "uygulama": u}),
                _ => json!({"baslik": null, "oynuyor": false}),
            }),
            ("POST", "medya") => {
                let islem = j["islem"].as_str().unwrap_or("");
                if !matches!(islem, "oynat" | "ileri" | "geri") {
                    return (400, json!({"hata":"islem"}));
                }
                self.kaydet(None, &format!("medya {islem}"));
                if !self.kuru {
                    os::medya_tus(islem);
                }
                (200, json!({"durum":"tamam"}))
            }
            _ => (404, json!({"hata":"yok"})),
        }
    }

    fn cihazlari_yaz(&self) {
        let s: String = self.cihazlar.iter().map(|c| format!("{}|{}|{}\n", c.id, hex(&c.anahtar), c.ad)).collect();
        let d = os::veri_dizini();
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(d.join("cihazlar"), s);
    }
}

fn once(sn: u64) -> String {
    match sn {
        0..=59 => "şimdi".into(),
        60..=3599 => format!("{} dk", sn / 60),
        3600..=86399 => format!("{} sa", sn / 3600),
        _ => format!("{} gün", sn / 86400),
    }
}

fn ses_json() -> Value {
    match os::ses_oku() {
        Some((s, m)) => json!({"seviye": s, "sessiz": m}),
        None => json!({"seviye": null, "sessiz": false}),
    }
}

fn parlaklik_json() -> Value {
    match os::parlaklik_oku() {
        Some(p) => json!({"seviye": p}),
        None => json!({"seviye": null, "neden": "yok"}),
    }
}

fn unix() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn kayit_yaz(satir: &str, kuru: bool) {
    let d = os::veri_dizini();
    let _ = std::fs::create_dir_all(&d);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("kayit.txt")) {
        let _ = writeln!(f, "{} | {satir}{}", os::yerel_zaman(), if kuru { " | kuru" } else { "" });
    }
}

fn cihazlari_yukle() -> Vec<Cihaz> {
    let s = std::fs::read_to_string(os::veri_dizini().join("cihazlar")).unwrap_or_default();
    s.lines()
        .filter_map(|l| {
            let mut p = l.splitn(3, '|');
            let id = p.next()?.to_string();
            let anahtar = hex_coz(p.next()?)?;
            Some(Cihaz { id, anahtar, ad: p.next().unwrap_or("").to_string(), son: None })
        })
        .collect()
}

pub fn ayar_oku() -> HashMap<String, String> {
    std::fs::read_to_string(os::veri_dizini().join("ayar"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('=').map(|(a, b)| (a.trim().to_string(), b.trim().to_string())))
        .collect()
}

// ---------- eylemler.txt ----------

fn eylemleri_oku() -> Vec<Eylem> {
    let s = std::fs::read_to_string(os::exe_dizini().join("eylemler.txt")).unwrap_or_default();
    s.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let p: Vec<&str> = l.split('|').map(str::trim).collect();
            let g = |i: usize| p.get(i).copied().unwrap_or("").to_string();
            if p.len() < 4 || p[0].is_empty() {
                return None;
            }
            Some(Eylem { id: g(0), ad: g(1), simge: g(2), exe: g(3), arg: g(4), surec: g(5), one: g(6) == "1" })
        })
        .collect()
}

const GUC: [&str; 4] = ["kilitle", "uyku", "yeniden", "kapat"];

/// {"eylemler":[{id,ad,simge,exe,arg,surec,one}]} → eylemler.txt. Hatalı öğenin sırasını döner.
fn eylemleri_yaz(j: &Value) -> Result<usize, usize> {
    let liste = j["eylemler"].as_array().ok_or(0usize)?;
    let mut s = String::from("# id|ad|simge|exe|argüman|süreç adı|one\n");
    let mut idler: Vec<&str> = Vec::new();
    for (i, e) in liste.iter().enumerate() {
        let a = |k: &str| e[k].as_str().unwrap_or("").trim();
        let alanlar = [a("id"), a("ad"), a("simge"), a("exe"), a("arg"), a("surec")];
        let bozuk = alanlar.iter().any(|f| f.contains('|') || f.chars().any(char::is_control));
        let id = alanlar[0];
        if bozuk || id.is_empty() || id.starts_with('#') || alanlar[1].is_empty() || alanlar[3].is_empty() || GUC.contains(&id) || idler.contains(&id) {
            return Err(i);
        }
        idler.push(id);
        s += &alanlar.join("|");
        s += if e["one"].as_bool() == Some(true) { "|1\n" } else { "|\n" };
    }
    std::fs::write(os::exe_dizini().join("eylemler.txt"), s).map_err(|_| liste.len())?;
    Ok(liste.len())
}

/// Hiçbir şey çalıştırmadan neyin çalışacağını anlatır.
fn kuru_calistir(id: &str) -> Value {
    if GUC.contains(&id) {
        return json!({"durum":"kuru","tur":"guc","id":id,"onay": matches!(id, "yeniden" | "kapat")});
    }
    let Some(e) = eylemleri_oku().into_iter().find(|e| e.id == id) else {
        return json!({"durum":"hata","neden":"bulunamadi"});
    };
    let exe = os::ortam_ac(&e.exe);
    let ps = os::pencereler();
    json!({"durum":"kuru","tur":"uygulama","id":id,"exe":exe,"arg":os::ortam_ac(&e.arg),
           "var": PathBuf::from(&exe).exists(),"acik": os::bul(&ps, &e.surec).is_some()})
}

fn eylem_dosyasi_hazirla() {
    let yol = os::exe_dizini().join("eylemler.txt");
    if yol.exists() {
        return;
    }
    let adaylar = [
        r"claude|Claude|sparkle|C:\Windows\explorer.exe|shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude|Claude.exe|1",
        r"anydesk|AnyDesk|display.2|C:\Program Files (x86)\AnyDesk\AnyDesk.exe||AnyDesk.exe|",
        r#"goz|Göz|eye|%LOCALAPPDATA%\Programs\Python\Python311\pythonw.exe|"C:\AI\Projeler\goz\goz.py"|Göz|"#,
        r"minedesk|MineDesk|cube|C:\AI\Projeler\MineDesk\src-tauri\target\release\minedesk.exe||minedesk.exe|",
        r"flux|Flux|iphone|C:\AI\Projeler\flux\pc\bin\Release\net10.0-windows\Flux.exe||Flux.exe|",
        r"odak|Odak|camera|C:\AI\Projeler\telefon-kamera\panel\bin\Release\net10.0-windows\Odak.exe||Odak.exe|",
    ];
    let mut s = String::from(
        "# id|ad|simge|exe|argüman|süreç adı|one\n\
         # süreç adı .exe ile bitiyorsa süreç adına, bitmiyorsa tam pencere başlığına bakılır (açık mı / öne getir).\n\
         # Güç (kilitle, uyku, yeniden, kapat) ve ses yerleşiktir. Bulunamayan satırlar # ile kapalıdır.\n",
    );
    for a in adaylar {
        let exe = os::ortam_ac(a.split('|').nth(3).unwrap_or(""));
        let var = PathBuf::from(&exe).exists()
            && a.split('|').nth(4).is_none_or(|g| !g.ends_with(".py\"") || PathBuf::from(g.trim_matches('"')).exists());
        s += if var { "" } else { "# " };
        s += a;
        s += "\n";
    }
    let _ = std::fs::write(yol, s);
}

// ---------- kodlama ----------

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hex_coz(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

#[cfg(test)]
mod test {
    #[test]
    fn kodlama() {
        assert_eq!(super::base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(super::base64(b"fooba"), "Zm9vYmE=");
        assert_eq!(super::base64(b"foob"), "Zm9vYg==");
        assert_eq!(super::hex_coz("0aff"), Some(vec![10, 255]));
        assert!(super::ozel("192.168.1.5".parse().unwrap()) && !super::ozel("8.8.8.8".parse().unwrap()));
        assert!(!super::ozel("172.32.0.1".parse().unwrap()));
        assert_eq!(crate::os::uygulama_adi("Spotify.exe"), "Spotify");
        assert_eq!(crate::os::uygulama_adi("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"), "ZuneMusic");
        assert_eq!(crate::os::uygulama_adi("Chrome"), "Chrome");
    }
}
