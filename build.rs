//! Date de compilation, affichée dans le menu principal et le journal : on
//! sait ainsi tout de suite quelle version du jeu tourne.
fn main() {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    println!("cargo:rustc-env=RR_BUILD_TIME={secs}");
    // (nouvelle date dès qu'un fichier du jeu change)
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=Cargo.toml");
}
