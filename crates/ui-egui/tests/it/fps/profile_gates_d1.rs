//! The UI profile on comments, the Comments panel, Fill & Sign, measurement and stamps: what the
//! profile refuses is hidden (and refused if reached); the default profile changes nothing.

use egui::accesskit::Role;
use egui::{Pos2, pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_engine::{Edit, LineEnding, NewAnnotation, Shape, Style};
use pdfcraft_ui_egui::features::Feature;
use pdfcraft_ui_egui::profile::{UiProfile, parts};
use pdfcraft_ui_egui::{PdfCraftApp, QuickTool};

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

/// A rectangle near the top of page 1, where the page is on screen.
fn rectangle() -> Edit {
    let shape = Shape::Rectangle { rect: [10.0, 240.0, 70.0, 290.0] };
    Edit::AddAnnotation(NewAnnotation { page: 0, style: Style::default_for(&shape), shape, contents: "note".into(), author: "A".into() })
}

/// A two-page document; `setup` runs with the default profile, then `profile` is set.
fn harness(profile: UiProfile, setup: impl FnOnce(&mut PdfCraftApp, &egui::Context) + 'static) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        let ctx = egui::Context::default();
        app.set_option(&ctx, "language", "en").unwrap();
        app.open_bytes(&ctx, "doc.pdf", None, fixture(2)).unwrap();
        setup(&mut app, &ctx);
        app.set_profile(profile);
        app
    });
    h.run_steps(6);
    h
}

/// The rectangle comment, selected, with the Comments panel open.
fn with_comment(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    harness(profile, |app, ctx| {
        assert!(app.apply_edit(ctx, rectangle()));
        let (_, id) = app.active_ids().unwrap();
        let index = app.session.get(id).unwrap().info.annotations[0].index;
        app.views[0].session.comments.select_only((0, index));
        app.set_option(ctx, "panel", "comments").unwrap();
    })
}

/// Every feature but `off`.
fn without(off: &[Feature]) -> UiProfile {
    UiProfile { features: Some(Feature::ALL.into_iter().filter(|f| !off.contains(f)).collect()), ..UiProfile::default() }
}

fn hiding(ids: &[&str]) -> UiProfile {
    UiProfile { hidden: ids.iter().map(|s| s.to_string()).collect(), ..UiProfile::default() }
}

fn count(h: &Harness<'static, PdfCraftApp>, label: &str) -> usize {
    h.query_all_by_label(label).count()
}

/// Whether an open menu has a row labelled `label`.
fn menu_shows(h: &Harness<'_, PdfCraftApp>, label: &str) -> bool {
    h.query_all_by(|n| n.role() == Role::MenuItem && n.label().as_deref() == Some(label)).next().is_some()
}

fn comments(h: &Harness<'_, PdfCraftApp>) -> usize {
    let (_, id) = h.state().active_ids().unwrap();
    h.state().session.get(id).unwrap().info.annotations.len()
}

/// A point of page 1 (user space) on screen.
fn at(h: &Harness<'static, PdfCraftApp>, x: f32, y: f32) -> Pos2 {
    let r = h.state().views[0].page_screen_rect(0).expect("page 1 on screen");
    pos2(r.left() + x / 200.0 * r.width(), r.top() + (300.0 - y) / 300.0 * r.height())
}

fn click(h: &mut Harness<'static, PdfCraftApp>, p: Pos2, button: egui::PointerButton) {
    h.hover_at(p);
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: p, button, pressed, modifiers: Default::default() });
        h.run_steps(1);
    }
    h.run_steps(2);
}

/// The selected card: whether it has its "More" button, then, with that menu open, Properties…,
/// Delete, Mark with checkmark (the card's own toggle and the menu's row) and Copy text.
fn card_menu(profile: UiProfile) -> (usize, usize, usize, usize, usize) {
    let mut h = with_comment(profile);
    let more = count(&h, "More");
    if more > 0 {
        h.get_by_label("More").click();
        h.run_steps(3);
    }
    (more, count(&h, "Properties…"), count(&h, "Delete"), count(&h, "Mark with checkmark"), count(&h, "Copy text"))
}

