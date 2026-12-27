use super::{DocId, LeftPanel, Mode, PdfCraftApp, QuickTool, RightPanel, edit_text_ui};
// free-pdf-sdk: the profile's gates.
use crate::{features, profile};

impl PdfCraftApp {
    /// Run a catalogue command. Commands that aren't implemented yet say which milestone ships them.
    pub fn run_command(&mut self, ctx: &egui::Context, command: &str) {
        if let Some(spec) = pdfcraft_engine::commands::command(command) {
            use pdfcraft_engine::commands::Needs;
            // A tool that needs a document, chosen with none open, asks for the file and then
            // runs on it, instead of only saying to open one first.
            let needs_document = !matches!(spec.needs, Needs::Nothing | Needs::Undo | Needs::Redo);
            let is_tool = pdfcraft_engine::catalog::TOOL_GROUPS
                .iter()
                .flat_map(|g| g.sections.iter().flat_map(|s| s.items.iter()))
                .any(|i| i.command == spec.id);
            // free-pdf-sdk: only where the profile lets files open (File ▸ Open); otherwise the command says to open a
            // document first, as it does from anywhere else.
            if self.active.is_none() && needs_document && is_tool && !self.command_enabled(spec) && self.profile.allows_id("file.open") {
                self.open_then_run(spec);
                return;
            }
            self.execute(ctx, command);
            return;
        }
        // Not implemented yet: say which milestone ships it.
        let when = pdfcraft_engine::catalog::TOOL_GROUPS
            .iter()
            .flat_map(|g| g.sections.iter().flat_map(|s| s.items.iter()))
            .find(|i| i.command == command)
            .map(|i| match i.availability {
                pdfcraft_engine::catalog::Availability::Planned(m) => crate::i18n::fmt(tl!("ships in milestone {m}"), &[("m", m)]),
                pdfcraft_engine::catalog::Availability::Provider => tl!("needs an AI provider (off by default)").to_string(),
                pdfcraft_engine::catalog::Availability::Ready => tl!("is available").to_string(),
            })
            .unwrap_or_else(|| tl!("is not available yet").to_string());
        self.notify_fmt("`{command}` {when}", &[("command", command), ("when", &when)]);
    }

    /// Ask for a file to open, then run `spec` on it once it is open (or unlocked). Nothing runs
    /// when the picker is cancelled or the file doesn't open.
    fn open_then_run(&mut self, spec: &'static pdfcraft_engine::commands::CommandSpec) {
        self.startup_superseded = true;
        let request = craft::host::PickRequest::open("open").title(tl!(spec.label).trim_end_matches('…'));
        let command = spec.id;
        // free-pdf-sdk: the file opens only while the profile still lets files open (File ▸ Open).
        self.next_pick_for("file.open");
        self.pick_file(request, None, move |app, ctx, picked| app.open_picked_then(ctx, picked, command));
    }

    pub(crate) fn reveal_tools(&mut self) {
        self.set_left_open(true);
    }

    /// Uses `profile` from now on and puts down what it no longer allows: an armed tool, an open
    /// panel or dialog. Hosts set the profile this way rather than assigning the field.
    pub fn set_profile(&mut self, profile: crate::profile::UiProfile) {
        self.profile = profile;
        self.enforce_profile(None);
    }

