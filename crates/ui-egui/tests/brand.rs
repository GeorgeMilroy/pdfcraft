//! A custom brand replaces PdfCraft's name in the interface's own text (the window title,
//! About and every translated string), and ArtCraft's marks and the community links wherever
//! the interface shows them (crate::brand). Messages that are not translated keep PdfCraft's
//! name. Its own test binary: the brand is process-wide.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use pdfcraft_ui_egui::PdfCraftApp;
use pdfcraft_ui_egui::brand::{self, Brand};

fn acme() -> Brand {
    Brand {
        app_name: "Acme PDF".into(),
        version: Some("9.9.9".into()),
        logo_light: None,
        logo_dark: None,
        mark: None,
        accent: Some((egui::Color32::from_rgb(0x2B, 0x6C, 0xB0), egui::Color32::from_rgb(0x63, 0xA4, 0xF0))),
        about_text: Some("Acme's viewer. Based on PdfCraft.".into()),
        about_url: Some("https://acme.example/pdf".into()),
        community_links: false,
        credits: false,
        storage_key: "acme".into(),
    }
}

/// Fails when `h` shows ArtCraft's marks or a community link: the Help menu's rows, About's links,
/// Home's card, the title bar's Discord button. The links' labels are matched in part, since
/// "PdfCraft web page" would show renamed.
fn no_trademarks(h: &Harness<'_, PdfCraftApp>, place: &str) {
    for mark in ["ArtCraft", "Discord", "web page", "on GitHub", "website"] {
        assert!(h.query_by_label_contains(mark).is_none(), "{place}: {mark:?} is shown");
    }
}

/// Fails when `h` names PdfCraft anywhere.
fn no_pdfcraft(h: &Harness<'_, PdfCraftApp>, place: &str) {
    assert!(h.query_by_label_contains("PdfCraft").is_none(), "{place}: PdfCraft is named");
}

#[test]
fn a_custom_brand_names_the_app_and_drops_the_marks() {
    let mut h = acme_app();
    // Home: the welcome line, no community card, no Discord button in the title bar.
    assert!(h.query_by_label("Welcome to Acme PDF").is_some(), "home greets with the brand name");
    no_trademarks(&h, "home");
    no_pdfcraft(&h, "home");
    assert_eq!(h.state().window_title, "Acme PDF");
    // The community links don't run either (palette, shortcuts, set_option).
    for l in pdfcraft_engine::links::LINKS {
        let ctx = h.ctx.clone();
        assert!(!h.state_mut().execute(&ctx, l.command), "{} ran", l.command);
    }
    h.step();
    let opened = h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::OpenUrl(_)));
    assert!(!opened, "a community link opened");

    // Help: no community links.
    h.get_by(|n| n.role() == egui::accesskit::Role::MenuItem && n.label().as_deref() == Some("Help")).click();
    h.run_steps(2);
    assert!(h.query_by(|n| n.role() == egui::accesskit::Role::MenuItem && n.label().is_some_and(|l| l.starts_with("Keyboard shortcuts"))).is_some());
    no_trademarks(&h, "help menu");
    no_pdfcraft(&h, "help menu");
    h.key_press(egui::Key::Escape);
    h.run_steps(2);

    // About: name, version, text and link from the brand; no "Part of" ArtCraft, no community links.
    set_option(&mut h, "dialog", "about");
    h.run_steps(4);
    // Home stays in the tree behind the dialog, so the name is looked for in About's title.
    assert!(h.query_by_role_and_label(egui::accesskit::Role::Dialog, "About Acme PDF").is_some(), "About names the brand");
    assert!(h.query_by_label("Version 9.9.9").is_some());
    assert!(h.query_by_label("Acme's viewer. Based on PdfCraft.").is_some(), "the brand's About text, kept as written");
    assert!(h.query_by_label("https://acme.example/pdf").is_some(), "the brand's link");
    assert!(h.query_by_label("Part of").is_none());
    // Without the credits, About has no Contributors or Models tab.
    for tab in ["Contributors", "Models"] {
        assert!(h.query_by_label(tab).is_none(), "About shows the {tab} tab");
    }
    no_trademarks(&h, "about");
    // The brand's link opens as About's links do, and OK closes About.
    h.get_by_label("https://acme.example/pdf").click();
    let mut opened = false;
    for _ in 0..4 {
        h.step();
        opened |=
            h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::OpenUrl(o) if o.url == "https://acme.example/pdf"));
    }
    assert!(opened, "the brand's link opens");
    h.get_by_label("OK").click();
    h.run_steps(3);
    assert!(h.query_by_label("Version 9.9.9").is_none(), "OK closes About");

    // Translated strings are renamed too: in a build that embeds the craft-i18n catalogs (a build without them is
    // English only, as upstream's own catalog tests skip).
    if !pdfcraft_ui_egui::i18n::catalogs_embedded() {
        eprintln!("skipping the German half: built without craft-i18n (set CRAFT_I18N_DIR to a craft-i18n checkout)");
        return;
    }
    set_option(&mut h, "language", "de");
    set_option(&mut h, "dialog", "none");
    h.run_steps(4);
    no_trademarks(&h, "German home");
    no_pdfcraft(&h, "German home");
}

