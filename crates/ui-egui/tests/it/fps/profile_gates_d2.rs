//! The UI profile in the Tools panel, Organize pages, the Pages and Bookmarks panels, the page
//! clipboard, the picture menu and the text Add text and Edit text & images edit on the page: what
//! the profile refuses is not drawn and does not run, and the default profile shows it all.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::canvas::ViewAction;
use pdfcraft_ui_egui::features::Feature;
use pdfcraft_ui_egui::profile::UiProfile;
use pdfcraft_ui_egui::{LeftPanel, PdfCraftApp, RightPanel};

use crate::support::{self, AppHarness as _};

fn fixture(n: usize) -> Vec<u8> {
    let mut objs: Vec<String> = vec!["<< /Type /Catalog /Pages 2 0 R >>".into()];
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 3 + i)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {n} /MediaBox [0 0 200 300] >>", kids.join(" ")));
    for _ in 0..n {
        objs.push("<< /Type /Page /Parent 2 0 R >>".into());
    }
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

/// The app under `profile` with a two-page document open, in the All tools workspace.
fn harness(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        let ctx = egui::Context::default();
        app.set_option(&ctx, "language", "en").unwrap();
        app.open_bytes(&ctx, "doc.pdf", None, fixture(2)).unwrap();
        app.set_profile(profile);
        app
    });
    h.run_steps(4);
    h.set_option("mode", "all").unwrap();
    h.run_steps(2);
    h
}

/// Only the comment features: a typical "review" embedding.
fn comments() -> UiProfile {
    let set = [Feature::Comments, Feature::Markup, Feature::Shapes, Feature::Ink, Feature::Stamps].into_iter().collect();
    UiProfile { features: Some(set), ..UiProfile::default() }
}

/// Every feature but `off`.
fn all_but(off: Feature) -> UiProfile {
    UiProfile { features: Some(Feature::ALL.into_iter().filter(|f| *f != off).collect()), ..UiProfile::default() }
}

fn hiding(ids: &[&str]) -> UiProfile {
    UiProfile { hidden: ids.iter().map(|s| s.to_string()).collect(), ..UiProfile::default() }
}

fn pages(h: &Harness<'_, PdfCraftApp>) -> usize {
    let (_, id) = h.state().active_ids().unwrap();
    h.state().session.get(id).unwrap().info.pages.len()
}

fn shows(h: &Harness<'_, PdfCraftApp>, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

/// Whether an open menu has a row labelled `label` (a tool bar button may share it).
fn menu_shows(h: &Harness<'_, PdfCraftApp>, label: &str) -> bool {
    h.query_all_by(|n| n.role() == Role::MenuItem && n.label().as_deref() == Some(label)).next().is_some()
}

fn right_click_at(h: &mut Harness<'static, PdfCraftApp>, at: egui::Pos2) {
    h.hover_at(at);
    h.run_steps(1);
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed: true, modifiers: Default::default() });
    h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Secondary, pressed: false, modifiers: Default::default() });
    h.run_steps(2);
}

fn right_click(h: &mut Harness<'static, PdfCraftApp>, label: &str) {
    let at = h.get_by_label(label).rect().center();
    right_click_at(h, at);
}

#[test]
fn all_tools_lists_only_the_groups_whose_feature_is_on() {
    let _gpu = crate::gpu();
    for (profile, shown) in [(UiProfile::default(), true), (comments(), false), (UiProfile { comments_only: true, ..UiProfile::default() }, false)] {
        let mut h = harness(profile);
        h.state_mut().left = LeftPanel::AllTools;
        h.state_mut().all_tools_expanded = true;
        h.set_option("left", "open").unwrap();
        h.run_steps(3);
        assert!(shows(&h, "Add comments"));
        for group in ["Organize pages", "Edit a PDF", "Redact a PDF"] {
            assert_eq!(shows(&h, group), shown, "{group}");
        }
    }
}

#[test]
fn a_refused_tool_group_does_not_open() {
    let _gpu = crate::gpu();
    let mut h = harness(comments());
    h.state_mut().left = LeftPanel::Tool("redact");
    h.run_steps(2);
    assert_eq!(h.state().left, LeftPanel::AllTools);
    assert!(!shows(&h, "Redact all"));
}