#[test]
fn the_comment_card_keeps_only_what_the_comment_kind_allows() {
    let _gpu = crate::gpu();
    assert_eq!(card_menu(UiProfile::default()), (1, 1, 1, 2, 1), "the default profile offers everything");
    // Without shapes a rectangle can't change: its card is locked, with no checkmark and no menu to change it from.
    assert_eq!(card_menu(without(&[Feature::Shapes])), (0, 0, 0, 0, 0));
    // Without copying, Copy text goes.
    assert_eq!(card_menu(hiding(&["edit.copy"])), (1, 1, 1, 2, 0));
}

#[test]
fn the_page_menu_of_a_comment_leaves_out_what_its_kind_refuses() {
    let _gpu = crate::gpu();
    let rows = ["Edit text…", "Reply", "Mark with checkmark", "Copy text", "Properties…", "Delete"];
    let menu = |profile: UiProfile| {
        let mut h = with_comment(profile);
        let p = at(&h, 40.0, 265.0);
        click(&mut h, p, egui::PointerButton::Primary);
        click(&mut h, p, egui::PointerButton::Secondary);
        rows.map(|row| menu_shows(&h, row))
    };
    assert_eq!(menu(UiProfile::default()), [true; 6], "the default profile offers every row");
    // The rectangle's changes go; replying (comments) and copying its text stay.
    assert_eq!(menu(without(&[Feature::Shapes])), [false, true, false, true, false, false]);
    assert!(!menu(hiding(&["edit.copy"]))[3], "Copy text needs edit.copy");
}

#[test]
fn delete_leaves_a_comment_whose_kind_the_profile_refuses() {
    let _gpu = crate::gpu();
    let delete = |profile: UiProfile| {
        let mut h = with_comment(profile);
        let p = at(&h, 40.0, 265.0);
        click(&mut h, p, egui::PointerButton::Primary);
        assert!(!h.state().views[0].session.comments.selection().is_empty(), "a click selects it");
        h.key_press(egui::Key::Delete);
        h.run_steps(3);
        h
    };
    assert_eq!(comments(&delete(UiProfile::default())), 0, "the default profile deletes it");

    let h = delete(without(&[Feature::Shapes]));
    assert_eq!(comments(&h), 1, "the rectangle stays");
    assert!(!h.state().views[0].session.comments.selection().is_empty(), "still selected: the key did nothing");
    assert_eq!(support::shown_notice(&h), None, "it isn't offered, so nothing is refused either");
}

/// A sticky note to the right of the rectangle.
fn sticky_note() -> Edit {
    let shape = Shape::Note { at: [120.0, 280.0], icon: pdfcraft_engine::NoteIcon::Comment };
    Edit::AddAnnotation(NewAnnotation { page: 0, style: Style::default_for(&shape), shape, contents: "sticky".into(), author: "A".into() })
}

#[test]
fn delete_leaves_a_selection_that_holds_a_kind_the_profile_refuses() {
    let _gpu = crate::gpu();
    // The rectangle and a sticky note selected together. Without Shapes the note may change and the rectangle may
    // not, so the comment tool takes the key for the note.
    let delete = |profile: UiProfile| {
        let mut h = harness(profile, |app, ctx| {
            assert!(app.apply_edit(ctx, rectangle()));
            assert!(app.apply_edit(ctx, sticky_note()));
        });
        let p = at(&h, 40.0, 265.0);
        click(&mut h, p, egui::PointerButton::Primary);
        let (_, id) = h.state().active_ids().unwrap();
        let both: Vec<(usize, usize)> = h.state().session.get(id).unwrap().info.annotations.iter().map(|a| (a.page, a.index)).collect();
        assert_eq!(both.len(), 2, "the rectangle and the note");
        h.state_mut().views[0].session.comments.select_keys(&both);
        h.run_steps(2);
        h.key_press(egui::Key::Delete);
        h.run_steps(3);
        h
    };
    assert_eq!(comments(&delete(UiProfile::default())), 0, "the default profile deletes both");

    let h = delete(without(&[Feature::Shapes]));
    assert_eq!(comments(&h), 2, "the note stays with the rectangle");
    assert_eq!(h.state().views[0].session.comments.selection().len(), 2, "both still selected: the key did nothing");
    assert_eq!(support::shown_notice(&h), None, "nothing is refused either");
}

/// One 200×300 page with a group (`/RT /Group`, ISO 32000-2 §12.5.6.2): a rectangle, its primary, and an ink drawing
/// to its right, its member.
const GROUPED: &[u8] = b"%PDF-1.7
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 200 300] /Annots [4 0 R 5 0 R] >> endobj
4 0 obj << /Type /Annot /Subtype /Square /Rect [20 240 80 290] /T (A) /Contents (Primary) >> endobj
5 0 obj << /Type /Annot /Subtype /Ink /Rect [120 240 180 290] /InkList [[125 245 175 285]] /IRT 4 0 R /RT /Group >> endobj
trailer << /Root 1 0 R >>
%%EOF";

