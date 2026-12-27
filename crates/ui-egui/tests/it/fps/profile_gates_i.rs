//! The UI profile on what pdfcraft 0.22 and 0.23 added: scripts that add or show pages from templates, the rail's dock
//! side, the catalog's own commands that buttons and rows run, the Delete pages question, the tab group editor and
//! renaming a tab's file, and the brand's community links and theme. What the profile refuses is refused however it is
//! asked for; the default profile changes nothing.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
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

/// A profile that hides `ids` and nothing else.
fn hiding(ids: &[&str]) -> UiProfile {
    UiProfile { hidden: ids.iter().map(|id| id.to_string()).collect(), ..UiProfile::default() }
}

/// Whether something labelled `label` shows.
fn shown(h: &Harness<'_, PdfCraftApp>, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

/// The app on Home under `profile`, in English, after a few frames.
fn home_harness(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.set_profile(profile);
        app
    });
    h.run_steps(4);
    h
}

#[test]
fn the_default_brand_lists_the_community_links_in_keyboard_shortcuts() {
    // As pdfcraft ships, the window lists every catalog command, the community links too: each one's id finds its row,
    // in a window opened afresh for each search. A white-label brand without the links lists none of them (tests/brand.rs).
    let mut h = home_harness(UiProfile::default());
    for l in pdfcraft_engine::links::LINKS {
        let ctx = h.ctx.clone();
        assert!(h.state_mut().execute(&ctx, "help.shortcuts"));
        h.run_steps(3);
        h.get_by_label("Search:").type_text(l.command);
        h.run_steps(3);
        // The row's key chip reads "<label>: <keys>", the label the menus give the command.
        let row = format!("{}: ", pdfcraft_ui_egui::i18n::menu_label(l.command, l.label));
        assert!(h.query_all_by_label_contains(&row).next().is_some(), "{} is listed", l.command);
    }
}

#[test]
fn the_default_brand_keeps_the_framework_appearance_page() {
    // As pdfcraft ships, Preferences > Appearance is the framework's page, whose Light Theme and Dark Theme rows offer
    // the built-in ArtCraft theme, with no display theme row of the app's own. A white-label brand gets that row
    // instead (tests/brand.rs); this shows that test's check for the theme's name looks where the chips are.
    use egui::accesskit::Role;
    let mut h = home_harness(UiProfile::default());
    h.state_mut().open_preferences();
    h.run_steps(4);
    assert!(h.query_all_by_role_and_label(Role::RadioButton, "ArtCraft").next().is_some(), "the ArtCraft theme is offered");
    assert!(h.query_by_role_and_label(Role::RadioGroup, "Display theme").is_none(), "no display theme row");
}

/// One page with a text field `note` and a push button `add`, and a hidden page template `More`; `open`,
/// when given, is the document's open action.
fn with_templates(open: Option<&str>) -> Vec<u8> {
    let form = "/AcroForm << /Fields [6 0 R 7 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 8 0 R >> >> >>";
    let action = match open {
        Some(js) => format!(" /OpenAction << /S /JavaScript /JS ({}) >>", js.replace('(', "\\(").replace(')', "\\)")),
        None => String::new(),
    };
    pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R /Names << /Templates 5 0 R >> {form}{action} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>".into(),
        "<< /Type /Page /Parent 2 0 R /Annots [6 0 R 7 0 R] >>".into(),
        "<< /Type /Template /MediaBox [0 0 200 300] >>".into(),
        "<< /Names [(More) 4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (note) /V () /Rect [20 200 180 220] /P 3 0 R /F 4 >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (add) /Rect [20 240 100 260] /P 3 0 R /F 4 >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
    ])
}

/// Every feature but Pages: forms run their scripts, and nothing may change the pages.
fn without_pages() -> UiProfile {
    let mut features = FeatureSet::all();
    features.remove(Feature::Pages);
    UiProfile { features: Some(features), ..UiProfile::default() }
}

/// The app with `doc` open under `profile`, set before the document opens so that its open action runs
/// under it, at 100% with the left panel closed (the whole page on screen), after a few frames.
fn script_harness(profile: UiProfile, doc: Vec<u8>) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.set_profile(profile);
        app.open_bytes(&egui::Context::default(), "doc.pdf", None, doc).unwrap();
        app.set_option(&egui::Context::default(), "left", "closed").unwrap();
        app.set_option(&egui::Context::default(), "zoom", "100").unwrap();
        app
    });
    h.run_steps(4);
    h
}

/// How many pages the open document has.
fn page_count(h: &Harness<'static, PdfCraftApp>) -> usize {
    let app = h.state();
    app.session.get(app.views[0].id).map_or(0, |d| d.info.pages.len())
}

/// The value of field `name` in the open document, its parts joined.
fn field_value(h: &Harness<'static, PdfCraftApp>, name: &str) -> String {
    let app = h.state();
    let doc = app.session.get(app.views[0].id);
    doc.and_then(|d| d.form.iter().find(|f| f.name == name).map(|f| f.value.join(","))).unwrap_or_default()
}

/// A console line that shows a hidden page template adds its page as pdfcraft ships, and none under a
/// profile that refuses page changes, though the rest of the script runs.
#[test]
fn the_console_shows_no_template_page_without_pages() {
    let _gpu = crate::gpu();
    for (profile, pages) in [(UiProfile::default(), 2), (without_pages(), 1)] {
        let mut h = script_harness(profile, with_templates(None));
        h.state_mut().js_console.input = "this.getField('note').value = 'ran'; this.getTemplate('More').hidden = false;".into();
        let ctx = h.ctx.clone();
        h.state_mut().run_console(&ctx);
        assert_eq!(field_value(&h, "note"), "ran", "the script ran: {:?}", h.state().js_console.log);
        assert_eq!(page_count(&h), pages, "{:?}", h.state().js_console.log);
    }
}

/// A push button's script that adds a page from a template adds it as pdfcraft ships, and none under a
/// profile that refuses page changes, though the rest of the script runs.
#[test]
fn a_button_adds_no_template_page_without_pages() {
    let _gpu = crate::gpu();
    let script = "this.getField('note').value = 'ran'; this.spawnPageFromTemplate('More', 1, false, false);";
    for (profile, pages) in [(UiProfile::default(), 2), (without_pages(), 1)] {
        let mut h = script_harness(profile, with_templates(None));
        let id = h.state().views[0].id;
        let ctx = h.ctx.clone();
        h.state_mut().run_button_script(&ctx, id, "add", script);
        assert!(support::step_until(&mut h, |h| field_value(h, "note") == "ran"), "the script ran");
        assert_eq!(page_count(&h), pages);
    }
}

/// An open action that shows a hidden page template adds its page as pdfcraft ships, and none when the
/// document opens under a profile that refuses page changes, though the rest of the script runs.
#[test]
fn an_open_action_shows_no_template_page_without_pages() {
    let _gpu = crate::gpu();
    let doc = with_templates(Some("this.getField('note').value = 'ran'; this.getTemplate('More').hidden = false;"));
    for (profile, pages) in [(UiProfile::default(), 2), (without_pages(), 1)] {
        let h = script_harness(profile, doc.clone());
        assert_eq!(field_value(&h, "note"), "ran", "the open action ran");
        assert_eq!(page_count(&h), pages);
    }
}

