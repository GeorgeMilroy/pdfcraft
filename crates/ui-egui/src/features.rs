//! Features: the parts of the app an embedding host can turn on or off. Every registered command,
//! every tool group and catalogue item, every document edit and every annotation belongs to exactly
//! one feature, so a [`crate::profile::UiProfile`] can offer "comments only" or "forms only" and the
//! interface hides the rest everywhere: menus, palette, toolbars, panels and shortcuts.
//!
//! The matches below are exhaustive on purpose: a new command, edit or shape upstream fails a test
//! or the build until it is given a feature.

use pdfcraft_engine::{Edit, Shape};

/// A feature of the app. [`Feature::key`] is its stable, host-facing name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Feature {
    /// Viewing: navigation, zoom, page display, read mode, full screen, layers. Always on.
    Viewer,
    /// Desktop-app features: opening, creating, combining and comparing files, tabs, recent
    /// files and folders, update checks, community links, guided actions, print production,
    /// search indexes and the AI assistant.
    App,
    /// Preferences, theme switching and the panel layout.
    Preferences,
    /// The command palette ("Find tools and commands").
    Palette,
    /// Text search.
    Search,
    /// Copying text and images out of the document.
    Copy,
    /// Document properties (read) and word count.
    DocumentInfo,
    /// Help: keyboard shortcuts and About.
    Help,
    /// Notes, text boxes, callouts, attachments, replies, review status, the comment list and
    /// comment import/export.
    Comments,
    /// Text markup: highlight, underline, strikethrough, squiggly, caret, replace text.
    Markup,
    /// Shapes: rectangle, oval, line, arrow, polygon, polyline, cloud.
    Shapes,
    /// Freehand ink and the eraser.
    Ink,
    /// Stamps, including custom stamps.
    Stamps,
    /// Measurement: distance, perimeter, area, scale.
    Measurement,
    /// Fill & Sign: typed text, marks, dates, drawn or typed signatures and initials.
    FillSign,
    /// Filling in form fields, clearing them, importing and exporting form data.
    FormFill,
    /// Preparing forms: adding and editing fields, tab order, field detection.
    FormDesign,
    /// Flattening comments and form fields into page content.
    Flatten,
    /// Page organisation: insert, delete, rotate, move, crop, number, replace pages.
    Pages,
    /// Editing bookmarks.
    Bookmarks,
    /// Editing page content: text, images, links, headers and footers, watermarks, backgrounds,
    /// Bates numbers, document metadata and initial view.
    EditContent,
    /// Redaction.
    Redaction,
    /// Passwords and permissions.
    Security,
    /// The signatures panel and validation (read-only).
    SignaturePanel,
    /// Signing and certifying with a digital ID.
    DigitalSignatures,
    /// Text recognition (OCR) and camera-scan clean-up.
    Ocr,
    /// Exporting to other formats, extracting and splitting pages.
    Export,
    /// Saving copies: Save As, optimized copies, saving attachments and reports.
    Download,
    /// PDF/A and other standards conversion.
    Standards,
    /// Printing.
    Print,
    /// Saving the document in place (Save, Revert).
    Save,
    /// Undo and redo.
    History,
    /// Accessibility checking, tagging and alternate text.
    Accessibility,
    /// Document JavaScript: running it, the console, editing scripts.
    JavaScript,
}

use Feature::*;

impl Feature {
    /// Every feature, in a stable order.
    pub const ALL: [Feature; 34] = [
        Viewer,
        App,
        Preferences,
        Palette,
        Search,
        Copy,
        DocumentInfo,
        Help,
        Comments,
        Markup,
        Shapes,
        Ink,
        Stamps,
        Measurement,
        FillSign,
        FormFill,
        FormDesign,
        Flatten,
        Pages,
        Bookmarks,
        EditContent,
        Redaction,
        Security,
        SignaturePanel,
        DigitalSignatures,
        Ocr,
        Export,
        Download,
        Standards,
        Print,
        Save,
        History,
        Accessibility,
        JavaScript,
    ];

    /// The host-facing name, such as `comments` or `fillSign`.
    pub const fn key(self) -> &'static str {
        match self {
            Viewer => "viewer",
            App => "app",
            Preferences => "preferences",
            Palette => "palette",
            Search => "search",
            Copy => "copy",
            DocumentInfo => "documentInfo",
            Help => "help",
            Comments => "comments",
            Markup => "markup",
            Shapes => "shapes",
            Ink => "ink",
            Stamps => "stamps",
            Measurement => "measurement",
            FillSign => "fillSign",
            FormFill => "formFill",
            FormDesign => "formDesign",
            Flatten => "flatten",
            Pages => "pages",
            Bookmarks => "bookmarks",
            EditContent => "editContent",
            Redaction => "redaction",
            Security => "security",
            SignaturePanel => "signaturePanel",
            DigitalSignatures => "digitalSignatures",
            Ocr => "ocr",
            Export => "export",
            Download => "download",
            Standards => "standards",
            Print => "print",
            Save => "save",
            History => "history",
            Accessibility => "accessibility",
            JavaScript => "javascript",
        }
    }

    /// The feature named `key` ([`Feature::key`]).
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.key() == key)
    }

    /// Whether the feature changes documents (as opposed to viewing, copying, printing or
    /// writing copies).
    pub const fn edits(self) -> bool {
        matches!(
            self,
            Comments
                | Markup
                | Shapes
                | Ink
                | Stamps
                | Measurement
                | FillSign
                | FormFill
                | FormDesign
                | Flatten
                | Pages
                | Bookmarks
                | EditContent
                | Redaction
                | Security
                | DigitalSignatures
                | Ocr
                | Standards
                | Accessibility
                | JavaScript
        )
    }

    const fn bit(self) -> u64 {
        1u64 << (self as u32)
    }
}

/// A set of features.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FeatureSet(u64);

impl FeatureSet {
    /// No feature (the viewer itself still works).
    pub const fn empty() -> Self {
        Self(Viewer.bit())
    }

    /// Every feature.
    pub fn all() -> Self {
        Feature::ALL.into_iter().collect()
    }

    pub const fn contains(self, feature: Feature) -> bool {
        // The viewer is always on.
        matches!(feature, Viewer) || self.0 & feature.bit() != 0
    }

    pub fn insert(&mut self, feature: Feature) {
        self.0 |= feature.bit();
    }

    pub fn remove(&mut self, feature: Feature) {
        if feature != Viewer {
            self.0 &= !feature.bit();
        }
    }

