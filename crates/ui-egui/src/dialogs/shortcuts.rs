//! Help ▸ Keyboard shortcuts: the framework's shortcuts dialog, read-only, over the catalog the keys run on and the
//! keys the document view handles itself.

use craft::keymap::{CommandDef, Keymap, Platform, Scopes};
use craft::menu::shortcuts::{DialogState, FixedRow, Options, ShortcutsDialog};

use crate::PdfCraftApp;
use crate::commands::{
    ACTUAL_SIZE, COPY, FIND_NEXT, FIND_PREV, FIRST_PAGE, FIT_WIDTH, LAST_PAGE, PAGE_LEVEL, PAGE_NEXT, PAGE_PREV, ROTATE_CCW, ROTATE_CW, SELECT_ALL,
    ZOOM_IN, ZOOM_OUT,
};

/// The open shortcuts window: its state, the keymap it lists and how it behaves.
pub(crate) struct ShortcutsSession {
    state: DialogState,
    keymap: Keymap,
    options: Options,
    /// The interface language the keymap's labels are in.
    language: &'static str,
    /// free-pdf-sdk: the ids of the catalog commands the keymap lists, in catalog order ([`listed_ids`]).
    ids: Vec<String>,
}

/// The keymap the window lists: the catalog the keys run on, its labels in the current interface
/// language and each command filed under the menu that lists it. The catalog itself keeps the
/// English labels, and an English label stays an alias, so search finds a command by either.
/// free-pdf-sdk: only the commands `shown` ([`shown_defs`]).
fn keymap(ctx: &egui::Context, shown: &dyn Fn(&str) -> bool) -> Keymap {
    let defs = crate::commands::catalog::shared_catalog(crate::commands::mac_shortcuts(ctx), crate::commands::windows_shortcuts(ctx))
        .map(|c| shown_defs(c.defs(), shown).map(localized).collect())
        .unwrap_or_default();
    Keymap::new(defs, Scopes::new(), Platform::of_egui(ctx.os()))
}

/// free-pdf-sdk: the catalog's commands the window lists, in catalog order: those `shown` (the profile shows them; the
/// others' keys don't run), and the community links only while the brand keeps them (crate::brand), as Help does.
fn shown_defs<'d>(defs: &'d [CommandDef], shown: &'d dyn Fn(&str) -> bool) -> impl Iterator<Item = &'d CommandDef> {
    let community = crate::brand::current().community_links;
    defs.iter().filter(move |def| shown(&def.command.id) && (community || pdfcraft_engine::links::for_command(&def.command.id).is_none()))
}

/// free-pdf-sdk: the ids of the commands [`keymap`] lists with `shown`, in catalog order.
fn listed_ids(ctx: &egui::Context, shown: &dyn Fn(&str) -> bool) -> Vec<String> {
    crate::commands::catalog::shared_catalog(crate::commands::mac_shortcuts(ctx), crate::commands::windows_shortcuts(ctx))
        .map(|c| shown_defs(c.defs(), shown).map(|def| def.command.id.clone()).collect())
        .unwrap_or_default()
}

/// free-pdf-sdk: whether `ids` are the commands [`keymap`] lists with `shown`, in order. They stop being so when the host
/// sets a profile that shows other commands while the window is open.
fn lists(ctx: &egui::Context, ids: &[String], shown: &dyn Fn(&str) -> bool) -> bool {
    crate::commands::catalog::shared_catalog(crate::commands::mac_shortcuts(ctx), crate::commands::windows_shortcuts(ctx))
        .map_or(ids.is_empty(), |c| shown_defs(c.defs(), shown).map(|def| &def.command.id).eq(ids))
}

/// `def` as the window shows it: labelled as the menus label it, under its menu bar path.
fn localized(def: &CommandDef) -> CommandDef {
    let mut def = def.clone();
    let english = std::mem::take(&mut def.label);
    def.label = crate::i18n::menu_label(&def.command.id, &english);
    if def.paths.is_empty()
        && let Some(menu) = crate::menus::menu_path(&def.command.id)
    {
        def.paths.push(menu.iter().map(|title| (*title).to_owned()).chain([english.clone()]).collect());
    }
    if def.label != english {
        def.aliases.push(english);
    }
    def
}

