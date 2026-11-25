//! ffmpeg/ffprobe kurulum paketinde yok: LGPL paketi ~66 MB, kurulum 7.5 MB kalsın (her güncelleme de tam paket).
//! İlk kullanımda moorline-surumler'deki sabit paketten indirilir, SHA-256 doğrulanır, <kök>/ffmpeg'e açılır.
//! Paket: BtbN/FFmpeg-Builds autobuild-2026-11-24-12-41, n9.0 win64 lgpl-shared (yalnız ffmpeg, ffprobe + DLL'leri).
use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

const URL: &str = "https://github.com/atmacafuat/moorline-surumler/releases/download/ffmpeg-9.0/moorline-ffmpeg-9.0-win64-lgpl.zip";
const SHA256: &str = "c5a141a76e54df7023d31d623428d23bbbdbd614475d105a4ac783f4ba434e22";
const BOY: u64 = 66_305_510;
const WINGET: &str = r"Microsoft\WinGet\Packages\Gyan.FFmpeg_Microsoft.Winget.Source_8wekyb3d8bbwe\ffmpeg-9.0-full_build\bin";

static KILIT: Mutex<()> = Mutex::new(());
static INDIRIYOR: AtomicBool = AtomicBool::new(false);

fn klasor() -> Option<PathBuf> {
    crate::sayfalar::kok().map(|k| k.join("ffmpeg"))
}
/// Sıra: <kök>/ffmpeg (indirilen) → winget Gyan (geliştirme) → PATH (yalnız mutlak dizinler, en son).
pub fn yol(ad: &str) -> Option<PathBuf> {
    let exe = format!("{ad}.exe");
    let winget = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join(WINGET));
    let path = std::env::var_os("PATH").unwrap_or_default();
    klasor()
        .into_iter()
        .chain(winget)
        .chain(std::env::split_paths(&path).filter(|d| d.is_absolute()))
        .map(|d| d.join(&exe))
        .find(|p| p.is_file())
}
pub fn indiriliyor() -> bool {
    INDIRIYOR.load(Ordering::Relaxed)
}
/// Varsa yolu, yoksa indirip kurar. Hata metni arayüzde (Göz uyarı şeridi) olduğu gibi görünür.
pub fn hazir(ad: &str) -> Result<PathBuf, String> {
    if let Some(p) = yol(ad) {
        return Ok(p);
    }
    let _k = KILIT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = yol(ad) {
        return Ok(p);
    }
    let k = klasor().ok_or(crate::kabuk::m("ffmpeg yok: Moorline klasörü bulunamadı", "ffmpeg missing: Moorline folder not found"))?;
    INDIRIYOR.store(true, Ordering::Relaxed);
    let r = kur(&k);
    INDIRIYOR.store(false, Ordering::Relaxed);
    r.map_err(|e| if crate::kabuk::dil() == "en" { format!("Couldn't download ffmpeg ({e}); will retry when online") } else { format!("ffmpeg indirilemedi ({e}); internet bağlantısı gelince yeniden denenir") })?;
    yol(ad).ok_or_else(|| "ffmpeg yok".into())
}
fn kur(k: &Path) -> Result<(), String> {
    let mut b = Vec::with_capacity(BOY as usize);
    crate::ai::istemci(900)?
        .get(URL)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .take(BOY + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    dogrula(&b)?;
    let gecici = k.with_extension("yeni");
    let _ = fs::remove_dir_all(&gecici);
    fs::create_dir_all(&gecici).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(Cursor::new(b)).map_err(|e| e.to_string())?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        // Düz paket: yalnız dosya adı alınır, alt klasör/../ yolu yok sayılır.
        let ad = f
            .enclosed_name()
            .and_then(|p| p.file_name().map(PathBuf::from))
            .ok_or("bozuk paket")?;
        let mut o = fs::File::create(gecici.join(ad)).map_err(|e| e.to_string())?;
        std::io::copy(&mut f, &mut o).map_err(|e| e.to_string())?;
    }
    let _ = fs::remove_dir_all(k);
    fs::rename(&gecici, k).map_err(|e| e.to_string())
}
fn sha(b: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, b).as_ref().iter().map(|x| format!("{x:02x}")).collect()
}
fn dogrula(b: &[u8]) -> Result<(), String> {
    if sha(b) == SHA256 { Ok(()) } else { Err("SHA-256 uyuşmuyor".into()) }
}

#[cfg(test)]
mod dene {
    #[test]
    fn sha_reddi() {
        assert!(super::dogrula(b"sahte").is_err());
        // "abc" SHA-256 bilinen değeri: hex biçimi doğru üretiliyor mu
        assert_eq!(super::sha(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}