/// The app under `profile` with a two-page document open, after a few frames.
fn two_page_harness(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.open_bytes(&egui::Context::default(), "doc.pdf", None, pages(2)).unwrap();
        app.set_profile(profile);
        app
    });
    h.run_steps(4);
    h
}

/// The profiles that refuse the rail's commands (`view.rail.left`, `view.rail.right`) without `lock_layout`:
/// Preferences off (which also keeps the layout, `UiProfile::locks_layout`), or both commands hidden.
fn rail_refusing_profiles() -> [UiProfile; 2] {
    [
        UiProfile { features: Some(Feature::ALL.into_iter().filter(|f| *f != Feature::Preferences).collect()), ..UiProfile::default() },
        UiProfile { hidden: ["view.rail.left", "view.rail.right"].map(String::from).into(), ..UiProfile::default() },
    ]
}

#[test]
fn the_rail_moves_only_to_a_side_whose_command_the_profile_shows() {
    use craft::behavior::DockSide;
    use pdfcraft_ui_egui::side_panels;
    for profile in rail_refusing_profiles() {
        let mut h = two_page_harness(profile.clone());
        assert_eq!(h.state().rail_side, DockSide::End, "the rail starts on the right");
        // The rail offers no move, its command (fired as the button fires it) moves nothing, and the control channel
        // is refused.
        assert!(!shown(&h, "Dock navigation rail on Left"), "no rail move is offered: {profile:?}");
        support::fire_menu(&mut h, "view.rail.left");
        assert_eq!(h.state().rail_side, DockSide::End, "the command is refused: {profile:?}");
        let request = serde_json::json!({"rail_side": "left"});
        assert!(side_panels::command(h.state_mut(), false, &request).is_err(), "ui.panel is refused: {profile:?}");
        assert_eq!(h.state().rail_side, DockSide::End, "the control channel moved nothing: {profile:?}");
    }
    // The default profile offers the move, and the command and the control channel make it.
    let mut h = two_page_harness(UiProfile::default());
    assert!(shown(&h, "Dock navigation rail on Left"), "the rail offers its move");
    support::fire_menu(&mut h, "view.rail.left");
    assert_eq!(h.state().rail_side, DockSide::Start, "the command moves the rail");
    assert!(side_panels::command(h.state_mut(), false, &serde_json::json!({"rail_side": "right"})).is_ok());
    assert_eq!(h.state().rail_side, DockSide::End, "the control channel moves it back");
}

#[test]
fn preferences_offer_and_apply_the_rail_side_only_with_the_rails_commands() {
    use craft::behavior::DockSide;
    use pdfcraft_ui_egui::side_panels;
    let hidden = UiProfile { hidden: ["view.rail.left", "view.rail.right"].map(String::from).into(), ..UiProfile::default() };
    for (profile, allowed) in [(UiProfile::default(), true), (hidden, false)] {
        // The Navigation rail side row is offered only while the profile shows the rail's commands.
        let mut h = two_page_harness(profile.clone());
        h.state_mut().open_preferences();
        h.run_steps(4);
        assert_eq!(shown(&h, "Navigation rail side"), allowed, "the rail's side offered: {allowed}");
        assert!(shown(&h, "Tools panel side"), "the Tools panel's side stays offered");
        // Preferences applies its whole draft whenever the app differs from it, so one opened with the rail on the right
        // puts the rail back there after it moved, unless the profile refuses that move.
        let mut h = two_page_harness(UiProfile::default());
        h.state_mut().open_preferences();
        h.run_steps(4);
        let app = h.state_mut();
        side_panels::command(app, false, &serde_json::json!({"rail_side": "left"})).unwrap();
        app.set_profile(profile);
        h.run_steps(4);
        let expected = if allowed { DockSide::End } else { DockSide::Start };
        assert_eq!(h.state().rail_side, expected, "the rail put back on the right: {allowed}");
    }
}

// The catalog's own commands that pdfcraft 0.22 and 0.23 run from buttons and rows (All tools' Expand, Collapse
// and Back, the rail's fit toggle, Home's unpin, the Layers panel's reset and the calculation order's Back) show, and
// run, only while the profile allows their ids.

/// The app under `profile` in English, with `pdf` open as doc.pdf, or on Home (the Tools panel beside it) without
/// one; `setup` runs before the first frame.
fn catalog_harness(profile: UiProfile, pdf: Option<Vec<u8>>, setup: impl FnOnce(&mut PdfCraftApp) + 'static) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        let ctx = egui::Context::default();
        app.set_option(&ctx, "language", "en").unwrap();
        if let Some(pdf) = pdf {
            app.open_bytes(&ctx, "doc.pdf", None, pdf).unwrap();
        }
        app.set_profile(profile);
        setup(&mut app);
        app
    });
    h.run_steps(6);
    h
}

/// A one-page document.
fn one_page() -> Option<Vec<u8>> {
    Some(support::fixtures::pdf_pages(1))
}

/// One 200 × 100 page with one layer, Red, shown as the file opens.
fn layered() -> Vec<u8> {
    let content = "/OC /R BDC 1 0 0 rg 20 20 160 60 re f EMC";
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [5 0 R] /D << >> >> >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] /Contents 4 0 R /Resources << /Properties << /R 5 0 R >> >> >>".to_string(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /OCG /Name (Red) >>".to_string(),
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

/// Whether the document shows its layer Red.
fn red_shown(h: &Harness<'static, PdfCraftApp>) -> bool {
    let s = h.state();
    s.views.first().and_then(|v| s.session.get(v.id)).is_some_and(|d| d.info.layers.iter().any(|l| l.name == "Red" && l.visible))
}

#[test]
fn expanding_all_tools_needs_tools_expand() {
    let _gpu = crate::gpu();
    for (profile, allowed) in [(UiProfile::default(), true), (hiding(&["tools.expand"]), false)] {
        let mut h = catalog_harness(profile, None, |_| {});
        assert_eq!(shown(&h, "Expand all tools"), allowed, "the Tools panel's button");
        // From Read: the command also leaves it for All tools, which no profile check undoes, so the workspace tells
        // whether the command ran.
        let ctx = h.ctx.clone();
        h.state_mut().set_option(&ctx, "mode", "read").unwrap();
        h.run_steps(2);
        support::fire_menu(&mut h, "tools.expand");
        h.run_steps(2);
        assert_eq!(h.state().mode == pdfcraft_ui_egui::Mode::AllTools, allowed, "the command");
        assert_eq!(h.state_mut().set_option(&ctx, "tools", "full").is_ok(), allowed, "the tools option");
        assert_eq!(h.state().all_tools_full, allowed);
    }
}

