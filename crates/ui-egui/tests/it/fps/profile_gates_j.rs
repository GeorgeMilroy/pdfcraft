//! Review findings from the update to pdfcraft 0.23: steps that scripts and Enhance Scanned File take outside
//! `apply_edit` can be undone under a profile that limits features, Field Properties writes no script without
//! JavaScript, a locked layout keeps the panels' sides, files open and theme modes switch only where the profile
//! allows, a document's waiting questions follow a profile change, an empty signature field shows no Sign tab where
//! signing is refused, and Compare's marks need comments and markup.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_engine::Edit;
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

/// One page with the text fields `note`, `hot` and `focus` and a push button `add`; the pointer entering
/// `hot` sets `note` to "entered", and `focus` taking the focus sets it to "focused". `catalog` and `page` go into the
/// catalog's and the page's dictionaries (an open action, a page's actions).
fn script_form(catalog: &str, page: &str) -> Vec<u8> {
    let form = "/AcroForm << /Fields [4 0 R 5 0 R 6 0 R 8 0 R] /DA (/Helv 0 Tf 0 g) /DR << /Font << /Helv 7 0 R >> >> >>";
    let enter = "/AA << /E << /S /JavaScript /JS (getField\\('note'\\).value = 'entered';) >> >>";
    let focused = "/AA << /Fo << /S /JavaScript /JS (getField\\('note'\\).value = 'focused';) >> >>";
    pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R {form} {catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 400] >>".into(),
        format!("<< /Type /Page /Parent 2 0 R /Annots [4 0 R 5 0 R 6 0 R 8 0 R] {page} >>"),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (note) /V () /Rect [20 350 280 370] /P 3 0 R /F 4 >>".into(),
        "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (add) /Rect [20 300 120 320] /P 3 0 R /F 4 >>".into(),
        format!("<< /Type /Annot /Subtype /Widget /FT /Tx /T (hot) /V () /Rect [20 200 280 260] /P 3 0 R /F 4 {enter} >>"),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into(),
        format!("<< /Type /Annot /Subtype /Widget /FT /Tx /T (focus) /V () /Rect [20 268 280 292] /P 3 0 R /F 4 {focused} >>"),
    ])
}

/// A grey scan with a darker gutter and bars of text, as a one-page PDF, for Enhance Scanned File.
fn scan() -> Vec<u8> {
    let img = image::GrayImage::from_fn(300, 400, |x, y| {
        let light = 0.55 + 0.45 * (x as f32 / 60.0).min(1.0);
        let ink = if (60..360).contains(&y) && (y - 60) % 40 < 6 && (60..240).contains(&x) { 0.12 } else { 0.78 };
        image::Luma([(ink * light * 255.0) as u8])
    });
    let mut png = Vec::new();
    img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    pdfcraft_engine::Session::new().create_from_images(&[("a.png".into(), png)]).unwrap().to_vec()
}

