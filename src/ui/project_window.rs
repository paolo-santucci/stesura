//! Project window composition: header, panes and content (FR-45, FR-48, FR-52,
//! FR-56, FR-60).
//!
//! [`ProjectPage`] is an `AdwBreakpointBin` holding an `AdwToolbarView`: the
//! `AdwHeaderBar` on top, then two nested `AdwOverlaySplitView`s. The outer one
//! carries the BOOK pane at the start; the inner one carries the MARGIN pane at
//! the end (bible 6.1). The innermost content is the stack of the views under
//! the two corner status labels.
//!
//! Where the corner labels go is the pure function [`layout`] of the window
//! width and of which panes are open. The widget side only applies it: the two
//! `adw::Breakpoint`s collapse the split views and flip the compact flag, and
//! [`ProjectPage::set_status`] and the pane notifications re-run the placement.
//! The page holds only cloned widget handles and one `Cell`; no `RefCell`.
//!
//! The view host decides what the header centre shows; the window composition
//! puts Back to Library before the BOOK toggle.
//!
//! <!-- CANON GAP: bible 5 gives pane.width 260 px, 200 to 360 px and remembered;
//!      the panes here stop at the default 260, because nothing lets the author
//!      resize them yet. -->

use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::gettext;

mod corner;
mod main_menu;
mod mode_mark;

use self::corner::{Corner, StatusState};
use self::main_menu::MainMenu;
use self::mode_mark::ModeMark;
use super::accelerators::label_of;
use super::app_actions;
use super::book_pane::BookPane;
use super::brighter;
use super::corner_status::{placement, CornerText, Placement, COMPACT_BREAKPOINT_SP};
use super::hosts::menu_host::MenuHost;
use super::hosts::slots::{order_of, MANUSCRIPT_VIEW, VIEW_ORDER};
use super::hosts::view_host::{ViewHost, ViewItem};
use super::hosts::Owner;
use super::margin_pane::MarginPane;
use super::page_area::PageArea;
use super::save_banner::SaveBanner;

/// Width in sp below which both panes overlay the page (`breakpoint.narrow`).
const NARROW_BREAKPOINT_SP: u32 = 720;
/// Pane width range of bible 5, in sp.
const PANE_MIN_WIDTH_SP: f64 = 200.0;
/// The default pane width of bible 5; a pane never grows past it until the
/// author can resize it.
const PANE_WIDTH_SP: f64 = 260.0;
/// Space between two header buttons, as `AdwHeaderBar` sets it.
const HEADER_SPACING: i32 = 6;
/// Smallest window of bible 5: 360 sp wide.
const WINDOW_MIN_WIDTH_SP: i32 = 360;
const WINDOW_MIN_HEIGHT_SP: i32 = 294;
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

/// The hosts the shell owns and the feature modules register into.
///
/// Cloning shares the same hosts. The window composition hands them to the
/// modules that fill them, so that no module reaches into the page's widgets.
#[derive(Clone)]
pub(super) struct ShellHosts {
    /// The views of the book window (the header centre and the bottom bar).
    pub(super) views: ViewHost,
    /// The sections of the main menu.
    pub(super) main_menu: MenuHost,
}

/// The project window content. What its widgets call holds it weakly.
pub(super) struct ProjectPage {
    root: adw::BreakpointBin,
    title: adw::WindowTitle,
    book_split: adw::OverlaySplitView,
    margin_split: adw::OverlaySplitView,
    toolbar: adw::ToolbarView,
    /// What lies under every view, with the corner labels over it.
    desk: gtk::Overlay,
    header: adw::HeaderBar,
    header_start: gtk::Box,
    menu_button: gtk::MenuButton,
    search_toggle: gtk::ToggleButton,
    left: Corner,
    right: Corner,
    /// The name of the mode of the keys, before the left corner.
    mode: ModeMark,
    /// The full corner text and what the short form of the right label needs.
    status: Rc<StatusState>,
    /// True while `breakpoint.compact` applies.
    compact: Rc<Cell<bool>>,
    /// Kept so that the breakpoint handler can tell the view host the width,
    /// and so that the book shell finds the hosts through the page it was
    /// given (the `Page` of the book editor has no field for them).
    hosts: ShellHosts,
}

