//! Zoom by pinch and Ctrl/Cmd+scroll: how a zoom factor turns into the month view's weeks, and where a zoomed day or
//! week view scrolls to so that the hour under the pointer stays there.

use oh3_core::{DEFAULT_TOP_HOUR, MonthWeeks};

use oh3_ui::style::DAY_EDGE;

/// The accumulated factor at which the month view zooms in by a week.
const STEP_IN: f32 = 1.25;
/// The accumulated factor at which it zooms out by a week.
const STEP_OUT: f32 = 0.8;

/// Takes a pinch of `delta` (above 1 zooms in) into the month view's zoom: `accumulated` is the factor not yet used by
/// a step. Returns the new accumulated factor and the weeks; each factor of 1.25 steps one week fewer, each of 0.8 one
/// more. A `delta` that is NaN, infinite, zero or negative changes nothing.
pub(super) fn step_weeks(accumulated: f32, weeks: MonthWeeks, delta: f32) -> (f32, MonthWeeks) {
    let (mut left, mut weeks) = (accumulated * delta, weeks);
    // A NaN, infinite, zero or negative factor (or a product that underflowed to zero, which would never grow back to a
    // step) leaves everything as it was.
    if left <= 0.0 || !left.is_finite() {
        return (accumulated, weeks);
    }
    // Each step uses up its factor, so the loops end after a few rounds even for a huge `delta`.
    while left >= STEP_IN {
        left /= STEP_IN;
        weeks = weeks.zoom_in();
    }
    while left <= STEP_OUT {
        left /= STEP_OUT;
        weeks = weeks.zoom_out();
    }
    (left, weeks)
}

/// The hour at `from_top` points below the body's top when the grid is scrolled to `offset`; the default top hour while
/// no hour height is known yet.
pub(super) fn hour_at(offset: f32, hour_height: f32, from_top: f32) -> f32 {
    if hour_height <= 0.0 {
        return f32::from(DEFAULT_TOP_HOUR);
    }
    (offset + from_top - DAY_EDGE) / hour_height
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::a_pinch_step_in(1.0, 6, 1.25, 5, 1.0)]
    #[case::below_the_step(1.0, 6, 1.1, 6, 1.1)]
    #[case::adds_up(1.1, 6, 1.2, 5, 1.056)]
    #[case::out(1.0, 4, 0.8, 5, 1.0)]
    #[case::two_steps_in(1.0, 6, 1.5625, 4, 1.0)]
    #[case::stops_at_two(1.0, 2, 1.25, 2, 1.0)]
    #[case::stops_at_six(1.0, 6, 0.8, 6, 1.0)]
    #[case::out_then_residue(1.0, 3, 0.7, 4, 0.875)]
    #[case::nothing(1.0, 4, 1.0, 4, 1.0)]
    #[case::nan(1.1, 4, f32::NAN, 4, 1.1)]
    #[case::infinite(1.1, 4, f32::INFINITY, 4, 1.1)]
    #[case::zero(1.1, 4, 0.0, 4, 1.1)]
    #[case::negative(1.1, 4, -2.0, 4, 1.1)]
    fn the_accumulated_factor_steps_the_weeks(
        #[case] accumulated: f32,
        #[case] weeks: u8,
        #[case] delta: f32,
        #[case] expected_weeks: u8,
        #[case] expected_left: f32,
    ) {
        let (left, now) = step_weeks(accumulated, MonthWeeks::from_stored(weeks), delta);

        assert_eq!(now.weeks(), expected_weeks);
        assert!(
            (left - expected_left).abs() < 1e-4,
            "{left} left, expected {expected_left}"
        );
    }

    #[test]
    fn a_product_that_underflows_to_zero_changes_nothing() {
        let (left, weeks) = step_weeks(0.5, MonthWeeks::from_stored(3), f32::from_bits(1));

        // 0.5 * the smallest positive f32 rounds to zero (ties to even); the loop would never end.
        assert_eq!((left, weeks.weeks()), (0.5, 3));
    }

    #[rstest]
    #[case::at_the_top(DAY_EDGE, 50.0, 0.0, 0.0)]
    #[case::below_the_top(450.0 + DAY_EDGE, 50.0, 100.0, 11.0)]
    #[case::no_height_yet(450.0, 0.0, 100.0, 9.0)]
    fn the_hour_under_a_point_of_the_body(
        #[case] offset: f32,
        #[case] hour_height: f32,
        #[case] from_top: f32,
        #[case] expected: f32,
    ) {
        assert_eq!(hour_at(offset, hour_height, from_top), expected);
    }
}
