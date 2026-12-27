//! The first start: four short pages, each with an answer already in place, so that
//! Enter four times is enough (LIB-01, bible 6.9, mockup 20).
//!
//! This window only asks. What becomes of the answers is the business of who presents
//! it, and nothing is written before the last page.

mod page_sample;

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, pgettext};
use gtk::{gdk, gio, glib};
use stesura_core::page_style::{BodyFont, DropCap};
use stesura_core::storage::FirstView;

use super::fonts;
use super::library_folder::{self, Chosen};
use super::preferences::page_page::drop_cap_name;
use page_sample::PageSample;

const PAGES: usize = 4;
/// Three of the fonts, for three kinds of page (owner decision of 26 December 2026).
const FONTS: [BodyFont; 3] = [BodyFont::Gelasio, BodyFont::SourceSerif, BodyFont::Quattro];
/// The dots under the button: `radius.pill` on 8 px.
const RULES: &str = "
.welcome-dot { min-width: 8px; min-height: 8px; border-radius: 4px; background: currentColor; opacity: 0.25; }
.welcome-dot.current { opacity: 1; }
";

/// What the author answered; a page that was passed by leaves its default.
#[derive(Clone, Debug, Default)]
pub(super) struct Answers {
    pub(super) author: Option<String>,
    pub(super) first_view: FirstView,
    /// `None` when the author left the font as it was.
    pub(super) body_font: Option<BodyFont>,
    pub(super) drop_cap: Option<DropCap>,
    /// `None` to decide later.
    pub(super) folder: Option<Chosen>,
}

type Finish = Box<dyn Fn(&Rc<Welcome>, Answers)>;

/// The window of the first start.
pub(super) struct Welcome {
    window: adw::ApplicationWindow,
    pages: adw::NavigationView,
    answers: RefCell<Answers>,
    /// The folder on the last page, as the author reads it.
    folder: adw::ActionRow,
    /// Why the last page could not be finished.
    problem: gtk::Label,
    /// True while the answers are being kept.
    finishing: Cell<bool>,
    finish: Finish,
}

/// Shows the window. `proposed` is the folder on the last page until the author
/// chooses another; `finish` gets the answers, and closes the window or says what went
/// wrong with [`Welcome::fail`].
pub(super) fn present(
    app: &adw::Application,
    proposed: Option<PathBuf>,
    finish: impl Fn(&Rc<Welcome>, Answers) + 'static,
) {
    fonts::register();
    install_rules();
    let pages = adw::NavigationView::new();
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(gettext("Welcome to Stesura"))
        .default_width(660)
        .default_height(640)
        .content(&pages)
        .build();
    let folder = adw::ActionRow::builder().title(gettext("Folder")).build();
    let problem = gtk::Label::builder()
        .wrap(true)
        .justify(gtk::Justification::Center)
        .visible(false)
        .build();
    problem.add_css_class("error");
    let welcome = Rc::new(Welcome {
        window: window.clone(),
        pages: pages.clone(),
        answers: RefCell::default(),
        folder,
        problem,
        finishing: Cell::new(false),
        finish: Box::new(finish),
    });
    let (last, last_buttons) = welcome.folder_page(proposed.is_some());
    welcome.propose(proposed);
    let next: [(&str, adw::PreferencesGroup, Option<PageSample>); 3] = [
        ("name", welcome.name_page(), None),
        ("start", welcome.start_page(), None),
        {
            let (group, sample) = welcome.look_page();
            ("look", group, Some(sample))
        },
    ];
    for (index, (tag, group, sample)) in next.into_iter().enumerate() {
        let content = gtk::Box::new(gtk::Orientation::Vertical, 18);
        if let Some(sample) = &sample {
            content.append(sample);
        }
        content.append(&group);
        let go_on = wide_button(&pgettext("button", "Continue"));
        go_on.set_action_name(Some("welcome.next"));
        pages.add(&page(tag, index, &content, &[go_on]));
    }
    pages.add(&page("folder", PAGES - 1, &last, &last_buttons));

    let actions = gio::SimpleActionGroup::new();
    let on = gio::SimpleAction::new("next", None);
    let weak = Rc::downgrade(&welcome);
    on.connect_activate(move |_, _| {
        if let Some(welcome) = weak.upgrade() {
            welcome.go_on();
        }
    });
    actions.add_action(&on);
    window.insert_action_group("welcome", Some(&actions));
    // The window owns what it asks with; closing it ends the first start.
    let owner = RefCell::new(Some(welcome));
    window.connect_destroy(move |_| drop(owner.take()));
    window.present();
}

