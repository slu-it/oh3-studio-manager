//! The colours of the staffing marks on the calendar's blocks (ADR 0018), one light and one dark value each, as the
//! studio colours have (ADR 0012), and the stripe colour that keeps a mark readable on every studio colour.

use egui::Color32;

use crate::studio_colors::contrast_mark;

/// What a staffing mark says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConflictKind {
    /// No 15-minute break between two entries: amber.
    BackToBack,
    /// More entries running than people working: red.
    Overlap,
}

/// The mark's colour in the light (`dark == false`) or the dark theme.
pub(crate) fn fill(kind: ConflictKind, dark: bool) -> Color32 {
    let (light, dark_value) = match kind {
        ConflictKind::BackToBack => ([0xC7, 0x77, 0x00], [0xFF, 0xB0, 0x20]),
        ConflictKind::Overlap => ([0xC6, 0x28, 0x28], [0xFF, 0x5A, 0x52]),
    };
    let [r, g, b] = if dark { dark_value } else { light };
    Color32::from_rgb(r, g, b)
}

/// The stripes of the tape of a mark of `kind`: black or white by APCA contrast with its colour (`contrast_mark`).
pub(crate) fn stripe(kind: ConflictKind, dark: bool) -> Color32 {
    contrast_mark(fill(kind, dark))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio_colors::contrast_ratio;

    const KINDS: [ConflictKind; 2] = [ConflictKind::BackToBack, ConflictKind::Overlap];

    // The values the feature page lists.
    #[rstest::rstest]
    #[case::amber_light(ConflictKind::BackToBack, false, [0xC7, 0x77, 0x00])]
    #[case::amber_dark(ConflictKind::BackToBack, true, [0xFF, 0xB0, 0x20])]
    #[case::red_light(ConflictKind::Overlap, false, [0xC6, 0x28, 0x28])]
    #[case::red_dark(ConflictKind::Overlap, true, [0xFF, 0x5A, 0x52])]
    fn each_mark_has_its_documented_colour(#[case] kind: ConflictKind, #[case] dark: bool, #[case] rgb: [u8; 3]) {
        assert_eq!(fill(kind, dark), Color32::from_rgb(rgb[0], rgb[1], rgb[2]));
    }

    // The stripe colours the feature page lists: black or white, whichever has more APCA contrast (ADR 0021).
    #[rstest::rstest]
    #[case::amber_light(ConflictKind::BackToBack, false, Color32::WHITE)]
    #[case::amber_dark(ConflictKind::BackToBack, true, Color32::BLACK)]
    #[case::red_light(ConflictKind::Overlap, false, Color32::WHITE)]
    #[case::red_dark(ConflictKind::Overlap, true, Color32::WHITE)]
    fn each_mark_has_its_documented_stripe(#[case] kind: ConflictKind, #[case] dark: bool, #[case] expected: Color32) {
        assert_eq!(stripe(kind, dark), expected);
    }

    /// Protects the choice of stripe colour, not the values: the better of black and white reaches 3:1 on any colour (at
    /// worst about 4.6:1), so this passes whatever the fills are. The values are pinned by
    /// `each_mark_has_its_documented_colour`.
    #[test]
    fn every_mark_reaches_three_to_one_against_its_stripes_in_both_themes() {
        for dark in [false, true] {
            for kind in KINDS {
                let ratio = contrast_ratio(fill(kind, dark), stripe(kind, dark));
                assert!(ratio >= 3.0, "{kind:?} dark: {dark}: {ratio}");
            }
        }
    }
}