#[test]
fn the_redact_footer_shows_only_what_the_profile_allows() {
    let _gpu = crate::gpu();
    for (profile, clear_all, redact_all) in
        [(UiProfile::default(), true, true), (hiding(&["redact.apply"]), true, false), (hiding(&["redact.clear"]), false, true)]
    {
        let mut h = harness(profile);
        h.set_option("tool", "redact").unwrap();
        h.run_steps(3);
        assert_eq!(shows(&h, "Clear all"), clear_all);
        assert_eq!(shows(&h, "Redact all"), redact_all);
    }
}

#[test]
fn a_menu_entry_leaves_out_the_actions_the_profile_refuses() {
    let _gpu = crate::gpu();
    for (profile, remove) in [(UiProfile::default(), true), (hiding(&["edit.header_footer.remove"]), false)] {
        let mut h = harness(profile);
        h.set_option("tool", "edit").unwrap();
        h.run_steps(3);
        h.get_by_label("Header and footer").click();
        h.run_steps(3);
        // The access label drops the menu label's `&`.
        assert_eq!(h.query_all_by_label_contains("Add header").count(), 1);
        assert_eq!(h.query_all_by_label_contains("Remove header").count() == 1, remove);
    }
}

#[test]
fn the_edit_panel_shows_only_what_the_profile_offers() {
    let _gpu = crate::gpu();
    let edit = |profile: UiProfile| {
        let mut h = harness(profile);
        h.set_option("tool", "edit").unwrap();
        h.run_steps(3);
        h
    };
    let page = ["Rotate pages clockwise", "Insert pages from file…", "Delete pages", "Extract pages…", "Organize pages"];
    let h = edit(UiProfile::default());
    for label in page.iter().chain(&["Redact a PDF", "Prepare a form"]) {
        assert!(shows(&h, label), "{label} missing with the default profile");
    }
    let h = edit(all_but(Feature::Pages));
    // Extract pages is an export: it stays.
    for label in ["Rotate pages clockwise", "Insert pages from file…", "Delete pages", "Organize pages"] {
        assert!(!shows(&h, label), "{label} drawn without the pages feature");
    }
    assert!(shows(&h, "Extract pages…"), "extracting stays with the export feature");
    assert!(shows(&h, "Redact a PDF") && shows(&h, "Prepare a form"), "the other tools stay");
    let h = edit(all_but(Feature::Redaction));
    assert!(!shows(&h, "Redact a PDF") && shows(&h, "Prepare a form"));
}

#[test]
fn organize_pages_shows_only_with_the_pages_feature_and_hides_refused_buttons() {
    let _gpu = crate::gpu();
    let organize = |profile: UiProfile| {
        let mut h = harness(profile);
        h.state_mut().views[0].open_organize();
        h.run_steps(3);
        h
    };
    let h = organize(UiProfile::default());
    assert!(shows(&h, "Rotate clockwise") && shows(&h, "Extract pages to a new document") && shows(&h, "Split"));
    let h = organize(comments());
    assert!(!shows(&h, "Rotate clockwise"), "no Organize panel without the pages feature");
    let h = organize(all_but(Feature::Export));
    assert!(shows(&h, "Rotate clockwise"));
    assert!(!shows(&h, "Extract pages to a new document") && !shows(&h, "Split"), "extracting and splitting are exports");
}

/// The commands of the menu bar's items, at every depth.
fn menu_commands(h: &Harness<'_, PdfCraftApp>) -> Vec<String> {
    fn walk(nodes: &[craft::menu::Node], ids: &mut Vec<String>) {
        for node in nodes {
            match node {
                craft::menu::Node::Item(item) => ids.push(item.command.id.to_string()),
                craft::menu::Node::Submenu { children, .. } => walk(children, ids),
                _ => {}
            }
        }
    }
    let mut ids = Vec::new();
    for menu in &h.state().menu_bar(&h.ctx).menus {
        walk(&menu.children, &mut ids);
    }
    ids
}

