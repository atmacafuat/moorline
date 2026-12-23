//! D madde 2: Kumanda çekirdeği Moorline.exe'nin içinde (eski kumanda.exe --hub'ın yerine; kumanda/pc/src/cekirdek.rs'ten).
//! Sözleşme aynı (docs/protocol-kumanda.md): yalnız 127.0.0.1:8790 (KUMANDA_PORT ezer), her /yerel/* isteği
//! `X-Yerel: <%APPDATA%\Kumanda\yerel.jeton>` + `Host: 127.0.0.1:<port>`; telefon Göz ucu üzerinden gelir (sunucu.rs vekili).
//! Tek bloklayan istek döngüsü, timer yok. tiny_http yerine std: yalnız yerel, tek istek/bağlantı (Connection: close).
//! Fark: /yerel/cik ve /yerel/tepsi yalnız "tamam" der (süreç Moorline'ın; tepsi Moorline'ın), eylemler.txt %APPDATA%\Kumanda'da.
use crate::deck;
use crate::kumanda_os as os;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

static DURUM: Mutex<Option<Durum>> = Mutex::new(None);
pub fn hazir() -> bool {
    DURUM.lock().unwrap().is_some()
}
/// HTTP işleyicisi ve sayfa aynı çekirdek durumunu kullanır.
pub fn dogrudan(y: &str, g: Option<&Value>) -> (u16, Value) {
    let ham = g.map(Value::to_string).unwrap_or_default();
    if ham.len() > SINIR {
        return (413, json!({"hata":"buyuk","sinir":SINIR}));
    }
    let mut d = DURUM.lock().unwrap();
    match d.as_mut() {
        Some(d) => d.yerel(None, if g.is_some() { "POST" } else { "GET" }, y, &ham),
        None => (0, Value::Null),
    }
}

const ONAY_SN: u64 = 5;
const SINIR: usize = 8192;

/// Kuru kipte SendInput yerine sayılan girdi sayısı (testler bununla doğrular).
pub static KURU_GIRDI: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

struct Durum {
    uyanma: Vec<Instant>,
    cpu_son: (u64, Instant),
    bekleyen: Arc<Mutex<Option<(String, u64)>>>,
    sira: u64,
    kuru: bool,
}

