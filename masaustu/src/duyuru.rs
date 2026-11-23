//! Bonjour duyurusu (goz.Dinleyici.duyur'un karşılığı): Windows'un yerleşik DNS-SD'si (DnsServiceRegister), ek kütüphane
//! yok. Servis `_goz._tcp`, örnek `Göz <PC adı>`, port 8787, boş TXT (Python'daki gibi). IP listesi 10 sn'de bir
//! denetlenir, değişince kayıt yenilenir; dur() kaydı siler (goodbye).
//! Fark (ölçüldü 2026-11-23): Windows özel ana ada (`<pc>-helm.local`, Python'un yolu) A kaydı yanıtlamıyor; SRV bu yüzden
//! PC'nin kendi `<pc>.local` adını gösterir ve adresleri Windows verir (USB 172.20.10.x / IPv6 de gelebilir).
//! ponytail: iOS Bulucu tüm IPv4 adaylarını sabitlenmiş TLS ile dener (169.254 en sona) + QR'daki `h` listesi; seçili
//! adres süzmesi gerekirse kendi mDNS yanıtlayıcımız (socket2, 5353) yazılır. Windows ASCII dışı örnek adını küçük harfe
//! çevirip yayınlıyor ("göz <pc>"); iOS adı yalnız tanı listesinde gösterir.

use std::{
    ffi::c_void,
    net::{Ipv4Addr, UdpSocket},
    sync::{Mutex, atomic::{AtomicU32, Ordering}, mpsc},
    time::Duration,
};
use windows::Win32::NetworkManagement::Dns::*;
use windows::core::PCWSTR;

static DUR: Mutex<Option<(mpsc::Sender<()>, std::thread::JoinHandle<()>)>> = Mutex::new(None);

fn genis(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Son kayıt/silme sonucu (0 = başarılı); deneme okur.
static SON_DURUM: AtomicU32 = AtomicU32::new(u32::MAX);

/// Kayıt/silme tamamlandı: Windows'un verdiği kopya serbest bırakılır, bekleyene haber verilir.
unsafe extern "system" fn bitti(durum: u32, bag: *const c_void, inst: *const DNS_SERVICE_INSTANCE) {
    SON_DURUM.store(durum, Ordering::SeqCst);
    unsafe {
        if !inst.is_null() {
            DnsServiceFreeInstance(inst);
        }
        if !bag.is_null() {
            let _ = (*(bag as *const mpsc::SyncSender<()>)).try_send(());
        }
    }
}

struct Kayit {
    istek: DNS_SERVICE_REGISTER_REQUEST,
    _haber: Box<mpsc::SyncSender<()>>,
    al: mpsc::Receiver<()>,
}

fn kaydet(tur: &str, ornek: &str, host: &str, port: u16, ip: Ipv4Addr) -> Option<Kayit> {
    let (tx, al) = mpsc::sync_channel(4);
    let haber = Box::new(tx);
    let (ad, h) = (genis(&format!("{ornek}.{tur}.local")), genis(&format!("{host}.local")));
    let ip4 = u32::from_ne_bytes(ip.octets()); // IP4_ADDRESS: ağ bayt sırası
    unsafe {
        let inst = DnsServiceConstructInstance(PCWSTR(ad.as_ptr()), PCWSTR(h.as_ptr()), Some(&ip4), None, port, 0, 0, 0, std::ptr::null(), std::ptr::null());
        if inst.is_null() {
            return None;
        }
        let istek = DNS_SERVICE_REGISTER_REQUEST {
            Version: 1, // DNS_QUERY_REQUEST_VERSION1
            InterfaceIndex: 0,
            pServiceInstance: inst,
            pRegisterCompletionCallback: Some(bitti),
            pQueryContext: &*haber as *const _ as *mut c_void,
            ..Default::default()
        };
        if DnsServiceRegister(&istek, None) != 9506 {
            // DNS_REQUEST_PENDING değil
            DnsServiceFreeInstance(inst);
            return None;
        }
        let _ = al.recv_timeout(Duration::from_secs(3));
        Some(Kayit { istek, _haber: haber, al })
    }
}

fn sil(k: Kayit) {
    unsafe {
        if DnsServiceDeRegister(&k.istek, None) == 9506 {
            let _ = k.al.recv_timeout(Duration::from_secs(3));
        }
        DnsServiceFreeInstance(k.istek.pServiceInstance);
    }
}

/// Varsayılan rota arayüzünün adresi listedeyse o, değilse ilki.
fn secilen(ipler: &[String]) -> Option<Ipv4Addr> {
    let ana = UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("192.0.2.1:9").and_then(|_| s.local_addr())).ok().map(|a| a.ip().to_string());
    ipler.iter().find(|i| Some(*i) == ana.as_ref()).or(ipler.first())?.parse().ok()
}

