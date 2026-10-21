//! The UI profile in dialogs, Preferences, printing, signing and accessibility: what the profile
//! refuses is left out (not greyed) and refused if reached anyway; the default profile shows
//! everything as before.

use std::sync::Arc;

use craft::host::ScriptedFiles;
use craft::ui::dialog::dialog_id;
use craft::ui::patterns::form_dialogs::HostedParamDialog;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_engine::{Edit, NewAnnotation, Shape, Style};
use pdfcraft_ui_egui::features::Feature;
use pdfcraft_ui_egui::profile::UiProfile;
use pdfcraft_ui_egui::{PdfCraftApp, PropsTab, RightPanel};
use serde_json::json;

use crate::support::AppHarness as _;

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

/// The app under `profile` with a two-page document open, its pickers and writes going to `files`.
fn harness_with(profile: UiProfile, files: Arc<ScriptedFiles>) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        let mut app = crate::support::test_app(crate::support::host_with_files(files));
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.open_bytes(&egui::Context::default(), "doc.pdf", None, fixture(2)).unwrap();
        app.set_profile(profile);
        app
    });
    h.run_steps(4);
    h
}

fn harness(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    harness_with(profile, Arc::new(ScriptedFiles::new()))
}

/// A profile offering only `features`.
fn only(features: &[Feature]) -> UiProfile {
    UiProfile { features: Some(features.iter().copied().collect()), ..UiProfile::default() }
}

fn read_only() -> UiProfile {
    UiProfile { read_only: true, ..UiProfile::default() }
}

