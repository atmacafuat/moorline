// Ayar penceresi: ayrı süreç, Direct2D/DirectWrite özel çizim. Çekirdekle yalnız 127.0.0.1 /yerel/* konuşur.
use crate::{cekirdek, os};
use serde_json::Value;
use std::cell::RefCell;
use std::ffi::c_void;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::Vector2;

const SINIF: PCWSTR = w!("KumandaAyar");
const STIL: WINDOW_STYLE = WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);
const GENIS: f32 = 560.0;

const KEMIK: u32 = 0xF6F2EB;
const MUREKKEP: u32 = 0x0E0F12;
const VURGU: u32 = 0xE0452A;
const GRI: u32 = 0x6B7079;
const GRI3: u32 = 0x9AA0A8;
const CIZGI: u32 = 0xDCD3C5;
const BEYAZ: u32 = 0xFFFFFF;
const DLG: u32 = 0xFBF8F3;
const ZEMIN2: u32 = 0xF4EFE7;
const KIRMIZI2: u32 = 0xFBE3DD;

const SANS: &str = "Geist";
const MONO: &str = "Geist Mono";
const SERIF: &str = "Instrument Serif";

static FONTLAR: [&[u8]; 6] = [
    include_bytes!("../fontlar/Geist-Regular.ttf"),
    include_bytes!("../fontlar/Geist-Medium.ttf"),
    include_bytes!("../fontlar/Geist-SemiBold.ttf"),
    include_bytes!("../fontlar/GeistMono-Regular.ttf"),
    include_bytes!("../fontlar/GeistMono-Medium.ttf"),
    include_bytes!("../fontlar/InstrumentSerif-Regular.ttf"),
];

// tasarim/pc-sekmesi.html'deki simgeler (24x24 SVG yolları)
const I_PC: &str = "M5 4h14a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM8 20h8M12 16v4";
const I_TEL: &str = "M9.5 3h5A2.5 2.5 0 0 1 17 5.5v13a2.5 2.5 0 0 1-2.5 2.5h-5A2.5 2.5 0 0 1 7 18.5v-13A2.5 2.5 0 0 1 9.5 3zM11 18h2";
const I_GIZLE: &str = "M3 12s3.5-6 9-6c1.6 0 3 .5 4.2 1.2M21 12s-3.5 6-9 6c-1.6 0-3-.5-4.2-1.2M4 20 20 4";
const I_ASAGI: &str = "M5 19h14M12 4v11M7.5 10.5 12 15l4.5-4.5";
const I_GUC: &str = "M12 3v8M6.3 6.8a8 8 0 1 0 11.4 0";
const I_TIK: &str = "M5 12.5l4.5 4.5L19 7.5";

const SECENEKLER: [(&str, &str, &str, &str); 3] = [
    (I_GIZLE, "Arka planda çalışsın", "Görünmez · tepside yok", "arka"),
    (I_ASAGI, "Tepsiye küçült", "Saatin yanında simge", "tepsi"),
    (I_GUC, "Tamamen kapat", "Telefon bağlanamaz", "kapat"),
];

#[derive(Clone, Copy, PartialEq)]
enum Hedef {
    Yok,
    Kaldir(usize),
    Secenek(usize),
    Kutu,
    Perde,
}

enum Sonra {
    Yok,
    Kapat,
    Boyut,
}