    /// Puts down what the profile doesn't allow (after it changed; checked every frame too): an
    /// armed tool, an open panel, tool group, workspace or dialog, the find bar, the page grid,
    /// form preparation, the Combine files tab and documents' scripts. An editing tool (its open
    /// paragraph is applied), the workspace and the Combine files tab wait for a frame's `ctx`; a
    /// host setting the profile has none.
    pub(crate) fn enforce_profile(&mut self, ctx: Option<&egui::Context>) {
        if self.right().is_some_and(|p| !self.profile.shows_panel(p)) {
            self.choose_right_panel(None);
        }
        if self.quick_tool.command().is_some_and(|id| !self.profile.allows_id(id)) {
            if !matches!(self.quick_tool, QuickTool::EditText | QuickTool::AddText) {
                self.quick_tool = QuickTool::Select;
            } else if let Some(ctx) = ctx {
                self.put_down_edit_text(ctx);
            }
        }
        // free-pdf-sdk: the page's own paragraphs are Edit text & images'. One still open when the profile stops offering
        // that tool (under Add text, or with the Edit panel open) is applied and closed, as putting the tool down does:
        // left open, its page would show the paragraph's text removed and no editor over it.
        if let Some(ctx) = ctx
            && !crate::panels::offers(&self.profile, "edit.edit_text")
            && let Some(ed) = self.active.and_then(|i| self.views.get_mut(i)).and_then(|v| v.session.line_editor.take())
            && let Some(edit) = edit_text_ui::finished_edit(ed)
        {
            self.apply_edit(ctx, edit);
        }
        // free-pdf-sdk: a text box holding characters the standard fonts can't draw can't be applied. Once the profile
        // hides both tools that edit added text, Edit text & images and Add text, while it still allows editing
        // content, nothing is left to correct it with: it is dropped, in every tab, with the notice a refused edit
        // gives. Kept on the page, it took typing the profile refuses and applied that typing once the characters were
        // gone; out of sight, it held Save and Undo back.
        if self.profile.allows_feature(features::Feature::EditContent)
            && !crate::panels::offers(&self.profile, "edit.edit_text")
            && !crate::panels::offers(&self.profile, "edit.text")
            && self.views.iter().any(|v| v.session.content.blocked().is_some())
        {
            for view in &mut self.views {
                if view.session.content.blocked().is_some() {
                    view.session.content.draft = None;
                }
            }
            self.notify(tl!("Not allowed"));
        }
        // free-pdf-sdk: added text is the work of Edit text & images and of Add text. A text box still open when the
        // profile hides both is applied and closed, as clicking away applies it: the page no longer shows it or takes
        // its typing (text it retypes shows as removed), yet Save and Undo would still apply it. A box open while the
        // profile refuses editing content at all stays as it was.
        if let Some(ctx) = ctx
            && self.profile.allows_feature(features::Feature::EditContent)
            && !crate::panels::offers(&self.profile, "edit.edit_text")
            && !crate::panels::offers(&self.profile, "edit.text")
            && let Some(view) = self.active.and_then(|i| self.views.get_mut(i))
            && view.session.content.draft.is_some()
            && let Some(added) = self.session.get(view.id).map(|d| d.added().to_vec())
            && let Some(edit) = view.session.content.finish_draft(&added)
        {
            self.apply_edit(ctx, edit);
        }
        if let LeftPanel::Tool(id) = self.left
            && !self.shows_tool_group(id)
        {
            self.left = LeftPanel::AllTools;
        }
        if self.form_preview && !self.profile.allows_feature(features::Feature::FormDesign) {
            self.form_preview = false;
        }
        self.close_refused_dialogs();
        // Document Properties shows the tabs and rows the profile allows: a change builds it again, on a tab it still
        // allows. Without a frame's `ctx` (a host setting the profile) the dialog host does it before it draws.
        if let Some(ctx) = ctx {
            self.follow_profile_in_properties(ctx);
        }
        // A workspace whose tool group the profile hides gives way to All tools; leaving it puts its tool down, so
        // that waits for a frame's `ctx` too.
        if let Some(ctx) = ctx
            && !self.allows_mode(self.mode)
        {
            self.switch_mode(ctx, Mode::AllTools, false);
        }
        // Without JavaScript, documents' scripts (open actions, calculations) don't run at all;
        // the user's preference comes back with the feature.
        if !self.profile.allows_feature(features::Feature::JavaScript) {
            if self.js_held.is_none() {
                self.js_held = Some(self.session.javascript());
                self.session.set_javascript(false);
            }
        } else if let Some(on) = self.js_held.take() {
            self.session.set_javascript(on);
        }
        // A script adds or shows a page from a template only while the profile allows page changes, as every other way
        // to add, show or remove pages needs them.
        self.session.set_script_pages(self.profile.allows_feature(features::Feature::Pages));
        let (find, organize) = (self.profile.allows_id("edit.find"), self.shows_command("page.organize"));
        for view in &mut self.views {
            if !find {
                view.find = None;
            }
            if !organize {
                view.organize = false;
            }
            // free-pdf-sdk: copied comments hanging on the pointer are let go, as Escape lets them go, once the profile
            // refuses pasting them (the command, or the feature of a kind they hold): their next click would paste them.
            if view.session.comments.paste.as_ref().is_some_and(|p| {
                !self.profile.allows_id("comment.paste") || p.kinds.is_some_and(|kinds| kinds.iter().any(|f| !self.profile.allows_feature(f)))
            }) {
                view.session.comments.paste = None;
            }
        }
        if self.palette_open && !self.shows_command("view.palette") {
            self.palette_open = false;
        }
        // The expanded All tools view is put away with its command (`tools.expand`), as the palette is.
        if self.all_tools_full && !self.shows_command("tools.expand") {
            self.all_tools_full = false;
        }
        if let Some(ctx) = ctx
            && self.combine_tab.open
            && !self.profile.allows_id("page.combine")
        {
            self.close_combine_tab(ctx);
        }
    }

