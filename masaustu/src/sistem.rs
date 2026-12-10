//! PC canlı göstergesi (telefon: GET /kumanda/sistem): CPU, RAM, ağ, sistem diski, NVIDIA GPU.
//! Yalnız istek gelince örneklenir; arka plan döngüsü yok. CPU ve ağ farkı için son örnek bellekte tutulur.
use serde_json::{Value, json};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, IF_TYPE_SOFTWARE_LOOPBACK, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::SystemInformation::{GetSystemDirectoryW, GetWindowsDirectoryW, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::core::{PCSTR, PCWSTR};

const MB: f64 = 1048576.0;
const GB: f64 = 1073741824.0;

struct Ornek {
    an: Instant,
    bos: u64,
    toplam: u64,
    ag: HashMap<u64, (u64, u64)>, // arayüz LUID -> (gelen, giden) bayt sayacı
    sonuc: (Option<f64>, Option<f64>, Option<f64>), // bu örnekte hesaplanan (cpu, gelen/sn, giden/sn)
}

static SON: Mutex<Option<Ornek>> = Mutex::new(None);

fn yuvarla(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

/// İki örnek arası CPU yükü %: (toplam farkı - boşta farkı) / toplam farkı. Fark yoksa None.
fn cpu_yuzde(bos0: u64, top0: u64, bos1: u64, top1: u64) -> Option<f64> {
    let t = top1.saturating_sub(top0);
    if t == 0 {
        return None;
    }
    let b = bos1.saturating_sub(bos0).min(t);
    Some(yuvarla((t - b) as f64 * 100.0 / t as f64))
}

/// Sayaç farkı / saniye (bayt/sn); sayaç sıfırlandıysa 0.
fn hiz(a: u64, b: u64, sn: f64) -> Option<f64> {
    (sn > 0.0).then(|| (b.saturating_sub(a) as f64 / sn).round())
}

/// İki örnekte de bulunan arayüzlerin (gelen, giden) farkı toplamı. Yeni açılan/takılan arayüzün
/// açılıştan beri biriken sayacı tek pencereye yazılmasın diye yalnız arayüz başına fark alınır.
fn ag_fark(a: &HashMap<u64, (u64, u64)>, b: &HashMap<u64, (u64, u64)>) -> (u64, u64) {
    b.iter().filter_map(|(k, y)| a.get(k).map(|e| (y.0.saturating_sub(e.0), y.1.saturating_sub(e.1)))).fold((0, 0), |t, d| (t.0 + d.0, t.1 + d.1))
}

fn yuzde(kul: f64, top: f64) -> Option<f64> {
    (top > 0.0).then(|| yuvarla(kul * 100.0 / top))
}

/// Ağ toplamına girecek arayüz: gerçek donanım (bayrak bit 0), süzgeç katmanı değil (bit 1: WFP/QoS/VPN kopyası
/// aynı trafiği ikinci kez sayar), döngü değil, açık.
fn sayilir(tur: u32, bayrak: u8, acik: bool) -> bool {
    tur != IF_TYPE_SOFTWARE_LOOPBACK && bayrak & 1 != 0 && bayrak & 2 == 0 && acik
}

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

fn cpu_zaman() -> Option<(u64, u64)> {
    let (mut i, mut k, mut u) = Default::default();
    unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)) }.ok()?;
    Some((ft(i), ft(k) + ft(u))) // çekirdek süresi boşta süresini de içerir
}

fn ag_sayac() -> Option<HashMap<u64, (u64, u64)>> {
    let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { GetIfTable2(&mut t) }.is_err() || t.is_null() {
        return None;
    }
    unsafe {
        let satir = std::slice::from_raw_parts((*t).Table.as_ptr(), (*t).NumEntries as usize);
        let m = satir
            .iter()
            .filter(|s| sayilir(s.Type, s.InterfaceAndOperStatusFlags._bitfield, s.OperStatus == IfOperStatusUp))
            .map(|s| (s.InterfaceLuid.Value, (s.InOctets, s.OutOctets)))
            .collect();
        FreeMibTable(t as *const c_void);
        Some(m)
    }
}

fn ram() -> Option<(f64, f64)> {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    unsafe { GlobalMemoryStatusEx(&mut m) }.ok()?;
    Some(((m.ullTotalPhys - m.ullAvailPhys) as f64, m.ullTotalPhys as f64))
}