#[test]
fn a_profile_that_refuses_tools_expand_puts_the_expanded_view_away() {
    let _gpu = crate::gpu();
    let mut h = catalog_harness(UiProfile::default(), None, |app| app.set_option(&egui::Context::default(), "tools", "full").unwrap());
    assert!(h.state().all_tools_full, "the expanded view is open");
    h.state_mut().set_profile(hiding(&["tools.expand"]));
    h.run_steps(2);
    assert!(!h.state().all_tools_full, "a profile that refuses it puts it away, as a refused palette is");
}

#[test]
fn collapsing_all_tools_needs_tools_collapse() {
    let _gpu = crate::gpu();
    for (profile, allowed) in [(UiProfile::default(), true), (hiding(&["tools.collapse"]), false)] {
        let mut h = catalog_harness(profile, None, |app| app.set_option(&egui::Context::default(), "tools", "full").unwrap());
        assert!(h.state().all_tools_full, "the expanded view is open");
        assert_eq!(shown(&h, "Collapse all tools"), allowed, "the view's Collapse button");
        support::fire_menu(&mut h, "tools.collapse");
        h.run_steps(2);
        assert_eq!(h.state().all_tools_full, !allowed, "the command");
    }
}

#[test]
fn going_back_to_all_tools_needs_tools_all() {
    let _gpu = crate::gpu();
    for (profile, allowed) in [(UiProfile::default(), true), (hiding(&["tools.all"]), false)] {
        let mut h = catalog_harness(profile, one_page(), |_| {});
        let ctx = h.ctx.clone();
        h.state_mut().set_option(&ctx, "tool", "stamp").unwrap();
        h.run_steps(3);
        assert_eq!(h.state().left, pdfcraft_ui_egui::LeftPanel::Tool("stamp"));
        assert_eq!(shown(&h, "Back to all tools"), allowed, "the tool panel's Back button");
        support::fire_menu(&mut h, "tools.all");
        h.run_steps(2);
        assert_eq!(h.state().left == pdfcraft_ui_egui::LeftPanel::AllTools, allowed, "the command");
        // Organize pages has the same Back in its header.
        h.state_mut().set_option(&ctx, "tool", "organize").unwrap();
        h.run_steps(3);
        assert_eq!(shown(&h, "Back to all tools"), allowed, "Organize's Back button");
    }
}

#[test]
fn the_rails_full_screen_button_needs_view_full_screen() {
    let _gpu = crate::gpu();
    for (profile, allowed) in [(UiProfile::default(), true), (hiding(&["view.full_screen"]), false)] {
        let h = catalog_harness(profile, one_page(), |_| {});
        let label = "Full screen mode";
        assert_eq!(shown(&h, label), allowed, "the rail's button {label:?}");
    }
}

#[test]
fn the_fit_toggle_needs_view_fit_toggle() {
    let _gpu = crate::gpu();
    for (profile, allowed) in [(UiProfile::default(), true), (hiding(&["view.fit_toggle"]), false)] {
        let mut h = catalog_harness(profile, one_page(), |_| {});
        assert_eq!(shown(&h, "Toggle fit"), allowed, "the rail's button");
        let before = h.state().views[0].view.fit;
        support::fire_menu(&mut h, "view.fit_toggle");
        h.run_steps(2);
        assert_eq!(h.state().views[0].view.fit != before, allowed, "the command");
    }
}

#[test]
fn unpinning_a_home_tool_needs_home_unpin_tool() {
    let _gpu = crate::gpu();
    for (profile, allowed) in [(UiProfile::default(), true), (hiding(&["home.unpin_tool"]), false)] {
        let mut h = catalog_harness(profile, None, |app| assert!(app.pin_tool("redact")));
        h.get_by_role_and_label(egui::accesskit::Role::ListBox, "Pinned Tools").get_by_label("Redact a PDF").hover();
        h.run_steps(3);
        assert_eq!(shown(&h, "Unpin tool"), allowed, "the tile's hover action");
        let unpin = craft::menu::CommandRef::with_params("home.unpin_tool", serde_json::json!({ "tool": "redact" }));
        support::fire_menu(&mut h, unpin);
        h.run_steps(2);
        assert_eq!(h.state().is_tool_pinned("redact"), !allowed, "the command");
    }
}

#[test]
fn resetting_layer_visibility_needs_layers_reset_visibility() {
    let _gpu = crate::gpu();
    let words = craft::ui::docking::DockWords::default();
    for (profile, allowed) in [(UiProfile::default(), true), (hiding(&["layers.reset_visibility"]), false)] {
        let mut h = catalog_harness(profile, Some(layered()), |app| {
            let ctx = egui::Context::default();
            app.set_option(&ctx, "layer", "Red=off").unwrap();
            app.set_option(&ctx, "panel", "layers").unwrap();
        });
        assert!(!red_shown(&h), "Red starts hidden");
        support::fire_menu(&mut h, "layers.reset_visibility");
        h.run_steps(2);
        assert_eq!(red_shown(&h), allowed, "the command");
        // The Layers panel's menu, whose button shows only with a row in it.
        if h.query_by_label(words.panel_menu.as_str()).is_some() {
            h.get_by_label(words.panel_menu.as_str()).click();
            h.run_steps(2);
        }
        assert_eq!(shown(&h, "Reset to Initial Visibility"), allowed, "the panel menu's row");
    }
}

#[test]
fn leaving_the_calculation_order_needs_its_back_command() {
    let _gpu = crate::gpu();
    for (profile, allowed) in [(UiProfile::default(), true), (hiding(&["form.calculation_order.back"]), false)] {
        let mut h = catalog_harness(profile, one_page(), |_| {});
        let ctx = h.ctx.clone();
        assert!(h.state_mut().execute(&ctx, "form.calculation_order"), "the page opens");
        h.run_steps(3);
        assert_eq!(h.state().left, pdfcraft_ui_egui::LeftPanel::CalculationOrder);
        assert_eq!(shown(&h, "Back to Prepare a form"), allowed, "the page's Back button");
        support::fire_menu(&mut h, "form.calculation_order.back");
        h.run_steps(2);
        assert_eq!(h.state().left == pdfcraft_ui_egui::LeftPanel::Tool("form"), allowed, "the command");
    }
}

/// The app under the default profile with a document of `n` pages open.
fn delete_pages_harness(n: usize) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.open_bytes(&egui::Context::default(), "doc.pdf", None, pages(n)).unwrap();
        app
    });
    h.run_steps(4);
    h
}