fn shows(h: &Harness<'_, PdfCraftApp>, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

/// Opens Document Properties on `tab`, as the command and the tab strip do.
fn open_properties(h: &mut Harness<'static, PdfCraftApp>, tab: PropsTab) {
    assert!(h.execute("file.properties"));
    h.run_steps(2);
    let dialog = h.state_mut().dialogs.get_mut_by_id::<HostedParamDialog>(dialog_id("file.properties")).expect("Document Properties is open");
    dialog.set_tab(tab.index());
    h.run_steps(3);
}

/// The options among `options` the Preferences choice row `row` (a row of segments, a radio group) offers.
fn offered(h: &Harness<'static, PdfCraftApp>, row: &str, options: &[&str]) -> Vec<String> {
    let group = h.get_by_role_and_label(Role::RadioGroup, row);
    options.iter().filter(|o| group.query_by_role_and_label(Role::RadioButton, o).is_some()).map(|o| (*o).to_owned()).collect()
}

#[test]
fn preferences_show_the_sections_of_the_features_kept() {
    let mut h = harness(UiProfile::default());
    h.state_mut().open_preferences();
    h.run_steps(4);
    for label in ["Enable Acrobat JavaScript", "Flatten Fill & Sign when saving", "Name on new comments"] {
        assert!(shows(&h, label), "{label} shows by default");
    }
    let modes = ["Read", "Edit", "Convert", "E-Sign"];
    assert_eq!(offered(&h, "Default workspace mode", &modes), modes, "every default mode by default");

    let mut h = harness(only(&[Feature::Preferences, Feature::Comments]));
    h.state_mut().open_preferences();
    h.run_steps(4);
    for label in ["Enable Acrobat JavaScript", "Flatten Fill & Sign when saving", "Hide hover previews for highlights without comment text"] {
        assert!(!shows(&h, label), "{label} shows without its feature");
    }
    assert!(shows(&h, "Name on new comments"), "comments keep their author");
    assert_eq!(offered(&h, "Default workspace mode", &modes), ["Read"], "only the modes the profile shows are offered");
}

#[test]
fn scripts_do_not_run_without_javascript() {
    let run = |profile: UiProfile| {
        let mut h = harness(profile);
        h.state_mut().js_console.input = "console.println('ran')".into();
        let ctx = h.ctx.clone();
        h.state_mut().run_console(&ctx);
        h.state().js_console.log.clone()
    };
    assert!(!run(UiProfile::default()).is_empty(), "the console runs by default");
    assert!(run(only(&[Feature::Comments])).is_empty(), "nothing runs without javascript");
}

#[test]
fn printing_and_save_as_pdf_follow_their_features() {
    let mut h = harness(only(&[Feature::Comments]));
    h.state_mut().open_print();
    h.run_steps(3);
    assert!(!crate::support::dialog_open(&h), "no Print dialog without print");
    let ctx = h.ctx.clone();
    assert_eq!(h.state_mut().print_now(&ctx).err().as_deref(), Some("Not allowed"), "printing is refused when reached anyway");

    // Save as PDF writes a copy: refused without download. The Print dialog lists it with the printers whatever the
    // profile, so the refusal is what its held OK shows; no picker opens and nothing is written.
    let save_as_pdf = |profile: UiProfile| {
        let files = Arc::new(ScriptedFiles::new());
        let mut h = harness_with(profile, files.clone());
        h.state_mut().print_draft.printer = None;
        let ctx = h.ctx.clone();
        let answer = h.state_mut().print_now(&ctx).err();
        h.run_steps(3);
        (answer, files.requests().len())
    };
    let (answer, picks) = save_as_pdf(UiProfile::default());
    assert_ne!(answer.as_deref(), Some("Not allowed"));
    assert_eq!(picks, 1, "Save as PDF asks where to save by default");
    assert_eq!(save_as_pdf(only(&[Feature::Print])), (Some("Not allowed".to_owned()), 0));
}

#[test]
fn signing_needs_digital_signatures() {
    let mut h = harness(UiProfile::default());
    h.start_signing(0, Some([10.0, 10.0, 100.0, 50.0]), None, None);
    assert!(h.state().sign_draft.is_some(), "signing starts by default");
    for profile in [only(&[Feature::SignaturePanel, Feature::FillSign]), read_only()] {
        let mut h = harness(profile);
        h.start_signing(0, Some([10.0, 10.0, 100.0, 50.0]), None, None);
        h.run_steps(3);
        assert!(h.state().sign_draft.is_none(), "signing started without digital signatures");
        assert!(!crate::support::dialog_open(&h));
    }
}

#[test]
fn properties_only_show_without_content_editing() {
    // Without content editing the fields only show. `changed` says whether the Description tab's Title box is editable,
    // whether automation may set the title and the Advanced tab's language, and what title OK writes.
    let changed = |profile: UiProfile| {
        let mut h = harness(profile);
        open_properties(&mut h, PropsTab::Description);
        let editable = h
            .query_all_by(|n| n.role() == Role::TextInput && n.label().as_deref() == Some("Title") && !n.is_read_only_or_disabled())
            .next()
            .is_some();
        let ctx = h.ctx.clone();
        let title = h.state_mut().dialogs.set_json_field(&ctx, dialog_id("file.properties"), "title", json!("A new title")).is_ok();
        let language = h.state_mut().dialogs.set_json_field(&ctx, dialog_id("file.properties"), "language", json!("fr-FR")).is_ok();
        h.run_steps(3);
        h.get_by_label("OK").click();
        h.run_steps(3);
        let s = h.state();
        (editable, title, language, s.session.get(s.views[0].id).and_then(|d| d.info_value("Title")))
    };
    assert_eq!(changed(UiProfile::default()), (true, true, true, Some("A new title".to_owned())), "editable by default");
    for profile in [only(&[Feature::DocumentInfo]), read_only()] {
        assert_eq!(changed(profile), (false, false, false, None), "only shown without editContent");
    }
    // Without content editing OK writes nothing: it closes as it does when nothing changed, instead of failing on the
    // refused edit. The Custom tab's list is set as the host sets a value.
    let custom = |profile: UiProfile| {
        let mut h = harness(profile);
        open_properties(&mut h, PropsTab::Custom);
        let list = craft::ui::patterns::form_dialogs::FieldValue::Json(json!([{ "name": "Project", "value": "X" }]));
        let dialog = h.state_mut().dialogs.get_mut_by_id::<HostedParamDialog>(dialog_id("file.properties")).expect("Document Properties is open");
        dialog.set_field("custom", list);
        h.run_steps(3);
        h.get_by_label("OK").click();
        h.run_steps(3);
        let s = h.state();
        (crate::support::dialog_open(&h), s.session.get(s.views[0].id).and_then(|d| d.info_value("Project")))
    };
    assert_eq!(custom(UiProfile::default()), (false, Some("X".to_owned())), "written by default");
    for profile in [only(&[Feature::DocumentInfo]), read_only()] {
        assert_eq!(custom(profile), (false, None), "closed, with nothing written");
    }

    // Security: Protect needs the security feature.
    let protect = |profile: UiProfile| {
        let mut h = harness(profile);
        open_properties(&mut h, PropsTab::Security);
        shows(&h, "Protect using password…")
    };
    assert!(protect(UiProfile::default()));
    assert!(!protect(only(&[Feature::DocumentInfo])));
}

#[test]
fn shortcuts_list_only_what_the_profile_runs() {
    // The keys the document view handles itself list under Fixed Keys, each while the profile keeps the feature it
    // serves. The list shows the rows in view: these are its first.
    let fixed = |profile: UiProfile| {
        let mut h = harness(profile);
        assert!(h.execute("help.shortcuts"));
        h.run_steps(3);
        assert!(crate::support::shortcuts_open(&h));
        h.get_by_role_and_label(Role::ComboBox, "Show:").click();
        h.run_steps(3);
        h.get_by(|n| !n.is_hidden() && n.role() != Role::Label && n.label().as_deref() == Some("Fixed Keys")).click();
        h.run_steps(3);
        let row = |label: &str| {
            h.query_all_by(|n| n.role() == Role::Row && n.label().is_some_and(|l| l.starts_with(&format!("{label}: ")))).next().is_some()
        };
        (row("Next / previous match"), row("Copy selected text"))
    };
    assert_eq!(fixed(UiProfile::default()), (true, true));
    let without_search = UiProfile { features: Some(Feature::ALL.into_iter().filter(|f| *f != Feature::Search).collect()), ..UiProfile::default() };
    assert_eq!(fixed(without_search), (false, true));

    // The catalog's commands: only those the profile runs. The search brings a row into the list, and a row reads
    // "<command>: <keys>".
    let undo = |profile: UiProfile| {
        let mut h = harness(profile);
        assert!(h.execute("help.shortcuts"));
        h.run_steps(3);
        h.get_by_label("Search:").type_text("Undo");
        h.run_steps(3);
        h.query_all_by_label_contains("Undo: ").next().is_some()
    };
    assert!(undo(UiProfile::default()));
    assert!(!undo(read_only()));
}

#[test]
fn shortcuts_follow_a_profile_set_while_they_are_open() {
    // Opened under a read-only profile, the list has no Undo. The host then sets the default profile, as a switch from
    // viewing to editing does, and the open window lists Undo; set back to read-only, it takes Undo out again.
    let mut h = harness(read_only());
    assert!(h.execute("help.shortcuts"));
    h.run_steps(3);
    h.state_mut().set_profile(UiProfile::default());
    h.run_steps(3);
    assert!(crate::support::shortcuts_open(&h), "the window stays open");
    h.get_by_label("Search:").type_text("Undo");
    h.run_steps(3);
    assert!(h.query_all_by_label_contains("Undo: ").next().is_some(), "the default profile lists Undo");
    h.state_mut().set_profile(read_only());
    h.run_steps(3);
    assert!(crate::support::shortcuts_open(&h), "the window stays open");
    assert!(h.query_all_by_label_contains("Undo: ").next().is_none(), "no row of the default profile's list is left");
    h.get_by_label("Search:").type_text("Undo");
    h.run_steps(3);
    assert!(h.query_all_by_label_contains("Undo: ").next().is_none(), "the read-only profile lists no Undo");
}

#[test]
fn shortcuts_fixed_keys_follow_a_profile_set_while_they_are_open() {
    // The keys the document view handles itself follow a new profile too: Next / previous match goes with Search. Both
    // profiles hide the two Search commands, so the catalog's list is the same in both and only the fixed rows differ.
    let profile = |features| UiProfile {
        hidden: ["edit.find", "edit.advanced_search"].into_iter().map(String::from).collect(),
        features,
        ..UiProfile::default()
    };
    // Shows Fixed Keys, as shortcuts_list_only_what_the_profile_runs does, and says whether Next / previous match is there.
    let next_match_listed = |h: &mut Harness<'static, PdfCraftApp>| {
        h.get_by_role_and_label(Role::ComboBox, "Show:").click();
        h.run_steps(3);
        h.get_by(|n| !n.is_hidden() && n.role() != Role::Label && n.label().as_deref() == Some("Fixed Keys")).click();
        h.run_steps(3);
        h.query_all_by(|n| n.role() == Role::Row && n.label().is_some_and(|l| l.starts_with("Next / previous match: "))).next().is_some()
    };
    let mut h = harness(profile(None));
    assert!(h.execute("help.shortcuts"));
    h.run_steps(3);
    assert!(next_match_listed(&mut h), "with Search, Next / previous match is listed");
    h.state_mut().set_profile(profile(Some(Feature::ALL.into_iter().filter(|f| *f != Feature::Search).collect())));
    h.run_steps(3);
    assert!(crate::support::shortcuts_open(&h), "the window stays open");
    assert!(!next_match_listed(&mut h), "without Search, Next / previous match is not listed");
}

