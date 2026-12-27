//! The UI profile on what pdfcraft added after 0.18.1: split view, copying and pasting comments, a portfolio's
//! initial document, the toolbar's Crop, locking Fill & Sign marks and a field's custom calculation script. What the
//! profile refuses is refused however it is asked for; the default profile changes nothing.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_engine::{Edit, NewAnnotation, Shape, Style};
use pdfcraft_ui_egui::PdfCraftApp;
use pdfcraft_ui_egui::features::Feature;
use pdfcraft_ui_egui::profile::UiProfile;

use crate::support;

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

fn rectangle() -> Edit {
    let shape = Shape::Rectangle { rect: [10.0, 10.0, 50.0, 50.0] };
    Edit::AddAnnotation(NewAnnotation { page: 0, style: Style::default_for(&shape), shape, contents: "note".into(), author: "A".into() })
}

fn ctx() -> egui::Context {
    egui::Context::default()
}

/// A two-page document under `profile`.
fn app(profile: UiProfile) -> PdfCraftApp {
    let mut app = support::inline_app();
    app.set_option(&ctx(), "language", "en").unwrap();
    app.open_bytes(&ctx(), "doc.pdf", None, fixture(2)).unwrap();
    app.set_profile(profile);
    app
}

/// [`app`] with one rectangle comment, selected (added before the profile is set).
fn with_comment(profile: UiProfile) -> PdfCraftApp {
    let mut app = app(UiProfile::default());
    assert!(app.apply_edit(&ctx(), rectangle()));
    let (_, id) = app.active_ids().unwrap();
    let index = app.session.get(id).unwrap().info.annotations[0].index;
    app.views[0].session.comments.select_only((0, index));
    app.set_profile(profile);
    app
}

fn comments(app: &PdfCraftApp) -> usize {
    let (_, id) = app.active_ids().unwrap();
    app.session.get(id).unwrap().info.annotations.len()
}

fn hiding(ids: &[&str]) -> UiProfile {
    UiProfile { hidden: ids.iter().map(|s| s.to_string()).collect(), ..UiProfile::default() }
}

/// Every feature but `off`.
fn without(off: &[Feature]) -> UiProfile {
    UiProfile { features: Some(Feature::ALL.into_iter().filter(|f| !off.contains(f)).collect()), ..UiProfile::default() }
}

/// The copied comments of a document with one comment, as XFDF.
fn copied() -> String {
    let mut source = with_comment(UiProfile::default());
    assert!(source.copy_selected_comments(0));
    source.comment_clipboard.as_ref().unwrap().xfdf.clone()
}

#[test]
fn copying_comments_needs_comment_copy() {
    let mut app = with_comment(UiProfile::default());
    assert!(app.copy_selected_comments(0), "the default profile copies the selected comment");
    assert!(app.comment_clipboard.is_some());

    // Copy goes through copy_selected_comments too: refused, it leaves the key to the page's text.
    let mut app = with_comment(hiding(&["comment.copy"]));
    assert!(!app.copy_selected_comments(0));
    app.execute(&ctx(), "comment.copy");
    assert!(app.comment_clipboard.is_none(), "nothing reaches the clipboard");
}

#[test]
fn pasting_comments_needs_comment_paste_and_comments() {
    let xfdf = copied();
    let at = Some((0, [100.0, 150.0]));

    let mut app = with_comment(UiProfile::default());
    assert!(app.paste_comments(&ctx(), 0, Some(xfdf.clone()), at));
    assert_eq!(comments(&app), 2, "the default profile pastes the copy");

    // A pasted XFDF text and the page's menu both come through paste_comments.
    let mut app = with_comment(hiding(&["comment.paste"]));
    assert!(!app.paste_comments(&ctx(), 0, Some(xfdf.clone()), at));
    assert_eq!(comments(&app), 1, "hidden by id");

    let mut app = with_comment(without(&[Feature::Comments]));
    assert!(!app.paste_comments(&ctx(), 0, Some(xfdf), at));
    assert_eq!(comments(&app), 1, "refused with the comments feature");
}

