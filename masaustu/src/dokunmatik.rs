//! Paket 4: touchpad + klavye + dikte kanalı. GET /kumanda/dokunmatik (imzalı Kumanda isteği, cihaz başına
//! "dokunmatik" izni) WebSocket'e yükseltilir (RFC 6455, yalnız metin çerçevesi; TLS + sabitlenmiş sertifika içinde,
//! açılış isteği HMAC + nonce'la doğrulanmış). İstek başı HTTP yok: gidiş-dönüş tek çerçeve.
//!
//! Her çerçeve tek JSON nesnesi, tür `t`. Bilinmeyen tür yok sayılır (paket 9 lazer işaretçi aynı kanala eklenir):
//!   {"t":"hareket","dx":3,"dy":-1}            göreli fare (çerçeve başı ±1000'e kırpılır)
//!   {"t":"tik","d":"sol"|"sag"|"orta","n":1|2}
//!   {"t":"kaydir","dx":0,"dy":120}             tekerlek birimi (120 = bir çentik, dy>0 yukarı)
//!   {"t":"tus","ad":"f5","mod":["ctrl"]}       bas-bırak tek SendInput'ta: kopmada basılı tuş kalmaz
//!   {"t":"yazi","m":"merhaba"}                 Unicode metin (dikte), en çok 2000 karakter
//!   {"t":"ping","n":7}                       → {"t":"pong","n":7}
//! İzin her 2 sn'de yeniden denetlenir: PC'de kapatılınca kanal kapanır; cihaz kaldırılınca oturum zaten kesilir.

use serde_json::{Value, json};
use std::{
    collections::HashSet,
    io::{BufReader, Read, Write},
    time::{Duration, Instant},
};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

pub(crate) const IZIN: &str = "dokunmatik";
const CERCEVE_SINIR: u64 = 16 * 1024;
const YAZI_SINIR: usize = 2000;
const DENETIM: Duration = Duration::from_secs(2);

/// sunucu.rs kumanda(): imza doğrulandıktan sonra buraya devredilir; bağlantı kapanana dek döner.
pub(crate) fn http<S: Read + Write>(r: &mut BufReader<S>, i: &crate::sunucu::Istek, c: &Value, iz: &HashSet<String>) {
    if !iz.contains(IZIN) {
        return crate::sunucu::yanit(r.get_mut(), 403, &json!({"hata": "izin"}));
    }
    let Some(kabul) = el_sikis(i) else {
        return crate::sunucu::yanit(r.get_mut(), 400, &json!({"hata": "websocket"}));
    };
    let _ = write!(
        r.get_mut(),
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {kabul}\r\n\r\n"
    );
    let _ = r.get_mut().flush();
    let (cid, ad) = (c["id"].as_str().unwrap_or("").to_string(), c["ad"].as_str().unwrap_or(""));
    crate::kayit(&format!("dokunmatik açıldı: {ad} ({cid})"));
    let n = oturum(r, || crate::sunucu::izinli(&cid, IZIN), gonder);
    crate::kayit(&format!("dokunmatik kapandı: {ad} ({cid}), {n} çerçeve"));
}

fn gonder(g: &[INPUT]) {
    if !g.is_empty() {
        unsafe { SendInput(g, size_of::<INPUT>() as i32) };
    }
}

/// Upgrade başlıkları → Sec-WebSocket-Accept.
fn el_sikis(i: &crate::sunucu::Istek) -> Option<String> {
    let up = i.b("Upgrade")?.eq_ignore_ascii_case("websocket");
    let anahtar = i.b("Sec-WebSocket-Key")?.trim();
    (up && i.b("Sec-WebSocket-Version")?.trim() == "13" && !anahtar.is_empty()).then(|| kabul(anahtar))
}