/// The group opened under `profile`, after a click on its drawing: the group is selected, and the drawing is the
/// member Delete takes.
fn group_picked(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        let ctx = egui::Context::default();
        app.set_option(&ctx, "language", "en").unwrap();
        app.open_bytes(&ctx, "group.pdf", None, GROUPED.to_vec()).unwrap();
        app.set_profile(profile);
        app
    });
    h.run_steps(6);
    let p = at(&h, 150.0, 265.0);
    click(&mut h, p, egui::PointerButton::Primary);
    assert_eq!(h.state().views[0].session.comments.selection(), vec![(0, 0)], "a click on the drawing selects its group");
    h
}

#[test]
fn delete_leaves_a_group_member_whose_kind_the_profile_refuses() {
    let _gpu = crate::gpu();
    // Without Ink the rectangle may change and the drawing may not. The page menu's Delete, which takes the member
    // clicked, greys.
    let menu_deletes = |profile: UiProfile| {
        let mut h = group_picked(profile);
        let p = at(&h, 150.0, 265.0);
        click(&mut h, p, egui::PointerButton::Secondary);
        assert!(menu_shows(&h, "Delete"), "the rectangle may change");
        h.query_all_by(|n| n.role() == Role::MenuItem && n.label().as_deref() == Some("Delete") && !n.is_disabled()).next().is_some()
    };
    assert!(menu_deletes(UiProfile::default()), "the default profile deletes the drawing");
    assert!(!menu_deletes(without(&[Feature::Ink])), "without Ink the drawing stays");

    // The Delete key, which the comment tool takes while the rectangle may change.
    let mut h = group_picked(UiProfile::default());
    h.key_press(egui::Key::Delete);
    h.run_steps(3);
    let (_, id) = h.state().active_ids().unwrap();
    let left: Vec<String> = h.state().session.get(id).unwrap().info.annotations.iter().map(|a| a.subtype.clone()).collect();
    assert_eq!(left, ["Square"], "the default profile deletes the drawing clicked");

    let mut h = group_picked(without(&[Feature::Ink]));
    h.key_press(egui::Key::Delete);
    h.run_steps(3);
    assert_eq!(comments(&h), 2, "the drawing stays");
    assert_eq!(h.state().views[0].session.comments.selection(), vec![(0, 0)], "still selected: the key did nothing");
    assert_eq!(support::shown_notice(&h), None, "nothing is refused either");
}

#[test]
fn a_pop_up_closes_only_while_the_profile_lets_its_comment_change() {
    let _gpu = crate::gpu();
    // The rectangle's pop-up window, open: closing it changes the rectangle.
    let close_enabled = |profile: UiProfile| {
        let h = harness(profile, |app, ctx| {
            assert!(app.apply_edit(ctx, rectangle()));
            let (_, id) = app.active_ids().unwrap();
            let index = app.session.get(id).unwrap().info.annotations[0].index;
            assert!(app.apply_edit(ctx, Edit::SetAnnotationPopup { page: 0, index, rect: None, open: Some(true) }));
        });
        // The window is a group labelled with its comment's kind and author.
        let windows: Vec<egui::Rect> =
            h.query_all_by(|n| n.role() == Role::Group && n.label().is_some_and(|l| l.ends_with("– A"))).map(|n| n.rect()).collect();
        assert_eq!(windows.len(), 1, "the rectangle's pop-up window");
        let close = h.query_all_by_label("Close").find(|n| windows[0].contains(n.rect().center())).expect("the window's Close");
        !egui_kittest::kittest::NodeT::accesskit_node(&close).is_disabled()
    };
    assert!(close_enabled(UiProfile::default()), "the default profile closes it");
    assert!(!close_enabled(without(&[Feature::Shapes])), "without Shapes the rectangle's window stays open");
}

#[test]
fn the_comments_panel_options_follow_their_commands() {
    let _gpu = crate::gpu();
    let options = |profile: UiProfile| {
        let mut h = with_comment(profile);
        h.get_by_label("More options").click();
        h.run_steps(3);
        (count(&h, "Import comments…"), count(&h, "Export all to data file…"))
    };
    assert_eq!(options(UiProfile::default()), (1, 1));
    assert_eq!(options(hiding(&["comment.import"])), (0, 1));
}

