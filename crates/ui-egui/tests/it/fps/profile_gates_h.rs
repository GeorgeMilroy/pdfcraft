//! Review findings from the update to pdfcraft 0.21: the default profile changes nothing (Home's Recommended tools,
//! an unreadable paste, cutting pages), a Hide action fills the form rather than running JavaScript, steps the engine
//! takes outside `apply_edit` can be undone under a profile that limits features, and dragging a mixed comment
//! selection moves what the profile allows.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_engine::{Edit, NewAnnotation, Shape, Style};
use pdfcraft_ui_egui::PdfCraftApp;
use pdfcraft_ui_egui::features::{Feature, FeatureSet};
use pdfcraft_ui_egui::profile::UiProfile;

use crate::support;

/// A PDF of `objs` (object 1 the catalog).
fn pdf(objs: &[String]) -> Vec<u8> {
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

/// `n` blank pages (200 × 300).
fn pages(n: usize) -> Vec<u8> {
    let mut objs: Vec<String> = vec!["<< /Type /Catalog /Pages 2 0 R >>".into()];
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 3 + i)).collect();
    objs.push(format!("<< /Type /Pages /Kids [{}] /Count {n} /MediaBox [0 0 200 300] >>", kids.join(" ")));
    for _ in 0..n {
        objs.push("<< /Type /Page /Parent 2 0 R >>".into());
    }
    pdf(&objs)
}

/// A text field `name` and two buttons whose PDF Hide actions hide it ("hide") and show it again ("show"); no
/// script anywhere.
fn show_hide() -> Vec<u8> {
    pdf(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R 5 0 R 6 0 R] /DA (/Helv 0 Tf 0 g) >> >>".into(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>".into(),
        "<< /Type /Page /Parent 2 0 R /Annots [4 0 R 5 0 R 6 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /F 4 /Rect [20 340 280 360] /P 3 0 R >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (hide) /Rect [20 300 100 320] /P 3 0 R /A << /S /Hide /T (name) >> >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (show) /Rect [120 300 200 320] /P 3 0 R /A << /S /Hide /T 4 0 R /H false >> >>"
            .into(),
    ])
}

fn ctx() -> egui::Context {
    egui::Context::default()
}

fn hiding(ids: &[&str]) -> UiProfile {
    UiProfile { hidden: ids.iter().map(|s| s.to_string()).collect(), ..UiProfile::default() }
}

/// Every feature but `off`.
fn without(off: &[Feature]) -> UiProfile {
    UiProfile { features: Some(Feature::ALL.into_iter().filter(|f| !off.contains(f)).collect()), ..UiProfile::default() }
}

/// The app on Home, or with `doc` open, under `profile` (`setup` runs after the profile is set), after a few frames.
fn harness(profile: UiProfile, doc: Option<Vec<u8>>, setup: impl FnOnce(&mut PdfCraftApp) + 'static) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        app.set_option(&ctx(), "language", "en").unwrap();
        if let Some(bytes) = doc {
            app.open_bytes(&ctx(), "doc.pdf", None, bytes).unwrap();
        }
        app.set_profile(profile);
        setup(&mut app);
        app
    });
    h.run_steps(4);
    h
}

/// The newest notice, after a frame has shown what the app posted.
fn notice(h: &mut Harness<'static, PdfCraftApp>) -> Option<String> {
    h.run_steps(1);
    support::shown_notice(h)
}

/// `bytes` saved with a permissions password that allows no changes.
fn restricted(bytes: Vec<u8>) -> Vec<u8> {
    let mut source = support::inline_app();
    source.open_bytes(&ctx(), "doc.pdf", None, bytes).unwrap();
    let protect =
        pdfcraft_engine::Protection { permissions_password: Some("owner".into()), changes: pdfcraft_engine::Changes::None, ..Default::default() };
    assert!(source.apply_edit(&ctx(), Edit::Protect(protect)));
    source.session.save_bytes(source.views[0].id).unwrap().as_ref().clone()
}

const RECOMMENDED: [&str; 5] = ["organize", "comment", "form", "edit", "protect"];

