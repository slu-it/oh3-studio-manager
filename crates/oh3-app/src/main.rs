//! OH3 Studio Manager: entry point.

mod app;
mod app_icon;
#[cfg(test)]
mod calendar_tests;
mod pages;
mod pickers;
mod reveal;
mod sidebar;
mod startup;
mod style;
#[cfg(test)]
mod test_support;
mod todo_panel;

use rust_i18n::t;

rust_i18n::i18n!("../../locales", fallback = "de");

/// The main window: title, app id, sizes and the app's own icon (without it eframe sets its "e", ADR 0020).
fn viewport() -> egui::ViewportBuilder {
    egui::ViewportBuilder::default()
        .with_title(t!("window.title"))
        .with_app_id(startup::APP_ID)
        .with_icon(app_icon::app_icon())
        .with_inner_size([1200.0, 800.0])
        .with_min_inner_size([800.0, 500.0])
}

fn main() -> eframe::Result {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();

    let os_language = oh3_core::Language::from_locale(sys_locale::get_locale().as_deref());
    rust_i18n::set_locale(os_language.code());
    tracing::info!(?os_language, "starting");

    let env_theme = oh3_ui::theme::from_env(std::env::var("OH3_THEME").ok().as_deref());

    let options = eframe::NativeOptions {
        viewport: viewport(),
        // The settings and the window geometry live in the data folder (ADR 0010); `None` is eframe's default place.
        persistence_path: oh3_storage::default_data_dir()
            .ok()
            .map(|dir| dir.join(oh3_ui::settings::FILE_NAME)),
        ..Default::default()
    };
    eframe::run_native(
        startup::APP_ID,
        options,
        Box::new(move |cc| {
            let settings = oh3_ui::settings::Settings::load(cc.storage);
            let backup_settings = oh3_ui::settings::BackupSettings::load(cc.storage);
            // Opened here, not before the window: the backup folder is in the settings, which only the creator can read.
            let data_dir = oh3_storage::default_data_dir();
            let startup = startup::open_database(data_dir, &backup_settings, &oh3_ui::backup::berlin_now());
            oh3_ui::settings::apply_startup(&cc.egui_ctx, settings, os_language, env_theme);
            oh3_ui::style::apply(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            Ok(Box::new(app::OH3App::new(
                startup,
                settings,
                backup_settings,
                cc.storage,
                os_language,
                move || ctx.request_repaint(),
            )))
        }),
    )
}

#[cfg(test)]
mod viewport_tests {
    #[test]
    fn main_window_has_the_app_icon() {
        assert_eq!(super::viewport().icon.as_deref(), Some(&crate::app_icon::app_icon()));
    }
}

#[cfg(test)]
mod locale_file_tests {
    /// Languages every key must have.
    const LANGUAGES: [&str; 2] = ["de", "en"];

    /// Collects `key: missing languages` for every leaf table (a table whose values are strings).
    fn missing(prefix: &str, table: &toml::Table, out: &mut Vec<String>) {
        let is_leaf = table.values().all(toml::Value::is_str);
        if is_leaf {
            let mut gaps: Vec<&str> = LANGUAGES.iter().copied().filter(|l| !table.contains_key(*l)).collect();
            gaps.extend(table.keys().map(String::as_str).filter(|k| !LANGUAGES.contains(k)));
            if !gaps.is_empty() {
                out.push(format!("{prefix}: {gaps:?}"));
            }
            return;
        }
        for (key, value) in table {
            match value {
                toml::Value::Table(sub) => missing(format!("{prefix}.{key}").trim_start_matches('.'), sub, out),
                _ if prefix.is_empty() && key == "_version" => {}
                other => out.push(format!("{prefix}.{key}: not a table of translations ({other})")),
            }
        }
    }

    fn check(source: &str) -> Vec<String> {
        let table: toml::Table = toml::from_str(source).expect("locale file is valid TOML");
        let mut out = Vec::new();
        missing("", &table, &mut out);
        out
    }

    #[test]
    fn every_key_has_german_and_english() {
        assert_eq!(check(include_str!("../../../locales/app.toml")), Vec::<String>::new());
    }

    #[test]
    fn check_reports_a_missing_language_and_an_unknown_one() {
        let source = "_version = 2\n[a]\nb = { de = \"x\" }\nc = { de = \"x\", en = \"y\", fr = \"z\" }\n";
        assert_eq!(
            check(source),
            vec!["a.b: [\"en\"]".to_string(), "a.c: [\"fr\"]".to_string()]
        );
    }
}

#[cfg(test)]
mod locale_rebuild_tests {
    use std::path::Path;

    /// The line a crate's `build.rs` prints so that cargo rebuilds the crate when `locales/` changes (ADR 0005).
    const RERUN: &str = r#"println!("cargo:rerun-if-changed=../../locales");"#;

    /// Whether `source` calls `i18n!` on a line of its own.
    fn calls_i18n(source: &str) -> bool {
        source
            .lines()
            .map(str::trim_start)
            .any(|line| line.starts_with("rust_i18n::i18n!(") || line.starts_with("i18n!("))
    }

    /// The crates under `<workspace>/crates` whose root (`src/lib.rs` or `src/main.rs`) calls `i18n!` while their
    /// `build.rs` lacks [`RERUN`], by directory name, sorted. An `i18n!` in another file does not count: `t!` finds the
    /// strings only through the one at the crate root (ADR 0022).
    fn without_rerun(workspace: &Path) -> Vec<String> {
        let read = |path: &Path| std::fs::read_to_string(path).unwrap_or_default();
        let mut out: Vec<String> = std::fs::read_dir(workspace.join("crates"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|dir| {
                ["src/lib.rs", "src/main.rs"]
                    .iter()
                    .any(|root| calls_i18n(&read(&dir.join(root))))
            })
            .filter(|dir| !read(&dir.join("build.rs")).lines().any(|line| line.trim() == RERUN))
            .map(|dir| dir.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        out.sort();
        out
    }

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn every_crate_with_i18n_at_its_root_has_a_build_rs_watching_the_locales() {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        assert_eq!(without_rerun(&workspace), Vec::<String>::new());

        let fixture = tempfile::tempdir().unwrap();
        let i18n = "rust_i18n::i18n!(\"../../locales\", fallback = \"de\");\n";
        let watching = format!("fn main() {{\n    {RERUN}\n}}\n");
        write(fixture.path(), "crates/unwatched/src/lib.rs", i18n);
        write(fixture.path(), "crates/unwatched/build.rs", "fn main() {}\n");
        write(fixture.path(), "crates/watched/src/main.rs", i18n);
        write(fixture.path(), "crates/watched/build.rs", &watching);
        write(fixture.path(), "crates/nested/src/lib.rs", "mod strings;\n");
        write(fixture.path(), "crates/nested/src/strings.rs", i18n);
        write(fixture.path(), "crates/none/src/lib.rs", "//! No strings.\n");
        assert_eq!(without_rerun(fixture.path()), vec!["unwatched".to_string()]);
    }
}
