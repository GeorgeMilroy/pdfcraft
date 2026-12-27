//! File pickers through the host's file service ([`Files`]): a pick never blocks the frame, and
//! what is done with the choice is a continuation that runs on the pass that takes the answer.
//!
//! Work that depends on the choice (writing the chosen file, then closing the tab; deleting
//! extracted pages once their folder is chosen) happens in that continuation and nowhere else.
//! One picker shows at a time and later requests wait in order: that is the file service's rule,
//! not this module's.

use std::collections::BTreeMap;
use std::path::PathBuf;

use craft::host::{PickId, PickRequest, Picked};

use crate::PdfCraftApp;
use crate::files::PickTarget;

/// What runs with a pick's answer, given the context of the pass that takes it.
type Then = Box<dyn FnOnce(&mut PdfCraftApp, &egui::Context, Picked)>;

/// free-pdf-sdk: whether the profile still allows what asked for a pick: the command [`PdfCraftApp::next_pick_for`] names,
/// or the check [`PdfCraftApp::next_pick_while`] writes out.
type Needs = Box<dyn Fn(&PdfCraftApp) -> bool>;

/// The picks asked for and not answered yet, each with the document it acts on and its
/// continuation. Keyed by ticket, in the order they were asked (tickets grow).
#[derive(Default)]
pub struct Picks {
    /// free-pdf-sdk: the Saves asked of a file service that saves through the browser while Save picks download
    /// ([`PdfCraftApp::save_picks_download`]), each with the name its file goes out under ([`PdfCraftApp::pick_file`]).
    browser_names: BTreeMap<PickId, String>,
    waiting: BTreeMap<PickId, (Option<PickTarget>, Then)>,
    /// free-pdf-sdk: what the next pick asked for on this pass needs of the profile, until it is asked.
    next: Option<Needs>,
    /// free-pdf-sdk: what each waiting pick needs of the profile for its answer to be used.
    needs: BTreeMap<PickId, Needs>,
}

impl std::fmt::Debug for Picks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Picks").field("waiting", &self.waiting.keys().collect::<Vec<_>>()).finish()
    }
}

impl PdfCraftApp {
    /// Ask the host's file service for `request`, and run `then` with the answer on the pass that
    /// takes it ([`Self::process_picks`]), cancelled or not.
    ///
    /// With `target` ([`Self::pick_target`]), a choice that arrives once that document is no
    /// longer the active one, or has been edited, is dropped and the user is told
    /// ([`Self::still_pick_target`]): use it whenever `then` edits the active document or refers
    /// to its pages or objects by position. A cancelled answer reaches `then` whatever the target.
    ///
    /// free-pdf-sdk: a file service that saves through the browser ([`craft::host::Files::browser_saves`]) shows no
    /// Save picker: it answers a Save as unavailable. While [`PdfCraftApp::save_picks_download`] is on, `then` gets the
    /// request's suggested name instead, as a [`Picked::Contents`] with no bytes ([`Self::names_browser_saves`]). That is
    /// a name to write through the service ([`craft::host::Files::write`]), which hands the file to the embedding page or
    /// the browser's downloads, not a path to write directly. Off, as pdfcraft ships, the service's answer stands.
    pub(crate) fn pick_file(
        &mut self,
        request: PickRequest,
        target: Option<PickTarget>,
        then: impl FnOnce(&mut PdfCraftApp, &egui::Context, Picked) + 'static,
    ) -> PickId {
        // free-pdf-sdk: the name a Save asked of a file service that saves through the browser goes out under, as that
        // service names a download: the last part of the suggested name, `document` when that is blank.
        let browser_name = (request.kind == craft::host::PickKind::Save && self.names_browser_saves()).then(|| {
            request
                .file_name
                .as_deref()
                .and_then(|name| std::path::Path::new(name).file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| "document".to_owned())
        });
        let id = self.host.files().pick(request);
        if let Some(name) = browser_name {
            self.picks.browser_names.insert(id, name);
        }
        self.picks.waiting.insert(id, (target, Box::new(then)));
        // free-pdf-sdk: what the code that asked said the pick needs of the profile (the command next_pick_for names, or the
        // check next_pick_while writes out), checked again when the answer comes. It stands for a profile change while the
        // picker is up: one the profile already fails is not kept, since whether the pick may be asked at all is for the
        // code that asks to check.
        if let Some(needs) = self.picks.next.take()
            && needs(self)
        {
            self.picks.needs.insert(id, needs);
        }
        id
    }