    /// The features in the set, in [`Feature::ALL`] order.
    pub fn iter(self) -> impl Iterator<Item = Feature> {
        Feature::ALL.into_iter().filter(move |f| self.contains(*f))
    }

    /// Whether any feature in the set changes documents.
    pub fn edits(self) -> bool {
        self.iter().any(Feature::edits)
    }
}

impl FromIterator<Feature> for FeatureSet {
    fn from_iter<I: IntoIterator<Item = Feature>>(iter: I) -> Self {
        let mut set = Self::empty();
        for f in iter {
            set.insert(f);
        }
        set
    }
}

/// The feature a command id belongs to: registered commands, and catalogue entries that are
/// not commands yet. `None` for an id that is neither.
pub fn command_feature(id: &str) -> Option<Feature> {
    let feature = match id {
        "a11y.alt_text"
        | "a11y.autotag"
        | "a11y.autotag_fields"
        | "a11y.check"
        | "a11y.find_untagged"
        | "a11y.reading_options"
        | "a11y.report"
        | "a11y.tags"
        | "a11y.reading_order"
        | "standards.pdfua" => Accessibility,
        "actions.distribution"
        | "actions.optimize_scans"
        | "actions.wizard"
        | "actions.archive"
        | "actions.make_accessible"
        | "create.blank"
        | "create.clipboard"
        | "create.file"
        | "create.images"
        | "create.multiple"
        | "create.multiple_separate"
        | "doc.compare"
        | "file.clear_recent"
        | "file.open"
        | "file.open_recent"
        | "file.pin_folder"
        | "form.merge_data"
        | "help.app_page"
        | "help.check_updates"
        | "help.discord"
        | "help.github"
        | "help.website"
        | "ocr.recognize_batch"
        // Numbers files picked from disk and writes copies into a folder.
        | "edit.bates_files"
        | "page.combine"
        | "file.close"
        | "file.close_all"
        | "view.next_tab"
        | "view.previous_tab"
        // Split view shows tabs side by side, each pane with its tab strip: the app's tabs.
        | "view.split"
        | "ai.ask"
        | "ai.summary"
        | "ai.translate"
        | "preflight.run"
        | "prepress.convert_colors"
        | "prepress.hairlines"
        | "prepress.marks"
        | "prepress.marks.remove"
        | "prepress.output_preview"
        | "search.index"
        // The Window menu's open documents, and the recent files' placeholder.
        | "window.document"
        | "file.no_recent" => App,
        "app.preferences"
        | "ui.dock.reset"
        | "view.theme"
        | "view.theme.dark"
        | "view.theme.light"
        | "view.theme.system"
        // The title bar's theme button (craft's ThemeChoice), unpinning a Home tool, and the side the navigation
        // rail docks on.
        | "app.theme"
        | "home.unpin_tool"
        | "view.rail.left"
        | "view.rail.right"
        | "view.rail.top"
        | "view.rail.in_rail" => Preferences,
        "bookmark.add" | "bookmark.from_structure" | "bookmark.from_text_styles" | "bookmark.paste" => Bookmarks,
        "comment.arrow" | "comment.circle" | "comment.cloud" | "comment.line" | "comment.polygon" | "comment.polyline" | "comment.square" => Shapes,
        "comment.attach" | "comment.callout" | "comment.copy" | "comment.export" | "comment.freetext" | "comment.hide_all" | "comment.import"
        | "comment.list" | "comment.note" | "comment.paste" | "comment.summarize" => Comments,
        "comment.caret" | "comment.freehand_highlight" | "comment.highlight" | "comment.replace" | "comment.squiggly" | "comment.strikeout" | "comment.underline" => Markup,
        "comment.eraser" | "comment.ink" => Ink,
        "comment.flatten" | "form.flatten" => Flatten,
        "comment.stamp" => Stamps,
        "edit.advanced_search" | "edit.find" => Search,
        "edit.background"
        | "edit.background.remove"
        | "edit.background.update"
        | "edit.bates"
        | "edit.edit_text"
        | "edit.header_footer"
        | "edit.header_footer.remove"
        | "edit.header_footer.update"
        | "edit.image"
        | "edit.link"
        | "edit.links_from_urls"
        | "edit.remove_links"
        // Find and replace changes the page's text, in Edit text mode.
        | "edit.replace"
        | "edit.text"
        | "edit.watermark"
        | "edit.watermark.remove"
        | "edit.watermark.update"
        | "edit.attach"
        | "page.transitions" => EditContent,
        "edit.column_select" | "edit.copy" | "edit.snapshot" => Copy,
        "edit.redo" | "edit.undo" => History,
        "export.all_images" | "export.docx" | "export.html" | "export.image" | "export.pptx" | "export.rtf" | "export.text" | "page.extract"
        | "page.split" | "export.ps" | "export.xlsx" => Export,
        "file.properties" | "file.word_count" | "protect.properties" => DocumentInfo,
        "file.revert" | "file.save" => Save,
        "file.save_as" | "optimize.advanced" | "optimize.reduce" | "optimize.audit" => Download,
        "form.add.button"
        | "form.add.checkbox"
        | "form.add.combo"
        | "form.add.date"
        | "form.add.image"
        | "form.add.list"
        | "form.add.radio"
        | "form.add.signature"
        | "form.add.text"
        | "form.add.text_table"
        | "form.calculation_order"
        | "form.calculation_order.back"
        | "form.detect"
        | "form.field.properties"
        | "form.prepare"
        | "form.tab_order.column"
        | "form.tab_order.row"
        | "form.tab_order.structure"
        // Page properties sets the tab order of the selected pages: its only edit is FormDesign's.
        | "page.properties" => FormDesign,
        "form.clear" | "form.export_data" | "form.fields" | "form.import_data" => FormFill,
        "help.about" | "help.shortcuts" => Help,
        "measure.area" | "measure.distance" | "measure.export" | "measure.info" | "measure.perimeter" | "measure.scale" | "measure.snap"
        | "measure.geo" => Measurement,
        "ocr.enhance_camera" | "ocr.recognize" | "ocr.correct" | "ocr.enhance" => Ocr,
        "page.boxes" | "page.copy" | "page.crop" | "page.cut" | "page.delete" | "page.duplicate" | "page.duplicate_before" | "page.insert" | "page.insert_blank"
        | "page.number" | "page.organize" | "page.paste" | "page.replace" | "page.reverse" | "page.rotate" | "page.rotate_ccw"
        | "page.rotate_dialog" | "page.scale" => Pages,
        "print.dialog" => Print,
        "protect.password" | "protect.remove" | "protect.unlock" => Security,
        "protect.remove_hidden"
        | "redact.apply"
        | "redact.clear"
        | "redact.mark"
        | "redact.pages"
        | "redact.properties"
        | "redact.sanitize"
        | "redact.search" => Redaction,
        "sign.certify" | "sign.certify_invisible" | "sign.digital" | "protect.certificate" | "sign.timestamp" => DigitalSignatures,
        "sign.fill.check"
        | "sign.fill.cross"
        | "sign.fill.date"
        | "sign.fill.dot"
        | "sign.fill.initials"
        | "sign.fill.initials.change"
        | "sign.fill.initials.remove"
        | "sign.fill.line"
        | "sign.fill.signature"
        | "sign.fill.signature.change"
        | "sign.fill.signature.remove"
        | "sign.fill.text" => FillSign,
        "sign.panel" | "sign.validate" => SignaturePanel,
        "standards.pdfa" | "standards.pdfx" => Standards,
        "tools.document_js" | "tools.js_console" | "js.actions" | "js.console" | "js.document" => JavaScript,
        "view.continuous"
        | "view.fit_one_page"
        | "view.fit_visible"
        | "view.fit_width_scrolling"
        | "view.focus_page_input"
        | "view.full_screen"
        | "view.layout.cover"
        | "view.layout.single"
        | "view.layout.two_up"
        | "view.marquee_zoom"
        | "view.next_view"
        | "view.page_gaps"
        | "view.previous_view"
        | "view.read_mode"
        | "view.side_panel"
        | "view.select_tool"
        // Brings back the toolbars and panels a document hides, or hides them.
        | "view.toggle_interface"
        | "view.hand_tool"
        | "view.tools_pane"
        // The view rail's and View menu's zoom, view rotation and page stepping, full screen with the menus, and the
        // rulers over the page: how the document is shown, not what it holds.
        | "view.zoom.actual_size"
        | "view.zoom.fit_width"
        | "view.zoom.in"
        | "view.zoom.out"
        | "view.zoom.page_level"
        | "view.rotate.cw"
        | "view.rotate.ccw"
        | "view.first_page"
        | "view.last_page"
        | "view.next_page"
        | "view.previous_page"
        | "view.full_screen_with_menu_bar"
        | "view.rulers"
        // The catalog's own commands that only show or move around: Fit to height and the rail's fit toggle, a side
        // panel (`{"panel": name}`, which shows_panel judges), the All tools pane's expand, collapse and back, a tool
        // group (`{"group": id}`, which shows_tool_group judges), opening and closing bookmark groups, the layers'
        // initial visibility, Select all, and Quit (the window's, as closing it is).
        | "view.zoom.fit_height"
        | "view.fit_toggle"
        | "view.panel"
        | "tools.expand"
        | "tools.collapse"
        | "tools.all"
        | "tool.group"
        | "bookmark.expand_all"
        | "bookmark.collapse_all"
        | "bookmark.expand_level"
        | "layers.reset_visibility"
        | "edit.select_all"
        | "app.quit" => Viewer,
        "view.palette" => Palette,
        // One command per side panel (`view.panel.<name>`), as `view.panel`: shows_panel judges the panel.
        id if crate::menus::is_panel_command(id) => Viewer,
        _ => return None,
    };
    Some(feature)
}

