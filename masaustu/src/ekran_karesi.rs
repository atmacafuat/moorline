//! PC ekran görüntüsü → telefon: GET /kumanda/ekran-karesi[?ekran=N] (imzalı Kumanda isteği, cihaz başına "ekran" izni).
//! GDI BitBlt ile tüm sanal masaüstü ya da N. monitör (1'den), WIC ile JPEG (kalite 0.8, uzun kenar en çok 2560).
//! Her karede PC günlüğüne kayıt + kısa toast; aynı cihazdan saniyede en çok 1 kare.

use serde_json::{Value, json};
use std::{
    collections::HashMap,
    collections::HashSet,
    io::Write,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::{VARIANT, VT_R4};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::PWSTR;

const UZUN_KENAR: u32 = 2560;
static SON: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

pub(crate) fn http(w: &mut impl Write, hedef: &str, c: &Value, iz: &HashSet<String>) {
    if !iz.contains("ekran") {
        return hata(w, 403, "izin");
    }
    let ekran = hedef.split_once('?').and_then(|(_, q)| q.split('&').find_map(|p| p.strip_prefix("ekran="))).map(str::parse::<usize>);
    let alan = match ekran {
        None => Some(sanal()),
        Some(Ok(n)) if n >= 1 => monitorler().get(n - 1).copied(),
        _ => None,
    };
    let Some(alan) = alan else { return hata(w, 400, "ekran") };
    let cid = c["id"].as_str().unwrap_or("").to_string();
    {
        let mut s = SON.lock().unwrap();
        let simdi = Instant::now();
        if s.get(&cid).is_some_and(|t| simdi.duration_since(*t) < Duration::from_secs(1)) {
            return hata(w, 429, "cok");
        }
        s.insert(cid.clone(), simdi);
    }
    let Some((b, gw, gh)) = yakala(alan).and_then(|(g, h, p)| jpeg(g, h, &p)) else {
        return hata(w, 503, "yakalama");
    };
    let ad = c["ad"].as_str().unwrap_or("");
    crate::kayit(&format!("ekran karesi telefona: {ad} ({cid}) {gw}x{gh} {} KB", b.len() / 1024));
    crate::kabuk::windows_bildirim(crate::kabuk::m("Ekran görüntüsü telefona gönderildi", "Screenshot sent to phone"), ad);
    let _ = write!(
        w,
        "HTTP/1.0 200 OK\r\nServer: Moorline\r\nContent-Type: image/jpeg\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n",
        b.len()
    )
    .and_then(|_| w.write_all(&b))
    .and_then(|_| w.flush());
}

fn hata(w: &mut impl Write, k: u16, h: &str) {
    crate::sunucu::yanit(w, k, &json!({"hata": h}))
}

pub(crate) fn sanal() -> RECT {
    unsafe {
        let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        RECT { left: x, top: y, right: x + GetSystemMetrics(SM_CXVIRTUALSCREEN), bottom: y + GetSystemMetrics(SM_CYVIRTUALSCREEN) }
    }
}

/// Monitörler soldan sağa, yukarıdan aşağı (telefondaki "1, 2, ..." sırası kararlı kalsın).
fn monitorler() -> Vec<RECT> {
    unsafe extern "system" fn topla(_: HMONITOR, _: HDC, r: *mut RECT, l: LPARAM) -> windows::core::BOOL {
        unsafe { (*(l.0 as *mut Vec<RECT>)).push(*r) };
        TRUE
    }
    let mut v: Vec<RECT> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(topla), LPARAM(&mut v as *mut _ as isize));
    }
    v.sort_by_key(|r| (r.left, r.top));
    v
}

/// Alanı 32 bpp BGRx (yukarıdan aşağı) olarak yakalar. Kilitli/güvenli masaüstünde None.
pub(crate) fn yakala(r: RECT) -> Option<(u32, u32, Vec<u8>)> {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let ekran = GetDC(None);
        let mdc = CreateCompatibleDC(Some(ekran));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bit = std::ptr::null_mut();
        let mut sonuc = None;
        if let Ok(bmp) = CreateDIBSection(Some(mdc), &bmi, DIB_RGB_COLORS, &mut bit, None, 0) {
            let eski = SelectObject(mdc, bmp.into());
            if BitBlt(mdc, 0, 0, w, h, Some(ekran), r.left, r.top, SRCCOPY | CAPTUREBLT).is_ok() && !bit.is_null() {
                let _ = GdiFlush();
                sonuc = Some((w as u32, h as u32, std::slice::from_raw_parts(bit as *const u8, (w * h * 4) as usize).to_vec()));
            }
            SelectObject(mdc, eski);
            let _ = DeleteObject(bmp.into());
        }
        let _ = DeleteDC(mdc);
        ReleaseDC(None, ekran);
        sonuc
    }
}