#[test]
fn attachments_are_saved_or_opened_only_when_the_profile_allows_it() {
    let _gpu = crate::gpu();
    let action = |profile: UiProfile, open: bool| {
        let mut h = harness(profile, |_, _| {});
        let (_, id) = h.state().active_ids().unwrap();
        let ctx = h.ctx.clone();
        h.state_mut().attachment_action(&ctx, id, 0, open);
        h.run_steps(2);
        support::shown_notice(&h)
    };
    assert_eq!(action(UiProfile::default(), false), None, "no such file: nothing to say");
    assert_eq!(action(without(&[Feature::Download]), false).as_deref(), Some("Not allowed"));
    assert_eq!(action(hiding(&["file.open"]), true).as_deref(), Some("Not allowed"));
}

#[test]
fn the_measuring_panel_hides_refused_tools_and_arms_the_others_directly() {
    let _gpu = crate::gpu();
    let panel = |profile: UiProfile| {
        let mut h = harness(profile, |_, _| {});
        h.set_option("left", "open").unwrap();
        h.set_option("tool", "measure").unwrap();
        h.run_steps(6);
        h
    };
    let mut h = panel(UiProfile::default());
    assert_eq!((count(&h, "Distance"), count(&h, "Apply scale"), count(&h, "Export measurements as CSV")), (1, 1, 1));
    h.get_by_label("Area").click();
    h.run_steps(3);
    assert!(matches!(h.state().quick_tool, QuickTool::Measure(_)), "the default profile arms it at once");

    let h = panel(hiding(&["measure.distance", "measure.scale", "measure.export"]));
    assert_eq!((count(&h, "Distance"), count(&h, "Apply scale"), count(&h, "Export measurements as CSV")), (0, 0, 0));
    assert_eq!(count(&h, "Area"), 1, "the other tools stay");
}

#[test]
fn custom_stamps_are_managed_only_while_the_profile_allows_it() {
    let _gpu = crate::gpu();
    let create = |profile: UiProfile| {
        let mut h = harness(profile, |_, _| {});
        h.set_option("left", "open").unwrap();
        h.set_option("tool", "stamp").unwrap();
        h.run_steps(4);
        count(&h, "Create custom stamp…")
    };
    assert_eq!(create(UiProfile::default()), 1);
    let mut kept = UiProfile::default();
    kept.hidden.insert(parts::STAMPS_CUSTOM.to_string());
    assert_eq!(create(kept), 0);
}

#[test]
fn fill_and_sign_leaves_out_refused_signature_entries() {
    let _gpu = crate::gpu();
    let entries = |profile: UiProfile| {
        let mut h = harness(profile, |_, _| {});
        h.set_option("left", "open").unwrap();
        h.set_option("tool", "fill_sign").unwrap();
        h.run_steps(4);
        (count(&h, "Add signature"), count(&h, "Add initials"))
    };
    assert_eq!(entries(UiProfile::default()), (1, 1));
    assert_eq!(entries(hiding(&["sign.fill.initials"])), (1, 0));
}

#[test]
fn reshaping_a_line_needs_the_shapes_feature() {
    let _gpu = crate::gpu();
    let line = || {
        let shape = Shape::Line { from: [20.0, 20.0], to: [80.0, 20.0], start: LineEnding::None, end: LineEnding::None };
        Edit::AddAnnotation(NewAnnotation { page: 0, style: Style::default_for(&shape), shape, contents: String::new(), author: "A".into() })
    };
    // Comments stay on without Shapes: reshaping goes by the line's own kind, as resizing does.
    for (profile, allowed) in [(UiProfile::default(), true), (without(&[Feature::Shapes]), false)] {
        let mut h = harness(profile, move |app, ctx| assert!(app.apply_edit(ctx, line())));
        let (_, id) = h.state().active_ids().unwrap();
        let index = h.state().session.get(id).unwrap().info.annotations[0].index;
        let reshape = Edit::ReshapeAnnotation { page: 0, index, points: vec![[20.0, 20.0], [90.0, 60.0]] };
        let ctx = h.ctx.clone();
        assert_eq!(h.state_mut().apply_edit(&ctx, reshape), allowed, "reshape with Shapes {}", if allowed { "on" } else { "off" });
    }
}