#[test]
fn the_save_prompt_saves_nothing_when_saving_is_refused() {
    // The unsaved-changes question is the framework's and offers Save outside a revert; a profile that refuses
    // saving refuses it there: no picker, nothing written, the document stays open with its changes.
    let answer_save = |profile: UiProfile| {
        let files = Arc::new(ScriptedFiles::new());
        let mut h = harness_with(UiProfile::default(), files.clone());
        let ctx = h.ctx.clone();
        assert!(h.state_mut().apply_edit(&ctx, rectangle()));
        h.state_mut().set_profile(profile);
        h.run_steps(2);
        assert!(h.execute("file.close"));
        h.run_steps(3);
        assert!(h.query_all_by_label_contains("Save changes to").next().is_some(), "the question shows");
        // Save is the choice on arrival.
        h.key_press(egui::Key::Enter);
        h.run_steps(4);
        let s = h.state();
        (files.requests().len(), s.views.len(), s.views.first().and_then(|v| s.session.get(v.id)).is_some_and(|d| d.dirty))
    };
    assert_eq!(answer_save(UiProfile::default()).0, 1, "Save asks where by default");
    assert_eq!(answer_save(read_only()), (0, 1, true));
}

#[test]
fn the_accessibility_report_is_a_copy() {
    let report = |profile: UiProfile| {
        let mut h = harness(profile);
        h.state_mut().run_accessibility_check();
        h.run_steps(3);
        assert_eq!(crate::support::right(h.state()), Some(RightPanel::Accessibility));
        shows(&h, "Report")
    };
    assert!(report(UiProfile::default()));
    assert!(!report(only(&[Feature::Accessibility])), "the report writes a file: download");
}

