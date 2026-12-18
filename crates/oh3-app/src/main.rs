//! OH3 Studio Manager: entry point.

mod app;
mod app_icon;
mod booking_status;
mod booking_text;
mod calendar;
mod contact;
mod customer_rows;
mod dialogs;
mod names;
mod pages;
mod settings;
mod sidebar;
mod staffing_colors;
mod startup;
mod store;
mod studio_colors;
mod style;
#[cfg(test)]
mod test_support;
mod theme;
mod type_patterns;
mod unpaid_panel;
mod widgets;

use rust_i18n::t;

rust_i18n::i18n!("locales", fallback = "de");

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

    let startup = startup::open_database();
    let env_theme = theme::from_env(std::env::var("OH3_THEME").ok().as_deref());

    let options = eframe::NativeOptions {
        viewport: viewport(),
        // The settings and the window geometry live in the data folder (ADR 0010); `None` is eframe's default place.
        persistence_path: oh3_storage::default_data_dir()
            .ok()
            .map(|dir| dir.join(settings::FILE_NAME)),
        ..Default::default()
    };
    eframe::run_native(
        startup::APP_ID,
        options,
        Box::new(move |cc| {
            let settings = settings::Settings::load(cc.storage);
            settings::apply_startup(&cc.egui_ctx, settings, os_language, env_theme);
            style::apply(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
            Ok(Box::new(app::OH3App::new(startup, settings, os_language, move || {
                ctx.request_repaint();
            })))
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
        assert_eq!(check(include_str!("../locales/app.toml")), Vec::<String>::new());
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