#[test]
fn delete_leaves_a_locked_comment_with_the_default_profile_too() {
    // Deliberate: the menus already grey Delete for a locked comment; the key agrees.
    let _gpu = crate::gpu();
    let mut h = with_comment(UiProfile::default());
    let ctx = h.ctx.clone();
    assert!(h.state_mut().apply_edit(&ctx, Edit::LockAnnotation { page: 0, index: 0, locked: true }));
    h.run_steps(2);
    let p = at(&h, 40.0, 265.0);
    click(&mut h, p, egui::PointerButton::Primary);
    h.key_press(egui::Key::Delete);
    h.run_steps(3);
    assert_eq!(comments(&h), 1, "a locked comment stays");
}

/// One 200×300 page with a stroked path from (40, 40) to (160, 40) to (160, 200).
fn drawing() -> Vec<u8> {
    let content = "40 40 m 160 40 l 160 200 l S";
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /Contents 4 0 R >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
    ];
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

#[test]
fn measuring_snaps_to_the_drawing_only_while_snapping_is_allowed() {
    let _gpu = crate::gpu();
    // The first point of a distance measured just off the path's corner (40, 40).
    let first_point = |profile: UiProfile| {
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
            support::install_runtime(&cc.egui_ctx);
            let mut app = support::test_app(support::host());
            let ctx = egui::Context::default();
            app.set_option(&ctx, "language", "en").unwrap();
            app.open_bytes(&ctx, "drawing.pdf", None, drawing()).unwrap();
            app.set_option(&ctx, "left", "closed").unwrap();
            app.set_option(&ctx, "panel", "none").unwrap();
            app.set_option(&ctx, "zoom", "100").unwrap();
            app.set_profile(profile);
            app
        });
        h.run_steps(6);
        h.set_option("quick", "measure-distance").unwrap();
        h.run_steps(2);
        let p = at(&h, 41.0, 41.0);
        click(&mut h, p, egui::PointerButton::Primary);
        h.run_steps(3);
        let p = *h.state().views[0].session.measure.points.first().expect("a point measured");
        ((p[0] - 40.0).powi(2) + (p[1] - 40.0).powi(2)).sqrt()
    };
    assert!(first_point(UiProfile::default()) < 1e-6, "snapped to the corner");
    assert!(first_point(hiding(&["measure.snap"])) > 0.5, "where the pointer is");
}

#[test]
fn changing_the_saved_signature_follows_the_legacy_flags() {
    let commands = ["sign.fill.signature.change", "sign.fill.signature.remove", "sign.fill.initials.change", "sign.fill.initials.remove"];
    let read_only = UiProfile { read_only: true, ..UiProfile::default() };
    for id in commands {
        assert!(UiProfile::default().allows_id(id), "{id}");
        assert!(UiProfile { comments_only: true, ..UiProfile::default() }.allows_id(id), "{id}: Fill & Sign is a comment feature");
        assert!(!read_only.allows_id(id), "{id} in a view-only profile");
    }
    // The signature pad has nothing left to offer in a view-only profile.
    let _gpu = crate::gpu();
    let mut h = harness(UiProfile::default(), |_, _| {});
    h.set_option("dialog", "signature").unwrap();
    h.run_steps(3);
    assert!(support::dialog_open(&h));
    h.state_mut().set_profile(read_only);
    h.run_steps(2);
    assert!(!support::dialog_open(&h));
}

#[test]
fn create_custom_stamp_closes_when_custom_stamps_are_no_longer_managed() {
    let _gpu = crate::gpu();
    let mut png = Vec::new();
    image::RgbImage::from_pixel(60, 20, image::Rgb([20, 120, 220])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    let shown = |h: &Harness<'_, PdfCraftApp>| h.query_by_role_and_label(Role::Dialog, "Create Custom Stamp").is_some();
    let mut kept = UiProfile::default();
    kept.hidden.insert(parts::STAMPS_CUSTOM.to_string());
    for (profile, open) in [(UiProfile::default(), true), (kept, false), (hiding(&["comment.stamp"]), false)] {
        let mut h = harness(UiProfile::default(), |_, _| {});
        let ctx = h.ctx.clone();
        h.state_mut().start_custom_stamp(&ctx, "logo.png".into(), png.clone());
        h.run_steps(2);
        assert!(shown(&h));
        h.state_mut().set_profile(profile);
        h.run_steps(3);
        assert_eq!(shown(&h), open);
    }
}
