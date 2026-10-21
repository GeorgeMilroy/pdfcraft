//! The UI profile (crate::profile): a locked view-only mode, comments-only editing, and hidden
//! commands and tool groups, enforced where things happen; the default profile changes nothing.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_engine::{Edit, NewAnnotation, Shape, Style};
use pdfcraft_ui_egui::profile::{UiProfile, parts};
use pdfcraft_ui_egui::{Mode, PdfCraftApp, QuickTool, SaveTarget};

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

/// The app with a two-page document open under `profile`.
fn harness(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    harness_on(crate::support::host(), profile)
}

/// The app as `harness` opens it, over `host`: for a test that scripts the app's file pickers.
fn harness_on(host: std::sync::Arc<craft::host::Host>, profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        let mut app = crate::support::test_app(host);
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app.open_bytes(&egui::Context::default(), "doc.pdf", None, fixture(2)).unwrap();
        app.profile = profile;
        app
    });
    h.run_steps(4);
    h
}

fn apply(h: &mut Harness<'static, PdfCraftApp>, edit: Edit) -> bool {
    let ctx = h.ctx.clone();
    h.state_mut().apply_edit(&ctx, edit)
}

fn save_in_place(h: &mut Harness<'static, PdfCraftApp>) -> bool {
    let ctx = h.ctx.clone();
    h.state_mut().save_view(&ctx, 0, SaveTarget::InPlace)
}

/// Whether a workspace mode tab labelled `label` shows.
fn mode_tab(h: &Harness<'_, PdfCraftApp>, label: &str) -> bool {
    h.query_all_by(|n| n.role() == egui::accesskit::Role::Tab && n.label().as_deref() == Some(label)).next().is_some()
}

fn dirty(h: &Harness<'_, PdfCraftApp>) -> bool {
    h.state().first_dirty().is_some()
}

fn comments(h: &Harness<'_, PdfCraftApp>) -> usize {
    let (_, id) = h.state().active_ids().unwrap();
    h.state().session.get(id).unwrap().info.annotations.len()
}

#[test]
fn the_default_profile_changes_nothing() {
    let mut h = harness(UiProfile::default());
    assert!(mode_tab(&h, "Edit") && mode_tab(&h, "All tools"), "the mode tabs show");
    assert!(apply(&mut h, rectangle()));
    assert_eq!(comments(&h), 1);
    assert!(h.execute("comment.note"));
    // Page commands run too: Rotate turns the current page, page 1.
    let rotation = |h: &Harness<'_, PdfCraftApp>| {
        let (_, id) = h.state().active_ids().unwrap();
        h.state().session.get(id).unwrap().info.pages[0].rotation
    };
    let before = rotation(&h);
    assert!(h.execute("page.rotate"));
    h.run_steps(3);
    assert_ne!(rotation(&h), before, "page.rotate turned page 1");
    h.set_option("mode", "edit").unwrap();
    h.run_steps(2);
    assert_eq!(h.state().mode, Mode::Edit);
}

#[test]
fn view_only_refuses_every_change_and_stays_in_read() {
    let mut h = harness(UiProfile { read_only: true, ..UiProfile::default() });
    assert_eq!(h.state().mode, Mode::Read, "pinned to Read");
    // Edits, whatever asks for them.
    assert!(!apply(&mut h, rectangle()));
    assert_eq!(comments(&h), 0);
    assert!(!dirty(&h));
    // Editing commands, from menus, shortcuts or the palette alike: each of these runs here in the default
    // profile. Undo and Flatten have nothing to act on yet, so view_only_refuses_undo_and_flatten_when_they_could_run
    // checks them.
    for id in ["comment.note", "comment.highlight", "file.save", "sign.fill.text"] {
        assert!(!h.execute(id), "{id} ran in view-only");
    }
    // Viewing commands still work: zoom, turning the view and moving through the pages.
    for id in ["view.zoom.in", "view.rotate.cw", "view.next_page"] {
        assert!(h.execute(id), "{id} refused in view-only");
    }
    // Switching workspaces doesn't stick, and no drawing tool stays selected.
    h.set_option("mode", "all").unwrap();
    h.state_mut().quick_tool = QuickTool::Comment(pdfcraft_ui_egui::comments::CommentTool::Note);
    h.run_steps(2);
    assert_eq!(h.state().mode, Mode::Read);
    assert_eq!(h.state().quick_tool, QuickTool::Select);
    // No mode tabs to leave Read with (the menu bar's Edit menu is not a mode tab).
    assert!(!mode_tab(&h, "Edit") && !mode_tab(&h, "All tools"));
}