/// Every feature: a profile that limits features and still allows each one.
fn every_feature() -> UiProfile {
    UiProfile { features: Some(FeatureSet::all()), ..UiProfile::default() }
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

/// The value of field `name` in the open document, its parts joined.
fn field_value(h: &Harness<'static, PdfCraftApp>, name: &str) -> String {
    let app = h.state();
    let doc = app.session.get(app.views[0].id);
    doc.and_then(|d| d.form.iter().find(|f| f.name == name).map(|f| f.value.join(","))).unwrap_or_default()
}

/// The centre of field `name`'s widget on screen.
fn field_centre(h: &Harness<'static, PdfCraftApp>, name: &str) -> egui::Pos2 {
    let app = h.state();
    let doc = app.session.get(app.views[0].id).unwrap();
    let field = doc.form.iter().find(|f| f.name == name).unwrap();
    pdfcraft_ui_egui::forms_ui::field_screen_rect(&app.views[0], &doc.info, field, 0).expect("on screen").center()
}

/// Edit > Undo.
fn undo(h: &mut Harness<'static, PdfCraftApp>) {
    let ctx = h.ctx.clone();
    h.state_mut().undo(&ctx);
}

/// The newest notice, after a frame has shown what the app posted.
fn newest_notice(h: &mut Harness<'static, PdfCraftApp>) -> Option<String> {
    h.run_steps(1);
    support::shown_notice(h)
}

/// Undo takes back what a console line changed under a profile that limits features, as it does without
/// one: the script's step is in the profile's undo log.
#[test]
fn a_console_scripts_step_can_be_undone_under_a_profile() {
    let _gpu = crate::gpu();
    for profile in [UiProfile::default(), every_feature()] {
        let mut h = script_harness(profile, script_form("", ""));
        h.state_mut().js_console.input = "this.getField('note').value = 'ran';".into();
        let ctx = h.ctx.clone();
        h.state_mut().run_console(&ctx);
        assert_eq!(field_value(&h, "note"), "ran", "{:?}", h.state().js_console.log);
        undo(&mut h);
        assert_eq!(field_value(&h, "note"), "", "undone; {:?}", newest_notice(&mut h));
    }
}

/// Undo takes back what a push button's script changed under a profile that limits features, as it does
/// without one.
#[test]
fn a_buttons_script_step_can_be_undone_under_a_profile() {
    let _gpu = crate::gpu();
    for profile in [UiProfile::default(), every_feature()] {
        let mut h = script_harness(profile, script_form("", ""));
        let id = h.state().views[0].id;
        let ctx = h.ctx.clone();
        h.state_mut().run_button_script(&ctx, id, "add", "this.getField('note').value = 'ran';");
        assert!(support::step_until(&mut h, |h| field_value(h, "note") == "ran"), "the script ran");
        undo(&mut h);
        assert_eq!(field_value(&h, "note"), "", "undone; {:?}", newest_notice(&mut h));
    }
}

/// Undo takes back what a page's open action changed under a profile that limits features, as it does
/// without one.
#[test]
fn a_page_actions_step_can_be_undone_under_a_profile() {
    let _gpu = crate::gpu();
    let doc = script_form("", "/AA << /O << /S /JavaScript /JS (getField\\('note'\\).value = 'page';) >> >>");
    for profile in [UiProfile::default(), every_feature()] {
        let mut h = script_harness(profile, doc.clone());
        assert!(support::step_until(&mut h, |h| field_value(h, "note") == "page"), "the page's open action ran");
        undo(&mut h);
        assert_eq!(field_value(&h, "note"), "", "undone; {:?}", newest_notice(&mut h));
    }
}

/// Undo takes back what the document's open action changed as it opened under a profile that limits
/// features, as it does without one; and after Revert, which runs the open action again, the step that run takes.
#[test]
fn an_open_actions_step_can_be_undone_under_a_profile_also_after_revert() {
    let _gpu = crate::gpu();
    let doc = script_form("/OpenAction << /S /JavaScript /JS (getField\\('note'\\).value = 'opened';) >>", "");
    for profile in [UiProfile::default(), every_feature()] {
        let mut h = script_harness(profile, doc.clone());
        assert_eq!(field_value(&h, "note"), "opened", "the open action ran");
        undo(&mut h);
        assert_eq!(field_value(&h, "note"), "", "undone; {:?}", newest_notice(&mut h));
        // A step of another kind on top, which Revert discards with the rest before the open action runs again.
        let ctx = h.ctx.clone();
        assert!(h.state_mut().apply_edit(&ctx, Edit::RotatePages { pages: vec![0], degrees: 90 }));
        h.state_mut().revert_active(&ctx);
        assert_eq!(field_value(&h, "note"), "opened", "the open action ran again");
        undo(&mut h);
        assert_eq!(field_value(&h, "note"), "", "undone after Revert; {:?}", newest_notice(&mut h));
    }
}

/// Undo takes back what a field's Mouse Enter script changed under a profile that limits features, as it
/// does without one.
#[test]
fn a_pointer_scripts_step_can_be_undone_under_a_profile() {
    let _gpu = crate::gpu();
    for profile in [UiProfile::default(), every_feature()] {
        let mut h = script_harness(profile, script_form("", ""));
        support::settle(&mut h);
        let hot = field_centre(&h, "hot");
        h.hover_at(hot + egui::vec2(0.0, 150.0));
        h.run_steps(2);
        h.hover_at(hot);
        assert!(support::step_until(&mut h, |h| field_value(h, "note") == "entered"), "Mouse Enter ran");
        undo(&mut h);
        assert_eq!(field_value(&h, "note"), "", "undone; {:?}", newest_notice(&mut h));
    }
}

/// Undo takes back what a field's On Focus script changed under a profile that limits features, as it
/// does without one.
#[test]
fn a_focus_scripts_step_can_be_undone_under_a_profile() {
    let _gpu = crate::gpu();
    for profile in [UiProfile::default(), every_feature()] {
        let mut h = script_harness(profile, script_form("", ""));
        support::settle(&mut h);
        let p = field_centre(&h, "focus");
        h.hover_at(p);
        h.run_steps(1);
        h.drag_at(p);
        h.run_steps(1);
        h.drop_at(p);
        assert!(support::step_until(&mut h, |h| field_value(h, "note") == "focused"), "On Focus ran");
        undo(&mut h);
        assert_eq!(field_value(&h, "note"), "", "undone; {:?}", newest_notice(&mut h));
    }
}

/// Undo takes back Enhance Scanned File under a profile that limits features, as it does without one.
#[test]
fn enhancing_a_scan_can_be_undone_under_a_profile() {
    let _gpu = crate::gpu();
    for profile in [UiProfile::default(), every_feature()] {
        let mut h = script_harness(profile, scan());
        let (_, id) = h.state().active_ids().unwrap();
        let ctx = h.ctx.clone();
        h.state_mut().start_scan_clean(&ctx);
        assert!(h.state().scan_clean_run.is_some(), "started; {:?}", newest_notice(&mut h));
        assert!(support::step_until(&mut h, |h| h.state().scan_clean_run.is_none()), "finished");
        let step = h.state().session.get(id).unwrap().can_undo().map(str::to_owned);
        assert_eq!(step.as_deref(), Some("Enhance scanned file"), "{:?}", newest_notice(&mut h));
        undo(&mut h);
        assert!(h.state().session.get(id).unwrap().can_undo().is_none(), "undone; {:?}", newest_notice(&mut h));
    }
}

/// A step taken outside `apply_edit` once the undo history is full (the engine keeps 100 steps), here
/// Detect fields, is still in the profile's undo log: the full history drops its oldest step for it, and Undo takes
/// the detection back under a profile that limits features, as it does without one.
#[test]
fn a_step_taken_with_the_undo_history_full_can_be_undone_under_a_profile() {
    let _gpu = crate::gpu();
    let paper = pdfcraft_engine::Session::new().create_from_text("t", "Name: ____________________\n\nPhone: ____________________").unwrap().to_vec();
    for profile in [UiProfile::default(), every_feature()] {
        let mut h = script_harness(profile, paper.clone());
        let (_, id) = h.state().active_ids().unwrap();
        for n in 0..100 {
            h.state_mut().session.apply(id, Edit::SetInfo { key: "Title".into(), value: format!("Draft {n}") }).unwrap();
        }
        let ctx = h.ctx.clone();
        assert!(h.state_mut().execute(&ctx, "form.detect"));
        assert_eq!(h.state().session.get(id).unwrap().form.len(), 2, "{:?}", newest_notice(&mut h));
        undo(&mut h);
        assert!(h.state().session.get(id).unwrap().form.is_empty(), "undone; {:?}", newest_notice(&mut h));
    }
}

/// The script the tests below write.
const SCRIPT: &str = "app.alert('x');";

/// Every feature but JavaScript, which a script action and a custom calculation script are.
fn without_javascript() -> UiProfile {
    let mut features = FeatureSet::all();
    features.remove(Feature::JavaScript);
    UiProfile { features: Some(features), ..UiProfile::default() }
}

/// Form.pdf open in Prepare Form under `profile`.
fn prepare_harness(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    use support::AppHarness as _;
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.open_bytes(&egui::Context::default(), "form.pdf", None, include_bytes!("../../data/form.pdf").to_vec()).unwrap();
        app.set_profile(profile);
        app
    });
    h.run_steps(4);
    h.execute("form.prepare");
    h.run_steps(2);
    h
}

/// Opens Field Properties of the text field `city`, on its General tab, as the Fields panel does.
fn open_field_properties(h: &mut Harness<'static, PdfCraftApp>) {
    use support::AppHarness as _;
    h.set_option("dialog", "field-properties:city").unwrap();
    h.run_steps(2);
}

/// Clicks Field Properties' tab `label`.
fn click_tab(h: &mut Harness<'static, PdfCraftApp>, label: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::Tab, label).click();
    h.run_steps(2);
}

/// Types `text` over what the box `label` (a `role`) holds.
fn retype(h: &mut Harness<'static, PdfCraftApp>, role: egui::accesskit::Role, label: &str, text: &str) {
    h.get_by_role_and_label(role, label).click();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by_role_and_label(role, label).type_text(text);
    h.run_steps(2);
}

/// `city`'s actions, as the document has them.
fn city_actions(h: &Harness<'static, PdfCraftApp>) -> Vec<(pdfcraft_engine::FieldTrigger, pdfcraft_engine::FieldAction)> {
    let s = h.state();
    s.session.get(s.views[0].id).map(|doc| doc.field_actions("city")).unwrap_or_default()
}

/// Whether Field Properties is open.
fn field_properties_open(h: &Harness<'static, PdfCraftApp>) -> bool {
    h.state().dialogs.is_open::<pdfcraft_ui_egui::prepare::FieldPropsDialog>()
}

/// Gives `city` a script of its own on On Blur, as Field Properties writes one.
fn add_blur_script(h: &mut Harness<'static, PdfCraftApp>) {
    let actions = vec![(pdfcraft_engine::FieldTrigger::OnBlur, pdfcraft_engine::FieldAction::JavaScript(SCRIPT.into()))];
    let props = pdfcraft_engine::FieldProps { actions: Some(actions), ..Default::default() };
    let ctx = h.ctx.clone();
    assert!(h.state_mut().apply_edit(&ctx, Edit::SetFieldProps { name: "city".into(), props: Box::new(props) }));
    h.run_steps(2);
}

