//! The UI profile on the canvas: form filling, links, Organize, the notice bars, the find bar and
//! the floating tool bar hide (and refuse) what the profile refuses; the default profile changes
//! nothing.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::features::Feature;
use pdfcraft_ui_egui::profile::{UiProfile, parts};
use pdfcraft_ui_egui::{LinkOrigin, PdfCraftApp, PendingLink};

use crate::support;

const LINK_URL: &str = "https://example.org/from-a-link";
const BUTTON_URL: &str = "https://example.org/from-a-button";

/// Two 300×400 pages; the first has a web link (x 50..250, y 300..350), a push button with a URI
/// action ("web"), a push button with a script ("script") and a text field ("name").
fn fixture() -> Vec<u8> {
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R 7 0 R] /DA (/Helv 0 Tf 0 g) >> >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R 8 0 R] /Count 2 /MediaBox [0 0 300 400] >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /Annots [4 0 R 5 0 R 6 0 R 7 0 R] >>".to_string(),
        format!("<< /Type /Annot /Subtype /Link /Rect [50 300 250 350] /Border [0 0 0] /A << /S /URI /URI ({LINK_URL}) >> >>"),
        format!("<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (web) /Rect [20 200 100 220] /P 3 0 R /A << /S /URI /URI ({BUTTON_URL}) >> >>"),
        "<< /Type /Annot /Subtype /Widget /FT /Btn /Ff 65536 /T (script) /Rect [120 200 200 220] /P 3 0 R /AA << /U << /S /JavaScript /JS (var n = 6 * 7; app.alert\\(\"n\" + n\\);) >> >> >>".to_string(),
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (name) /Rect [20 120 200 150] /P 3 0 R >>".to_string(),
        "<< /Type /Page /Parent 2 0 R >>".to_string(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let x = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1).as_bytes());
    for o in offs {
        out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{x}\n%%EOF\n", objs.len() + 1).as_bytes());
    out
}

fn harness(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        support::install_runtime(&cc.egui_ctx);
        let mut app = support::test_app(support::host());
        let ctx = egui::Context::default();
        app.set_option(&ctx, "language", "en").unwrap();
        app.open_bytes(&ctx, "gates.pdf", None, fixture()).unwrap();
        app.set_option(&ctx, "left", "closed").unwrap();
        app.set_option(&ctx, "panel", "none").unwrap();
        app.set_option(&ctx, "zoom", "150").unwrap();
        app.set_profile(profile);
        app
    });
    h.run_steps(8);
    h
}

/// Every feature but `off`.
fn without(off: &[Feature]) -> UiProfile {
    UiProfile { features: Some(Feature::ALL.into_iter().filter(|f| !off.contains(f)).collect()), ..UiProfile::default() }
}

fn hiding(ids: &[&str]) -> UiProfile {
    UiProfile { hidden: ids.iter().map(|s| s.to_string()).collect(), ..UiProfile::default() }
}

fn click_at(h: &mut Harness<'static, PdfCraftApp>, at: egui::Pos2) {
    h.hover_at(at);
    h.run_steps(2);
    h.drag_at(at);
    h.drop_at(at);
    h.run_steps(4);
}

fn click_link(h: &mut Harness<'static, PdfCraftApp>) {
    let r = h.state().views[0].page_screen_rect(0).expect("page 1 on screen");
    click_at(h, egui::pos2(r.min.x + r.width() * 0.5, r.min.y + r.height() * (1.0 - 325.0 / 400.0)));
}

fn click_field(h: &mut Harness<'static, PdfCraftApp>, name: &str) {
    let at = {
        let s = h.state();
        let doc = s.session.get(s.views[0].id).unwrap();
        let f = doc.form.iter().find(|f| f.name == name).unwrap();
        pdfcraft_ui_egui::forms_ui::field_screen_rect(&s.views[0], &doc.info, f, 0).expect("on screen").center()
    };
    click_at(h, at);
}

fn count(h: &Harness<'static, PdfCraftApp>, label: &str) -> usize {
    h.query_all_by_label(label).count()
}

