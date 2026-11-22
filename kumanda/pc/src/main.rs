#![windows_subsystem = "windows"]

mod cekirdek;
mod kur;
mod os;
mod ui;

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--ui") => ui::ac(),
        Some("--kur") => kur::kur(),
        Some("--kaldir") => kur::kaldir(),
        // Helm alt süreci: çekirdek zaten varsa sessizce çık (UI açma).
        Some("--hub") => {
            if os::tek_ornek() {
                cekirdek::calis(true)
            }
        }
        _ => {
            // Tek örnek: çekirdek zaten çalışıyorsa bu süreç ayar penceresine dönüşür.
            if os::tek_ornek() {
                cekirdek::calis(false)
            } else {
                ui::ac()
            }
        }
    }
}
