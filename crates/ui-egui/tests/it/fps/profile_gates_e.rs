//! The UI profile on what pdfcraft 0.16 to 0.18 added and later releases reworked: the toolbar's Fill & Sign and
//! its Edit Toolbar, Home's pinned tools, the Tools panel's pins and the control channel's Fill & Sign tools. What the
//! profile refuses is hidden; the default profile changes nothing.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::PdfCraftApp;
use pdfcraft_ui_egui::features::Feature;
use pdfcraft_ui_egui::profile::{UiProfile, parts};

use crate::support;

fn fixture() -> Vec<u8> {
    let objs =
        ["<< /Type /Catalog /Pages 2 0 R >>", "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>", "<< /Type /Page /Parent 2 0 R >>"];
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

/// The app under `profile`, with a one-page document open when `document`, else on Home; `setup` runs after the
/// profile is set.
fn harness(profile: UiProfile, document: bool, setup: impl FnOnce(&mut PdfCraftApp) + 'static) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        let ctx = egui::Context::default();
        app.set_option(&ctx, "language", "en").unwrap();
        if document {
            app.open_bytes(&ctx, "doc.pdf", None, fixture()).unwrap();
        }
        app.set_profile(profile);
        setup(&mut app);
        app
    });
    h.run_steps(6);
    h
}

/// The app on its document in the Edit workspace, where the toolbar shows.
fn editing(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    let mut h = harness(profile, true, |_| {});
    let ctx = h.ctx.clone();
    h.state_mut().set_option(&ctx, "mode", "edit").unwrap();
    h.run_steps(6);
    h
}

/// Every feature but `off`.
fn without(off: &[Feature]) -> UiProfile {
    UiProfile { features: Some(Feature::ALL.into_iter().filter(|f| !off.contains(f)).collect()), ..UiProfile::default() }
}

fn hiding(ids: &[&str]) -> UiProfile {
    UiProfile { hidden: ids.iter().map(|s| s.to_string()).collect(), ..UiProfile::default() }
}

#[test]
fn the_toolbar_leaves_out_fill_and_sign_without_its_feature() {
    let _gpu = crate::gpu();
    // The Fill & Sign slot is named for the tool it shows ("Fill & Sign: …").
    let shown = editing(UiProfile::default());
    assert!(shown.query_all_by_label_contains("Fill & Sign:").count() >= 1, "the default toolbar has Fill & Sign");
    let hidden = editing(without(&[Feature::FillSign]));
    assert_eq!(hidden.query_all_by_label_contains("Fill & Sign:").count(), 0, "no Fill & Sign without fillSign");
}

#[test]
fn changing_the_toolbar_is_a_preference() {
    let _gpu = crate::gpu();
    let shown = editing(UiProfile::default());
    assert_eq!(shown.query_all_by_label("Edit toolbar").count(), 1, "the default toolbar offers Edit toolbar");
    let mut hidden = editing(hiding(&["app.preferences"]));
    assert_eq!(hidden.query_all_by_label("Edit toolbar").count(), 0, "no Edit toolbar without preferences");
    // Nor does the drawer that edits the toolbar (titled "Edit Toolbar") stay open once preferences are refused.
    let mut h = editing(UiProfile::default());
    h.get_by_label("Edit toolbar").click();
    h.run_steps(4);
    assert!(h.query_all_by_label("Edit Toolbar").count() >= 1, "the drawer opened");
    h.state_mut().set_profile(hiding(&["app.preferences"]));
    h.run_steps(6);
    assert_eq!(h.query_all_by_label("Edit Toolbar").count(), 0, "the drawer closed with preferences refused");
    // The toolbar itself stays, with its tools.
    hidden.run_steps(2);
    assert!(hidden.query_all_by_label_contains("Fill & Sign:").count() >= 1, "the tools stay");
}

#[test]
fn home_offers_pinning_and_unpinning_only_with_preferences() {
    let _gpu = crate::gpu();
    let pinned = |app: &mut PdfCraftApp| {
        assert!(app.pin_tool("redact"));
    };
    // A pinned tile's hover action takes it off Home (named for its command, Unpin tool).
    let unpin_offered = |h: &mut Harness<'static, PdfCraftApp>| {
        h.get_by_role_and_label(Role::ListBox, "Pinned Tools").get_by_label("Redact a PDF").hover();
        h.run_steps(3);
        h.query_all_by_label("Unpin tool").count()
    };
    let mut home = harness(UiProfile::default(), false, pinned);
    assert!(home.query_by_label("Pin a tool…").is_some(), "the default Home offers pinning");
    assert_eq!(unpin_offered(&mut home), 1, "and unpinning");
    let mut no_prefs = harness(hiding(&["app.preferences"]), false, pinned);
    assert!(no_prefs.query_by_label("Pin a tool…").is_none(), "pinning is a preference");
    assert_eq!(unpin_offered(&mut no_prefs), 0, "so is unpinning");
    assert!(no_prefs.state().is_tool_pinned("redact"), "what was pinned stays on Home");
    let groups: Vec<String> = pdfcraft_engine::catalog::TOOL_GROUPS.iter().map(|g| format!("group:{}", g.id)).collect();
    let no_groups = harness(UiProfile { hidden: groups.into_iter().collect(), ..UiProfile::default() }, false, |_| {});
    assert!(no_groups.query_all_by_label_contains("Pinned Tools").next().is_none(), "nothing to pin, no Pinned Tools");
}

#[test]
fn the_tools_panel_pins_to_home_only_where_home_shows_and_preferences_are_allowed() {
    let _gpu = crate::gpu();
    // All tools on the document, with Add comments pinned: its row shows its Unpin from Home toggle.
    let unpins = |profile: UiProfile| {
        let mut h = harness(profile, true, |app| {
            assert!(app.pin_tool("comment"));
        });
        let ctx = h.ctx.clone();
        h.state_mut().set_option(&ctx, "mode", "all").unwrap();
        h.state_mut().set_option(&ctx, "left", "open").unwrap();
        h.run_steps(4);
        assert!(h.query_all_by_label("Add comments").count() >= 1, "All tools lists Add comments");
        h.query_all_by_label("Unpin from Home").count()
    };
    assert_eq!(unpins(UiProfile::default()), 1, "the default Tools panel offers unpinning");
    assert_eq!(unpins(hiding(&[parts::HOME])), 0, "no pinning to a Home that doesn't show");
    assert_eq!(unpins(hiding(&["app.preferences"])), 0, "pinning is a preference");
}

#[test]
fn a_refused_fill_tool_request_changes_nothing() {
    let _gpu = crate::gpu();
    let mut h = harness(hiding(&["sign.fill.date"]), true, |_| {});
    let ctx = h.ctx.clone();
    let before = h.state().fill_tool;
    assert!(h.state_mut().set_option(&ctx, "quick", "fill-date").is_err());
    assert_eq!(h.state().fill_tool, before, "the last Fill & Sign tool is kept");
    assert!(h.state_mut().set_option(&ctx, "quick", "fill-check").is_ok(), "an allowed one is taken");
    assert_ne!(h.state().fill_tool, before, "and remembered");
}