#[test]
fn page_properties_is_offered_with_form_design_the_feature_of_its_tab_order_edit() {
    let _gpu = crate::gpu();
    // Its only edit sets the tab order (form design): page organization alone can't apply it.
    let with = |features: &[Feature]| UiProfile { features: Some(features.iter().copied().collect()), ..UiProfile::default() };
    for (features, offered) in [
        (&[Feature::Pages, Feature::Palette][..], false),
        (&[Feature::Pages, Feature::FormDesign, Feature::Palette][..], true),
        (&[Feature::FormDesign, Feature::Palette][..], true),
    ] {
        let organize = features.contains(&Feature::Pages);
        let mut h = harness(with(features));
        h.state_mut().views[0].open_organize();
        h.run_steps(3);
        assert_eq!(shows(&h, "Rotate clockwise"), organize, "Organize pages with {features:?}");
        assert_eq!(shows(&h, "Page properties"), offered && organize, "Organize pages ▸ Page properties with {features:?}");
        assert_eq!(menu_commands(&h).iter().any(|id| id == "page.properties"), offered, "Edit ▸ Pages with {features:?}");
        h.state_mut().palette_open = true;
        h.run_steps(2);
        h.event(egui::Event::Text("page properties".into()));
        h.run_steps(3);
        assert_eq!(shows(&h, "Page properties…"), offered, "the palette with {features:?}");
        h.state_mut().palette_open = false;
        h.run_steps(1);
        assert_eq!(h.execute("page.properties"), offered, "the command with {features:?}");
        h.run_steps(2);
        assert_eq!(support::dialog_open(&h), offered, "the dialog with {features:?}");
    }
}

#[test]
fn queued_page_actions_the_profile_refuses_do_not_run() {
    let _gpu = crate::gpu();
    for (profile, opens) in [(UiProfile::default(), true), (all_but(Feature::Export), false)] {
        let mut h = harness(profile);
        h.state_mut().views[0].pending_action = Some(ViewAction::Extract);
        h.run_steps(3);
        assert_eq!(support::dialog_open(&h), opens);
        if !opens {
            assert_eq!(support::shown_notice(&h).as_deref(), Some("Not allowed"), "the user is told");
        }
    }
}

#[test]
fn the_pages_panel_menu_leaves_out_what_the_profile_refuses() {
    let _gpu = crate::gpu();
    for (profile, shown) in [(UiProfile::default(), true), (comments(), false)] {
        let mut h = harness(profile);
        h.state_mut().choose_right_panel(Some(RightPanel::Pages));
        h.run_steps(3);
        right_click(&mut h, "Page 1");
        let duplicates = ["Duplicate & insert before", "Duplicate & insert after"];
        for item in ["Delete pages", "Cut", "Paste after", "Extract pages", "Replace pages…"].into_iter().chain(duplicates) {
            assert_eq!(menu_shows(&h, item), shown, "{item}");
        }
    }
    // Each Duplicate row is its own command's.
    let mut h = harness(hiding(&["page.duplicate"]));
    h.state_mut().choose_right_panel(Some(RightPanel::Pages));
    h.run_steps(3);
    right_click(&mut h, "Page 1");
    assert!(menu_shows(&h, "Duplicate & insert before") && !menu_shows(&h, "Duplicate & insert after"));
}

#[test]
fn a_refused_cut_leaves_the_clipboard_and_the_pages() {
    let _gpu = crate::gpu();
    let cut = |profile: UiProfile| {
        let mut h = harness(profile);
        let ctx = h.ctx.clone();
        h.state_mut().copy_pages(&ctx, true);
        h.run_steps(2);
        h
    };
    let h = cut(UiProfile::default());
    assert!(h.state().page_clipboard.is_some());
    assert_eq!(pages(&h), 1);

    let h = cut(comments());
    assert!(h.state().page_clipboard.is_none(), "nothing cut, nothing on the clipboard");
    assert_eq!(pages(&h), 2);
    assert_eq!(support::shown_notice(&h).as_deref(), Some("Not allowed"), "the user is told");
}

#[test]
fn bookmark_editing_needs_the_bookmarks_feature() {
    let _gpu = crate::gpu();
    for (profile, shown) in [(UiProfile::default(), true), (comments(), false)] {
        let mut h = harness(profile);
        h.state_mut().choose_right_panel(Some(RightPanel::Bookmarks));
        h.run_steps(3);
        assert_eq!(h.query_all_by_label_contains("New bookmark").count() > 0, shown);
    }
}