struct Ui {
    d2: ID2D1Factory,
    dw: IDWriteFactory,
    fontlar: IDWriteFontCollection2,
    rt: Option<ID2D1HwndRenderTarget>,
    veri: Option<Value>,
    diyalog: bool,
    secim: usize,
    sorma: bool,
    ustte: Hedef,
    hedefler: Vec<(D2D_RECT_F, Hedef)>,
    uygulanan: f32,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

pub fn ac() {
    unsafe {
        if let Ok(h) = FindWindowW(SINIF, None) {
            os::one_getir(h);
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hi: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(pencere_proc),
            hInstance: hi,
            lpszClassName: SINIF,
            hIcon: os::simge(32),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let Ok(h) = CreateWindowExW(WINDOW_EX_STYLE(0), SINIF, w!("Kumanda"), STIL, CW_USEDEFAULT, CW_USEDEFAULT, 100, 100, None, None, Some(hi), None) else {
            return;
        };
        // Win11 başlık çubuğu: kemik zemin, gri yazı
        let renk = |c: u32| (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16 & 0xFF);
        for (a, c) in [(DWMWA_CAPTION_COLOR, KEMIK), (DWMWA_TEXT_COLOR, GRI), (DWMWA_BORDER_COLOR, CIZGI)] {
            let v = renk(c);
            let _ = DwmSetWindowAttribute(h, a, &v as *const u32 as *const c_void, 4);
        }
        let Ok(mut ui) = Ui::yeni() else { return };
        ui.cek();
        UI.with(|u| *u.borrow_mut() = Some(ui));
        boyutla(h, true);
        let _ = ShowWindow(h, SW_SHOW);
        SetTimer(Some(h), 1, 1000, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
}

fn boyutla(h: HWND, ortala: bool) {
    let Some(yuk) = UI.with(|u| u.borrow_mut().as_mut().map(|u| {
        u.uygulanan = u.yukseklik();
        u.uygulanan
    })) else {
        return;
    };
    unsafe {
        let dpi = GetDpiForWindow(h);
        let s = dpi as f32 / 96.0;
        let mut r = RECT { left: 0, top: 0, right: (GENIS * s).round() as i32, bottom: (yuk * s).round() as i32 };
        let _ = AdjustWindowRectExForDpi(&mut r, STIL, false, WINDOW_EX_STYLE(0), dpi);
        let (w, hh) = (r.right - r.left, r.bottom - r.top);
        if ortala {
            let mut a = RECT::default();
            let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut a as *mut _ as *mut c_void), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
            let _ = SetWindowPos(h, None, a.left + (a.right - a.left - w) / 2, a.top + (a.bottom - a.top - hh) / 2, w, hh, SWP_NOZORDER);
        } else {
            let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE);
        }
    }
}

unsafe extern "system" fn pencere_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_DESTROY => {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let r = &*(l.0 as *const RECT);
            let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            UI.with(|u| {
                if let Some(rt) = u.borrow().as_ref().and_then(|u| u.rt.clone()) {
                    let d = (w.0 & 0xFFFF) as f32;
                    rt.SetDpi(d, d);
                }
            });
            let _ = InvalidateRect(Some(h), None, false);
            return LRESULT(0);
        }
        _ => {}
    }
    let r = UI.with(|u| {
        let Ok(mut g) = u.try_borrow_mut() else { return None };
        g.as_mut().map(|ui| ui.olay(h, m, w, l))
    });
    let Some((sonuc, sonra)) = r else { return DefWindowProcW(h, m, w, l) };
    match sonra {
        Sonra::Kapat => {
            let _ = DestroyWindow(h);
        }
        Sonra::Boyut => boyutla(h, false),
        Sonra::Yok => {}
    }
    sonuc.unwrap_or_else(|| DefWindowProcW(h, m, w, l))
}

fn istek(m: &str, yol: &str, govde: &str) -> Option<Value> {
    let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], cekirdek::PORT).into(), Duration::from_millis(300)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    write!(s, "{m} {yol} HTTP/1.0\r\nHost: 127.0.0.1\r\nX-Yerel: 1\r\nContent-Length: {}\r\n\r\n{govde}", govde.len()).ok()?;
    let mut r = Vec::new();
    s.read_to_end(&mut r).ok()?;
    let r = String::from_utf8_lossy(&r);
    serde_json::from_str(r.split_once("\r\n\r\n")?.1).ok()
}

fn buyuk(s: &str) -> String {
    s.chars().map(|c| match c { 'i' => 'İ', 'ı' => 'I', c => c }).collect::<String>().to_uppercase()
}

fn renk(c: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: (c >> 16 & 255) as f32 / 255.0, g: (c >> 8 & 255) as f32 / 255.0, b: (c & 255) as f32 / 255.0, a }
}

fn dik(x: f32, y: f32, w: f32, h: f32) -> D2D_RECT_F {
    D2D_RECT_F { left: x, top: y, right: x + w, bottom: y + h }
}

