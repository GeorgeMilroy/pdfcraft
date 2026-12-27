//! The view rail: the end slot's column of view controls (dock side, page display, rotation, fit, zoom, page
//! stepping, history and the page box) for the active document.

use craft::behavior::kurbo::Size;
use craft::behavior::{DockSide, IconId};
use craft::pages::PageDisplay;
use craft::theme::TypeRole;
use craft::ui::buttons::{IconButton, ToggleButton};
use craft::ui::contract::{Bind, Gap, PopupKind, Props as _, Scroll, Show as _, ShowContainer as _, Trigger};
use craft::ui::display::Text;
use craft::ui::layout_components::Stack;
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::runtime::{env::Env, focus};
use craft::ui::text::{TextField, ZoomField, ZoomScale};
use egui::Ui;

use crate::PdfCraftApp;

/// Shows the rail's view cluster in its column; nothing without an active document or a current page to view, and
/// nothing while the controls sit in the bar above the document (#5240).
pub(crate) fn show(app: &mut PdfCraftApp, ui: &mut Ui, max_height: f32) {
    // free-pdf-sdk: the profile may hide the rail (`ui:rail`).
    if !app.rail_controls_top && app.profile.shows_part(crate::profile::parts::RAIL) {
        // Keep the full width for the page and zoom fields when the controls overflow.
        Stack::new().gap(Gap::None).fill_width().room_height(max_height).scroll(Scroll::vertical().overlay()).show(ui, |ui, _| {
            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| controls(app, ui, false));
        });
    }
}

/// Shows the same controls in a row, for the bar above the document.
pub(crate) fn show_top(app: &mut PdfCraftApp, ui: &mut Ui) {
    // free-pdf-sdk: the profile may hide the view controls wherever they sit (`ui:rail`).
    if app.profile.shows_part(crate::profile::parts::RAIL) {
        controls(app, ui, true);
    }
}