/// Without JavaScript, Field Properties ▸ Actions offers no script: no Run a JavaScript among the actions, no script
/// box for a new action and no Edit on a script's row, which still shows. The default profile offers all three.
#[test]
fn the_actions_tab_offers_no_script_without_javascript() {
    use egui::accesskit::Role;
    for (profile, scripts) in [(UiProfile::default(), true), (without_javascript(), false)] {
        let mut h = prepare_harness(profile);
        add_blur_script(&mut h);
        open_field_properties(&mut h);
        // What is labelled Edit outside the tab: the menu bar's Edit menu and the Edit workspace tab.
        let chrome = h.query_all_by_label("Edit").count();
        click_tab(&mut h, "Actions");
        h.get_by_label("On Blur: Run a JavaScript");
        assert_eq!(h.query_all_by_label("Edit").count(), chrome + usize::from(scripts), "Edit on the script's row: {scripts}");
        let script_boxes = h.query_all_by_role_and_label(Role::MultilineTextInput, "Script:").count();
        assert_eq!(script_boxes, usize::from(scripts), "a new action starts as a script: {scripts}");
        h.get_by_label("Select Action:").click();
        h.run_steps(2);
        assert_eq!(h.query_all_by_label("Run a JavaScript").next().is_some(), scripts, "Run a JavaScript is offered: {scripts}");
    }
}

/// A script action typed while the profile allowed JavaScript is not written once it refuses JavaScript: OK is refused
/// as the profile refuses an edit, and the dialog keeps what was typed. Another action in its place is written.
#[test]
fn ok_writes_no_script_action_once_javascript_is_refused() {
    use egui::accesskit::Role;
    use pdfcraft_engine::{FieldAction, FieldTrigger};
    let mut h = prepare_harness(UiProfile::default());
    open_field_properties(&mut h);
    click_tab(&mut h, "Actions");
    retype(&mut h, Role::MultilineTextInput, "Script:", SCRIPT);
    h.get_by_label("Add").click();
    h.run_steps(2);
    h.get_by_label("Mouse Up: Run a JavaScript");
    h.state_mut().set_profile(without_javascript());
    h.run_steps(2);
    h.get_by_label("OK").click();
    h.run_steps(3);
    assert!(city_actions(&h).is_empty(), "no script is written");
    assert!(field_properties_open(&h), "the dialog stays open with what was typed");
    assert_eq!(support::shown_notice(&h).as_deref(), Some("Not allowed"));
    // A link replaces the script on Mouse Up: no script, so OK writes it.
    retype(&mut h, Role::TextInput, "Value:", "https://example.org");
    h.get_by_label("Add").click();
    h.run_steps(2);
    h.get_by_label("OK").click();
    h.run_steps(3);
    assert_eq!(city_actions(&h), [(FieldTrigger::MouseUp, FieldAction::Uri("https://example.org".into()))]);
    assert!(!field_properties_open(&h), "written, the dialog closes");
}

/// Without JavaScript a field keeps its own scripts: an action added beside one is written, and the script with it.
#[test]
fn a_fields_own_script_is_kept_without_javascript() {
    use egui::accesskit::Role;
    use pdfcraft_engine::{FieldAction, FieldTrigger};
    let mut h = prepare_harness(without_javascript());
    add_blur_script(&mut h);
    open_field_properties(&mut h);
    click_tab(&mut h, "Actions");
    retype(&mut h, Role::TextInput, "Value:", "https://example.org");
    h.get_by_label("Add").click();
    h.run_steps(2);
    h.get_by_label("OK").click();
    h.run_steps(3);
    let link = (FieldTrigger::MouseUp, FieldAction::Uri("https://example.org".into()));
    assert_eq!(city_actions(&h), [link, (FieldTrigger::OnBlur, FieldAction::JavaScript(SCRIPT.into()))], "the script is kept");
    assert!(!field_properties_open(&h), "written, the dialog closes");
}

/// The same for a custom calculation script typed while the profile allowed JavaScript (the Calculate tab then shows
/// it read-only): OK is refused and the field gets no script.
#[test]
fn ok_writes_no_calculation_script_once_javascript_is_refused() {
    use egui::accesskit::Role;
    let mut h = prepare_harness(UiProfile::default());
    open_field_properties(&mut h);
    click_tab(&mut h, "Calculate");
    h.get_by_role_and_label(Role::RadioButton, "Custom calculation script:").click();
    h.run_steps(2);
    retype(&mut h, Role::MultilineTextInput, "Custom calculation script:", "event.value = 1;");
    h.state_mut().set_profile(without_javascript());
    h.run_steps(2);
    h.get_by_label("OK").click();
    h.run_steps(3);
    let s = h.state();
    let city = s.session.get(s.views[0].id).and_then(|doc| doc.form.iter().find(|f| f.name == "city").cloned());
    assert_eq!(city.and_then(|f| f.actions.scripts.calculate), None, "no calculation script is written");
    assert!(field_properties_open(&h), "the dialog stays open with what was typed");
    assert_eq!(support::shown_notice(&h).as_deref(), Some("Not allowed"));
}