fn kabul(anahtar: &str) -> String {
    use base64::Engine;
    let ozet = ring::digest::digest(
        &ring::digest::SHA1_FOR_LEGACY_USE_ONLY,
        format!("{anahtar}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes(),
    );
    base64::engine::general_purpose::STANDARD.encode(ozet.as_ref())
}

/// Çerçeve döngüsü; işlenen metin çerçevesi sayısını döner. `izinli` en çok 2 sn'de bir çağrılır.
fn oturum<S: Read + Write>(r: &mut BufReader<S>, mut izinli: impl FnMut() -> bool, mut gonder: impl FnMut(&[INPUT])) -> u64 {
    let (mut n, mut son) = (0u64, Instant::now());
    while let Some((op, veri)) = cerceve_oku(r) {
        if son.elapsed() >= DENETIM {
            son = Instant::now();
            if !izinli() {
                break;
            }
        }
        match op {
            1 => {
                n += 1;
                let Ok(j) = serde_json::from_slice::<Value>(&veri) else { continue };
                if j["t"] == "ping" {
                    let p = json!({"t": "pong", "n": j["n"]}).to_string();
                    if cerceve_yaz(r.get_mut(), 1, p.as_bytes()).is_err() {
                        break;
                    }
                } else if let Some(g) = girdiler(&j) {
                    gonder(&g);
                }
            }
            9 => {
                if cerceve_yaz(r.get_mut(), 10, &veri).is_err() {
                    break;
                }
            }
            10 => {}
            _ => break, // 8 kapat, ikili, parçalı
        }
    }
    let _ = cerceve_yaz(r.get_mut(), 8, &[]);
    n
}

/// İstemci çerçevesi (maskeli zorunlu, parçalı yok). Bozuk/büyük/kopuk: None.
fn cerceve_oku(r: &mut impl Read) -> Option<(u8, Vec<u8>)> {
    let mut b = [0u8; 2];
    r.read_exact(&mut b).ok()?;
    if b[0] & 0x80 == 0 || b[1] & 0x80 == 0 {
        return None;
    }
    let uzun = match b[1] & 0x7f {
        126 => {
            let mut u = [0u8; 2];
            r.read_exact(&mut u).ok()?;
            u16::from_be_bytes(u) as u64
        }
        127 => {
            let mut u = [0u8; 8];
            r.read_exact(&mut u).ok()?;
            u64::from_be_bytes(u)
        }
        n => n as u64,
    };
    if uzun > CERCEVE_SINIR {
        return None;
    }
    let mut maske = [0u8; 4];
    r.read_exact(&mut maske).ok()?;
    let mut v = vec![0u8; uzun as usize];
    r.read_exact(&mut v).ok()?;
    v.iter_mut().enumerate().for_each(|(i, x)| *x ^= maske[i % 4]);
    Some((b[0] & 0x0f, v))
}

/// Sunucu çerçevesi (maskesiz), başlık + veri tek yazımda.
fn cerceve_yaz(w: &mut impl Write, op: u8, veri: &[u8]) -> std::io::Result<()> {
    let mut c = vec![0x80 | op];
    match veri.len() {
        n @ 0..=125 => c.push(n as u8),
        n => {
            c.push(126);
            c.extend((n.min(u16::MAX as usize) as u16).to_be_bytes());
        }
    }
    c.extend_from_slice(&veri[..veri.len().min(u16::MAX as usize)]);
    w.write_all(&c)?;
    w.flush()
}

// ---------- ileti → SendInput ----------

fn fare(dx: i32, dy: i32, veri: i32, bayrak: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: veri as u32, dwFlags: bayrak, ..Default::default() } },
    }
}

fn klavye(vk: VIRTUAL_KEY, tara: u16, bayrak: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: tara, dwFlags: bayrak, ..Default::default() } },
    }
}

/// Beyaz liste: ad → (VK, genişletilmiş mi). Tek harf/rakam da geçer (Ctrl+C gibi).
fn tus_kodu(ad: &str) -> Option<(VIRTUAL_KEY, bool)> {
    let g = |v| Some((v, true));
    let d = |v| Some((v, false));
    match ad {
        "ctrl" => d(VK_CONTROL),
        "alt" => d(VK_MENU),
        "shift" => d(VK_SHIFT),
        "win" => g(VK_LWIN),
        "sol" => g(VK_LEFT),
        "sag" => g(VK_RIGHT),
        "yukari" => g(VK_UP),
        "asagi" => g(VK_DOWN),
        "home" => g(VK_HOME),
        "end" => g(VK_END),
        "pgup" => g(VK_PRIOR),
        "pgdn" => g(VK_NEXT),
        "sil" => g(VK_DELETE),
        "geri" => d(VK_BACK),
        "enter" => d(VK_RETURN),
        "esc" => d(VK_ESCAPE),
        "tab" => d(VK_TAB),
        "bosluk" => d(VK_SPACE),
        _ => {
            if let Some(n) = ad.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()).filter(|n| (1..=12).contains(n)) {
                return d(VIRTUAL_KEY(VK_F1.0 + n - 1));
            }
            let mut c = ad.chars();
            match (c.next(), c.next()) {
                (Some(h), None) if h.is_ascii_alphanumeric() => d(VIRTUAL_KEY(h.to_ascii_uppercase() as u16)),
                _ => None,
            }
        }
    }
}