#[test]
fn home_shows_the_recommended_tools_card_only_with_something_in_it() {
    let _gpu = crate::gpu();
    // Every recommended tool pinned: their cards move to Pinned Tools, and Open file stays in the card, as upstream
    // shows it. With File > Open refused too, nothing is left for the card: no card, no heading over an empty one.
    for (profile, card) in [(UiProfile::default(), true), (hiding(&["file.open"]), false)] {
        let h = harness(profile, None, |app| {
            for g in RECOMMENDED {
                assert!(app.pin_tool(g), "{g}");
            }
        });
        assert_eq!(h.query_all_by_label("Recommended tools").count() > 0, card, "something in the card: {card}");
    }
    // A profile that hides every recommended group still offers Open file there.
    let groups: Vec<String> = RECOMMENDED.iter().map(|g| format!("group:{g}")).collect();
    let groups: Vec<&str> = groups.iter().map(String::as_str).collect();
    let h = harness(hiding(&groups), None, |_| {});
    assert!(h.query_all_by_label("Recommended tools").count() > 0, "Open file is in the card");
}

#[test]
fn an_unreadable_paste_gets_upstreams_answer() {
    let _gpu = crate::gpu();
    // Looks like copied comments (an `<xfdf` head and `<annots`) but isn't XML that reads.
    let broken = r#"<xfdf xmlns="http://ns.adobe.com/xfdf/"><annots><square page="0" rect="0,0,10,10"></xfdf>"#;
    let mut limited = FeatureSet::all();
    limited.remove(Feature::Ink);
    for profile in [UiProfile::default(), UiProfile { features: Some(limited), ..UiProfile::default() }] {
        let mut h = harness(profile, Some(pages(1)), |_| {});
        let ctx = h.ctx.clone();
        assert!(!h.state_mut().paste_comments(&ctx, 0, Some(broken.into()), None));
        assert_eq!(notice(&mut h).as_deref(), Some("The clipboard holds no comments"));
    }
}

#[test]
fn cutting_pages_keeps_upstreams_order_unless_the_profile_refuses() {
    let _gpu = crate::gpu();
    // A document whose security allows no changes.
    let locked = restricted(pages(3));
    for (profile, copied) in [(UiProfile::default(), true), (without(&[Feature::Pages]), false), (hiding(&["page.delete"]), true)] {
        let mut h = harness(profile, Some(locked.clone()), |_| {});
        let ctx = h.ctx.clone();
        h.state_mut().copy_pages(&ctx, true);
        // pdfcraft as it ships keeps the pages on the clipboard though the document refuses the deletion; a profile
        // that refuses the cut leaves the clipboard as it was.
        assert_eq!(h.state().page_clipboard.is_some(), copied, "{:?}", notice(&mut h));
        let (_, id) = h.state().active_ids().unwrap();
        assert_eq!(h.state().session.get(id).unwrap().info.pages.len(), 3, "no page is deleted");
        if !copied {
            assert_eq!(notice(&mut h).as_deref(), Some("Not allowed"));
        }
    }
}

fn click_field(h: &mut Harness<'static, PdfCraftApp>, name: &str) {
    let p = {
        let s = h.state();
        let doc = s.session.get(s.views[0].id).unwrap();
        let f = doc.form.iter().find(|f| f.name == name).unwrap();
        pdfcraft_ui_egui::forms_ui::field_screen_rect(&s.views[0], &doc.info, f, 0).expect("on screen").center()
    };
    h.hover_at(p);
    h.run_steps(1);
    h.drag_at(p);
    h.run_steps(1);
    h.drop_at(p);
    h.run_steps(3);
}

/// Whether field `name` (object 4) has the Hidden flag in the saved bytes.
fn name_hidden(h: &Harness<'static, PdfCraftApp>) -> bool {
    let s = h.state();
    let bytes = s.session.save_bytes(s.views[0].id).unwrap();
    let doc = pdfcraft_cos::Document::open(bytes).unwrap();
    doc.get(pdfcraft_cos::ObjRef::new(4, 0)).as_dict().and_then(|d| d.int(b"F")).unwrap_or(0) & 2 != 0
}

#[test]
fn a_hide_action_needs_form_filling_not_javascript() {
    let _gpu = crate::gpu();
    // The SDK's Fill mode: form filling without JavaScript.
    for (profile, hides) in [(without(&[Feature::JavaScript]), true), (without(&[Feature::FormFill]), false)] {
        let mut h = harness(profile, Some(show_hide()), |app| {
            app.set_option(&ctx(), "zoom", "150").unwrap();
        });
        h.run_steps(2);
        click_field(&mut h, "hide");
        assert_eq!(name_hidden(&h), hides, "form filling allowed: {hides}; {:?}", notice(&mut h));
        if hides {
            click_field(&mut h, "show");
            assert!(!name_hidden(&h), "and shown again");
        } else {
            assert_eq!(notice(&mut h).as_deref(), Some("Not allowed"));
        }
    }
}