    /// [`Self::pick_file`] for one path: `then` gets the first chosen path, and nothing runs when
    /// the picker is cancelled. On the web the path is the browser's file name.
    pub(crate) fn pick_first(
        &mut self,
        request: PickRequest,
        target: Option<PickTarget>,
        then: impl FnOnce(&mut PdfCraftApp, &egui::Context, PathBuf) + 'static,
    ) -> PickId {
        self.pick_file(request, target, move |app, ctx, picked| {
            if let Some(path) = picked.first_path() {
                then(app, ctx, path);
            }
        })
    }

    /// Run the continuations of the picks answered since the last call, oldest first. Called each
    /// pass. It reads the file service's answers, not the frame's input, so a second pass in one
    /// frame finds only what was answered since the first and nothing runs twice. A continuation
    /// that asks again gets a new ticket, taken on a later pass.
    pub(crate) fn process_picks(&mut self, ctx: &egui::Context) {
        // free-pdf-sdk: a check said for a pick that was never asked for is not left for a later one.
        self.picks.next = None;
        let asked: Vec<PickId> = self.picks.waiting.keys().copied().collect();
        for id in asked {
            let Some(picked) = self.host.files().take_answer(id) else { continue };
            // free-pdf-sdk: a Save asked while Save picks download, of a file service that saves through the browser,
            // goes out under the name `pick_file` recorded, and the user isn't told a picker failed: that service has
            // none to show.
            let picked = match (self.picks.browser_names.remove(&id), picked) {
                (Some(name), Picked::Unavailable(_)) => Picked::Contents(vec![(name, Vec::new())]),
                (_, picked) => picked,
            };
            let Some((target, then)) = self.picks.waiting.remove(&id) else { continue };
            // free-pdf-sdk: a file chosen once the profile has come to fail the check said for its pick (the command
            // `next_pick_for` names, or what `next_pick_while` writes out) is not used, as a prompt's answer given before
            // the profile changed is not. The user is told, and the continuation takes the answer as a cancel, as it takes
            // a closed picker (Print's Save as PDF gives its held OK back).
            let needs = self.picks.needs.remove(&id);
            let picked =
                if matches!(picked, Picked::Paths(_) | Picked::Saved { .. } | Picked::Contents(_)) && needs.is_some_and(|allowed| !allowed(self)) {
                    self.notify(tl!("Not allowed"));
                    Picked::Cancelled
                } else {
                    picked
                };
            if let Picked::Unavailable(cause) = &picked {
                self.notify_fmt("Couldn't show the file picker: {e}", &[("e", cause.as_str())]);
            }
            let chosen = matches!(picked, Picked::Paths(_) | Picked::Saved { .. } | Picked::Contents(_));
            if chosen && !self.still_pick_target(target) {
                continue;
            }
            // Last-resort guard (AGENTS.md §4), as for commands: this work runs on behalf of the
            // command that asked, and a panic in it must not take the app down.
            if let Err(m) = pdfcraft_engine::guard(|| then(self, ctx, picked)) {
                self.notify_fmt("That didn't work: an internal error stopped it ({m}).", &[("m", m.as_str())]);
            }
        }
    }

    /// A picker is on screen or waiting: opens and full-screen prompts hold back meanwhile.
    pub(crate) fn picks_pending(&self) -> bool {
        !self.picks.waiting.is_empty() || self.host.files().pending_pick().is_some()
    }

    /// free-pdf-sdk: the next pick asked for on this pass is the command `id`'s: its answer is used only while the
    /// profile still allows that command ([`Self::shows_command`]), since a picker stays on screen while a host may
    /// change the profile. Said just before the pick is asked for.
    pub(crate) fn next_pick_for(&mut self, id: &'static str) {
        self.next_pick_while(move |app| app.shows_command(id));
    }

    /// free-pdf-sdk: [`Self::next_pick_for`] with the check written out, for a pick that answers to more than a command
    /// id: the feature it writes under, the way of signing chosen, or what a panel offers.
    pub(crate) fn next_pick_while(&mut self, allowed: impl Fn(&PdfCraftApp) -> bool + 'static) {
        self.picks.next = Some(Box::new(allowed));
    }

    /// free-pdf-sdk: whether a Save pick is answered with its suggested name ([`Self::pick_file`]): while
    /// [`PdfCraftApp::save_picks_download`] is on, on a file service that saves through the browser.
    pub(crate) fn names_browser_saves(&self) -> bool {
        self.save_picks_download && self.host.files().browser_saves()
    }

    /// free-pdf-sdk: forgets the check said for a pick that is not asked for after all (`write_files_then` refusing a
    /// file name).
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn forget_next_pick(&mut self) {
        self.picks.next = None;
    }
}

