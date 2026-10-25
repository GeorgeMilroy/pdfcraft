use super::right::PanelResult;
use super::{Nav, PdfCraftApp};
use craft::behavior::GesturePhase;
use craft::keymap::CommandRef;
use craft::pages::ui::{PageThumbnails, ThumbnailEvent, moved_page};
use craft::ui::contract::{Props, Show, ShowContainer};
use craft::ui::display::Text;
use craft::ui::menu::{Menu, MenuItem, PanelRow};
use craft::ui::style::DataColor;

/// The Pages panel's tools menu rows: insert a blank page or pages from a file, rotate, extract and delete. Each
/// runs its command on the selected pages (the current page when none is), so it does what Pages ▸ … does.
/// free-pdf-sdk: only the rows the profile offers, each by its own command and feature (Extract is the export feature's,
/// the rest page organization's), and no menu when it offers none of them.
pub(super) fn tools_menu(app: &PdfCraftApp) -> Vec<PanelRow> {
    // The commands are enabled by the catalog's own gate (`doc.allows_assembly()`, no dialog).
    ["page.insert_blank", "page.insert", "page.rotate_ccw", "page.rotate", "page.extract", "page.delete"]
        .into_iter()
        .filter(|id| super::offers(&app.profile, id))
        .map(|id| PanelRow::Command(CommandRef::new(id)))
        .collect()
}

/// The page thumbnails. A click goes to the page; ⌘/Ctrl-click and ⇧-click pick several pages (the selection page
/// commands and Print act on) without moving the document. The context menu offers Extract, Cut, Copy and Paste on
/// the picked pages; dragging moves them to the gap they are dropped on. free-pdf-sdk: what the document permits greys
/// out, what the profile refuses doesn't show: changing pages needs the Pages feature, and each menu row its command.
pub(super) fn body(app: &mut PdfCraftApp, ui: &mut egui::Ui) -> PanelResult {
    let mut result = PanelResult::default();
    let Some((index, id)) = app.active_ids() else { return result };
    let modal = app.modal_open() || app.palette_open;
    let Some(doc) = app.session.get(id) else { return result };
    let offers = |id: &str| super::offers(&app.profile, id);
    let (extract, split, replace, cut, copy, paste, delete) = (
        offers("page.extract"),
        offers("page.split"),
        offers("page.replace"),
        offers("page.cut"),
        offers("page.copy"),
        offers("page.paste"),
        offers("page.delete"),
    );
    let editable = doc.allows_assembly() && doc.read_only_reason.is_none() && !modal && app.profile.allows_feature(crate::features::Feature::Pages);
    let count = doc.info.pages.len();
    let Some(view) = app.views.get_mut(index) else { return result };

    if view.selected.items.len() > 1 {
        let count = view.selected.items.len().to_string();
        Text::new(crate::i18n::fmt(tl!("{n} pages selected"), &[("n", &count)])).show(ui);
    }

    let source = crate::canvas::pictures::DocPages::new(&app.session, id);
    let before = view.thumbnail_zoom();
    let mut zoom = f64::from(before);
    let current = view.current();
    let grid_id = crate::canvas::organize::pages_panel_grid_id(view);
    let dragging = craft::ui::runtime::drag::active::<craft::ui::contract::ListDrag<usize>>(ui.ctx()).is_some_and(|drag| drag.list == grid_id);
    let reveal = (!dragging && (view.panel_followed != Some(current) || view.panel_zoom_followed != before)).then_some(current);
    view.panel_followed = Some(current);
    view.panel_zoom_followed = before;
    let output = PageThumbnails::new(tl!("Pages"), &source, &mut view.selected, current, DataColor::new(egui::Color32::WHITE))
        .id(grid_id)
        .picks_beside_current(true)
        .editable(editable)
        .reveal(reveal)
        .size(&mut zoom)
        .show(ui);
    let zoom = zoom as f32;
    if zoom != before {
        view.set_thumbnail_zoom(zoom);
    }

    view.pages_focus_id = Some(output.response.id);
    view.pages_panel = editable.then_some(output.response.rect);
    view.panel_gap = if editable { output.file_gap } else { None };

    let menu_id = output.response.id.with("page-menu");
    let mut target: Option<usize> = ui.data(|d| d.get_temp::<Option<usize>>(menu_id)).flatten();
    for event in output.events {
        match event {
            ThumbnailEvent::Go(page) => result.nav = Some(Nav::Page(page)),
            ThumbnailEvent::Reorder(edit) => {
                let ended = matches!(edit.phase(), Some(GesturePhase::Commit) | None);
                let Some(mv) = edit.value().filter(|_| ended && editable) else { continue };
                let mut pages = mv.keys.clone();
                pages.sort_unstable();
                pages.dedup();
                let Some(&first) = pages.first() else { continue };
                let contiguous = pages.windows(2).all(|w| w[1] == w[0] + 1);
                // A drop where the pages already are changes nothing.
                if mv.copy || (contiguous && mv.to == first) {
                    continue;
                }
                let to = mv.to;
                view.select_pages(&(to..to + pages.len()).collect::<Vec<_>>());
                view.view.current = moved_page(mv, current, count);
                result.edit = Some(pdfcraft_engine::Edit::MovePages { pages, to });
            }
            ThumbnailEvent::Delete(_) => {
                // The menu bar owns keys while its menu is open, even over the thumbnails.
                if editable && delete && !craft::ui::menu::bar::is_open(ui.ctx()) {
                    delete_pages(view, count, doc.edit_generation());
                }
            }
            ThumbnailEvent::ContextMenu(request) if extract || split || replace || cut || copy || paste || delete => target = Some(request.key),
            ThumbnailEvent::FilesDropped { insert, files, .. } => {
                view.panel_gap = Some(insert);
                view.dropped_files = Some((insert, files));
            }
            _ => {}
        }
    }

    if let Some(page) = target {
        let menu = Menu::context(tl!("Pages"), &output.response).show(ui, |ui, _| {
            if extract && MenuItem::new(tl!("Extract pages")).show(ui).ran {
                view.pending_action = Some(crate::canvas::ViewAction::Extract);
            }
            if split && MenuItem::new(tl!("Split document…")).show(ui).ran {
                if view.selected.items.is_empty() {
                    view.select_pages(&[page]);
                }
                view.pending_action = Some(crate::canvas::ViewAction::SplitBeforeSelected);
            }
            if replace && MenuItem::new(tl!("Replace pages…")).enabled(editable).show(ui).ran {
                view.pending_action = Some(crate::canvas::ViewAction::ReplacePages);
            }
            if cut && MenuItem::new(tl!("Cut")).enabled(editable).show(ui).ran {
                view.pending_action = Some(crate::canvas::ViewAction::CopyPages { cut: true });
            }
            if copy && MenuItem::new(tl!("Copy")).show(ui).ran {
                view.pending_action = Some(crate::canvas::ViewAction::CopyPages { cut: false });
            }
            if paste && MenuItem::new(tl!("Paste after")).enabled(editable).show(ui).ran {
                view.pending_action = Some(crate::canvas::ViewAction::PastePages);
            }
            // Never every page: a document keeps at least one.
            let some_left = view.target_pages().len() < count;
            if delete && MenuItem::new(tl!("Delete pages")).enabled(editable && some_left).show(ui).ran {
                delete_pages(view, count, doc.edit_generation());
            }
        });
        if menu.output.closed.is_some() {
            target = None;
        }
    }
    // PLAN: the open menu's target is egui temp data; the panel's component memory would hold it (as `history.rs`
    // does) once pdf-chrome-w13 passes the body its `BodyCx`.
    ui.data_mut(|d| d.insert_temp(menu_id, target));
    result
}