    /// Closes the dialogs and windows over the document that serve only commands the profile
    /// refuses. A command's own question before it acts (Revert's, say) is one of them, since its
    /// Proceed runs the command. A dialog that answers what its opener started (an alert, a
    /// comment's properties, recovery) is not listed: it is gated where it opens. A document's
    /// request that waits for an answer (a link to open, Full Screen mode) goes once the profile
    /// refuses what it asks for.
    fn close_refused_dialogs(&mut self) {
        use craft::ui::dialog::StackDialog as _;
        // Rename (of a tab's file) answers to no command: it needs the app feature, as the tab menu's Rename… row does.
        self.close_refused_rename();
        let refused = |commands: &[&str]| !commands.is_empty() && !commands.iter().any(|id| self.profile.allows_id(id));
        let typed = [
            (self.dialogs.get::<crate::dialogs::protect::ProtectDialog>().map(|d| d.id()), &["protect.password"][..]),
            (self.dialogs.get::<crate::dialogs::standards_ui::PdfaDialog>().map(|d| d.id()), &["standards.pdfa"]),
            (self.dialogs.get::<crate::dialogs::word_count_ui::WordCountDialog>().map(|d| d.id()), &["file.word_count"]),
            (self.dialogs.get::<crate::field_table_ui::FieldTableDialog>().map(|d| d.id()), &["form.add.text_table"]),
            (self.dialogs.get::<crate::prepare::dialog::FieldPropsDialog>().map(|d| d.id()), &["form.field.properties"]),
            (self.dialogs.get::<crate::bulk_fields::SharedFieldPropsDialog>().map(|d| d.id()), &["form.field.properties"]),
            (self.dialogs.get::<crate::actions_ui::ActionWizardDialog>().map(|d| d.id()), &["actions.wizard"]),
            (self.dialogs.get::<crate::actions_ui::ActionEditorDialog>().map(|d| d.id()), &["actions.wizard"]),
            (self.dialogs.get::<craft::review::ui::signature::SignaturePadDialog>().map(|d| d.id()), SIGNATURE_COMMANDS),
            (self.dialogs.get::<craft::ui::patterns::form_dialogs::HostedAbout>().map(|d| d.id()), &["help.about"]),
            (self.dialogs.get::<craft::print::ui::HostedPrint>().map(|d| d.id()), &["print.dialog"]),
            // A command's own question closes with the command, since its Proceed runs it (`prompts_pass`).
            (self.prompts.revert, &["file.revert"]),
            (self.prompts.apply_redactions, &["redact.apply"]),
            (self.prompts.sanitize, &["redact.sanitize"]),
            (self.prompts.delete_pages, &["page.delete"]),
        ];
        let keyed = self.dialogs.open_dialogs().into_iter().filter_map(|d| Some((d.id, keyed_dialog_commands(d.key.as_deref()?))));
        let close: Vec<_> =
            typed.into_iter().filter_map(|(id, commands)| Some((id?, commands))).chain(keyed).filter(|(_, c)| refused(c)).map(|(id, _)| id).collect();
        for id in close {
            self.dialogs.close_by_id(id);
        }
        if self.preferences.is_some() && refused(&["app.preferences"]) {
            self.preferences = None;
        }
        if self.shortcuts.is_some() && refused(&["help.shortcuts"]) {
            self.shortcuts = None;
        }
        if self.redact_props.is_some() && refused(&["redact.properties"]) {
            self.redact_props = None;
        }
        if self.redact_search_open && refused(&["redact.search"]) {
            self.redact_search_open = false;
        }
        // Remove hidden information is its own command's window: Sanitize asks a question of its own (above).
        if self.hidden_draft.is_some() && refused(&["protect.remove_hidden"]) {
            self.hidden_draft = None;
        }
        // Signing and certifying are separate commands: the one the draft is for must be allowed.
        if self.sign_draft.as_ref().is_some_and(|d| refused(&[if d.certify.is_some() { "sign.certify" } else { "sign.digital" }])) {
            self.sign_draft = None;
        }
        if self.cert_viewer.is_some() && refused(&["sign.panel"]) {
            self.cert_viewer = None;
        }
        let script = match self.js_dialog {
            Some(crate::js_dialogs::JsDialog::Console) => &["tools.js_console"][..],
            Some(_) => &["tools.document_js"],
            None => &[],
        };
        if refused(script) {
            self.js_dialog = None;
        }
        // Create Custom Stamp adds to the library: the stamp command and the custom stamps part.
        if let Some(id) = self.stamp_dialog.as_ref().map(|d| d.id)
            && !self.manages_custom_stamps()
        {
            self.dialogs.close_by_id(id);
            self.stamp_dialog = None;
        }
        // A document's request that waits for an answer goes once the profile refuses what it asks for, as a new
        // request is refused then (`request_document_url`, `follow_link`, `finish_open`): its question closes, and an
        // answer given before the change does nothing (`resolve_pending_link` and `resolve_pending_remote_link` find no
        // link, and `prompts_pass` enters no full screen).
        if self.profile.external_links == Some(false) {
            self.pending_link = None;
            if let Some(id) = self.prompts.link {
                self.dialogs.close_by_id(id);
            }
        }
        if !self.profile.allows_feature(features::Feature::App) || !self.profile.allows_id("file.open") {
            self.pending_remote_link = None;
            if let Some(id) = self.prompts.remote_link {
                self.dialogs.close_by_id(id);
            }
        }
        if let Some((id, _)) = self.prompts.full_screen
            && !self.profile.allows_id("view.full_screen")
        {
            self.dialogs.close_by_id(id);
        }
    }