#[test]
fn view_only_refuses_undo_of_earlier_changes() {
    let mut h = harness(UiProfile::default());
    assert!(apply(&mut h, rectangle()));
    h.state_mut().profile.read_only = true;
    h.undo();
    h.run_steps(2);
    assert_eq!(comments(&h), 1, "undo is a change too");
}

#[test]
fn view_only_refuses_undo_and_flatten_when_they_could_run() {
    // With a comment added there is a step to undo and a comment to flatten, and both commands run in the
    // default profile: in view-only the profile refuses them, not an empty history or comment list.
    for (read_only, runs) in [(false, true), (true, false)] {
        for id in ["edit.undo", "comment.flatten"] {
            let mut h = harness(UiProfile::default());
            assert!(apply(&mut h, rectangle()));
            h.state_mut().profile.read_only = read_only;
            h.run_steps(2);
            let before = comments(&h);
            assert_eq!(h.execute(id), runs, "{id} with read_only: {read_only}");
            assert_eq!(comments(&h) < before, runs, "{id} took the comment away with read_only: {read_only}");
        }
    }
}

#[test]
fn view_only_refuses_a_save_before_it_asks_where() {
    // The document has no file yet, so a save asked for directly opens the save picker first: the default
    // profile's does, and view-only refuses the save before it can.
    for (read_only, asks) in [(false, true), (true, false)] {
        let files = std::sync::Arc::new(craft::host::ScriptedFiles::new());
        let mut h = harness_on(crate::support::host_with_files(std::sync::Arc::clone(&files)), UiProfile { read_only, ..UiProfile::default() });
        let before = files.requests().len();
        save_in_place(&mut h);
        assert_eq!(files.requests().len() > before, asks, "the save picker opened with read_only: {read_only}");
    }
}

#[test]
fn view_only_and_comments_only_refuse_taking_pages_out() {
    // Extract and Split have their own permission (Needs::PageExtraction) rather than
    // Assembly's: they are still page changes to the locked modes.
    for id in ["page.extract", "page.split"] {
        assert!(UiProfile::default().allows_id(id), "{id} in the default profile");
        assert!(!UiProfile { read_only: true, ..UiProfile::default() }.allows_id(id), "{id} in view-only");
        assert!(!UiProfile { comments_only: true, ..UiProfile::default() }.allows_id(id), "{id} in comments-only");
    }
}

#[test]
fn comments_only_allows_comments_and_refuses_the_rest() {
    let mut h = harness(UiProfile { comments_only: true, ..UiProfile::default() });
    assert!(apply(&mut h, rectangle()));
    assert_eq!(comments(&h), 1);
    assert!(!apply(&mut h, Edit::DeletePages { pages: vec![1] }), "page changes are refused");
    assert!(!apply(&mut h, Edit::SetInfo { key: "Title".into(), value: "x".into() }));
    let (_, id) = h.state().active_ids().unwrap();
    assert_eq!(h.state().session.get(id).unwrap().info.pages.len(), 2);
    // A batch is allowed only when every edit in it is.
    assert!(!apply(&mut h, Edit::Batch { label: "mixed".into(), edits: vec![rectangle(), Edit::DeletePages { pages: vec![1] }] }));
    assert_eq!(comments(&h), 1);
    // Undo of a comment still works.
    h.undo();
    assert_eq!(comments(&h), 0);
}

