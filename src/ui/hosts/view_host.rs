//! The view host: the ordered set of views a book window can show.
//!
//! The host owns an `AdwViewStack` (the widget name set in [`ViewHost::new`] is
//! how the smoke finds it) and decides what the header centre and the bottom of
//! the window show for the number of views and the window width, per bible 6.1:
//!
//! - one view: the book title (an `AdwWindowTitle`); no switcher and no bar exist;
//! - two or more views, wide: an `AdwViewSwitcher` in the header centre;
//! - two or more views, compact: the title in the centre and an
//!   `AdwViewSwitcherBar` revealed at the bottom.
//!
//! The switcher and the bar are created when they are first needed and leave
//! the widget tree when they are not, so a build with a single view has none.
//! The host also owns `win.show-view` and its accelerators, which exist only
//! while two or more views do (HD-13). The first view in canonical order is the
//! Manuscript view; it is registered by the shell and never removed.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gio, glib};

use super::ordered::{Keyed, Ordered};
use super::slots::{MANUSCRIPT_VIEW, VIEW_ACCELERATORS};
use super::{HostError, Owner};
use crate::ui::accelerators::Section;
use crate::ui::shortcuts_dialog::ExtraShortcut;

/// The window action that shows a view; its parameter is the view id.
const SHOW_VIEW_ACTION: &str = "show-view";

/// What the header centre shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Centre {
    /// The book title, as an `AdwWindowTitle`.
    Title,
    /// The view switcher.
    Switcher,
}

/// The chrome the views need: the header centre and the bottom switcher bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct ViewChrome {
    /// What sits in the header centre.
    pub(in crate::ui) centre: Centre,
    /// Whether the bottom switcher bar is revealed.
    pub(in crate::ui) bottom_bar: bool,
}

/// The chrome for `count` views in a window that is `compact` or not.
///
/// Fewer than two views need no switcher at all, so the title stays whatever
/// the width. From two views the switcher takes the centre, and moves to the
/// bottom bar when the window is compact. Total: `count` 0 is the title.
pub(in crate::ui) fn view_chrome(count: usize, compact: bool) -> ViewChrome {
    if count < 2 {
        return ViewChrome {
            centre: Centre::Title,
            bottom_bar: false,
        };
    }
    if compact {
        return ViewChrome {
            centre: Centre::Title,
            bottom_bar: true,
        };
    }
    ViewChrome {
        centre: Centre::Switcher,
        bottom_bar: false,
    }
}

/// A view a module offers to the window.
#[derive(Clone)]
pub(in crate::ui) struct ViewItem {
    /// The view id, unique in the host; also the page name and the
    /// `win.show-view` target.
    pub(in crate::ui) id: &'static str,
    /// Who registered the view.
    pub(in crate::ui) owner: Owner,
    /// The canonical order; lower comes first.
    pub(in crate::ui) order: u32,
    /// The switcher label, translated when called; a literal gettext call.
    pub(in crate::ui) title: fn() -> String,
    /// The symbolic icon name of the switcher button.
    pub(in crate::ui) icon: &'static str,
    /// The page. It is hidden when another view is shown, never rebuilt, so
    /// the caret, the selection and the scroll position survive.
    pub(in crate::ui) widget: gtk::Widget,
    /// The widget that takes the focus when the view is shown.
    pub(in crate::ui) focus: Option<gtk::Widget>,
    /// The view shows what belongs to the caret's chapter, so a jump to a
    /// chapter leaves it on screen.
    pub(in crate::ui) follows_caret: bool,
}

impl Keyed for ViewItem {
    fn id(&self) -> &'static str {
        self.id
    }
    fn owner(&self) -> Owner {
        self.owner
    }
    fn order(&self) -> u32 {
        self.order
    }
}

/// The window and application the accelerators of the views are bound to, and
/// the detailed action names set so far, so they can be cleared again.
struct Binding {
    window: glib::WeakRef<adw::ApplicationWindow>,
    app: adw::Application,
    accelerated: Vec<String>,
}