/// free-pdf-sdk: Saves asked of a file service that saves through the browser, and the exports that ask where to save
/// on such a service, with [`PdfCraftApp::save_picks_download`] on and at its default. Reduce File Size and Optimize PDF
/// are tested in `create_ui`.
#[cfg(test)]
mod browser_save_tests {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use std::sync::Arc;

    use craft::host::{AppInfo, Host, ManualJobs, PickRequest, Picked, ScriptedFiles};

    use crate::PdfCraftApp;

    /// free-pdf-sdk: a one-page AcroForm with text, button and choice fields.
    const FORM: &[u8] = include_bytes!("../../tests/data/form.pdf");

    /// free-pdf-sdk: a file service that saves through the browser, as the web build's does: it shows no Save picker,
    /// so it answers the first `picks` picks as unavailable (any after them are cancelled).
    fn browser(picks: usize) -> ScriptedFiles {
        ScriptedFiles::answering((0..picks).map(|_| Picked::Unavailable("the browser saves through Files::save".into()))).in_browser()
    }

    /// free-pdf-sdk: [`app_on`] with Save picks downloading, as Free PDF SDK's viewer has them.
    fn downloading(files: &Arc<ScriptedFiles>) -> PdfCraftApp {
        let mut app = app_on(files);
        app.save_picks_download = true;
        app
    }

    /// free-pdf-sdk: an English app on `files`, with `form.pdf` open, Save picks as pdfcraft ships them.
    fn app_on(files: &Arc<ScriptedFiles>) -> PdfCraftApp {
        let host = Host::builder(AppInfo { id: "pdfcraft", name: "PdfCraft", version: "0" }).files(files.clone()).jobs(Arc::new(ManualJobs::new()));
        let mut app = PdfCraftApp::for_unit_tests_on(Arc::new(host.build()));
        let ctx = egui::Context::default();
        app.set_option(&ctx, "language", "en").unwrap();
        app.open_bytes(&ctx, "form.pdf", None, FORM.to_vec()).unwrap();
        app
    }