impl Welcome {
    pub(super) fn close(&self) {
        self.window.destroy();
    }

    /// Says what went wrong; the author can choose another folder or try again.
    pub(super) fn fail(&self, reason: &str) {
        self.finishing.set(false);
        self.pages.set_sensitive(true);
        self.problem.set_label(reason);
        self.problem.set_visible(true);
    }

    /// Shows the page after the one on screen.
    fn go_on(&self) {
        let next = match self.pages.visible_page_tag().as_deref() {
            Some("name") => "start",
            Some("start") => "look",
            Some("look") => "folder",
            _ => return,
        };
        self.pages.push_by_tag(next);
    }

    fn finish(self: &Rc<Self>) {
        if self.finishing.replace(true) {
            return;
        }
        self.problem.set_visible(false);
        self.pages.set_sensitive(false);
        (self.finish)(self, self.answers.borrow().clone());
    }

    /// The name on the covers.
    fn name_page(self: &Rc<Self>) -> adw::PreferencesGroup {
        let name = adw::EntryRow::builder()
            .title(gettext("Author Name"))
            .build();
        name.set_widget_name("author-name");
        let weak = Rc::downgrade(self);
        name.connect_changed(move |name| {
            if let Some(welcome) = weak.upgrade() {
                let text = name.text();
                let text = text.trim();
                welcome.answers.borrow_mut().author = (!text.is_empty()).then(|| text.to_owned());
            }
        });
        let weak = Rc::downgrade(self);
        name.connect_entry_activated(move |_| {
            if let Some(welcome) = weak.upgrade() {
                welcome.go_on();
            }
        });
        let group = adw::PreferencesGroup::new();
        group.add(&name);
        group
    }

    /// Page or outline first.
    fn start_page(self: &Rc<Self>) -> adw::PreferencesGroup {
        let group = adw::PreferencesGroup::new();
        let mut first: Option<gtk::CheckButton> = None;
        for (view, subtitle) in [
            (
                FirstView::Page,
                gettext("Write first, and find the story on the way"),
            ),
            (
                FirstView::Structure,
                gettext("Plan the chapters first, then write them"),
            ),
        ] {
            let radio = gtk::CheckButton::builder()
                .valign(gtk::Align::Center)
                .active(view == FirstView::default())
                .build();
            radio.set_group(first.as_ref());
            let row = adw::ActionRow::builder()
                .title(first_view_name(view))
                .subtitle(subtitle)
                .activatable_widget(&radio)
                .build();
            row.add_prefix(&radio);
            group.add(&row);
            let weak = Rc::downgrade(self);
            radio.connect_active_notify(move |radio| {
                if let Some(welcome) = weak.upgrade().filter(|_| radio.is_active()) {
                    welcome.answers.borrow_mut().first_view = view;
                }
            });
            first.get_or_insert(radio);
        }
        group
    }

    /// Body font and drop cap, on a page that follows them.
    fn look_page(self: &Rc<Self>) -> (adw::PreferencesGroup, PageSample) {
        let sample = PageSample::new();
        let fonts = FONTS.map(|font| (font, font.name().to_owned()));
        let (weak, page) = (Rc::downgrade(self), sample.clone());
        let font = toggle_row(&gettext("Body Font"), fonts.to_vec(), move |font| {
            page.set_font(font);
            if let Some(welcome) = weak.upgrade() {
                welcome.answers.borrow_mut().body_font = Some(font);
            }
        });
        let caps = DropCap::ALL.map(|cap| (cap, drop_cap_name(cap)));
        let (weak, page) = (Rc::downgrade(self), sample.clone());
        let cap = toggle_row(&gettext("Drop Cap"), caps.to_vec(), move |cap| {
            page.set_drop_cap(cap);
            if let Some(welcome) = weak.upgrade() {
                welcome.answers.borrow_mut().drop_cap = Some(cap);
            }
        });
        let group = adw::PreferencesGroup::new();
        group.add(&font);
        group.add(&cap);
        (group, sample)
    }