fn icinde(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

impl Ui {
    fn yeni() -> Result<Ui> {
        unsafe {
            let d2: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory6 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            // Gömülü TTF'ler: DirectWrite bellek içi yükleyici (AddFontMemResourceEx yalnız GDI'ye görünür).
            let yukleyici = dw.CreateInMemoryFontFileLoader()?;
            dw.RegisterFontFileLoader(&yukleyici)?;
            let kurucu = dw.CreateFontSetBuilder()?;
            for f in FONTLAR {
                let dosya = yukleyici.CreateInMemoryFontFileReference(&dw, f.as_ptr() as *const c_void, f.len() as u32, None)?;
                IDWriteFontSetBuilder1::AddFontFile(&kurucu, &dosya)?;
            }
            let fontlar = dw.CreateFontCollectionFromFontSet(&kurucu.CreateFontSet()?, DWRITE_FONT_FAMILY_MODEL_TYPOGRAPHIC)?;
            let a = cekirdek::ayar_oku();
            let secim = SECENEKLER.iter().position(|s| Some(s.3) == a.get("kapanis").map(String::as_str)).unwrap_or(0);
            Ok(Ui {
                d2,
                dw: dw.cast()?,
                fontlar,
                rt: None,
                veri: None,
                diyalog: false,
                secim,
                sorma: a.get("sorma").map(String::as_str) == Some("1"),
                ustte: Hedef::Yok,
                hedefler: Vec::new(),
                uygulanan: 0.0,
            })
        }
    }

    /// Pencere açıkken eşleşme kodu hep geçerli: çekirdek GET'te kod üretmez, yoksa POST /yerel/kod ister.
    fn cek(&mut self) {
        self.veri = istek("GET", "/yerel/durum", "");
        if self.veri.as_ref().is_some_and(|v| v["kod"] == "") && istek("POST", "/yerel/kod", "").is_some() {
            self.veri = istek("GET", "/yerel/durum", "");
        }
    }

    fn cihaz_sayisi(&self) -> usize {
        self.veri.as_ref().and_then(|v| v["cihazlar"].as_array()).map_or(0, |a| a.len())
    }

    fn yukseklik(&self) -> f32 {
        14.0 + 52.0 + 16.0 + 96.0 + 16.0 + (46.0 + 46.0 * self.cihaz_sayisi() as f32) + 16.0 + 64.0 + 28.0
    }

    fn olay(&mut self, h: HWND, m: u32, w: WPARAM, l: LPARAM) -> (Option<LRESULT>, Sonra) {
        let tamam = Some(LRESULT(0));
        let olcek = unsafe { GetDpiForWindow(h) } as f32 / 96.0;
        let fare = || ((l.0 & 0xFFFF) as i16 as f32 / olcek, (l.0 >> 16 & 0xFFFF) as i16 as f32 / olcek);
        match m {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                unsafe { BeginPaint(h, &mut ps) };
                let _ = self.ciz(h);
                unsafe {
                    let _ = EndPaint(h, &ps);
                }
                (tamam, Sonra::Yok)
            }
            WM_SIZE => {
                if let Some(rt) = &self.rt {
                    let _ = unsafe { rt.Resize(&D2D_SIZE_U { width: (l.0 & 0xFFFF) as u32, height: (l.0 >> 16 & 0xFFFF) as u32 }) };
                }
                (tamam, Sonra::Yok)
            }
            WM_ERASEBKGND => (Some(LRESULT(1)), Sonra::Yok),
            WM_TIMER => {
                self.cek();
                self.yeniden(h);
                (tamam, if self.yukseklik() != self.uygulanan { Sonra::Boyut } else { Sonra::Yok })
            }
            WM_MOUSEMOVE => {
                let (x, y) = fare();
                let u = self.vur(x, y);
                if u != self.ustte {
                    self.ustte = u;
                    self.yeniden(h);
                }
                (tamam, Sonra::Yok)
            }
            WM_SETCURSOR if (l.0 & 0xFFFF) as u32 == HTCLIENT => {
                if matches!(self.ustte, Hedef::Kaldir(_) | Hedef::Secenek(_) | Hedef::Kutu) {
                    unsafe { SetCursor(LoadCursorW(None, IDC_HAND).ok()) };
                    return (Some(LRESULT(1)), Sonra::Yok);
                }
                (None, Sonra::Yok)
            }
            WM_LBUTTONUP => {
                let (x, y) = fare();
                let sonra = match self.vur(x, y) {
                    Hedef::Kaldir(i) => {
                        let id = self.veri.as_ref().map(|v| v["cihazlar"][i]["id"].as_str().unwrap_or("").to_string()).unwrap_or_default();
                        istek("POST", "/yerel/kaldir", &serde_json::json!({ "id": id }).to_string());
                        self.cek();
                        Sonra::Boyut
                    }
                    Hedef::Secenek(i) => {
                        self.secim = i;
                        self.kapanis()
                    }
                    Hedef::Kutu => {
                        self.sorma = !self.sorma;
                        Sonra::Yok
                    }
                    Hedef::Perde => {
                        self.diyalog = false;
                        Sonra::Yok
                    }
                    Hedef::Yok => Sonra::Yok,
                };
                self.yeniden(h);
                (tamam, sonra)
            }
            WM_KEYDOWN if self.diyalog => {
                let sonra = match VIRTUAL_KEY(w.0 as u16) {
                    VK_UP => {
                        self.secim = (self.secim + 2) % 3;
                        Sonra::Yok
                    }
                    VK_DOWN | VK_TAB => {
                        self.secim = (self.secim + 1) % 3;
                        Sonra::Yok
                    }
                    VK_SPACE => {
                        self.sorma = !self.sorma;
                        Sonra::Yok
                    }
                    VK_RETURN => self.kapanis(),
                    VK_ESCAPE => {
                        self.diyalog = false;
                        Sonra::Yok
                    }
                    _ => Sonra::Yok,
                };
                self.yeniden(h);
                (tamam, sonra)
            }
            WM_CLOSE => {
                if self.veri.is_none() {
                    return (tamam, Sonra::Kapat); // çekirdek yok: sorulacak bir şey yok
                }
                if self.sorma {
                    return (tamam, self.kapanis());
                }
                self.diyalog = !self.diyalog;
                self.yeniden(h);
                (tamam, Sonra::Yok)
            }
            _ => (None, Sonra::Yok),
        }
    }

    fn kapanis(&mut self) -> Sonra {
        match self.secim {
            0 => istek("POST", "/yerel/tepsi", r#"{"acik":false}"#),
            1 => istek("POST", "/yerel/tepsi", r#"{"acik":true}"#),
            _ => istek("POST", "/yerel/cik", ""),
        };
        let d = os::veri_dizini();
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(d.join("ayar"), format!("kapanis={}\nsorma={}\n", SECENEKLER[self.secim].3, self.sorma as u8));
        Sonra::Kapat
    }

    fn yeniden(&self, h: HWND) {
        unsafe {
            let _ = InvalidateRect(Some(h), None, false);
        }
    }

    fn vur(&self, x: f32, y: f32) -> Hedef {
        self.hedefler.iter().rev().find(|(r, _)| icinde(r, x, y)).map_or(Hedef::Yok, |(_, h)| *h)
    }

    // ---------- çizim ----------

    fn ciz(&mut self, h: HWND) -> Result<()> {
        unsafe {
            if self.rt.is_none() {
                let mut r = RECT::default();
                GetClientRect(h, &mut r)?;
                let dpi = GetDpiForWindow(h) as f32;
                let p = D2D1_RENDER_TARGET_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: dpi,
                    dpiY: dpi,
                    ..Default::default()
                };
                let hp = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd: h,
                    pixelSize: D2D_SIZE_U { width: r.right as u32, height: r.bottom as u32 },
                    presentOptions: D2D1_PRESENT_OPTIONS_NONE,
                };
                self.rt = Some(self.d2.CreateHwndRenderTarget(&p, &hp)?);
            }
            let rt = self.rt.clone().unwrap();
            rt.BeginDraw();
            rt.Clear(Some(&renk(KEMIK, 1.0)));
            self.hedefler.clear();
            let _ = self.icerik(&rt);
            if self.diyalog {
                let _ = self.diyalog_ciz(&rt);
            }
            if let Err(e) = rt.EndDraw(None, None) {
                if e.code() == D2DERR_RECREATE_TARGET {
                    self.rt = None;
                }
            }
        }
        Ok(())
    }

    fn kutu(&self, rt: &ID2D1HwndRenderTarget, r: D2D_RECT_F, yaricap: f32, c: u32, a: f32) -> Result<()> {
        unsafe {
            let b = rt.CreateSolidColorBrush(&renk(c, a), None)?;
            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: yaricap, radiusY: yaricap }, &b);
        }
        Ok(())
    }

    fn cerceve(&self, rt: &ID2D1HwndRenderTarget, r: D2D_RECT_F, yaricap: f32, c: u32, kalin: f32) -> Result<()> {
        unsafe {
            let b = rt.CreateSolidColorBrush(&renk(c, 1.0), None)?;
            let i = kalin / 2.0;
            let r = D2D_RECT_F { left: r.left + i, top: r.top + i, right: r.right - i, bottom: r.bottom - i };
            rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: r, radiusX: yaricap - i, radiusY: yaricap - i }, &b, kalin, None);
        }
        Ok(())
    }

    /// Metni çizer; (genişlik) döner. `satir` CSS line-height gibi davranır.
    #[allow(clippy::too_many_arguments)]
    fn yazi(&self, rt: &ID2D1HwndRenderTarget, s: &str, aile: &str, boy: f32, kalin: i32, c: u32, x: f32, y: f32, en: f32, satir: f32, aralik: f32, sag: bool) -> Result<f32> {
        unsafe {
            let f = self.dw.CreateTextFormat(&HSTRING::from(aile), &self.fontlar, DWRITE_FONT_WEIGHT(kalin), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, boy, w!("tr-TR"))?;
            f.SetTextAlignment(if sag { DWRITE_TEXT_ALIGNMENT_TRAILING } else { DWRITE_TEXT_ALIGNMENT_LEADING })?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            f.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, satir, satir * 0.5 + boy * 0.36)?;
            let w: Vec<u16> = s.encode_utf16().collect();
            let lay = self.dw.CreateTextLayout(&w, &f, en, satir)?;
            if aralik != 0.0 {
                let l1: IDWriteTextLayout1 = lay.cast()?;
                l1.SetCharacterSpacing(0.0, aralik * boy, 0.0, DWRITE_TEXT_RANGE { startPosition: 0, length: w.len() as u32 })?;
            }
            let b = rt.CreateSolidColorBrush(&renk(c, 1.0), None)?;
            rt.DrawTextLayout(Vector2 { X: x, Y: y }, &lay, &b, D2D1_DRAW_TEXT_OPTIONS_NONE);
            let mut m = DWRITE_TEXT_METRICS::default();
            lay.GetMetrics(&mut m)?;
            Ok(m.widthIncludingTrailingWhitespace)
        }
    }

    fn ikon(&self, rt: &ID2D1HwndRenderTarget, yol: &str, x: f32, y: f32, boy: f32, c: u32) -> Result<()> {
        unsafe {
            let s = boy / 24.0;
            let g = self.d2.CreatePathGeometry()?;
            let k = g.Open()?;
            svg_yol(&k, yol, x, y, s);
            k.Close()?;
            let st = self.d2.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 10.0,
                    dashStyle: D2D1_DASH_STYLE_SOLID,
                    dashOffset: 0.0,
                },
                None,
            )?;
            let b = rt.CreateSolidColorBrush(&renk(c, 1.0), None)?;
            rt.DrawGeometry(&g, &b, 1.8 * s, &st);
        }
        Ok(())
    }

    fn etiket(&self, rt: &ID2D1HwndRenderTarget, x: f32, y: f32, en: f32, sol: &str, sag: &str) -> Result<()> {
        self.yazi(rt, &buyuk(sol), MONO, 11.0, 500, GRI, x, y, en, 14.0, 0.08, false)?;
        self.yazi(rt, sag, MONO, 11.0, 500, GRI, x, y, en, 14.0, 0.08, true)?;
        Ok(())
    }

    fn icerik(&mut self, rt: &ID2D1HwndRenderTarget) -> Result<()> {
        let (x0, en) = (28.0, GENIS - 56.0);
        let mut y = 14.0;
        let v = self.veri.clone();
        let bagli = v.is_some();

        // başlık
        self.kutu(rt, dik(x0, y, 52.0, 52.0), 16.0, MUREKKEP, 1.0)?;
        self.ikon(rt, I_PC, x0 + 12.0, y + 12.0, 28.0, ZEMIN2)?;
        let tx = x0 + 68.0;
        let gy = y - 4.5;
        self.yazi(rt, if bagli { "Dinliyor" } else { "Kapalı" }, SERIF, 44.0, 400, MUREKKEP, tx, gy, 400.0, 44.0, -0.01, false)?;
        unsafe {
            let b = rt.CreateSolidColorBrush(&renk(if bagli { VURGU } else { GRI3 }, 1.0), None)?;
            rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: tx + 3.5, Y: gy + 48.0 + 6.5 }, radiusX: 3.5, radiusY: 3.5 }, &b);
        }
        let alt = if bagli { format!("Yalnız ev ağı · {}", v.as_ref().and_then(|v| v["ip"].as_str()).unwrap_or("—")) } else { "Çekirdek çalışmıyor".into() };
        self.yazi(rt, &buyuk(&alt), MONO, 11.0, 500, GRI, tx + 13.0, gy + 48.0, 400.0, 13.0, 0.08, false)?;
        y += 52.0 + 16.0;

        // eşleşme kodu
        self.kutu(rt, dik(x0, y, en, 96.0), 16.0, BEYAZ, 1.0)?;
        let kalan = v.as_ref().and_then(|v| v["kalan"].as_u64()).unwrap_or(0);
        let sure = if bagli { format!("{}:{:02}", kalan / 60, kalan % 60) } else { String::new() };
        self.etiket(rt, x0 + 18.0, y + 16.0, en - 36.0, "Eşleşme kodu", &sure)?;
        let kod = v.as_ref().and_then(|v| v["kod"].as_str()).unwrap_or("");
        let kod = if kod.len() == 6 { format!("{} · {}", &kod[..3], &kod[3..]) } else { "— · —".into() };
        self.yazi(rt, &kod, MONO, 40.0, 500, MUREKKEP, x0 + 18.0, y + 36.0, en - 36.0, 46.0, 0.18, false)?;
        y += 96.0 + 16.0;

        // cihazlar
        let n = self.cihaz_sayisi();
        self.kutu(rt, dik(x0, y, en, 46.0 + 46.0 * n as f32), 16.0, BEYAZ, 1.0)?;
        self.etiket(rt, x0 + 18.0, y + 16.0, en - 36.0, "Cihazlar", &n.to_string())?;
        for i in 0..n {
            let c = &v.as_ref().unwrap()["cihazlar"][i];
            let ry = y + 42.0 + 46.0 * i as f32;
            self.ikon(rt, I_TEL, x0 + 18.0, ry + 6.0, 22.0, MUREKKEP)?;
            self.yazi(rt, c["cihaz"].as_str().unwrap_or(""), SANS, 14.0, 600, MUREKKEP, x0 + 52.0, ry, 360.0, 18.0, 0.0, false)?;
            self.yazi(rt, &format!("Son: {}", c["son"].as_str().unwrap_or("—")), MONO, 11.0, 400, GRI, x0 + 52.0, ry + 18.0, 360.0, 15.0, 0.0, false)?;
            let sag = x0 + en - 18.0;
            let alti = self.ustte == Hedef::Kaldir(i);
            let tw = self.yazi(rt, "Kaldır", SANS, 12.0, if alti { 600 } else { 500 }, VURGU, sag - 120.0, ry + 9.0, 120.0, 16.0, 0.0, true)?;
            self.hedefler.push((dik(sag - tw - 8.0, ry + 2.0, tw + 16.0, 30.0), Hedef::Kaldir(i)));
        }
        y += 46.0 + 46.0 * n as f32 + 16.0;

        // sayaçlar
        let mw = (en - 20.0) / 3.0;
        let deger = |k: &str| v.as_ref().and_then(|v| v[k].as_f64());
        let olcum = [
            (deger("cpu").map_or("—".into(), |c| format!("{c:.1}%")), "CPU"),
            (deger("ram_mb").map_or("—".into(), |c| format!("{c:.1} MB")), "Bellek"),
            (deger("uyanma_dk").map_or("—".into(), |c| format!("{c:.0}")), "Uyanma / dk"),
        ];
        for (i, (d, ad)) in olcum.iter().enumerate() {
            let mx = x0 + i as f32 * (mw + 10.0);
            self.kutu(rt, dik(mx, y, mw, 64.0), 14.0, BEYAZ, 1.0)?;
            self.yazi(rt, d, MONO, 22.0, 500, MUREKKEP, mx + 14.0, y + 10.0, mw - 28.0, 28.0, 0.0, false)?;
            self.yazi(rt, &buyuk(ad), MONO, 10.0, 500, GRI, mx + 14.0, y + 40.0, mw - 28.0, 13.0, 0.08, false)?;
        }
        Ok(())
    }

    fn diyalog_ciz(&mut self, rt: &ID2D1HwndRenderTarget) -> Result<()> {
        let yuk = self.uygulanan;
        unsafe {
            let b = rt.CreateSolidColorBrush(&renk(MUREKKEP, 0.28), None)?;
            rt.FillRectangle(&dik(0.0, 0.0, GENIS, yuk), &b);
        }
        self.hedefler.clear(); // alttaki düğmeler perdenin arkasında kalır
        self.hedefler.push((dik(0.0, 0.0, GENIS, yuk), Hedef::Perde));
        let (dw_, dh) = (400.0, 324.0);
        let (dx, dy) = ((GENIS - dw_) / 2.0, ((yuk - dh) / 2.0).max(8.0));
        for (k, a) in [(24.0, 0.02), (16.0, 0.03), (10.0, 0.035), (5.0, 0.04), (2.0, 0.05)] {
            self.kutu(rt, dik(dx - k * 0.5, dy + k * 0.6, dw_ + k, dh + k * 0.6), 16.0 + k * 0.5, 0x000000, a)?;
        }
        self.kutu(rt, dik(dx, dy, dw_, dh), 16.0, DLG, 1.0)?;
        self.hedefler.push((dik(dx, dy, dw_, dh), Hedef::Yok));
        self.yazi(rt, "Kapatırken", SERIF, 30.0, 400, MUREKKEP, dx + 22.0, dy + 22.0, 300.0, 30.0, 0.0, false)?;
        let mut oy = dy + 22.0 + 30.0 + 16.0 - 8.0;
        for (i, (ik, bas, alt, _)) in SECENEKLER.iter().enumerate() {
            oy += 8.0;
            let r = dik(dx + 22.0, oy, dw_ - 44.0, 60.0);
            self.kutu(rt, r, 12.0, BEYAZ, 1.0)?;
            if self.secim == i {
                self.cerceve(rt, r, 12.0, MUREKKEP, 1.0)?;
            } else if self.ustte == Hedef::Secenek(i) {
                self.cerceve(rt, r, 12.0, CIZGI, 1.0)?;
            }
            let kirmizi = i == 2;
            self.kutu(rt, dik(r.left + 14.0, oy + 12.0, 36.0, 36.0), 10.0, if kirmizi { KIRMIZI2 } else { ZEMIN2 }, 1.0)?;
            self.ikon(rt, ik, r.left + 21.0, oy + 19.0, 22.0, if kirmizi { VURGU } else { MUREKKEP })?;
            self.yazi(rt, bas, SANS, 14.0, 600, MUREKKEP, r.left + 64.0, oy + 12.0, 280.0, 18.0, 0.0, false)?;
            self.yazi(rt, alt, MONO, 11.0, 400, GRI, r.left + 64.0, oy + 31.0, 280.0, 15.0, 0.0, false)?;
            self.hedefler.push((r, Hedef::Secenek(i)));
            oy += 60.0;
        }
        let cy = oy + 14.0;
        let kr = dik(dx + 22.0, cy, 16.0, 16.0);
        if self.sorma {
            self.kutu(rt, kr, 5.0, MUREKKEP, 1.0)?;
            self.ikon(rt, I_TIK, kr.left + 2.0, cy + 2.0, 12.0, BEYAZ)?;
        } else {
            self.cerceve(rt, kr, 5.0, GRI3, 1.5)?;
        }
        self.yazi(rt, "Bir daha sorma", SANS, 12.0, 400, GRI, dx + 46.0, cy, 200.0, 16.0, 0.0, false)?;
        self.hedefler.push((dik(dx + 18.0, cy - 4.0, 140.0, 24.0), Hedef::Kutu));
        Ok(())
    }
}