#[test]
fn the_delete_pages_question_closes_and_deletes_nothing_once_the_profile_refuses_page_delete() {
    use craft::ui::dialog::StandardPrompt;
    let refusing = UiProfile { hidden: ["page.delete".to_owned()].into(), ..UiProfile::default() };
    let mut h = delete_pages_harness(2);
    let ctx = h.ctx.clone();
    // Asked, then the profile refuses deleting pages: the question closes and both pages stay.
    assert!(h.state_mut().execute(&ctx, "page.delete"));
    assert!(h.state().dialogs.is_open::<StandardPrompt>(), "Delete page? asks first");
    h.state_mut().set_profile(refusing.clone());
    h.run_steps(2);
    assert!(!h.state().dialogs.is_open::<StandardPrompt>(), "the question is still open");
    assert_eq!(page_count(&h), 2);
    // Answered, then refused before the answer is taken: nothing is deleted.
    h.state_mut().set_profile(UiProfile::default());
    assert!(h.state_mut().execute(&ctx, "page.delete"));
    assert!(h.state_mut().dialogs.confirm::<StandardPrompt>(&ctx));
    h.state_mut().set_profile(refusing);
    h.run_steps(2);
    assert_eq!(page_count(&h), 2, "deleted on an answer the profile no longer allows");
    assert_eq!(support::shown_notice(&h).as_deref(), Some("Not allowed"));
    // The default profile deletes the page.
    h.state_mut().set_profile(UiProfile::default());
    assert!(h.state_mut().execute(&ctx, "page.delete"));
    assert!(h.state_mut().dialogs.confirm::<StandardPrompt>(&ctx));
    h.run_steps(2);
    assert_eq!(page_count(&h), 1);
}

/// Every feature but the app's (tabs, opening and closing files), so tabs are neither arranged nor renamed.
fn without_app() -> UiProfile {
    let mut features = FeatureSet::all();
    features.remove(Feature::App);
    UiProfile { features: Some(features), ..UiProfile::default() }
}

/// The app under `profile`, with what `open` opens opened before the profile is set, after a few frames.
fn tabs_harness(profile: UiProfile, open: impl FnOnce(&mut PdfCraftApp) + 'static) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        open(&mut app);
        app.set_profile(profile);
        app
    });
    h.run_steps(4);
    h
}

/// `one.pdf`, in the group "Work", and `two.pdf`, under `profile`.
fn grouped(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    tabs_harness(profile, |app| {
        for name in ["one.pdf", "two.pdf"] {
            app.open_bytes(&egui::Context::default(), name, None, pages(1)).unwrap();
        }
        let group = app.create_tab_group("Work".into(), pdfcraft_ui_egui::TabGroupColor::Cyan);
        app.add_tab_to_group(0, group);
    })
}

/// `saved.pdf` written to a folder of its own for the test `name`: the folder and the file.
fn saved_file(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("pdfcraft-fps-tabs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("saved.pdf");
    std::fs::write(&file, pages(1)).unwrap();
    (dir, file)
}

/// `file` open as the saved document `saved.pdf`, under `profile`.
fn saved(profile: UiProfile, file: &std::path::Path) -> Harness<'static, PdfCraftApp> {
    let path = file.to_string_lossy().into_owned();
    tabs_harness(profile, move |app| {
        app.open_bytes(&egui::Context::default(), "saved.pdf", Some(path), pages(1)).unwrap();
    })
}

/// Whether the Rename dialog (its key is `file.rename`) is open.
fn rename_open(h: &Harness<'static, PdfCraftApp>) -> bool {
    let id = craft::ui::dialog::dialog_id("file.rename");
    h.state().dialogs.get_by_id::<craft::ui::patterns::form_dialogs::HostedParamDialog>(id).is_some()
}

/// The tab group editor (a group pill's right click) shows only with the app feature, since it arranges tabs; in it,
/// New tab in group needs File ▸ Open and Close group closing tabs, as the strip's Open button and the tabs' close
/// buttons do.
#[test]
fn the_tab_group_editor_offers_only_what_the_profile_allows() {
    use egui::accesskit::Role;
    // The profile, then whether the editor, New tab in group and Close group show.
    let cases = [
        (UiProfile::default(), true, true, true),
        (hiding(&["file.open"]), true, false, true),
        (hiding(&["file.close"]), true, true, false),
        (without_app(), false, false, false),
    ];
    for (profile, editor, open, close) in cases {
        let mut h = grouped(profile.clone());
        h.get_by_role_and_label(Role::Tab, "Work").click_secondary();
        h.run_steps(3);
        assert_eq!(h.query_by_role_and_label(Role::TextInput, "Group name").is_some(), editor, "the editor: {profile:?}");
        assert_eq!(h.state().editing_group.is_some(), editor, "the group edited: {profile:?}");
        // What the right click itself did, before the editor's own gate: it takes the group's name.
        assert_eq!(h.state().group_title_draft == "Work", editor, "the pill's right click takes the group's name: {profile:?}");
        assert_eq!(h.query_by_label("Ungroup").is_some(), editor, "Ungroup: {profile:?}");
        assert_eq!(h.query_by_label("New tab in group").is_some(), open, "New tab in group: {profile:?}");
        assert_eq!(h.query_by_label("Close group").is_some(), close, "Close group: {profile:?}");
    }
}

/// An open tab group editor follows a profile change: New tab in group and Close group go with File ▸ Open and
/// closing tabs, and the editor itself with the app feature (the group stays).
#[test]
fn an_open_tab_group_editor_follows_a_profile_change() {
    use egui::accesskit::Role;
    let mut h = grouped(UiProfile::default());
    h.get_by_role_and_label(Role::Tab, "Work").click_secondary();
    h.run_steps(3);
    assert!(h.query_by_label("New tab in group").is_some() && h.query_by_label("Close group").is_some(), "the editor opens");
    h.state_mut().set_profile(hiding(&["file.open", "file.close"]));
    h.run_steps(3);
    assert!(h.query_by_label("Ungroup").is_some(), "the editor stays while the app feature is on");
    assert!(h.query_by_label("New tab in group").is_none(), "New tab in group without File ▸ Open");
    assert!(h.query_by_label("Close group").is_none(), "Close group without closing tabs");
    h.state_mut().set_profile(without_app());
    h.run_steps(3);
    assert!(h.query_by_label("Ungroup").is_none(), "the editor stays without the app feature");
    assert!(h.state().editing_group.is_none(), "the group is still edited without the app feature");
    assert_eq!(h.state().tab_groups.len(), 1, "the group stays");
}

/// Without the app feature a group pill's right click edits nothing, so the pill's tip doesn't say it does; the tip
/// still names the group.
#[test]
fn a_group_pills_tip_offers_editing_only_with_the_app_feature() {
    use egui::accesskit::Role;
    for (profile, offers) in [(UiProfile::default(), true), (without_app(), false)] {
        let mut h = grouped(profile);
        h.get_by_role_and_label(Role::Tab, "Work").hover();
        h.run_steps(30);
        let shows = h.query_all_by(|n| n.role() == Role::Tooltip && n.label().is_some_and(|l| l.starts_with("Work"))).next().is_some();
        let edits = h.query_all_by(|n| n.role() == Role::Tooltip && n.label().is_some_and(|l| l.contains("right-click to edit"))).next().is_some();
        assert!(shows, "the pill shows its tip: {offers}");
        assert_eq!(edits, offers, "the pill's tip offers editing: {offers}");
    }
}

