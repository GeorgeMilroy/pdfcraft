//! The product identity the interface shows: name, mark and wordmarks, accent colour, About text and
//! the settings key. [`Brand::default`] is PdfCraft as it ships; an app embedding this crate under
//! another name (a white-label build) calls [`set`] once, before the first frame.
//!
//! ArtCraft's marks (docs/brand/) are Storyteller's trademarks: a modified build that is
//! distributed must replace them, which a custom [`Brand`] does without editing this crate. The
//! default brand draws them from the SVGs in `docs/brand/` exactly as shipped (AGENTS.md §1.2: the
//! logos are used unmodified). Every picture comes from the framework's SVG source, which bounds the
//! decode and draws nothing for bytes it cannot read.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use craft::theme::{ColorToken, ModePins, Rgba, ThemeDef, ThemeId};
use craft::ui::contract::Show as _;
use craft::ui::display::{Picture, PictureSize};

/// The name pdfcraft's strings use. Under a custom brand, [`rebrand`] puts the brand's name in its place in the
/// interface's translated strings; messages that are not translated keep it.
pub const DEFAULT_APP_NAME: &str = "PdfCraft";

/// Distinct rebranded strings kept for the life of the app (each is leaked once, see
/// [`rebrand`]). The interface has a few dozen; the cap only guards against a runaway caller.
const MAX_INTERNED: usize = 2048;

/// The id of the library theme that carries a brand's accent ([`accent_theme`]): no built-in has it.
const ACCENT_THEME_ID: &str = "pdfcraft.brand";

/// A picture the interface draws: an SVG, drawn the way the framework draws its own assets, and the
/// name a screen reader gives it.
#[derive(Clone)]
pub struct BrandImage {
    /// The SVG source.
    pub svg: &'static [u8],
    /// The picture's accessible name.
    pub alt: String,
}

impl BrandImage {
    /// The picture `svg` draws, named `alt`.
    pub fn svg(svg: &'static [u8], alt: impl Into<String>) -> Self {
        Self { svg, alt: alt.into() }
    }
}

impl std::fmt::Debug for BrandImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BrandImage").field("len", &self.svg.len()).field("alt", &self.alt).finish()
    }
}

/// How the app names and presents itself.
#[derive(Clone, Debug)]
pub struct Brand {
    /// Shown in the window title, the About dialog and every translated message that names the app.
    pub app_name: String,
    /// Version shown in About; `None` shows PdfCraft's version.
    pub version: Option<String>,
    /// Wordmark on light and dark backgrounds (About's "Part of" line); with neither, the line is
    /// hidden, and one alone is used in both modes.
    pub logo_light: Option<BrandImage>,
    pub logo_dark: Option<BrandImage>,
    /// Square mark (About, Home); `None` draws nothing.
    pub mark: Option<BrandImage>,
    /// Accent colour for the light and the dark theme; `None` keeps the theme's blue.
    pub accent: Option<(egui::Color32, egui::Color32)>,
    /// About's description; `None` keeps PdfCraft's.
    pub about_text: Option<String>,
    /// A link under the About text; `None` shows none.
    pub about_url: Option<String>,
    /// Whether the community links (Discord, web page, GitHub, website) appear: in Help, About,
    /// Home and the title bar.
    pub community_links: bool,
    /// free-pdf-sdk: whether About shows PdfCraft's project credits (the Contributors and Models tabs). Off, About
    /// shows its own tab alone (crate::dialogs::about::BrandAbout).
    pub credits: bool,
    /// The name the settings are stored under: on the web, the browser storage's folder; natively,
    /// a folder of that name inside PdfCraft's data folder when it differs from PdfCraft's own.
    pub storage_key: String,
}

impl Default for Brand {
    fn default() -> Self {
        let (logo_light, logo_dark, mark) = default_marks();
        Self {
            app_name: DEFAULT_APP_NAME.to_owned(),
            version: None,
            logo_light,
            logo_dark,
            mark,
            accent: None,
            about_text: None,
            about_url: None,
            community_links: true,
            credits: true,
            storage_key: "pdfcraft".to_owned(),
        }
    }
}

/// The ArtCraft wordmark (light, dark) and mark, when the `artcraft-marks` feature is on.
#[cfg(feature = "artcraft-marks")]
fn default_marks() -> (Option<BrandImage>, Option<BrandImage>, Option<BrandImage>) {
    (
        Some(BrandImage::svg(include_bytes!("../../../docs/brand/artcraft-logo.svg"), "ArtCraft")),
        Some(BrandImage::svg(include_bytes!("../../../docs/brand/artcraft-logo-white.svg"), "ArtCraft")),
        Some(BrandImage::svg(include_bytes!("../../../docs/brand/artcraft-mark.svg"), "ArtCraft")),
    )
}

/// Without the `artcraft-marks` feature the default brand has no images.
#[cfg(not(feature = "artcraft-marks"))]
fn default_marks() -> (Option<BrandImage>, Option<BrandImage>, Option<BrandImage>) {
    (None, None, None)
}