#[test]
fn web_links_and_buttons_open_only_when_the_profile_allows_them() {
    let _gpu = crate::gpu();
    let mut h = harness(UiProfile::default());
    click_link(&mut h);
    assert_eq!(h.state().pending_link, Some(PendingLink { url: LINK_URL.into(), origin: LinkOrigin::Link }));
    let mut h = harness(UiProfile::default());
    click_field(&mut h, "web");
    assert_eq!(h.state().pending_link, Some(PendingLink { url: BUTTON_URL.into(), origin: LinkOrigin::Button }));

    let mut h = harness(UiProfile { external_links: Some(false), ..UiProfile::default() });
    click_link(&mut h);
    assert_eq!(h.state().pending_link, None, "a link to a web page is refused");
    assert_eq!(support::shown_notice(&h).as_deref(), Some("Not allowed"), "and the user is told");
    click_field(&mut h, "web");
    assert_eq!(h.state().pending_link, None, "and so is a button's");
    assert!(support::step_collecting_urls(&mut h, 3).is_empty(), "nothing opened");
}

#[test]
fn fields_are_inert_without_form_filling() {
    let _gpu = crate::gpu();
    let mut h = harness(UiProfile::default());
    click_field(&mut h, "name");
    assert!(h.state().views[0].session.forms.focus.is_some(), "the default profile fills fields");

    let mut h = harness(without(&[Feature::FormFill]));
    click_field(&mut h, "name");
    assert!(h.state().views[0].session.forms.focus.is_none(), "no editor opens");
    assert_eq!(support::shown_notice(&h), None, "and nothing complains: the field is just not offered");
}