/// Double-clicking a saved document's tab opens Rename only where the profile allows renaming: the app feature, as
/// the tab menu's Rename… row.
#[test]
fn double_clicking_a_tab_opens_rename_only_with_the_app_feature() {
    let (dir, file) = saved_file("double-click");
    for (profile, opens) in [(UiProfile::default(), true), (without_app(), false)] {
        let mut h = saved(profile, &file);
        let at = h.get_by_role_and_label(egui::accesskit::Role::Tab, "saved.pdf").rect().center();
        support::input::double_click(&mut h, at);
        assert_eq!(rename_open(&h), opens, "Rename opens: {opens}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Rename left open is put away when the profile changes to one without the app feature.
#[test]
fn rename_left_open_is_put_away_when_the_profile_refuses_it() {
    use egui::accesskit::Role;
    let (dir, file) = saved_file("profile-change");
    let mut h = saved(UiProfile::default(), &file);
    h.get_by_role_and_label(Role::Tab, "saved.pdf").click_secondary();
    h.run_steps(2);
    h.get_by_label("Rename…").click();
    h.run_steps(4);
    assert!(rename_open(&h), "Rename opens from the tab menu");
    h.state_mut().set_profile(without_app());
    h.run_steps(3);
    assert!(!rename_open(&h), "Rename stays open although the profile refuses it");
    assert!(file.exists(), "the file keeps its name");
    let _ = std::fs::remove_dir_all(&dir);
}

// A file picker stays on screen while the host may change the profile: its answer is used only while the profile still
// allows what asked for it (the command, or for the accessibility report a way to it), as a prompt's answer is.

/// The app in English under the default profile, with `doc` open when given, over a file service whose pickers stay
/// open until the test answers them (the service, returned with the app).
fn held_picks_harness(doc: Option<Vec<u8>>) -> (Harness<'static, PdfCraftApp>, std::sync::Arc<craft::host::ScriptedFiles>) {
    let files = std::sync::Arc::new(craft::host::ScriptedFiles::held());
    let host = support::host_with_files(files.clone());
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(host);
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        if let Some(doc) = doc {
            app.open_bytes(&egui::Context::default(), "doc.pdf", None, doc).unwrap();
        }
        app
    });
    h.run_steps(4);
    support::settle(&mut h);
    (h, files)
}

/// Runs `command`, which shows a picker; sets `profile` while it shows; answers it with `file` and runs a few frames.
fn answer_after_profile_change(
    h: &mut Harness<'static, PdfCraftApp>,
    files: &craft::host::ScriptedFiles,
    command: &str,
    profile: UiProfile,
    file: (&str, &[u8]),
) {
    let ctx = h.ctx.clone();
    h.state_mut().run_command(&ctx, command);
    h.run_steps(2);
    assert_eq!(files.open(), 1, "{command} shows a picker");
    h.state_mut().set_profile(profile);
    assert!(files.answer(craft::host::Picked::Contents(vec![(file.0.to_owned(), file.1.to_vec())])).is_some());
    h.run_steps(4);
}

/// File ▸ Open, a tool chosen with no document open (which asks for its file first) and Create PDF from file open
/// nothing their picker answers once the profile has come to refuse the command that asked: its id hidden, or the
/// app feature off. A change that leaves that command alone opens the file, as the default profile does; Create PDF
/// from file shares File ▸ Open's picker, so hiding File ▸ Open alone leaves it.
#[test]
fn an_open_picker_answered_after_the_profile_refuses_its_command_opens_nothing() {
    let _gpu = crate::gpu();
    let file = pages(1);
    // The command run, the command that asks for the file, and another the profile hides instead.
    let cases = [("file.open", "file.open", "edit.find"), ("export.text", "file.open", "edit.find"), ("create.file", "create.file", "file.open")];
    for (command, asking, other) in cases {
        for refusing in [hiding(&[asking]), without_app()] {
            let (mut h, files) = held_picks_harness(None);
            answer_after_profile_change(&mut h, &files, command, refusing.clone(), ("picked.pdf", &file));
            assert!(h.state().views.is_empty(), "{command}: nothing opens under {refusing:?}");
            assert_eq!(h.state().last_notice.as_deref(), Some("Not allowed"), "{command}: and the user is told");
        }
        let (mut h, files) = held_picks_harness(None);
        answer_after_profile_change(&mut h, &files, command, hiding(&[other]), ("picked.pdf", &file));
        assert_eq!(h.state().views.len(), 1, "{command}: the chosen file opens with {other} hidden");
    }
}

/// Import comments and Import form data import nothing their picker answers once the profile has come to hide them,
/// as the SDK's disabled `import` element does (it hides both).
#[test]
fn an_import_picker_answered_after_the_profile_refuses_the_import_imports_nothing() {
    let _gpu = crate::gpu();
    let comments: &[u8] = br#"<?xml version="1.0"?><xfdf xmlns="http://ns.adobe.com/xfdf/"><annots><text page="0" name="n1" rect="10,10,30,30"><contents>from the review</contents></text></annots></xfdf>"#;
    let data: &[u8] =
        br#"<?xml version="1.0"?><xfdf xmlns="http://ns.adobe.com/xfdf/"><fields><field name="note"><value>imported</value></field></fields></xfdf>"#;
    let annotations = |h: &Harness<'static, PdfCraftApp>| h.state().session.get(h.state().views[0].id).map_or(0, |d| d.info.annotations.len());
    for (profile, imports) in [(hiding(&["comment.import", "form.import_data"]), false), (hiding(&["edit.find"]), true)] {
        let (mut h, files) = held_picks_harness(Some(pages(1)));
        answer_after_profile_change(&mut h, &files, "comment.import", profile.clone(), ("review.xfdf", comments));
        assert_eq!(annotations(&h), usize::from(imports), "comments imported under {profile:?}: {imports}");
        if !imports {
            assert_eq!(h.state().last_notice.as_deref(), Some("Not allowed"), "and the user is told");
        }
        let (mut h, files) = held_picks_harness(Some(with_templates(None)));
        answer_after_profile_change(&mut h, &files, "form.import_data", profile.clone(), ("data.xfdf", data));
        assert_eq!(field_value(&h, "note") == "imported", imports, "form data imported under {profile:?}: {imports}");
        if !imports {
            assert_eq!(h.state().last_notice.as_deref(), Some("Not allowed"), "and the user is told");
        }
    }
}

/// The accessibility report writes nothing in the folder its picker answers once the profile has come to take away
/// every way to it, though Download, the feature it writes under, stays on: Accessibility turned off, or the report's
/// command, the check (whose Create report option writes it) and the Accessibility panel (whose button does) all
/// hidden. A change that leaves one of the three, or hides something else, writes the report.
#[test]
fn the_accessibility_reports_folder_answered_once_no_way_to_it_is_left_gets_nothing() {
    let _gpu = crate::gpu();
    let mut features = FeatureSet::all();
    features.remove(Feature::Accessibility);
    let without_accessibility = UiProfile { features: Some(features), ..UiProfile::default() };
    let cases = [
        (without_accessibility, false),
        (hiding(&["a11y.report", "a11y.check", "panel:accessibility"]), false),
        (hiding(&["a11y.report", "a11y.check"]), true),
        (hiding(&["a11y.report", "panel:accessibility"]), true),
        (hiding(&["a11y.check", "panel:accessibility"]), true),
        (hiding(&["edit.find"]), true),
    ];
    for (profile, writes) in cases {
        let (mut h, files) = held_picks_harness(Some(pages(1)));
        let ctx = h.ctx.clone();
        h.state_mut().run_command(&ctx, "a11y.report");
        h.run_steps(2);
        assert_eq!(files.open(), 1, "the report asks for a folder");
        h.state_mut().set_profile(profile.clone());
        assert!(files.answer(craft::host::Picked::Paths(vec!["reports".into()])).is_some());
        h.run_steps(4);
        assert_eq!(files.written().len(), usize::from(writes), "the report written under {profile:?}: {writes}");
        if !writes {
            assert_eq!(h.state().last_notice.as_deref(), Some("Not allowed"), "and the user is told");
        }
    }
}

/// `one.pdf`, `two.pdf` and `three.pdf`, the first `members` of them in the group "Work", under `profile`.
fn three_tabs_with_work_group(profile: UiProfile, members: usize) -> Harness<'static, PdfCraftApp> {
    tabs_harness(profile, move |app| {
        for name in ["one.pdf", "two.pdf", "three.pdf"] {
            app.open_bytes(&egui::Context::default(), name, None, pages(1)).unwrap();
        }
        let group = app.create_tab_group("Work".into(), pdfcraft_ui_egui::TabGroupColor::Cyan);
        for tab in 0..members {
            app.add_tab_to_group(tab, group);
        }
    })
}