/// A step of Field Properties that wrote a script is JavaScript too, as a script edit is: once the profile refuses
/// JavaScript, Redo doesn't write the script back.
#[test]
fn redo_writes_no_script_once_javascript_is_refused() {
    use egui::accesskit::Role;
    use pdfcraft_engine::{FieldAction, FieldTrigger};
    let mut h = prepare_harness(UiProfile::default());
    open_field_properties(&mut h);
    click_tab(&mut h, "Actions");
    retype(&mut h, Role::MultilineTextInput, "Script:", SCRIPT);
    h.get_by_label("Add").click();
    h.run_steps(2);
    h.get_by_label("OK").click();
    h.run_steps(3);
    let script = (FieldTrigger::MouseUp, FieldAction::JavaScript(SCRIPT.into()));
    assert_eq!(city_actions(&h), [script], "the script is written");
    let ctx = h.ctx.clone();
    h.state_mut().undo(&ctx);
    h.run_steps(2);
    assert!(city_actions(&h).is_empty(), "Undo takes it back");
    h.state_mut().set_profile(without_javascript());
    h.state_mut().redo(&ctx);
    h.run_steps(2);
    assert!(city_actions(&h).is_empty(), "Redo doesn't write it back");
    assert_eq!(support::shown_notice(&h).as_deref(), Some("Not allowed"));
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

/// The app with Preferences open on the default layout (the Tools panel on the left, the rail on the right), after
/// the control channel's `moved` changed that layout and `profile` was set, a few frames on.
fn moved_under_preferences(moved: serde_json::Value, profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    let mut h = two_page_harness(UiProfile::default());
    h.state_mut().open_preferences();
    h.run_steps(4);
    let app = h.state_mut();
    pdfcraft_ui_egui::side_panels::command(app, false, &moved).unwrap();
    app.set_profile(profile);
    h.run_steps(4);
    h
}

#[test]
fn preferences_keep_the_tools_panel_and_the_rail_on_their_sides_in_a_locked_layout() {
    use craft::behavior::DockSide;
    let locked = UiProfile { lock_layout: true, ..UiProfile::default() };
    for (profile, unlocked) in [(UiProfile::default(), true), (locked, false)] {
        // Neither side is offered in a locked layout.
        let mut h = two_page_harness(profile.clone());
        h.state_mut().open_preferences();
        h.run_steps(4);
        for row in ["Tools panel side", "Navigation rail side"] {
            assert_eq!(shown(&h, row), unlocked, "{row} offered: {unlocked}");
        }
        // Preferences applies its whole draft whenever the app differs from it, so one opened on the default layout puts
        // a moved Tools panel or rail back, unless the layout is locked by then.
        let h = moved_under_preferences(serde_json::json!({"panel": "tools", "edge": "right"}), profile.clone());
        let tools_right = pdfcraft_ui_egui::side_panels::state(h.state())["tools_side"] == "right";
        assert_eq!(tools_right, !unlocked, "the Tools panel kept on the right: {}", !unlocked);
        let h = moved_under_preferences(serde_json::json!({"rail_side": "left"}), profile);
        assert_eq!(h.state().rail_side == DockSide::Start, !unlocked, "the rail kept on the left: {}", !unlocked);
    }
}

/// Preferences off, as the SDK's `preferences: false` gives it.
fn without_preferences() -> UiProfile {
    UiProfile { features: Some(Feature::ALL.into_iter().filter(|f| *f != Feature::Preferences).collect()), ..UiProfile::default() }
}

#[test]
fn the_control_channel_resets_the_layout_only_while_the_profile_shows_its_command() {
    use pdfcraft_ui_egui::side_panels;
    let hidden = UiProfile { hidden: ["ui.dock.reset".to_string()].into(), ..UiProfile::default() };
    for (profile, allowed) in [(UiProfile::default(), true), (without_preferences(), false), (hidden, false)] {
        // `ui.dock.reset` puts a Tools panel moved to the right back on the left, unless the profile refuses the command.
        let mut h = two_page_harness(UiProfile::default());
        let app = h.state_mut();
        side_panels::command(app, false, &serde_json::json!({"panel": "tools", "edge": "right"})).unwrap();
        app.set_profile(profile.clone());
        assert_eq!(side_panels::command(app, true, &serde_json::Value::Null).is_ok(), allowed, "ui.dock.reset answered: {profile:?}");
        let tools_right = side_panels::state(h.state())["tools_side"] == "right";
        assert_eq!(tools_right, !allowed, "the Tools panel kept on the right: {profile:?}");
    }
}

// Opening files and switching the theme mode where pdfcraft reaches them around the profile: a tool chosen with no
// document open, the control channel's ui.open, View ▸ Switch light / dark theme and the theme option (ui.set theme).

/// The app under `profile` in English, with no document open; `setup` runs before the first frame.
fn no_document_harness(profile: UiProfile, setup: impl FnOnce(&mut PdfCraftApp) + 'static) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.set_profile(profile);
        setup(&mut app);
        app
    });
    h.run_steps(4);
    h
}

#[test]
fn a_tool_chosen_with_no_document_asks_for_a_file_only_where_files_open() {
    let without_app: FeatureSet = Feature::ALL.into_iter().filter(|f| *f != Feature::App).collect();
    let cases =
        [(UiProfile::default(), true), (hiding(&["file.open"]), false), (UiProfile { features: Some(without_app), ..UiProfile::default() }, false)];
    for (profile, asks) in cases {
        let files = std::sync::Arc::new(craft::host::ScriptedFiles::new());
        let mut app = support::test_app(support::host_with_files(files.clone()));
        let ctx = egui::Context::default();
        app.set_option(&ctx, "language", "en").unwrap();
        app.set_profile(profile);
        app.run_command(&ctx, "export.text");
        assert_eq!(files.requests().len(), usize::from(asks), "the Open picker");
        assert!(app.views.is_empty(), "nothing opened");
        if !asks {
            assert_eq!(app.last_notice.as_deref(), Some("Open a document first"), "the command says why instead");
        }
    }
}

