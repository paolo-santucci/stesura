//! Project window composition: header, panes and content (FR-45, FR-48, FR-52,
//! FR-56, FR-60).
//!
//! [`ProjectPage`] is an `AdwBreakpointBin` holding an `AdwToolbarView`: the
//! `AdwHeaderBar` on top, then two nested `AdwOverlaySplitView`s. The outer one
//! carries the BOOK pane at the start; the inner one carries the MARGIN pane at
//! the end (bible 6.1). The innermost content is the banner above an overlay of
//! the page scroller and the corner status labels.
//!
//! Where the corner labels go is the pure function [`layout`] of the window
//! width and of which panes are open. The widget side only applies it: the two
//! `adw::Breakpoint`s collapse the split views and flip the compact flag, and
//! [`ProjectPage::set_status`] and the pane notifications re-run the placement.
//! The page holds only cloned widget handles and one `Cell`; no `RefCell`.
//!
//! <!-- CANON GAP: bible 6.1 puts the view switcher in the header centre and a
//!      Back to Library button at the start; this milestone has one view and the
//!      window task owns navigation, so the centre shows the book title (single
//!      view) and the start holds only the BOOK toggle. -->
//! <!-- CANON GAP: bible 5 gives pane.width 260 px, remembered; the split views
//!      here use the 200 to 360 range with a width fraction, and remembering
//!      the width is not part of this task. -->
#![allow(dead_code)] // Wired by the book editor and window tasks of M6.

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;
use gtk::gio;

use super::book_pane::BookPane;
use super::corner_status::{placement, CornerText, Placement};
use super::margin_pane::MarginPane;
use super::save_banner::SaveBanner;

/// Width in sp below which both panes overlay the page (`breakpoint.narrow`).
const NARROW_BREAKPOINT_SP: u32 = 720;
/// Width in sp below which the corner status moves into the header subtitle
/// (`breakpoint.compact`). It mirrors the private constant of `corner_status`.
const COMPACT_BREAKPOINT_SP: u32 = 600;
/// Pane width range of bible 5, in sp.
const PANE_MIN_WIDTH_SP: f64 = 200.0;
const PANE_MAX_WIDTH_SP: f64 = 360.0;
/// Smallest window of bible 5: 360 sp wide.
const WINDOW_MIN_WIDTH_SP: i32 = 360;
const WINDOW_MIN_HEIGHT_SP: i32 = 294;
/// Distance of the desk labels from the window edge (bible 5 `space.unit` steps).
const DESK_LABEL_MARGIN: i32 = 12;

/// What the window shows at one width.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Layout {
    /// Both panes overlay the page instead of docking beside it.
    pub(super) panes_overlay: bool,
    /// Where the bottom-left label (chapter and position) is shown.
    pub(super) left: Placement,
    /// Where the bottom-right label (words and save state) is shown.
    pub(super) right: Placement,
}

/// Decides the layout of a window `width_sp` wide.
///
/// `book_open` and `margin_open` name the panes on the start and end side. The
/// placement rule itself lives in [`placement`]; this function adds the narrow
/// breakpoint, which is strict: exactly 720 sp still docks the panes.
pub(super) fn layout(width_sp: u32, book_open: bool, margin_open: bool) -> Layout {
    Layout {
        panes_overlay: width_sp < NARROW_BREAKPOINT_SP,
        left: placement(width_sp, book_open),
        right: placement(width_sp, margin_open),
    }
}

/// The condition "narrower than `below_sp`": libadwaita's `max-width` is
/// inclusive, so the bound is one sp lower.
fn narrower_than(below_sp: u32) -> adw::BreakpointCondition {
    adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        f64::from(below_sp - 1),
        adw::LengthUnit::Sp,
    )
}

/// What a test or smoke can read from a built window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Observed {
    /// The BOOK split view overlays the page.
    pub(super) book_collapsed: bool,
    /// The MARGIN split view overlays the page.
    pub(super) margin_collapsed: bool,
    /// The corner status is in the header subtitle.
    pub(super) status_in_subtitle: bool,
}

/// One corner label on the desk and its twin in the footer of the pane on the
/// same side. Cloning shares the widgets.
#[derive(Clone)]
struct Corner {
    desk: gtk::Label,
    footer: gtk::Box,
    footer_label: gtk::Label,
}