/// One page whose only text is the paragraph "The quick brown fox", under `profile`, with Add text armed.
fn add_text_over_a_paragraph(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        let ctx = egui::Context::default();
        app.set_option(&ctx, "language", "en").unwrap();
        app.open_bytes(&ctx, "text.pdf", None, support::fixtures::pdf_pages(1)).unwrap();
        app.set_profile(profile);
        app
    });
    h.run_steps(4);
    assert!(h.execute("edit.text"));
    h.run_steps(2);
    h
}

/// The middle of `rect`, in points on the first page (y up; the page is not turned), on screen.
fn on_screen(h: &Harness<'_, PdfCraftApp>, rect: [f64; 4]) -> egui::Pos2 {
    let s = h.state();
    let page = &s.session.get(s.views[0].id).unwrap().info.pages[0];
    let r = s.views[0].page_screen_rect(0).expect("on screen");
    let k = r.width() / page.width;
    let (x, y) = (((rect[0] + rect[2]) / 2.0) as f32, ((rect[1] + rect[3]) / 2.0) as f32);
    egui::pos2(r.left() + x * k, r.top() + (page.height - y) * k)
}

/// The first page's first paragraph, in points.
fn first_paragraph(h: &Harness<'_, PdfCraftApp>) -> [f64; 4] {
    let s = h.state();
    s.session.get(s.views[0].id).unwrap().text_blocks(0)[0].rect
}

/// The first item added to the document, in points.
fn first_added(h: &Harness<'_, PdfCraftApp>) -> Option<[f64; 4]> {
    let s = h.state();
    s.session.get(s.views[0].id).unwrap().added().first().map(|a| a.content.rect())
}

/// A press and release at `at` without moving.
fn click_at(h: &mut Harness<'static, PdfCraftApp>, at: egui::Pos2) {
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(4);
}

/// A drag from `from` straight down by `down` screen points, a step a frame, and the frames that apply what it did. It
/// passes the drag threshold before it leaves what it pressed.
fn drag_down(h: &mut Harness<'static, PdfCraftApp>, from: egui::Pos2, down: f32) {
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    h.hover_at(from + egui::vec2(0.0, 8.0));
    h.run_steps(1);
    for step in 1..=4 {
        h.hover_at(from + egui::vec2(0.0, down * step as f32 / 4.0));
        h.run_steps(1);
    }
    h.drop_at(from + egui::vec2(0.0, down));
    for _ in 0..10 {
        h.run_steps(2);
    }
}

/// The page's own paragraphs are Edit text & images': Add text opens one for typing with a click, and moves one with
/// a drag, only while the profile offers that tool too. Without it the click starts a text box there instead.
#[test]
fn add_text_opens_and_moves_the_pages_paragraphs_only_while_edit_text_is_offered() {
    let _gpu = crate::gpu();
    for (profile, offered) in [(UiProfile::default(), true), (hiding(&["edit.edit_text"]), false)] {
        {
            let mut h = add_text_over_a_paragraph(profile.clone());
            let at = on_screen(&h, first_paragraph(&h));
            click_at(&mut h, at);
            let session = &h.state().views[0].session;
            assert_eq!(session.line_editor.is_some(), offered, "the click opened the paragraph for typing");
            assert_eq!(session.content.draft.is_some(), !offered, "the click started a text box");
        }
        let mut h = add_text_over_a_paragraph(profile);
        let before = first_paragraph(&h);
        let from = on_screen(&h, before);
        let down = h.state().views[0].page_screen_rect(0).expect("on screen").height() / 4.0;
        drag_down(&mut h, from, down);
        let after = first_paragraph(&h);
        assert_eq!(after[1] < before[1] - 1.0, offered, "the drag moved the paragraph: {before:?} to {after:?}");
    }
}

