//! Makes Cargo rebuild when the translations in `locales/` change (rust-i18n embeds them at compile time).

fn main() {
    let manifest_dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo:rerun-if-changed={}", manifest_dir.join("locales").display());
}