    /// Whether a command shows and runs in this profile: [`profile::UiProfile::allows_id`], and
    /// what only the app knows. Read mode can't be left in a view-only profile, the palette
    /// belongs to the search box, and the page grid is for changing pages.
    pub(crate) fn shows_command(&self, id: &str) -> bool {
        // Cut, Paste and Delete act on what is selected (pages, objects, comments): they show as their menu items do.
        if matches!(id, crate::menus::CUT | crate::menus::PASTE | crate::menus::DELETE) {
            return self.menu_allows(id);
        }
        // A side panel's own command goes with its panel (`panel:<name>` and the feature the panel serves).
        if let Some(panel) = crate::menus::panel(&craft::menu::CommandRef::new(id)) {
            return self.profile.allows_id(id) && self.profile.shows_panel(panel);
        }
        self.profile.allows_id(id)
            && match id {
                "view.read_mode" => !self.profile.read_only,
                "view.palette" => self.profile.shows_part(profile::parts::SEARCH),
                "page.organize" => self.profile.allows_feature(features::Feature::Pages),
                "ui.dock.reset" => !self.profile.lock_layout,
                // The navigation rail's side and where its controls sit are part of the layout a locked profile keeps.
                "view.rail.left" | "view.rail.right" | "view.rail.top" | "view.rail.in_rail" => !self.profile.lock_layout,
                "view.tools_pane" => self.profile.shows_part(profile::parts::TOOLS_PANEL),
                _ => true,
            }
    }