impl Brand {
    /// Whether strings naming PdfCraft are rewritten with [`Brand::app_name`].
    fn renames(&self) -> bool {
        self.app_name != DEFAULT_APP_NAME
    }

    /// The window title for a document (or for none).
    pub fn window_title(&self, document: Option<&str>) -> String {
        match document {
            Some(name) => format!("{name} — {}", self.app_name),
            None => self.app_name.clone(),
        }
    }

    /// `s` with "PdfCraft" replaced by the app name (a new string), or `None` when unchanged.
    pub fn renamed(&self, s: &str) -> Option<String> {
        (self.renames() && s.contains(DEFAULT_APP_NAME)).then(|| s.replace(DEFAULT_APP_NAME, &self.app_name))
    }
}

static BRAND: RwLock<Option<Arc<Brand>>> = RwLock::new(None);
static INTERNED: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);

/// Use `brand` from now on (call before the first frame; later calls apply on the next frame).
pub fn set(brand: Brand) {
    let mut slot = BRAND.write().unwrap_or_else(PoisonError::into_inner);
    *slot = Some(Arc::new(brand));
    // Strings rebranded under the previous name no longer apply.
    if let Ok(mut interned) = INTERNED.lock() {
        *interned = None;
    }
}

/// The brand in use: the one given to [`set`], or [`Brand::default`].
pub fn current() -> Arc<Brand> {
    let slot = BRAND.read().unwrap_or_else(PoisonError::into_inner);
    match slot.as_ref() {
        Some(b) => Arc::clone(b),
        None => Arc::new(Brand::default()),
    }
}

/// free-pdf-sdk: whether the brand in use is a white-label one, which keeps ArtCraft's name out of the interface
/// (docs/brand/LICENSE-brand.txt): it names the app otherwise, or it leaves out the community links, which name ArtCraft.
/// The default brand does neither.
pub(crate) fn white_label() -> bool {
    let brand = current();
    brand.renames() || !brand.community_links
}

/// `s` as the current brand shows it. With the default brand, or when `s` doesn't name PdfCraft,
/// this is `s` itself. Otherwise it is the renamed string, kept for the rest of the app's life
/// so it can be borrowed like a catalog entry (bounded by [`MAX_INTERNED`]; past it, `s`).
pub fn rebrand(s: &str) -> &str {
    if !s.contains(DEFAULT_APP_NAME) {
        return s;
    }
    let brand = current();
    let Some(renamed) = brand.renamed(s) else { return s };
    let Ok(mut guard) = INTERNED.lock() else { return s };
    let map = guard.get_or_insert_with(HashMap::new);
    if let Some(&hit) = map.get(s) {
        return hit;
    }
    if map.len() >= MAX_INTERNED {
        return s;
    }
    let leaked: &'static str = Box::leak(renamed.into_boxed_str());
    map.insert(s.to_owned(), leaked);
    leaked
}

/// The brand's square mark at `size` (by default the ArtCraft mark); nothing when it has none.
pub(crate) fn mark(ui: &mut egui::Ui, size: PictureSize) {
    if let Some(mark) = current().mark.as_ref() {
        let _ = Picture::svg(mark.alt.clone(), mark.svg).extent(size).show(ui);
    }
}

/// The tokens a theme derives from its accent seed that a theme may also pin to its own accent
/// (graphite pins its blue on them): a brand accent derives them again from the brand's colour.
fn accent_hued(token: ColorToken) -> bool {
    token.path().starts_with("accent.")
        || matches!(token, ColorToken::LineFocus | ColorToken::StateSelected | ColorToken::StateSelectedHover | ColorToken::TextOnAccent)
}

/// Removes the accent-hued pins of both modes, so they derive from the accent seed.
fn unpin_accent(pins: &mut ModePins) {
    for mode in [&mut pins.light, &mut pins.dark] {
        mode.colors.retain(|&token, _| !accent_hued(token));
        mode.refs.retain(|&token, _| !accent_hued(token));
    }
}

/// `base` with `light` and `dark` as its accent: the accent seed of each mode, the accent solid
/// pinned to that colour exactly, and the rest of the accent's tokens derived from it.
fn accented(base: &ThemeDef, (light, dark): (egui::Color32, egui::Color32)) -> Option<ThemeDef> {
    let rgb = |c: egui::Color32| Rgba::rgb(c.r(), c.g(), c.b());
    let mut def = base.clone();
    def.id = ThemeId::parse(ACCENT_THEME_ID).ok()?;
    def.mode_seeds.light.accent = Some(rgb(light));
    def.mode_seeds.dark.accent = Some(rgb(dark));
    unpin_accent(&mut def.pins);
    unpin_accent(&mut def.high_contrast);
    for app in def.apps.values_mut() {
        unpin_accent(&mut app.pins);
        unpin_accent(&mut app.high_contrast);
    }
    def.pins.light.colors.insert(ColorToken::AccentSolid, rgb(light));
    def.pins.dark.colors.insert(ColorToken::AccentSolid, rgb(dark));
    Some(def)
}