#[test]
fn the_control_channel_opens_files_only_where_the_profile_lets_files_open() {
    let _gpu = crate::gpu();
    let dir = std::env::temp_dir().join(format!("pdfcraft-fps-ui-open-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("doc.pdf").to_string_lossy().into_owned();
    std::fs::write(&path, support::fixtures::pdf_pages(1)).unwrap();
    for (profile, opens) in [(UiProfile::default(), true), (hiding(&["file.open"]), false)] {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut h = no_document_harness(profile, move |app| app.attach_control(craft::automation::ControlChannel::new(rx), None));
        let reply = crate::control::call(&mut h, &tx, "ui.open", serde_json::json!({ "path": path }));
        assert_eq!(reply.is_ok(), opens, "{reply:?}");
        if opens {
            support::wait_until(&mut h, "the file to open", |app| app.views.len() == 1);
        } else {
            h.run_steps(4);
            assert!(h.state().views.is_empty(), "nothing opened");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn switching_light_and_dark_skips_a_mode_the_profile_refuses() {
    use craft::theme::ModeChoice;
    let _gpu = crate::gpu();
    for (profile, after) in [(UiProfile::default(), ModeChoice::Dark), (hiding(&["view.theme.dark"]), ModeChoice::Light)] {
        let mut h = no_document_harness(profile, |app| app.set_theme_preference(ModeChoice::Light));
        let ctx = h.ctx.clone();
        assert!(h.state_mut().execute(&ctx, "view.theme"), "View ▸ Switch light / dark theme runs");
        h.run_steps(2);
        assert_eq!(h.state().theme_preference, after);
    }
}

#[test]
fn the_theme_option_refuses_a_mode_the_profile_refuses() {
    use craft::theme::ModeChoice;
    for (profile, allowed) in [(UiProfile::default(), true), (hiding(&["view.theme.dark"]), false)] {
        let mut app = support::test_app(support::host());
        let ctx = egui::Context::default();
        app.set_profile(profile);
        app.set_theme_preference(ModeChoice::Light);
        assert_eq!(app.set_option(&ctx, "theme", "dark").is_ok(), allowed, "ui.set theme dark");
        assert_eq!(app.theme_preference == ModeChoice::Dark, allowed);
    }
}

/// A one-page PDF whose catalog also holds `catalog` (`/PageMode /FullScreen`, say).
fn with_catalog(catalog: &str) -> Vec<u8> {
    pdf(&[
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 200 300] >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R >>".to_owned(),
    ])
}

/// The app under `profile` with `bytes` open.
fn question_harness(profile: UiProfile, bytes: Vec<u8>) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.set_profile(profile);
        app.open_bytes(&egui::Context::default(), "doc.pdf", None, bytes).unwrap();
        app
    });
    h.run_steps(4);
    h
}

#[test]
fn a_waiting_web_link_question_closes_and_opens_nothing_once_the_profile_turns_links_off() {
    use craft::ui::dialog::{PromptChoice, StandardPrompt};
    use pdfcraft_engine::js::{JsOutput, Request};
    let launch = || JsOutput { requests: vec![Request::LaunchUrl("https://example.org/".into())], ..JsOutput::default() };
    // Not answered and answered before links were turned off; the last case keeps them on and opens the address.
    for (answered, links_off) in [(false, true), (true, true), (true, false)] {
        let mut h = question_harness(UiProfile::default(), with_catalog(""));
        let (id, ctx) = (h.state().views[0].id, h.ctx.clone());
        h.state_mut().handle_js(&ctx, id, launch());
        h.run_steps(2);
        assert!(h.state().dialogs.is_open::<StandardPrompt>(), "the default profile asks");
        if answered {
            // The question's default button is Cancel.
            h.state_mut().dialogs.get_mut::<StandardPrompt>().expect("asked").set_choice(PromptChoice::Proceed);
            assert!(h.state_mut().dialogs.confirm::<StandardPrompt>(&ctx));
        }
        if links_off {
            h.state_mut().set_profile(UiProfile { external_links: Some(false), ..UiProfile::default() });
        }
        let opened = support::step_collecting_urls(&mut h, 3);
        assert_eq!(opened.is_empty(), links_off, "answered: {answered}, links off: {links_off}: {opened:?}");
        assert!(h.state().pending_link.is_none() && !h.state().dialogs.is_open::<StandardPrompt>(), "answered: {answered}");
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_waiting_question_about_another_pdf_closes_once_the_profile_refuses_opening_files() {
    use craft::ui::dialog::StandardPrompt;
    let mut no_app = FeatureSet::all();
    no_app.remove(Feature::App);
    let hidden = UiProfile { hidden: ["file.open".to_owned()].into(), ..UiProfile::default() };
    let without_app = UiProfile { features: Some(no_app), ..UiProfile::default() };
    for profile in [hidden, without_app] {
        let mut h = question_harness(UiProfile::default(), with_catalog(""));
        // What following a link to another PDF by its absolute path leaves waiting for consent (`open_remote_link`).
        let (source, path) = (h.state().views[0].id, std::env::temp_dir().join("pdfcraft-fps-question-other.pdf"));
        let destination = pdfcraft_render::RemoteDestination::Default;
        h.state_mut().pending_remote_link = Some(pdfcraft_ui_egui::PendingRemoteLink { source, path, destination });
        h.run_steps(2);
        assert!(h.state().dialogs.is_open::<StandardPrompt>(), "the default profile asks");
        h.state_mut().set_profile(profile);
        h.run_steps(2);
        assert!(h.state().pending_remote_link.is_none() && !h.state().dialogs.is_open::<StandardPrompt>());
    }
}

#[test]
fn a_documents_full_screen_question_follows_the_profile() {
    use craft::ui::dialog::{PromptChoice, StandardPrompt};
    fn asking(h: &Harness<'_, PdfCraftApp>) -> bool {
        h.state().dialogs.is_open::<StandardPrompt>()
    }
    let refusing = || UiProfile { hidden: ["view.full_screen".to_owned()].into(), ..UiProfile::default() };
    let full_screen = || with_catalog("/PageMode /FullScreen");
    // The default profile is asked as the document opens, a profile that refuses full screen is not. Checked before a
    // frame's logic runs, which closes a question the profile refuses.
    for (profile, asks) in [(refusing(), false), (UiProfile::default(), true)] {
        let mut h = question_harness(profile, with_catalog(""));
        let ctx = h.ctx.clone();
        h.state_mut().open_bytes(&ctx, "full.pdf", None, full_screen()).unwrap();
        assert_eq!(asking(&h), asks, "asked as it opens");
    }
    // Asked, then the profile comes to refuse full screen: the question closes.
    let mut h = question_harness(UiProfile::default(), full_screen());
    assert!(asking(&h), "the default profile asks");
    h.state_mut().set_profile(refusing());
    h.run_steps(2);
    assert!(!asking(&h) && !h.state().full_screen(), "the question is still open");
    // Answered Full Screen, then refused before the answer is taken: the window stays as it is. The default profile
    // enters full screen.
    for refused in [true, false] {
        let mut h = question_harness(UiProfile::default(), full_screen());
        let ctx = h.ctx.clone();
        // The question's default button is Not now.
        h.state_mut().dialogs.get_mut::<StandardPrompt>().expect("asked").set_choice(PromptChoice::Proceed);
        assert!(h.state_mut().dialogs.confirm::<StandardPrompt>(&ctx));
        if refused {
            h.state_mut().set_profile(refusing());
        }
        h.run_steps(2);
        assert_eq!(h.state().full_screen(), !refused, "refused: {refused}");
        if refused {
            assert_eq!(support::shown_notice(&h).as_deref(), Some("Not allowed"));
        }
    }
}

/// One 300×200 page with an empty signature field, "Approver", roomy enough for a sign tab with its label.
fn signature_field() -> Vec<u8> {
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [4 0 R] >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Approver) /Rect [20 20 280 80] /P 3 0 R /F 4 >>",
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

/// The app with [`signature_field`] open at 150 % under the default profile, the side panes closed, after a few
/// frames. The Select tool is chosen, as when the app starts.
fn sign_tab_harness() -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(|cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        let ctx = egui::Context::default();
        app.set_option(&ctx, "language", "en").unwrap();
        app.open_bytes(&ctx, "sign-field.pdf", None, signature_field()).unwrap();
        app.set_option(&ctx, "left", "closed").unwrap();
        app.set_option(&ctx, "panel", "none").unwrap();
        app.set_option(&ctx, "zoom", "150").unwrap();
        app
    });
    h.run_steps(8);
    h
}

/// Where the signature field Approver is on screen in the last frame.
fn approver_rect(h: &Harness<'static, PdfCraftApp>) -> egui::Rect {
    let s = h.state();
    let doc = s.session.get(s.views[0].id).expect("the document is open");
    let f = doc.form.iter().find(|f| f.name == "Approver").expect("the signature field");
    pdfcraft_ui_egui::forms_ui::field_screen_rect(&s.views[0], &doc.info, f, 0).expect("the field is on screen")
}

/// Whether the last frame painted a "Sign" label on the signature field Approver: its sign tab's.
fn sign_tab_painted(h: &Harness<'static, PdfCraftApp>) -> bool {
    fn on_field(shape: &egui::Shape, field: egui::Rect) -> bool {
        match shape {
            egui::Shape::Vec(shapes) => shapes.iter().any(|s| on_field(s, field)),
            egui::Shape::Text(text) => text.galley.text() == "Sign" && field.contains(text.pos),
            _ => false,
        }
    }
    let field = approver_rect(h);
    h.output().shapes.iter().any(|clipped| on_field(&clipped.shape, field))
}

/// A click at `at`, and the frames the app takes to answer it.
fn click_and_wait(h: &mut Harness<'static, PdfCraftApp>, at: egui::Pos2) {
    h.hover_at(at);
    h.run_steps(2);
    h.drag_at(at);
    h.drop_at(at);
    h.run_steps(4);
}

/// An empty signature field shows its sign tab only while the profile lets a click on it sign. With `sign.digital`
/// hidden, digital signatures off or a read-only profile, no "Sign" chip is painted on the field, and a click there
/// reaches nothing that signs: no signing starts and nothing says "Not allowed". Hiding certifying alone keeps the tab,
/// and the default profile paints it as pdfcraft does, again after each of those profiles.
#[test]
fn an_empty_signature_field_shows_no_sign_tab_while_the_profile_refuses_signing() {
    let _gpu = crate::gpu();
    let mut h = sign_tab_harness();
    assert!(sign_tab_painted(&h), "the default profile paints the sign tab");
    let hiding = |id: &str| UiProfile { hidden: [id.to_string()].into_iter().collect(), ..UiProfile::default() };
    let no_signatures: FeatureSet = Feature::ALL.into_iter().filter(|f| *f != Feature::DigitalSignatures).collect();
    let refusing = [
        ("sign.digital hidden", hiding("sign.digital")),
        ("digital signatures off", UiProfile { features: Some(no_signatures), ..UiProfile::default() }),
        ("read-only", UiProfile { read_only: true, ..UiProfile::default() }),
    ];
    for (what, profile) in refusing {
        h.state_mut().set_profile(profile);
        h.run_steps(4);
        assert!(!sign_tab_painted(&h), "{what}: no sign tab is painted");
        // On the tab's chip, with or without its label: the chip starts 3 points into the field and is 18 points tall.
        let at = approver_rect(&h).min + egui::vec2(12.0, 12.0);
        click_and_wait(&mut h, at);
        assert!(h.state().sign_draft.is_none(), "{what}: a click where the tab was starts no signing");
        // A click that reached the tab's part or the field's part would go to start_signing, which refuses it with
        // "Not allowed". No part is under the click, so nothing is refused either.
        assert_ne!(support::shown_notice(&h).as_deref(), Some("Not allowed"), "{what}: the click reaches no part that would sign");
        h.state_mut().set_profile(UiProfile::default());
        h.run_steps(4);
        assert!(sign_tab_painted(&h), "{what}: the default profile paints it again");
    }
    h.state_mut().set_profile(hiding("sign.certify"));
    h.run_steps(4);
    assert!(sign_tab_painted(&h), "certifying is another command: the tab stays");
}

/// Two versions of a short text, the newer with two differences.
fn two_versions() -> (Vec<u8>, Vec<u8>) {
    let s = pdfcraft_engine::Session::new();
    let v1 = s.create_from_text("t", "Delivery within five days. Returns accepted.").unwrap().to_vec();
    let v2 = s.create_from_text("t", "Delivery within three days. Returns accepted for a week.").unwrap().to_vec();
    (v1, v2)
}

/// The two versions compared under `profile`: the Compare panel shows their differences.
fn compared(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    let (v1, v2) = two_versions();
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        let ctx = egui::Context::default();
        app.set_option(&ctx, "language", "en").unwrap();
        app.open_bytes(&ctx, "v1.pdf", None, v1).unwrap();
        app.open_bytes(&ctx, "v2.pdf", None, v2).unwrap();
        app.set_profile(profile);
        app
    });
    h.run_steps(4);
    h.state_mut().compare_old = h.state().views.first().map(|v| v.id);
    let ctx = h.ctx.clone();
    h.state_mut().run_compare(&ctx);
    h.run_steps(3);
    h
}

