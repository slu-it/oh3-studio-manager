//! The app's own window/Dock icon.

/// The icon handed to eframe (`ViewportBuilder::with_icon`): the same art as the bundle icon, 512 px.
///
/// Without it eframe sets its white "e" icon, which on macOS replaces the bundle icon while the app runs
/// (`NSApplication.setApplicationIconImage`) and is the window icon on Linux (ADR 0020).
pub(crate) fn app_icon() -> egui::IconData {
    // The PNG is compiled in and `icon_is_512_square_rgba` decodes it, so this cannot fail at run time.
    #[allow(clippy::expect_used)]
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/app-icon.png"))
        .expect("assets/app-icon.png is a valid PNG")
}

#[cfg(test)]
mod tests {
    use super::app_icon;

    /// The alpha byte at (x, y); `None` when the icon has no such pixel.
    fn alpha(icon: &egui::IconData, x: usize, y: usize) -> Option<u8> {
        icon.rgba.get((y * icon.width as usize + x) * 4 + 3).copied()
    }

    #[test]
    fn icon_is_512_square_rgba() {
        let icon = app_icon();
        assert_eq!((icon.width, icon.height), (512, 512));
        assert_eq!(icon.rgba.len(), 512 * 512 * 4);
    }

    #[test]
    fn corner_is_transparent_margin() {
        assert_eq!(alpha(&app_icon(), 0, 0), Some(0));
    }

    #[test]
    fn centre_is_opaque() {
        assert_eq!(alpha(&app_icon(), 256, 256), Some(255));
    }
}