impl ProjectPage {
    /// Builds the window content around the panes, the banner and the page, and
    /// returns it with the hosts that modules register into.
    ///
    /// * `book_title`: shown in the header centre while there is one view.
    /// * `page`: the area of the text; it is registered as the Manuscript view (id
    ///   `manuscript`, owner the shell, order 0), whose focus target it is.
    ///
    /// The BOOK pane starts open and the MARGIN pane closed.
    pub(super) fn new(
        book_title: &str,
        book: &BookPane,
        margin: &MarginPane,
        banner: &SaveBanner,
        page: &PageArea,
    ) -> (Rc<Self>, ShellHosts) {
        let left = Corner::new(gtk::Align::Start);
        let right = Corner::new(gtk::Align::End);

        let title = adw::WindowTitle::builder().title(book_title).build();
        let header = adw::HeaderBar::new();
        let toolbar = adw::ToolbarView::new();
        let views = ViewHost::new(&header, &toolbar, &title);
        views.stack().set_hexpand(true);
        views.stack().set_vexpand(true);
        views
            .add(manuscript_view(page))
            .expect("the view host starts empty, so the Manuscript id is free");

        let mode = ModeMark::before(&left);
        let desk = desk_around(views.stack(), mode.row(), &right);
        let (book_split, margin_split) = pane_splits(book, margin, &desk, &left, &right);
        let main_menu = MainMenu::new();
        let (header_start, search_toggle) =
            pack_header(&header, &book_split, &margin_split, &main_menu);
        toolbar.add_top_bar(&header);
        // Under the header across the whole window: a save error concerns the
        // book, whichever panes and view are open (mockup 25).
        toolbar.add_top_bar(banner.widget());
        toolbar.set_content(Some(&book_split));
        let root = adw::BreakpointBin::builder()
            .width_request(WINDOW_MIN_WIDTH_SP)
            .height_request(WINDOW_MIN_HEIGHT_SP)
            .child(&toolbar)
            .build();

        let hosts = ShellHosts {
            views,
            main_menu: main_menu.host().clone(),
        };
        let page = Rc::new(ProjectPage {
            root,
            title,
            book_split,
            margin_split,
            toolbar,
            desk,
            header,
            header_start,
            menu_button: main_menu.button().clone(),
            search_toggle,
            left,
            right,
            mode,
            status: Rc::new(StatusState::new()),
            compact: Rc::new(Cell::new(false)),
            hosts: hosts.clone(),
        });
        page.connect_breakpoints();
        page.follow_panes();
        (page, hosts)
    }

    /// Keeps the status in the corner that the open panes leave free.
    fn follow_panes(self: &Rc<Self>) {
        for split in [&self.book_split, &self.margin_split] {
            let page = Rc::downgrade(self);
            split.connect_show_sidebar_notify(move |_| {
                if let Some(page) = page.upgrade() {
                    page.place_status();
                }
            });
        }
        self.place_status();
    }