#[test]
fn pasted_comments_need_each_kind_they_hold() {
    // The copied comment is a rectangle: a shape.
    let xfdf = copied();
    let at = Some((0, [100.0, 150.0]));
    let mut app = with_comment(without(&[Feature::Shapes]));
    assert!(!app.paste_comments(&ctx(), 0, Some(xfdf.clone()), at), "comments on, shapes off");
    assert_eq!(comments(&app), 1);
    let mut app = with_comment(UiProfile { features: Some([Feature::Comments, Feature::Shapes].into_iter().collect()), ..UiProfile::default() });
    assert!(app.paste_comments(&ctx(), 0, Some(xfdf), at));
    assert_eq!(comments(&app), 2, "comments and shapes on");
}

#[test]
fn a_pasted_reply_of_another_kind_needs_its_kind_too() {
    // A "reply" whose comment isn't pasted with it stands alone, as the square it is.
    let xfdf = r#"<?xml version="1.0"?><xfdf xmlns="http://ns.adobe.com/xfdf/"><annots><text page="0" rect="10,10,30,30" name="t"/><square page="0" rect="50,50,90,90" name="s" inreplyto="gone"/></annots></xfdf>"#;
    let review = UiProfile { features: Some([Feature::Comments, Feature::Markup].into_iter().collect()), ..UiProfile::default() };
    let mut app = with_comment(review);
    assert!(!app.paste_comments(&ctx(), 0, Some(xfdf.to_owned()), Some((0, [100.0, 150.0]))), "comments and markup only");
    // Nor when the edit reaches apply_edit another way.
    assert!(!app.apply_edit(&ctx(), Edit::PasteComments { xfdf: xfdf.to_owned(), page: 0, offset: Some([0.0, 0.0]) }));
    assert_eq!(comments(&app), 1);
}

#[test]
fn comments_only_takes_the_new_comment_edits() {
    let xfdf = copied();
    let mut app = with_comment(UiProfile { comments_only: true, ..UiProfile::default() });
    assert!(app.paste_comments(&ctx(), 0, Some(xfdf), Some((0, [100.0, 150.0]))), "a paste is a comment edit");
    let (_, id) = app.active_ids().unwrap();
    let index = app.session.get(id).unwrap().info.annotations[0].index;
    assert!(app.apply_edit(&ctx(), Edit::SetAnnotationPopup { page: 0, index, rect: None, open: Some(true) }), "so is opening a pop-up");
    assert!(app.apply_edit(&ctx(), Edit::PartOpacity { page: 0, index, fill: Some(0.5), text: None }), "and a part's opacity");
    let range = Edit::SetMarkupRange { page: 0, index, quads: Vec::new() };
    let group = Edit::MeasurementGroup(pdfcraft_engine::measure::groups::GroupEdit::Add { name: "Plan".into() });
    for edit in [range, group] {
        assert!(pdfcraft_ui_egui::profile::is_comment_edit(&edit), "{edit:?} changes comments only");
    }
}

#[test]
fn split_view_is_the_apps() {
    // The SDK never turns the app feature on: split view is one of its tab layouts.
    let mut refused = app(without(&[Feature::App]));
    refused.execute(&ctx(), "view.split");
    assert!(refused.panes.split.is_none(), "no split without the app feature");

    let mut hidden = app(hiding(&["view.split"]));
    hidden.execute(&ctx(), "view.split");
    assert!(hidden.panes.split.is_none(), "no split when the command is hidden");
    // The tab menu's Split right splits through split_tab.
    hidden.split_tab(&ctx(), 0, false);
    assert!(hidden.panes.split.is_none(), "nor from the tab menu");

    let mut default = app(UiProfile::default());
    default.execute(&ctx(), "view.split");
    assert!(default.panes.split.is_some(), "the default profile splits");
}

/// Drag the tab of `name` and let go at `to`, as upstream's split view tests do.
fn drag_tab(h: &mut Harness<'static, PdfCraftApp>, name: &str, to: egui::Pos2) {
    let from = h.get_by_role_and_label(egui::accesskit::Role::Tab, name).rect().center();
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    h.event(egui::Event::PointerMoved(from));
    h.event(button(from, true));
    h.run_steps(1);
    for k in 1..=8 {
        h.event(egui::Event::PointerMoved(from.lerp(to, k as f32 / 8.0)));
        h.run_steps(1);
    }
    h.event(button(to, false));
    h.run_steps(3);
}

