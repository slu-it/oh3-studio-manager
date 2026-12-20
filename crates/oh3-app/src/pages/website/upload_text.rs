//! The texts of the upload section that follow from a value: an upload error as a sentence, and the key prompts'
//! lines (ADR 0027).

use oh3_upload::{RemoteErrorKind, UploadError};
use rust_i18n::t;

/// `error` as one sentence, then ": detail" where there is one. No password can be in it (`oh3-upload` ensures that).
/// The key errors read as their prompt's first line.
pub(super) fn error_text(error: &UploadError) -> String {
    let (sentence, detail) = match error {
        UploadError::Unreachable { detail } => (t!("upload.error_unreachable"), detail.clone()),
        UploadError::Timeout => (t!("upload.error_timeout"), String::new()),
        UploadError::LoginRefused => (t!("upload.error_login"), String::new()),
        UploadError::KeyUnknown(key) => {
            return t!(
                "upload.key_unknown",
                algorithm = key.algorithm.as_str(),
                fingerprint = key.fingerprint.as_str()
            )
            .into_owned();
        }
        UploadError::KeyChanged { trusted, offered } => {
            return t!(
                "upload.key_changed",
                before = trusted.fingerprint.as_str(),
                now = offered.fingerprint.as_str()
            )
            .into_owned();
        }
        UploadError::Folder { path, source } if source.kind == RemoteErrorKind::PermissionDenied => (
            if path == LOGIN_FOLDER {
                t!("upload.error_login_folder_denied")
            } else {
                t!("upload.error_folder_denied", path = path.as_str())
            },
            once(&source.detail).to_owned(),
        ),
        UploadError::Folder { path, source } => (
            if path == LOGIN_FOLDER {
                t!("upload.error_login_folder")
            } else {
                t!("upload.error_folder", path = path.as_str())
            },
            remote_text(source),
        ),
        UploadError::File { name, source } => (t!("upload.error_file", name = name.as_str()), remote_text(source)),
        UploadError::Local { path, source } => (t!("upload.error_local"), format!("{}: {source}", path.display())),
        UploadError::Other { detail } => (t!("upload.error_other"), detail.clone()),
    };
    let detail = once(&detail);
    if detail.is_empty() {
        sentence.into_owned()
    } else {
        format!("{sentence}: {detail}")
    }
}

/// A remote error as `kind: detail`, the detail shown once when it repeats itself.
fn remote_text(source: &oh3_upload::RemoteError) -> String {
    format!("{}: {}", source.kind, once(&source.detail))
}

/// How the mirror names the folder the login lands in.
const LOGIN_FOLDER: &str = ".";

/// `detail` as OpenSSH often gives it, `X: X` ("Permission denied: Permission denied"), shown once; else unchanged.
fn once(detail: &str) -> &str {
    detail
        .split_once(": ")
        .filter(|(before, after)| before == after)
        .map_or(detail, |(before, _)| before)
}
