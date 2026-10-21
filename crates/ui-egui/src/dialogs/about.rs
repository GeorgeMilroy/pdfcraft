//! Help ▸ About: the framework's hosted About dialog over the app's info and the baked credits.

use craft::behavior::IconId;
use craft::ui::patterns::form_dialogs::{AboutImage, AboutInfo, AboutLink, AboutTab, HostedAbout};

use crate::PdfCraftApp;

/// What the About tab shows: the brand's name, version, blurb, mark and wordmark (PdfCraft's and the ArtCraft brand
/// by default, drawn unmodified, AGENTS.md §1.2), its link, and the community links unless the brand leaves them out
/// (crate::brand). free-pdf-sdk: a community link shows when `allows` its `help.*` command (the profile's).
fn info(allows: &dyn Fn(&str) -> bool) -> AboutInfo {
    let brand = crate::brand::current();
    let blurb = match &brand.about_text {
        Some(text) => text.clone(),
        None => tl!("A clean-room, open-source PDF application written in Rust. MIT OR Apache-2.0.").to_owned(),
    };
    let version = brand.version.clone().unwrap_or_else(pdfcraft_engine::build_info::version);
    let mut info = AboutInfo::new(brand.app_name.clone(), blurb, version)
        .built_with("Rendering: hayro (bootstrap) · UI: egui · Icons: Lucide (ISC) · Fonts: Inter, JetBrains Mono, Dancing Script (OFL)");
    if let Some(mark) = &brand.mark {
        info = info.mark(AboutImage::svg(mark.alt.clone(), mark.svg));
    }
    // The wordmark for a light theme, and the one a dark theme shows in its place; one alone serves both.
    let logo = match (&brand.logo_light, &brand.logo_dark) {
        (Some(light), Some(dark)) => Some(AboutImage::svg(light.alt.clone(), light.svg).dark(dark.svg)),
        (Some(one), None) | (None, Some(one)) => Some(AboutImage::svg(one.alt.clone(), one.svg)),
        (None, None) => None,
    };
    if let Some(logo) = logo {
        info = info.part_of(logo);
    }
    let own = brand.about_url.iter().map(|url| AboutLink::new(url.clone(), url.clone()));
    let community = pdfcraft_engine::links::LINKS.iter().enumerate().filter(|(_, l)| brand.community_links && allows(l.command)).map(|(i, l)| {
        let label = if i == 0 { tl!("Join our Discord") } else { tl!(l.label) };
        AboutLink::new(label.to_string(), l.url).icon(IconId::new(l.icon))
    });
    info.links(own.chain(community))
}

impl PdfCraftApp {
    /// Opens the About window on `tab` (Help ▸ About, `help.about`).
    pub(crate) fn open_about(&mut self, tab: AboutTab) {
        let info = info(&|id| self.profile.allows_id(id));
        crate::dialogs::host::open(self, HostedAbout::new(info, crate::credits_data::credits()).tab(tab));
    }

    /// Opens the link the user activated in the About window, the way the `help.*` link commands do.
    pub(crate) fn about_pass(&mut self, _ctx: &egui::Context) {
        let Some(url) = self.dialogs.get_mut::<HostedAbout>().and_then(HostedAbout::take_link) else {
            return;
        };
        // free-pdf-sdk: a community link runs as its `help.*` command would, so the profile has its say.
        if pdfcraft_engine::links::LINKS.iter().any(|l| l.url == url && !self.profile.allows_id(l.command)) {
            return;
        }
        self.open_url(&url);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn about_community_links_keep_their_icons_and_destinations() {
        let info = super::info(&|_| true);
        assert_eq!(info.links.len(), pdfcraft_engine::links::LINKS.len());
        for (shown, expected) in info.links.iter().zip(pdfcraft_engine::links::LINKS) {
            assert_eq!(shown.url, expected.url);
            assert_eq!(shown.icon, Some(craft::behavior::IconId::new(expected.icon)));
        }
    }
}