/// Mark as comments adds notes and text highlights to the newer document, so the Compare panel offers it only while
/// the profile allows comments and markup: not in a view-only profile, nor in one with the app but neither.
#[test]
fn compare_offers_mark_as_comments_only_with_comments_and_markup() {
    let _gpu = crate::gpu();
    let app_only = UiProfile { features: Some([Feature::App].into_iter().collect::<FeatureSet>()), ..UiProfile::default() };
    for (profile, offered) in [(UiProfile::default(), true), (UiProfile { read_only: true, ..UiProfile::default() }, false), (app_only, false)] {
        let h = compared(profile);
        assert_eq!(support::right(h.state()), Some(pdfcraft_ui_egui::RightPanel::Compare), "the Compare panel shows");
        assert!(h.query_all_by_label("Report…").next().is_some(), "with its report");
        assert_eq!(h.query_all_by_label("Mark as comments").next().is_some(), offered, "Mark as comments");
    }
}

// Importing comment and form data: an import needs comments for the comments the file brings and form filling for its
// field values.

/// The field `note`'s value as XFDF writes it, for [`form_data_xfdf`].
const FORM_DATA_NOTE_VALUE: &str = r#"<field name="note"><value>Ada</value></field>"#;
/// A note comment on the first page as XFDF writes it, for [`form_data_xfdf`].
const FORM_DATA_NOTE_COMMENT: &str = r#"<text page="0" rect="20,20,40,40" name="c1"/>"#;