    /// Whether the workspace shows: one with a tool group of its own (Edit, Convert, E-Sign)
    /// needs that group shown.
    pub(crate) fn allows_mode(&self, mode: Mode) -> bool {
        mode.tool_group().is_none_or(|id| self.shows_tool_group(id))
    }

    /// Whether the tool group `id` shows: [`profile::UiProfile::shows_group`], and the feature the
    /// group serves is on (a group can keep entries that only copy, such as Extract pages, after
    /// its feature is gone): the same test as the All tools list ([`crate::panels::group_shown`]).
    pub(crate) fn shows_tool_group(&self, id: &str) -> bool {
        pdfcraft_engine::catalog::group(id).is_some_and(|g| crate::panels::group_shown(&self.profile, g))
    }

    /// Enter a tool from the catalogue, Home, palette or control channel. Organize is a
    /// workspace, so opening its panel also opens the page grid (without toggling it off).
    /// False when the profile doesn't show the group.
    pub(crate) fn select_tool(&mut self, ctx: &egui::Context, id: &'static str) -> bool {
        if !self.shows_tool_group(id) {
            return false;
        }
        // The tool's panel shows, not the expanded All tools view over it.
        self.all_tools_full = false;
        // Edit a PDF turns on Edit text & images at once, as the Edit tab does (`enter_mode`), so
        // the page is editable without a second click. Leaving it for another tool from All tools
        // puts editing down again; under the Edit tab the workspace keeps it, as before. Read mode
        // hides the quick toolbar and keeps every tool down (`enter_mode`), so the control
        // channel's `tool edit` there leaves editing off.
        if id == "edit" {
            if self.mode != Mode::Read {
                self.quick_tool = QuickTool::EditText;
            }
        } else if self.mode != Mode::Edit
            && self.left == LeftPanel::Tool("edit")
            && matches!(self.quick_tool, QuickTool::EditText | QuickTool::AddText)
        {
            self.put_down_edit_text(ctx);
        }
        self.left = LeftPanel::Tool(id);
        self.reveal_tools();
        let organize = id == "organize" && self.shows_command("page.organize");
        if let Some(view) = self.active.and_then(|i| self.views.get_mut(i)) {
            if organize {
                view.open_organize();
            } else {
                view.organize = false;
            }
        }
        true
    }

    /// Select the workspace and its matching tool panel, just like the mode bar. The tool goes
    /// with the workspace as [`Self::enter_mode`] sets it.
    pub(crate) fn select_mode(&mut self, ctx: &egui::Context, mode: Mode) {
        // A workspace whose tool group the profile hides is All tools.
        let mode = if self.allows_mode(mode) { mode } else { Mode::AllTools };
        self.enter_mode(ctx, mode);
        self.reveal_tools();
        if let Some(view) = self.active.and_then(|i| self.views.get_mut(i)) {
            view.organize = false;
        }
        self.left = match mode.tool_group() {
            Some(id) if self.shows_tool_group(id) => LeftPanel::Tool(id),
            _ => LeftPanel::AllTools,
        };
    }