/// Press the tab `name`, drag it along the strip and let go at `to`, as upstream's strip tests drag a tab.
fn drag_along_the_strip(h: &mut Harness<'static, PdfCraftApp>, name: &str, to: egui::Pos2) {
    let from = h.get_by_role_and_label(egui::accesskit::Role::Tab, name).rect().center();
    let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    h.event(egui::Event::PointerMoved(from));
    h.event(button(from, true));
    h.run_steps(1);
    for k in 1..=6 {
        h.event(egui::Event::PointerMoved(from.lerp(to, k as f32 / 6.0)));
        h.run_steps(1);
    }
    h.event(button(to, false));
    h.run_steps(3);
}

/// Without the app feature a tab dropped on the strip changes no group, as the tab menu's group rows and the group
/// editor change none: a drop that would take the group's only member out of it (and so remove "Work"), or put a tab
/// between two members and so in the group, leaves the tab where it was. A drop that changes no group moves the tab
/// under both profiles, and the default profile regroups as pdfcraft ships.
#[test]
fn a_tab_dropped_on_the_strip_changes_no_group_without_the_app_feature() {
    use egui::accesskit::Role;
    let tab = |h: &Harness<'static, PdfCraftApp>, name: &str| h.get_by_role_and_label(Role::Tab, name).rect();
    let order = |h: &Harness<'static, PdfCraftApp>| h.state().views.iter().map(|v| v.id).collect::<Vec<_>>();
    for (profile, arranges) in [(UiProfile::default(), true), (without_app(), false)] {
        // one.pdf, Work's only member, dropped after three.pdf.
        let mut h = three_tabs_with_work_group(profile.clone(), 1);
        let ids = order(&h);
        let to = tab(&h, "three.pdf").right_center() - egui::vec2(10.0, 0.0);
        drag_along_the_strip(&mut h, "one.pdf", to);
        let expected = if arranges { [ids[1], ids[2], ids[0]] } else { [ids[0], ids[1], ids[2]] };
        assert_eq!(order(&h), expected, "one.pdf moves: {profile:?}");
        assert_eq!(h.state().views.iter().filter(|v| v.group.is_some()).count(), usize::from(!arranges), "one.pdf stays in Work: {profile:?}");
        assert_eq!(h.state().tab_groups.len(), usize::from(!arranges), "Work stays: {profile:?}");
        // three.pdf dropped between Work's two members.
        let mut h = three_tabs_with_work_group(profile.clone(), 2);
        let ids = order(&h);
        let to = tab(&h, "one.pdf").right_center() + egui::vec2(2.0, 0.0);
        drag_along_the_strip(&mut h, "three.pdf", to);
        let expected = if arranges { [ids[0], ids[2], ids[1]] } else { [ids[0], ids[1], ids[2]] };
        assert_eq!(order(&h), expected, "three.pdf moves: {profile:?}");
        let joined = h.state().views.iter().any(|v| v.id == ids[2] && v.group.is_some());
        assert_eq!(joined, arranges, "three.pdf joins Work: {profile:?}");
        // three.pdf dropped before two.pdf, beside Work's only member but not between two: no group changes.
        let mut h = three_tabs_with_work_group(profile.clone(), 1);
        let ids = order(&h);
        let to = tab(&h, "two.pdf").left_center() + egui::vec2(10.0, 0.0);
        drag_along_the_strip(&mut h, "three.pdf", to);
        assert_eq!(order(&h), [ids[0], ids[2], ids[1]], "three.pdf moves: {profile:?}");
        assert_eq!(h.state().tab_groups.len(), 1, "Work stays: {profile:?}");
        assert!(h.state().views.iter().any(|v| v.id == ids[2] && v.group.is_none()), "three.pdf stays out of Work: {profile:?}");
    }
}

/// Unpinning a Home tool is refused however it is asked for while the profile refuses `home.unpin_tool`: the Tools
/// panel's row of a pinned tool has no Unpin from Home, Pin tools has no Pinned button for it, also when the profile
/// changes while it is open, and the toggle both run leaves the tool pinned. Pin tools still offers Pin for the other
/// tools. The default profile offers both and unpins.
#[test]
fn unpinning_from_the_tools_panel_or_pin_tools_needs_home_unpin_tool() {
    use egui::accesskit::Role;
    let _gpu = crate::gpu();
    // Export a PDF, pinned, is the first row of the Tools panel beside Home and of Pin tools.
    let pinned = |app: &mut PdfCraftApp| app.pinned_tools = vec!["export".into()];
    for (profile, allowed) in [(UiProfile::default(), true), (hiding(&["home.unpin_tool"]), false)] {
        let mut h = catalog_harness(profile.clone(), None, pinned);
        assert_eq!(shown(&h, "Unpin from Home"), allowed, "the Tools panel's Unpin from Home: {profile:?}");
        h.get_by_label("Pin a tool…").click();
        h.run_steps(3);
        assert!(h.query_by_role_and_label(Role::Dialog, "Pin tools to Home").is_some(), "Pin tools opens: {profile:?}");
        assert_eq!(shown(&h, "Pinned"), allowed, "Pin tools' button on the pinned tool: {profile:?}");
        assert!(shown(&h, "Pin"), "Pin tools offers Pin for the other tools: {profile:?}");
        // The Tools panel's part and Pin tools' button both run the toggle.
        assert_eq!(h.state_mut().toggle_pin_tool("export"), !allowed, "the toggle: {profile:?}");
        assert_eq!(h.state().is_tool_pinned("export"), !allowed, "Export a PDF pinned: {profile:?}");
    }
    // Pin tools left open follows a profile change that refuses unpinning.
    let mut h = catalog_harness(UiProfile::default(), None, pinned);
    h.get_by_label("Pin a tool…").click();
    h.run_steps(3);
    assert!(shown(&h, "Pinned"), "Pin tools offers unpinning");
    h.state_mut().set_profile(hiding(&["home.unpin_tool"]));
    h.run_steps(3);
    assert!(!shown(&h, "Pinned"), "Pin tools still offers unpinning after the profile refused it");
    assert!(shown(&h, "Pin"), "Pin tools stays open and offers Pin");
}