fn bas_birak(vk: VIRTUAL_KEY, genis: bool, v: &mut Vec<INPUT>, yukari: bool) {
    let mut f = if genis { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
    if yukari {
        f |= KEYEVENTF_KEYUP;
    }
    v.push(klavye(vk, 0, f));
}

/// Geçersiz ya da bilinmeyen ileti: None (yok sayılır).
fn girdiler(j: &Value) -> Option<Vec<INPUT>> {
    let i = |k: &str, s: i64| j[k].as_i64().unwrap_or(0).clamp(-s, s) as i32;
    match j["t"].as_str()? {
        "hareket" => {
            let (dx, dy) = (i("dx", 1000), i("dy", 1000));
            ((dx, dy) != (0, 0)).then(|| vec![fare(dx, dy, 0, MOUSEEVENTF_MOVE)])
        }
        "tik" => {
            let (bas, birak) = match j["d"].as_str().unwrap_or("sol") {
                "sol" => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
                "sag" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
                "orta" => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
                _ => return None,
            };
            let n = j["n"].as_u64().unwrap_or(1).clamp(1, 2);
            Some((0..n).flat_map(|_| [fare(0, 0, 0, bas), fare(0, 0, 0, birak)]).collect())
        }
        "kaydir" => {
            let (dx, dy) = (i("dx", 1200), i("dy", 1200));
            let mut v = Vec::new();
            if dy != 0 {
                v.push(fare(0, 0, dy, MOUSEEVENTF_WHEEL));
            }
            if dx != 0 {
                v.push(fare(0, 0, dx, MOUSEEVENTF_HWHEEL));
            }
            (!v.is_empty()).then_some(v)
        }
        "tus" => {
            let (vk, genis) = tus_kodu(j["ad"].as_str()?)?;
            let mut modlar = Vec::new();
            for m in j["mod"].as_array().into_iter().flatten() {
                let m = m.as_str()?;
                if !matches!(m, "ctrl" | "alt" | "shift" | "win") {
                    return None;
                }
                let k = tus_kodu(m)?;
                if !modlar.contains(&k) {
                    modlar.push(k);
                }
            }
            let mut v = Vec::new();
            modlar.iter().for_each(|&(k, g)| bas_birak(k, g, &mut v, false));
            bas_birak(vk, genis, &mut v, false);
            bas_birak(vk, genis, &mut v, true);
            modlar.iter().rev().for_each(|&(k, g)| bas_birak(k, g, &mut v, true));
            Some(v)
        }
        "yazi" => {
            let m = j["m"].as_str()?;
            if m.is_empty() || m.chars().count() > YAZI_SINIR {
                return None;
            }
            let mut v = Vec::new();
            for c in m.chars() {
                if c == '\n' {
                    bas_birak(VK_RETURN, false, &mut v, false);
                    bas_birak(VK_RETURN, false, &mut v, true);
                    continue;
                }
                if c.is_control() {
                    continue;
                }
                let mut b = [0u16; 2];
                for &u in c.encode_utf16(&mut b).iter() {
                    v.push(klavye(VIRTUAL_KEY(0), u, KEYEVENTF_UNICODE));
                    v.push(klavye(VIRTUAL_KEY(0), u, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
                }
            }
            (!v.is_empty()).then_some(v)
        }
        _ => None,
    }
}

#[cfg(test)]
mod dene {
    use super::*;
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex};

    fn yaz_istemci(s: &mut TcpStream, op: u8, veri: &[u8]) {
        let maske = [0x12u8, 0x34, 0x56, 0x78];
        let mut c = vec![0x80 | op];
        if veri.len() < 126 {
            c.push(0x80 | veri.len() as u8);
        } else {
            c.push(0x80 | 126);
            c.extend((veri.len() as u16).to_be_bytes());
        }
        c.extend(maske);
        c.extend(veri.iter().enumerate().map(|(i, x)| x ^ maske[i % 4]));
        s.write_all(&c).unwrap();
    }

    fn oku_sunucu(s: &mut TcpStream) -> (u8, Vec<u8>) {
        let mut b = [0u8; 2];
        s.read_exact(&mut b).unwrap();
        assert_eq!(b[1] & 0x80, 0, "sunucu maskelemez");
        let n = match b[1] & 0x7f {
            126 => {
                let mut u = [0u8; 2];
                s.read_exact(&mut u).unwrap();
                u16::from_be_bytes(u) as usize
            }
            n => n as usize,
        };
        let mut v = vec![0u8; n];
        s.read_exact(&mut v).unwrap();
        (b[0] & 0x0f, v)
    }

    #[test]
    fn rfc6455_kabul() {
        assert_eq!(kabul("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
        let istek = |b: &[(&str, &str)]| crate::sunucu::Istek {
            yontem: "GET".into(),
            hedef: "/kumanda/dokunmatik".into(),
            basliklar: b.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        };
        let tam = [("upgrade", "WebSocket"), ("Sec-WebSocket-Key", "dGhlIHNhbXBsZSBub25jZQ=="), ("Sec-WebSocket-Version", "13")];
        assert_eq!(el_sikis(&istek(&tam)).as_deref(), Some("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="));
        assert!(el_sikis(&istek(&tam[1..])).is_none(), "Upgrade yok");
        assert!(el_sikis(&istek(&[tam[0], tam[1], ("Sec-WebSocket-Version", "12")])).is_none());
        assert!(el_sikis(&istek(&[tam[0], ("Sec-WebSocket-Key", " "), tam[2]])).is_none());
    }

    #[test]
    fn iletiler() {
        let mi = |g: &INPUT| unsafe { g.Anonymous.mi };
        let ki = |g: &INPUT| unsafe { g.Anonymous.ki };
        let h = girdiler(&json!({"t":"hareket","dx":5,"dy":-99999})).unwrap();
        assert_eq!((mi(&h[0]).dx, mi(&h[0]).dy, mi(&h[0]).dwFlags), (5, -1000, MOUSEEVENTF_MOVE));
        assert!(girdiler(&json!({"t":"hareket","dx":0,"dy":0})).is_none());
        assert_eq!(girdiler(&json!({"t":"tik","d":"sag","n":2})).unwrap().len(), 4);
        assert!(girdiler(&json!({"t":"tik","d":"x"})).is_none());
        let k = girdiler(&json!({"t":"kaydir","dy":-120})).unwrap();
        assert_eq!((mi(&k[0]).mouseData as i32, mi(&k[0]).dwFlags), (-120, MOUSEEVENTF_WHEEL));
        // Ctrl+Shift+Esc: 3 bas + 3 bırak, bırakma ters sırada
        let t = girdiler(&json!({"t":"tus","ad":"esc","mod":["ctrl","shift","ctrl"]})).unwrap();
        let vk: Vec<u16> = t.iter().map(|g| ki(g).wVk.0).collect();
        assert_eq!(vk, [VK_CONTROL.0, VK_SHIFT.0, VK_ESCAPE.0, VK_ESCAPE.0, VK_SHIFT.0, VK_CONTROL.0]);
        assert!(ki(&t[5]).dwFlags.contains(KEYEVENTF_KEYUP) && !ki(&t[0]).dwFlags.contains(KEYEVENTF_KEYUP));
        assert_eq!(ki(&girdiler(&json!({"t":"tus","ad":"f12"})).unwrap()[0]).wVk, VK_F12);
        assert_eq!(ki(&girdiler(&json!({"t":"tus","ad":"c","mod":["ctrl"]})).unwrap()[1]).wVk.0, b'C' as u16);
        assert!(ki(&girdiler(&json!({"t":"tus","ad":"sol"})).unwrap()[0]).dwFlags.contains(KEYEVENTF_EXTENDEDKEY));
        for kotu in [json!({"t":"tus","ad":"f13"}), json!({"t":"tus","ad":"capslock"}), json!({"t":"tus","ad":"a","mod":["esc"]})] {
            assert!(girdiler(&kotu).is_none(), "{kotu}");
        }
        // Unicode: ş tek birim, 😀 iki birim (vekil çift), \n Enter
        let y = girdiler(&json!({"t":"yazi","m":"ş😀\n"})).unwrap();
        assert_eq!(y.len(), 2 + 4 + 2);
        assert_eq!((ki(&y[0]).wScan, ki(&y[0]).dwFlags), ('ş' as u16, KEYEVENTF_UNICODE));
        assert!(girdiler(&json!({"t":"yazi","m":"x".repeat(YAZI_SINIR + 1)})).is_none());
        assert!(girdiler(&json!({"t":"lazer","x":0.5})).is_none(), "bilinmeyen tür yok sayılır");
    }

    /// Yerel soket üzerinden tam döngü: ping gidiş-dönüşü < 30 ms, girdiler sayaçta, bozuk çerçeve kanalı düşürmez
    /// (bilinmeyen tür/bozuk JSON), büyük çerçeve ve izin kapanınca kanal kapanır.
    #[test]
    fn kanal_gecikme_ve_sayac() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let adres = l.local_addr().unwrap();
        let sayac = Arc::new(Mutex::new(Vec::<u32>::new()));
        let (s2, izin) = (sayac.clone(), Arc::new(Mutex::new(true)));
        let iz2 = izin.clone();
        let sunucu = std::thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            s.set_nodelay(true).unwrap();
            let mut r = BufReader::new(s);
            oturum(&mut r, || *iz2.lock().unwrap(), |g| s2.lock().unwrap().extend(g.iter().map(|x| x.r#type.0)))
        });
        let mut c = TcpStream::connect(adres).unwrap();
        c.set_nodelay(true).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();

        yaz_istemci(&mut c, 1, br#"{"t":"hareket","dx":3,"dy":4}"#);
        yaz_istemci(&mut c, 1, br#"{"t":"tik","d":"sol"}"#);
        yaz_istemci(&mut c, 1, br#"{"t":"tus","ad":"f5","mod":["alt"]}"#);
        yaz_istemci(&mut c, 1, r#"{"t":"yazi","m":"merhaba dünya, şöyle"}"#.as_bytes());
        yaz_istemci(&mut c, 1, br#"{"t":"lazer","x":1}"#);
        yaz_istemci(&mut c, 1, b"bozuk{");
        yaz_istemci(&mut c, 9, b"canli");
        assert_eq!(oku_sunucu(&mut c), (10, b"canli".to_vec()));

        let mut sureler = Vec::new();
        for n in 0..200 {
            let t0 = Instant::now();
            yaz_istemci(&mut c, 1, format!(r#"{{"t":"ping","n":{n}}}"#).as_bytes());
            let (op, v) = oku_sunucu(&mut c);
            sureler.push(t0.elapsed());
            assert_eq!(op, 1);
            assert_eq!(serde_json::from_slice::<Value>(&v).unwrap(), json!({"t":"pong","n":n}));
        }
        sureler.sort();
        let (orta, en) = (sureler[100], sureler[199]);
        eprintln!("gidiş-dönüş: orta {orta:?}, en kötü {en:?}");
        assert!(orta < Duration::from_millis(30) && sureler[190] < Duration::from_millis(30), "{orta:?} / {en:?}");

        {
            let s = sayac.lock().unwrap();
            let fare = s.iter().filter(|t| **t == INPUT_MOUSE.0).count();
            let klav = s.iter().filter(|t| **t == INPUT_KEYBOARD.0).count();
            assert_eq!(fare, 1 + 2); // hareket + bas/bırak
            assert_eq!(klav, 4 + "merhaba dünya, şöyle".chars().count() * 2);
        }
        // izin kapandı: 2 sn sonraki ilk çerçevede kanal kapanır (kapat çerçevesi gelir)
        *izin.lock().unwrap() = false;
        std::thread::sleep(DENETIM + Duration::from_millis(50));
        yaz_istemci(&mut c, 1, br#"{"t":"hareket","dx":1,"dy":1}"#);
        assert_eq!(oku_sunucu(&mut c).0, 8);
        assert_eq!(sunucu.join().unwrap(), 4 + 2 + 200);
        assert_eq!(sayac.lock().unwrap().iter().filter(|t| **t == INPUT_MOUSE.0).count(), 3, "kapandıktan sonra girdi yok");
    }

    #[test]
    fn buyuk_cerceve_kapatir() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let adres = l.local_addr().unwrap();
        let t = std::thread::spawn(move || {
            let (s, _) = l.accept().unwrap();
            oturum(&mut BufReader::new(s), || true, |_| panic!("girdi olmamalı"))
        });
        let mut c = TcpStream::connect(adres).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        // 64 bit uzunluk, sınırın üstünde: gövde okunmadan kapanır
        let mut b = vec![0x81, 0x80 | 127];
        b.extend((CERCEVE_SINIR + 1).to_be_bytes());
        c.write_all(&b).unwrap();
        assert_eq!(t.join().unwrap(), 0);
        assert_eq!(oku_sunucu(&mut c).0, 8);
    }
}