impl Corner {
    fn new(halign: gtk::Align) -> Self {
        let desk = gtk::Label::builder()
            .halign(halign)
            .valign(gtk::Align::End)
            .margin_start(DESK_LABEL_MARGIN)
            .margin_end(DESK_LABEL_MARGIN)
            .margin_bottom(DESK_LABEL_MARGIN)
            .build();
        desk.add_css_class("numeric");
        desk.add_css_class("caption");
        // F6 lands on whichever of the two labels is on screen (FR-49). GtkLabel only
        // takes the keyboard focus when it is selectable.
        desk.set_focusable(true);
        desk.set_selectable(true);
        // The colour of the desk text token, defined under `.page-surface`.
        desk.add_css_class("page-muted");

        let footer_label = gtk::Label::builder()
            .xalign(0.0)
            .margin_start(DESK_LABEL_MARGIN)
            .margin_end(DESK_LABEL_MARGIN)
            .margin_top(6)
            .margin_bottom(6)
            .wrap(true)
            .build();
        footer_label.add_css_class("numeric");
        footer_label.add_css_class("caption");
        footer_label.set_focusable(true);
        footer_label.set_selectable(true);
        let footer = gtk::Box::new(gtk::Orientation::Vertical, 0);
        footer.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        footer.append(&footer_label);
        footer.set_visible(false);
        Corner {
            desk,
            footer,
            footer_label,
        }
    }

    /// Shows the label where `at` says; the others stay hidden.
    fn show_at(&self, at: Placement) {
        self.desk.set_visible(at == Placement::Desk);
        self.footer.set_visible(at == Placement::PaneFooter);
    }
}

/// The project window content. Cloning shares the same widgets.
#[derive(Clone)]
pub(super) struct ProjectPage {
    root: adw::BreakpointBin,
    title: adw::WindowTitle,
    book_split: adw::OverlaySplitView,
    margin_split: adw::OverlaySplitView,
    scroller: gtk::ScrolledWindow,
    header: adw::HeaderBar,
    left: Corner,
    right: Corner,
    /// True while `breakpoint.compact` applies.
    compact: Rc<Cell<bool>>,
    format_section: gio::Menu,
    chapter_section: gio::Menu,
}

impl ProjectPage {
    /// Builds the window content around the panes, the banner and the page.
    ///
    /// * `book_title`: shown in the header centre (single view).
    /// * `page`: the manuscript view; it is wrapped in the page scroller.
    ///
    /// The BOOK pane starts open and the MARGIN pane closed.
    pub(super) fn new(
        book_title: &str,
        book: &BookPane,
        margin: &MarginPane,
        banner: &SaveBanner,
        page: &impl IsA<gtk::Widget>,
    ) -> Self {
        let left = Corner::new(gtk::Align::Start);
        let right = Corner::new(gtk::Align::End);

        let scroller = gtk::ScrolledWindow::builder()
            .child(page)
            .hexpand(true)
            .vexpand(true)
            .build();
        // The overlay carries the desk token scope the corner labels read.
        let desk = gtk::Overlay::new();
        desk.add_css_class("page-surface");
        desk.set_child(Some(&scroller));
        desk.add_overlay(&left.desk);
        desk.add_overlay(&right.desk);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
        content.append(banner.widget());
        content.append(&desk);

        let margin_sidebar = gtk::Box::new(gtk::Orientation::Vertical, 0);
        margin.widget().set_vexpand(true);
        margin_sidebar.append(margin.widget());
        margin_sidebar.append(&right.footer);
        let book_sidebar = gtk::Box::new(gtk::Orientation::Vertical, 0);
        book.widget().set_vexpand(true);
        book_sidebar.append(book.widget());
        book_sidebar.append(&left.footer);

        let margin_split = adw::OverlaySplitView::builder()
            .sidebar_position(gtk::PackType::End)
            .sidebar(&margin_sidebar)
            .content(&content)
            .show_sidebar(false)
            .min_sidebar_width(PANE_MIN_WIDTH_SP)
            .max_sidebar_width(PANE_MAX_WIDTH_SP)
            .build();
        let book_split = adw::OverlaySplitView::builder()
            .sidebar(&book_sidebar)
            .content(&margin_split)
            .min_sidebar_width(PANE_MIN_WIDTH_SP)
            .max_sidebar_width(PANE_MAX_WIDTH_SP)
            .build();

        let title = adw::WindowTitle::builder().title(book_title).build();
        let book_toggle = pane_toggle(
            "sidebar-show-symbolic",
            &gettext("Show or hide the Book pane"),
        );
        let margin_toggle = pane_toggle(
            "sidebar-show-right-symbolic",
            &gettext("Show or hide the Margin pane"),
        );
        book_split
            .bind_property("show-sidebar", &book_toggle, "active")
            .bidirectional()
            .sync_create()
            .build();
        margin_split
            .bind_property("show-sidebar", &margin_toggle, "active")
            .bidirectional()
            .sync_create()
            .build();

        let format_section = gio::Menu::new();
        let chapter_section = gio::Menu::new();
        let primary = gio::Menu::new();
        primary.append_section(Some(&gettext("Format")), &format_section);
        primary.append_section(Some(&gettext("Chapter")), &chapter_section);
        let menu_button = gtk::MenuButton::builder()
            .icon_name("open-menu-symbolic")
            .menu_model(&primary)
            .primary(true)
            .tooltip_text(gettext("Main menu"))
            .build();
        menu_button.update_property(&[gtk::accessible::Property::Label(&gettext("Main menu"))]);

        let header = adw::HeaderBar::new();
        header.pack_start(&book_toggle);
        header.pack_end(&menu_button);
        header.pack_end(&margin_toggle);
        header.set_title_widget(Some(&title));

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        toolbar.set_content(Some(&book_split));

        let root = adw::BreakpointBin::builder()
            .width_request(WINDOW_MIN_WIDTH_SP)
            .height_request(WINDOW_MIN_HEIGHT_SP)
            .child(&toolbar)
            .build();

        let page = ProjectPage {
            root,
            title,
            book_split,
            margin_split,
            scroller,
            header,
            left,
            right,
            compact: Rc::new(Cell::new(false)),
            format_section,
            chapter_section,
        };
        page.connect_breakpoints();
        for split in [&page.book_split, &page.margin_split] {
            split.connect_show_sidebar_notify({
                let page = page.clone();
                move |_| page.place_status()
            });
        }
        page.place_status();
        page
    }

