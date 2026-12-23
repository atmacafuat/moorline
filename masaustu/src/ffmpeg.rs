//! ffmpeg/ffprobe kurulum paketinde yok: LGPL paketi ~66 MB, kurulum 7.5 MB kalsın (her güncelleme de tam paket).
//! İlk kullanımda moorline-surumler'deki sabit paketten indirilir, SHA-256 doğrulanır, <kök>/ffmpeg'e açılır.
//! Paket: BtbN/FFmpeg-Builds autobuild-2026-11-24-12-41, n9.0 win64 lgpl-shared (yalnız ffmpeg, ffprobe + DLL'leri).
//! yt-dlp (Göz linkleri) aynı yolla resmi sürümünden <kök>/yt-dlp'ye iner; ffmpeg klasörü kurulurken silindiği için ayrı.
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

// Sürüm yükseltme: üç sabit birlikte değişir (SHA-256, sürümün SHA2-256SUMS dosyasındaki yt-dlp.exe satırı).
const YTDLP_SURUM: &str = "2026.12.12";
const YTDLP_SHA256: &str = "4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6";
const YTDLP_BOY: u64 = 23_676_803;

static KILIT: Mutex<()> = Mutex::new(());
static YTDLP_KILIT: Mutex<()> = Mutex::new(());
static INDIRIYOR: AtomicBool = AtomicBool::new(false);

fn klasor() -> Option<PathBuf> {
    crate::sayfalar::kok().map(|k| k.join("ffmpeg"))
}
/// Sıra: <kök>/ffmpeg (indirilen) → winget Gyan (geliştirme) → PATH (yalnız mutlak dizinler, en son).
pub fn yol(ad: &str) -> Option<PathBuf> {
    let exe = format!("{ad}.exe");
    let winget = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join(WINGET));
    klasor()
        .into_iter()
        .chain(winget)
        .map(|d| d.join(&exe))
        .find(|p| p.is_file())
        .or_else(|| path_ara(&exe))
}
fn path_ara(exe: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path)
        .filter(|d| d.is_absolute())
        .map(|d| d.join(exe))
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
/// Sıra: <kök>/yt-dlp (indirilen, sürüm dosya adında: sabit yükselince yenisi iner) → PATH.
pub fn ytdlp_yol() -> Option<PathBuf> {
    ytdlp_klasor().map(|k| k.join(ytdlp_ad())).filter(|p| p.is_file()).or_else(|| path_ara("yt-dlp.exe"))
}
fn ytdlp_klasor() -> Option<PathBuf> {
    crate::sayfalar::kok().map(|k| k.join("yt-dlp"))
}
fn ytdlp_ad() -> String {
    format!("yt-dlp-{YTDLP_SURUM}.exe")
}
/// Varsa yolu, yoksa indirip kurar.
pub fn ytdlp_hazir() -> Result<PathBuf, String> {
    let _k = YTDLP_KILIT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = ytdlp_yol() {
        return Ok(p);
    }
    let k = ytdlp_klasor().ok_or(crate::kabuk::m("yt-dlp yok: Moorline klasörü bulunamadı", "yt-dlp missing: Moorline folder not found"))?;
    ytdlp_kur(&k).map_err(|e| if crate::kabuk::dil() == "en" { format!("Couldn't download yt-dlp ({e})") } else { format!("yt-dlp indirilemedi ({e})") })
}
fn ytdlp_kur(k: &Path) -> Result<PathBuf, String> {
    let b = indir(&format!("https://github.com/yt-dlp/yt-dlp/releases/download/{YTDLP_SURUM}/yt-dlp.exe"), YTDLP_BOY, YTDLP_SHA256)?;
    let _ = fs::remove_dir_all(k); // eski sürüm
    fs::create_dir_all(k).map_err(|e| e.to_string())?;
    let (yarim, son) = (k.join("yarim"), k.join(ytdlp_ad()));
    fs::write(&yarim, b).and_then(|_| fs::rename(&yarim, &son)).map_err(|e| e.to_string())?;
    Ok(son)
}
/// Sabit boy ve SHA-256 ile indirir; doğrulanmayan bayt diske yazılmaz.
fn indir(url: &str, boy: u64, ozet: &str) -> Result<Vec<u8>, String> {
    let mut b = Vec::with_capacity(boy as usize);
    crate::ai::istemci(900)?
        .get(url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .take(boy + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    dogrula(&b, ozet)?;
    Ok(b)
}
fn kur(k: &Path) -> Result<(), String> {
    let b = indir(URL, BOY, SHA256)?;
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
fn dogrula(b: &[u8], ozet: &str) -> Result<(), String> {
    if sha(b) == ozet { Ok(()) } else { Err(crate::kabuk::m("SHA-256 uyuşmuyor", "SHA-256 mismatch").into()) }
}

#[cfg(test)]
mod dene {
    #[test]
    fn sha_reddi() {
        assert!(super::dogrula(b"sahte", super::SHA256).is_err());
        assert!(super::dogrula(b"sahte", super::YTDLP_SHA256).is_err());
        // "abc" SHA-256 bilinen değeri: hex biçimi doğru üretiliyor mu
        assert_eq!(super::sha(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
    /// cargo test ytdlp_iner -- --ignored  (dosya çalıştırılmaz)
    #[test]
    #[ignore = "ağ: 24 MB indirir"]
    fn ytdlp_iner() {
        let k = std::env::temp_dir().join(format!("moorline-ytdlp-{}", crate::sunucu::yeni_id()));
        std::fs::create_dir_all(&k).unwrap();
        std::fs::write(k.join("yt-dlp-eski.exe"), b"x").unwrap();
        let p = super::ytdlp_kur(&k).unwrap();
        assert_eq!(p.metadata().unwrap().len(), super::YTDLP_BOY);
        assert_eq!(std::fs::read_dir(&k).unwrap().count(), 1);
        std::fs::remove_dir_all(k).unwrap();
    }
}