/// An XFDF data file whose `<annots>` holds `annots` and whose `<fields>` holds `fields`, each left out when empty.
fn form_data_xfdf(annots: &str, fields: &str) -> String {
    let annots = if annots.is_empty() { String::new() } else { format!("<annots>{annots}</annots>") };
    let fields = if fields.is_empty() { String::new() } else { format!("<fields>{fields}</fields>") };
    format!(r#"<?xml version="1.0" encoding="UTF-8"?><xfdf xmlns="http://ns.adobe.com/xfdf/">{annots}{fields}</xfdf>"#)
}

/// What importing `data` needs: whether comments, and whether form filling.
fn form_data_needs(data: &[u8]) -> (bool, bool) {
    let needs = pdfcraft_ui_egui::features::import_features(data);
    (needs.contains(Feature::Comments), needs.contains(Feature::FormFill))
}

/// An import needs comments for the comments the file brings and form filling for its field values, read from the
/// file as the engine reads it. A file that can't be read counts as field values, and as comments too with a PDF
/// header near its start. The profile judges an import by that, and the comments-only flag takes comment data only.
#[test]
fn importing_data_needs_comments_for_its_comments_and_form_filling_for_its_field_values() {
    let values = form_data_xfdf("", FORM_DATA_NOTE_VALUE);
    let comments = form_data_xfdf(FORM_DATA_NOTE_COMMENT, "");
    let both = form_data_xfdf(FORM_DATA_NOTE_COMMENT, FORM_DATA_NOTE_VALUE);
    assert_eq!(form_data_needs(values.as_bytes()), (false, true), "XFDF field values");
    assert_eq!(form_data_needs(comments.as_bytes()), (true, false), "XFDF comments");
    assert_eq!(form_data_needs(both.as_bytes()), (true, true), "XFDF comments and field values");
    let fdf = |body: &str| format!("%FDF-1.2\n1 0 obj\n<< /FDF << {body} >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n");
    let fdf_values = fdf("/Fields [<< /T (note) /V (Ada) >>]");
    let fdf_comment = fdf("/Annots [<< /Type /Annot /Subtype /Text /Rect [10 10 30 30] /Page 0 >>]");
    assert_eq!(form_data_needs(fdf_values.as_bytes()), (false, true), "FDF field values");
    assert_eq!(form_data_needs(fdf_comment.as_bytes()), (true, false), "FDF comments");
    assert_eq!(form_data_needs(b"<fields><note>Ada</note></fields>"), (false, true), "Acrobat's XML form data");
    assert_eq!(form_data_needs(b"note\nAda\n"), (false, true), "CSV");
    assert_eq!(form_data_needs(b"note\tadd\nAda\tx\n"), (false, true), "tab-delimited text");
    assert_eq!(form_data_needs(&pages(1)), (true, false), "another PDF's comments");
    // The engine reads a file it can't import as data as a PDF when it finds a PDF header near its start.
    let after_junk = [b"junk\n".as_slice(), pages(1).as_slice()].concat();
    assert_eq!(form_data_needs(&after_junk), (true, true), "a PDF after a line of junk");
    // Data that can't be read gives no comments but by such a header; an XFA form may still take its field values.
    assert_eq!(form_data_needs(b"<xfdf"), (false, true), "XML that doesn't read");
    assert_eq!(form_data_needs(b"%FDF-1.2\nnot FDF\n"), (false, true), "FDF that doesn't read");
    let broken_before_pdf = [b"<xfdf\n".as_slice(), pages(1).as_slice()].concat();
    assert_eq!(form_data_needs(&broken_before_pdf), (true, true), "XML that doesn't read, before a PDF");
    // The engine's import reads a file as XFA data by its root, and can read XFDF with a long prolog so, as it reads
    // these two: XFDF behind the declaration and 100 short comments, and XFDF whose start tag the end of the first
    // 64 KiB cuts to `<x`. An XFA form takes such a file as its data or refuses it, so the file counts as field values
    // whatever it holds.
    let behind = |prolog: &str| format!(r#"<?xml version="1.0"?>{prolog}<xfdf><annots>{FORM_DATA_NOTE_COMMENT}</annots></xfdf>"#);
    let past_comments = behind(&"<!--c-->".repeat(100));
    assert_eq!(form_data_needs(behind(&"<!--c-->".repeat(99)).as_bytes()), (true, false), "XFDF behind 99 comments");
    assert_eq!(form_data_needs(past_comments.as_bytes()), (true, true), "XFDF behind 100 comments");
    let filler = 65_534 - r#"<?xml version="1.0"?>"#.len() - "<!---->".len();
    let cut = behind(&format!("<!--{}-->", "c".repeat(filler)));
    assert_eq!(cut.find("<xfdf"), Some(65_534));
    assert_eq!(form_data_needs(cut.as_bytes()), (true, true), "XFDF whose start tag the first 64 KiB cut");
    assert_eq!(form_data_needs(br#"<?xml version="1.0"?><form1><note>Ada</note></form1>"#), (false, true), "an XFA form's data");

    let import = |data: &str| Edit::ImportData { name: "data".into(), bytes: std::sync::Arc::new(data.as_bytes().to_vec()) };
    let edits = [import(values.as_str()), import(comments.as_str()), import(both.as_str()), import("note\nAda\n")];
    let only = |features: &[Feature]| UiProfile { features: Some(features.iter().copied().collect()), ..UiProfile::default() };
    let cases = [
        ("form filling", only(&[Feature::FormFill]), [true, false, false, true]),
        ("comments", only(&[Feature::Comments]), [false, true, false, false]),
        ("both", only(&[Feature::Comments, Feature::FormFill]), [true; 4]),
        ("the comments-only flag", UiProfile { comments_only: true, ..UiProfile::default() }, [false, true, false, false]),
        ("as pdfcraft ships", UiProfile::default(), [true; 4]),
    ];
    for (who, profile, allowed) in cases {
        let judged: Vec<bool> = edits.iter().map(|edit| profile.allows_edit(edit)).collect();
        assert_eq!(judged, allowed, "{who}: field values, comments, both, a table");
    }
    // The comments behind the declaration and 100 short comments need form filling too: the import reads that file
    // as XFA data.
    let past = import(past_comments.as_str());
    assert!(!only(&[Feature::Comments]).allows_edit(&past), "comments alone");
    assert!(!UiProfile { comments_only: true, ..UiProfile::default() }.allows_edit(&past), "the comments-only flag");
    assert!(only(&[Feature::Comments, Feature::FormFill]).allows_edit(&past), "both");
}

/// A profile that fills forms without comments, as the SDK's `fill` mode: form filling, Fill & Sign, history and
/// saving.
fn form_data_fill_profile() -> UiProfile {
    let features = [Feature::FormFill, Feature::FillSign, Feature::History, Feature::Save];
    UiProfile { features: Some(features.into_iter().collect()), ..UiProfile::default() }
}

/// The app under `profile` with [`script_form`]'s form open (its field `note` empty), its pickers answered by `files`.
fn form_data_import_harness(profile: UiProfile, files: std::sync::Arc<craft::host::ScriptedFiles>) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host_with_files(files));
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.set_profile(profile);
        app.open_bytes(&egui::Context::default(), "form.pdf", None, script_form("", "")).unwrap();
        app
    });
    h.run_steps(4);
    h
}

/// Import form data…, the user choosing the XFDF file `data`: whether the command ran.
fn import_form_data_file(h: &mut Harness<'static, PdfCraftApp>, files: &craft::host::ScriptedFiles, data: &str) -> bool {
    files.queue(craft::host::Picked::Contents(vec![("data.xfdf".to_owned(), data.as_bytes().to_vec())]));
    let ctx = h.ctx.clone();
    let ran = h.state_mut().execute(&ctx, "form.import_data");
    h.run_steps(3);
    ran
}

/// How many comments the open document has.
fn form_data_comments(h: &Harness<'static, PdfCraftApp>) -> usize {
    let app = h.state();
    app.session.get(app.views[0].id).map_or(0, |d| d.info.annotations.len())
}

/// A profile that fills forms without comments imports a file's field values, and the import undoes under it; a file
/// that also brings a comment is refused whole. With comments too, the same file imports both.
#[test]
fn a_profile_that_fills_forms_imports_field_values_and_refuses_a_files_comments() {
    let _gpu = crate::gpu();
    let values = form_data_xfdf("", FORM_DATA_NOTE_VALUE);
    let both = form_data_xfdf(FORM_DATA_NOTE_COMMENT, FORM_DATA_NOTE_VALUE);
    let files = std::sync::Arc::new(craft::host::ScriptedFiles::new());
    let mut h = form_data_import_harness(form_data_fill_profile(), files.clone());
    let comments = form_data_comments(&h);
    assert!(import_form_data_file(&mut h, &files, &values), "the profile offers Import form data…");
    assert!(support::step_until(&mut h, |h| field_value(h, "note") == "Ada"), "imported; {:?}", newest_notice(&mut h));
    undo(&mut h);
    assert_eq!(field_value(&h, "note"), "", "undone; {:?}", newest_notice(&mut h));
    assert!(import_form_data_file(&mut h, &files, &both));
    let refused = support::step_until(&mut h, |h| support::shown_notice(h).as_deref() == Some("Not allowed"));
    assert!(refused, "the file's comment needs comments; {:?}", newest_notice(&mut h));
    assert_eq!((field_value(&h, "note"), form_data_comments(&h)), (String::new(), comments), "nothing of it is imported");

    let files = std::sync::Arc::new(craft::host::ScriptedFiles::new());
    let mut h = form_data_import_harness(every_feature(), files.clone());
    let comments = form_data_comments(&h);
    assert!(import_form_data_file(&mut h, &files, &both));
    assert!(support::step_until(&mut h, |h| field_value(h, "note") == "Ada"), "imported; {:?}", newest_notice(&mut h));
    assert_eq!(form_data_comments(&h), comments + 1, "and its comment");
}