/// Ağ açıldı (yalnız 8787'de, Python'daki gibi: deneme portunda telefon gerçek Göz'ü bulsun).
pub fn baslat(port: u16, ad: String) {
    dur();
    let (tx, rx) = mpsc::channel();
    let is = std::thread::spawn(move || {
        let ornek = format!("Göz {ad}");
        let host = crate::kumanda_os::pc_adi(); // DNS ana adı (Windows A kaydını yalnız buna yanıtlıyor)
        let (mut kayit, mut onceki) = (None, None);
        loop {
            let ipler = crate::sunucu::yerel_ipler();
            if !ipler.is_empty() && Some(&ipler) != onceki.as_ref() {
                if let Some(k) = kayit.take() {
                    sil(k);
                }
                kayit = secilen(&ipler).and_then(|ip| kaydet("_goz._tcp", &ornek, &host, port, ip));
                crate::kayit(&format!("duyuru: {}{}", ipler.join(", "), if kayit.is_none() { " (kayıt başarısız)" } else { "" }));
                onceki = Some(ipler);
            }
            if !matches!(rx.recv_timeout(Duration::from_secs(10)), Err(mpsc::RecvTimeoutError::Timeout)) {
                break; // dur() ya da gönderen düştü
            }
        }
        if let Some(k) = kayit {
            sil(k);
        }
    });
    *DUR.lock().unwrap() = Some((tx, is));
}

/// Kaydı siler (ağ kapandı / çıkış); silme bitene kadar (en çok ~3 sn) bekler: süreç biterken hayalet duyuru kalmasın.
pub fn dur() {
    let k = DUR.lock().unwrap().take();
    if let Some((tx, is)) = k {
        drop(tx);
        let _ = is.join();
    }
}

#[cfg(test)]
mod dene {
    use super::*;

    /// Ağa gerçekten duyurur (deneme türü `_mltest._tcp`, Göz değil) ve Python zeroconf ile çözer:
    /// `cargo test --release -- --ignored duyuru`
    #[test]
    #[ignore]
    fn duyuru_cozulur() {
        let ad = crate::kumanda_os::pc_adi();
        let ip = secilen(&crate::sunucu::yerel_ipler()).expect("ip");
        let k = kaydet("_mltest._tcp", "Göz deneme", &ad, 8799, ip).expect("kayıt");
        let betik = "import zeroconf
z=zeroconf.Zeroconf()
i=z.get_service_info('_mltest._tcp.local.','Göz deneme._mltest._tcp.local.',5000)
print(i and (i.port, i.server, i.parsed_addresses()))";
        let o = std::process::Command::new("py").args(["-3.13", "-c", betik]).output().expect("py");
        let o = String::from_utf8_lossy(&o.stdout).to_string();
        sil(k);
        assert_eq!(SON_DURUM.load(Ordering::SeqCst), 0);
        assert!(o.contains("8799") && o.to_lowercase().contains(&format!("{}.local.", ad.to_lowercase())) && o.contains("'1"), "{o}");
    }
}