/// Uzun kenar en çok UZUN_KENAR, oran korunur.
fn olcek(w: u32, h: u32) -> (u32, u32) {
    let u = w.max(h);
    if u <= UZUN_KENAR {
        return (w, h);
    }
    let k = |x: u32| ((x as u64 * UZUN_KENAR as u64 + u as u64 / 2) / u as u64).max(1) as u32;
    (k(w), k(h))
}

/// 32 bpp BGRx → JPEG (WIC). (bayt, genişlik, yükseklik).
pub(crate) fn jpeg(w: u32, h: u32, px: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    unsafe {
        // her bağlantı ayrı thread: başarılı init dengelenmezse MTA sayacı birikir. Koruyucu COM nesnelerinden önce
        // tanımlanır, böylece en son (onlar bırakıldıktan sonra) düşer.
        struct Com(bool);
        impl Drop for Com {
            fn drop(&mut self) {
                if self.0 {
                    unsafe { CoUninitialize() };
                }
            }
        }
        let _com = Com(CoInitializeEx(None, COINIT_MULTITHREADED).is_ok());
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let bmp = f.CreateBitmapFromMemory(w, h, &GUID_WICPixelFormat32bppBGR, w * 4, px).ok()?;
        let (gw, gh) = olcek(w, h);
        let kaynak: IWICBitmapSource = if (gw, gh) == (w, h) {
            bmp.into()
        } else {
            let s = f.CreateBitmapScaler().ok()?;
            s.Initialize(&bmp, gw, gh, WICBitmapInterpolationModeFant).ok()?;
            s.into()
        };
        let cv = f.CreateFormatConverter().ok()?;
        cv.Initialize(&kaynak, &GUID_WICPixelFormat24bppBGR, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let akis = CreateStreamOnHGlobal(HGLOBAL::default(), true).ok()?;
        let enc = f.CreateEncoder(&GUID_ContainerFormatJpeg, std::ptr::null()).ok()?;
        enc.Initialize(&akis, WICBitmapEncoderNoCache).ok()?;
        let (mut kare, mut torba) = (None, None);
        enc.CreateNewFrame(&mut kare, &mut torba).ok()?;
        let (kare, torba) = (kare?, torba?);
        let mut ad: Vec<u16> = "ImageQuality".encode_utf16().chain(Some(0)).collect();
        let p = PROPBAG2 { pstrName: PWSTR(ad.as_mut_ptr()), ..Default::default() };
        let mut v = VARIANT::default();
        (*v.Anonymous.Anonymous).vt = VT_R4;
        (*v.Anonymous.Anonymous).Anonymous.fltVal = 0.8;
        torba.Write(1, &p, &v).ok()?;
        kare.Initialize(&torba).ok()?;
        kare.SetSize(gw, gh).ok()?;
        let mut bicim = GUID_WICPixelFormat24bppBGR;
        kare.SetPixelFormat(&mut bicim).ok()?;
        kare.WriteSource(&cv, std::ptr::null()).ok()?;
        kare.Commit().ok()?;
        enc.Commit().ok()?;
        let mut uzun = 0u64;
        akis.Seek(0, STREAM_SEEK_END, Some(&mut uzun)).ok()?;
        akis.Seek(0, STREAM_SEEK_SET, None).ok()?;
        let mut b = vec![0u8; uzun as usize];
        let mut okunan = 0u32;
        akis.Read(b.as_mut_ptr().cast(), uzun as u32, Some(&mut okunan)).ok().ok()?;
        b.truncate(okunan as usize);
        Some((b, gw, gh))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn olcek_uzun_kenar() {
        assert_eq!(olcek(1920, 1080), (1920, 1080));
        assert_eq!(olcek(5120, 1440), (2560, 720));
        assert_eq!(olcek(1440, 5120), (720, 2560));
        assert_eq!(olcek(7680, 1), (2560, 1));
    }

    #[test]
    fn jpeg_soi_eoi() {
        let (w, h) = (3000u32, 40u32);
        let px: Vec<u8> = (0..w * h * 4).map(|i| (i % 251) as u8).collect();
        let (b, gw, gh) = jpeg(w, h, &px).expect("jpeg");
        assert_eq!((gw, gh), (2560, 34));
        assert_eq!(&b[..2], &[0xFF, 0xD8]);
        assert_eq!(&b[b.len() - 2..], &[0xFF, 0xD9]);
    }
}