/// The feature a tool group belongs to: the one its catalogue entries serve. A group shows when
/// its feature is on and at least one of its entries is allowed.
pub fn group_feature(id: &str) -> Option<Feature> {
    let feature = match id {
        "comment" => Comments,
        "stamp" => Stamps,
        "measure" => Measurement,
        "fill_sign" => FillSign,
        "form" => FormDesign,
        "organize" => Pages,
        "edit" => EditContent,
        "redact" => Redaction,
        "protect" => Security,
        "certificate" => DigitalSignatures,
        "scan" => Ocr,
        "export" => Export,
        "compress" => Download,
        "standards" => Standards,
        "accessibility" => Accessibility,
        "javascript" => JavaScript,
        "create" | "combine" | "compare" | "actions" | "print_production" | "search_index" | "ai" => App,
        _ => return None,
    };
    Some(feature)
}

/// The feature that makes a new annotation of this shape.
pub fn shape_feature(shape: &Shape) -> Feature {
    match shape {
        Shape::Note { .. } | Shape::TextBox { .. } | Shape::Callout { .. } | Shape::Attachment { .. } => Comments,
        // A freehand highlight is in the Highlight group, beside text highlighting.
        Shape::TextMarkup { .. } | Shape::Caret { .. } | Shape::FreehandHighlight { .. } => Markup,
        Shape::Rectangle { .. } | Shape::Oval { .. } | Shape::Line { .. } | Shape::Polygon { .. } | Shape::PolyLine { .. } => Shapes,
        Shape::Ink { .. } => Ink,
        Shape::Stamp { .. } | Shape::CustomStamp { .. } => Stamps,
        Shape::Typewriter { .. } | Shape::Mark { .. } | Shape::Signature { .. } | Shape::TypedSignature { .. } => FillSign,
        Shape::Redact { .. } => Redaction,
    }
}

/// The feature that owns an existing annotation, from its subtype (`Highlight`), intent and
/// whether it is a Fill & Sign mark.
pub fn annotation_feature(subtype: &str, intent: Option<&str>, fill_sign: bool) -> Feature {
    if fill_sign {
        return FillSign;
    }
    if intent.is_some_and(|i| i.ends_with("Dimension")) {
        return Measurement;
    }
    // An Ink annotation drawn as a freehand highlight (/IT /FreehandHighlight), as its shape.
    if subtype == "Ink" && intent == Some("FreehandHighlight") {
        return Markup;
    }
    match subtype {
        "Highlight" | "Underline" | "StrikeOut" | "Squiggly" | "Caret" => Markup,
        "Square" | "Circle" | "Line" | "Polygon" | "PolyLine" => Shapes,
        "Ink" => Ink,
        "Stamp" => Stamps,
        "Redact" => Redaction,
        "Link" => EditContent,
        "Widget" => FormDesign,
        // Text, FreeText, FileAttachment, Sound, Popup and anything else: comments.
        _ => Comments,
    }
}