fn controls(app: &mut PdfCraftApp, ui: &mut Ui, top: bool) {
    let Some((index, id)) = app.active_ids() else { return };
    let Some(doc) = app.session.get(id) else { return };
    let page_count = doc.info.pages.len();
    let labels: Vec<String> = doc.info.pages.iter().map(|p| p.label.clone()).collect();
    let rail_on_right = app.rail_side == DockSide::End;
    // free-pdf-sdk: the rail's page navigation and zoom controls as the profile shows them (`ui:rail_page_nav`,
    // `ui:rail_zoom`), the commands it allows, and no rail move in a locked layout.
    let (navigation, zoom_controls) =
        (app.profile.shows_part(crate::profile::parts::RAIL_PAGE_NAV), app.profile.shows_part(crate::profile::parts::RAIL_ZOOM));
    let shows = |id: &str| app.shows_command(id);
    let (previous_view, next_view) = (navigation && shows("view.previous_view"), navigation && shows("view.next_view"));
    let display_rows: Vec<&str> = DISPLAY_ROWS.into_iter().filter(|id| shows(id)).collect();
    // free-pdf-sdk: the fit toggle is a command of its own (`view.fit_toggle`), shown while the profile allows it.
    let fit_toggle = shows("view.fit_toggle");
    // free-pdf-sdk: and so is full screen (`view.full_screen`).
    let full_screen = shows("view.full_screen");
    // free-pdf-sdk: the dock side button moves the rail to the other side: shown while the profile lets the rail move
    // there (its command shown, which a locked layout refuses).
    let rail_move = crate::side_panels::rail_moves_to(app, if rail_on_right { DockSide::Start } else { DockSide::End });
    // free-pdf-sdk: so do the buttons that move these controls between the rail and the bar above the document.
    let controls_move = crate::side_panels::rail_controls_move_to(app, !top);
    let Some(view) = app.views.get_mut(index) else { return };
    let current = view.current();
    // Without a current page there is nothing to view or zoom.
    let Some(page) = doc.info.pages.get(current) else { return };
    let page_size = Size::new(f64::from(page.width.max(1.0)), f64::from(page.height.max(1.0)));

    if top && controls_move {
        // Keep the way back in the visible start of the row even at a narrow window width.
        let icon = if rail_on_right { "panel_right" } else { "panel_left" };
        IconButton::command(IconId::new(icon), "view.rail.in_rail").show(ui);
    }

    let (field_size, caption_size) = {
        let env = Env::of(ui);
        // The page box takes the rail's whole width, as the zoom field does, so a four-digit page number fits.
        let width = if top { env.tokens.size.rail.button } else { ui.available_width() };
        (egui::vec2(width, env.tokens.size.control.md), env.tokens.typography.caption.size)
    };
    // Taken once, in the pass that shows the field, also while the field is not focused.
    let reselect = std::mem::take(&mut view.page_input_reselect);
    let input_id = view.page_input_id();
    if navigation {
        if page_box(ui, view, &labels, field_size, reselect, input_id) {
            app.posted_notices.push(craft::ui::notices::PostedNotice::new(tl!("No page matches what you typed")));
        }
        let label = labels.get(current).map_or("", String::as_str);
        // Out of range (an empty document) reads "Page 0 of 0", never past the end.
        let shown = if current < page_count { current + 1 } else { page_count };
        let of = crate::i18n::fmt(crate::i18n::t("Page {p} of {n}"), &[("p", &shown.to_string()), ("n", &page_count.to_string())]);
        let position = super::page_position(current, page_count, label);
        // "1488/1500" has no space to wrap at and is wider than the rail: it breaks after the slash instead.
        let one_line = ui
            .fonts_mut(|fonts| fonts.layout_no_wrap(position.clone(), egui::FontId::proportional(caption_size), egui::Color32::PLACEHOLDER).size().x);
        if top {
            Text::new(position).role(TypeRole::Caption).tooltip(of).show(ui);
        } else {
            let position = if one_line > ui.available_width() { position.replacen('/', "/\n", 1) } else { position };
            ui.vertical_centered(|ui| Text::new(position).role(TypeRole::Caption).tooltip(of).show(ui));
        }
    }

    if previous_view {
        IconButton::command(IconId::new("chevron_left"), "view.previous_view").show(ui);
    }
    if next_view {
        IconButton::command(IconId::new("chevron_right"), "view.next_view").show(ui);
    }
    if navigation {
        IconButton::command(IconId::new("chevron_up"), "view.previous_page").show(ui);
        IconButton::command(IconId::new("chevron_down"), "view.next_page").show(ui);
    }

    if zoom_controls {
        zoom_cluster(ui, view, page_size, field_size, &display_rows, (full_screen, fit_toggle), top);
    }

    if (rail_move || controls_move) && !top {
        // Share one footer row so the additional action does not crowd the scrollable rail buttons.
        let (icon, side_command) = if rail_on_right { ("panel_left", "view.rail.left") } else { ("panel_right", "view.rail.right") };
        let row_height = Env::of(ui).tokens.size.control.md;
        let (row, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), row_height), egui::Sense::hover());
        let left = egui::Rect::from_min_max(row.min, egui::pos2(row.center().x, row.bottom()));
        let right = egui::Rect::from_min_max(egui::pos2(row.center().x, row.top()), row.max);
        if rail_move {
            IconButton::command(IconId::new(icon), side_command).show_at(ui, left);
        }
        if controls_move {
            IconButton::command(IconId::new("rows-3"), "view.rail.top").show_at(ui, right);
        }
    }
}

/// The rows of the Page display menu, each shown when the profile shows its command.
const DISPLAY_ROWS: [&str; 12] = [
    "view.layout.single",
    "view.layout.two_up",
    "view.continuous",
    "view.page_gaps",
    "view.layout.cover",
    "view.fit_width_scrolling",
    "view.fit_one_page",
    "view.zoom.actual_size",
    "view.zoom.page_level",
    "view.fit_visible",
    "view.read_mode",
    "view.full_screen",
];

