//! The top slot: the menus, the mode strip, the document buttons and the command search.

use std::borrow::Cow;

use craft::behavior::{DisplayOrder, IconId, ItemSource, SelectionChange};
use craft::keymap::CommandRef;
use craft::ui::bars::{Bar, BarKind};
use craft::ui::buttons::{CommandSearch, IconButton};
use craft::ui::contract::{Bind, CollectionEvent, Pad, Props as _, Show as _, ShowCollection as _, ShowContainer as _};
use craft::ui::layout_components::Row;
use craft::ui::menu::{HelpEntry, SearchIndex, SearchWords, Synonyms};
use craft::ui::patterns::panels::CommandPalette;
use craft::ui::runtime::env::Env;
use craft::ui::tabs::{Tab, TabKind, TabStrip};

use pdfcraft_engine::catalog::{Availability, TOOL_GROUPS};

use crate::profile::parts;
use crate::{Mode, PdfCraftApp};

/// The modes the strip offers. Read is a View command, not a tab.
const MODES: [(Mode, &str); 4] = [(Mode::AllTools, "All tools"), (Mode::Edit, "Edit"), (Mode::Convert, "Convert"), (Mode::Sign, "E-Sign")];

/// The mode labels the profile shows, keyed by their position in [`MODES`] (free-pdf-sdk: a workspace whose tool
/// group the profile hides has no tab).
struct ModeTabs(Vec<usize>);

impl DisplayOrder<usize> for ModeTabs {
    fn len(&self) -> usize {
        self.0.len()
    }

    fn key(&self, at: usize) -> usize {
        self.0.get(at).copied().unwrap_or(usize::MAX)
    }

    fn index_of(&self, key: &usize) -> Option<usize> {
        self.0.iter().position(|shown| shown == key)
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.0.get(at).and_then(|key| MODES.get(*key)).map(|(_, label)| Cow::Borrowed(tl!(*label)))
    }
}

impl ItemSource<usize> for ModeTabs {}

/// Draw the menus, the mode strip and the buttons after it, then the command palette over them.
pub(super) fn show(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let hidden = app.hidden_interface();
    // The menus, unless the native macOS menu bar has them, the document hides them or the profile does.
    let menus = app.native_menu.is_none() && !hidden.menubar && !app.profile.hides(parts::MENU);
    // A view-only profile keeps the Read workspace: no other workspace to switch to.
    let show_modes = !app.profile.read_only && !app.profile.hides(parts::MODE_TABS);
    // A profile that refuses printing, saving or the document's properties has no button for it.
    let (may_print, may_save) = (app.profile.allows_id("print.dialog"), app.profile.allows_id("file.save"));
    let may_inspect = app.shows_command("file.properties");
    // The search box and its palette are the profile's to hide.
    let search = app.shows_command("view.palette");
    Row::new().fill().show(ui, |ui, _| {
        if menus {
            // The mode bar insets its controls by the control pad. Give the menu titles the same inset.
            Row::new().pad(Pad::Control).show(ui, |ui, _| app.menu_bar_ui(ui));
        }
        // Production replaces the search field with its icon when the field cannot keep its minimum width.
        let compact_search = ui.available_width() < 140.0 + 116.0;
        // Below room for the current mode, the search icon and the three document buttons, the buttons give way
        // (their commands stay in the menus and on their shortcuts) so the search never lands on the strip.
        let document_buttons = ui.available_width() >= 200.0;
        // A tab shows its tools panel. With the panel closed, no tab is selected, so the
        // framework can select the same workspace again by pointer, keyboard, or accessibility.
        let shown = MODES.iter().position(|(mode, _)| app.left_open() && *mode == app.mode);
        let tabs = ModeTabs(
            MODES.iter().enumerate().filter(|(_, (mode, _))| mode.tool_group().is_none_or(|id| app.shows_tool_group(id))).map(|(at, _)| at).collect(),
        );
        Bar::new(tl!("Modes"), BarKind::Tool)
            .trailing(|ui, _| {
                if hidden.toolbar {
                    return;
                }
                if search && compact_search {
                    IconButton::command(IconId::new("search"), "view.palette").label(tl!("Find tools and commands")).show(ui);
                } else if search {
                    CommandSearch::new("view.palette", tl!("Find tools and commands")).show(ui);
                }
                // Production puts the search first and the document buttons at the right edge.
                if document_buttons {
                    if may_inspect {
                        IconButton::command(IconId::new("info"), "file.properties").show(ui);
                    }
                    if may_save {
                        IconButton::command(IconId::new("save"), "file.save").show(ui);
                    }
                    if may_print {
                        IconButton::command(IconId::new("printer"), "print.dialog").show(ui);
                    }
                }
            })
            .show(ui, |ui, _| {
                if hidden.toolbar || !show_modes {
                    return;
                }
                // The bar lays its parts out along an unbounded row, so the strip takes its natural length (16.3).
                // With no menus before it the strip starts at the window edge: give it the panel inset.
                if !menus {
                    ui.add_space(Env::of(ui).tokens.space.pad.regular);
                }
                let strip = TabStrip::new(tl!("Modes")).kind(TabKind::Text).natural_height(true);
                let strip = match shown {
                    Some(at) => strip.shown(at),
                    None => strip,
                };
                let out =
                    strip.show_items(ui, &tabs, &mut |key, _| Tab::new(tl!(MODES[*key % MODES.len()].1)).text_role(craft::theme::TypeRole::Label));
                for event in out.response.events {
                    if let CollectionEvent::Selection { change: SelectionChange::Set(keys), .. } = event
                        && let Some((mode, _)) = keys.last().and_then(|at| MODES.get(*at))
                    {
                        app.switch_mode(ui.ctx(), *mode, true);
                    }
                }
            });
    });
    if app.palette_open && search {
        let ctx = ui.ctx().clone();
        let entries = palette_entries(app, &ctx);
        let env = Env::of(ui);
        let view = env.view();
        let index = SearchIndex::new(&view, &entries, &Synonyms::of(&view.words::<SearchWords>()));
        CommandPalette::new(tl!("Find tools and commands"), &entries, &index, Bind::bound(&mut app.palette_open)).show(ui);
    }
}

/// What the palette searches: the menus' commands, each ready tool group, and the catalogue items
/// that are not commands of their own.
fn palette_entries(app: &PdfCraftApp, ctx: &egui::Context) -> Vec<HelpEntry> {
    let mut entries = app.menu_bar(ctx).help_entries(crate::menus::shell_target(ctx), &crate::menus::layout_options());
    // The menus' commands are the ones the profile allows (`menu_bar`); a hidden tool group and a hidden item are left
    // out too.
    for group in TOOL_GROUPS.iter().filter(|group| app.shows_tool_group(group.id)) {
        if group.availability == Availability::Ready {
            let select = CommandRef::with_params("tool.group", serde_json::json!({ "group": group.id }));
            entries.push(HelpEntry::new(select, tl!(group.label)).with_path([tl!("Tool")]));
        }
        for section in group.sections {
            for item in section.items {
                if item.availability == Availability::Ready
                    && pdfcraft_engine::commands::command(item.command).is_none()
                    && app.profile.allows_id(item.command)
                    && app.profile.shows_item(item)
                {
                    entries.push(HelpEntry::new(item.command, tl!(item.label)).with_path([tl!(group.label)]));
                }
            }
        }
    }
    entries
}
