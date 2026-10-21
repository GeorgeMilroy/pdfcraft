//! Help ▸ About: the framework's hosted About dialog over the app's info and the baked credits.

use std::cell::RefCell;

use craft::behavior::IconId;
use craft::theme::{Mode, Variant};
use craft::ui::buttons::{Button, Link};
use craft::ui::contract::{Gap, Props as _, Show as _, ShowContainer as _, clicked};
use craft::ui::dialog::{Dialog, DialogId, DialogResult, DialogStack, FieldRefusal, StackDialog, dialog_id};
use craft::ui::display::{Picture, PictureSize, Shade, Text};
use craft::ui::layout::RowAlign;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::list::ThumbSize;
use craft::ui::patterns::form_dialogs::{AboutImage, AboutInfo, AboutLink, AboutTab, AboutWords, HostedAbout};
use craft::ui::runtime::env::{Env, Label};
use craft::ui::runtime::words::CommonWords;
use craft::ui::sections::{DialogRole, FooterButton};
use egui::Ui;
use serde_json::{Value, json};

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
    /// Opens the About window on `tab` (Help ▸ About, `help.about`). free-pdf-sdk: a brand without PdfCraft's project
    /// credits ([`crate::brand::Brand::credits`] off) gets its About tab alone ([`BrandAbout`]).
    pub(crate) fn open_about(&mut self, tab: AboutTab) {
        let info = info(&|id| self.profile.allows_id(id));
        if crate::brand::current().credits {
            crate::dialogs::host::open(self, HostedAbout::new(info, crate::credits_data::credits()).tab(tab));
        } else {
            crate::dialogs::host::open(self, BrandAbout::new(info));
        }
    }

    /// Opens the link the user activated in the About window, the way the `help.*` link commands do.
    pub(crate) fn about_pass(&mut self, _ctx: &egui::Context) {
        let link = match self.dialogs.get_mut::<HostedAbout>() {
            Some(about) => about.take_link(),
            None => self.dialogs.get_mut::<BrandAbout>().and_then(BrandAbout::take_link),
        };
        let Some(url) = link else {
            return;
        };
        // free-pdf-sdk: a community link runs as its `help.*` command would, so the profile has its say.
        if pdfcraft_engine::links::LINKS.iter().any(|l| l.url == url && !self.profile.allows_id(l.command)) {
            return;
        }
        self.open_url(&url);
    }
}

/// The key of the About dialog, craft's `HostedAbout`'s and [`BrandAbout`]'s alike.
const ABOUT_KEY: &str = "help.about";

/// free-pdf-sdk: Help ▸ About for a brand that leaves out PdfCraft's project credits ([`crate::brand::Brand::credits`]
/// off): the About tab alone, laid out as craft's centred About tab, with no tab strip. craft's `AboutDialog` always
/// shows the Contributors and Models tabs, so a brand without the credits gets this dialog instead.
pub(crate) struct BrandAbout {
    id: DialogId,
    info: AboutInfo,
    link: Option<String>,
}

impl BrandAbout {
    fn new(info: AboutInfo) -> Self {
        BrandAbout { id: dialog_id(ABOUT_KEY), info, link: None }
    }

    /// The URL of the link the user activated since the last call, once. The app opens it.
    pub(crate) fn take_link(&mut self) -> Option<String> {
        self.link.take()
    }
}

impl StackDialog for BrandAbout {
    type Result = ();

    fn confirm(&mut self, _: &egui::Context) -> Option<Self::Result> {
        Some(())
    }

    /// The About tab, the one there is, as craft's About names its tabs to automation.
    fn json_fields(&self) -> Option<Value> {
        Some(json!({ "tab": "about" }))
    }

    fn set_json_field(&mut self, _: &egui::Context, field: &str, value: Value) -> Result<(), String> {
        match (field, value.as_str()) {
            ("tab", Some("about")) => Ok(()),
            ("tab", _) => Err(FieldRefusal::Rejects(&value).message(field)),
            _ => Err(FieldRefusal::Unknown.message(field)),
        }
    }

    fn id(&self) -> DialogId {
        self.id
    }

    fn key(&self) -> Option<&str> {
        Some(ABOUT_KEY)
    }

    fn show(&mut self, ui: &mut Ui, _: &DialogStack) -> Option<DialogResult<()>> {
        let info = &self.info;
        let env = Env::of(ui);
        let words = env.words::<AboutWords>();
        let ok = env.words::<CommonWords>().ok.clone();
        let dark = env.view().mode() == Mode::Dark;
        let link = RefCell::new(None);
        let title = Label::from(words.title.fill(&[("app", info.app_name.as_str())]));
        let source = |image: &AboutImage| image.dark.filter(|_| dark).unwrap_or(image.svg);
        // As craft's About tab (AboutLayout::Centred): the mark centred above the blurb and version, the community
        // button and the link row centred, "Part of" with the suite's logo, the built-with line faint.
        let shown = Dialog::new(title).close_on_enter(true).buttons([FooterButton::new(ok, DialogRole::Accept)]).show(ui, |ui, _| {
            Stack::new().gap(Gap::Section).fill_width().show(ui, |ui, _| {
                if let Some(mark) = &info.mark {
                    Row::new().fill_width().align(RowAlign::Center).show(ui, |ui, _| {
                        Picture::svg(mark.label.clone(), source(mark)).extent(PictureSize::Thumb(ThumbSize::Small)).show(ui);
                    });
                }
                Stack::new().show(ui, |ui, _| {
                    Text::new(info.blurb.clone()).show(ui);
                    Text::new(words.version.fill(&[("version", info.version.as_str())])).show(ui);
                });
                if let Some(community) = &info.community {
                    Row::new().fill_width().align(RowAlign::Center).show(ui, |ui, _| {
                        if clicked(&Button::new(community.label.clone()).variant(Variant::PRIMARY).id_salt("community").show(ui)) {
                            *link.borrow_mut() = Some(community.url.clone());
                        }
                    });
                }
                if !info.links.is_empty() {
                    Row::new().fill_width().align(RowAlign::Center).show(ui, |ui, _| {
                        for (at, item) in info.links.iter().enumerate() {
                            // A dot sets apart two text links; a link with an icon is a button of its own.
                            if at > 0 && item.icon.is_none() && info.links.get(at - 1).is_some_and(|previous| previous.icon.is_none()) {
                                Text::new("·").shade(Shade::Faint).show(ui);
                            }
                            let activated = if let Some(icon) = &item.icon {
                                clicked(&Button::new(item.label.clone()).icon(icon.clone()).variant(Variant::GHOST).id_salt(("link", at)).show(ui))
                            } else {
                                clicked(&Link::new(item.label.clone()).id_salt(("link", at)).show(ui))
                            };
                            if activated {
                                *link.borrow_mut() = Some(item.url.clone());
                            }
                        }
                    });
                }
                if let Some(logo) = &info.part_of {
                    Row::new().fill_width().align(RowAlign::Center).show(ui, |ui, _| {
                        Text::new(words.part_of.clone()).shade(Shade::Muted).show(ui);
                        Picture::svg(logo.label.clone(), source(logo)).show(ui);
                    });
                }
                Text::new(info.built_with.clone()).shade(Shade::Faint).show(ui);
            });
        });
        if let Some(url) = link.into_inner() {
            self.link = Some(url);
        }
        shown.output.closed.map(|_| DialogResult::Ok(()))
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
