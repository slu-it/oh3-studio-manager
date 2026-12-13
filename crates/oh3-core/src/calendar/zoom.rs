//! How far the calendar is zoomed: the hours a day or week view shows at once, the weeks a month view shows.

/// The hours the day and week views show in their height, 3 to 24.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HourSpan(f32);

impl HourSpan {
    /// The fewest hours on screen.
    pub const MIN_SPAN: f32 = 3.0;
    /// The most hours on screen: the whole day.
    pub const MAX_SPAN: f32 = 24.0;

    /// The span from the settings file, clamped to [`HourSpan::MIN_SPAN`] to [`HourSpan::MAX_SPAN`]; NaN is the
    /// default.
    pub fn from_stored(hours: f32) -> HourSpan {
        if hours.is_nan() {
            return HourSpan::default();
        }
        HourSpan(hours.clamp(HourSpan::MIN_SPAN, HourSpan::MAX_SPAN))
    }

    /// The hours on screen.
    pub fn hours(self) -> f32 {
        self.0
    }

    /// Fewer hours: 80 %.
    #[must_use]
    pub fn zoom_in(self) -> HourSpan {
        HourSpan::from_stored(self.0 * 0.8)
    }

    /// More hours: 125 %.
    #[must_use]
    pub fn zoom_out(self) -> HourSpan {
        HourSpan::from_stored(self.0 * 1.25)
    }

    /// The span zoomed by `factor` (a pinch or Ctrl+wheel): above 1 zooms in, below 1 out. A factor that is NaN,
    /// infinite, zero or negative changes nothing.
    #[must_use]
    pub fn scaled(self, factor: f32) -> HourSpan {
        if !factor.is_finite() || factor <= 0.0 {
            return self;
        }
        HourSpan::from_stored(self.0 / factor)
    }

    /// The height of one hour in a viewport `viewport_height` high.
    pub fn hour_height(self, viewport_height: f32) -> f32 {
        viewport_height / self.0
    }
}

/// 14 hours, 09:00 to 23:00 from the default top hour.
impl Default for HourSpan {
    fn default() -> HourSpan {
        HourSpan(14.0)
    }
}

/// The weeks the month view shows in its height, 2 to 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonthWeeks(u8);

impl MonthWeeks {
    /// The fewest weeks on screen.
    pub const MIN_WEEKS: u8 = 2;
    /// The most weeks on screen: the whole grid.
    pub const MAX_WEEKS: u8 = 6;

    /// The weeks from the settings file, clamped to [`MonthWeeks::MIN_WEEKS`] to [`MonthWeeks::MAX_WEEKS`].
    pub fn from_stored(weeks: u8) -> MonthWeeks {
        MonthWeeks(weeks.clamp(MonthWeeks::MIN_WEEKS, MonthWeeks::MAX_WEEKS))
    }

    /// The weeks on screen.
    pub fn weeks(self) -> u8 {
        self.0
    }

    /// One week fewer.
    #[must_use]
    pub fn zoom_in(self) -> MonthWeeks {
        MonthWeeks::from_stored(self.0.saturating_sub(1))
    }

    /// One week more.
    #[must_use]
    pub fn zoom_out(self) -> MonthWeeks {
        MonthWeeks::from_stored(self.0.saturating_add(1))
    }
}

/// All six weeks.
impl Default for MonthWeeks {
    fn default() -> MonthWeeks {
        MonthWeeks(MonthWeeks::MAX_WEEKS)
    }
}

#[cfg(test)]
mod tests;