/// A paragraph left open under Add text when the profile stops offering Edit text & images is applied and closed, as
/// putting that tool down applies one, and Add text stays armed. It stayed open, taking typing.
#[test]
fn a_paragraph_open_under_add_text_is_applied_and_closed_once_edit_text_is_refused() {
    let _gpu = crate::gpu();
    let mut h = add_text_over_a_paragraph(UiProfile::default());
    let at = on_screen(&h, first_paragraph(&h));
    click_at(&mut h, at);
    h.state_mut().views[0].session.line_editor.as_mut().expect("the click opens the paragraph").text = "Chapter One".into();
    h.state_mut().set_profile(hiding(&["edit.edit_text"]));
    h.run_steps(3);
    let s = h.state();
    assert_eq!(s.quick_tool, pdfcraft_ui_egui::QuickTool::AddText, "Add text stays armed");
    assert!(s.views[0].session.line_editor.is_none(), "no paragraph editor is left open");
    assert_eq!(s.session.get(s.views[0].id).unwrap().text_lines(0)[0].text, "Chapter One", "its typing is applied");
}

/// Added text is the work of Edit text & images and of Add text. With both refused, the Edit panel left open (its page
/// tools still show) keeps none of it selected and lets Select neither move nor delete it; with either offered, Select
/// does both.
#[test]
fn select_moves_and_deletes_added_text_only_while_a_tool_that_edits_it_is_offered() {
    let _gpu = crate::gpu();
    let cases = [(UiProfile::default(), true), (hiding(&["edit.edit_text"]), true), (hiding(&["edit.edit_text", "edit.text"]), false)];
    for (profile, offered) in cases {
        let mut h = harness(UiProfile::default());
        // Text typed with Add text: Done goes back to Select with it selected, and the Edit panel stays open.
        assert!(h.execute("edit.text"));
        h.run_steps(2);
        let r = h.state().views[0].page_screen_rect(0).expect("on screen");
        click_at(&mut h, r.left_top() + egui::vec2(0.2 * r.width(), 0.1 * r.height()));
        h.event(egui::Event::Text("Reviewed".into()));
        h.run_steps(2);
        h.get_by_label("Done adding text").click();
        h.run_steps(5);
        assert_eq!(h.state().views[0].session.content.selected, Some((0, 0)), "the new text is selected");
        h.state_mut().set_profile(profile);
        h.run_steps(3);
        assert_eq!((h.state().quick_tool, h.state().left), (pdfcraft_ui_egui::QuickTool::Select, LeftPanel::Tool("edit")));
        assert_eq!(h.state().views[0].session.content.selected.is_some(), offered, "the added text stays selected");
        let before = first_added(&h).expect("text added");
        let from = on_screen(&h, before);
        drag_down(&mut h, from, r.height() / 6.0);
        let after = first_added(&h).expect("still there");
        assert_eq!(after[1] < before[1] - 1.0, offered, "the drag moved the added text: {before:?} to {after:?}");
        h.key_press(egui::Key::Delete);
        h.run_steps(3);
        assert_eq!(first_added(&h).is_none(), offered, "Delete removed the added text");
    }
}