/// The keys the document view handles itself, which no catalog command binds; free-pdf-sdk: each with the feature it
/// serves, shown while the profile keeps that feature.
fn fixed_rows(ctx: &egui::Context, profile: &crate::profile::UiProfile) -> Vec<FixedRow> {
    use crate::features::Feature as F;
    let mac = crate::commands::mac_shortcuts(ctx);
    let key = |s: pdfcraft_engine::commands::Shortcut| crate::commands::shortcut_text(s, mac);
    let pair = |a, b| format!("{} / {}", key(a), key(b));
    // Key names, translated where a catalog has them (not scanned as UI literals).
    let named = |k: &str| tl!(k).to_string();
    let scroll =
        crate::i18n::fmt(tl!("Zoom in / out (also pinch or {key}-scroll)"), &[("key", pdfcraft_engine::commands::Shortcut::command_name(mac))]);
    let first_last = format!("{} / {}, {}", crate::i18n::key_name("Home"), crate::i18n::key_name("End"), pair(FIRST_PAGE, LAST_PAGE));
    let group = tl!("Document view");
    // PLAN: `.chord(Trigger)` where a catalog binding could clash needs the engine `Shortcut` to `Trigger` conversion (pdf-chrome-w9's catalog)
    [
        (pair(FIND_NEXT, FIND_PREV), tl!("Next / previous match").to_string(), F::Search),
        (key(COPY), tl!("Copy selected text").to_string(), F::Copy),
        (named("Double-click"), tl!("Select a word").to_string(), F::Viewer),
        (crate::i18n::key_name("Esc").to_string(), tl!("Clear selection / close find").to_string(), F::Viewer),
        (key(ACTUAL_SIZE), tl!("Actual size").to_string(), F::Viewer),
        (key(PAGE_LEVEL), tl!("Zoom to page level").to_string(), F::Viewer),
        (key(FIT_WIDTH), tl!("Fit to width").to_string(), F::Viewer),
        (pair(ZOOM_IN, ZOOM_OUT), scroll, F::Viewer),
        (pair(ROTATE_CW, ROTATE_CCW), tl!("Rotate view").to_string(), F::Viewer),
        (first_last, tl!("First / last page").to_string(), F::Viewer),
        (format!("← / →, {}", pair(PAGE_PREV, PAGE_NEXT)), tl!("Previous / next page").to_string(), F::Viewer),
        (named("V"), tl!("Select (V)").to_string(), F::Viewer),
        (named("H / Space (hold)"), tl!("Hand (H)").to_string(), F::Viewer),
        (crate::i18n::key_name("Delete").to_string(), tl!("Delete selected pages (Organize)").to_string(), F::Pages),
        (key(SELECT_ALL), tl!("Select all pages (Organize)").to_string(), F::Pages),
    ]
    .into_iter()
    .filter(|(_, _, feature)| profile.allows_feature(*feature))
    .map(|(keys, label, _)| FixedRow::new(group, label, keys))
    .collect()
}

impl PdfCraftApp {
    /// Opens the shortcuts window (Help ▸ Keyboard shortcuts, `help.shortcuts`). `ctx` words the fixed rows' keys.
    // PLAN: the sheet gives `open_shortcuts()`; the fixed rows' key names need the context, so callers pass it (pdf-hub-w3, pdf-chrome-w10)
    pub(crate) fn open_shortcuts(&mut self, ctx: &egui::Context) {
        let mut options = Options::default();
        options.editable = false;
        options.fixed = fixed_rows(ctx, &self.profile);
        // The catalog the keys run on, in the app scope; the page view's own keys are the fixed rows.
        // free-pdf-sdk: the commands the profile shows, kept by id too, so the window sees when a new profile shows others.
        let shown = |id: &str| self.shows_command(id);
        let (keymap, ids) = (keymap(ctx, &shown), listed_ids(ctx, &shown));
        self.shortcuts = Some(ShortcutsSession { state: DialogState::new(), keymap, options, language: crate::i18n::current().code(), ids });
    }

    /// Shows the shortcuts window for one pass; closing it drops the session.
    pub(crate) fn show_shortcuts(&mut self, ui: &mut egui::Ui) {
        // The interface language changed while the window is open: list the labels in the new one.
        let relabel = self.shortcuts.as_ref().is_some_and(|session| session.language != crate::i18n::current().code());
        // free-pdf-sdk: or the profile shows other commands now (the host set another one): list those.
        let shown = |id: &str| self.shows_command(id);
        let relist = self.shortcuts.as_ref().is_some_and(|session| !lists(ui.ctx(), &session.ids, &shown));
        let relisted = (relabel || relist).then(|| (keymap(ui.ctx(), &shown), listed_ids(ui.ctx(), &shown)));
        let Some(session) = self.shortcuts.as_mut() else {
            return;
        };
        let ShortcutsSession { state, keymap: listed, options, language, ids } = session;
        // free-pdf-sdk: the fixed rows follow the profile too (a language change alone relabels them, as before).
        let fixed = fixed_rows(ui.ctx(), &self.profile);
        let refixed = !relabel && options.fixed != fixed;
        options.fixed = fixed;
        if let Some((relisted, now)) = relisted {
            *listed = relisted;
            *language = crate::i18n::current().code();
            // free-pdf-sdk: the ids follow the list.
            *ids = now;
        }
        // free-pdf-sdk: the dialog keeps the rows and Show entries it built from the old commands and fixed rows (its
        // row cache is not keyed on them), so a change of either starts it afresh, its search cleared.
        if relist || refixed {
            *state = DialogState::new();
        }
        ShortcutsDialog::new(listed).options(options).show(ui, state);
        if !state.is_open() {
            self.shortcuts = None;
        }
    }
}
