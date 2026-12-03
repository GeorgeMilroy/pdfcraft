//! What a UI profile refuses is hidden in the window chrome, menus, palette, Home, the rails and
//! the panel layout, and refused when reached anyway; the default profile shows all of it.

use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::features::Feature;
use pdfcraft_ui_egui::profile::{UiProfile, parts};
use pdfcraft_ui_egui::{LeftPanel, Mode, PdfCraftApp, QuickTool, RightPanel, side_panels};
use serde_json::{Value, json};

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

/// The app under `profile`: with a two-page document open, or Home on its own.
fn harness_with(profile: UiProfile, document: bool) -> Harness<'static, PdfCraftApp> {
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(move |cc| {
        crate::support::install_runtime(&cc.egui_ctx);
        let mut app = crate::support::test_app(crate::support::host());
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        if document {
            app.open_bytes(&egui::Context::default(), "doc.pdf", None, fixture(2)).unwrap();
        }
        app.set_profile(profile);
        app
    });
    if !document {
        // Home on its own, without the Tools panel beside it.
        h.set_option("mode", "read").unwrap();
    }
    h.run_steps(4);
    h
}

fn harness(profile: UiProfile) -> Harness<'static, PdfCraftApp> {
    harness_with(profile, true)
}

/// Comments and markup only: no app features (opening files, tabs, combining), no
/// preferences, help, palette, search or accessibility.
fn comments_only() -> UiProfile {
    UiProfile { features: Some([Feature::Comments, Feature::Markup].into_iter().collect()), ..UiProfile::default() }
}