/// XFDF element names and the annotation subtypes they import as (pdfcraft-xfdf's list, `craft_xfdf::grammar::SUBTYPES`).
const XFDF_SUBTYPES: [(&str, &str); 17] = [
    ("text", "Text"),
    ("freetext", "FreeText"),
    ("line", "Line"),
    ("square", "Square"),
    ("circle", "Circle"),
    ("polygon", "Polygon"),
    ("polyline", "PolyLine"),
    ("highlight", "Highlight"),
    ("underline", "Underline"),
    ("squiggly", "Squiggly"),
    ("strikeout", "StrikeOut"),
    ("stamp", "Stamp"),
    ("caret", "Caret"),
    ("ink", "Ink"),
    ("fileattachment", "FileAttachment"),
    ("sound", "Sound"),
    ("redact", "Redact"),
];

/// PdfCraft's own XFDF attributes (`pdfcraft:keys`, where a Fill & Sign item says so).
const PDFCRAFT_XFDF_NS: &str = "https://github.com/storytold/pdfcraft#xfdf";
/// At most this much text in a `pdfcraft:keys` attribute is read (pdfcraft-xfdf's own limit).
const MAX_OWN_KEYS: usize = 64 * 1024;

/// Whether the XFDF element `node` (of `subtype`, with `intent`) imports as a Fill & Sign item:
/// `pdfcraft_annot::is_fill_sign` on what pdfcraft-xfdf writes for it (`/PCFillSign` from
/// PdfCraft's keys, the typewriter intent, a Fill & Sign stamp name, a signature drawn in ink).
/// `scope` holds the namespace declarations around `node` (the root's, then `annots`'), as
/// pdfcraft-xfdf resolves the `pdfcraft:` prefix.
fn xfdf_fill_sign(node: &craft_xml::El, scope: &[(&str, &str)], subtype: &str, intent: Option<&str>) -> bool {
    use pdfcraft_cos::Object;
    // As pdfcraft-xfdf reads it: the first `<prefix>:keys` whose prefix names PdfCraft's
    // namespace, on the element itself or around it.
    let keys = node.attrs.iter().find_map(|(k, v)| {
        let (prefix, "keys") = k.split_once(':')? else { return None };
        let uri = node.ns_decls().find(|(p, _)| *p == prefix).map(|(_, u)| u).or_else(|| scope.iter().rfind(|(p, _)| *p == prefix).map(|(_, u)| *u));
        (uri == Some(PDFCRAFT_XFDF_NS)).then_some(v.as_str())
    });
    let own = keys.filter(|t| t.len() <= MAX_OWN_KEYS).and_then(|t| match pdfcraft_cos::Lexer::new(t.as_bytes(), 0).object() {
        Ok(Object::Dict(d)) => Some(d),
        _ => None,
    });
    let own_true = |key: &[u8]| own.as_ref().is_some_and(|d| matches!(d.get(key), Some(Object::Bool(true))));
    if own_true(b"PCFillSign") {
        return true;
    }
    if subtype == "FreeText" && intent == Some("FreeTextTypeWriter") {
        return true;
    }
    if subtype == "Stamp" {
        let name = node.attr("icon");
        if matches!(name, Some("PCCheck" | "PCCross" | "PCDot" | "PCLine" | "PCTypedSignature")) {
            return true;
        }
        if matches!(name, Some("PCCustomSignature" | "PCCustomInitials")) && own_true(b"PCPictureImage") {
            return true;
        }
    }
    // The subject as pdfcraft reads it back: trimmed.
    subtype == "Ink" && node.attr("subject").map(|s| s.trim_matches('\0').trim()) == Some("Signature")
}

/// free-pdf-sdk: the features the comments in an XFDF text become once imported: each by the kind it imports as, as
/// [`annotation_feature`] gives it for a comment on the page. A reply too: a pasted one whose comment isn't pasted with
/// it stands alone. `None` when the text can't be read as XFDF.
pub fn xfdf_features(text: &str) -> Option<FeatureSet> {
    // pdfcraft-xfdf's reader and options: strict, no document type, its node and depth limits.
    let mut options = craft_xml::Options { strict: true, doctype: craft_xml::Doctype::Reject, ..Default::default() };
    options.limits.max_nodes = 2_000_000;
    options.limits.max_depth = 1_024;
    let root = options.parse(text.as_bytes()).ok()?;
    if root.local() != "xfdf" {
        return None;
    }
    let mut set = FeatureSet::empty();
    let Some(annots) = root.child(craft_xml::Local("annots")) else { return Some(set) };
    let scope: Vec<(&str, &str)> = root.ns_decls().chain(annots.ns_decls()).collect();
    for node in annots.elements() {
        let tag = node.local().to_ascii_lowercase();
        let Some(subtype) = XFDF_SUBTYPES.iter().find(|(t, _)| *t == tag).map(|(_, s)| *s) else { continue };
        // As pdfcraft-xfdf reads it: `intent`, else `IT`.
        let intent = node.attr("intent").filter(|i| !i.is_empty()).or_else(|| node.attr("IT").filter(|i| !i.is_empty()));
        let fill_sign = xfdf_fill_sign(node, &scope, subtype, intent);
        // PdfCraft makes Fill & Sign items of ink, text boxes and stamps only: another kind that
        // says it is one (PdfCraft's keys travel with any kind) needs its own kind's feature too.
        if fill_sign && !matches!(subtype, "Ink" | "FreeText" | "Stamp") {
            set.insert(annotation_feature(subtype, intent, false));
        }
        set.insert(annotation_feature(subtype, intent, fill_sign));
    }
    Some(set)
}

/// free-pdf-sdk: the features importing the data file `bytes` needs (`Edit::ImportData`), from what the engine takes
/// from it: comments for the comments it adds, form filling for the field values it sets. A file read here as holding
/// neither needs neither, as the engine imports nothing from it. A file that can't be read counts as field values, which
/// an XFA form may still take from it, and as comments too when a PDF header is near its start. A file the engine's
/// import reads as XFA data ([`pdfcraft_engine::reads_as_xfa_data`]) counts as field values too, whatever else it
/// holds, XFDF included: an XFA form takes such a file as its data or refuses it.
pub fn import_features(bytes: &[u8]) -> FeatureSet {
    // A reader that stops unexpectedly can't tell what the file holds: it counts as both.
    let (comments, fields) = pdfcraft_engine::guard(|| imported_parts(bytes)).unwrap_or((true, true));
    let mut set = FeatureSet::empty();
    if comments {
        set.insert(Comments);
    }
    if fields {
        set.insert(FormFill);
    }
    set
}