    /// Changes the workspace and the tool that goes with it. The mode bar (through
    /// [`Self::select_mode`]), the Read mode command and the tool panels' back arrows all come
    /// here, so they leave Edit alike. Edit turns on Edit text & images at once, as Acrobat does:
    /// every paragraph and image on the page gets its box and is editable with one click. Leaving
    /// Edit puts the editing tools down again and applies a paragraph still open in the editor.
    pub(crate) fn enter_mode(&mut self, ctx: &egui::Context, mode: Mode) {
        self.mode = mode;
        // Another workspace puts the expanded All tools view away.
        if mode != Mode::AllTools {
            self.all_tools_full = false;
        }
        if mode == Mode::Edit && self.profile.allows_id("edit.edit_text") {
            self.quick_tool = QuickTool::EditText;
        } else if matches!(self.quick_tool, QuickTool::EditText | QuickTool::AddText) {
            self.put_down_edit_text(ctx);
        }
        // Read mode hides the quick toolbar, so no other tool may stay active there. Opening a
        // document with Read as the default mode comes here without `switch_mode`.
        if mode == Mode::Read {
            self.quick_tool = QuickTool::Select;
        }
    }

    /// Fill the workspace with the expanded All tools view, entering All tools the way the mode
    /// bar does: leaving Read restores its right panel and leaving Edit puts the editing tool down.
    pub(crate) fn expand_all_tools(&mut self, ctx: &egui::Context) {
        if self.mode != Mode::AllTools {
            self.switch_mode(ctx, Mode::AllTools, true);
        }
        self.all_tools_full = true;
        self.all_tools_tab = self.shown_tab();
    }

    /// The tab at the front: the active document, or else whether Combine files shows over Home.
    pub(super) fn shown_tab(&self) -> (Option<DocId>, bool) {
        (self.active.and_then(|i| self.views.get(i)).map(|v| v.id), self.combine_showing())
    }

    /// Back to the Select tool from an editing tool. A paragraph still open in the editor is
    /// applied, as clicking away from it does; left open, its page would keep showing the
    /// paragraph's text removed with no editor over it.
    pub(crate) fn put_down_edit_text(&mut self, ctx: &egui::Context) {
        self.quick_tool = QuickTool::Select;
        if let Some(ed) = self.active.and_then(|i| self.views.get_mut(i)).and_then(|v| v.session.line_editor.take())
            && let Some(edit) = edit_text_ui::finished_edit(ed)
        {
            self.apply_edit(ctx, edit);
        }
    }

    /// Applies the text box open on the page (added text, a paragraph in the editor) once Add
    /// text or Edit text is put down, however that happened: a toolbar button, a key, a menu, a
    /// command. Left open, the document stayed unmodified, with no undo step, until a click on
    /// the page or a save applied it. Text that can't be applied keeps its tool up, so it stays
    /// shown, as Undo leaves it. Read mode keeps every tool down (`enter_mode`), so there the
    /// text and its warning are kept without the tool.
    pub(crate) fn apply_text_of_put_down_tool(&mut self, ctx: &egui::Context) {
        let up = matches!(self.quick_tool, QuickTool::EditText | QuickTool::AddText).then_some(self.quick_tool);
        let Some(was) = std::mem::replace(&mut self.text_tool_up, up) else { return };
        if up.is_some() {
            return;
        }
        let Some((i, id)) = self.active_ids() else { return };
        if !self.close_text_editors(ctx, i, id) && self.mode != Mode::Read {
            self.quick_tool = was;
            self.text_tool_up = Some(was);
        }
    }

    /// Switches workspace because the user chose to (mode bar, Read mode command). Entering Read
    /// mode closes the right panel, as Acrobat's Read mode hides its panes, and leaving it reopens
    /// that panel. The rail stays in Read mode, and its buttons open panels there too (#932).
    /// Read mode hides the quick toolbar, so entering it also puts the current tool down.
    pub(crate) fn switch_mode(&mut self, ctx: &egui::Context, mode: Mode, select_tools: bool) {
        let mode = if self.allows_mode(mode) { mode } else { Mode::AllTools };
        let was_read = self.mode == Mode::Read;
        if select_tools {
            self.select_mode(ctx, mode);
        } else {
            self.enter_mode(ctx, mode);
        }
        if mode == Mode::Read && !was_read {
            self.right_before_read = self.right();
            self.set_right(None);
            // An editing tool is put down so its open paragraph is applied, as `select_mode` does.
            if matches!(self.quick_tool, QuickTool::EditText | QuickTool::AddText) {
                self.put_down_edit_text(ctx);
            } else {
                self.quick_tool = QuickTool::Select;
            }
        } else if mode != Mode::Read && was_read {
            let before = self.right_before_read.take();
            if self.right().is_none() {
                self.set_right(before);
            }
        }
    }

