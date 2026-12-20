//! What the app knows of the website thread: the last result of making the files and of uploading them, which the tab
//! shows, and the rule for when a failure reaches the banner (ADR 0026, "When it generates"; ADR 0027).

use jiff::ZonedDateTime;
use oh3_ui::store::{Failure, FailureKind};
use oh3_ui::website::WebsiteEvent;
use oh3_upload::UploadError;
use oh3_upload::secret::SecretError;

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

/// The newest result of an upload: one slot.
#[derive(Debug)]
pub(crate) enum LastUpload {
    /// The files went up at this time.
    Done { at: ZonedDateTime },
    /// The last upload failed; an unknown or changed key keeps the keys for the prompt to trust one.
    Failed(UploadError),
    /// No uploads: switched off, incomplete or no password to load yet.
    Off,
    /// The upload is on and complete, but no password is stored: nothing goes up.
    NoPassword,
    /// The stored password could not be read at start, so nothing goes up.
    PasswordUnreadable(SecretError),
    /// The password load ended without an answer (its thread panicked), so nothing goes up.
    PasswordLoadEnded,
}

/// Compares an upload error by its `Debug` text, which shows every field (it is neither `Clone` nor `PartialEq`).
#[cfg(test)]
impl PartialEq for LastUpload {
    fn eq(&self, other: &Self) -> bool {
        format!("{self:?}") == format!("{other:?}")
    }
}

/// The state of the website calendars as the website thread reported it.
#[derive(Debug, Default)]
#[cfg_attr(test, derive(PartialEq))]
pub(crate) struct WebsiteStatus {
    /// The newest result of this session; `None` before the first.
    pub(crate) last: Option<LastWebsite>,
    /// Whether the last run failed: a run of failures is going on.
    pub(crate) failing: bool,
    /// The newest result of an upload this session; `None` before the first.
    pub(crate) upload: Option<LastUpload>,
    /// Whether the last upload failed: a run of upload failures is going on.
    pub(crate) upload_failing: bool,
    /// Whether the gone thread was reported already.
    gone: bool,
}

impl WebsiteStatus {
    /// Takes in `event` and returns the failure the banner shows for it, if any. A `Due` is no result: the app answers it.
    pub(crate) fn apply(&mut self, event: WebsiteEvent) -> Option<Failure> {
        match event {
            WebsiteEvent::Due(_) => None,
            WebsiteEvent::Done { at, .. } => {
                self.last = Some(LastWebsite::Done(at));
                self.failing = false;
                None
            }
            WebsiteEvent::Failed { detail, manual } => {
                let banner = banner_for(FailureKind::Website, self.failing, manual, &detail);
                self.last = Some(LastWebsite::Failed(detail));
                self.failing = true;
                banner
            }
            WebsiteEvent::Uploaded {
                at, uploaded, removed, ..
            } => {
                tracing::info!(uploaded, removed, "website files uploaded");
                self.upload = Some(LastUpload::Done { at });
                self.upload_failing = false;
                None
            }
            WebsiteEvent::UploadFailed { error, manual, .. } => {
                let banner = banner_for(
                    FailureKind::WebsiteUpload,
                    self.upload_failing,
                    manual,
                    &error.to_string(),
                );
                self.upload = Some(LastUpload::Failed(error));
                self.upload_failing = true;
                banner
            }
        }
    }

    /// A configuration was sent: a status of "nothing goes up" (off, no password, password unreadable) no longer holds.
    /// The last upload's result stays.
    pub(crate) fn config_sent(&mut self) {
        if matches!(
            self.upload,
            Some(
                LastUpload::Off
                    | LastUpload::NoPassword
                    | LastUpload::PasswordUnreadable(_)
                    | LastUpload::PasswordLoadEnded
            )
        ) {
            self.upload = None;
        }
        self.upload_failing = false;
    }

    /// The uploads are off (switched off, or no password stored): no upload status, and no run of failures.
    pub(crate) fn upload_off(&mut self) {
        self.upload = Some(LastUpload::Off);
        self.upload_failing = false;
    }

    /// The upload is on and complete, and no password is stored: that is the upload status, and nothing goes up.
    pub(crate) fn no_password(&mut self) {
        self.upload = Some(LastUpload::NoPassword);
        self.upload_failing = false;
    }

    /// The stored password could not be read: that is the upload status, and nothing goes up.
    pub(crate) fn password_unreadable(&mut self, error: SecretError) {
        self.upload = Some(LastUpload::PasswordUnreadable(error));
    }

    /// The password load ended without an answer: that is the upload status, and nothing goes up.
    pub(crate) fn password_load_ended(&mut self) {
        self.upload = Some(LastUpload::PasswordLoadEnded);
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

/// The banner of `kind` for a failed run or upload: the first failure of a run (`failing` is false) and every failed
/// "Jetzt erzeugen", so that the click is always answered.
pub(crate) fn banner_for(kind: FailureKind, failing: bool, manual: bool, detail: &str) -> Option<Failure> {
    (!failing || manual).then(|| Failure::new(kind, detail))
}