/// Küçük SVG yol çözümleyici: M L H V C S A Z (büyük/küçük).
fn svg_yol(k: &ID2D1GeometrySink, d: &str, ox: f32, oy: f32, s: f32) {
    let mut sayilar: Vec<(Option<char>, f32)> = Vec::new();
    let mut tampon = String::new();
    let bosalt = |t: &mut String, v: &mut Vec<(Option<char>, f32)>| {
        if !t.is_empty() {
            v.push((None, t.parse().unwrap_or(0.0)));
            t.clear();
        }
    };
    for c in d.chars() {
        if c.is_ascii_alphabetic() {
            bosalt(&mut tampon, &mut sayilar);
            sayilar.push((Some(c), 0.0));
        } else if c == '-' {
            bosalt(&mut tampon, &mut sayilar);
            tampon.push(c);
        } else if c == '.' && tampon.contains('.') {
            bosalt(&mut tampon, &mut sayilar);
            tampon.push(c);
        } else if c.is_ascii_digit() || c == '.' {
            tampon.push(c);
        } else {
            bosalt(&mut tampon, &mut sayilar);
        }
    }
    bosalt(&mut tampon, &mut sayilar);

    let p = |x: f32, y: f32| Vector2 { X: ox + x * s, Y: oy + y * s };
    let (mut cx, mut cy, mut bx, mut by) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut son_kontrol: Option<(f32, f32)> = None;
    let mut acik = false;
    let mut komut = 'M';
    let mut i = 0;
    unsafe {
        while i < sayilar.len() {
            if let (Some(c), _) = sayilar[i] {
                komut = c;
                i += 1;
                if c == 'z' || c == 'Z' {
                    if acik {
                        k.EndFigure(D2D1_FIGURE_END_CLOSED);
                        acik = false;
                    }
                    (cx, cy) = (bx, by);
                }
                continue;
            }
            let mut n = || {
                let v = sayilar.get(i).map_or(0.0, |t| t.1);
                i += 1;
                v
            };
            let goreli = komut.is_ascii_lowercase();
            let (rx, ry) = if goreli { (cx, cy) } else { (0.0, 0.0) };
            match komut.to_ascii_uppercase() {
                'M' => {
                    let (x, y) = (n() + rx, n() + ry);
                    if acik {
                        k.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    k.BeginFigure(p(x, y), D2D1_FIGURE_BEGIN_HOLLOW);
                    acik = true;
                    (cx, cy, bx, by) = (x, y, x, y);
                    komut = if goreli { 'l' } else { 'L' };
                    son_kontrol = None;
                }
                'L' | 'H' | 'V' => {
                    let (x, y) = match komut.to_ascii_uppercase() {
                        'L' => (n() + rx, n() + ry),
                        'H' => (n() + rx, cy),
                        _ => (cx, n() + ry),
                    };
                    k.AddLine(p(x, y));
                    (cx, cy) = (x, y);
                    son_kontrol = None;
                }
                'C' | 'S' => {
                    let (x1, y1) = if komut.to_ascii_uppercase() == 'C' {
                        (n() + rx, n() + ry)
                    } else {
                        son_kontrol.map_or((cx, cy), |(kx, ky)| (2.0 * cx - kx, 2.0 * cy - ky))
                    };
                    let (x2, y2, x, y) = (n() + rx, n() + ry, n() + rx, n() + ry);
                    k.AddBezier(&D2D1_BEZIER_SEGMENT { point1: p(x1, y1), point2: p(x2, y2), point3: p(x, y) });
                    son_kontrol = Some((x2, y2));
                    (cx, cy) = (x, y);
                }
                'A' => {
                    let (ax, ay, rot, buyuk_yay, yon) = (n(), n(), n(), n(), n());
                    let (x, y) = (n() + rx, n() + ry);
                    k.AddArc(&D2D1_ARC_SEGMENT {
                        point: p(x, y),
                        size: D2D_SIZE_F { width: ax * s, height: ay * s },
                        rotationAngle: rot,
                        sweepDirection: if yon != 0.0 { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                        arcSize: if buyuk_yay != 0.0 { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                    });
                    (cx, cy) = (x, y);
                    son_kontrol = None;
                }
                _ => i += 1,
            }
        }
        if acik {
            k.EndFigure(D2D1_FIGURE_END_OPEN);
        }
    }
}