// A profile that refuses Preferences keeps the panel layout as a locked one does (`UiProfile::locks_layout`): the
// layout and its reset belong to Preferences. No panel moves, floats or closes from its header, by hand or through the
// control channel, while panels still open and resize. Under the default profile the dock works as pdfcraft ships it.

/// The profiles that keep the panels where they are: Preferences off, and a locked layout.
fn layout_keeping_profiles() -> [UiProfile; 2] {
    [
        UiProfile { features: Some(Feature::ALL.into_iter().filter(|f| *f != Feature::Preferences).collect()), ..UiProfile::default() },
        UiProfile { lock_layout: true, ..UiProfile::default() },
    ]
}

/// Whether the Tools panel is in a floating window.
fn tools_panel_floats(h: &Harness<'static, PdfCraftApp>) -> bool {
    h.state().dock.layout().floating.iter().any(|window| window.contains(&pdfcraft_ui_egui::side_panels::PanelId::Tools))
}

/// The middle of the bar of the leftmost or the rightmost dock column: the Tools panel's column on the left, the side
/// panels' column on the right.
fn panel_column_bar(h: &Harness<'static, PdfCraftApp>, leftmost: bool) -> egui::Pos2 {
    let mut bars: Vec<egui::Rect> = h.query_all_by_label("Move panel column").map(|bar| bar.rect()).collect();
    bars.sort_by(|a, b| a.left().total_cmp(&b.left()));
    let bar = if leftmost { bars.first() } else { bars.last() };
    bar.expect("a dock column's bar").center()
}

/// Drags from `from` to `to` and lets go there, one step a frame, passing the drag threshold before the pointer leaves
/// what it pressed. Returns whether the panels are arranged as before (sizes and window places aside).
fn dragging_keeps_the_panel_arrangement(h: &mut Harness<'static, PdfCraftApp>, from: egui::Pos2, to: egui::Pos2) -> bool {
    let before = h.state().dock.layout().clone();
    h.hover_at(from);
    h.run_steps(1);
    h.drag_at(from);
    h.run_steps(1);
    h.hover_at(from + (to - from).normalized() * 12.0);
    h.run_steps(1);
    h.hover_at(to);
    h.run_steps(1);
    h.drop_at(to);
    h.run_steps(4);
    h.state().dock.layout().same_arrangement(&before)
}

/// The middle of the part of page 1 the window shows: a point on the page area, whose body takes no dock drop.
fn on_page_one(h: &Harness<'static, PdfCraftApp>) -> egui::Pos2 {
    let window = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400.0, 900.0));
    h.state().views[0].page_screen_rect(0).expect("page 1 on screen").intersect(window).center()
}

#[test]
fn a_profile_without_preferences_floats_and_moves_no_panel_column() {
    // Under the default profile the Tools panel's column dropped on the page floats, and the side panels' column
    // dropped at the window's left edge leaves the right: the drags reach the dock.
    let mut h = two_page_harness(UiProfile::default());
    let (tools, page) = (panel_column_bar(&h, true), on_page_one(&h));
    assert!(!dragging_keeps_the_panel_arrangement(&mut h, tools, page), "the default profile moves the Tools panel");
    assert!(tools_panel_floats(&h), "into a floating window");
    let mut h = two_page_harness(UiProfile::default());
    let (side, left_edge) = (panel_column_bar(&h, false), egui::pos2(6.0, on_page_one(&h).y));
    assert!(!dragging_keeps_the_panel_arrangement(&mut h, side, left_edge), "the default profile moves the side panels' column");
    for profile in layout_keeping_profiles() {
        let mut h = two_page_harness(profile.clone());
        let (tools, page) = (panel_column_bar(&h, true), on_page_one(&h));
        assert!(dragging_keeps_the_panel_arrangement(&mut h, tools, page), "the Tools panel moved: {profile:?}");
        assert!(!tools_panel_floats(&h) && h.state().left_open(), "the Tools panel stays docked and open: {profile:?}");
        let (side, left_edge) = (panel_column_bar(&h, false), egui::pos2(6.0, on_page_one(&h).y));
        assert!(dragging_keeps_the_panel_arrangement(&mut h, side, left_edge), "the side panels' column moved: {profile:?}");
    }
}

#[test]
fn a_profile_without_preferences_keeps_the_panels_where_they_are() {
    use pdfcraft_ui_egui::side_panels;
    // Only a locked layout and a profile that refuses Preferences keep the layout: neither a read-only nor a
    // comments-only profile does, since Preferences changes no document.
    let read_only = UiProfile { read_only: true, ..UiProfile::default() };
    let comments_only = UiProfile { comments_only: true, ..UiProfile::default() };
    for profile in [read_only, comments_only] {
        assert!(!profile.locks_layout(), "the profile keeps the layout: {profile:?}");
    }
    let toolbar_up = serde_json::json!({"Move": {"panel": "toolbar", "anchor": "document", "placement": {"Edge": "Top"}}});
    let keeping = layout_keeping_profiles().map(|profile| (profile, false));
    for (profile, free) in [(UiProfile::default(), true)].into_iter().chain(keeping) {
        assert_eq!(profile.locks_layout(), !free, "the profile keeps the layout: {profile:?}");
        let mut h = two_page_harness(profile.clone());
        // The Tools panel's header offers no close button, and neither ui.set tools-side, ui.panel {edge} nor
        // ui.dock.apply moves a panel; the Tools panel stays open.
        assert_eq!(shown(&h, "Close All tools"), free, "the Tools panel's close button: {profile:?}");
        let ctx = h.ctx.clone();
        assert_eq!(h.state_mut().set_option(&ctx, "tools-side", "right").is_ok(), free, "ui.set tools-side: {profile:?}");
        let tools_right = side_panels::state(h.state())["tools_side"] == "right";
        assert_eq!(tools_right, free, "the Tools panel on the right: {profile:?}");
        let left = serde_json::json!({"panel": "tools", "edge": "left"});
        assert_eq!(side_panels::command(h.state_mut(), false, &left).is_ok(), free, "ui.panel {{edge}}: {profile:?}");
        let applied = side_panels::dock_method(h.state_mut(), "ui.dock.apply", &serde_json::json!({ "action": toolbar_up }));
        assert_eq!(applied.expect("the desktop answers ui.dock.apply").is_ok(), free, "ui.dock.apply: {profile:?}");
        assert!(h.state().left_open(), "the Tools panel stays open: {profile:?}");
        // Opening a panel and resizing one stay allowed.
        let open = serde_json::json!({"panel": "bookmarks", "open": true});
        assert!(side_panels::command(h.state_mut(), false, &open).is_ok(), "ui.panel {{open}}: {profile:?}");
        let resize = serde_json::json!({"action": {"ResizeColumn": {"panel": "tools", "width": 300.0}}});
        let resized = side_panels::dock_method(h.state_mut(), "ui.dock.apply", &resize).expect("the desktop answers ui.dock.apply");
        assert!(resized.is_ok(), "resizing stays allowed: {profile:?}");
    }
}