    /// The folder of the library, and the buttons that end the first start.
    fn folder_page(self: &Rc<Self>, has_proposal: bool) -> (gtk::Box, Vec<gtk::Button>) {
        let weak = Rc::downgrade(self);
        let choose = move |_: &gtk::Button| {
            if let Some(welcome) = weak.upgrade() {
                welcome.choose_folder();
            }
        };
        let change = gtk::Button::builder()
            .label(gettext("Choose…"))
            .valign(gtk::Align::Center)
            .build();
        change.set_widget_name("choose-folder");
        change.connect_clicked(choose);
        self.folder.add_suffix(&change);
        let group = adw::PreferencesGroup::new();
        group.add(&self.folder);
        let content = gtk::Box::new(gtk::Orientation::Vertical, 18);
        content.append(&group);
        content.append(&self.problem);

        let done = wide_button(&gettext("Start Writing"));
        done.set_widget_name("start-writing");
        let weak = Rc::downgrade(self);
        done.connect_clicked(move |_| {
            if let Some(welcome) = weak.upgrade() {
                welcome.finish();
            }
        });
        if has_proposal {
            return (content, vec![done]);
        }
        // Without a proposal the folder can wait, and the shelf asks for it again.
        let later = gtk::Button::with_label(&gettext("Choose Later"));
        later.add_css_class("pill");
        later.set_halign(gtk::Align::Center);
        let weak = Rc::downgrade(self);
        later.connect_clicked(move |_| {
            if let Some(welcome) = weak.upgrade() {
                welcome.answers.borrow_mut().folder = None;
                welcome.finish();
            }
        });
        self.folder
            .bind_property("subtitle", &done, "sensitive")
            .transform_to(|_, folder: Option<String>| Some(folder.is_some_and(|f| !f.is_empty())))
            .sync_create()
            .build();
        (content, vec![done, later])
    }

    fn choose_folder(self: &Rc<Self>) {
        let weak = Rc::downgrade(self);
        library_folder::choose(
            &self.window,
            &gettext("Choose the Folder of Your Library"),
            &pgettext("button", "_Choose"),
            move |folder| {
                if let Some(welcome) = weak.upgrade() {
                    welcome.propose(Some(folder));
                }
            },
        );
    }

    /// Puts the library that `folder` means on the last page.
    fn propose(&self, folder: Option<PathBuf>) {
        let Some(folder) = folder else {
            return;
        };
        let problem = match library_folder::meaning_of(&folder) {
            Ok(Chosen::Occupied) => library_folder::occupied_text(),
            Err(_) => gettext("This folder cannot be read. Choose another one."),
            Ok(chosen) => {
                if let Chosen::Library(folder) | Chosen::New(folder) = &chosen {
                    self.folder.set_subtitle(&glib::markup_escape_text(
                        &library_folder::shown_name(folder),
                    ));
                }
                self.answers.borrow_mut().folder = Some(chosen);
                String::new()
            }
        };
        self.problem.set_visible(!problem.is_empty());
        self.problem.set_label(&problem);
    }
}

/// The heading of page `index` and the line under it.
fn words_of(index: usize) -> (String, String) {
    match index {
        0 => (
            gettext("What name do you write under?"),
            gettext("It goes on the covers of your books. Leave it empty to stay anonymous."),
        ),
        1 => (
            gettext("Where does a new book begin?"),
            gettext("You can change this at any time in Preferences."),
        ),
        2 => (
            gettext("How should your page look?"),
            gettext("You can change this at any time in Preferences."),
        ),
        _ => (
            gettext("Where should your books be?"),
            gettext("Each book is a folder of plain text files that you can open, copy and back up. In Documents, Stesura makes a folder of its own."),
        ),
    }
}