#[test]
fn the_accessibility_panel_offers_checking_only_with_its_command() {
    let offers = |profile: UiProfile| {
        let mut h = harness(profile);
        h.set_option("panel", "accessibility").unwrap();
        h.run_steps(3);
        assert!(shows(&h, "This document hasn't been checked yet."));
        shows(&h, "Check for accessibility")
    };
    assert!(offers(UiProfile::default()));
    assert!(!offers(UiProfile { hidden: ["a11y.check".to_owned()].into_iter().collect(), ..UiProfile::default() }));
}

#[test]
fn signature_apply_arms_the_tool_unless_the_profile_refuses_it() {
    use pdfcraft_ui_egui::QuickTool;
    use pdfcraft_ui_egui::fill_sign::FillTool;
    let apply = |profile: UiProfile| {
        let mut h = harness(profile);
        h.set_option("author", "Ada Lovelace").unwrap();
        h.set_option("dialog", "signature").unwrap();
        h.run_steps(3);
        // Type is the pad's default, with the author's name filled in.
        h.get_by_label("Apply").click();
        h.run_steps(3);
        assert!(h.state().signature.is_some(), "the signature is saved either way");
        h.state().quick_tool
    };
    let signature = QuickTool::Fill(FillTool::Signature);
    assert_eq!(apply(UiProfile::default()), signature);
    // The pad opens for the change command, but placing the signature is refused.
    let refused = UiProfile { hidden: ["sign.fill.signature".to_owned()].into_iter().collect(), ..UiProfile::default() };
    assert_ne!(apply(refused), signature);
}