/// A text box still open when the profile stops offering both Edit text & images and Add text is applied and closed, as
/// clicking away applies it. Left open, it was out of sight and took no typing, yet Save and Undo would still apply it.
#[test]
fn a_text_box_open_when_both_text_tools_are_refused_is_applied_and_closed() {
    let _gpu = crate::gpu();
    let mut h = harness(UiProfile::default());
    assert!(h.execute("edit.text"));
    h.run_steps(2);
    let r = h.state().views[0].page_screen_rect(0).expect("on screen");
    click_at(&mut h, r.left_top() + egui::vec2(0.2 * r.width(), 0.1 * r.height()));
    h.event(egui::Event::Text("Reviewed".into()));
    h.run_steps(2);
    assert!(h.state().views[0].session.content.draft.is_some(), "the click opens a text box");
    h.state_mut().set_profile(hiding(&["edit.edit_text", "edit.text"]));
    h.run_steps(3);
    let s = h.state();
    assert!(s.views[0].session.content.draft.is_none(), "no text box is left open");
    let texts: Vec<&str> = s
        .session
        .get(s.views[0].id)
        .unwrap()
        .added()
        .iter()
        .filter_map(|a| match &a.content {
            pdfcraft_engine::AddedContent::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["Reviewed"], "its typing is applied");
}

/// The items added to the first tab's document, as it has them.
fn added_items(h: &Harness<'_, PdfCraftApp>) -> Vec<pdfcraft_engine::Added> {
    let s = h.state();
    s.session.get(s.views[0].id).unwrap().added().to_vec()
}

/// A text box the standard fonts can't draw can't be applied, and once the profile hides both Edit text & images and
/// Add text nothing is left to correct it with: new or opened again for retyping, it is dropped with the notice a
/// refused edit gives, and the typing that would have corrected it adds and retypes nothing. Kept open, it took that
/// typing, and once the characters the fonts can't draw were gone the next frame applied it.
#[test]
fn a_text_box_the_fonts_cant_draw_is_dropped_once_both_text_tools_are_refused() {
    let name = "a_text_box_the_fonts_cant_draw_is_dropped_once_both_text_tools_are_refused";
    if support::skip_without_glyphs(name, "en", "Hello 世界") {
        return;
    }
    let _gpu = crate::gpu();
    for reopened in [false, true] {
        let mut h = harness(UiProfile::default());
        // Text added earlier, then Add text: a new box below it, or a click on it, which opens it again for retyping.
        let ctx = h.ctx.clone();
        let note = pdfcraft_engine::AddedText { rect: [40.0, 250.0, 140.0, 265.0], text: "Added".into(), ..Default::default() };
        assert!(h.state_mut().apply_edit(&ctx, pdfcraft_engine::Edit::AddText { page: 0, text: note }));
        assert!(h.execute("edit.text"));
        h.run_steps(2);
        let before = added_items(&h);
        let r = h.state().views[0].page_screen_rect(0).expect("on screen");
        // Below the added text and above the window's bottom edge: the page, fitted to the width, runs past it.
        let below = r.left_top() + egui::vec2(0.2 * r.width(), 0.4 * r.height());
        let at = if reopened { on_screen(&h, first_added(&h).expect("text added")) } else { below };
        click_at(&mut h, at);
        let typed = if reopened { " 世界" } else { "Hello 世界" };
        h.event(egui::Event::Text(typed.into()));
        h.run_steps(2);
        let open = h.state().views[0].session.content.draft.as_ref().map(|d| d.index.is_some());
        assert_eq!(open, Some(reopened), "the click opens a text box");
        assert!(h.query_all_by_label_contains("can't draw “世”").next().is_some(), "the box holds text the fonts can't draw");
        h.state_mut().set_profile(hiding(&["edit.edit_text", "edit.text"]));
        h.run_steps(3);
        assert!(h.state().views[0].session.content.draft.is_none(), "the box is dropped (reopened: {reopened})");
        assert_eq!(support::shown_notice(&h).as_deref(), Some("Not allowed"), "the user is told");
        for label in ["Done adding text", "Discard this text (Esc)"] {
            assert!(!shows(&h, label), "{label} is left on the page");
        }
        // The typing that would have corrected the box finds none.
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.event(egui::Event::Text("Hello".into()));
        h.run_steps(3);
        assert!(h.state().views[0].session.content.draft.is_none(), "no box opens again");
        assert_eq!(added_items(&h), before, "nothing is added or retyped (reopened: {reopened})");
    }
}

/// A box the fonts can't draw in a tab behind the one in front is dropped at the profile change too, not only once its
/// tab comes forward: until then it held its document's Save back, out of sight.
#[test]
fn a_text_box_the_fonts_cant_draw_in_a_tab_behind_is_dropped_too() {
    let name = "a_text_box_the_fonts_cant_draw_in_a_tab_behind_is_dropped_too";
    if support::skip_without_glyphs(name, "en", "Hello 世界") {
        return;
    }
    let _gpu = crate::gpu();
    let mut h = harness(UiProfile::default());
    assert!(h.execute("edit.text"));
    h.run_steps(2);
    let r = h.state().views[0].page_screen_rect(0).expect("on screen");
    // Above the window's bottom edge: the page, fitted to the width, runs past it.
    click_at(&mut h, r.left_top() + egui::vec2(0.2 * r.width(), 0.4 * r.height()));
    h.event(egui::Event::Text("Hello 世界".into()));
    h.run_steps(2);
    let ctx = h.ctx.clone();
    h.state_mut().open_bytes(&ctx, "other.pdf", None, fixture(1)).unwrap();
    h.run_steps(3);
    assert_eq!(h.state().active, Some(1), "the other document is in front");
    assert!(h.state().views[0].session.content.draft.is_some(), "the box waits in its tab");
    h.state_mut().set_profile(hiding(&["edit.edit_text", "edit.text"]));
    h.run_steps(3);
    assert!(h.state().views[0].session.content.draft.is_none(), "the box behind is dropped");
    assert_eq!(h.state().active, Some(1), "and its tab stays behind");
    assert_eq!(support::shown_notice(&h).as_deref(), Some("Not allowed"), "the user is told");
}

/// A picture opened as a one-page document, selected under Edit text & images and its menu opened.
fn picture_menu(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    let mut png = Vec::new();
    image::RgbImage::from_pixel(80, 40, image::Rgb([200, 40, 40])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = crate::control::new_app();
        let ctx = egui::Context::default();
        app.set_option(&ctx, "language", "en").unwrap();
        app.open_bytes(&ctx, "picture.png", None, png.clone()).expect("opens");
        app.set_profile(profile.clone());
        app
    });
    h.run_steps(4);
    assert!(h.execute("edit.edit_text"));
    h.run_steps(2);
    let c = h.state().views[0].page_screen_rect(0).expect("on screen").center();
    h.hover_at(c);
    h.run_steps(1);
    h.drag_at(c);
    h.run_steps(1);
    h.drop_at(c);
    h.run_steps(2);
    assert!(h.state().views[0].session.image_selection.is_some(), "selected");
    right_click_at(&mut h, c);
    assert!(shows(&h, "Flip horizontal"), "the menu is open");
    h
}