/// Whether `text` shows within about two seconds of frames (a script's alert, which runs on a worker).
fn shows_soon(h: &mut Harness<'static, PdfCraftApp>, text: &str) -> bool {
    for _ in 0..200 {
        if h.query_by_label(text).is_some() {
            return true;
        }
        h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    false
}

#[test]
fn a_button_script_does_not_run_without_javascript() {
    let _gpu = crate::gpu();
    let mut h = harness(UiProfile::default());
    click_field(&mut h, "script");
    assert!(shows_soon(&mut h, "n42"), "the default profile runs it");
    let mut h = harness(without(&[Feature::JavaScript]));
    click_field(&mut h, "script");
    assert_eq!(support::shown_notice(&h).as_deref(), Some("Not allowed"), "the user is told");
    assert!(!shows_soon(&mut h, "n42"), "and the script never runs");
}

#[test]
fn the_tool_bar_hides_as_a_part_and_keeps_fill_and_sign_while_any_fill_tool_is_allowed() {
    let _gpu = crate::gpu();
    let shown = |profile: UiProfile| {
        let mut h = harness(profile);
        let ctx = h.ctx.clone();
        h.state_mut().set_option(&ctx, "mode", "edit").unwrap();
        h.run_steps(6);
        // The Fill & Sign slot shows one tool, its last used ("Fill & Sign: sign" at first).
        (count(&h, "Select"), h.query_all_by_label_contains("Fill & Sign:").count(), count(&h, "Edit text & images"))
    };
    let default = shown(UiProfile::default());
    assert!(default.0 >= 1, "the tool bar shows by default");
    assert!(default.1 >= 1 && default.2 >= 1, "with Fill & Sign and Edit text & images: {default:?}");
    let mut no_bar = UiProfile::default();
    no_bar.hidden.insert(parts::QUICK_BAR.to_string());
    let bare = shown(no_bar);
    assert!(bare.0 < default.0 && bare.1 < default.1 && bare.2 < default.2, "hidden as a part: {bare:?} against {default:?}");
    // Hiding the tool the slot shows leaves the others: the slot shows the first one still allowed.
    let no_sign = shown(hiding(&["sign.fill.signature"]));
    assert_eq!(no_sign.1, default.1, "Fill & Sign stays while other fill tools are allowed");
    let fill_tools = ["text", "cross", "check", "dot", "line", "date", "signature", "initials"].map(|t| format!("sign.fill.{t}"));
    let no_fill = shown(hiding(&fill_tools.iter().map(String::as_str).collect::<Vec<_>>()));
    assert!(no_fill.1 < default.1, "and goes with the last of them");
    // Edit text & images goes with its command.
    let no_edit = shown(hiding(&["edit.edit_text"]));
    assert!(no_edit.2 < default.2, "Edit text & images is hidden with edit.edit_text");
}

/// Organize opened on the first page: whether it stays open, and the bar's Move earlier and Save pages, page 1's band
/// actions and the insert gap before it.
fn grid(profile: UiProfile) -> (bool, [usize; 5]) {
    let mut h = harness(profile);
    h.state_mut().views[0].open_organize();
    h.run_steps(6);
    let shown = [
        count(&h, "Move earlier"),
        count(&h, "Save pages"),
        count(&h, "Rotate page 1 clockwise"),
        count(&h, "Delete page 1"),
        count(&h, "Insert a file before page 1"),
    ];
    (h.state().views[0].organize, shown)
}

#[test]
fn organize_hides_page_changes_the_profile_refuses() {
    let _gpu = crate::gpu();
    assert_eq!(grid(UiProfile::default()), (true, [1, 1, 1, 1, 1]), "the default profile shows them");
    // Organize is for changing pages (`page.organize` needs the Pages feature): without it, it doesn't stay open.
    assert_eq!(grid(without(&[Feature::Pages])), (false, [0, 0, 0, 0, 0]), "no Organize without pages");
    assert_eq!(grid(UiProfile { read_only: true, ..UiProfile::default() }), (false, [0, 0, 0, 0, 0]), "nor in view-only");
    assert_eq!(grid(hiding(&["file.save", "file.save_as"])), (true, [1, 0, 1, 1, 1]), "Save pages goes with saving");
    assert_eq!(grid(hiding(&["page.rotate", "page.insert"])), (true, [1, 1, 0, 1, 0]), "each action goes with its command");
    assert_eq!(grid(hiding(&["page.delete"])), (true, [1, 1, 1, 0, 1]));
}

#[test]
fn the_notice_bar_leaves_out_reload_when_saving_is_refused() {
    let _gpu = crate::gpu();
    for (profile, reload) in [(UiProfile::default(), 1), (UiProfile { read_only: true, ..UiProfile::default() }, 0)] {
        let mut h = harness(profile);
        h.state_mut().views[0].disk_changed = true;
        h.run_steps(4);
        assert_eq!(h.query_all_by_label_contains("This file changed on disk").count(), 1, "the bar shows either way");
        assert_eq!(count(&h, "Reload"), reload);
    }
}

#[test]
fn the_find_bar_closes_when_find_is_refused() {
    let _gpu = crate::gpu();
    for (profile, open) in [(UiProfile::default(), true), (hiding(&["edit.find"]), false)] {
        let mut h = harness(profile);
        h.state_mut().views[0].find = Some(Default::default());
        h.run_steps(3);
        assert_eq!(h.state().views[0].find.is_some(), open);
    }
}

/// One 300×200 page with a line of Helvetica text (as in `tests/it/comments.rs`).
const TEXT_FIXTURE: &[u8] = b"%PDF-1.7
1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj
2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj
3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 5 0 R /Resources << /Font << /F1 7 0 R >> >> >> endobj
5 0 obj << /Length 55 >> stream
BT /F1 14 Tf 20 150 Td (The quick brown fox) Tj ET
endstream endobj
7 0 obj << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> endobj
trailer << /Root 1 0 R >>
%%EOF";

#[test]
fn the_selection_bar_shows_only_the_actions_the_profile_allows() {
    let _gpu = crate::gpu();
    let bar = |profile: UiProfile| {
        let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
            support::install_runtime(&cc.egui_ctx);
            let mut app = crate::control::new_app();
            let ctx = egui::Context::default();
            app.set_option(&ctx, "language", "en").unwrap();
            app.open_bytes(&ctx, "words.pdf", None, TEXT_FIXTURE.to_vec()).expect("opens");
            app.set_option(&ctx, "left", "closed").unwrap();
            app.set_option(&ctx, "panel", "none").unwrap();
            app.set_profile(profile);
            app
        });
        h.run_steps(4);
        support::settle(&mut h);
        h.state_mut().views[0].select_text(0, 4, 8);
        h.run_steps(3);
        let toolbar = h.get_by_role_and_label(egui::accesskit::Role::Group, "Selection");
        let count = |label: &str| toolbar.query_all_by_label(label).count();
        (count("Highlight"), count("Copy"), count("Add comment"))
    };
    assert_eq!(bar(UiProfile::default()), (1, 1, 1));
    // Add comment makes a highlight carrying the note: it answers to comment.highlight, not comment.note.
    assert_eq!(bar(hiding(&["comment.highlight", "edit.copy"])), (0, 0, 0));
    assert_eq!(bar(hiding(&["comment.note"])), (1, 1, 1));
    assert_eq!(bar(without(&[Feature::Markup])), (0, 1, 0));
}