#[test]
fn scripts_ask_for_nothing_without_javascript() {
    use pdfcraft_engine::js::{JsOutput, Message, Request};
    let output = || JsOutput { alerts: vec![Message::plain("from a script")], requests: vec![Request::GoToPage(1)], ..JsOutput::default() };
    let mut h = harness(UiProfile::default());
    let id = h.state().views[0].id;
    let ctx = h.ctx.clone();
    h.state_mut().handle_js(&ctx, id, output());
    h.run_steps(2);
    assert_eq!(crate::support::shown_notice(&h).as_deref(), Some("from a script"), "the default profile shows the alert");

    let mut h = harness(UiProfile::default());
    let id = h.state().views[0].id;
    h.state_mut().set_profile(only(&[Feature::Viewer]));
    assert!(!h.state().session.javascript(), "documents' scripts are held off");
    let ctx = h.ctx.clone();
    h.state_mut().handle_js(&ctx, id, output());
    h.run_steps(2);
    assert!(h.state().script_messages.is_empty(), "no alert");
    assert_ne!(crate::support::shown_notice(&h).as_deref(), Some("from a script"), "no alert");
    assert_eq!(h.state().views[0].current(), 0, "no navigation");
    h.state_mut().set_profile(UiProfile::default());
    assert!(h.state().session.javascript(), "the user's preference comes back with the feature");
}

/// Preferences applies what its window holds as it changes. Open when a profile without JavaScript holds documents'
/// scripts off, it doesn't turn them back on; opened while they are held, it doesn't write the held-off value over
/// the user's preference when the feature comes back.
#[test]
fn open_preferences_keep_the_javascript_hold() {
    let without_javascript = || only(&Feature::ALL.into_iter().filter(|f| *f != Feature::JavaScript).collect::<Vec<_>>());
    let open = |h: &Harness<'static, PdfCraftApp>| h.query_by_role_and_label(Role::TextInput, "Search settings").is_some();
    let mut h = harness(UiProfile::default());
    h.state_mut().open_preferences();
    h.run_steps(4);
    assert!(h.state().session.javascript() && shows(&h, "Enable Acrobat JavaScript"));
    h.state_mut().set_profile(without_javascript());
    h.run_steps(4);
    assert!(open(&h) && !shows(&h, "Enable Acrobat JavaScript"), "Preferences stays open, without its JavaScript page");
    assert!(!h.state().session.javascript(), "the open window doesn't turn documents' scripts back on");
    h.state_mut().set_profile(UiProfile::default());
    h.run_steps(4);
    assert!(h.state().session.javascript(), "the user's preference comes back with the feature");

    let mut h = harness(without_javascript());
    h.state_mut().open_preferences();
    h.run_steps(4);
    assert!(open(&h) && !h.state().session.javascript(), "scripts are held off");
    h.state_mut().set_profile(UiProfile::default());
    h.run_steps(4);
    assert!(shows(&h, "Enable Acrobat JavaScript"), "the JavaScript page comes back");
    assert!(h.state().session.javascript(), "the window doesn't write the held-off value over the preference");
}

#[test]
fn the_accessibility_panel_follows_a_profile_change_on_the_same_frame() {
    let no_check = || UiProfile { hidden: ["a11y.check".to_owned()].into_iter().collect(), ..UiProfile::default() };
    let mut h = harness(UiProfile::default());
    h.set_option("panel", "accessibility").unwrap();
    h.run_steps(3);
    assert!(shows(&h, "Check for accessibility"));
    h.state_mut().set_profile(no_check());
    h.run_steps(1);
    assert!(!shows(&h, "Check for accessibility"), "not drawn with last frame's profile");
    // After a check, Check again needs a11y.check too.
    h.state_mut().set_profile(UiProfile::default());
    h.state_mut().run_accessibility_check();
    h.run_steps(3);
    assert!(shows(&h, "Check again"));
    h.state_mut().set_profile(no_check());
    h.run_steps(1);
    assert!(!shows(&h, "Check again"));
}