/// The page box: the current page's label, which takes a page to go to. Whether what was typed matches no page.
fn page_box(ui: &mut Ui, view: &mut crate::DocView, labels: &[String], field_size: egui::Vec2, reselect: bool, input_id: egui::Id) -> bool {
    let mut missing = false;
    let (field_rect, _) = ui.allocate_exact_size(field_size, egui::Sense::hover());
    let focus_page = ui.ctx().data_mut(|data| data.remove_temp::<bool>(input_id.with("rail-placement-focus"))).unwrap_or_default();
    let page_field =
        TextField::new("Current page", Bind::bound(&mut view.page_input)).id(input_id).centred().select_on_focus().select_all(reselect).submits();
    let page_field = if focus_page { page_field.request_focus(focus::FocusRequest::Take) } else { page_field };
    let edit = page_field.show_at(ui, field_rect);
    if !edit.events.is_empty() {
        view.page_input_draft = true;
    }
    if edit.submitted {
        let typed = view.page_input.clone();
        missing = !view.go_to_typed(&typed, labels) && !typed.trim().is_empty();
        view.page_input_draft = false;
    }
    if edit.escaped {
        view.page_input_draft = false;
    }
    // Navigation updates the box, never text being typed into it: the field keeps the focus after Enter, and its
    // focus is on its text part, which counts as the field.
    if !(view.page_input_draft && focus::is_focused(ui.ctx(), edit.response.id)) {
        view.page_input_draft = false;
        view.page_input = view.current_page_label(labels.get(view.current()).map(String::as_str));
    }
    missing
}

/// Zoom, fit, rotation and the Page display menu; `top` lays them out in the bar above the document.
fn zoom_cluster(
    ui: &mut Ui,
    view: &mut crate::DocView,
    page_size: Size,
    field_size: egui::Vec2,
    display_rows: &[&str],
    (full_screen, fit_toggle): (bool, bool),
    top: bool,
) {
    // The percent suffix and three digits need the rail's full width, not an icon button's width.
    // In a row the field takes a fixed width, not what is left.
    let zoom_width = if top { field_size.x * 1.75 } else { ui.available_width() };
    let zoom_size = egui::vec2(zoom_width, field_size.y);
    let (zoom_rect, _) = ui.allocate_exact_size(zoom_size, egui::Sense::hover());
    let field = ZoomField::new("Zoom", view.canvas_view(), page_size).scale(ZoomScale::Points).show_at(ui, zoom_rect);
    if let Some(edited) = field.view.committed() {
        view.apply_canvas_view(edited);
    }

    IconButton::command(IconId::new("zoom_in"), "view.zoom.in").show(ui);
    IconButton::command(IconId::new("zoom_out"), "view.zoom.out").show(ui);
    // free-pdf-sdk: full screen only while the profile allows its command.
    if full_screen {
        ToggleButton::command("view.full_screen").icon(IconId::new("monitor")).icon_only().show(ui);
    }
    // free-pdf-sdk: the fit toggle only while the profile allows its command (`fit_toggle`).
    if fit_toggle {
        IconButton::command(IconId::new("maximize_2"), "view.fit_toggle").label(crate::commands::control_label("view.fit_toggle")).show(ui);
    }
    IconButton::command(IconId::new("rotate_cw"), "view.rotate.cw").show(ui);

    // The rows' marks come from the commands' checked state (the catalog), not from here.
    let display_icon = if view.view.display == PageDisplay::Single { "file-text" } else { "columns-2" };
    let display = IconButton::new(IconId::new(display_icon)).label("Page display").popup(PopupKind::Menu).show(ui);
    Menu::new("Page display").opened_by(&display.response, Trigger::Press).show(ui, |ui, _| {
        for command in display_rows {
            MenuItem::command(*command).show(ui);
        }
    });
}
