//! What the app knows of the website thread: the last result the tab shows and the rule for when a failure reaches the
//! banner (ADR 0026, "When it generates").

use jiff::ZonedDateTime;
use oh3_ui::store::{Failure, FailureKind};
use oh3_ui::website::WebsiteEvent;

/// The detail of the failure shown when the website thread has ended.
pub(super) const GONE_DETAIL: &str = "the website thread is not running";

/// The newest result of a run: one slot.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LastWebsite {
    /// The calendars were written at this time.
    Done(ZonedDateTime),
    /// The last run failed; the technical text.
    Failed(String),
}

/// The state of the website calendars as the website thread reported it.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct WebsiteStatus {
    /// The newest result of this session; `None` before the first.
    pub(crate) last: Option<LastWebsite>,
    /// Whether the last run failed: a run of failures is going on.
    pub(crate) failing: bool,
    /// Whether the gone thread was reported already.
    gone: bool,
}

impl WebsiteStatus {
    /// Takes in `event` and returns the failure the banner shows for it, if any. A `Due` is no result: the app answers it.
    pub(crate) fn apply(&mut self, event: WebsiteEvent) -> Option<Failure> {
        match event {
            // The upload's status comes with the app's upload wiring.
            WebsiteEvent::Due(_) | WebsiteEvent::Uploaded { .. } | WebsiteEvent::UploadFailed { .. } => None,
            WebsiteEvent::Done { at, .. } => {
                self.last = Some(LastWebsite::Done(at));
                self.failing = false;
                None
            }
            WebsiteEvent::Failed { detail, manual } => {
                let banner = banner_for(self.failing, manual, &detail);
                self.last = Some(LastWebsite::Failed(detail));
                self.failing = true;
                banner
            }
        }
    }

    /// Records that the website thread has ended, once; returns the failure for the banner the first time. `explained` is
    /// whether the thread said why in the events just taken in (it could not be spawned): then that failure stays.
    pub(crate) fn thread_gone(&mut self, explained: bool) -> Option<Failure> {
        if self.gone {
            return None;
        }
        self.gone = true;
        if explained {
            return None;
        }
        self.failing = true;
        self.last = Some(LastWebsite::Failed(GONE_DETAIL.to_owned()));
        Some(Failure::new(FailureKind::Website, GONE_DETAIL))
    }
}

/// The banner for a failed run: the first failure of a run (`failing` is false) and every failed "Jetzt erzeugen", so that
/// the click is always answered.
pub(crate) fn banner_for(failing: bool, manual: bool, detail: &str) -> Option<Failure> {
    (!failing || manual).then(|| Failure::new(FailureKind::Website, detail))
}