    /// free-pdf-sdk: a continuation that keeps the answer it gets in `answers`.
    fn keep(answers: Rc<RefCell<Vec<Picked>>>) -> impl FnOnce(&mut PdfCraftApp, &egui::Context, Picked) + 'static {
        move |_: &mut PdfCraftApp, _: &egui::Context, picked: Picked| answers.borrow_mut().push(picked)
    }

    /// free-pdf-sdk: the text of the file written as `name`, empty when none was.
    fn text_of(files: &ScriptedFiles, name: &str) -> String {
        String::from_utf8_lossy(&files.file(Path::new(name)).unwrap_or_default()).into_owned()
    }

    /// free-pdf-sdk: a Save asked of a file service that saves through the browser is answered with its suggested
    /// name, as that service names a download (the last part, `document` when blank), and no picker failure is
    /// reported. An Open keeps the service's answer, and so does a Save asked of a desktop service.
    #[test]
    fn a_browser_save_is_answered_with_its_suggested_name() {
        let ctx = egui::Context::default();
        let answers: Rc<RefCell<Vec<Picked>>> = Rc::default();
        let files = Arc::new(browser(2));
        let mut app = downloading(&files);
        app.last_notice = None;
        app.pick_file(PickRequest::save("export").file_name("reports/notes.csv"), None, keep(Rc::clone(&answers)));
        app.pick_file(PickRequest::save("export").file_name(" "), None, keep(Rc::clone(&answers)));
        app.process_picks(&ctx);
        let named = |name: &str| Picked::Contents(vec![(name.to_owned(), Vec::new())]);
        assert_eq!(*answers.borrow(), [named("notes.csv"), named("document")]);
        assert_eq!(app.last_notice, None, "no picker failed");
        files.queue(Picked::Unavailable("no file chooser".into()));
        app.pick_file(PickRequest::open("import"), None, keep(Rc::clone(&answers)));
        app.process_picks(&ctx);
        assert_eq!(answers.borrow().last(), Some(&Picked::Unavailable("no file chooser".into())));
        assert_eq!(app.last_notice.as_deref(), Some("Couldn't show the file picker: no file chooser"));
        let desktop = Arc::new(ScriptedFiles::answering([Picked::Unavailable("no portal".into())]));
        let mut app = downloading(&desktop);
        app.pick_file(PickRequest::save("export").file_name("notes.csv"), None, keep(Rc::clone(&answers)));
        app.process_picks(&ctx);
        assert_eq!(answers.borrow().last(), Some(&Picked::Unavailable("no portal".into())));
        assert_eq!(app.last_notice.as_deref(), Some("Couldn't show the file picker: no portal"));
    }

    /// free-pdf-sdk: with the switch at its default, as pdfcraft ships, a browser's answer to a Save stands: an export
    /// writes nothing, and the user is told the picker couldn't show.
    #[test]
    fn at_its_default_a_browser_save_says_the_picker_failed_as_pdfcraft_ships() {
        let ctx = egui::Context::default();
        let files = Arc::new(browser(1));
        let mut app = app_on(&files);
        assert!(!app.save_picks_download, "off, as pdfcraft ships");
        app.export_office_dialog(&ctx, pdfcraft_engine::compare::OfficeFormat::Docx);
        app.process_picks(&ctx);
        assert!(files.written().is_empty(), "nothing is written");
        assert_eq!(app.last_notice.as_deref(), Some("Couldn't show the file picker: the browser saves through Files::save"));
    }

    /// free-pdf-sdk: Export to Word goes out under the document's name, and the notice says where (PowerPoint, HTML
    /// and RTF ask the same way).
    #[test]
    fn export_to_word_goes_out_under_its_suggested_name() {
        let ctx = egui::Context::default();
        let files = Arc::new(browser(1));
        let mut app = downloading(&files);
        app.export_office_dialog(&ctx, pdfcraft_engine::compare::OfficeFormat::Docx);
        app.process_picks(&ctx);
        assert_eq!(files.written(), [PathBuf::from("form.docx")]);
        assert!(files.file(Path::new("form.docx")).is_some_and(|docx| docx.starts_with(b"PK")), "a Word file is a zip archive");
        assert_eq!(app.last_notice.as_deref(), Some("Exported to form.docx"));
    }

    /// free-pdf-sdk: Export comments and Export form data go out as XFDF under the document's name.
    #[test]
    fn comments_and_form_data_go_out_as_xfdf() {
        let ctx = egui::Context::default();
        let files = Arc::new(browser(2));
        let mut app = downloading(&files);
        app.export_data_dialog(&ctx, true, false);
        app.process_picks(&ctx);
        let comments = text_of(&files, "form.xfdf");
        assert!(comments.contains("<xfdf"), "{comments}");
        app.export_data_dialog(&ctx, false, true);
        app.process_picks(&ctx);
        let data = text_of(&files, "form.xfdf");
        assert!(data.contains("<xfdf"), "{data}");
        assert_eq!(files.written(), [PathBuf::from("form.xfdf"), PathBuf::from("form.xfdf")]);
        assert_eq!(app.last_notice.as_deref(), Some("Exported to form.xfdf"));
    }

    /// free-pdf-sdk: Merge data files into spreadsheet goes out as `report.csv`.
    #[test]
    fn merged_form_data_goes_out_as_a_spreadsheet() {
        let ctx = egui::Context::default();
        let files = Arc::new(browser(1));
        let mut app = downloading(&files);
        app.merge_data_files(vec![("form.pdf".into(), FORM.to_vec())]);
        app.process_picks(&ctx);
        assert_eq!(files.written(), [PathBuf::from("report.csv")]);
        assert_eq!(app.last_notice.as_deref(), Some("Merged 1 file into report.csv"));
    }

    /// free-pdf-sdk: Export measurements goes out as `measurements.csv`.
    #[test]
    fn measurements_go_out_as_a_spreadsheet() {
        let ctx = egui::Context::default();
        let files = Arc::new(browser(1));
        let mut app = downloading(&files);
        crate::measure_ui::command(&mut app, "measure.export");
        app.process_picks(&ctx);
        assert_eq!(files.written(), [PathBuf::from("measurements.csv")]);
        assert_eq!(app.last_notice.as_deref(), Some("Downloaded measurements."));
    }

    /// free-pdf-sdk: the snapshot's Save as image hands the picture to the file service, as there is no path to
    /// write.
    #[test]
    fn a_snapshot_saved_as_an_image_goes_out_as_png() {
        let ctx = egui::Context::default();
        let files = Arc::new(browser(1));
        let mut app = downloading(&files);
        let index = app.active.unwrap();
        app.save_snapshot_image(&ctx, index, 0, [10.0, 10.0, 110.0, 60.0]);
        app.process_picks(&ctx);
        assert_eq!(files.written(), [PathBuf::from("form area.png")]);
        assert!(files.file(Path::new("form area.png")).is_some_and(|png| png.starts_with(b"\x89PNG")), "a PNG");
        assert_eq!(app.last_notice.as_deref(), Some("Exported to form area.png"));
    }
}