#[test]
fn hidden_commands_and_groups_do_not_show_or_run() {
    let mut profile = UiProfile::default();
    for id in ["print.dialog", "file.save", "comment.highlight", "group:export", parts::MODE_TABS, parts::TABS] {
        profile.hidden.insert(id.into());
    }
    let mut h = harness(profile);
    assert!(!h.execute("print.dialog"));
    assert!(!h.execute("file.save"));
    assert!(!h.execute("comment.highlight"));
    assert!(h.execute("comment.underline"), "other tools still run");
    // The All tools list leaves out the hidden group; the tab strip and mode tabs are gone.
    h.set_option("mode", "all").unwrap();
    h.set_option("left", "open").unwrap();
    h.run_steps(4);
    assert!(h.query_by_label("Export a PDF").is_none(), "hidden tool group listed");
    assert!(h.query_by_label("Add comments").is_some(), "other tool groups listed");
    // Every mode tab is gone, not only Convert, the workspace of the hidden Export group.
    for label in ["All tools", "Edit", "Convert", "E-Sign"] {
        assert!(!mode_tab(&h, label), "the {label} mode tab shows with ui:mode_tabs hidden");
    }
    assert!(h.query_by_label("Home").is_none(), "tab strip hidden");
    // Opening the hidden group by name is refused, and nothing opens.
    assert!(h.set_option("tool", "export").is_err());
    h.run_steps(2);
    assert!(h.query_by_label("Export a PDF").is_none(), "hidden tool group opened");
}

#[test]
fn a_closed_tools_panel_comes_back_from_the_tools_rail() {
    let mut profile = UiProfile { tools_rail: true, ..UiProfile::default() };
    for g in pdfcraft_engine::catalog::TOOL_GROUPS {
        if !["comment", "measure"].contains(&g.id) {
            profile.hidden.insert(format!("group:{}", g.id));
        }
    }
    let mut h = harness(profile);
    h.set_option("mode", "all").unwrap();
    h.set_option("left", "closed").unwrap();
    h.run_steps(4);
    assert!(!h.state().left_open());
    // The rail's first button brings the panel back as it was (All tools).
    h.get_by_label("Tools").click();
    h.run_steps(4);
    assert!(h.state().left_open(), "Tools reopens the panel");
    assert_eq!(h.state().left, pdfcraft_ui_egui::LeftPanel::AllTools, "the panel shows All tools again");
    // A tool group's button opens the panel on that group; hidden groups have none.
    h.set_option("left", "closed").unwrap();
    h.run_steps(4);
    assert!(h.query_by_label("Add a stamp").is_none(), "hidden group on the rail");
    h.get_by_label("Measure objects").click();
    h.run_steps(4);
    assert!(h.state().left_open() && h.state().left == pdfcraft_ui_egui::LeftPanel::Tool("measure"));
}

#[test]
fn the_tools_rail_brings_the_tools_back_from_read_mode_unless_read_only() {
    let mut h = harness(UiProfile { tools_rail: true, ..UiProfile::default() });
    h.set_option("mode", "read").unwrap();
    h.run_steps(4);
    assert!(h.state().left_open(), "Read mode hides an open panel without closing it");
    h.get_by_label("Tools").click();
    h.run_steps(4);
    assert_eq!(h.state().mode, Mode::AllTools, "the rail leaves Read mode as its toggle does");
    assert!(h.state().left_open());
    // A read-only profile pins Read mode: no tools, so no rail.
    let mut h = harness(UiProfile { tools_rail: true, read_only: true, ..UiProfile::default() });
    h.run_steps(4);
    assert_eq!(h.state().mode, Mode::Read);
    assert!(h.query_by_label("Tools").is_none(), "rail drawn for a read-only profile");
}

#[test]
fn without_the_tools_rail_a_closed_panel_leaves_nothing_behind() {
    let mut h = harness(UiProfile::default());
    h.set_option("mode", "all").unwrap();
    h.set_option("left", "closed").unwrap();
    h.run_steps(4);
    assert!(h.query_by_label("Tools").is_none(), "the default profile draws no rail");
}

#[test]
fn all_tools_lists_every_group_the_profile_keeps_without_view_more() {
    // Keep four groups, one of them past the first 14 of the catalogue (Measure objects).
    let keep = ["fill_sign", "comment", "stamp", "measure"];
    let mut profile = UiProfile::default();
    for g in pdfcraft_engine::catalog::TOOL_GROUPS {
        if !keep.contains(&g.id) {
            profile.hidden.insert(format!("group:{}", g.id));
        }
    }
    let mut h = harness(profile);
    h.set_option("mode", "all").unwrap();
    h.run_steps(4);
    for label in ["Fill & Sign", "Add comments", "Add a stamp", "Measure objects"] {
        assert!(h.query_all_by_label(label).count() >= 1, "{label} missing from All tools");
    }
    assert!(h.query_by_label("View more").is_none(), "nothing left to show");
}
