// Arayüz tek kaynaktan (pc/arayuz.html, pc/helm/*.html|js|css, pc/fontlar/*) exe'ye gömülür: kopya yok,
// OUT_DIR/varlik.rs yalnız include_bytes! listesi. moorline:// protokolü bunları sunar (src/main.rs sun()).
use std::{env, fmt::Write, fs, path::Path};

fn main() {
    let pc = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("..").join("pc");
    let mut s = String::from("static VARLIK: &[(&str, &[u8])] = &[\n");
    let mut ekle = |rel: &str| {
        let p = pc.join(rel);
        println!("cargo:rerun-if-changed={}", p.display());
        writeln!(s, "({rel:?}, include_bytes!({:?})),", p.display().to_string()).unwrap();
    };
    ekle("arayuz.html");
    for (klasor, uzantilar) in [("helm", &["html", "js", "css"][..]), ("fontlar", &["ttf", "otf", "woff", "woff2"][..])] {
        println!("cargo:rerun-if-changed={}", pc.join(klasor).display()); // yeni dosya eklenince de
        let mut adlar: Vec<_> = fs::read_dir(pc.join(klasor)).unwrap().flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|a| uzantilar.iter().any(|u| a.ends_with(&format!(".{u}"))))
            .collect();
        adlar.sort();
        for a in adlar {
            ekle(&format!("{klasor}/{a}"));
        }
    }
    s.push_str("];\n");
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("varlik.rs"), s).unwrap();
    tauri_build::build();
}