#[test]
fn a_script_opens_no_web_page_when_the_profile_turns_links_off() {
    use pdfcraft_engine::js::{JsOutput, Request};
    let launch = || JsOutput { requests: vec![Request::LaunchUrl("https://example.org/".into())], ..JsOutput::default() };
    let mut h = harness(UiProfile::default());
    let id = h.state().views[0].id;
    let ctx = h.ctx.clone();
    h.state_mut().handle_js(&ctx, id, launch());
    assert!(h.state().pending_link.is_some(), "the default profile asks the user");

    let mut h = harness(UiProfile { external_links: Some(false), ..UiProfile::default() });
    let id = h.state().views[0].id;
    let ctx = h.ctx.clone();
    h.state_mut().handle_js(&ctx, id, launch());
    h.run_steps(2);
    assert!(h.state().pending_link.is_none());
    assert_eq!(crate::support::shown_notice(&h).as_deref(), Some("Not allowed"));
}

fn hiding(ids: &[&str]) -> UiProfile {
    UiProfile { hidden: ids.iter().map(|s| s.to_string()).collect(), ..UiProfile::default() }
}

#[test]
fn approval_signing_and_certifying_are_each_their_own_command() {
    let rect = Some([10.0, 10.0, 100.0, 50.0]);
    // (hidden, certifying refused, approval signing refused)
    for (hidden, certify_refused, sign_refused) in [("sign.digital", false, true), ("sign.certify", true, false)] {
        for (certify, refused) in [(Some(2), certify_refused), (None, sign_refused)] {
            let mut h = harness(hiding(&[hidden]));
            h.start_signing(0, rect, None, certify);
            h.run_steps(2);
            assert_eq!(h.state().sign_draft.is_none(), refused, "{hidden} hidden, certify {certify:?}");
            assert_eq!(crate::support::shown_notice(&h).as_deref() == Some("Not allowed"), refused, "a refusal says so");
        }
    }
    // An open Sign dialog closes when the command its draft is for goes, and only then.
    for (certify, hidden, open) in
        [(None, "sign.digital", false), (Some(2), "sign.digital", true), (Some(2), "sign.certify", false), (None, "sign.certify", true)]
    {
        let mut h = harness(UiProfile::default());
        h.start_signing(0, rect, None, certify);
        assert!(h.state().sign_draft.is_some());
        h.state_mut().set_profile(hiding(&[hidden]));
        h.run_steps(2);
        assert_eq!(h.state().sign_draft.is_some(), open, "certify {certify:?} with {hidden} hidden");
    }
}

/// One 300×200 page with an empty signature field, "Approver".
fn with_signature_field() -> Vec<u8> {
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

#[test]
fn sign_this_field_needs_approval_signing() {
    let offered = |profile: UiProfile| {
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
            crate::support::install_runtime(&cc.egui_ctx);
            let mut app = crate::support::test_app(crate::support::host());
            let ctx = egui::Context::default();
            app.set_option(&ctx, "language", "en").unwrap();
            app.open_bytes(&ctx, "form.pdf", None, with_signature_field()).unwrap();
            app.set_profile(profile);
            app
        });
        h.run_steps(4);
        h.set_option("panel", "signatures").unwrap();
        h.run_steps(4);
        let head = "Unsigned signature field: Approver";
        assert!(shows(&h, head), "the panel lists the field");
        h.get_by_label(head).click();
        h.run_steps(3);
        shows(&h, "Sign this field…")
    };
    assert!(offered(UiProfile::default()));
    assert!(offered(hiding(&["sign.certify"])), "certifying is another command");
    assert!(!offered(hiding(&["sign.digital"])));
}