/// Ask before deleting the selection (or the current page) of a document of `n` pages whose
/// edits are at `generation`, unless that would leave no page. The pages and the generation are
/// captured now; the current page and the selection change only when the confirmation deletes
/// them, and an edit that ran since drops the ask.
fn delete_pages(view: &mut crate::DocView, n: usize, generation: u64) {
    let mut pages = view.target_pages();
    pages.sort_unstable();
    pages.dedup();
    if pages.is_empty() || pages.len() >= n {
        return;
    }
    view.pending_action = Some(crate::canvas::ViewAction::ConfirmDeletePages { pages, generation });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::{Feature, FeatureSet};
    use crate::profile::UiProfile;

    fn ids(app: &PdfCraftApp) -> Vec<String> {
        tools_menu(app)
            .into_iter()
            .filter_map(|row| match row {
                PanelRow::Command(command) => Some(command.id),
                _ => None,
            })
            .collect()
    }

    fn without(feature: Feature) -> UiProfile {
        let mut features = FeatureSet::all();
        features.remove(feature);
        UiProfile { features: Some(features), ..UiProfile::default() }
    }

    #[test]
    fn the_page_tools_rows_follow_their_commands_and_features() {
        let mut app = PdfCraftApp::for_unit_tests();
        assert_eq!(ids(&app).len(), 6, "every tool by default");
        app.profile.hidden.insert("page.rotate".into());
        assert!(!ids(&app).iter().any(|id| id == "page.rotate"), "a hidden command");
        // Extract is the export feature's: without page organization it stays alone.
        app.profile = without(Feature::Pages);
        assert_eq!(ids(&app), ["page.extract"]);
        app.profile = without(Feature::Export);
        assert!(!ids(&app).iter().any(|id| id == "page.extract"));
        app.profile = without(Feature::Bookmarks);
        assert_eq!(ids(&app).len(), 6, "bookmarks have nothing to do with it");
        // No rows, no menu.
        app.profile = UiProfile { comments_only: true, ..UiProfile::default() };
        assert!(ids(&app).is_empty());
    }
}
