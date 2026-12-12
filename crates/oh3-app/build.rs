//! Rebuilds the app when a translation file changes. rust-i18n embeds `locales/` at compile time, but its own build
//! script watches only its own crate directory, so without this an edited `app.toml` left stale strings in the
//! binary (measured; ADR 0005).

fn main() {
    println!("cargo:rerun-if-changed=locales");
}
