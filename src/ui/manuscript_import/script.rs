//! The import of a screenplay as a new book: a Fountain or a Final Draft file (IMP-03,
//! SCR-06). It asks as the import of a manuscript does, and lists the scenes it found.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use gettextrs::{gettext, ngettext, pgettext};
use gtk::{gio, glib};
use stesura_core::import::{FoundScript, ImportError, SCRIPT_EXTENSIONS};
use stesura_core::screenplay::counts::ScriptCounts;
use stesura_core::Error;
use uuid::Uuid;

use super::preview_dialog::{self, Signature};
use super::{file_name, preview_text, refusal, stopped_working};
use crate::ui::error_text::message;
use crate::ui::outline_list::number;
use crate::ui::window::Workspace;
use crate::ui::{i18n, look};

/// A scene of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SceneLine {
    pub(super) heading: String,
    /// In eighths of a page.
    pub(super) length: String,
}

/// What the preview says of a screenplay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SceneList {
    pub(super) about: String,
    pub(super) scenes: Vec<SceneLine>,
}

/// Whether the name of `path` is that of a screenplay.
pub(super) fn is_script(path: &Path) -> bool {
    let extension = path.extension().and_then(|extension| extension.to_str());
    let is_like = |own: &&str| extension.is_some_and(|name| name.eq_ignore_ascii_case(own));
    SCRIPT_EXTENSIONS.iter().any(|own| is_like(&own))
}

/// The scenes with `headings` and the lengths in `counts`.
fn scene_list(headings: Vec<String>, counts: &ScriptCounts) -> SceneList {
    let plural = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
    let (scenes, pages) = (headings.len(), counts.pages);
    let about = [
        ngettext("{count} scene", "{count} scenes", plural(scenes))
            .replace("{count}", &number(scenes)),
        ngettext("{count} page", "{count} pages", plural(pages)).replace("{count}", &number(pages)),
    ];
    let lengths = counts.scenes.iter().map(|scene| scene.length.to_string());
    let line = |(heading, length): (String, String)| SceneLine {
        heading: match heading.trim() {
            "" => pgettext("a scene without a heading", "New scene"),
            _ => heading,
        },
        length,
    };
    SceneList {
        about: about.join(", "),
        scenes: headings.into_iter().zip(lengths).map(line).collect(),
    }
}

impl Workspace {
    /// Reads the screenplay at `path` and shows what it has. It goes on `shelf`, or on the
    /// first one.
    pub(super) fn look_at_script(self: &Rc<Self>, path: PathBuf, shelf: Option<Uuid>) {
        let window = self.window.upgrade();
        let file = file_name(&path);
        if !self.has_screenplays() {
            let has_module = self.features.registry().get("screenplay").is_some();
            refusal::script_dialog(&file, has_module).present(window.as_ref());
            return;
        }
        let state = Rc::clone(self);
        glib::spawn_future_local(async move {
            let style = look::current().library.script;
            let read = gio::spawn_blocking(move || {
                let found = FoundScript::read(&path)?;
                let counts = ScriptCounts::of(&found.body, style);
                Ok((found, counts))
            });
            let read = read.await;
            let read = read.unwrap_or_else(|_| Err(ImportError::Io(stopped_working())));
            match read {
                Ok((found, counts)) => state.ask_about_script(&file, found, &counts, shelf),
                Err(error) => refusal::of_script(&file, &error).present(window.as_ref()),
            }
        });
    }

    fn ask_about_script(
        self: &Rc<Self>,
        file: &str,
        found: FoundScript,
        counts: &ScriptCounts,
        shelf: Option<Uuid>,
    ) {
        let shelves = self.library.shelves().ok();
        let of_library = shelves.and_then(|shelves| shelves.author().map(str::to_owned));
        let signature = Signature {
            title: preview_text::proposed_title(&found.title),
            author: found.author.clone().or(of_library).unwrap_or_default(),
        };
        let list = scene_list(found.headings(), counts);
        let looks = preview_text::script_looks(&found.notices);
        let (weak, window) = (Rc::downgrade(self), self.window.upgrade());
        let import = move |signature| {
            if let Some(state) = weak.upgrade() {
                state.import_script(found.clone(), signature, shelf);
            }
        };
        preview_dialog::present_script(file, &list, &looks, &signature, window.as_ref(), import);
    }

    /// Makes a screenplay of `found` and opens it.
    fn import_script(
        self: &Rc<Self>,
        found: FoundScript,
        signature: Signature,
        shelf: Option<Uuid>,
    ) {
        let library = self.library.clone();
        let language = i18n::book_language();
        let state = Rc::clone(self);
        glib::spawn_future_local(async move {
            let made = gio::spawn_blocking(move || {
                let author = Some(signature.author.trim()).filter(|author| !author.is_empty());
                library.create_screenplay(&found.body, signature.title.trim(), author, &language)
            });
            let made = made.await;
            match made.unwrap_or_else(|_| Err(Error::Io(stopped_working()))) {
                Ok(id) => state.show_imported(id, shelf),
                Err(error) => state.explain(
                    &gettext("The Screenplay Was Not Imported"),
                    &message(&error),
                ),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use stesura_core::page_style::ScriptStyle;

    #[test]
    fn a_screenplay_is_known_by_its_name() {
        assert!(is_script(Path::new("/a/Night Ferry.FDX")));
        assert!(is_script(Path::new("tide.fountain")));
        assert!(!is_script(Path::new("tide.md")) && !is_script(Path::new("fdx")));
    }

    #[test]
    fn the_preview_lists_the_scenes_with_their_lengths() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.fountain");
        std::fs::write(
            &path,
            "EXT. QUAY - DAY\n\nRain.\n\nINT. OFFICE - DAY\n\nDry.\n",
        )
        .unwrap();
        let found = FoundScript::read(&path).unwrap();
        let counts = ScriptCounts::of(&found.body, ScriptStyle::default());
        let list = scene_list(found.headings(), &counts);
        assert_eq!(list.about, "2 scenes, 1 page");
        let line = |heading: &str| SceneLine {
            heading: heading.into(),
            length: "1/8".into(),
        };
        assert_eq!(
            list.scenes,
            [line("EXT. QUAY - DAY"), line("INT. OFFICE - DAY")]
        );
    }
}
