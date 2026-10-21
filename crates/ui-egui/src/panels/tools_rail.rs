//! free-pdf-sdk: the rail that brings back a closed Tools panel, or one Read mode hides, when the profile asks for it
//! ([`crate::profile::UiProfile::tools_rail`]). A host that hides the mode tabs, which otherwise bring the panel back,
//! leaves ways back that are easy to miss, such as the View menu and the command palette. The rail is a slot of the
//! window on the panel's side: its first button (Tools) reopens the panel as it was, leaving Read mode as its toggle
//! does, then one button per tool group the profile shows opens that group, its icon in the group's hue as in All tools.

use craft::behavior::IconId;
use craft::behavior::dock::DockEdge;
use craft::ui::buttons::IconButton;
use craft::ui::contract::{Props as _, Scroll, Show as _, ShowContainer as _};
use craft::ui::display::Divider;
use craft::ui::layout_components::Stack;
use craft::ui::primitives::IconSpec;

use super::side_panels::{self, PanelId};
use super::{TOOL_GROUPS, tools};
use crate::{Mode, PdfCraftApp};

/// Where the rail shows this pass: `Some(true)` at the end edge, `Some(false)` at the start edge, `None` for no rail.
pub(crate) fn side(app: &PdfCraftApp) -> Option<bool> {
    // A read-only profile keeps the app in Read mode, without tools to bring back.
    // Nor is there a Tools panel to bring back when the profile hides it (`ui:tools_panel`).
    let wanted = app.profile.tools_rail && !app.profile.read_only && app.profile.shows_part(crate::profile::parts::TOOLS_PANEL);
    // Beside a document, while the panel is closed or Read mode hides it. Full screen and a document that hides the
    // window's controls show neither the panel nor the rail.
    let hidden = !app.left_open() || app.mode == Mode::Read;
    let bare = app.full_screen_document() || app.hidden_interface().window_ui;
    (wanted && hidden && app.active.is_some() && !bare).then(|| on_end_edge(app))
}

/// Whether the Tools panel is docked at the end edge, or was beside a panel there when it closed: the side it comes
/// back on.
fn on_end_edge(app: &PdfCraftApp) -> bool {
    if app.left_open() {
        return side_panels::tools_on_right(app);
    }
    let anchor = app.dock.hidden().iter().find(|(panel, _)| *panel == PanelId::Tools).and_then(|(_, place)| place.anchor);
    anchor.and_then(|anchor| side_panels::edge_of(&app.dock, anchor)) == Some(DockEdge::End)
}

/// Draws the rail; a click brings the panel back on the next pass, in the rail's place.
pub(crate) fn show(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let toward_page = if on_end_edge(app) { "chevrons_left" } else { "chevrons_right" };
    let mut reopen = false;
    let mut group = None;
    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
        reopen = IconButton::new(IconId::new(toward_page)).label(tl!("Tools")).tooltip(tl!("Tools")).show(ui).clicked();
        Divider::horizontal().show(ui);
        Stack::new().fill().scroll(Scroll::vertical()).show(ui, |ui, _| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                for g in TOOL_GROUPS.iter().filter(|g| app.shows_tool_group(g.id)) {
                    let icon = IconSpec::svg(IconId::new(g.icon)).data_color(tools::data_hue(g));
                    if IconButton::new(icon).label(tl!(g.label)).tooltip(tl!(g.label)).show(ui).clicked() {
                        group = Some(g.id);
                    }
                }
            });
        });
    });
    if !reopen && group.is_none() {
        return;
    }
    let ctx = ui.ctx().clone();
    // Leave Read mode the way its own toggle does.
    if app.mode == Mode::Read {
        app.switch_mode(&ctx, Mode::AllTools, false);
    }
    match group {
        Some(id) => {
            app.select_tool(&ctx, id);
        }
        None => app.reveal_tools(),
    }
    ctx.request_repaint();
}
