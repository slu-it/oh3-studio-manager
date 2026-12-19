//! Rebuilds the app when a translation file changes. rust-i18n embeds the workspace's `locales/` at compile time,
//! but its own build script watches only its own crate directory, so without this an edited `app.toml` left stale
//! strings in the binary (measured; ADR 0005). Every crate with `i18n!` at its root has this line (ADR 0022).

fn main() {
    println!("cargo:rerun-if-changed=../../locales");
}