/// The tabs Document Properties shows, in strip order.
fn properties_tabs(h: &Harness<'_, PdfCraftApp>) -> Vec<&'static str> {
    let dialog = h.get_by_role_and_label(Role::Dialog, "Document Properties");
    ["Description", "Initial View", "Security", "Fonts", "Custom", "Advanced", "Space Audit"]
        .into_iter()
        .filter(|tab| dialog.query_by_role_and_label(Role::Tab, tab).is_some())
        .collect()
}

/// The tab Document Properties shows.
fn properties_shown(h: &Harness<'_, PdfCraftApp>) -> usize {
    h.state().dialogs.get_by_id::<HostedParamDialog>(dialog_id("file.properties")).expect("Document Properties is open").shown_tab()
}

#[test]
fn properties_tabs_follow_their_own_commands() {
    let every = vec!["Description", "Initial View", "Security", "Fonts", "Custom", "Advanced", "Space Audit"];
    let tabs = |profile: UiProfile, dialog: &str| {
        let mut h = harness(profile);
        h.set_option("dialog", dialog).unwrap();
        h.run_steps(3);
        (properties_tabs(&h), properties_shown(&h))
    };
    assert_eq!(tabs(UiProfile::default(), "properties"), (every.clone(), 0), "every tab by default");
    assert_eq!(tabs(UiProfile::default(), "security"), (every.clone(), 2));
    let without_security: Vec<_> = every.iter().copied().filter(|t| *t != "Security").collect();
    assert_eq!(tabs(hiding(&["protect.properties"]), "fonts"), (without_security.clone(), 2), "Fonts, third of the six");
    // One tab left: the dialog shows it without a strip.
    let mut h = harness(hiding(&["file.properties"]));
    h.set_option("dialog", "security").unwrap();
    h.run_steps(3);
    assert_eq!((properties_tabs(&h), properties_shown(&h)), (vec![], 0), "no strip for the Security tab alone");
    assert!(shows(&h, "Security method") && !shows(&h, "Number of pages"), "the Security tab's rows, no others");

    // A request for a refused tab is refused, and changes nothing.
    let mut h = harness(hiding(&["protect.properties"]));
    assert!(h.set_option("dialog", "security").is_err());
    h.run_steps(2);
    assert!(!crate::support::dialog_open(&h));
    let mut h = harness(hiding(&["file.properties"]));
    for refused in ["properties", "fonts", "custom", "advanced", "space-audit"] {
        assert!(h.set_option("dialog", refused).is_err(), "{refused}");
    }
    assert!(!h.execute("file.properties"));
    h.run_steps(2);
    assert!(!crate::support::dialog_open(&h));

    // A tab the profile comes to refuse gives way to one it allows, at the next frame.
    let mut h = harness(UiProfile::default());
    h.set_option("dialog", "security").unwrap();
    h.run_steps(3);
    h.state_mut().set_profile(hiding(&["protect.properties"]));
    h.run_steps(3);
    assert_eq!((properties_tabs(&h), properties_shown(&h)), (without_security.clone(), 0), "Description");
    h.state_mut().set_profile(UiProfile::default());
    h.run_steps(3);
    assert_eq!(properties_tabs(&h), every, "and back");
    h.set_option("dialog", "fonts").unwrap();
    h.run_steps(2);
    h.state_mut().set_profile(hiding(&["file.properties"]));
    h.run_steps(3);
    assert_eq!((properties_tabs(&h), properties_shown(&h)), (vec![], 0));
    assert!(shows(&h, "Security method"), "the Security tab");
    h.state_mut().set_profile(hiding(&["file.properties", "protect.properties"]));
    h.run_steps(3);
    assert!(!crate::support::dialog_open(&h), "closed with none of its commands allowed");
}

#[test]
fn document_properties_rebuilds_its_rows_for_a_profile_change() {
    // Protect using password… is a row of the Security tab: hiding its command keeps every tab.
    let mut h = harness(UiProfile::default());
    h.set_option("dialog", "security").unwrap();
    h.run_steps(3);
    assert!(shows(&h, "Protect using password…"));
    h.state_mut().set_profile(hiding(&["protect.password"]));
    h.run_steps(3);
    assert!(shows(&h, "Security method") && !shows(&h, "Protect using password…"), "the Security tab without the refused button");
    h.state_mut().set_profile(UiProfile::default());
    h.run_steps(3);
    assert!(shows(&h, "Protect using password…"), "and back");
}

#[test]
fn document_properties_draws_a_profile_set_after_logic_in_the_same_frame() {
    // A host like free-pdf-sdk's viewer: it runs the app's logic, then sets the profile, then draws.
    struct ProfileHost {
        app: PdfCraftApp,
        next: Option<UiProfile>,
    }
    impl eframe::App for ProfileHost {
        fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
            eframe::App::raw_input_hook(&mut self.app, ctx, raw);
        }
        fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
            eframe::App::logic(&mut self.app, ctx, frame);
            if let Some(profile) = self.next.take() {
                self.app.set_profile(profile);
            }
        }
        fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
            eframe::App::ui(&mut self.app, ui, frame);
        }
    }
    fn in_properties(h: &Harness<'_, ProfileHost>, role: Role, label: &str) -> bool {
        h.query_all_by_role_and_label(Role::Dialog, "Document Properties")
            .any(|dialog| dialog.query_all_by_role_and_label(role, label).next().is_some())
    }
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(|cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        let mut app = crate::support::test_app(crate::support::host());
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.open_bytes(&egui::Context::default(), "doc.pdf", None, fixture(2)).unwrap();
        ProfileHost { app, next: None }
    });
    h.run_steps(4);
    let ctx = h.ctx.clone();
    h.state_mut().app.set_option(&ctx, "dialog", "security").unwrap();
    h.run_steps(3);
    assert!(in_properties(&h, Role::Tab, "Security") && h.query_all_by_label("Security method").next().is_some());
    // Each frame runs one pass, so this checks the frame's own drawing, not a second pass whose logic rebuilt the dialog.
    let passes = h.ctx.options(|o| o.max_passes);
    h.ctx.options_mut(|o| o.max_passes = std::num::NonZeroUsize::MIN);
    h.state_mut().next = Some(hiding(&["protect.properties"]));
    h.run_steps(1);
    assert!(!in_properties(&h, Role::Tab, "Security"), "drawn with the profile from before the host changed it");
    assert!(h.query_all_by_label("Security method").next().is_none());
    h.ctx.options_mut(|o| o.max_passes = passes);
    h.run_steps(3);
    assert!(in_properties(&h, Role::Tab, "Description") && !in_properties(&h, Role::Tab, "Security"), "on Description");
}

