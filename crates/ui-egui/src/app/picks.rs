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
    pub(crate) fn pick_file(
        &mut self,
        request: PickRequest,
        target: Option<PickTarget>,
        then: impl FnOnce(&mut PdfCraftApp, &egui::Context, Picked) + 'static,
    ) -> PickId {
        let id = self.host.files().pick(request);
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
            let Some((target, then)) = self.picks.waiting.remove(&id) else { continue };
            // free-pdf-sdk: a file chosen once the profile has come to fail the check said for its pick (the command
            // `next_pick_for` names, or what `next_pick_while` writes out) is not used, as a prompt's answer given before
            // the profile changed is not. The user is told, and the continuation takes the answer as a cancel, as it takes
            // a closed picker (Print's Save as PDF gives its held OK back).
            let needs = self.picks.needs.remove(&id);
            let picked = if matches!(picked, Picked::Paths(_) | Picked::Contents(_)) && needs.is_some_and(|allowed| !allowed(self)) {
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

    /// free-pdf-sdk: forgets the check said for a pick that is not asked for after all (`write_files_then` refusing a
    /// file name).
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn forget_next_pick(&mut self) {
        self.picks.next = None;
    }
}