pub fn port() -> u16 {
    std::env::var("KUMANDA_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8790)
}

/// Ayrı iş parçacığında başlatılır. Elle açılmış eski kumanda.exe varsa (kilit/port onda) sessizce dönülür.
pub fn calis() {
    let port = port();
    // Önce port, sonra kilit: kilit süreç boyunca bizde kalır, port doluyken alınırsa "Başlat" bir daha deneyemez.
    let Ok(dinle) = TcpListener::bind(("127.0.0.1", port)) else {
        crate::kayit(&format!("kumanda: {port} kullanımda"));
        return;
    };
    if !os::tek_ornek(port) {
        crate::kayit("kumanda: başka çekirdek açık, dokunulmuyor");
        return;
    }
    let jeton = jeton_hazirla(); // bağlandıktan sonra: çalışan örneğin jetonu ezilmesin
    deck_hazirla();
    crate::kayit("kumanda: başlatıldı");
    *DURUM.lock().unwrap() = Some(Durum {
        uyanma: Vec::new(),
        cpu_son: (os::bellek_cpu().1, Instant::now()),
        bekleyen: Arc::new(Mutex::new(None)),
        sira: 0,
        kuru: std::env::var("KUMANDA_KURU").as_deref() == Ok("1"),
    });
    let host_ok = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    for s in dinle.incoming().flatten() {
        if !s.peer_addr().is_ok_and(|a| a.ip().is_loopback()) {
            continue; // yanıtsız düşür
        }
        let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
        let Some((m, yol, bas, mut r)) = istek_oku(s) else {
            continue;
        };
        let b = |ad: &str| {
            bas.iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(ad))
                .map(|(_, v)| v.clone())
                .unwrap_or_default()
        };
        let (host, tok, ad) = (b("Host"), b("X-Yerel"), b("X-Cihaz-Ad"));
        let kim: String = ad
            .chars()
            .filter(|c| !c.is_control() && *c != '|')
            .take(40)
            .collect();
        let kim = (!kim.is_empty()).then_some(kim);
        let (kod, cevap) = if !host_ok.contains(&host) {
            (403, json!({"hata":"host"})) // DNS rebinding
        } else if !esit(tok.as_bytes(), jeton.as_bytes()) {
            (403, json!({"hata":"jeton"}))
        } else if let Some(y) = yol.strip_prefix("/yerel/") {
            // Gövde yalnız doğrulamadan sonra okunur.
            let n: usize = b("Content-Length").trim().parse().unwrap_or(0);
            let mut ham = Vec::new();
            if n > SINIR {
                // okunmamış gövdeyle kapatılan soket RST gönderir, istemci yanıtı göremez: 64 KB'a kadar boşa oku
                let _ = std::io::copy(
                    &mut r.by_ref().take(n.min(1 << 16) as u64),
                    &mut std::io::sink(),
                );
                (413, json!({"hata":"buyuk","sinir":SINIR}))
            } else if r.by_ref().take(n as u64).read_to_end(&mut ham).is_err() || ham.len() < n {
                (400, json!({"hata":"govde"}))
            } else {
                DURUM.lock().unwrap().as_mut().unwrap().yerel(
                    kim.as_deref(),
                    &m,
                    y,
                    &String::from_utf8(ham).unwrap_or_default(),
                )
            }
        } else {
            (404, json!({"hata":"yok"}))
        };
        let g = cevap.to_string();
        let mut s = r.into_inner();
        let _ = write!(
            s,
            "HTTP/1.1 {kod} {}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{g}",
            match kod {
                200 => "OK",
                400 => "Bad Request",
                403 => "Forbidden",
                404 => "Not Found",
                500 => "Internal Server Error",
                _ => "Payload Too Large",
            },
            g.len()
        );
        let _ = s.flush();
        let _ = s.shutdown(std::net::Shutdown::Write);
    }
}

/// İstek satırı + başlıklar (toplam en çok 16 KB). (yöntem, yol, başlıklar, okuyucu — gövde içinde kalır)
fn istek_oku(
    s: TcpStream,
) -> Option<(String, String, Vec<(String, String)>, BufReader<TcpStream>)> {
    let mut r = BufReader::new(s);
    let mut satir = String::new();
    let mut kalan = 16384usize;
    let mut oku = |r: &mut BufReader<TcpStream>, satir: &mut String| -> Option<()> {
        satir.clear();
        let n = r.by_ref().take(kalan as u64).read_line(satir).ok()?;
        kalan = kalan.checked_sub(n)?;
        (n > 0 && satir.ends_with('\n')).then_some(())
    };
    oku(&mut r, &mut satir)?;
    let mut p = satir.split_whitespace();
    let (m, yol) = (
        p.next()?.to_string(),
        p.next()?.split('?').next()?.to_string(),
    );
    let mut bas = Vec::new();
    loop {
        oku(&mut r, &mut satir)?;
        let l = satir.trim_end_matches(['\r', '\n']);
        if l.is_empty() {
            break;
        }
        let (k, v) = l.split_once(':')?;
        bas.push((k.trim().to_string(), v.trim().to_string()));
    }
    Some((m, yol, bas, r))
}

/// Sabit zamanlı karşılaştırma.
fn esit(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |r, (x, y)| r | (x ^ y)) == 0
}