#[test]
fn a_profile_change_keeps_what_was_typed_in_document_properties() {
    let mut h = harness(UiProfile::default());
    h.set_option("dialog", "properties").unwrap();
    h.run_steps(3);
    let ctx = h.ctx.clone();
    h.state_mut().dialogs.set_json_field(&ctx, dialog_id("file.properties"), "title", json!("Typed before")).unwrap();
    h.run_steps(2);
    h.state_mut().set_profile(hiding(&["protect.properties"]));
    h.run_steps(3);
    assert!(!properties_tabs(&h).contains(&"Security"));
    let dialog = h.state().dialogs.get_by_id::<HostedParamDialog>(dialog_id("file.properties")).expect("still open");
    assert_eq!(dialog.fields().text("title"), Some("Typed before"), "the typed title stays");
    h.get_by_label("OK").click();
    h.run_steps(3);
    let s = h.state();
    assert_eq!(s.session.get(s.views[0].id).and_then(|d| d.info_value("Title")).as_deref(), Some("Typed before"), "and OK writes it");
}

#[test]
fn reading_options_and_invisible_certifying_follow_the_commands_they_belong_to() {
    // Reading options are a tab of Document Properties (Advanced, file.properties).
    assert!(UiProfile::default().allows_id("a11y.reading_options"));
    assert!(hiding(&["protect.properties"]).allows_id("a11y.reading_options"));
    let mut h = harness(hiding(&["file.properties"]));
    assert!(!h.state().profile.allows_id("a11y.reading_options"));
    assert!(!h.execute("a11y.reading_options"));
    h.run_steps(2);
    assert!(!crate::support::dialog_open(&h));
    // An invisible certifying signature is a way of certifying, not of approval signing.
    assert!(!hiding(&["sign.certify"]).allows_id("sign.certify_invisible"));
    assert!(hiding(&["sign.digital"]).allows_id("sign.certify_invisible"));
}