    /// Installs `breakpoint.narrow` and `breakpoint.compact`.
    ///
    /// Only the last matching breakpoint applies, so the compact one repeats
    /// the pane setters of the narrow one: below 600 sp the panes must still
    /// overlay the page.
    fn connect_breakpoints(&self) {
        // Below narrow, both panes overlay the page and start closed so that an
        // overlay never covers the text on its own. The setters are undone
        // when the window grows past the breakpoint.
        let pane_setters = [
            (&self.book_split, "collapsed", true),
            (&self.book_split, "show-sidebar", false),
            (&self.margin_split, "collapsed", true),
            (&self.margin_split, "show-sidebar", false),
        ];
        let narrow = adw::Breakpoint::new(narrower_than(NARROW_BREAKPOINT_SP));
        narrow.add_setters(&pane_setters);
        self.root.add_breakpoint(narrow);

        let compact = adw::Breakpoint::new(narrower_than(COMPACT_BREAKPOINT_SP));
        compact.add_setters(&pane_setters);
        compact.connect_apply({
            let page = self.clone();
            move |_| {
                page.compact.set(true);
                page.place_status();
            }
        });
        compact.connect_unapply({
            let page = self.clone();
            move |_| {
                page.compact.set(false);
                page.place_status();
            }
        });
        self.root.add_breakpoint(compact);
    }

    /// Applies [`layout`] to the corner labels and the header subtitle.
    fn place_status(&self) {
        // The breakpoint reports a side of 600 sp, not a width, so the decision
        // is taken at the nearest width on that side.
        let width_sp = if self.compact.get() {
            COMPACT_BREAKPOINT_SP - 1
        } else {
            COMPACT_BREAKPOINT_SP
        };
        let decided = layout(
            width_sp,
            self.book_split.shows_sidebar(),
            self.margin_split.shows_sidebar(),
        );
        self.left.show_at(decided.left);
        self.right.show_at(decided.right);
        if self.compact.get() {
            let both = CornerText {
                left: self.left.desk.label().to_string(),
                right: self.right.desk.label().to_string(),
            };
            self.title.set_subtitle(&both.subtitle());
        } else {
            self.title.set_subtitle("");
        }
    }

    /// The widget to put in the window.
    pub(super) fn widget(&self) -> &adw::BreakpointBin {
        &self.root
    }

    /// The page scroller, for the code that reads or moves the viewport.
    pub(super) fn scroller(&self) -> &gtk::ScrolledWindow {
        &self.scroller
    }

    /// The header bar, for the window composition: it packs the Back to Library
    /// button at the start and hands the bar to the dimmed periphery.
    pub(super) fn header(&self) -> &adw::HeaderBar {
        &self.header
    }