fn shown(h: &Harness<'_, PdfCraftApp>, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

/// Whether a workspace tab labelled `label` shows (not the menu bar's menu of that name).
fn mode_tab(h: &Harness<'_, PdfCraftApp>, label: &str) -> bool {
    h.query_all_by(|n| n.role() == Role::Tab && n.label().as_deref() == Some(label)).next().is_some()
}

/// Whether a dialog titled `title` shows.
fn dialog(h: &Harness<'_, PdfCraftApp>, title: &str) -> bool {
    h.query_all_by(|n| n.role() == Role::Dialog && n.label().as_deref() == Some(title)).next().is_some()
}

/// The menu bar's top-level titles, its submenus' labels and the commands of its items, at
/// every depth.
fn menus(h: &Harness<'_, PdfCraftApp>) -> (Vec<String>, Vec<String>, Vec<String>) {
    fn walk(nodes: &[craft::menu::Node], submenus: &mut Vec<String>, ids: &mut Vec<String>) {
        for node in nodes {
            match node {
                craft::menu::Node::Item(item) => ids.push(item.command.id.to_string()),
                craft::menu::Node::Submenu { label, children, .. } => {
                    submenus.push(label.clone());
                    walk(children, submenus, ids);
                }
                _ => {}
            }
        }
    }
    let bar = h.state().menu_bar(&h.ctx);
    let (mut submenus, mut ids) = (Vec::new(), Vec::new());
    for menu in &bar.menus {
        walk(&menu.children, &mut submenus, &mut ids);
    }
    (bar.menus.iter().map(|m| m.title.clone()).collect(), submenus, ids)
}

/// `ui.dock.apply {action}`, as the control channel runs it.
fn dock_apply(h: &mut Harness<'static, PdfCraftApp>, action: Value) -> Result<Value, String> {
    side_panels::dock_method(h.state_mut(), "ui.dock.apply", &json!({ "action": action })).expect("the desktop answers ui.dock.apply")
}

#[test]
fn the_tab_strip_and_mode_bar_hide_what_the_profile_refuses() {
    let h = harness(UiProfile::default());
    for label in ["Open…", "Home", "Keyboard shortcuts", "Find tools and commands"] {
        assert!(shown(&h, label), "{label} missing with the default profile");
    }
    for label in ["All tools", "Edit", "Convert", "E-Sign"] {
        assert!(mode_tab(&h, label), "the {label} tab missing with the default profile");
    }
    let h = harness(comments_only());
    for label in ["Open…", "Keyboard shortcuts", "Find tools and commands"] {
        assert!(!shown(&h, label), "{label} drawn although the profile refuses it");
    }
    for label in ["Edit", "Convert", "E-Sign"] {
        assert!(!mode_tab(&h, label), "the {label} tab drawn although the profile hides its tools");
    }
    // The mode bar has no Read tab (reading is the viewer with no tool in use): All tools stays.
    assert!(mode_tab(&h, "All tools"), "the workspace that stays");
    // Home is its own part.
    let h = harness(UiProfile { hidden: [parts::HOME.to_string()].into(), ..UiProfile::default() });
    assert!(!shown(&h, "Home"));
}

#[test]
fn the_palette_does_not_open_when_refused() {
    let mut h = harness(UiProfile { hidden: [parts::SEARCH.to_string()].into(), ..UiProfile::default() });
    assert!(!h.execute("view.palette"), "ui:search refuses the palette command too");
    assert!(h.set_option("palette", "rotate").is_err());
    h.state_mut().palette_open = true;
    h.run_steps(2);
    assert!(!h.state().palette_open, "an open palette is put down");
    let mut h = harness(UiProfile::default());
    assert!(h.set_option("palette", "rotate").is_ok());
    h.run_steps(2);
    assert!(h.state().palette_open);
}

#[test]
fn the_rail_shows_only_the_panels_and_parts_the_profile_keeps() {
    let h = harness(UiProfile::default());
    for label in ["Comments", "Signatures", "Tags", "Toggle fit", "Next page"] {
        assert!(shown(&h, label), "{label} missing from the default rail");
    }
    let mut h = harness(comments_only());
    assert!(shown(&h, "Comments"), "a viewer panel stays");
    assert!(!shown(&h, "Signatures") && !shown(&h, "Tags"), "panels whose feature is off");
    // Every way in to a panel refuses the ones the profile hides.
    h.state_mut().choose_right_panel(Some(RightPanel::Tags));
    assert!(h.set_option("panel", "signatures").is_err());
    assert!(side_panels::command(h.state_mut(), false, &json!({"panel": "tags", "open": true})).is_err());
    assert_eq!(crate::support::right(h.state()), None);
    // The side panel open last is one the profile now hides: reopening the side panel opens one it shows.
    let mut h = harness(UiProfile::default());
    h.state_mut().choose_right_panel(Some(RightPanel::Tags));
    h.state_mut().choose_right_panel(None);
    h.state_mut().set_profile(comments_only());
    assert!(side_panels::command(h.state_mut(), false, &json!({"panel": "side", "open": true})).is_ok());
    assert_eq!(crate::support::right(h.state()), Some(RightPanel::Comments));

    let hidden = [parts::RAIL_ZOOM.to_string(), parts::RAIL_PAGE_NAV.to_string()].into();
    let h = harness(UiProfile { hidden, ..UiProfile::default() });
    assert!(shown(&h, "Comments"));
    assert!(!shown(&h, "Toggle fit") && !shown(&h, "Next page"), "rail parts hidden");
    let h = harness(UiProfile { hidden: [parts::RAIL.to_string()].into(), ..UiProfile::default() });
    assert!(!shown(&h, "Bookmarks") && !shown(&h, "Next page"), "the whole rail hidden");
}

/// Every row of View ▸ Side panels runs one command, `view.panel`, whose state the runtime keeps once for all of them:
/// a panel the profile hides (Compare, which no SDK mode shows) leaves the rows of the panels it shows enabled.
#[test]
fn a_hidden_side_panel_leaves_the_other_side_panel_rows_enabled() {
    let mut h = harness(UiProfile { hidden: [format!("{}compare", parts::PANEL_PREFIX)].into(), ..UiProfile::default() });
    h.state_mut().choose_right_panel(None);
    h.run_steps(2);
    crate::support::open_menu(&mut h, "View");
    crate::support::menu_row(&h, "Side panels").hover();
    h.run_steps(4);
    // The rail has a Bookmarks button too: the submenu's radio row is the one to click.
    h.get_by(|n| n.role() == Role::MenuItemRadio && n.label().as_deref() == Some("Bookmarks")).click();
    h.run_steps(4);
    assert_eq!(crate::support::right(h.state()), Some(RightPanel::Bookmarks), "the row opens its panel");
}

/// The title bar's theme button steps through View ▸ Display theme's modes, so it shows while the profile allows one.
#[test]
fn the_theme_button_shows_while_the_profile_allows_a_theme_mode() {
    let h = harness(UiProfile::default());
    assert!(h.query_all_by_label_contains("Display theme: ").next().is_some(), "the default profile shows it");
    let modes = ["view.theme.system", "view.theme.light", "view.theme.dark"].map(String::from);
    let h = harness(UiProfile { hidden: modes.into(), ..UiProfile::default() });
    assert!(h.query_all_by_label_contains("Display theme: ").next().is_none(), "no mode left to switch to");
}

#[test]
fn changing_the_profile_puts_down_what_it_refuses() {
    let mut h = harness(UiProfile::default());
    h.set_option("quick", "edit-text").unwrap();
    h.set_option("dialog", "header-footer").unwrap();
    h.state_mut().open_preferences();
    h.state_mut().choose_right_panel(Some(RightPanel::Tags));
    let app = h.state_mut();
    app.left = LeftPanel::Tool("form");
    app.set_left_open(true);
    app.views[0].organize = true;
    app.palette_open = true;
    h.run_steps(3);
    assert_eq!(h.state().quick_tool, QuickTool::EditText);
    assert!(crate::support::dialog_open(&h) && dialog(&h, "Preferences"));
    assert_eq!(crate::support::right(h.state()), Some(RightPanel::Tags));
    assert!(h.state().is_preparing());

    h.state_mut().set_profile(UiProfile { comments_only: true, ..comments_only() });
    // A refused panel or tool group goes at once; the dialogs and the editing tool at the next frame.
    assert_eq!(crate::support::right(h.state()), None);
    assert_eq!(h.state().left, LeftPanel::AllTools);
    h.run_steps(3);
    let app = h.state();
    assert_eq!(app.quick_tool, QuickTool::Select);
    assert!(!crate::support::dialog_open(&h));
    assert!(!dialog(&h, "Preferences"));
    assert_eq!(crate::support::right(app), None);
    assert!(!app.is_preparing());
    assert!(!app.views[0].organize);
    assert!(!app.palette_open);
    // Nor can they be picked again.
    assert!(h.set_option("quick", "edit-text").is_err());
    assert!(h.set_option("dialog", "preferences").is_err());
    assert!(h.set_option("dialog", "header-footer").is_err());
    assert!(h.set_option("tool", "form").is_err());
    assert!(h.set_option("organize", "on").is_err());
    assert!(h.set_option("quick", "highlight").is_ok(), "a comment tool is still allowed");
    h.state_mut().open_combine_tab();
    h.run_steps(2);
    assert!(!h.state().combine_tab.open, "Combine files is an app feature");
}

#[test]
fn a_question_before_a_command_closes_and_runs_nothing_once_the_profile_refuses_it() {
    use craft::ui::dialog::StandardPrompt;
    use pdfcraft_engine::{Edit, NewAnnotation, Shape, Style};
    fn steps(h: &Harness<'_, PdfCraftApp>) -> usize {
        h.state().session.get(h.state().views[0].id).map_or(0, |d| d.undo_depth())
    }
    fn asking(h: &Harness<'_, PdfCraftApp>) -> bool {
        h.state().dialogs.is_open::<StandardPrompt>()
    }
    // Under the default profile Proceed takes the one step back (Revert) or adds one (Apply, Sanitize).
    for (command, proceeded) in [("file.revert", 0), ("redact.apply", 2), ("redact.sanitize", 2)] {
        let refusing = UiProfile { hidden: [command.to_owned()].into(), ..UiProfile::default() };
        let mut h = harness(UiProfile::default());
        let ctx = h.ctx.clone();
        let shape =
            Shape::Redact { quads: vec![pdfcraft_engine::rect_quad([10.0, 10.0, 50.0, 50.0])], overlay: String::new(), look: Default::default() };
        let mark = NewAnnotation { page: 0, style: Style::default_for(&shape), shape, contents: String::new(), author: String::new() };
        assert!(h.state_mut().apply_edit(&ctx, Edit::AddAnnotation(mark)));
        assert_eq!(steps(&h), 1);

        // Asked, then the profile refuses the command: the question closes and nothing runs.
        assert!(h.execute(command) && asking(&h), "{command} asks first");
        h.state_mut().set_profile(refusing.clone());
        h.run_steps(2);
        assert!(!asking(&h), "{command}'s question is still open");
        assert_eq!(steps(&h), 1);

        // Answered, then refused before the answer is taken (a host's change between a frame's logic and its
        // drawing): the answer runs nothing.
        h.state_mut().set_profile(UiProfile::default());
        assert!(h.execute(command));
        assert!(h.state_mut().dialogs.confirm::<StandardPrompt>(&ctx), "{command}'s Proceed");
        h.state_mut().set_profile(refusing);
        h.run_steps(2);
        assert_eq!(steps(&h), 1, "{command} ran on an answer the profile no longer allows");
        assert_eq!(crate::support::shown_notice(&h).as_deref(), Some("Not allowed"));

        // The default profile runs it.
        h.state_mut().set_profile(UiProfile::default());
        assert!(h.execute(command));
        assert!(h.state_mut().dialogs.confirm::<StandardPrompt>(&ctx));
        h.run_steps(2);
        assert_eq!(steps(&h), proceeded, "{command} under the default profile");
    }
}

#[test]
fn remove_hidden_information_closes_when_its_own_command_is_refused() {
    let refusing = |id: &str| UiProfile { hidden: [id.to_owned()].into(), ..UiProfile::default() };
    let mut h = harness(UiProfile::default());
    assert!(h.execute("protect.remove_hidden"));
    h.run_steps(2);
    assert!(h.state().hidden_draft.is_some() && dialog(&h, "Remove hidden information"));
    // Sanitize asks a question of its own: refusing it leaves this window open.
    h.state_mut().set_profile(refusing("redact.sanitize"));
    h.run_steps(2);
    assert!(h.state().hidden_draft.is_some(), "Sanitize is another command");
    h.state_mut().set_profile(refusing("protect.remove_hidden"));
    assert!(h.state().hidden_draft.is_none(), "closed as the profile changes");
    h.run_steps(2);
    assert!(!dialog(&h, "Remove hidden information"));
}

#[test]
fn form_preparation_needs_form_design() {
    let mut h = harness(UiProfile { comments_only: true, ..UiProfile::default() });
    let app = h.state_mut();
    app.left = LeftPanel::Tool("form");
    app.set_left_open(true);
    assert!(!app.is_preparing());
    let mut h = harness(UiProfile::default());
    let app = h.state_mut();
    app.left = LeftPanel::Tool("form");
    app.set_left_open(true);
    assert!(app.is_preparing());
}

#[test]
fn workspaces_whose_tools_the_profile_refuses_have_no_tab() {
    // Comments only, by permission rather than by feature: editing content stays refused, so
    // Edit (which arms Edit text & images) has nothing to show.
    let h = harness(UiProfile { comments_only: true, ..UiProfile::default() });
    assert!(!mode_tab(&h, "Edit"));
    assert!(mode_tab(&h, "Convert") && mode_tab(&h, "E-Sign"), "exporting copies, and Fill & Sign marks are comments");
    let mut h = harness(UiProfile::default());
    h.get_by(|n| n.role() == Role::Tab && n.label().as_deref() == Some("Edit")).click();
    h.run_steps(2);
    assert_eq!(h.state().mode, Mode::Edit);
    assert_eq!(h.state().quick_tool, QuickTool::EditText);
}

#[test]
fn a_hidden_tools_panel_and_its_rail_stay_hidden() {
    // The rail brings back a closed Tools panel.
    let mut h = harness(UiProfile { tools_rail: true, ..UiProfile::default() });
    h.set_option("mode", "all").unwrap();
    h.run_steps(4);
    assert!(shown(&h, "Add comments"));
    h.state_mut().set_left_open(false);
    h.run_steps(4);
    assert!(shown(&h, "Tools"), "the rail of the closed Tools panel");
    // A profile that hides the Tools panel has neither.
    let mut h = harness(UiProfile { tools_rail: true, hidden: [parts::TOOLS_PANEL.to_string()].into(), ..UiProfile::default() });
    h.set_option("mode", "all").unwrap();
    h.run_steps(4);
    assert!(!shown(&h, "Add comments"), "the Tools panel is hidden");
    assert!(!shown(&h, "Tools"), "and no rail brings it back");
    assert!(side_panels::command(h.state_mut(), false, &json!({"panel": "tools", "open": true})).is_err());
}

#[test]
fn a_locked_layout_refuses_moving_and_closing_panels() {
    let mut h = harness(UiProfile { lock_layout: true, ..UiProfile::default() });
    assert!(h.state().left_open(), "the Tools pane is open");
    let rail_side = h.state().rail_side;
    let app = h.state_mut();
    // Nothing closes, moves or resets: not the panes, the toolbar or the rail.
    let close = json!({"panel": "tools", "open": false});
    assert!(side_panels::command(app, false, &close).is_err());
    assert!(app.left_open(), "the Tools pane stays open");
    assert!(side_panels::command(app, true, &Value::Null).is_err(), "nor reset");
    assert!(side_panels::command(app, false, &json!({"panel": "toolbar", "edge": "left"})).is_err(), "nor moved");
    assert!(side_panels::command(app, false, &json!({"rail_side": "toggle"})).is_err(), "nor the rail");
    // The rail offers no move, and its commands, fired as its button fires them, leave the rail where it is.
    assert!(!shown(&h, "Dock navigation rail on Left") && !shown(&h, "Dock navigation rail on Right"), "no rail move is offered");
    for id in ["view.rail.left", "view.rail.right"] {
        crate::support::fire_menu(&mut h, id);
        assert_eq!(h.state().rail_side, rail_side, "{id} leaves the rail where it is");
    }
    let toolbar_up = json!({"Move": {"panel": "toolbar", "anchor": "document", "placement": {"Edge": "Top"}}});
    assert!(dock_apply(&mut h, toolbar_up.clone()).is_err(), "the dock moves nothing");
    // Opening a pane and sizing one stay allowed.
    let open = json!({"panel": "bookmarks", "open": true});
    assert!(side_panels::command(h.state_mut(), false, &open).is_ok());
    assert!(dock_apply(&mut h, json!({"ResizeColumn": {"panel": "tools", "width": 300.0}})).is_ok(), "resizing stays allowed");

    let mut h = harness(UiProfile::default());
    assert!(side_panels::command(h.state_mut(), false, &close).is_ok());
    assert!(dock_apply(&mut h, toolbar_up).is_ok());
    // The default profile offers the rail's move, and its command makes it: the checks above reach the handler.
    let mut h = harness(UiProfile::default());
    assert!(shown(&h, "Dock navigation rail on Left"), "the rail offers its move");
    crate::support::fire_menu(&mut h, "view.rail.left");
    assert_ne!(h.state().rail_side, rail_side, "the rail moved");
}

#[test]
fn home_offers_only_what_the_profile_allows() {
    let h = harness_with(UiProfile::default(), false);
    for label in ["Open file", "Add comments", "Organize pages", "Recent"] {
        assert!(shown(&h, label), "{label} missing from the default Home");
    }
    let h = harness_with(comments_only(), false);
    assert!(shown(&h, "Add comments"));
    for label in ["Open file", "Organize pages", "Recent", "Protect a PDF"] {
        assert!(!shown(&h, label), "{label} on Home although the profile refuses it");
    }
}

#[test]
fn menus_leave_out_what_the_profile_refuses() {
    // The menu bar (craft's menu: in the window, or native on macOS) is built from one definition.
    let h = harness(UiProfile::default());
    let (titles, submenus, ids) = menus(&h);
    for title in ["File", "Edit", "View", "Help"] {
        assert!(titles.iter().any(|t| t == title), "{title} menu missing with the default profile");
    }
    assert!(submenus.iter().any(|s| s == "Pages"), "Edit ▸ Pages missing with the default profile");
    for id in ["file.open", "page.delete", "help.about"] {
        assert!(ids.iter().any(|i| i == id), "{id} missing from the default menus");
    }
    let profile = UiProfile { comments_only: true, ..comments_only() };
    let h = harness(profile.clone());
    let (titles, submenus, ids) = menus(&h);
    assert!(titles.iter().any(|t| t == "View"), "View keeps the zoom and page display");
    assert!(!titles.iter().any(|t| t == "Help") && !submenus.iter().any(|s| s == "Pages"), "menus with nothing left in them");
    for id in &ids {
        if pdfcraft_engine::commands::command(id).is_some() {
            assert!(profile.allows_id(id), "{id} in the menus although the profile refuses it");
        }
    }
    assert!(!ids.iter().any(|i| i == "file.open" || i == "page.delete" || i == "app.preferences"));
}

fn hiding(ids: &[&str]) -> UiProfile {
    UiProfile { hidden: ids.iter().map(|s| s.to_string()).collect(), ..UiProfile::default() }
}

#[test]
fn a_dialog_stays_open_while_any_command_that_opens_it_is_allowed() {
    // Properties: each tab is its command's (Security protect.properties, the others file.properties): a request for
    // a refused tab is refused, and the dialog opens on the others.
    for (hidden, kept, refused) in [("protect.properties", "properties", "security"), ("file.properties", "security", "properties")] {
        let mut h = harness(hiding(&[hidden]));
        assert!(h.set_option("dialog", refused).is_err(), "{refused} with {hidden} hidden");
        h.set_option("dialog", kept).unwrap();
        h.run_steps(3);
        assert!(crate::support::dialog_open(&h), "{kept} closed with {hidden} hidden");
    }
    // Properties and the signature pad (the signature or the initials, placed or changed) each close when none of
    // their commands is allowed any more; signing when the command its draft is for (approval or certifying) is
    // refused.
    let cases: [(&str, &[&str], &[&str]); 4] = [
        ("security", &["file.properties"], &["file.properties", "protect.properties"]),
        (
            "signature",
            &["sign.fill.signature"],
            &["sign.fill.signature", "sign.fill.initials", "sign.fill.signature.change", "sign.fill.initials.change"],
        ),
        ("sign", &["sign.certify"], &["sign.digital"]),
        ("certify", &["sign.digital"], &["sign.certify"]),
    ];
    let open = |h: &Harness<'_, PdfCraftApp>| crate::support::dialog_open(h) || h.state().sign_draft.is_some();
    for (name, some, all) in cases {
        let mut h = harness(UiProfile::default());
        h.set_option("dialog", name).unwrap();
        h.run_steps(3);
        assert!(open(&h), "{name} opens");
        h.state_mut().set_profile(hiding(some));
        h.run_steps(3);
        assert!(open(&h), "{name} closed with only {some:?} hidden");
        h.state_mut().set_profile(hiding(all));
        h.run_steps(3);
        assert!(!open(&h), "{name} stays open with none of its commands allowed");
    }
}

#[test]
fn a_refused_dialog_request_leaves_the_open_dialog_alone() {
    use craft::ui::patterns::form_dialogs::HostedAbout;
    let mut h = harness(hiding(&["page.split"]));
    h.set_option("dialog", "about").unwrap();
    h.run_steps(2);
    assert!(h.set_option("dialog", "split").is_err());
    h.run_steps(2);
    assert!(h.state().dialogs.is_open::<HostedAbout>(), "the refusal changed nothing");
    // Certifying is its own command; the run-command names are refused up front too.
    let mut h = harness(hiding(&["sign.certify", "page.properties"]));
    assert!(h.set_option("dialog", "certify").is_err());
    assert!(h.set_option("dialog", "page-properties").is_err());
    h.run_steps(2);
    assert!(h.state().sign_draft.is_none() && !crate::support::dialog_open(&h));
}

#[test]
fn a_workspace_whose_tools_the_profile_hides_is_left() {
    let mut h = harness(UiProfile::default());
    h.set_option("mode", "edit").unwrap();
    h.run_steps(2);
    assert_eq!(h.state().mode, Mode::Edit, "the default profile keeps it");
    h.state_mut().set_profile(hiding(&["group:edit"]));
    // Left at the next frame, as the editing tool it puts down is.
    h.run_steps(2);
    assert_eq!(h.state().mode, Mode::AllTools, "a profile change leaves it");
    assert!(h.set_option("mode", "edit").is_err(), "and it can't be chosen again");
    assert_eq!(h.state().mode, Mode::AllTools);
    let mut h = harness(UiProfile { comments_only: true, ..UiProfile::default() });
    assert!(h.set_option("mode", "edit").is_err());
    assert!(h.set_option("mode", "sign").is_ok(), "Fill & Sign marks are comments");
}

#[test]
fn recent_files_on_home_need_file_open() {
    let recent = |profile: UiProfile| {
        let h = harness_with(profile, false);
        shown(&h, "Recent")
    };
    assert!(recent(UiProfile::default()));
    assert!(!recent(hiding(&["file.open"])));
}

/// The title bar's theme button (`app.theme`) steps to the next theme mode the profile allows, as View ▸ Display theme
/// offers only those, and to none when the profile allows none.
#[test]
fn the_theme_button_steps_to_the_next_mode_the_profile_allows() {
    use craft::theme::ModeChoice;
    for (profile, next) in [(UiProfile::default(), ModeChoice::Dark), (hiding(&["view.theme.dark"]), ModeChoice::System)] {
        let mut h = harness(profile);
        h.state_mut().set_theme_preference(ModeChoice::Light);
        h.run_steps(2);
        h.get_by_role_and_label(Role::Button, "Display theme: Light gray").click();
        h.run_steps(3);
        assert_eq!(h.state().theme_preference, next);
    }
    // With every mode hidden, its command changes nothing.
    let mut h = harness(hiding(&["view.theme.system", "view.theme.light", "view.theme.dark"]));
    h.state_mut().set_theme_preference(ModeChoice::Light);
    crate::support::fire_menu(&mut h, craft::menu::ThemeChoice::NextMode.command());
    h.run_steps(2);
    assert_eq!(h.state().theme_preference, ModeChoice::Light, "no mode to step to");
}