/// A time-out a script set writes a field once it falls due, run by the call that runs a page's actions and then its
/// timers, as a step of its own: Undo takes it back under a profile that limits features, as under the default profile.
#[test]
fn a_timers_step_can_be_undone_under_a_profile() {
    let _gpu = crate::gpu();
    for profile in [UiProfile::default(), every_feature()] {
        let mut h = script_harness(profile, script_form("", ""));
        let id = h.state().views[0].id;
        let script = "app.setTimeOut('getField(\"note\").value = \"timed\";', 50);";
        let set = h.state_mut().session.run_javascript(id, script, None).expect("runs");
        assert_eq!(set.error, None, "the time-out is set");
        assert_eq!(field_value(&h, "note"), "", "and hasn't run yet");
        assert!(support::step_until(&mut h, |h| field_value(h, "note") == "timed"), "the time-out wrote the field");
        undo(&mut h);
        assert_eq!(field_value(&h, "note"), "", "undone; {:?}", newest_notice(&mut h));
    }
}

/// The dynamic form of two signature boxes (pdfcraft-xfa's fixture): `sign`, whose preSign script shows a notice, fills
/// `when` and locks it, and whose postSign script fills `after`; and `plain`, with no signing scripts.
fn sign_script_form() -> Vec<u8> {
    pdfcraft_xfa::fixtures::shell(&pdfcraft_xfa::fixtures::signing_events_template())
}

/// The field `name` of the document in the tab in front, a dynamic form's field also by the last part of its full name
/// (`….name[0]`): its full name, and its value with its parts joined.
fn field_of_the_tab_in_front(h: &Harness<'static, PdfCraftApp>, name: &str) -> Option<(String, String)> {
    let app = h.state();
    let suffix = format!(".{name}[0]");
    let doc = app.active_ids().and_then(|(_, id)| app.session.get(id))?;
    doc.form.iter().find(|f| f.name == name || f.name.ends_with(&suffix)).map(|f| (f.name.clone(), f.value.join(",")))
}

/// The value of [`field_of_the_tab_in_front`] `name`, empty without the field.
fn value_of_the_field_in_front(h: &Harness<'static, PdfCraftApp>, name: &str) -> String {
    field_of_the_tab_in_front(h, name).map(|(_, value)| value).unwrap_or_default()
}

/// Edit > Redo.
fn redo_in_the_tab_in_front(h: &mut Harness<'static, PdfCraftApp>) {
    let ctx = h.ctx.clone();
    h.state_mut().redo(&ctx);
}

/// Start signing the dynamic form's box `sign` in the tab in front, as a click on the empty box does: the Sign dialog
/// shows, and the box's preSign script runs as signing begins.
fn start_signing_the_sign_box(h: &mut Harness<'static, PdfCraftApp>) {
    let sign = field_of_the_tab_in_front(h, "sign").map(|(name, _)| name).expect("the form has the box");
    let ctx = h.ctx.clone();
    h.state_mut().start_signing(&ctx, 0, None, Some(sign), None);
    h.run_steps(2);
    assert!(h.state().sign_draft.is_some(), "the Sign dialog shows; {:?}", newest_notice(h));
}

/// Signing a dynamic form's box runs its preSign script as a step of its own, which cancelling signing takes back.
/// Under a profile that limits features that step is in the profile's undo log, and taking it back steps the log too:
/// Redo after the cancel puts the script's change back, as it does under the default profile.
#[test]
fn a_cancelled_presign_step_can_be_redone_under_a_profile() {
    let _gpu = crate::gpu();
    for profile in [UiProfile::default(), every_feature()] {
        let mut h = script_harness(profile, sign_script_form());
        start_signing_the_sign_box(&mut h);
        assert_eq!(value_of_the_field_in_front(&h, "when"), "signed", "the preSign script ran");
        h.state_mut().sign_draft = None;
        h.run_steps(3);
        assert_eq!(value_of_the_field_in_front(&h, "when"), "", "cancelling took it back");
        redo_in_the_tab_in_front(&mut h);
        assert_eq!(value_of_the_field_in_front(&h, "when"), "signed", "redone; {:?}", newest_notice(&mut h));
    }
}

/// A step that comes on top of the preSign step while the Sign dialog is open (an embedding host's import, say) leaves
/// the preSign step in the history when signing is cancelled. Under a profile that limits features Undo then takes
/// back both, as it does under the default profile.
#[test]
fn a_presign_step_left_under_another_can_be_undone_under_a_profile() {
    let _gpu = crate::gpu();
    for profile in [UiProfile::default(), every_feature()] {
        let mut h = script_harness(profile, sign_script_form());
        start_signing_the_sign_box(&mut h);
        let ctx = h.ctx.clone();
        assert!(h.state_mut().apply_edit(&ctx, Edit::SetInfo { key: "Title".into(), value: "Signing".into() }));
        h.state_mut().sign_draft = None;
        h.run_steps(3);
        assert_eq!(value_of_the_field_in_front(&h, "when"), "signed", "kept: another step came after it");
        undo(&mut h);
        undo(&mut h);
        assert_eq!(value_of_the_field_in_front(&h, "when"), "", "undone; {:?}", newest_notice(&mut h));
    }
}

/// A copy of a document opens in a tab of its own and runs the document's open action again: a saved revision
/// (Document Properties) or the signed version of a signature (the Signatures panel). Under a profile that limits
/// features Undo takes back the step that run takes in the copy, as it does under the default profile.
#[test]
fn a_copys_open_action_step_can_be_undone_under_a_profile() {
    let _gpu = crate::gpu();
    let doc = script_form("/OpenAction << /S /JavaScript /JS (getField\\('note'\\).value = 'opened';) >>", "");
    let len = doc.len();
    for profile in [UiProfile::default(), every_feature()] {
        for revision in [true, false] {
            let mut h = script_harness(profile.clone(), doc.clone());
            if revision {
                h.state_mut().open_revision(1);
            } else {
                h.state_mut().view_signed_version(len, 1);
            }
            h.run_steps(2);
            assert!(h.state().active == Some(1), "the copy opened in a tab of its own; {:?}", newest_notice(&mut h));
            assert_eq!(value_of_the_field_in_front(&h, "note"), "opened", "its open action ran");
            undo(&mut h);
            assert_eq!(value_of_the_field_in_front(&h, "note"), "", "undone; {:?}", newest_notice(&mut h));
        }
    }
}
