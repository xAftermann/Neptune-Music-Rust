// Arayüz dosyaları paketlenmeden önce dist/renderer klasöründen .frontend altına
// eşitlenir. Arka plan videoları uygulamaya gömülmez; açılışta ayrıca indirilir.
use std::fs;
use std::path::Path;

fn sync(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("arayüz klasörü oluşturulamadı");
    let mut wanted = std::collections::HashSet::new();
    for entry in fs::read_dir(from).expect("dist/renderer okunamadı") {
        let entry = entry.unwrap();
        let name = entry.file_name();
        let text = name.to_string_lossy().to_string();
        if text.starts_with("background") && text.ends_with(".mp4") {
            continue;
        }
        wanted.insert(name.clone());
        let source = entry.path();
        let target = to.join(&name);
        if source.is_dir() {
            sync(&source, &target);
        } else {
            let same = fs::read(&source).ok() == fs::read(&target).ok();
            if !same {
                fs::copy(&source, &target).expect("arayüz dosyası kopyalanamadı");
            }
        }
    }
    for entry in fs::read_dir(to).unwrap() {
        let entry = entry.unwrap();
        if !wanted.contains(&entry.file_name()) {
            let path = entry.path();
            if path.is_dir() {
                let _ = fs::remove_dir_all(path);
            } else {
                let _ = fs::remove_file(path);
            }
        }
    }
}

fn main() {
    // Yol derlemede gömülmez, her çalıştırmada okunur: aynı hedef klasörü paylaşan başka bir
    // çalışma kopyasında derlenmiş betik silinmiş bir klasörü aramasın.
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR yok");
    let root = Path::new(&manifest_dir);
    let renderer = root.join("..").join("dist").join("renderer");
    println!("cargo:rerun-if-changed={}", renderer.display());
    sync(&renderer, &root.join(".frontend"));
    tauri_build::build();
}