    /// The corner status label of the desk, the widget F6 can land on.
    pub(super) fn corner_status(&self) -> &gtk::Label {
        &self.right.desk
    }

    /// The status label that is on screen now: the desk label, or the pane footer
    /// label while the margin pane is open. `None` when the status sits in the
    /// header subtitle (narrow window), where F6 has nothing to land on.
    pub(super) fn visible_status(&self) -> Option<&gtk::Label> {
        if self.right.desk.is_visible() {
            return Some(&self.right.desk);
        }
        if self.right.footer.is_visible() {
            return Some(&self.right.footer_label);
        }
        None
    }

    /// The Format section of the primary menu, filled by the action modules.
    pub(super) fn format_section(&self) -> &gio::Menu {
        &self.format_section
    }

    /// The Chapter section of the primary menu, filled by the action modules.
    pub(super) fn chapter_section(&self) -> &gio::Menu {
        &self.chapter_section
    }

    /// Sets the book title of the header centre.
    pub(super) fn set_book_title(&self, title: &str) {
        self.title.set_title(title);
    }

    /// Shows both corner labels, wherever the layout puts them.
    pub(super) fn set_status(&self, text: &CornerText) {
        self.left.desk.set_label(&text.left);
        self.left.footer_label.set_label(&text.left);
        self.right.desk.set_label(&text.right);
        self.right.footer_label.set_label(&text.right);
        self.place_status();
    }

    /// Announces `message` politely (a save error, from
    /// [`announcement`](super::corner_status::announcement)).
    pub(super) fn announce(&self, message: &str) {
        // The label is always in the tree; the announcement is not tied to its
        // visibility.
        self.right
            .desk
            .announce(message, gtk::AccessibleAnnouncementPriority::Low);
    }

    /// Toggles the BOOK pane (F9, wired by the action task).
    pub(super) fn toggle_book(&self) {
        self.book_split
            .set_show_sidebar(!self.book_split.shows_sidebar());
    }

    /// Toggles the MARGIN pane (Shift+F9, wired by the action task).
    pub(super) fn toggle_margin(&self) {
        self.margin_split
            .set_show_sidebar(!self.margin_split.shows_sidebar());
    }

    /// What the window shows now, for the width scenario of the smoke.
    pub(super) fn observed(&self) -> Observed {
        Observed {
            book_collapsed: self.book_split.is_collapsed(),
            margin_collapsed: self.margin_split.is_collapsed(),
            status_in_subtitle: self.compact.get(),
        }
    }
}

/// A flat toggle button for one pane, labelled for assistive technology.
fn pane_toggle(icon: &str, label: &str) -> gtk::ToggleButton {
    let toggle = gtk::ToggleButton::builder()
        .icon_name(icon)
        .tooltip_text(label)
        .build();
    toggle.update_property(&[gtk::accessible::Property::Label(label)]);
    toggle
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_window_docks_panes_and_puts_status_on_the_desk() {
        let wide = layout(1000, false, false);
        assert!(!wide.panes_overlay);
        assert_eq!((wide.left, wide.right), (Placement::Desk, Placement::Desk));
    }

    #[test]
    fn narrow_window_overlays_panes_and_keeps_status_on_the_desk() {
        let narrow = layout(700, false, false);
        assert!(narrow.panes_overlay);
        assert_eq!(
            (narrow.left, narrow.right),
            (Placement::Desk, Placement::Desk)
        );
    }

    #[test]
    fn compact_window_moves_status_to_the_subtitle() {
        let compact = layout(500, true, true);
        assert!(compact.panes_overlay);
        assert_eq!(
            (compact.left, compact.right),
            (Placement::HeaderSubtitle, Placement::HeaderSubtitle)
        );
    }

    #[test]
    fn breakpoints_are_strict_lower_bounds() {
        assert!(!layout(720, false, false).panes_overlay);
        assert!(layout(719, false, false).panes_overlay);
        assert_eq!(layout(600, false, false).left, Placement::Desk);
        assert_eq!(layout(599, false, false).left, Placement::HeaderSubtitle);
    }

    #[test]
    fn an_open_pane_takes_the_label_of_its_own_side_only() {
        let open = layout(1000, true, false);
        assert_eq!(
            (open.left, open.right),
            (Placement::PaneFooter, Placement::Desk)
        );
        let open = layout(1000, false, true);
        assert_eq!(
            (open.left, open.right),
            (Placement::Desk, Placement::PaneFooter)
        );
    }
}
