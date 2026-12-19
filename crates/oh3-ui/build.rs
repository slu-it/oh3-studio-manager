//! Rebuilds the crate when a translation file changes: rust-i18n embeds the workspace's `locales/` at compile time but
//! watches only its own crate directory (ADR 0005, ADR 0022).

fn main() {
    println!("cargo:rerun-if-changed=../../locales");
}
