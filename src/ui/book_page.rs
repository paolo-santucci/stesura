//! Assembly of the page of one open book.
//!
//! [`build`] creates the widgets [`BookEditor::open`](super::book_editor::BookEditor::open)
//! needs and none of its behaviour: the manuscript view with the tag table of
//! [`format_tags`](super::format_tags), the two panes, the save banner, the
//! project page that composes them and the chapter heads. What the pane rows,
//! the banner buttons and the toasts do is decided by the caller, which owns the
//! workspace; the page only receives the closures.
//!
//! The page stylesheet is not loaded here: [`ManuscriptView`] installs the single
//! provider of [`page_theme`](super::page_theme) when it is constructed.

use std::rc::Rc;

use gtk::prelude::*;

use super::book_editor::Page;
use super::book_pane::{BookPane, Callbacks};
use super::chapter_heads::ChapterHeads;
use super::format_tags::{build_tag_table, TagMetrics};
use super::hosts::aid_host::AidHost;
use super::hosts::offer_host::OfferHost;
use super::hosts::page_host::PageHost;
use super::hosts::status_host::StatusHost;
use super::hosts::BookHosts;
use super::manuscript_view::ManuscriptView;
use super::margin_pane::MarginPane;
use super::page_area::PageArea;
use super::page_theme::PageTheme;
use super::project_window::ProjectPage;
use super::save_banner::{BannerAction, SaveBanner};

/// Builds the page widgets of one book, ready for `BookEditor::open`.
///
/// * `callbacks`: what the BOOK pane asks of its owner.
/// * `on_banner_action`: the banner buttons other than "Show Details".
/// * `toast`: shows one translated message to the author.
///
/// The book title of the header is set by the caller once the session knows it.
pub(super) fn build(
    callbacks: Callbacks,
    on_banner_action: impl Fn(BannerAction) + 'static,
    toast: Rc<dyn Fn(&str)>,
) -> (Page, ChapterHeads) {
    let theme = PageTheme::current();
    let view = ManuscriptView::new();
    // The name the keyboard smoke reports for the focus of the page.
    view.set_widget_name("editor");
    let tags = build_tag_table(&theme, TagMetrics::new(theme.body_px, 1.0));
    view.set_buffer(Some(&gtk::TextBuffer::new(Some(&tags))));

    let area = PageArea::new(&view);
    let book_pane = BookPane::new(callbacks);
    let margin_pane = MarginPane::new();
    let banner = SaveBanner::new(on_banner_action);
    let (project, _) = ProjectPage::new("", &book_pane, &margin_pane, &banner, &area);
    let shell = project.hosts().clone();
    // The shell owns the view and main-menu hosts, the panes own two more;
    // the book window sees them all through one handle.
    let hosts = BookHosts {
        views: shell.views,
        pages: PageHost::new(&area),
        margin: margin_pane.host().clone(),
        main_menu: shell.main_menu,
        row_menu: book_pane.row_menu_host().clone(),
        faces: OfferHost::new(),
        sections: OfferHost::new(),
        footnotes: OfferHost::new(),
        formats: OfferHost::new(),
        export_pages: OfferHost::new(),
        looks: OfferHost::new(),
        note_pages: OfferHost::new(),
        aids: AidHost::default(),
        status: StatusHost::default(),
    };
    let heads = ChapterHeads::new(view.upcast_ref::<gtk::TextView>(), &theme);
    let page = Page {
        project,
        view,
        area,
        book_pane,
        margin_pane,
        hosts,
        banner,
        toast,
    };
    (page, heads)
}
