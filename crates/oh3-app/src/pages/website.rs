//! The Website tab of the Configuration page: the folder of the public calendars, what the last run came to and
//! "Jetzt erzeugen" (ADR 0026). The page only reports the click: the app tells the website thread.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};

use egui::{Id, Label, RichText};
use egui_phosphor::regular::{ARROWS_CLOCKWISE, FOLDER};
use oh3_core::Studio;
use rust_i18n::t;

use super::backup::{clicked, when};
use super::placed_action;
use crate::app::website_status::{LastWebsite, WebsiteStatus};
use crate::reveal::{Revealed, Runner, reveal};

mod upload;
mod upload_form;
mod upload_text;
mod upload_view;
pub(crate) use upload::{
    PasswordState, PendingTrust, SaveState, TestResult, TestState, TestedServer, UploadRequest, UploadView,
};

/// What the tab keeps between frames: the folder, the reveal thread's answer and the upload section's form.
pub(crate) struct WebsiteTabState {
    /// The folder the calendars are written into; empty when the app has no database.
    folder: PathBuf,
    runner: Runner,
    reveal: Option<Receiver<Revealed>>,
    /// "Jetzt erzeugen" was clicked since the app last took it.
    generate_now: bool,
    /// The upload section's fields: made from the saved settings when it is first drawn, dropped when the tab is left.
    form: Option<upload_form::UploadForm>,
}

impl fmt::Debug for WebsiteTabState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebsiteTabState")
            .field("folder", &self.folder)
            .field("form", &self.form)
            .finish_non_exhaustive()
    }
}

impl WebsiteTabState {
    /// The tab for `folder`, with the file manager command the OS has.
    pub(crate) fn real(folder: PathBuf) -> Self {
        Self::new(folder, crate::reveal::real_runner())
    }

    /// The tab for `folder` with `runner` for the file manager: tests pass fakes.
    pub(crate) fn new(folder: PathBuf, runner: Runner) -> Self {
        Self {
            folder,
            runner,
            reveal: None,
            generate_now: false,
            form: None,
        }
    }

    /// Another tab or page is shown: the next visit starts from the saved settings. Whether there was a form, that is
    /// whether the app should forget a finished connection test too.
    pub(crate) fn leave(&mut self) -> bool {
        self.form.take().is_some()
    }

    /// Whether "Jetzt erzeugen" was clicked since the last call, which the app hands to the website thread.
    pub(crate) fn take_generate_now(&mut self) -> bool {
        std::mem::take(&mut self.generate_now)
    }
}

/// What the tab reads: the website thread's status, and what it keeps.
#[derive(Debug)]
pub(crate) struct WebsiteView<'a> {
    pub(crate) status: &'a WebsiteStatus,
    /// All studios in the user's order: the tab lists the files of each.
    pub(crate) studios: &'a [Studio],
    pub(crate) tab: &'a mut WebsiteTabState,
    /// What the upload section reads.
    pub(crate) upload: UploadView<'a>,
}

/// Draws the tab. A click on "Jetzt erzeugen" is left in the tab's state for the app to take. The buttons have fixed
/// ids, so that the focus stays on one while the line above it changes length. What the upload section asks of the app
/// is returned.
pub(crate) fn show(ui: &mut egui::Ui, view: WebsiteView<'_>) -> Option<UploadRequest> {
    // In a small window the rows below the fold scroll into view; everything that takes the focus keeps it in view.
    egui::ScrollArea::vertical()
        .id_salt("website-scroll")
        .auto_shrink(false)
        .show(ui, |ui| rows(ui, view))
        .inner
}

/// The rows of the tab.
fn rows(ui: &mut egui::Ui, view: WebsiteView<'_>) -> Option<UploadRequest> {
    let WebsiteView {
        status,
        studios,
        tab,
        upload,
    } = view;
    take_answer(tab);
    super::configuration::row(ui, &t!("website.folder"), |ui| {
        ui.add(Label::new(tab.folder.display().to_string()).wrap())
    });
    let name = if cfg!(target_os = "macos") {
        t!("backup.reveal_finder")
    } else {
        t!("backup.reveal_folder")
    };
    let show_in = placed_action(ui, Id::unique("website-reveal"), true, FOLDER, &name);
    if clicked(ui, &show_in) {
        // The folder is not there before the first run: it is made, as the default backup folder is.
        tab.reveal = reveal(tab.folder.clone(), true, Arc::clone(&tab.runner), ui.ctx());
    }

    let (line, failed) = status_line(status.last.as_ref());
    ui.add_space(ui.spacing().item_spacing.y);
    let line = RichText::new(line);
    ui.add(
        Label::new(if failed {
            line.color(ui.visuals().error_fg_color)
        } else {
            line.weak()
        })
        .wrap(),
    );

    ui.add_space(ui.spacing().item_spacing.y);
    let now = placed_action(
        ui,
        Id::unique("website-now"),
        true,
        ARROWS_CLOCKWISE,
        &t!("website.now"),
    );
    if clicked(ui, &now) {
        tab.generate_now = true;
    }
    ui.add_space(ui.spacing().item_spacing.y);
    let minutes = oh3_ui::website::QUIET.as_secs() / 60;
    ui.add(Label::new(RichText::new(t!("website.hint", minutes = minutes)).weak()).wrap());

    let request = upload_view::show(ui, tab, upload);

    // Last, so that the status and the buttons stay in view above a long list.
    files_per_studio(ui, studios);
    request
}

/// The names of the files of each studio, then of the combined calendar: the files are named by studio ID, so this
/// says which is which. The names can be marked and copied. The list is in its own id scope, so that anything added
/// below it one day keeps its ids while studios come and go.
fn files_per_studio(ui: &mut egui::Ui, studios: &[Studio]) {
    ui.push_id("website-files", |ui| {
        ui.add_space(ui.spacing().item_spacing.y);
        ui.add(Label::new(RichText::new(t!("website.files")).strong()).wrap());
        for studio in studios {
            ui.push_id(studio.id, |ui| {
                file_block(ui, studio.name.as_str(), &oh3_website::file_stem(studio.id));
            });
        }
        file_block(ui, &t!("website.all_studios"), oh3_website::COMBINED_STEM);
    });
}

/// A block: `name` on a line, below it `stem`.html and `stem`.ics as names to copy.
fn file_block(ui: &mut egui::Ui, name: &str, stem: &str) {
    ui.add_space(ui.spacing().item_spacing.y);
    ui.add(Label::new(name).wrap());
    for extension in ["html", "ics"] {
        ui.add(
            Label::new(RichText::new(format!("{stem}.{extension}")).weak())
                .wrap()
                .selectable(true),
        );
    }
}

/// Takes in what the reveal thread answered since the last frame.
fn take_answer(tab: &mut WebsiteTabState) {
    let answer = tab.reveal.as_ref().map(Receiver::try_recv);
    match answer {
        Some(Ok(_) | Err(TryRecvError::Disconnected)) => tab.reveal = None,
        Some(Err(TryRecvError::Empty)) | None => {}
    }
}

/// The status line's text and whether it is an error.
fn status_line(last: Option<&LastWebsite>) -> (String, bool) {
    match last {
        Some(LastWebsite::Done(at)) => (t!("website.last", when = when(at.timestamp())).into_owned(), false),
        Some(LastWebsite::Failed(detail)) => (t!("website.failed", detail = detail.as_str()).into_owned(), true),
        None => (t!("website.none").into_owned(), false),
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod upload_tests;