struct Inner {
    stack: adw::ViewStack,
    header: adw::HeaderBar,
    toolbar: adw::ToolbarView,
    title: adw::WindowTitle,
    items: RefCell<Ordered<ViewItem>>,
    /// Some only while it is the header centre.
    switcher: RefCell<Option<adw::ViewSwitcher>>,
    /// Some only while two or more views exist.
    bar: RefCell<Option<adw::ViewSwitcherBar>>,
    compact: Cell<bool>,
    /// True while the host changes the stack itself, so that its own changes
    /// do not move the focus.
    quiet: Cell<bool>,
    /// The keys of the views belong to something else.
    keyless: Cell<bool>,
    binding: RefCell<Option<Binding>>,
}

/// The views of one book window. Cloning shares them.
///
/// All calls belong to the GTK main thread. No call reaches the text buffer,
/// and nothing here runs while the user types.
#[derive(Clone)]
pub(in crate::ui) struct ViewHost {
    inner: Rc<Inner>,
}

impl ViewHost {
    /// A host with no view, for `header` and `toolbar`, whose title is
    /// `title`. The caller puts [`ViewHost::stack`] where the views are shown.
    pub(in crate::ui) fn new(
        header: &adw::HeaderBar,
        toolbar: &adw::ToolbarView,
        title: &adw::WindowTitle,
    ) -> Self {
        let stack = adw::ViewStack::new();
        stack.set_widget_name("view-host");
        let inner = Rc::new(Inner {
            stack: stack.clone(),
            header: header.clone(),
            toolbar: toolbar.clone(),
            title: title.clone(),
            items: RefCell::new(Ordered::new()),
            switcher: RefCell::new(None),
            bar: RefCell::new(None),
            compact: Cell::new(false),
            quiet: Cell::new(false),
            keyless: Cell::new(false),
            binding: RefCell::new(None),
        });
        let weak = Rc::downgrade(&inner);
        stack.connect_visible_child_notify(move |_| {
            if let Some(inner) = weak.upgrade() {
                ViewHost { inner }.focus_visible();
            }
        });
        Self { inner }
    }

    /// The stack that holds the pages.
    pub(in crate::ui) fn stack(&self) -> &adw::ViewStack {
        &self.inner.stack
    }