// Import and Export form data where Prepare a form doesn't show: pdfcraft 0.23's palette lists only what the menus and
// the shown tool groups list.

/// One page with the text field `name`, filled in with "Ada".
fn form_data_document() -> Vec<u8> {
    let form = "/AcroForm << /Fields [4 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 5 0 R >> >> >>";
    pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R {form} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>".into(),
        "<< /Type /Page /Parent 2 0 R /Annots [4 0 R] >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /V (Ada) /Rect [20 200 180 220] /P 3 0 R /F 4 >>".into(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
    ])
}

/// The SDK's `fill` mode: its base features (search, copy, print, document information, help, the palette, preferences
/// and the signature panel), form filling, Fill & Sign, history and saving. No form design, so no Prepare a form.
fn form_data_fill_mode() -> UiProfile {
    let features = [
        Feature::Search,
        Feature::Copy,
        Feature::Print,
        Feature::DocumentInfo,
        Feature::Help,
        Feature::Palette,
        Feature::Preferences,
        Feature::SignaturePanel,
        Feature::FormFill,
        Feature::FillSign,
        Feature::History,
        Feature::Save,
    ];
    UiProfile { features: Some(features.into_iter().collect()), ..UiProfile::default() }
}

/// The app under `profile` in English with [`form_data_document`] open, its pickers answered by `files`, after a few
/// frames.
fn form_data_menu_harness(profile: UiProfile, files: std::sync::Arc<craft::host::ScriptedFiles>) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host_with_files(files));
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.set_profile(profile);
        app.open_bytes(&egui::Context::default(), "form.pdf", None, form_data_document()).unwrap();
        app
    });
    h.run_steps(4);
    h
}

/// The commands of the Edit menu's own rows, top to bottom (not those of its submenus).
fn form_data_edit_rows(h: &Harness<'_, PdfCraftApp>) -> Vec<String> {
    let mut ids = Vec::new();
    for menu in h.state().menu_bar(&h.ctx).menus.iter().filter(|menu| menu.role == craft::menu::MenuRole::Edit) {
        for node in &menu.children {
            if let craft::menu::Node::Item(item) = node {
                ids.push(item.command.id.clone());
            }
        }
    }
    ids
}

/// How many rows of the menu bar, at any depth, run `id`.
fn form_data_menu_rows(h: &Harness<'_, PdfCraftApp>, id: &str) -> usize {
    fn count(nodes: &[craft::menu::Node], id: &str) -> usize {
        let mut rows = 0;
        for node in nodes {
            match node {
                craft::menu::Node::Item(item) if item.command.id == id => rows += 1,
                craft::menu::Node::Submenu { children, .. } => rows += count(children, id),
                _ => {}
            }
        }
        rows
    }
    h.state().menu_bar(&h.ctx).menus.iter().map(|menu| count(&menu.children, id)).sum()
}

/// Import and Export form data are tools of Prepare a form only, and pdfcraft 0.23's palette lists only what the menus
/// and the shown tool groups list. A profile that fills forms without designing them, as the SDK's fill mode, lists
/// them in Edit after Clear form, where the palette finds them, and they export the form's values and ask for a data
/// file. Where Prepare a form shows, as pdfcraft ships, Edit leaves them to it; a hidden one shows nowhere.
#[test]
fn a_profile_that_fills_forms_without_preparing_them_lists_form_data_after_clear_form() {
    let _gpu = crate::gpu();
    let out = std::path::PathBuf::from("/scripted/form.xfdf");
    let files = std::sync::Arc::new(craft::host::ScriptedFiles::answering([craft::host::Picked::Paths(vec![out.clone()])]));
    let mut h = form_data_menu_harness(form_data_fill_mode(), files.clone());
    let after_clear: Vec<String> = form_data_edit_rows(&h).into_iter().skip_while(|id| id.as_str() != "form.clear").take(3).collect();
    assert_eq!(after_clear, ["form.clear", "form.import_data", "form.export_data"], "Edit lists them after Clear form");
    for id in ["form.import_data", "form.export_data"] {
        assert_eq!(form_data_menu_rows(&h, id), 1, "{id} is in one place");
    }
    // The palette finds them in Edit.
    h.state_mut().palette_open = true;
    h.run_steps(2);
    h.event(egui::Event::Text("form data".into()));
    h.run_steps(3);
    assert!(shown(&h, "Import form data…") && shown(&h, "Export form data…"), "the palette lists both");
    h.state_mut().palette_open = false;
    h.run_steps(2);
    // Edit > Export form data… writes the form's values where the user chooses.
    support::open_menu(&mut h, "Edit");
    support::menu_row(&h, "Export form data…").click();
    assert!(support::step_until(&mut h, |_| files.file(&out).is_some()), "the export is written");
    let written = String::from_utf8(files.file(&out).unwrap_or_default()).unwrap_or_default();
    assert!(written.contains("Ada"), "the export holds the field's value: {written}");
    // Edit > Import form data… asks for the data file.
    support::open_menu(&mut h, "Edit");
    support::menu_row(&h, "Import form data…").click();
    let asked = support::step_until(&mut h, |_| files.requests().iter().any(|request| request.purpose == "import.data"));
    assert!(asked, "the import asks for a file");

    // Where Prepare a form shows, Edit leaves them to its row in View > Tools.
    let every_feature = UiProfile { features: Some(FeatureSet::all()), ..UiProfile::default() };
    for profile in [UiProfile::default(), every_feature] {
        let h = form_data_menu_harness(profile, std::sync::Arc::new(craft::host::ScriptedFiles::new()));
        let edit = form_data_edit_rows(&h);
        assert!(edit.iter().any(|row| row == "form.clear"), "Edit lists Clear form");
        for id in ["form.import_data", "form.export_data"] {
            assert!(!edit.iter().any(|row| row == id), "Edit leaves {id} to Prepare a form");
            assert_eq!(form_data_menu_rows(&h, id), 1, "{id} is in View > Tools > Prepare a form");
        }
    }
    // A profile that hides one of them shows it nowhere.
    let mut hidden = form_data_fill_mode();
    hidden.hidden.insert("form.import_data".to_string());
    let h = form_data_menu_harness(hidden, std::sync::Arc::new(craft::host::ScriptedFiles::new()));
    assert_eq!((form_data_menu_rows(&h, "form.import_data"), form_data_menu_rows(&h, "form.export_data")), (0, 1));
}
