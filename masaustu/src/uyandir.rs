//! Wake-on-LAN için PC'nin ağ bilgisi: ana arayüzün MAC adresi ve yayın (broadcast) adresi.
//! Telefon bunu eşleşmede (POST /eslestir) ve GET /kumanda/ag ile alır, saklar; PC kapalıyken UDP 9'a sihirli paket yollar.
//! Paket biçimi telefon tarafında (ios/Goz/Uyandir.swift) aynıdır; `sihirli_paket` o sözleşmenin testidir.
use serde_json::{Value, json};
use std::net::{Ipv4Addr, UdpSocket};
use windows::Win32::NetworkManagement::IpHelper::{GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses, IP_ADAPTER_ADDRESSES_LH};
use windows::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};

/// 6 bayt 0xFF + MAC'in 16 kez tekrarı = 102 bayt.
#[allow(dead_code)] // gönderici telefonda; burada biçim sözleşmesi test edilir
pub fn sihirli_paket(mac: [u8; 6]) -> [u8; 102] {
    let mut p = [0xFFu8; 102];
    for k in 0..16 {
        p[6 + k * 6..12 + k * 6].copy_from_slice(&mac);
    }
    p
}

/// IP + önek uzunluğu -> yayın adresi (host bitleri 1). Önek >32 ise None.
pub fn yayin(ip: Ipv4Addr, onek: u8) -> Option<Ipv4Addr> {
    (onek <= 32).then(|| {
        let maske = u32::MAX.checked_shl(32 - onek as u32).unwrap_or(0);
        Ipv4Addr::from(u32::from(ip) | !maske)
    })
}

fn mac_hex(m: &[u8]) -> String {
    m.iter().map(|b| format!("{b:02x}")).collect()
}

/// Varsayılan rota arayüzünün yerel IPv4'ü (paket göndermez).
fn ana_ip() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(v) => Some(v),
        _ => None,
    }
}

/// {"mac":"aabbccddeeff","yayin":"192.168.1.255"}; ana arayüz bulunamazsa {}.
pub fn bilgi() -> Value {
    ara().map_or_else(|| json!({}), |(m, y)| json!({"mac": mac_hex(&m), "yayin": y.to_string()}))
}

fn ara() -> Option<([u8; 6], Ipv4Addr)> {
    let ip = ana_ip()?;
    let mut boy = 16384u32;
    // 8 bayt hizalı tampon (IP_ADAPTER_ADDRESSES_LH hizası)
    let mut tampon = vec![0u64; (boy as usize).div_ceil(8)];
    let bayrak = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    // SAFETY: tampon boy kadar; API yalnız onu yazar. Zincir tampon içinde kalır, tampon bu fonksiyonun sonuna dek yaşar.
    unsafe {
        let mut r = GetAdaptersAddresses(AF_INET.0 as u32, bayrak, None, Some(tampon.as_mut_ptr().cast()), &mut boy);
        if r == 111 {
            // ERROR_BUFFER_OVERFLOW: istenen boyutla bir kez daha
            tampon = vec![0u64; (boy as usize).div_ceil(8)];
            r = GetAdaptersAddresses(AF_INET.0 as u32, bayrak, None, Some(tampon.as_mut_ptr().cast()), &mut boy);
        }
        if r != 0 {
            return None;
        }
        let mut a = tampon.as_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        while !a.is_null() {
            let ad = &*a;
            let mut u = ad.FirstUnicastAddress;
            while !u.is_null() {
                let ua = &*u;
                let sa = ua.Address.lpSockaddr;
                if !sa.is_null() && ad.PhysicalAddressLength == 6 && ua.Address.iSockaddrLength as usize >= std::mem::size_of::<SOCKADDR_IN>() {
                    let v4 = &*(sa as *const SOCKADDR_IN);
                    if Ipv4Addr::from(u32::from_be(v4.sin_addr.S_un.S_addr)) == ip {
                        let mut m = [0u8; 6];
                        m.copy_from_slice(&ad.PhysicalAddress[..6]);
                        return yayin(ip, ua.OnLinkPrefixLength).map(|y| (m, y));
                    }
                }
                u = ua.Next;
            }
            a = ad.Next;
        }
    }
    None
}

#[cfg(test)]
mod dene {
    use super::*;

    #[test]
    fn paket_bicimi() {
        let mac = [0x00, 0x1A, 0x2B, 0x3C, 0x4D, 0x5E];
        let p = sihirli_paket(mac);
        assert_eq!(p.len(), 102);
        assert!(p[..6].iter().all(|&b| b == 0xFF));
        assert_eq!(p.chunks(6).skip(1).count(), 16);
        assert!(p[6..].chunks(6).all(|c| c == mac));
    }

    #[test]
    fn yayin_adresi() {
        let ip = Ipv4Addr::new(192, 168, 1, 23);
        assert_eq!(yayin(ip, 24), Some(Ipv4Addr::new(192, 168, 1, 255)));
        assert_eq!(yayin(ip, 16), Some(Ipv4Addr::new(192, 168, 255, 255)));
        assert_eq!(yayin(ip, 32), Some(ip));
        assert_eq!(yayin(ip, 0), Some(Ipv4Addr::BROADCAST));
        assert_eq!(yayin(ip, 33), None);
    }

    #[test]
    fn mac_metni() {
        assert_eq!(mac_hex(&[0, 0x1a, 0xff, 1, 2, 3]), "001aff010203");
    }
}