#[test]
fn detecting_form_fields_can_be_undone_under_a_profile_that_limits_features() {
    let _gpu = crate::gpu();
    let paper = pdfcraft_engine::Session::new().create_from_text("t", "Name: ____________________\n\nPhone: ____________________").unwrap().to_vec();
    for profile in [UiProfile::default(), UiProfile { features: Some(FeatureSet::all()), ..UiProfile::default() }] {
        let mut h = harness(profile, Some(paper.clone()), |_| {});
        let ctx = h.ctx.clone();
        assert!(h.state_mut().execute(&ctx, "form.detect"));
        let (_, id) = h.state().active_ids().unwrap();
        assert_eq!(h.state().session.get(id).unwrap().form.len(), 2, "{:?}", notice(&mut h));
        // The detection is a step the profile's undo log knows, so Undo takes it back.
        h.state_mut().undo(&ctx);
        assert!(h.state().session.get(id).unwrap().form.is_empty(), "undone; {:?}", notice(&mut h));
    }
}

/// A point on page 1 in PDF user space, on screen (`pages`' MediaBox is 200 × 300).
fn at(h: &Harness<'static, PdfCraftApp>, x: f32, y: f32) -> egui::Pos2 {
    let r = h.state().views[0].page_screen_rect(0).expect("page 1 on screen");
    egui::pos2(r.left() + x / 200.0 * r.width(), r.top() + (300.0 - y) / 300.0 * r.height())
}

#[test]
fn dragging_a_mixed_selection_moves_only_the_comments_the_profile_allows() {
    let _gpu = crate::gpu();
    let add = |shape: Shape| {
        Edit::AddAnnotation(NewAnnotation { page: 0, style: Style::default_for(&shape), shape, contents: String::new(), author: "A".into() })
    };
    let mut no_ink = FeatureSet::all();
    no_ink.remove(Feature::Ink);
    for (features, ink_moves) in [(FeatureSet::all(), true), (no_ink, false)] {
        let mut h = harness(UiProfile::default(), Some(pages(1)), |app| {
            app.set_option(&ctx(), "left", "closed").unwrap();
            app.set_option(&ctx(), "quick", "select").unwrap();
        });
        let ctx = h.ctx.clone();
        assert!(h.state_mut().apply_edit(&ctx, add(Shape::Rectangle { rect: [40.0, 200.0, 100.0, 260.0] })));
        assert!(h.state_mut().apply_edit(&ctx, add(Shape::Ink { strokes: vec![vec![[120.0, 60.0], [160.0, 100.0]]] })));
        h.state_mut().set_profile(UiProfile { features: Some(features), ..UiProfile::default() });
        h.run_steps(2);
        let find = |h: &Harness<'static, PdfCraftApp>, subtype: &str| {
            let (_, id) = h.state().active_ids().unwrap();
            let info = &h.state().session.get(id).unwrap().info;
            info.annotations.iter().find(|a| a.subtype == subtype).map(|a| (a.index, a.rect)).unwrap()
        };
        let ((square, square_at), (ink, ink_at)) = (find(&h, "Square"), find(&h, "Ink"));
        h.state_mut().views[0].session.comments.select_keys(&[(0, square), (0, ink)]);
        h.run_steps(2);
        // Drag the square from its middle.
        let (from, to) = (at(&h, 70.0, 230.0), at(&h, 70.0, 180.0));
        h.hover_at(from);
        h.run_steps(1);
        h.drag_at(from);
        h.run_steps(1);
        for k in 1..=4 {
            h.hover_at(from + (to - from) * (k as f32 / 4.0));
            h.run_steps(1);
        }
        h.drop_at(to);
        h.run_steps(4);
        assert_ne!(find(&h, "Square").1, square_at, "the square moves (Ink allowed: {ink_moves})");
        assert_eq!(find(&h, "Ink").1 != ink_at, ink_moves, "the ink moves only with Ink allowed");
        assert_ne!(notice(&mut h).as_deref(), Some("Not allowed"), "Ink allowed: {ink_moves}");
    }
}