#[test]
fn the_picture_menu_leaves_out_the_commands_the_profile_refuses() {
    let _gpu = crate::gpu();
    let rows = ["Add a sticky note here", "Cut Image", "Copy Image", "Save Image As…", "Redact Image", "Create Link…", "Recognize Text…"];
    let h = picture_menu(UiProfile::default());
    for row in rows {
        assert!(shows(&h, row), "{row} missing with the default profile");
    }
    assert!(menu_shows(&h, "Draw freehand"));

    let h = picture_menu(hiding(&["comment.note", "edit.copy", "redact.mark", "edit.link", "ocr.recognize", "comment.ink"]));
    for row in rows {
        assert!(!shows(&h, row), "{row} drawn although the profile refuses it");
    }
    assert!(!menu_shows(&h, "Draw freehand"));
    // Changing the picture is the tool's own: it stays.
    for row in ["Flip horizontal", "Flip vertical", "Replace image", "Delete"] {
        assert!(shows(&h, row), "{row} missing");
    }
}

/// Whether the Pages panel's page menu is open.
fn pages_menu_open(h: &Harness<'_, PdfCraftApp>) -> bool {
    h.query_all_by(|n| n.role() == Role::Menu && n.label().as_deref() == Some("Pages")).next().is_some()
}

#[test]
fn the_pages_panel_menu_does_not_open_when_it_has_nothing_to_offer() {
    let _gpu = crate::gpu();
    for (profile, opens) in [(UiProfile::default(), true), (comments(), false)] {
        let mut h = harness(profile);
        h.state_mut().choose_right_panel(Some(RightPanel::Pages));
        h.run_steps(3);
        right_click(&mut h, "Page 2");
        assert_eq!(pages_menu_open(&h), opens, "an empty menu opened");
    }
}

#[test]
fn the_redact_footer_goes_when_both_its_buttons_are_refused_at_runtime() {
    let _gpu = crate::gpu();
    let mut h = harness(UiProfile::default());
    h.state_mut().left = LeftPanel::Tool("redact");
    h.set_option("left", "open").unwrap();
    h.run_steps(2);
    assert!(shows(&h, "Clear all") && shows(&h, "Redact all"));
    h.state_mut().set_profile(hiding(&["redact.apply", "redact.clear"]));
    h.run_steps(2);
    assert_eq!(h.state().left, LeftPanel::Tool("redact"), "marking is still allowed");
    assert!(!shows(&h, "Clear all") && !shows(&h, "Redact all"));
}
