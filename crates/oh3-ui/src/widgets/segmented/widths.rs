//! How wide the segments of a segmented control are.

use egui::{TextStyle, TextWrapMode, Ui, WidgetText};

use super::{TEXT_PADDING, as_f32, control_width};

/// How wide the segments are and how much room each keeps free left and right of its label.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Widths {
    pub(super) segments: Vec<f32>,
    pub(super) padding: f32,
}

/// What a label may be short of its room by: float rounding must not cut a label that fits exactly.
const SLACK: f32 = 0.01;

/// The widths of the segments of a control with labels `labels` wide in `available` room, in four bands:
/// 1. equal segments, when each fits its widest label with [`TEXT_PADDING`];
/// 2. else each as wide as its own label with the full padding;
/// 3. else each label with less padding, the same for all (down to none);
/// 4. only when the bare labels together exceed the room, the labels scaled down to it (they are cut).
///
/// Never wider than `available`.
pub(super) fn segment_widths(available: f32, labels: &[f32]) -> Widths {
    let count = as_f32(labels.len().max(1));
    let widest = labels.iter().copied().fold(0.0, f32::max);
    if widest + 2.0 * TEXT_PADDING <= available / count {
        let width = control_width(available, count, widest) / count;
        return Widths {
            segments: vec![width; labels.len()],
            padding: TEXT_PADDING,
        };
    }
    let bare: f32 = labels.iter().sum();
    let padding = if bare + 2.0 * TEXT_PADDING * count <= available {
        TEXT_PADDING
    } else {
        ((available - bare) / (2.0 * count) - SLACK).max(0.0)
    };
    // Only the bare labels can be too wide for the room, and then there is no padding left to keep.
    let scale = (available / bare).min(1.0);
    Widths {
        segments: labels.iter().map(|label| (label + 2.0 * padding) * scale).collect(),
        padding,
    }
}

pub(super) fn label_widths<T>(ui: &Ui, options: &[(T, String)]) -> Vec<f32> {
    options
        .iter()
        .map(|(_, label)| {
            WidgetText::from(label.as_str())
                .into_galley(ui, Some(TextWrapMode::Extend), f32::INFINITY, TextStyle::Button)
                .size()
                .x
        })
        .collect()
}

#[cfg(test)]
mod tests;