    /// Opens a right panel, or closes it with `None`, because the user chose to. Closing Comments
    /// keeps comment tools from reopening it; opening it again lets them (#225). A choice made in
    /// Read mode replaces the pane saved on the way in, so leaving Read mode doesn't undo it.
    pub fn choose_right_panel(&mut self, panel: Option<RightPanel>) {
        if panel.is_some_and(|p| !self.profile.shows_panel(p)) {
            return;
        }
        self.right_panel_chosen(self.right(), panel);
        self.set_right(panel);
        if let Some(panel) = panel {
            self.last_right = panel;
        }
    }

    /// What the user's choice of the right panel, from `before` to `panel`, is remembered as: here
    /// or in the dock (its tabs and Close button).
    pub(crate) fn right_panel_chosen(&mut self, before: Option<RightPanel>, panel: Option<RightPanel>) {
        if self.mode == Mode::Read {
            self.right_before_read = None;
        }
        if panel == Some(RightPanel::Comments) {
            self.comments_panel_closed = false;
        } else if panel.is_none() && before == Some(RightPanel::Comments) {
            self.comments_panel_closed = true;
        }
        if panel.is_some() {
            self.right_panel_closed = false;
        } else if before.is_some() {
            self.right_panel_closed = true;
        }
    }

    /// F4: closes the side panel, or reopens the one open last.
    pub(crate) fn toggle_side_panel(&mut self) {
        if self.right().is_some() {
            self.choose_right_panel(None);
            return;
        }
        let panel = self.side_panel_to_open();
        self.choose_right_panel(panel);
    }

    /// The side panel open last, or the first one the profile shows when it hides that one; `None` when it shows none.
    pub(crate) fn side_panel_to_open(&self) -> Option<RightPanel> {
        use RightPanel::*;
        std::iter::once(self.last_right)
            .chain([Comments, Bookmarks, Pages, Fields, Layers, Attachments, Signatures, Tags, Search])
            .find(|p| self.profile.shows_panel(*p))
    }
}

/// The commands that open Fill & Sign's signature pad.
const SIGNATURE_COMMANDS: &[&str] = &["sign.fill.signature", "sign.fill.initials", "sign.fill.signature.change", "sign.fill.initials.change"];

/// The commands that open the dialog with this key (`StackDialog::key`, a parameter dialog's
/// key); the profile must allow one of them. A key that names a command is that command's
/// dialog. Empty for a dialog that answers what its opener started.
fn keyed_dialog_commands(key: &str) -> &'static [&'static str] {
    match key {
        // One dialog with tabs, the space audit's included: it stays while either command is allowed and shows the
        // tabs of the commands allowed (free-pdf-sdk: `PropsTab::command`).
        crate::dialogs::properties::PROPERTIES_KEY => &["file.properties", "protect.properties"],
        "bookmarks-from-text-styles" => &["bookmark.from_text_styles"],
        "page-props" => &["page.properties"],
        "page.scale.shared" => &["page.scale"],
        "a11y.options" => &["a11y.check"],
        "marks.header_footer" => &["edit.header_footer"],
        "marks.watermark" => &["edit.watermark"],
        "marks.background" => &["edit.background"],
        "marks.printer_marks" => &["prepress.marks"],
        "compare" => &["doc.compare"],
        "optimize" | "optimize.audit" => &["optimize.advanced"],
        "space-audit" => &["file.properties", "optimize.advanced"],
        "enhance-scan" => &["ocr.enhance"],
        "form.duplicate_field" => &["form.field.properties"],
        "pin-tool" => &["app.preferences"],
        "linkProps" => &["edit.link"],
        _ => pdfcraft_engine::commands::command(key).map_or(&[], |spec| std::slice::from_ref(&spec.id)),
    }
}