/// One page: its words, `content`, the buttons and the dots.
fn page(
    tag: &str,
    index: usize,
    content: &gtk::Box,
    buttons: &[gtk::Button],
) -> adw::NavigationPage {
    let (heading, line) = words_of(index);
    let title = gtk::Label::builder()
        .label(&heading)
        .wrap(true)
        .justify(gtk::Justification::Center)
        .build();
    title.add_css_class("title-1");
    let line = gtk::Label::builder()
        .label(line)
        .wrap(true)
        .justify(gtk::Justification::Center)
        .build();
    line.add_css_class("dim-label");
    let head = gtk::Box::new(gtk::Orientation::Vertical, 6);
    head.append(&title);
    head.append(&line);
    let foot = gtk::Box::new(gtk::Orientation::Vertical, 12);
    foot.set_margin_top(6);
    for button in buttons {
        foot.append(button);
    }
    foot.append(&dots(index));
    let column = gtk::Box::new(gtk::Orientation::Vertical, 18);
    column.set_margin_top(12);
    column.set_margin_bottom(24);
    column.set_margin_start(12);
    column.set_margin_end(12);
    column.append(&head);
    column.append(content);
    column.append(&foot);
    let clamp = adw::Clamp::builder()
        .maximum_size(544)
        .child(&column)
        .build();
    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&clamp)
        .build();
    let view = adw::ToolbarView::new();
    view.add_top_bar(&adw::HeaderBar::new());
    view.set_content(Some(&scroller));
    let page = adw::NavigationPage::builder()
        .title(gettext("Welcome to Stesura"))
        .tag(tag)
        .child(&view)
        .build();
    // The focus goes to the button, so that Enter goes on; the name has a field to
    // type in first.
    let first = buttons.first().cloned();
    let field = content.first_child().filter(|_| index == 0);
    page.connect_shown(move |_| {
        if let Some(field) = &field {
            field.child_focus(gtk::DirectionType::TabForward);
        } else if let Some(button) = first.as_ref().filter(|button| button.is_sensitive()) {
            button.grab_focus();
        }
    });
    page
}

/// The dots that say how far the author is; for a screen reader they are one text.
fn dots(index: usize) -> gtk::Box {
    let dots = gtk::Box::builder()
        .spacing(8)
        .halign(gtk::Align::Center)
        .accessible_role(gtk::AccessibleRole::Img)
        .build();
    for number in 0..PAGES {
        let dot = gtk::Box::builder().valign(gtk::Align::Center).build();
        dot.add_css_class("welcome-dot");
        if number == index {
            dot.add_css_class("current");
        }
        dots.append(&dot);
    }
    let text = gettext("Step {number} of {count}")
        .replace("{number}", &(index + 1).to_string())
        .replace("{count}", &PAGES.to_string());
    dots.update_property(&[gtk::accessible::Property::Label(&text)]);
    dots
}

/// The name of a way to begin a book.
fn first_view_name(view: FirstView) -> String {
    match view {
        FirstView::Page => gettext("On the Page"),
        FirstView::Structure => gettext("In the Outline"),
    }
}

fn wide_button(label: &str) -> gtk::Button {
    let button = gtk::Button::builder()
        .label(label)
        .halign(gtk::Align::Center)
        .build();
    button.add_css_class("pill");
    button.add_css_class("suggested-action");
    button
}

/// A row with a few short choices side by side; the first is the one in use.
fn toggle_row<T: Copy + 'static>(
    title: &str,
    choices: Vec<(T, String)>,
    chosen: impl Fn(T) + 'static,
) -> adw::ActionRow {
    let group = adw::ToggleGroup::builder()
        .valign(gtk::Align::Center)
        .build();
    for (_, name) in &choices {
        group.add(adw::Toggle::builder().label(name).build());
    }
    group.set_active(0);
    let widget = group.upcast_ref::<gtk::Widget>();
    widget.update_property(&[gtk::accessible::Property::Label(title)]);
    group.connect_active_notify(move |group| {
        let index = usize::try_from(group.active()).unwrap_or(usize::MAX);
        if let Some((choice, _)) = choices.get(index) {
            chosen(*choice);
        }
    });
    let row = adw::ActionRow::builder().title(title).build();
    row.add_suffix(&group);
    row
}

fn install_rules() {
    let Some(display) = gdk::Display::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    provider.load_from_string(RULES);
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}
