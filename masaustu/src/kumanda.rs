//! D madde 2: Kumanda çekirdeği Moorline.exe'nin içinde (eski kumanda.exe --hub'ın yerine; kumanda/pc/src/cekirdek.rs'ten).
//! Sözleşme aynı (docs/protocol-kumanda.md): yalnız 127.0.0.1:8790 (KUMANDA_PORT ezer), her /yerel/* isteği
//! `X-Yerel: <%APPDATA%\Kumanda\yerel.jeton>` + `Host: 127.0.0.1:<port>`; telefon Göz ucu üzerinden gelir (sunucu.rs vekili).
//! Tek bloklayan istek döngüsü, timer yok. tiny_http yerine std: yalnız yerel, tek istek/bağlantı (Connection: close).
//! Fark: /yerel/cik ve /yerel/tepsi yalnız "tamam" der (süreç Moorline'ın; tepsi Moorline'ın), eylemler.txt %APPDATA%\Kumanda'da.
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

struct Eylem {
    id: String,
    ad: String,
    simge: String,
    exe: String,
    arg: String,
    surec: String,
    one: bool,
    /// Telefonda açılacak adres (öne çıkan kart); boşsa telefonda bir şey açılmaz.
    telefon: String,
}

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
    if !os::tek_ornek(port) {
        crate::kayit("kumanda: başka çekirdek açık, dokunulmuyor");
        return;
    }
    let Ok(dinle) = TcpListener::bind(("127.0.0.1", port)) else {
        crate::kayit(&format!("kumanda: {port} kullanımda"));
        return;
    };
    let jeton = jeton_hazirla(); // bağlandıktan sonra: çalışan örneğin jetonu ezilmesin
    eylem_dosyasi_hazirla();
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

// ---------- eylemler.txt ----------

fn eylemleri_oku() -> Vec<Eylem> {
    let s = std::fs::read_to_string(os::eylem_dosyasi()).unwrap_or_default();
    s.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let p: Vec<&str> = l.split('|').map(str::trim).collect();
            let g = |i: usize| p.get(i).copied().unwrap_or("").to_string();
            if p.len() < 4 || p[0].is_empty() || p[0] == "conch" {
                return None;
            }
            Some(Eylem {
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

const GUC: [&str; 4] = ["kilitle", "uyku", "yeniden", "kapat"];

/// {"eylemler":[{id,ad,simge,exe,arg,surec,one}]} → eylemler.txt. Hatalı öğenin sırasını döner.
fn eylemleri_yaz(j: &Value) -> Result<usize, usize> {
    let liste = j["eylemler"].as_array().ok_or(0usize)?;
    let mut s = String::from("# id|ad|simge|exe|argüman|süreç adı|one|telefon\n");
    let mut idler: Vec<&str> = Vec::new();
    for (i, e) in liste.iter().enumerate() {
        let a = |k: &str| e[k].as_str().unwrap_or("").trim();
        let alanlar = [a("id"), a("ad"), a("simge"), a("exe"), a("arg"), a("surec"), a("telefon")];
        let bozuk = alanlar
            .iter()
            .any(|f| f.contains('|') || f.chars().any(char::is_control));
        let id = alanlar[0];
        if bozuk
            || id.is_empty()
            || id.starts_with('#')
            || alanlar[1].is_empty()
            || alanlar[3].is_empty()
            || GUC.contains(&id)
            || id == "conch"
            || idler.contains(&id)
        {
            return Err(i);
        }
        idler.push(id);
        s += &alanlar[..6].join("|");
        s += if e["one"].as_bool() == Some(true) { "|1|" } else { "||" };
        s += alanlar[6];
        s += "\n";
    }
    std::fs::write(os::eylem_dosyasi(), s).map_err(|_| liste.len())?;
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

fn eylem_dosyasi_hazirla() {
    let yol = os::eylem_dosyasi();
    if yol.exists() {
        return;
    }
    let adaylar = [
        r"claude|Claude|sparkle|C:\Windows\explorer.exe|shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude|Claude.exe|1",
        r"anydesk|AnyDesk|display.2|C:\Program Files (x86)\AnyDesk\AnyDesk.exe||AnyDesk.exe|",
    ];
    let mut s = String::from(
        "# id|ad|simge|exe|argüman|süreç adı|one|telefon\n\
         # süreç adı .exe ile bitiyorsa süreç adına, bitmiyorsa tam pencere başlığına bakılır (açık mı / öne getir).\n\
         # Güç (kilitle, uyku, yeniden, kapat) ve ses yerleşiktir. Bulunamayan satırlar # ile kapalıdır.\n",
    );
    for a in adaylar {
        let exe = os::ortam_ac(a.split('|').nth(3).unwrap_or(""));
        let var = PathBuf::from(&exe).exists()
            && a.split('|').nth(4).is_none_or(|g| {
                !g.ends_with(".py\"") || PathBuf::from(g.trim_matches('"')).exists()
            });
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