/// Windows'un kurulu olduğu sürücü: (boş, toplam) bayt.
fn disk() -> Option<(f64, f64)> {
    let mut b = [0u16; 260];
    let n = unsafe { GetWindowsDirectoryW(Some(&mut b)) } as usize;
    if n < 3 || n > b.len() {
        return None;
    }
    let kok: Vec<u16> = b[..3].iter().copied().chain([0]).collect(); // "C:\"
    let (mut bos, mut top) = (0u64, 0u64);
    unsafe { GetDiskFreeSpaceExW(PCWSTR(kok.as_ptr()), None, Some(&mut top), Some(&mut bos)) }.ok()?;
    Some((bos as f64, top as f64))
}

// ---------- NVIDIA (nvml.dll çalışma anında; yoksa GPU alanları null) ----------

#[repr(C)]
#[derive(Default)]
struct Kullanim {
    gpu: u32,
    bellek: u32,
}

#[repr(C)]
#[derive(Default)]
struct Bellek {
    toplam: u64,
    bos: u64,
    kullanilan: u64,
}

struct Nvml {
    aygit: usize,
    kullanim: unsafe extern "C" fn(usize, *mut Kullanim) -> i32,
    isi: unsafe extern "C" fn(usize, u32, *mut u32) -> i32,
    bellek: unsafe extern "C" fn(usize, *mut Bellek) -> i32,
}

static NVML: OnceLock<Option<Nvml>> = OnceLock::new();

/// Yalnız mutlak yoldan (System32, sonra NVSMI): uygulama/çalışma klasörüne bırakılmış DLL yüklenmez.
/// Bir kez açılır, kapatılmaz; yoksa sonuç da önbellekte (her istekte yeniden denenmez).
fn nvml() -> Option<&'static Nvml> {
    NVML.get_or_init(|| unsafe {
        let mut b = [0u16; 260];
        let n = GetSystemDirectoryW(Some(&mut b)) as usize;
        let mut yollar = vec![format!("{}\\nvml.dll", String::from_utf16_lossy(&b[..n.min(b.len())]))];
        if let Some(p) = std::env::var_os("ProgramW6432").or_else(|| std::env::var_os("ProgramFiles")) {
            yollar.push(format!("{}\\NVIDIA Corporation\\NVSMI\\nvml.dll", p.to_string_lossy()));
        }
        let m = yollar.iter().filter(|y| y.len() > 9 && std::path::Path::new(y).is_file()).find_map(|y| {
            let w: Vec<u16> = y.encode_utf16().chain([0]).collect();
            LoadLibraryW(PCWSTR(w.as_ptr())).ok()
        })?;
        let f = |ad: &[u8]| GetProcAddress(m, PCSTR(ad.as_ptr()));
        let baslat: unsafe extern "C" fn() -> i32 = std::mem::transmute(f(b"nvmlInit_v2\0")?);
        let tut: unsafe extern "C" fn(u32, *mut usize) -> i32 = std::mem::transmute(f(b"nvmlDeviceGetHandleByIndex_v2\0")?);
        let n = Nvml {
            aygit: 0,
            kullanim: std::mem::transmute(f(b"nvmlDeviceGetUtilizationRates\0")?),
            isi: std::mem::transmute(f(b"nvmlDeviceGetTemperature\0")?),
            bellek: std::mem::transmute(f(b"nvmlDeviceGetMemoryInfo\0")?),
        };
        let mut aygit = 0usize;
        (baslat() == 0 && tut(0, &mut aygit) == 0 && aygit != 0).then_some(Nvml { aygit, ..n })
    })
    .as_ref()
}

/// (yük %, sıcaklık °C, VRAM kullanılan MB, VRAM toplam MB); okunamayan alan None.
fn gpu() -> [Option<f64>; 4] {
    let Some(g) = nvml() else { return [None; 4] };
    let (mut k, mut t, mut b) = (Kullanim::default(), 0u32, Bellek::default());
    unsafe {
        [
            ((g.kullanim)(g.aygit, &mut k) == 0).then_some(k.gpu as f64),
            ((g.isi)(g.aygit, 0, &mut t) == 0).then_some(t as f64), // 0 = NVML_TEMPERATURE_GPU
            ((g.bellek)(g.aygit, &mut b) == 0).then_some((b.kullanilan as f64 / MB).round()),
            (b.toplam > 0).then_some((b.toplam as f64 / MB).round()),
        ]
    }
}