    /// Installs `breakpoint.narrow` and `breakpoint.compact`.
    ///
    /// Only the last matching breakpoint applies, so the compact one repeats
    /// the pane setters of the narrow one: below 600 sp the panes must still
    /// overlay the page.
    fn connect_breakpoints(self: &Rc<Self>) {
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
        // The header has no room for it at 360 sp (mockup 27); the keys stay.
        compact.add_setters(&[(&self.search_toggle, "visible", false)]);
        compact.connect_apply({
            let page = Rc::downgrade(self);
            move |_| {
                let Some(page) = page.upgrade() else {
                    return;
                };
                page.compact.set(true);
                page.hosts.views.set_compact(true);
                page.place_status();
            }
        });
        compact.connect_unapply({
            let page = Rc::downgrade(self);
            move |_| {
                let Some(page) = page.upgrade() else {
                    return;
                };
                page.compact.set(false);
                page.hosts.views.set_compact(false);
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
        self.mode.show_at(decided.left);
        self.right.show_at(decided.right);
        if self.compact.get() {
            // Always the full text: the short form is only for the desk label.
            let both = self.status.text.borrow().subtitle();
            self.mode.lead_subtitle(&self.title, &both);
            if self.mode.is_on() {
                // It must be read now, also when the header was dimmed.
                self.header.set_opacity(1.0);
            }
        } else {
            self.title.set_subtitle("");
        }
    }

    /// The widget to put in the window.
    pub(super) fn widget(&self) -> &adw::BreakpointBin {
        &self.root
    }

    /// Lays `widget` over the desk, where its alignment puts it.
    pub(super) fn add_to_desk(&self, widget: &impl IsA<gtk::Widget>) {
        self.desk.add_overlay(widget);
    }

    /// The desk under every view, with what lies over it.
    pub(super) fn desk(&self) -> &gtk::Overlay {
        &self.desk
    }

    /// Adds `banner` under the header, below the save banner.
    pub(super) fn add_banner(&self, banner: &adw::Banner) {
        self.toolbar.add_top_bar(banner);
    }

    /// Adds the Find and Replace bar under the header, and lets the search button
    /// of the header open and close it.
    pub(super) fn add_find_bar(&self, bar: &gtk::SearchBar) {
        self.toolbar.add_top_bar(bar);
        self.search_toggle
            .bind_property("active", bar, "search-mode-enabled")
            .bidirectional()
            .sync_create()
            .build();
    }

    /// The start side of the header: the BOOK toggle, before which the window
    /// composition puts the Back to Library button (bible 6.1).
    pub(super) fn header_start(&self) -> &gtk::Box {
        &self.header_start
    }

    /// The labels in the footers of the two panes, which hold the corner status while
    /// the pane on its side is open. The mode of the keys, beside the left one, is not
    /// part of it: the labels dim and the mode does not.
    pub(super) fn pane_footers(&self) -> [&gtk::Label; 2] {
        [&self.left.footer_label, &self.right.footer_label]
    }

    /// The header bar, for the window composition: it hands the bar to the
    /// dimmed periphery.
    pub(super) fn header(&self) -> &adw::HeaderBar {
        &self.header
    }

    /// The button of the main menu.
    pub(super) fn menu_button(&self) -> &gtk::MenuButton {
        &self.menu_button
    }

    /// The corner status label of the desk, the widget F6 can land on.
    pub(super) fn corner_status(&self) -> &gtk::Label {
        &self.right.desk
    }

    /// The corner label at the bottom left of the desk, which never takes the
    /// short form (FR-28).
    pub(super) fn left_status(&self) -> &gtk::Label {
        &self.left.desk
    }

    /// The corner text as the shell last received it, in full.
    pub(super) fn status_text(&self) -> CornerText {
        self.status.text.borrow().clone()
    }

    /// The text of the header subtitle: the corner status in full, in the
    /// compact layout, and empty otherwise.
    pub(super) fn status_subtitle(&self) -> String {
        self.title.subtitle().to_string()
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

    /// Runs `open` when the author clicks the right status, or presses Enter on it.
    /// It answers whether something opened: if not, the key and the click keep the
    /// meaning they have in a label.
    pub(super) fn connect_status_chosen(&self, open: impl Fn() -> bool + 'static) {
        self.right.connect_chosen(&Rc::new(open));
    }

    /// The hosts that modules register into.
    pub(super) fn hosts(&self) -> &ShellHosts {
        &self.hosts
    }

    /// Sets the book title of the header centre.
    pub(super) fn set_book_title(&self, title: &str) {
        self.title.set_title(title);
    }

    /// Shows both corner labels, wherever the layout puts them.
    ///
    /// The full right text is measured once per change of that text; the desk
    /// label then shows the form that fits the last desk margin (FR-28).
    pub(super) fn set_status(&self, text: &CornerText) {
        let right_changed = self.status.text.borrow().right != text.right;
        self.status.text.replace(text.clone());
        self.left.set_text(&text.left, &[]);
        let strong = text.strong_figures(&text.right);
        self.right.set_text(&text.right, &strong);
        if right_changed {
            self.status.full_px.set(self.right.desk_text_width());
        }
        self.right.show_form(&self.status);
        self.place_status();
    }

    /// Shows the name of the mode of the keys before the status, or takes it away.
    pub(super) fn set_mode(&self, name: Option<&str>) {
        self.mode.set(name);
        self.place_status();
    }

    /// The name of the mode beside the corner label; `None` where the header has it.
    #[cfg(feature = "vim-keys")]
    pub(super) fn shown_mode(&self) -> Option<String> {
        self.mode.shown()
    }

    /// Whether the header shows the mode of the keys, and so must not dim (NAT-02).
    pub(super) fn has_mode_in_header(&self) -> bool {
        self.compact.get() && self.mode.is_on()
    }

    /// Tells the free desk width at the right of the visible sheet, in px,
    /// and shows the form of the right desk label that fits it (FR-28, FR-29).
    pub(super) fn set_desk_margin(&self, px: i32) {
        self.status.margin_px.set(px);
        self.right.show_form(&self.status);
    }

    /// The width of the full right label on the desk, in px, as measured by
    /// [`ProjectPage::set_status`].
    pub(super) fn full_status_px(&self) -> i32 {
        self.status.full_px.get()
    }

    /// How many announcements [`ProjectPage::announce`] made.
    pub(super) fn announcements(&self) -> usize {
        self.status.announced.get()
    }

    /// Announces `message` politely (a save error, from
    /// [`announcement`](super::corner_status::announcement)). The live region
    /// is the desk label whatever form it shows, so the announcement does not
    /// depend on the form (FR-31).
    pub(super) fn announce(&self, message: &str) {
        self.status.announced.set(self.status.announced.get() + 1);
        self.right.announce(message);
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

    /// Whether the MARGIN pane is on screen.
    pub(super) fn shows_margin(&self) -> bool {
        self.margin_split.shows_sidebar()
    }

    /// Opens and closes the panes of a book that has just opened. A narrow window
    /// closes them again, as it always does.
    pub(super) fn show_panes(&self, book: bool, margin: bool) {
        self.book_split.set_show_sidebar(book);
        self.margin_split.set_show_sidebar(margin);
    }

    /// Whether the BOOK and the MARGIN pane are open; `None` while they lie over the
    /// page, where the window itself closes them.
    pub(super) fn docked_panes(&self) -> Option<(bool, bool)> {
        let docked = !self.book_split.is_collapsed() && !self.margin_split.is_collapsed();
        docked.then(|| {
            (
                self.book_split.shows_sidebar(),
                self.margin_split.shows_sidebar(),
            )
        })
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

/// The desk under every view, with the two corner status labels over it.
fn desk_around(views: &adw::ViewStack, left: &gtk::Box, right: &Corner) -> gtk::Overlay {
    let desk = gtk::Overlay::new();
    // The token scope the corner labels and the sheets of the views read.
    desk.add_css_class("page-surface");
    desk.set_child(Some(views));
    desk.add_overlay(left);
    desk.add_overlay(&right.desk);
    desk
}

/// The Manuscript view: first in canonical order, owned by the shell, and
/// focusing the text whenever it is shown.
fn manuscript_view(page: &PageArea) -> ViewItem {
    ViewItem {
        id: MANUSCRIPT_VIEW,
        owner: Owner::Shell,
        order: order_of(VIEW_ORDER, MANUSCRIPT_VIEW),
        title: || gettext("Manuscript"),
        icon: "document-edit-symbolic",
        widget: page.clone().upcast(),
        focus: Some(page.clone().upcast()),
        follows_caret: true,
    }
}

/// The two nested split views: BOOK at the start around MARGIN at the end,
/// around the `desk`. Each pane sits above the footer twin of its corner label.
fn pane_splits(
    book: &BookPane,
    margin: &MarginPane,
    desk: &gtk::Overlay,
    left: &Corner,
    right: &Corner,
) -> (adw::OverlaySplitView, adw::OverlaySplitView) {
    let margin_sidebar = gtk::Box::new(gtk::Orientation::Vertical, 0);
    margin.widget().set_vexpand(true);
    margin_sidebar.append(margin.widget());
    margin_sidebar.append(&right.footer);
    let book_sidebar = gtk::Box::new(gtk::Orientation::Vertical, 0);
    book.widget().set_vexpand(true);
    book_sidebar.append(book.widget());
    book_sidebar.append(&left.footer);
    for pane in [&book_sidebar, &margin_sidebar] {
        pane.add_css_class(brighter::PANE_CLASS);
    }

    let margin_split = adw::OverlaySplitView::builder()
        .sidebar_position(gtk::PackType::End)
        .sidebar(&margin_sidebar)
        .content(desk)
        .show_sidebar(false)
        .min_sidebar_width(PANE_MIN_WIDTH_SP)
        .max_sidebar_width(PANE_WIDTH_SP)
        .build();
    let book_split = adw::OverlaySplitView::builder()
        .sidebar(&book_sidebar)
        .content(&margin_split)
        .min_sidebar_width(PANE_MIN_WIDTH_SP)
        .max_sidebar_width(PANE_WIDTH_SP)
        .build();
    (book_split, margin_split)
}

/// Packs the pane toggles, the search button and the main menu into `header`. The
/// toggles follow `show-sidebar` of their split view both ways. The centre belongs
/// to the view host. Returns the start side, where the window composition puts what
/// comes before the BOOK toggle, and the search button, which follows the bar given
/// to [`ProjectPage::add_find_bar`].
fn pack_header(
    header: &adw::HeaderBar,
    book_split: &adw::OverlaySplitView,
    margin_split: &adw::OverlaySplitView,
    main_menu: &MainMenu,
) -> (gtk::Box, gtk::ToggleButton) {
    let book_toggle = icon_toggle("sidebar-show-symbolic", &label_of("win.toggle-book-pane"));
    let margin_toggle = icon_toggle(
        "sidebar-show-right-symbolic",
        &label_of("win.toggle-margin-pane"),
    );
    for (split, toggle) in [(book_split, &book_toggle), (margin_split, &margin_toggle)] {
        split
            .bind_property("show-sidebar", toggle, "active")
            .bidirectional()
            .sync_create()
            .build();
    }
    let start = gtk::Box::new(gtk::Orientation::Horizontal, HEADER_SPACING);
    start.append(&book_toggle);
    header.pack_start(&start);
    header.pack_end(&app_actions::leave_full_screen_button());
    header.pack_end(main_menu.button());
    header.pack_end(&margin_toggle);
    let search_toggle = icon_toggle("system-search-symbolic", &label_of("win.find"));
    header.pack_end(&search_toggle);
    (start, search_toggle)
}

/// A flat toggle button of the header, labelled for assistive technology.
fn icon_toggle(icon: &str, label: &str) -> gtk::ToggleButton {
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