/// 32 rastgele bayt → hex → yerel.jeton (yalnız bu kullanıcı okuyabilir).
fn jeton_hazirla() -> String {
    let mut r = [0u8; 32];
    os::rastgele(&mut r);
    let jeton = hex(&r);
    let d = os::veri_dizini();
    let _ = std::fs::create_dir_all(&d);
    let _ = std::fs::remove_file(d.join("cihazlar")); // eski uzak eşleşmeler: herkes yeniden eşleşir
    let f = d.join("yerel.jeton");
    let _ = std::fs::write(&f, &jeton);
    let kul = format!(
        r"{}\{}:F",
        std::env::var("USERDOMAIN").unwrap_or_default(),
        std::env::var("USERNAME").unwrap_or_default()
    );
    let _ = std::process::Command::new("icacls")
        .arg(&f)
        .args(["/inheritance:r", "/grant:r", &kul])
        .creation_flags(0x0800_0000)
        .status();
    jeton
}

impl Durum {
    /// Eylem listesi; `ham` iken uygulamalara düzenleme alanları eklenir.
    fn eylem_listesi(&self, ham: bool) -> Vec<Value> {
        let ps = os::pencereler();
        let mut v: Vec<Value> = eylemleri_oku()
            .iter()
            .map(|e| {
                let mut o = json!({"id":e.id,"ad":e.ad,"simge":e.simge,"tur":"uygulama","acik": os::bul(&ps, &e.surec).is_some()});
                if e.one {
                    o["one"] = json!(true);
                }
                if !e.telefon.is_empty() {
                    o["telefon"] = json!(e.telefon);
                }
                if ham {
                    o["exe"] = json!(e.exe);
                    o["arg"] = json!(e.arg);
                    o["surec"] = json!(e.surec);
                    o["telefon"] = json!(e.telefon);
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

    /// `kim`: telefon adı (X-Cihaz-Ad); None = PC.
    fn calistir(&mut self, kim: Option<&str>, id: &str) -> Value {
        match id {
            "kilitle" | "uyku" => {
                self.kaydet(kim, id);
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
                self.kaydet(kim, &format!("{id} · bekliyor"));
                let (b, kuru, yeniden) = (self.bekleyen.clone(), self.kuru, id == "yeniden");
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(ONAY_SN));
                    let mut g = b.lock().unwrap();
                    if g.as_ref().is_some_and(|(_, j)| *j == jeton) {
                        *g = None;
                        drop(g);
                        kayit_yaz(
                            &format!("{} | uygulandı", if yeniden { "yeniden" } else { "kapat" }),
                            kuru,
                        );
                        if !kuru {
                            os::kapat(yeniden);
                        }
                    }
                });
                json!({"durum":"bekliyor","sure":ONAY_SN})
            }
            "conch" => {
                self.kaydet(kim, id);
                crate::sayfalar::conch(self.kuru)
            }
            _ => {
                let Some(e) = eylemleri_oku().into_iter().find(|e| e.id == id) else {
                    return json!({"durum":"hata","neden":"bulunamadi"});
                };
                self.kaydet(kim, id);
                uygulama_ac(&e, self.kuru)
            }
        }
    }

    /// Izgara tuşu: {sayfa, konum, uzun?, izinler?}. `izinler` vekilden gelir (telefonun izinleri); PC'den gelince yok = serbest.
    fn deck_bas(&mut self, kim: Option<&str>, j: &Value) -> (u16, Value) {
        let (Some(s), Some(k)) = (j["sayfa"].as_u64(), j["konum"].as_u64()) else {
            return (400, json!({"hata":"alan"}));
        };
        let Some(d) = deck_oku() else {
            return (200, json!({"durum":"hata","neden":"bulunamadi"}));
        };
        let uzun = j["uzun"].as_bool() == Some(true);
        let tus = d.sayfalar.get(s as usize).and_then(|p| p.tuslar.get(k as usize)).and_then(Option::as_ref);
        let Some((ad, e)) = tus.and_then(|t| if uzun { t.uzun.as_ref() } else { Some(&t.kisa) }.map(|e| (t.ad.clone(), e.clone())))
        else {
            return (200, json!({"durum":"hata","neden":"bulunamadi"}));
        };
        if !eylem_izinli(&e, j) {
            return (403, json!({"hata":"izin"}));
        }
        if let deck::Eylem::Sayfa { sayfa } = e {
            return (200, json!({"durum":"sayfa","sayfa":sayfa}));
        }
        self.kaydet(kim, &format!("deck {ad}{}", if uzun { " · uzun" } else { "" }));
        if matches!(e, deck::Eylem::Coklu { .. }) && !self.kuru {
            // beklemeler çekirdeği ve vekilin 2 sn'lik isteğini tutmasın
            let kuru = self.kuru;
            std::thread::spawn(move || yurut(&e, &d, kuru));
            return (200, json!({"durum":"basladi"}));
        }
        (200, yurut(&e, &d, self.kuru))
    }

    /// Tek tuş yaz/sil: {sayfa, konum, tus: {...}|null}. Dosya bozuksa yazılmaz (üzerine yazıp kaybetmesin).
    fn deck_tus(&mut self, kim: Option<&str>, j: &Value) -> (u16, Value) {
        let (Some(s), Some(k)) = (j["sayfa"].as_u64(), j["konum"].as_u64()) else {
            return (400, json!({"hata":"alan"}));
        };
        let tus: Option<deck::Tus> = match &j["tus"] {
            Value::Null => None,
            t => match serde_json::from_value(t.clone()) {
                Ok(t) => Some(t),
                Err(_) => return (400, json!({"hata":"gecersiz","neden":"sema"})),
            },
        };
        // vekilden gelen izinler: katalog doğrulamasından önce bakılır, yoksa 403/400 farkı gizli kimlikleri ele verir
        if let Some(t) = &tus
            && !(eylem_izinli(&t.kisa, j) && t.uzun.as_ref().is_none_or(|u| eylem_izinli(u, j)))
        {
            return (403, json!({"hata":"izin"}));
        }
        let Some(mut d) = deck_oku() else {
            return (500, json!({"hata":"deck"}));
        };
        if let Err(n) = d.tus_koy(s as usize, k as usize, tus) {
            return (400, json!({"hata":"gecersiz","neden":n}));
        }
        if deck::yaz(&deck_yolu(), &d).is_err() {
            return (500, json!({"hata":"yazilamadi"}));
        }
        self.kaydet(kim, &format!("deck düzenlendi {s}/{k}"));
        (200, d.telefona())
    }

    fn kaydet(&self, kim: Option<&str>, ne: &str) {
        kayit_yaz(&format!("{ne} | {}", kim.unwrap_or("PC")), self.kuru);
    }

    fn yerel(&mut self, kim: Option<&str>, m: &str, y: &str, govde: &str) -> (u16, Value) {
        let simdi = Instant::now();
        self.uyanma.retain(|t| simdi - *t < Duration::from_secs(60));
        if kim.is_some() {
            self.uyanma.push(simdi);
        }
        let j: Value = serde_json::from_str(govde).unwrap_or(Value::Null);
        match (m, y) {
            ("GET", "durum") => {
                let (mb, cpu) = os::bellek_cpu();
                let (c0, t0) = std::mem::replace(&mut self.cpu_son, (cpu, simdi));
                let gecen = (simdi - t0).as_secs_f64().max(0.001) * 1e7;
                let yuzde = (cpu - c0) as f64 / gecen * 100.0;
                (
                    200,
                    json!({
                        "kod": "", "kalan": 0, "cihazlar": [], "ad": os::pc_adi(), "ip": os::lan_ip(),
                        "cpu": (yuzde * 10.0).round() / 10.0, "ram_mb": (mb * 10.0).round() / 10.0,
                        "uyanma_dk": self.uyanma.len(), "ses": ses_json()
                    }),
                )
            }
            ("GET", "deck") => match deck_oku() {
                Some(d) => (200, json!(d)),
                None => (500, json!({"hata":"deck"})),
            },
            ("POST", "deck/bas") => self.deck_bas(kim, &j),
            ("POST", "deck/tus") => self.deck_tus(kim, &j),
            ("GET", "eylemler") => (200, json!({"eylemler": self.eylem_listesi(true)})),
            ("POST", "eylemler") => match eylemleri_yaz(&j) {
                Ok(n) => (200, json!({"durum":"tamam","sayi":n})),
                Err(i) => (400, json!({"hata":"gecersiz","sira":i})),
            },
            ("POST", "calistir") => {
                let id = j["id"].as_str().unwrap_or("");
                if j["kuru"].as_bool() == Some(false) {
                    (200, self.calistir(kim, id))
                } else {
                    (200, kuru_calistir(id))
                }
            }
            ("GET", "kayit") => {
                let s = std::fs::read_to_string(os::veri_dizini().join("kayit.txt"))
                    .unwrap_or_default();
                let v: Vec<&str> = s.lines().collect();
                (200, json!({"satirlar": &v[v.len().saturating_sub(200)..]}))
            }
            ("POST", "tepsi") | ("POST", "cik") => (200, json!({"durum":"tamam"})), // tepsi ve süreç Moorline'ın
            ("POST", "vazgec") => {
                // PC'de tek sayaç Kumanda'nınki: hangi güç eylemi bekliyorsa iptal.
                let b = self.bekleyen.lock().unwrap().take();
                match b {
                    Some((id, _)) => {
                        self.kaydet(kim, &format!("{id} · vazgeçildi"));
                        (200, json!({"durum":"iptal","id":id}))
                    }
                    None => (200, json!({"durum":"hata","neden":"bekleyen yok"})),
                }
            }
            ("GET", "ses") => (200, ses_json()),
            ("POST", "ses") => {
                if let Some(islem) = j["islem"].as_str() {
                    if !matches!(islem, "+" | "-" | "sessiz") {
                        return (400, json!({"hata":"islem"}));
                    }
                    self.kaydet(kim, &format!("ses {islem}"));
                    if !self.kuru {
                        os::ses_tus(islem);
                        std::thread::sleep(Duration::from_millis(60)); // seviye tuştan sonra güncellenir
                    }
                    return (200, ses_json());
                }
                let seviye = j["seviye"].as_u64().map(|s| s.min(100) as u32);
                let sessiz = j["sessiz"].as_bool();
                if seviye.is_none() && sessiz.is_none() {
                    return (400, json!({"hata":"alan"}));
                }
                self.kaydet(
                    kim,
                    &format!(
                        "ses {}",
                        seviye.map_or_else(
                            || if sessiz == Some(true) {
                                "sessiz".into()
                            } else {
                                "sesli".into()
                            },
                            |s| s.to_string()
                        )
                    ),
                );
                if !self.kuru && !os::ses_ayarla(seviye, sessiz) {
                    return (
                        200,
                        json!({"seviye": null, "sessiz": false, "neden": "yok"}),
                    );
                }
                (200, ses_json())
            }
            ("GET", "parlaklik") => (200, parlaklik_json()),
            ("POST", "parlaklik") => {
                let Some(p) = j["seviye"].as_u64() else {
                    return (400, json!({"hata":"alan"}));
                };
                let p = p.min(100) as u32;
                if self.kuru {
                    self.kaydet(kim, &format!("parlaklık {p}"));
                    return (200, parlaklik_json());
                }
                if !os::parlaklik_ayarla(p) {
                    return (200, json!({"seviye": null, "neden": "yok"}));
                }
                self.kaydet(kim, &format!("parlaklık {p}"));
                (200, json!({"seviye": p}))
            }
            ("GET", "medya") => (
                200,
                match os::medya_oku() {
                    Some((b, s, o, u)) if !b.is_empty() => {
                        json!({"baslik": b, "sanatci": s, "oynuyor": o, "uygulama": u})
                    }
                    _ => json!({"baslik": null, "oynuyor": false}),
                },
            ),
            ("POST", "medya") => {
                let islem = j["islem"].as_str().unwrap_or("");
                if !matches!(islem, "oynat" | "ileri" | "geri") {
                    return (400, json!({"hata":"islem"}));
                }
                self.kaydet(kim, &format!("medya {islem}"));
                if !self.kuru {
                    os::medya_tus(islem);
                }
                (200, json!({"durum":"tamam"}))
            }
            _ => (404, json!({"hata":"yok"})),
        }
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

fn kayit_yaz(satir: &str, kuru: bool) {
    let d = os::veri_dizini();
    let _ = std::fs::create_dir_all(&d);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(d.join("kayit.txt"))
    {
        let _ = writeln!(
            f,
            "{} | {satir}{}",
            os::yerel_zaman(),
            if kuru { " | kuru" } else { "" }
        );
    }
}

// ---------- deck.json (eylemler.txt'in yerine) ----------

pub fn deck_yolu() -> PathBuf {
    os::veri_dizini().join("deck.json")
}

/// Okunamazsa (yok/bozuk) None: yazan uçlar o zaman yazmaz, dosya ezilmez.
fn deck_oku() -> Option<deck::Deck> {
    deck::oku(&deck_yolu())
}

/// Uygulama kataloğu (eski eylemler.txt satırları).
fn eylemleri_oku() -> Vec<deck::Uygulama> {
    deck_oku().map(|d| d.uygulamalar).unwrap_or_default()
}

const GUC: [&str; 4] = ["kilitle", "uyku", "yeniden", "kapat"];

/// {"eylemler":[{id,ad,simge,exe,arg,surec,one,telefon}]} → deck.json kataloğu (Helm düzenleyicisi). Hatalı öğenin sırasını döner.
/// Tuşlar kimlikle bağlı: silinen uygulamanın tuşu kalır, basınca "bulunamadi" der.
fn eylemleri_yaz(j: &Value) -> Result<usize, usize> {
    let liste = j["eylemler"].as_array().ok_or(0usize)?;
    let mut yeni = Vec::new();
    for (i, e) in liste.iter().enumerate() {
        let a = |k: &str| e[k].as_str().unwrap_or("").trim().to_string();
        let u = deck::Uygulama {
            id: a("id"),
            ad: a("ad"),
            simge: a("simge"),
            exe: a("exe"),
            arg: a("arg"),
            surec: a("surec"),
            one: e["one"].as_bool() == Some(true),
            telefon: a("telefon"),
        };
        let alanlar = [&u.id, &u.ad, &u.simge, &u.exe, &u.arg, &u.surec, &u.telefon];
        let bozuk = alanlar.iter().any(|f| f.contains('|') || f.chars().any(char::is_control));
        if bozuk
            || u.id.is_empty()
            || u.id.starts_with('#')
            || u.ad.is_empty()
            || u.exe.is_empty()
            || GUC.contains(&u.id.as_str())
            || u.id == "conch"
            || yeni.iter().any(|x: &deck::Uygulama| x.id == u.id)
        {
            return Err(i);
        }
        yeni.push(u);
    }
    let yol = deck_yolu();
    let mut d = match deck::oku(&yol) {
        Some(d) => d,
        None if !yol.exists() => deck::ice_aktar(Vec::new()),
        None => return Err(liste.len()), // bozuk dosyanın üzerine yazma
    };
    d.katalog_guncelle(yeni);
    deck::yaz(&yol, &d).map_err(|_| liste.len())?;
    Ok(liste.len())
}

/// Hiçbir şey çalıştırmadan neyin çalışacağını anlatır.
fn kuru_calistir(id: &str) -> Value {
    if GUC.contains(&id) {
        return json!({"durum":"kuru","tur":"guc","id":id,"onay": matches!(id, "yeniden" | "kapat")});
    }
    if id == "conch" {
        return json!({"durum":"kuru","tur":"uygulama","id":id});
    }
    let Some(e) = eylemleri_oku().into_iter().find(|e| e.id == id) else {
        return json!({"durum":"hata","neden":"bulunamadi"});
    };
    let exe = os::ortam_ac(&e.exe);
    let ps = os::pencereler();
    json!({"durum":"kuru","tur":"uygulama","id":id,"exe":exe,"arg":os::ortam_ac(&e.arg),
           "var": PathBuf::from(&exe).exists(),"acik": os::bul(&ps, &e.surec).is_some()})
}

/// Açıksa öne getir, değilse başlat.
fn uygulama_ac(e: &deck::Uygulama, kuru: bool) -> Value {
    let ps = os::pencereler();
    if let Some(p) = os::bul(&ps, &e.surec) {
        if !kuru {
            os::one_getir(p.hwnd);
        }
        return json!({"durum":"zaten"});
    }
    let exe = os::ortam_ac(&e.exe);
    if !PathBuf::from(&exe).exists() {
        return json!({"durum":"hata","neden":"bulunamadi"});
    }
    if kuru || os::baslat(&exe, &os::ortam_ac(&e.arg)) {
        json!({"durum":"basladi"})
    } else {
        json!({"durum":"hata","neden":"baslatilamadi"})
    }
}

/// Klavye dizisi: kuru kipte yalnız sayılır.
fn girdi(g: &[deck::Girdi], kuru: bool) -> Value {
    if kuru {
        KURU_GIRDI.fetch_add(g.len(), std::sync::atomic::Ordering::SeqCst);
        return json!({"durum":"basladi"});
    }
    if os::gonder(g) { json!({"durum":"basladi"}) } else { json!({"durum":"hata","neden":"girdi"}) }
}

/// `j["izinler"]` vekilden gelir (telefonun izinleri); yoksa istek PC'dendir, serbest.
fn eylem_izinli(e: &deck::Eylem, j: &Value) -> bool {
    let Some(iz) = j["izinler"].as_array() else { return true };
    deck::uygulama_idleri(e).into_iter().all(|id| iz.iter().any(|x| x.as_str() == Some(&format!("uygulama:{id}"))))
}

/// Izgara eylemi (izin vekilde/deck_bas'ta denetlendi). Çoklu, adımları sırayla bekleyerek çalıştırır.
fn yurut(e: &deck::Eylem, d: &deck::Deck, kuru: bool) -> Value {
    use deck::Eylem as E;
    match e {
        E::Uygulama { id } => match d.uygulama(id) {
            Some(u) => uygulama_ac(u, kuru),
            None => json!({"durum":"hata","neden":"bulunamadi"}),
        },
        E::Ac { hedef } => {
            if kuru || os::dosya_ac(hedef) { json!({"durum":"basladi"}) } else { json!({"durum":"hata","neden":"baslatilamadi"}) }
        }
        E::Tus { tuslar } => match deck::tus_dizisi(tuslar) {
            Some(g) => girdi(&g, kuru),
            None => json!({"durum":"hata","neden":"tuslar"}),
        },
        E::Metin { metin } => girdi(&deck::metin_dizisi(metin), kuru),
        E::Medya { islem } => match deck::medya_tusu(islem) {
            None => json!({"durum":"hata","neden":"islem"}),
            Some(_) if kuru => {
                KURU_GIRDI.fetch_add(2, std::sync::atomic::Ordering::SeqCst);
                json!({"durum":"basladi"})
            }
            Some((ses, k)) => {
                if ses { os::ses_tus(k) } else { os::medya_tus(k) };
                json!({"durum":"basladi"})
            }
        },
        E::Bekle { ms } => {
            std::thread::sleep(Duration::from_millis((*ms).min(10_000)));
            json!({"durum":"basladi"})
        }
        E::Coklu { adimlar } => {
            let mut son = json!({"durum":"basladi"});
            for a in adimlar {
                son = yurut(a, d, kuru);
            }
            son
        }
        E::Sayfa { sayfa } => json!({"durum":"sayfa","sayfa":sayfa}),
    }
}

/// eylemler.txt yoksa ilk kurulum adayları (bulunamayan satır # ile kapalı).
fn varsayilan_txt() -> String {
    let adaylar = [
        r"claude|Claude|sparkle|C:\Windows\explorer.exe|shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude|Claude.exe|1",
        r"anydesk|AnyDesk|display.2|C:\Program Files (x86)\AnyDesk\AnyDesk.exe||AnyDesk.exe|",
    ];
    let mut s = String::new();
    for a in adaylar {
        let exe = os::ortam_ac(a.split('|').nth(3).unwrap_or(""));
        s += if PathBuf::from(&exe).exists() { "" } else { "# " };
        s += a;
        s += "\n";
    }
    s
}

/// İlk açılışta deck.json: eski eylemler.txt (varsa; dosyaya dokunulmaz) ya da varsayılan adaylar içe aktarılır.
fn deck_hazirla() {
    let yol = deck_yolu();
    if yol.exists() {
        return;
    }
    let txt = std::fs::read_to_string(os::eylem_dosyasi()).unwrap_or_else(|_| varsayilan_txt());
    match deck::yaz(&yol, &deck::ice_aktar(deck::txt_coz(&txt))) {
        Ok(()) => crate::kayit("kumanda: deck.json oluşturuldu"),
        Err(e) => crate::kayit(&format!("kumanda: deck.json yazılamadı: {e}")),
    }
}

// ---------- kodlama ----------

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod test {
    #[test]
    fn kodlama() {
        assert_eq!(super::hex(&[10, 255]), "0aff");
        assert!(
            super::esit(b"abc", b"abc")
                && !super::esit(b"abc", b"abd")
                && !super::esit(b"ab", b"abc")
        );
        assert_eq!(crate::kumanda_os::uygulama_adi("Spotify.exe"), "Spotify");
        assert_eq!(
            crate::kumanda_os::uygulama_adi(
                "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"
            ),
            "ZuneMusic"
        );
        assert_eq!(crate::kumanda_os::uygulama_adi("Chrome"), "Chrome");
    }
}

#[cfg(test)]
mod deck_test {
    use super::*;
    use std::sync::atomic::Ordering;

    /// Kuru kip: SendInput çağrılmaz, girdi sayısı sayaçta; çoklu adımları sırayla bekler.
    #[test]
    fn kuru_yurutme_sayaci() {
        let d = deck::ice_aktar(Vec::new());
        let e: deck::Eylem = serde_json::from_value(json!({"tur":"coklu","adimlar":[
            {"tur":"tus","tuslar":"ctrl+shift+esc"},
            {"tur":"bekle","ms":20},
            {"tur":"metin","metin":"aş\n"},
            {"tur":"medya","islem":"ses+"}
        ]}))
        .unwrap();
        let once = KURU_GIRDI.load(Ordering::SeqCst);
        let t = Instant::now();
        assert_eq!(yurut(&e, &d, true), json!({"durum":"basladi"}));
        assert!(t.elapsed() >= Duration::from_millis(20));
        assert_eq!(KURU_GIRDI.load(Ordering::SeqCst) - once, 6 + 6 + 2);
        assert_eq!(yurut(&deck::Eylem::Uygulama { id: "yok".into() }, &d, true)["neden"], "bulunamadi");
        assert_eq!(yurut(&deck::Eylem::Sayfa { sayfa: 2 }, &d, true), json!({"durum":"sayfa","sayfa":2}));
    }

    #[test]
    fn tus_yazma_izni_kataloga_bakmadan() {
        let e = |id: &str| deck::Eylem::Coklu { adimlar: vec![deck::Eylem::Uygulama { id: id.into() }] };
        let j = json!({"izinler":["deck","deck_duzen","uygulama:obs"]});
        assert!(eylem_izinli(&e("obs"), &j));
        // katalogda olsun olmasın izinsiz kimlik aynı yanıtı alır: tarama yok
        assert!(!eylem_izinli(&e("gizli"), &j) && !eylem_izinli(&e("hic-yok"), &j));
        assert!(eylem_izinli(&e("gizli"), &json!({})), "PC'den gelen istek serbest");
    }
}
