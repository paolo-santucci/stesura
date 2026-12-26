//! The zoom of each view of a book (EDT-06): the Manuscript has the zoom of its page
//! layout, and Notes, Structure and Darlings each have their own.
//!
//! One view is on screen at a time, so one stylesheet serves them all: it holds the
//! sizes for the view that is shown.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use super::hosts::slots::MANUSCRIPT_VIEW;
use super::hosts::view_host::ViewHost;
use super::look;
use super::page_area::PageArea;
use super::page_theme::{self, PageTheme, ZOOM_DEFAULT};

struct Inner {
    views: ViewHost,
    area: PageArea,
    /// The zoom of the views other than the Manuscript, by id. A missing one is at
    /// 100 %.
    zooms: RefCell<BTreeMap<&'static str, f64>>,
}

/// The zooms of one book window. Cloning shares them.
#[derive(Clone)]
pub(super) struct ViewZoom {
    inner: Rc<Inner>,
}

impl ViewZoom {
    /// Follows the views of `views`; `area` holds the Manuscript.
    pub(super) fn new(views: &ViewHost, area: &PageArea) -> Self {
        let inner = Rc::new(Inner {
            views: views.clone(),
            area: area.clone(),
            zooms: RefCell::default(),
        });
        let weak = Rc::downgrade(&inner);
        views.stack().connect_visible_child_notify(move |_| {
            if let Some(inner) = weak.upgrade() {
                Self { inner }.load_sizes();
            }
        });
        let weak = Rc::downgrade(&inner);
        look::connect_changed(area, move |_| {
            if let Some(inner) = weak.upgrade() {
                Self { inner }.load_sizes();
            }
        });
        let zoom = Self { inner };
        zoom.load_sizes();
        zoom
    }

    /// The zoom of the view `id`.
    pub(super) fn of(&self, id: &str) -> f64 {
        if id == MANUSCRIPT_VIEW {
            return self.inner.area.surface().zoom();
        }
        let zooms = self.inner.zooms.borrow();
        zooms.get(id).copied().unwrap_or(ZOOM_DEFAULT)
    }

    /// The zoom of the view on screen.
    pub(super) fn shown(&self) -> f64 {
        self.of(&self.inner.views.visible())
    }

    /// Zooms the view on screen, between 50 and 200 %. The view itself takes the new
    /// zoom at the next refresh of the chrome.
    pub(super) fn set_shown(&self, zoom: f64) {
        let shown = self.inner.views.visible();
        if shown == MANUSCRIPT_VIEW {
            self.inner.area.surface().set_zoom(zoom);
            return;
        }
        let ids = self.inner.views.ids();
        let Some(id) = ids.into_iter().find(|id| *id == shown) else {
            return;
        };
        let zoom = page_theme::clamp_zoom(zoom);
        self.inner.zooms.borrow_mut().insert(id, zoom);
        self.load_sizes();
    }

    /// The zoom of every view that was given one, but the Manuscript, by id.
    pub(super) fn others(&self) -> BTreeMap<&'static str, f64> {
        self.inner.zooms.borrow().clone()
    }

    /// Gives a book that has just opened the zoom of each view. `zooms` may hold ids
    /// that name no view, those of the page layouts and of the library: they are left
    /// out, so that [`ViewZoom::others`] never speaks for them.
    pub(super) fn restore<'a>(&self, zooms: impl Iterator<Item = (&'a str, f64)>) {
        let ids = self.inner.views.ids();
        let known = zooms.filter_map(|(name, zoom)| {
            let id = ids.iter().find(|id| **id == name)?;
            Some((*id, zoom))
        });
        self.inner.zooms.replace(known.collect());
        self.load_sizes();
    }

    /// Loads the type sizes of the view on screen. The Manuscript has none of them.
    fn load_sizes(&self) {
        if self.inner.views.visible() != MANUSCRIPT_VIEW {
            page_theme::install_view(&PageTheme::current(), self.shown());
        }
    }
}