/// free-pdf-sdk: whether importing `bytes` may add comments and whether it may set field values, as the engine reads
/// the file: another PDF gives its comments, FDF what its `/Annots` and `/Fields` list ([`fdf_parts`]), and other data
/// what [`text_parts`] finds. A PDF header in the first 1,024 bytes may give comments too, as the engine reads such a
/// file as a PDF when it can't import it as data. Data that can't be read gives no comments but by that header; an XFA
/// form may still take field values from it, as it reads its own data files. A file the engine reads as XFA data may
/// give field values too, whatever [`text_parts`] finds in it.
fn imported_parts(bytes: &[u8]) -> (bool, bool) {
    if bytes.starts_with(b"%PDF-") {
        return (true, false);
    }
    let pdf = bytes.get(..1024).unwrap_or(bytes).windows(5).any(|w| w == b"%PDF-");
    let data = if bytes.starts_with(b"%FDF") { fdf_parts(bytes) } else { text_parts(bytes) };
    let xfa_data = pdfcraft_engine::reads_as_xfa_data(bytes);
    data.map_or((pdf, true), |(comments, fields)| (comments || pdf, fields || xfa_data))
}

/// free-pdf-sdk: what an FDF file holds: comments when its `/Annots` lists any, field values when its `/Fields` does.
/// `None` when it can't be read as FDF, as pdfcraft-xfdf then can't import it either.
fn fdf_parts(bytes: &[u8]) -> Option<(bool, bool)> {
    let fdf = pdfcraft_cos::Document::open(std::sync::Arc::new(bytes.to_vec())).ok()?;
    let catalog = fdf.get(fdf.root()?);
    let body = fdf.resolve(catalog.as_dict()?.get(b"FDF")?);
    let body = body.as_dict()?;
    let lists = |key: &[u8]| body.get(key).is_some_and(|list| fdf.resolve(list).as_array().is_some_and(|items| !items.is_empty()));
    Some((lists(b"Annots".as_slice()), lists(b"Fields".as_slice())))
}

/// free-pdf-sdk: what a data file that isn't FDF holds, read as pdfcraft-xfdf reads it: as UTF-8 (invalid bytes
/// replaced), after a byte order mark and white space. An XFDF text holds comments in its `<annots>` (of the kinds
/// pdfcraft-xfdf imports) and field values in its `<fields>`; other XML (Acrobat's form data, an XFA form's data) and
/// tables (CSV, tab-delimited text) hold field values. `None` for text that starts as XML but doesn't read as XML, as
/// pdfcraft-xfdf then can't import it either.
fn text_parts(bytes: &[u8]) -> Option<(bool, bool)> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}').trim_start();
    if !text.starts_with('<') {
        return Some((false, true));
    }
    // pdfcraft-xfdf's reader and options, as `xfdf_features` reads XFDF.
    let mut options = craft_xml::Options { strict: true, doctype: craft_xml::Doctype::Reject, ..Default::default() };
    options.limits.max_nodes = 2_000_000;
    options.limits.max_depth = 1_024;
    let root = options.parse(text.as_bytes()).ok()?;
    if root.local() != "xfdf" {
        return Some((false, true));
    }
    let listed = |node: &craft_xml::El| XFDF_SUBTYPES.iter().any(|(tag, _)| node.local().eq_ignore_ascii_case(tag));
    let comments = root.child(craft_xml::Local("annots")).is_some_and(|annots| annots.elements().any(listed));
    let fields = root.child(craft_xml::Local("fields")).is_some_and(|fields| fields.elements().next().is_some());
    Some((comments, fields))
}

/// A field change that only shows or hides the field (`display`), as a Hide action makes.
fn display_only(c: &pdfcraft_engine::FieldChange) -> bool {
    *c == pdfcraft_engine::FieldChange { name: c.name.clone(), object: c.object, display: c.display, ..Default::default() }
}

/// Whether every change `edit` makes is allowed: `allowed` says which features are on, and
/// `annotation` gives the feature of the existing annotation at (page, index), if any.
pub fn edit_allowed(edit: &Edit, allowed: &dyn Fn(Feature) -> bool, annotation: &dyn Fn(usize, usize) -> Option<Feature>) -> bool {
    let existing = |page: usize, index: usize| allowed(annotation(page, index).unwrap_or(Comments));
    match edit {
        Edit::Batch { edits, .. } => edits.iter().all(|e| edit_allowed(e, allowed, annotation)),
        Edit::AddAnnotation(new) => allowed(shape_feature(&new.shape)),
        Edit::DeleteAnnotation { page, index }
        | Edit::SetAnnotationContents { page, index, .. }
        | Edit::EraseInk { page, index, .. }
        | Edit::MarkAnnotation { page, index, .. }
        | Edit::LockAnnotation { page, index, .. }
        | Edit::MoveAnnotation { page, index, .. }
        | Edit::ResizeAnnotation { page, index, .. }
        | Edit::ReshapeAnnotation { page, index, .. }
        | Edit::StyleAnnotation { page, index, .. }
        | Edit::FillAnnotation { page, index, .. }
        | Edit::FontSizeAnnotation { page, index, .. }
        | Edit::SetAnnotationPopup { page, index, .. }
        | Edit::PartOpacity { page, index, .. }
        | Edit::BorderColorAnnotation { page, index, .. }
        | Edit::BorderShapeAnnotation { page, index, .. }
        | Edit::SetMarkupRange { page, index, .. }
        | Edit::SetAnnotationInfo { page, index, .. } => existing(*page, *index),
        // Replies and review status are part of a comment thread, on any annotation.
        Edit::ReplyToAnnotation { .. } | Edit::SetAnnotationStatus { .. } => allowed(Comments),
        // Pasted comments are comments, each also of its kind (`xfdf_features`).
        Edit::PasteComments { xfdf, .. } => allowed(Comments) && xfdf_features(xfdf).is_some_and(|kinds| kinds.iter().all(allowed)),
        // Imported data needs comments for the comments it adds and form filling for the field values it sets
        // (`import_features`).
        Edit::ImportData { bytes, .. } => import_features(bytes).iter().all(allowed),
        other => allowed(simple_edit_feature(other)),
    }
}

/// The features `edit` uses (every part of a batch), with `annotation` as in [`edit_allowed`].
pub fn edit_features(edit: &Edit, annotation: &dyn Fn(usize, usize) -> Option<Feature>) -> FeatureSet {
    let used = std::cell::Cell::new(FeatureSet::empty());
    edit_allowed(
        edit,
        &|f| {
            let mut set = used.get();
            set.insert(f);
            used.set(set);
            true
        },
        annotation,
    );
    used.get()
}