#[test]
fn a_tab_dropped_on_the_page_area_splits_only_with_split_view() {
    let _gpu = crate::gpu();
    for (profile, splits) in [(UiProfile::default(), true), (hiding(&["view.split"]), false)] {
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
            support::install_runtime(&cc.egui_ctx);
            let mut app = support::inline_app();
            app.set_option(&ctx(), "language", "en").unwrap();
            for name in ["one.pdf", "two.pdf"] {
                app.open_bytes(&ctx(), name, None, fixture(3)).unwrap();
            }
            app.set_profile(profile);
            app
        });
        h.run_steps(4);
        // On the right half of the page area, where the default profile splits right with the tab.
        let page = h.state().views.last().expect("two tabs").viewport_rect();
        drag_tab(&mut h, "one.pdf", egui::pos2(page.right() - 120.0, page.center().y));
        assert_eq!(h.state().panes.split.is_some(), splits, "split view allowed: {splits}");
        if !splits {
            assert_eq!(h.state().views.len(), 2, "both tabs stay");
            assert!(h.state().views.iter().all(|v| v.place() == pdfcraft_ui_egui::panes::Place::Main), "on the main strip");
        }
    }
}

/// The app with `pdf` opened under `profile`, after a few frames.
fn harness(profile: UiProfile, name: &'static str, pdf: Vec<u8>) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        app.set_option(&ctx(), "language", "en").unwrap();
        app.set_profile(profile);
        app.open_bytes(&ctx(), name, None, pdf).unwrap();
        app
    });
    h.run_steps(6);
    h
}

/// A one-page portfolio presenting `form.pdf` (`/Collection /D`), a one-page PDF.
fn portfolio() -> Vec<u8> {
    let page = fixture(1);
    let objs: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R /Collection << /D (form.pdf) /View /T >> /Names << /EmbeddedFiles << /Names [(form.pdf) 5 0 R] >> >> >>"
            .to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> >>".to_vec(),
        [format!("<< /Type /EmbeddedFile /Length {} >>\nstream\n", page.len()).as_bytes(), &page, b"\nendstream"].concat(),
        b"<< /Type /Filespec /F (form.pdf) /UF (form.pdf) /EF << /F 4 0 R >> >>".to_vec(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offsets {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

/// The names of the open documents, and the active one's.
fn tabs(h: &Harness<'static, PdfCraftApp>) -> (Vec<String>, Option<String>) {
    let s = h.state();
    let name = |i: usize| s.views.get(i).and_then(|v| s.session.get(v.id)).map(|d| d.name.clone());
    ((0..s.views.len()).filter_map(name).collect(), s.active.and_then(name))
}

#[test]
fn a_portfolio_opens_its_initial_document_only_where_documents_open_in_tabs() {
    let _gpu = crate::gpu();
    let h = harness(UiProfile::default(), "portfolio.pdf", portfolio());
    assert_eq!(tabs(&h), (vec!["portfolio.pdf".into(), "form.pdf".into()], Some("form.pdf".into())), "the default profile presents it");
    // The SDK's profiles leave the app off: the portfolio stays the document shown (and the one
    // the host works on).
    let h = harness(without(&[Feature::App]), "portfolio.pdf", portfolio());
    assert_eq!(tabs(&h), (vec!["portfolio.pdf".into()], Some("portfolio.pdf".into())));
    // Opening it is opening a file, as an attachment's Open in a new tab is: a profile that refuses File ▸ Open keeps
    // the portfolio shown too.
    let h = harness(hiding(&["file.open"]), "portfolio.pdf", portfolio());
    assert_eq!(tabs(&h), (vec!["portfolio.pdf".into()], Some("portfolio.pdf".into())));
}

#[test]
fn the_toolbar_crop_button_needs_page_organization() {
    let _gpu = crate::gpu();
    let crop = |h: &Harness<'static, PdfCraftApp>| h.query_all_by_label("Crop pages").count();
    assert!(crop(&harness(UiProfile::default(), "doc.pdf", fixture(2))) > 0, "the default profile offers it");
    assert_eq!(crop(&harness(without(&[Feature::Pages]), "doc.pdf", fixture(2))), 0, "hidden, not greyed");
}

/// One 300×400 page whose content stream is `content`, with Helvetica as `/F1`.
fn page_pdf(content: &str) -> Vec<u8> {
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}endstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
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

/// The app under `profile` with `pdf` open as `doc.pdf` at 150%, the side panels closed, after a few frames. The
/// document's file is `path`, on a host that keeps what a save writes.
fn page_harness(profile: UiProfile, pdf: Vec<u8>, path: Option<String>) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host_with_files(craft::host::ScriptedFiles::new()));
        app.set_option(&ctx(), "language", "en").unwrap();
        app.open_bytes(&ctx(), "doc.pdf", path, pdf).unwrap();
        for (key, value) in [("left", "closed"), ("panel", "none"), ("zoom", "150")] {
            app.set_option(&ctx(), key, value).unwrap();
        }
        app.set_profile(profile);
        app
    });
    h.run_steps(8);
    h
}

