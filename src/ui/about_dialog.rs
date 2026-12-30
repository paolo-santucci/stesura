//! The About dialog: what this version brings, who makes Stesura, how to support
//! it and under which licences it comes (UX-10). The release notes live here only, never in a pop-up.

use gettextrs::gettext;

/// The public pages of the project.
const HOMEPAGE: &str = "https://github.com/paolo-santucci/stesura";
const ISSUES: &str = "https://github.com/paolo-santucci/stesura/issues";

/// Where a reader can support the project with money. The AppStream metadata names the
/// same page.
const DONATIONS: &str = "https://ko-fi.com/paolosantucci";

/// The fonts that come with the application. Their licence texts are installed beside
/// that of Stesura.
const FONTS: &str = "Gelasio, Libre Baskerville, Source Serif 4, Jost*, Libre Bodoni, \
    Stesura Quattro (from iA Writer Quattro), IBM Plex Mono";
const TEX_GYRE: &str = "TeX Gyre Pagella, TeX Gyre Chorus";

/// The notes of this version, in the markup `AdwAboutDialog` reads.
fn release_notes() -> String {
    let news = [
        gettext("The page follows the light or dark style of the system, or the profile you choose: Paper, Night or Light."),
        gettext("Six body fonts and three styles of drop cap, on the pages, in the preview and in the PDF."),
        gettext("The page fills the whole screen with F11."),
    ];
    let items: String = news
        .iter()
        .map(|item| format!("<li>{}</li>", gtk::glib::markup_escape_text(item)))
        .collect();
    format!("<ul>{items}</ul>")
}

/// Builds the dialog.
pub(super) fn build() -> adw::AboutDialog {
    let dialog = adw::AboutDialog::builder()
        .application_name("Stesura")
        .application_icon(super::APP_ID)
        .developer_name("Paolo Santucci")
        .version(env!("CARGO_PKG_VERSION"))
        .comments(gettext("Write and organize books"))
        .website(HOMEPAGE)
        .issue_url(ISSUES)
        .copyright("© 2026 Paolo Santucci")
        .license_type(gtk::License::Gpl30Only)
        .release_notes(release_notes())
        .release_notes_version(env!("CARGO_PKG_VERSION"))
        .build();
    dialog.add_link(&gettext("_Donate on Ko-fi"), DONATIONS);
    dialog.add_legal_section(
        &gettext("Fonts"),
        None,
        gtk::License::Custom,
        Some(&format!(
            "{FONTS}\nSIL Open Font License 1.1\n\n{TEX_GYRE}\nGUST Font License"
        )),
    );
    dialog
}