/// The feature of an edit that doesn't depend on an existing annotation.
fn simple_edit_feature(edit: &Edit) -> Feature {
    match edit {
        Edit::RotatePages { .. }
        | Edit::DeletePages { .. }
        | Edit::MovePages { .. }
        | Edit::ReversePages { .. }
        | Edit::InsertBlankPage { .. }
        | Edit::DuplicatePages { .. }
        | Edit::ReplacePages { .. }
        | Edit::SetPageBox { .. }
        | Edit::ScalePages { .. }
        | Edit::SetTransition { .. }
        | Edit::InsertPagesFrom { .. }
        | Edit::NumberPages { .. }
        // Page templates (JavaScript's Template.spawn and Template.hidden) add pages or take them out.
        | Edit::SpawnTemplate { .. }
        | Edit::SetTemplateHidden { .. } => Pages,
        Edit::AddBookmark { .. }
        | Edit::RenameBookmark { .. }
        | Edit::DeleteBookmark { .. }
        | Edit::MoveBookmark { .. }
        | Edit::SetBookmarkPage { .. }
        | Edit::SetBookmarkColor { .. }
        | Edit::SetBookmarkStyle { .. }
        | Edit::BookmarksFromStructure
        | Edit::BookmarksFromTextStyles { .. }
        | Edit::ImportBookmarks { .. } => Bookmarks,
        Edit::AddMeasurement(_) | Edit::MeasurementGroup(_) | Edit::SetMeasurementScale { .. } => Measurement,
        Edit::AddCustomStamp { .. } => Stamps,
        Edit::ReplaceText { .. } => Markup,
        Edit::SetFieldValue { .. } | Edit::ResetForm { .. } | Edit::SetFieldImage { .. } | Edit::XfaEvent { .. } => FormFill,
        Edit::SetFieldImageTarget { .. } => FormFill,
        Edit::AddField { .. }
        | Edit::SetFieldProps { .. }
        | Edit::DuplicateField { .. }
        | Edit::CopyField { .. }
        | Edit::PasteField { .. }
        | Edit::DeleteField { .. }
        | Edit::DeleteWidget { .. }
        | Edit::SetTabOrder { .. }
        | Edit::MoveInTabOrder { .. }
        | Edit::SetCalculationOrder { .. }
        | Edit::XfaToStatic => FormDesign,
        Edit::AutoTagText
        | Edit::SetAltText { .. }
        | Edit::AutoTagFormFields
        | Edit::SetTagProperty { .. }
        | Edit::MoveTag { .. }
        | Edit::MarkDecorative { .. }
        | Edit::MarkTagArtifact { .. }
        | Edit::MarkUntaggedArtifact { .. }
        | Edit::LayoutTableToBlocks { .. } => Accessibility,
        // A push button's Hide action (no script) changes only whether fields show: form filling.
        Edit::ApplyScriptChanges { changes } if changes.iter().all(display_only) => FormFill,
        Edit::SetDocumentScript { .. } | Edit::SetFieldScript { .. } | Edit::ApplyScriptChanges { .. } => JavaScript,
        Edit::ConvertPdfA { .. } | Edit::RemoveStandardId { .. } => Standards,
        Edit::AddOcrText { .. } | Edit::EnhanceScan { .. } => Ocr,
        Edit::SetInfo { .. }
        | Edit::SetInitialView { .. }
        | Edit::EditTextLine { .. }
        | Edit::EditPageImage { .. }
        | Edit::MoveObjects { .. }
        | Edit::EditTextBlock { .. }
        | Edit::RegisterTextFont { .. }
        | Edit::AddHeaderFooter { .. }
        | Edit::UpdateHeaderFooter { .. }
        | Edit::RemoveBates
        | Edit::AddWatermark { .. }
        | Edit::AddBackground { .. }
        | Edit::RemoveMarks { .. }
        | Edit::AddText { .. }
        | Edit::AddImage { .. }
        | Edit::UpdateContent { .. }
        | Edit::DeleteContent { .. }
        | Edit::ReplaceImage { .. }
        | Edit::AddLink { .. }
        | Edit::SetLink { .. }
        | Edit::DeleteLink { .. }
        | Edit::RemoveLinks { .. }
        | Edit::AddLinks { .. }
        | Edit::PasteContent { .. }
        | Edit::AddAttachment { .. }
        | Edit::AddModel3d { .. }
        | Edit::DeleteAttachment { .. }
        | Edit::EditAttachmentDescription { .. }
        | Edit::DeleteObjects { .. }
        | Edit::PasteObjects { .. }
        | Edit::PrepareText { .. }
        // Print production's changes to the pages' content (their commands are the app's).
        | Edit::AddPrinterMarks { .. }
        | Edit::FixHairlines { .. }
        | Edit::ConvertColours { .. }
        | Edit::RenameInk { .. }
        | Edit::ConvertSpotsToProcess { .. } => EditContent,
        Edit::ApplyRedactions { .. } | Edit::ClearRedactions | Edit::RemoveHidden { .. } | Edit::Sanitize => Redaction,
        Edit::Flatten { .. } | Edit::FlattenFillSign => Flatten,
        Edit::Protect(_) | Edit::RemoveProtection => Security,
        // Handled by edit_allowed; listed so this match stays exhaustive.
        Edit::Batch { .. }
        | Edit::AddAnnotation(_)
        | Edit::DeleteAnnotation { .. }
        | Edit::SetAnnotationContents { .. }
        | Edit::ReplyToAnnotation { .. }
        | Edit::PasteComments { .. }
        | Edit::ImportData { .. }
        | Edit::SetAnnotationStatus { .. }
        | Edit::EraseInk { .. }
        | Edit::MarkAnnotation { .. }
        | Edit::LockAnnotation { .. }
        | Edit::MoveAnnotation { .. }
        | Edit::ResizeAnnotation { .. }
        | Edit::ReshapeAnnotation { .. }
        | Edit::StyleAnnotation { .. }
        | Edit::FillAnnotation { .. }
        | Edit::FontSizeAnnotation { .. }
        | Edit::SetAnnotationPopup { .. }
        | Edit::PartOpacity { .. }
        | Edit::BorderColorAnnotation { .. }
        | Edit::BorderShapeAnnotation { .. }
        | Edit::SetMarkupRange { .. }
        | Edit::SetAnnotationInfo { .. } => Comments,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_and_catalogue_entry_has_a_feature() {
        for c in pdfcraft_engine::commands::COMMANDS {
            assert!(command_feature(c.id).is_some(), "command {} has no feature", c.id);
        }
        for g in pdfcraft_engine::catalog::TOOL_GROUPS {
            assert!(group_feature(g.id).is_some(), "tool group {} has no feature", g.id);
            for s in g.sections {
                for i in s.items {
                    assert!(command_feature(i.command).is_some(), "catalogue entry {} ({}) has no feature", i.command, g.id);
                    for a in i.actions {
                        assert!(command_feature(a).is_some(), "catalogue action {a} has no feature");
                    }
                }
            }
        }
    }

    /// The catalog's own commands (buttons, rows and menu items the app runs itself, with no registry entry) are
    /// placed too: an id with no feature fails closed under a profile that lists features, so even one that allows
    /// every feature would lose it. Cut, Paste and Delete show as their menu items do (`shows_command`).
    #[test]
    fn every_catalog_command_has_a_feature() {
        use crate::menus::{CUT, DELETE, PASTE};
        for (mac, windows) in [(false, false), (true, false), (false, true)] {
            let catalog = crate::commands::catalog::shared_catalog(mac, windows).expect("the catalog builds");
            for def in catalog.defs() {
                let id = def.command.id.as_str();
                let menu_item = [CUT, PASTE, DELETE].contains(&id);
                assert!(
                    pdfcraft_engine::commands::command(id).is_some() || menu_item || command_feature(id).is_some(),
                    "catalog command {id} has no feature"
                );
            }
        }
    }

    #[test]
    fn keys_round_trip_and_are_unique() {
        let mut seen = std::collections::BTreeSet::new();
        for f in Feature::ALL {
            assert!(seen.insert(f.key()), "duplicate key {}", f.key());
            assert_eq!(Feature::from_key(f.key()), Some(f));
        }
        assert_eq!(Feature::from_key("nope"), None);
        assert!(Feature::ALL.len() < 64, "FeatureSet is a u64");
    }

    #[test]
    fn sets_keep_the_viewer_and_report_editing() {
        let mut set = FeatureSet::empty();
        assert!(set.contains(Viewer) && !set.contains(Comments) && !set.edits());
        set.remove(Viewer);
        assert!(set.contains(Viewer));
        set.insert(Print);
        assert!(!set.edits());
        set.insert(Comments);
        assert!(set.edits());
        assert_eq!(FeatureSet::all().iter().count(), Feature::ALL.len());
    }

    #[test]
    fn existing_annotations_belong_to_their_kind() {
        assert_eq!(annotation_feature("Highlight", None, false), Markup);
        assert_eq!(annotation_feature("Line", Some("LineDimension"), false), Measurement);
        assert_eq!(annotation_feature("FreeText", None, true), FillSign);
        assert_eq!(annotation_feature("Square", None, false), Shapes);
        assert_eq!(annotation_feature("Text", None, false), Comments);
    }

    #[test]
    fn later_upstream_commands_and_edits_have_their_feature() {
        // Split view is a layout of the app's tabs; F8 brings back what the document hides.
        assert_eq!(command_feature("view.split"), Some(App));
        assert_eq!(command_feature("view.toggle_interface"), Some(Viewer));
        assert_eq!(command_feature("edit.replace"), Some(EditContent));
        assert_eq!(command_feature("comment.copy"), Some(Comments));
        assert_eq!(command_feature("comment.paste"), Some(Comments));
        assert_eq!(command_feature("prepress.marks.remove"), Some(App));
        // pdfcraft 0.23's view rail commands only change the view.
        for id in ["view.zoom.in", "view.rotate.cw", "view.next_page", "view.full_screen_with_menu_bar", "view.rulers"] {
            assert_eq!(command_feature(id), Some(Viewer), "{id}");
        }
        // pdfcraft after 0.23.2: numbering files on disk is the app's; the pages' size and copies are Pages'.
        assert_eq!(command_feature("edit.bates_files"), Some(App));
        assert_eq!(command_feature("page.scale"), Some(Pages));
        assert_eq!(command_feature("page.duplicate_before"), Some(Pages));
        assert_eq!(command_feature("view.rail.top"), Some(Preferences));
        assert_eq!(command_feature("view.panel.comments"), Some(Viewer));
        assert_eq!(command_feature("view.panel.nosuch"), Some(Viewer), "no panel: nothing opens");
        let ink_at = |_: usize, _: usize| Some(Ink);
        let range = Edit::SetMarkupRange { page: 0, index: 0, quads: Vec::new() };
        assert_eq!(edit_features(&range, &|_, _| Some(Markup)), [Markup].into_iter().collect(), "the markup's own kind");
        let copy = Edit::CopyField { source: "a".into(), widget: 0, page: 0, rect: [0.0; 4], name: "b".into() };
        assert_eq!(edit_features(&copy, &ink_at), [FormDesign].into_iter().collect());
        let paste = Edit::PasteField { name: "a".into(), widgets: vec![0], page: 0, offset: [0.0; 2] };
        assert_eq!(edit_features(&paste, &ink_at), [FormDesign].into_iter().collect());
        assert_eq!(edit_features(&Edit::MarkUntaggedArtifact { pages: Vec::new() }, &ink_at), [Accessibility].into_iter().collect());
        assert_eq!(edit_features(&Edit::RemoveBates, &ink_at), [EditContent].into_iter().collect());
        let ink = Edit::RenameInk { from: "A".into(), to: "B".into() };
        assert_eq!(edit_features(&ink, &ink_at), [EditContent].into_iter().collect());
        let on_ink = Edit::SetAnnotationPopup { page: 0, index: 0, rect: None, open: Some(true) };
        assert_eq!(edit_features(&on_ink, &ink_at), [Ink].into_iter().collect(), "a pop-up follows its comment");
        let paste = Edit::PasteComments { xfdf: String::new(), page: 0, offset: None };
        assert_eq!(edit_features(&paste, &ink_at), [Comments].into_iter().collect());
        let hairlines = Edit::FixHairlines { pages: vec![0], settings: pdfcraft_engine::Hairlines::default() };
        assert_eq!(edit_features(&hairlines, &ink_at), [EditContent].into_iter().collect());
        // A picture for the exact image field clicked fills the form, as SetFieldImage does.
        let object = pdfcraft_cos::ObjRef { num: 4, generation: 0 };
        let picture = Edit::SetFieldImageTarget { name: "photo".into(), object, image: std::sync::Arc::new(Vec::new()) };
        assert_eq!(edit_features(&picture, &ink_at), [FormFill].into_iter().collect());
    }

    #[test]
    fn pasted_xfdf_comments_need_their_kinds() {
        let xfdf = r#"<?xml version="1.0"?><xfdf xmlns="http://ns.adobe.com/xfdf/"><annots><square page="0" rect="0,0,10,10" name="a"/><text page="0" rect="0,0,10,10" name="b" inreplyto="a"/><ink page="0" rect="0,0,1,1" name="c"/></annots></xfdf>"#;
        let set = xfdf_features(xfdf).expect("reads");
        assert!(set.contains(Shapes) && set.contains(Ink) && set.contains(Comments), "the square, the ink and the reply");
        assert!(!set.contains(Markup) && !set.contains(Redaction));
        // A "reply" whose comment isn't pasted with it stands alone, as its own kind.
        let lone = r#"<xfdf xmlns="http://ns.adobe.com/xfdf/"><annots><square page="0" rect="0,0,10,10" name="s" inreplyto="gone"/></annots></xfdf>"#;
        assert!(xfdf_features(lone).expect("reads").contains(Shapes));
        // PdfCraft's standard stamps are stamps; its check mark is a Fill & Sign item.
        let stamp =
            |icon: &str| xfdf_features(&format!(r#"<xfdf><annots><stamp page="0" rect="0,0,10,10" icon="{icon}"/></annots></xfdf>"#)).expect("reads");
        assert!(stamp("PCVoid").contains(Stamps) && !stamp("PCVoid").contains(FillSign));
        assert!(stamp("PCCheck").contains(FillSign) && !stamp("PCCheck").contains(Stamps));
        let keyed = r#"<xfdf xmlns:pdfcraft="https://github.com/storytold/pdfcraft#xfdf"><annots><freetext page="0" rect="0,0,10,10" pdfcraft:keys="&lt;&lt; /PCFillSign  true &gt;&gt;"/></annots></xfdf>"#;
        assert!(xfdf_features(keyed).expect("reads").contains(FillSign), "PdfCraft's keys, however spaced");
        let ink = r#"<xfdf><annots><ink page="0" rect="0,0,10,10" subject=" Signature "/></annots></xfdf>"#;
        assert!(xfdf_features(ink).expect("reads").contains(FillSign), "the subject trimmed, as it is read back");
        // Another kind that carries PdfCraft's Fill & Sign key still needs its own kind's feature.
        let marked = r#"<xfdf xmlns:pdfcraft="https://github.com/storytold/pdfcraft#xfdf"><annots><redact page="0" rect="0,0,10,10" pdfcraft:keys="&lt;&lt; /PCFillSign true &gt;&gt;"/></annots></xfdf>"#;
        assert!(xfdf_features(marked).expect("reads").contains(Redaction));
        assert_eq!(xfdf_features("<notxfdf/>"), None);
        assert_eq!(xfdf_features("not xml"), None);
        // PdfCraft's namespace under any prefix, declared on the root, on annots or on the
        // comment itself; a `keys` in another namespace is not PdfCraft's.
        let keys_in = |root: &str, annots: &str, own: &str, prefix: &str| {
            xfdf_features(&format!(
                r#"<xfdf {root}><annots {annots}><freetext page="0" rect="0,0,10,10" {own} {prefix}:keys="&lt;&lt; /PCFillSign true &gt;&gt;"/></annots></xfdf>"#
            ))
            .expect("reads")
        };
        let ns = |prefix: &str| format!(r#"xmlns:{prefix}="https://github.com/storytold/pdfcraft#xfdf""#);
        assert!(keys_in("", &ns("pc"), "", "pc").contains(FillSign), "declared on annots");
        assert!(keys_in("", "", &ns("own"), "own").contains(FillSign), "declared on the comment");
        assert!(!keys_in(r#"xmlns:other="urn:other""#, "", "", "other").contains(FillSign), "another namespace");
        // A document type is refused, as pdfcraft-xfdf refuses it: nothing is pasted.
        assert_eq!(xfdf_features(r#"<!DOCTYPE xfdf><xfdf><annots><square page="0" rect="0,0,1,1"/></annots></xfdf>"#), None);
        // The fork's list of kinds is pdfcraft-xfdf's: of the kinds of annotation PDF 2.0 names, pdfcraft-xfdf reads a
        // comment of each kind the fork lists and of no other, and the fork reads each as the kind its tag names. 3D is
        // left out, as an XML name can't start with a digit.
        let kinds = [
            "Text Link FreeText Line Square Circle Polygon PolyLine Highlight Underline Squiggly StrikeOut Caret Stamp Ink Popup",
            "FileAttachment Sound Movie Screen Widget PrinterMark TrapNet Watermark Redact Projection RichMedia",
        ];
        let read = |tag: &str| pdfcraft_engine::comment_count(&format!(r#"<xfdf><annots><{tag} page="0" rect="0,0,10,10"/></annots></xfdf>"#)) == 1;
        for kind in kinds.into_iter().flat_map(str::split_whitespace) {
            let tag = kind.to_ascii_lowercase();
            let listed = XFDF_SUBTYPES.iter().find(|(t, _)| *t == tag).map(|(_, s)| *s);
            assert_eq!(listed.is_some(), read(&tag), "<{tag}>: the fork lists it exactly when pdfcraft-xfdf reads it");
            assert!(listed.is_none_or(|s| s == kind), "<{tag}> reads as {kind}");
        }
        assert!(XFDF_SUBTYPES.iter().all(|&(tag, _)| read(tag)), "pdfcraft-xfdf reads every kind the fork lists");
    }

    #[test]
    fn edits_follow_their_target() {
        let only = |f: Feature| move |g: Feature| g == f;
        let shape_at = |_: usize, _: usize| Some(Shapes);
        let delete = Edit::DeleteAnnotation { page: 0, index: 0 };
        assert!(edit_allowed(&delete, &only(Shapes), &shape_at));
        assert!(!edit_allowed(&delete, &only(Comments), &shape_at));
        let batch = Edit::Batch { label: String::new(), edits: vec![delete.clone(), Edit::DeletePages { pages: vec![0] }] };
        assert!(!edit_allowed(&batch, &only(Shapes), &shape_at), "a batch needs every part allowed");
    }
}