/// The screen point of (`x`, `y`) in the user space of page 1, a 300×400 page shown upright.
fn page_point(h: &Harness<'static, PdfCraftApp>, x: f32, y: f32) -> egui::Pos2 {
    let r = h.state().views[0].page_screen_rect(0).expect("page 1 on screen");
    egui::pos2(r.min.x + r.width() * x / 300.0, r.min.y + r.height() * (1.0 - y / 400.0))
}

/// A click at `at`, as a link is clicked.
fn click_at(h: &mut Harness<'static, PdfCraftApp>, at: egui::Pos2) {
    h.hover_at(at);
    h.run_steps(2);
    h.drag_at(at);
    h.drop_at(at);
    h.run_steps(4);
}

/// A press and a release at `at` a frame apart, as a Fill & Sign tool places what it holds.
fn place_at(h: &mut Harness<'static, PdfCraftApp>, at: egui::Pos2) {
    h.hover_at(at);
    h.run_steps(1);
    h.drag_at(at);
    h.run_steps(1);
    h.drop_at(at);
    h.run_steps(3);
}

#[test]
fn locking_fill_and_sign_marks_needs_flattening() {
    let _gpu = crate::gpu();
    // Preferences' Fill & Sign page offers locking only with flattening.
    let shows = |profile: UiProfile| {
        let mut h = harness(profile, "doc.pdf", fixture(1));
        h.state_mut().open_preferences();
        h.run_steps(4);
        h.query_all_by_label("Flatten Fill & Sign when saving").count()
    };
    assert_eq!(shows(UiProfile::default()), 1, "the default profile offers it");
    assert_eq!(shows(without(&[Feature::Flatten])), 0, "not without flattening");

    // On the page: a signature placed with Fill & Sign is offered Lock now, the first save asks whether to lock it, a
    // save with the preference on locks it, and the Fill & Sign panel has the preference. Without flattening none of
    // them shows, and Lock now and the preference, reached anyway, leave the signature as it is.
    let marks = |h: &Harness<'static, PdfCraftApp>| {
        let s = h.state();
        s.session.get(s.views[0].id).map_or(0, |d| d.info.annotations.iter().filter(|a| a.fill_sign).count())
    };
    let place = |h: &mut Harness<'static, PdfCraftApp>| {
        h.state_mut().signature = Some(craft::review::SavedSignature::Typed("Ada Lovelace".into()));
        let ctx = h.ctx.clone();
        h.state_mut().execute(&ctx, "sign.fill.signature");
        h.run_steps(2);
        let at = page_point(h, 40.0, 300.0);
        place_at(h, at);
        h.run_steps(2);
    };
    // What the notice's Lock now queues.
    let lock_now = |h: &mut Harness<'static, PdfCraftApp>| {
        h.state_mut().views[0].pending_action = Some(pdfcraft_ui_egui::canvas::ViewAction::LockSignatures);
        h.run_steps(3);
    };
    let save = |h: &mut Harness<'static, PdfCraftApp>| {
        let ctx = h.ctx.clone();
        let saved = h.state_mut().save_active(&ctx, pdfcraft_ui_egui::SaveTarget::InPlace);
        h.run_steps(2);
        saved
    };
    // The preference in the Fill & Sign panel's Sign yourself section.
    let panel_offers = |h: &mut Harness<'static, PdfCraftApp>| {
        h.state_mut().left = pdfcraft_ui_egui::LeftPanel::Tool("fill_sign");
        h.state_mut().set_left_open(true);
        h.run_steps(3);
        assert!(h.query_all_by_label("Use signature").next().is_some(), "the Fill & Sign panel shows");
        h.query_all_by_label("Lock into the page when saving").count()
    };
    let question = "Lock your signature into the page?";
    let out = |name: &str| std::env::temp_dir().join(format!("free-pdf-sdk-lock-{name}-{}.pdf", std::process::id()));

    let path = out("default");
    let mut h = page_harness(UiProfile::default(), page_pdf("q Q\n"), Some(path.to_string_lossy().into_owned()));
    place(&mut h);
    assert_eq!(marks(&h), 1);
    assert_eq!(h.query_all_by_label("Lock now").count(), 1, "the default profile offers Lock now");
    assert!(!save(&mut h), "the first save asks");
    h.get_by_role_and_label(egui::accesskit::Role::Dialog, question);
    h.get_by_label("Keep editable").click();
    h.run_steps(3);
    assert_eq!(marks(&h), 1, "kept editable");
    lock_now(&mut h);
    assert_eq!(marks(&h), 0, "Lock now locks it into the page");
    let ctx = h.ctx.clone();
    assert!(h.state_mut().execute(&ctx, "edit.undo"));
    h.run_steps(3);
    assert_eq!(marks(&h), 1);
    h.state_mut().flatten_fill_sign_on_save = true;
    assert!(save(&mut h));
    assert_eq!(marks(&h), 0, "a save with the preference on locks it");
    assert_eq!(panel_offers(&mut h), 1, "the default profile offers the preference in the panel");
    let _ = std::fs::remove_file(&path);

    let path = out("without-flattening");
    let mut h = page_harness(without(&[Feature::Flatten]), page_pdf("q Q\n"), Some(path.to_string_lossy().into_owned()));
    place(&mut h);
    assert_eq!(marks(&h), 1, "placing a signature needs no flattening");
    assert_eq!(h.query_all_by_label("Lock now").count(), 0, "no Lock now");
    assert!(save(&mut h), "the save asks nothing");
    assert_eq!(h.query_all_by_label(question).count(), 0);
    lock_now(&mut h);
    assert_eq!(marks(&h), 1, "Lock now reached anyway locks nothing");
    assert_eq!(support::shown_notice(&h).as_deref(), Some("Not allowed"));
    h.state_mut().flatten_fill_sign_on_save = true;
    assert!(save(&mut h));
    assert_eq!(marks(&h), 1, "a save with the preference on locks nothing");
    assert_eq!(panel_offers(&mut h), 0, "the panel leaves the preference out");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn page_text_addresses_are_links_only_while_web_links_open() {
    let _gpu = crate::gpu();
    let shows = |profile: UiProfile| {
        let mut h = harness(profile, "doc.pdf", fixture(1));
        h.state_mut().open_preferences();
        h.run_steps(4);
        h.query_all_by_label("Open web and email addresses written in the page text").count()
    };
    assert_eq!(shows(UiProfile::default()), 1, "the default profile offers the preference");
    assert_eq!(shows(UiProfile { external_links: Some(false), ..UiProfile::default() }), 0, "not with web links off");

    // On the page, an address written as text is a link while web links open: a click asks to open it (once the
    // page's text has arrived), and the pointer is a hand over it. With web links off it is text: no hand, and a click
    // neither asks to open it nor is refused as a link click.
    let pdf = page_pdf("BT /F1 14 Tf 40 350 Td (https://example.com/written-address) Tj ET\n");
    let mut h = page_harness(UiProfile::default(), pdf, None);
    let asked = support::step_until(&mut h, |h| {
        let at = page_point(h, 150.0, 354.0);
        click_at(h, at);
        h.state().pending_link.is_some()
    });
    assert!(asked, "a click on the address asks to open it");
    h.get_by_label("Cancel").click();
    h.run_steps(4);
    assert!(h.state().pending_link.is_none());
    let hand = |h: &mut Harness<'static, PdfCraftApp>| {
        let at = page_point(h, 150.0, 354.0);
        h.hover_at(at);
        h.run_steps(2);
        h.output().platform_output.cursor_icon == egui::CursorIcon::PointingHand
    };
    assert!(hand(&mut h), "a link while web links open");
    h.state_mut().set_profile(UiProfile { external_links: Some(false), ..UiProfile::default() });
    h.run_steps(2);
    assert!(!hand(&mut h), "text with web links off");
    let at = page_point(&h, 150.0, 354.0);
    click_at(&mut h, at);
    assert!(h.state().pending_link.is_none(), "a click asks nothing");
    assert_ne!(support::shown_notice(&h).as_deref(), Some("Not allowed"), "nor is it refused as a link click");
}