#[test]
fn keyboard_shortcuts_list_no_community_link() {
    let mut h = acme_app();
    // The window lists the catalog's commands, those without keys too, and its search finds a command by its id: no
    // community link's row shows.
    for l in pdfcraft_engine::links::LINKS {
        search_shortcuts(&mut h, l.command);
        no_trademarks(&h, l.command);
    }
    // The same search, in a window opened afresh as each of those was, finds Keyboard shortcuts by its id: the ids were
    // searched for.
    search_shortcuts(&mut h, "help.shortcuts");
    assert!(h.query_all_by_label_contains("Keyboard shortcuts: ").next().is_some(), "the search finds a command by its id");
}

#[test]
fn preferences_name_no_artcraft_theme_and_keep_the_display_theme() {
    use craft::theme::ModeChoice;
    use egui::accesskit::Role;
    let mut h = acme_app();
    h.state_mut().open_preferences();
    h.run_steps(4);
    // The framework's Appearance page names the built-in ArtCraft theme on its chips: it is left out.
    assert_eq!(h.query_all_by_label_contains("ArtCraft").count(), 0, "Preferences names ArtCraft");
    // The display theme stays, as a row of the page: Dark gray picked there is the app's theme.
    assert_ne!(h.state().theme_preference, ModeChoice::Dark, "the theme to pick is not the app's already");
    // Preferences is one scrolling page: bring the row into view first (a segment doesn't scroll itself into view).
    h.get_by_role_and_label(Role::RadioGroup, "Display theme").scroll_to_me();
    h.run_steps(3);
    h.get_by_role_and_label(Role::RadioGroup, "Display theme").get_by_role_and_label(Role::RadioButton, "Dark gray").click();
    h.run_steps(3);
    assert_eq!(h.state().theme_preference, ModeChoice::Dark);
}

/// The app on Home under the acme brand, in English, after a few frames.
fn acme_app() -> Harness<'static, PdfCraftApp> {
    brand::set(acme());
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 900.0)).build_eframe(|cc| {
        install_runtime(&cc.egui_ctx);
        let mut app = new_app();
        app.set_option(&egui::Context::default(), "language", "en").unwrap();
        app
    });
    h.run_steps(4);
    h
}

/// Opens Help ▸ Keyboard shortcuts afresh and searches it for `query`.
fn search_shortcuts(h: &mut Harness<'static, PdfCraftApp>, query: &str) {
    let ctx = h.ctx.clone();
    assert!(h.state_mut().execute(&ctx, "help.shortcuts"));
    h.run_steps(3);
    h.get_by_label("Search:").type_text(query);
    h.run_steps(3);
}

fn set_option(h: &mut Harness<'static, PdfCraftApp>, key: &str, value: &str) {
    let ctx = h.ctx.clone();
    h.state_mut().set_option(&ctx, key, value).unwrap();
}

/// An app on the default host with test services: no wake-ups, no autosave folder, a fresh intake
/// and an inline watch (as `tests/page_shadows.rs`' `new_app`).
fn new_app() -> PdfCraftApp {
    use craft::host::{AppInfo, Host, Wake};
    use craft::platform::clipboard::{Clipboard, SystemClipboard};
    use craft::platform::open::FileIntake;
    use craft::platform::watch::FileWatch;
    let host = Host::builder(AppInfo { id: "pdfcraft", name: "PdfCraft", version: "test" }).build();
    let services = pdfcraft_ui_egui::AppServices::new(
        Wake::none(),
        Clipboard::new(SystemClipboard::new()),
        None,
        None,
        FileIntake::new(Wake::none()).0,
        FileWatch::new(Wake::none()).inline(),
    );
    PdfCraftApp::with_host(std::sync::Arc::new(host), services)
}

/// Installs the framework runtime on a harness context, as `tests/it/support`'s `install_runtime`
/// (L-227), on the Linux shell the tests share: the in-window menu bar.
fn install_runtime(ctx: &egui::Context) {
    let spec = craft::ui::InstallSpec::new(craft::host::target::ShellInfo::default(), std::sync::Arc::new(craft::window::system::NoWindows));
    craft::ui::shell::embed::install(ctx, spec, &pdfcraft_ui_egui::fonts::ui_fonts(pdfcraft_ui_egui::i18n::Lang::EN))
        .expect("the runtime installs on a fresh context");
    craft::ui::testing::windows::set_os(ctx, craft::host::target::Os::Linux);
}