/// The accented theme last made, with the base and the accent it was made from.
type AccentCache = Option<(ThemeId, (egui::Color32, egui::Color32), Arc<ThemeDef>)>;
static ACCENT_THEME: Mutex<AccentCache> = Mutex::new(None);

/// The library theme that is the built-in `base` in the brand's accent, or `None` when the brand
/// keeps the theme's own (the default) or `base` is not a built-in. Made once per accent.
pub(crate) fn accent_theme(base: &ThemeId) -> Option<Arc<ThemeDef>> {
    let accent = current().accent?;
    let mut slot = ACCENT_THEME.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((id, key, def)) = slot.as_ref()
        && id == base
        && *key == accent
    {
        return Some(Arc::clone(def));
    }
    let def = Arc::new(accented(craft::theme::builtins().iter().find(|t| t.id == *base)?, accent)?);
    *slot = Some((base.clone(), accent, Arc::clone(&def)));
    Some(def)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom() -> Brand {
        Brand { app_name: "Acme PDF".into(), logo_light: None, logo_dark: None, mark: None, community_links: false, ..Brand::default() }
    }

    #[test]
    fn the_default_brand_is_pdfcraft_and_renames_nothing() {
        let b = Brand::default();
        assert_eq!(b.app_name, "PdfCraft");
        assert_eq!(b.storage_key, "pdfcraft");
        assert!(b.community_links);
        assert!(b.accent.is_none());
        assert_eq!(b.logo_light.is_some() && b.logo_dark.is_some() && b.mark.is_some(), cfg!(feature = "artcraft-marks"));
        assert_eq!(b.renamed("Welcome to PdfCraft"), None);
        assert_eq!(b.window_title(Some("a.pdf")), "a.pdf — PdfCraft");
        assert_eq!(b.window_title(None), "PdfCraft");
    }

    #[test]
    fn a_custom_brand_renames_every_mention() {
        let b = custom();
        assert_eq!(b.renamed("Welcome to PdfCraft").as_deref(), Some("Welcome to Acme PDF"));
        assert_eq!(b.renamed("PdfCraft {v} is available. PdfCraft").as_deref(), Some("Acme PDF {v} is available. Acme PDF"));
        assert_eq!(b.renamed("Open a file"), None);
        assert_eq!(b.window_title(Some("a.pdf")), "a.pdf — Acme PDF");
    }

    #[test]
    fn rebrand_leaves_strings_without_the_name_alone() {
        // No brand is set in tests (it is process-wide), so this is the default path.
        let s = "Open a file";
        assert!(std::ptr::eq(rebrand(s), s));
        let named = "Welcome to PdfCraft";
        assert_eq!(rebrand(named), named);
    }

    #[test]
    fn the_default_brand_keeps_the_theme() {
        let graphite = ThemeId::parse("craft.graphite").ok();
        assert!(graphite.is_some_and(|id| accent_theme(&id).is_none()));
    }

    #[test]
    fn an_accent_recolours_every_accent_token_of_the_theme() {
        let (light, dark) = (egui::Color32::from_rgb(0xc0, 0x10, 0x60), egui::Color32::from_rgb(0xf0, 0x60, 0xa0));
        let graphite = craft::theme::builtins().iter().find(|t| t.id.as_str() == "craft.graphite");
        let def = graphite.and_then(|g| accented(g, (light, dark))).expect("graphite is a built-in theme");
        assert_eq!(def.id.as_str(), ACCENT_THEME_ID);
        assert!(!def.id.is_builtin());
        assert_eq!(def.seeds_for(craft::theme::Mode::Light).accent, Rgba::rgb(0xc0, 0x10, 0x60));
        assert_eq!(def.seeds_for(craft::theme::Mode::Dark).accent, Rgba::rgb(0xf0, 0x60, 0xa0));
        assert_eq!(def.pins.light.get(ColorToken::AccentSolid), Some(Rgba::rgb(0xc0, 0x10, 0x60)));
        assert_eq!(def.pins.dark.get(ColorToken::AccentSolid), Some(Rgba::rgb(0xf0, 0x60, 0xa0)));
        // Graphite's own blue is pinned nowhere else: not on the theme, not on PdfCraft's overrides.
        let layers = [&def.pins, &def.high_contrast].into_iter().chain(def.apps.values().flat_map(|a| [&a.pins, &a.high_contrast]));
        for layer in layers {
            for pins in [&layer.light, &layer.dark] {
                let others = pins.colors.keys().chain(pins.refs.keys()).filter(|&&t| t != ColorToken::AccentSolid);
                assert!(others.copied().all(|t| !accent_hued(t)));
            }
        }
        assert!(def.apps.values().all(|a| a.pins.light.get(ColorToken::AccentSolid).is_none()));
    }
}