/// Anlık okuma. CPU ve ağ hızı ilk istekte null (karşılaştıracak örnek yok); 0,5 sn'den yakın iki istek
/// (iki telefon) önceki farkı paylaşır, gürültülü kısa pencere hesaplanmaz. Sayaç okunamazsa null döner
/// ve son örnek korunur (sıfır yazılsa sonraki örnek açılıştan beri sayılanı tek pencereye yazardı).
pub fn oku() -> Value {
    let an = Instant::now();
    let sonuc = match (cpu_zaman(), ag_sayac()) {
        (Some((bos, toplam)), Some(ag)) => {
            let mut son = SON.lock().unwrap();
            let yakin = son.as_ref().filter(|o| an.duration_since(o.an) < Duration::from_millis(500)).map(|o| o.sonuc);
            yakin.unwrap_or_else(|| {
                let s = son.as_ref().map_or((None, None, None), |o| {
                    let sn = an.duration_since(o.an).as_secs_f64();
                    let (g, c) = ag_fark(&o.ag, &ag);
                    (cpu_yuzde(o.bos, o.toplam, bos, toplam), hiz(0, g, sn), hiz(0, c, sn))
                });
                *son = Some(Ornek { an, bos, toplam, ag, sonuc: s });
                s
            })
        }
        _ => (None, None, None),
    };
    let r = ram();
    let d = disk();
    let [gy, gi, gk, gt] = gpu();
    json!({
        "cpu_yuzde": sonuc.0,
        "ram_kullanilan_mb": r.map(|r| (r.0 / MB).round()),
        "ram_toplam_mb": r.map(|r| (r.1 / MB).round()),
        "ram_yuzde": r.and_then(|r| yuzde(r.0, r.1)),
        "ag_gelen_bayt_sn": sonuc.1,
        "ag_giden_bayt_sn": sonuc.2,
        "disk_yuzde": d.and_then(|d| yuzde(d.1 - d.0, d.1)),
        "disk_bos_gb": d.map(|d| yuvarla(d.0 / GB)),
        "disk_toplam_gb": d.map(|d| yuvarla(d.1 / GB)),
        "gpu_yuzde": gy,
        "gpu_isi_c": gi,
        "gpu_vram_kullanilan_mb": gk,
        "gpu_vram_toplam_mb": gt,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_hesabi() {
        assert_eq!(cpu_yuzde(100, 1000, 150, 1200), Some(75.0)); // 200 tikin 50'si boşta
        assert_eq!(cpu_yuzde(100, 1000, 300, 1200), Some(0.0));
        assert_eq!(cpu_yuzde(0, 0, 0, 3), Some(100.0));
        assert_eq!(cpu_yuzde(5, 10, 5, 10), None); // fark yok: sıfıra bölme yok
        assert_eq!(cpu_yuzde(5, 10, 0, 4), None); // sayaç geri gitti
        assert_eq!(cpu_yuzde(0, 0, 9, 3), Some(0.0)); // boşta > toplam: kırpılır
    }

    #[test]
    fn hiz_ve_yuzde() {
        assert_eq!(hiz(1000, 3000, 2.0), Some(1000.0));
        assert_eq!(hiz(3000, 1000, 1.0), Some(0.0)); // arayüz sıfırlandı
        assert_eq!(hiz(0, 10, 0.0), None);
        assert_eq!(yuzde(1.0, 3.0), Some(33.3));
        assert_eq!(yuzde(1.0, 0.0), None);
    }

    #[test]
    fn arayuz_basina_fark() {
        let a = HashMap::from([(1, (100, 50)), (2, (10, 10))]);
        // 1 büyüdü, 2 kapandı, 3 yeni açıldı (açılıştan beri 9 GB): 3 sayılmaz.
        let b = HashMap::from([(1, (300, 80)), (3, (9_000_000_000, 9_000_000_000))]);
        assert_eq!(ag_fark(&a, &b), (200, 30));
        let c = HashMap::from([(1, (50, 10))]); // sayaç sıfırlandı
        assert_eq!(ag_fark(&a, &c), (0, 0));
    }

    #[test]
    fn arayuz_suzgeci() {
        let up = true;
        assert!(sayilir(6, 0b0000_0001, up)); // ethernet donanımı
        assert!(!sayilir(6, 0b0000_0011, up)); // süzgeç kopyası
        assert!(!sayilir(6, 0b0000_0000, up)); // sanal (Hyper-V, VPN)
        assert!(!sayilir(IF_TYPE_SOFTWARE_LOOPBACK, 0b0000_0001, up));
        assert!(!sayilir(71, 0b0000_0001, false)); // kapalı Wi-Fi
    }

    #[test]
    fn okuma_bicimi() {
        let a = oku();
        assert!(a["cpu_yuzde"].is_null() || a["cpu_yuzde"].is_number());
        assert!(a["ram_toplam_mb"].as_f64().unwrap() > 0.0);
        assert!(a["disk_toplam_gb"].as_f64().unwrap() > 0.0);
        std::thread::sleep(Duration::from_millis(600));
        let b = oku();
        let c = b["cpu_yuzde"].as_f64().unwrap();
        assert!((0.0..=100.0).contains(&c));
        assert!(b["ag_gelen_bayt_sn"].as_f64().unwrap() >= 0.0);
    }
}