/// [`with_comment`] with `xfdf` hanging on the pointer, pasted under the default profile with no point given (as Cmd+V
/// pastes), then `profile` set.
fn with_paste_hanging(xfdf: &str, profile: UiProfile) -> PdfCraftApp {
    let mut app = with_comment(UiProfile::default());
    assert!(app.paste_comments(&ctx(), 0, Some(xfdf.to_owned()), None), "the copy hangs on the pointer");
    assert!(app.views[0].session.comments.paste.is_some());
    app.set_profile(profile);
    app
}

#[test]
fn a_paste_left_hanging_is_let_go_once_the_profile_refuses_it() {
    // Its next click would paste it: a profile that refuses pasting it lets it go, as Escape does. The copy is a
    // rectangle, a shape.
    let xfdf = copied();
    for profile in [hiding(&["comment.paste"]), without(&[Feature::Comments]), without(&[Feature::Shapes])] {
        let app = with_paste_hanging(&xfdf, profile.clone());
        assert!(app.views[0].session.comments.paste.is_none(), "let go under {profile:?}");
    }
    // Comments only takes comments, not redaction marks: a bundle holding one goes, though no feature is off.
    let redact =
        r#"<?xml version="1.0"?><xfdf xmlns="http://ns.adobe.com/xfdf/"><annots><redact page="0" rect="10,10,40,40" name="r"/></annots></xfdf>"#;
    let app = with_paste_hanging(redact, UiProfile { comments_only: true, ..UiProfile::default() });
    assert!(app.views[0].session.comments.paste.is_none(), "a redaction mark under comments only");
    // What the profile still lets paste stays on the pointer: the default profile, another command hidden, and the
    // rectangle under comments only.
    for profile in [UiProfile::default(), hiding(&["edit.find"]), UiProfile { comments_only: true, ..UiProfile::default() }] {
        let app = with_paste_hanging(&xfdf, profile.clone());
        assert!(app.views[0].session.comments.paste.is_some(), "still hanging under {profile:?}");
    }
}

/// The click that would place copied comments hanging on the pointer pastes nothing once the profile hides Paste
/// comments, and places them as pdfcraft does while the profile still allows it.
#[test]
fn a_click_pastes_no_hanging_copy_once_the_profile_hides_comment_paste() {
    let _gpu = crate::gpu();
    let xfdf = copied();
    for (profile, pasted) in [(hiding(&["comment.paste"]), 0), (UiProfile::default(), 1)] {
        let mut h = page_harness(UiProfile::default(), page_pdf("q Q\n"), None);
        let ctx = h.ctx.clone();
        assert!(h.state_mut().paste_comments(&ctx, 0, Some(xfdf.clone()), None), "the copy hangs on the pointer");
        h.state_mut().set_profile(profile.clone());
        let at = page_point(&h, 150.0, 200.0);
        place_at(&mut h, at);
        assert_eq!(comments(h.state()), pasted, "pasted under {profile:?}");
    }
}