    /// The ids of the views in display order.
    pub(in crate::ui) fn ids(&self) -> Vec<&'static str> {
        self.inner.items.borrow().iter().map(Keyed::id).collect()
    }

    /// Registers `item`. The switcher, the bar and the actions follow.
    ///
    /// # Errors
    ///
    /// `HostError::DuplicateId` when a view with that id exists; nothing changes.
    pub(in crate::ui) fn add(&self, item: ViewItem) -> Result<(), HostError> {
        let position = self.inner.items.borrow_mut().insert(item.clone())?;
        let stack = &self.inner.stack;
        // A stack has no insertion at a position, so the views that sort after
        // the new one leave and come back behind it. The Manuscript view sorts
        // first and is never among them.
        let later: Vec<ViewItem> = self
            .inner
            .items
            .borrow()
            .iter()
            .skip(position + 1)
            .cloned()
            .collect();
        self.inner.quiet.set(true);
        let shown = stack.visible_child_name();
        for view in &later {
            stack.remove(&view.widget);
        }
        for view in std::iter::once(&item).chain(&later) {
            stack.add_titled_with_icon(&view.widget, Some(view.id), &(view.title)(), view.icon);
        }
        if let Some(name) = shown {
            stack.set_visible_child_name(&name);
        }
        self.inner.quiet.set(false);
        self.sync();
        Ok(())
    }

    /// Removes every view of `owner` and returns how many were removed.
    ///
    /// When the visible view is among them, the Manuscript view is shown and
    /// focused first. The shell owns the Manuscript view, so `Owner::Shell`
    /// removes nothing. The switcher and the bar leave the tree when fewer than
    /// two views remain.
    pub(in crate::ui) fn remove_owner(&self, owner: Owner) -> usize {
        if owner == Owner::Shell {
            return 0;
        }
        let shown = self.inner.stack.visible_child_name();
        let removed = self.inner.items.borrow_mut().remove_owner(owner);
        if removed.is_empty() {
            return 0;
        }
        let shown_was_removed = removed.iter().any(|view| Some(view.id) == shown.as_deref());
        let first = self.inner.items.borrow().iter().next().cloned();
        self.inner.quiet.set(true);
        for view in &removed {
            self.inner.stack.remove(&view.widget);
        }
        if let (true, Some(first)) = (shown_was_removed, &first) {
            self.inner.stack.set_visible_child_name(first.id);
        }
        self.inner.quiet.set(false);
        self.sync();
        if let (true, Some(Some(target))) = (shown_was_removed, first.map(|view| view.focus)) {
            target.grab_focus();
        }
        removed.len()
    }

    /// Tells the host whether the window is below the compact breakpoint.
    pub(in crate::ui) fn set_compact(&self, compact: bool) {
        self.inner.compact.set(compact);
        self.sync();
    }

    /// Binds `win.show-view` and the view accelerators to `window` and
    /// `app`. They exist only while two or more views do, and follow every
    /// later addition and removal until [`ViewHost::uninstall_actions`].
    pub(in crate::ui) fn install_actions(
        &self,
        window: &adw::ApplicationWindow,
        app: &adw::Application,
    ) {
        *self.inner.binding.borrow_mut() = Some(Binding {
            window: window.downgrade(),
            app: app.clone(),
            accelerated: Vec::new(),
        });
        self.sync_actions();
    }

    /// Gives the keys of the views up while something else has them, or takes them back.
    /// The switcher and the action stay.
    #[cfg_attr(
        not(feature = "screenplay"),
        allow(dead_code, reason = "only a screenplay has another use for them")
    )]
    pub(in crate::ui) fn set_keyless(&self, keyless: bool) {
        self.inner.keyless.set(keyless);
        self.sync_actions();
    }

    /// Removes the action and every accelerator, and stops following changes.
    pub(in crate::ui) fn uninstall_actions(
        &self,
        window: &adw::ApplicationWindow,
        app: &adw::Application,
    ) {
        let Some(binding) = self.inner.binding.borrow_mut().take() else {
            return;
        };
        for name in &binding.accelerated {
            app.set_accels_for_action(name, &[]);
        }
        if window.lookup_action(SHOW_VIEW_ACTION).is_some() {
            window.remove_action(SHOW_VIEW_ACTION);
        }
    }

    /// One shortcuts row per view while two or more views exist.
    pub(in crate::ui) fn shortcuts(&self) -> Vec<ExtraShortcut> {
        let items = self.inner.items.borrow();
        if items.len() < 2 || self.inner.keyless.get() {
            return Vec::new();
        }
        items
            .iter()
            .zip(VIEW_ACCELERATORS)
            .map(|(view, accelerator)| ExtraShortcut {
                label: (view.title)(),
                accelerator: (*accelerator).to_owned(),
                section: Section::View,
            })
            .collect()
    }

    /// The id of the view on screen; empty before the first view is added.
    pub(in crate::ui) fn visible(&self) -> String {
        let name = self.inner.stack.visible_child_name();
        name.map_or_else(String::new, Into::into)
    }

    /// Shows the view `id`; an id that names no view changes nothing.
    pub(in crate::ui) fn show(&self, id: &str) {
        let known = self.inner.items.borrow().iter().any(|view| view.id == id);
        if known {
            self.inner.stack.set_visible_child_name(id);
        }
    }

    /// After the caret went to another chapter: keeps a view that follows it,
    /// or shows the Manuscript, and gives the view its focus.
    pub(in crate::ui) fn follow_jump(&self) {
        let visible = self.visible();
        let stays = {
            let items = self.inner.items.borrow();
            let mut shown = items.iter().filter(|view| view.id == visible);
            shown.any(|view| view.follows_caret)
        };
        if !stays {
            self.show(MANUSCRIPT_VIEW);
        }
        self.focus_visible();
    }

    /// Gives the focus to the focus target of the view that was just shown.
    pub(in crate::ui) fn focus_visible(&self) {
        if self.inner.quiet.get() {
            return;
        }
        let Some(shown) = self.inner.stack.visible_child_name() else {
            return;
        };
        let target = self
            .inner
            .items
            .borrow()
            .iter()
            .find(|view| view.id == shown)
            .and_then(|view| view.focus.clone());
        if let Some(target) = target {
            target.grab_focus();
        }
    }

    /// Brings the header centre, the bottom bar and the actions in line with
    /// the number of views and the width. Idempotent.
    fn sync(&self) {
        let inner = &self.inner;
        let count = inner.items.borrow().len();
        let chrome = view_chrome(count, inner.compact.get());
        match chrome.centre {
            Centre::Switcher => {
                let mut switcher = inner.switcher.borrow_mut();
                let switcher = switcher.get_or_insert_with(|| {
                    adw::ViewSwitcher::builder()
                        .policy(adw::ViewSwitcherPolicy::Wide)
                        .stack(&inner.stack)
                        .build()
                });
                inner.header.set_title_widget(Some(&*switcher));
            }
            Centre::Title => {
                inner.header.set_title_widget(Some(&inner.title));
                inner.switcher.borrow_mut().take();
            }
        }
        if count < 2 {
            if let Some(bar) = inner.bar.borrow_mut().take() {
                inner.toolbar.remove(&bar);
            }
        } else {
            let mut bar = inner.bar.borrow_mut();
            let bar = bar.get_or_insert_with(|| {
                let bar = adw::ViewSwitcherBar::new();
                bar.set_stack(Some(&inner.stack));
                inner.toolbar.add_bottom_bar(&bar);
                bar
            });
            bar.set_reveal(chrome.bottom_bar);
        }
        self.sync_actions();
    }

    /// Creates or removes `win.show-view` and sets the accelerators by
    /// position, clearing the ones set before.
    fn sync_actions(&self) {
        let ids = self.ids();
        let mut binding = self.inner.binding.borrow_mut();
        let Some(binding) = binding.as_mut() else {
            return;
        };
        let Some(window) = binding.window.upgrade() else {
            return;
        };
        for name in binding.accelerated.drain(..) {
            binding.app.set_accels_for_action(&name, &[]);
        }
        let present = window.lookup_action(SHOW_VIEW_ACTION).is_some();
        if ids.len() < 2 {
            if present {
                window.remove_action(SHOW_VIEW_ACTION);
            }
            return;
        }
        if !present {
            let action = gio::SimpleAction::new(SHOW_VIEW_ACTION, Some(glib::VariantTy::STRING));
            let weak = Rc::downgrade(&self.inner);
            action.connect_activate(move |_, parameter| {
                // Anything but a string names no view and is ignored.
                let Some(id) = parameter.and_then(|value| value.str()) else {
                    return;
                };
                if let Some(inner) = weak.upgrade() {
                    ViewHost { inner }.show(id);
                }
            });
            window.add_action(&action);
        }
        if self.inner.keyless.get() {
            return;
        }
        let full_name = format!("win.{SHOW_VIEW_ACTION}");
        for (id, accelerator) in ids.iter().zip(VIEW_ACCELERATORS) {
            let detailed = gio::Action::print_detailed_name(&full_name, Some(&(*id).to_variant()));
            binding.app.set_accels_for_action(&detailed, &[accelerator]);
            binding.accelerated.push(detailed.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{view_chrome, Centre, ViewChrome};

    const TITLE_ONLY: ViewChrome = ViewChrome {
        centre: Centre::Title,
        bottom_bar: false,
    };

    #[test]
    fn at_most_one_view_shows_the_title_and_no_bar_even_when_compact() {
        assert_eq!(view_chrome(0, false), TITLE_ONLY);
        assert_eq!(view_chrome(1, false), TITLE_ONLY);
        assert_eq!(view_chrome(1, true), TITLE_ONLY);
    }

    #[test]
    fn two_or_more_views_wide_show_the_switcher_without_a_bar() {
        let wide = ViewChrome {
            centre: Centre::Switcher,
            bottom_bar: false,
        };
        assert_eq!(view_chrome(2, false), wide);
        assert_eq!(view_chrome(9, false), wide);
    }

    #[test]
    fn two_or_more_views_compact_show_the_title_with_the_bar() {
        let compact = ViewChrome {
            centre: Centre::Title,
            bottom_bar: true,
        };
        assert_eq!(view_chrome(2, true), compact);
        assert_eq!(view_chrome(9, true), compact);
    }

    #[test]
    fn zero_views_never_panics() {
        assert_eq!(view_chrome(0, true), TITLE_ONLY);
    }
}
