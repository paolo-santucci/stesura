//! The application: the library shelf, the continuous editor of a whole book and
//! its durable save. The specialized paginated widget remains a separately
//! tested spike.

mod about_dialog;
mod accelerators;
#[cfg(feature = "alignment-fonts")]
mod alignment;
mod app_actions;
mod backup_settings;
mod backups;
mod banner_actions;
mod before_input;
mod block_caret;
mod book_commands;
mod book_editor;
mod book_export;
mod book_lifecycle;
mod book_page;
mod book_pane;
mod book_shell;
mod book_watch;
mod bookshelf;
mod box_frame;
mod break_marks;
mod brighter;
mod buffer_render;
mod card_edit;
#[cfg(feature = "cards")]
mod cards;
mod caret_memory;
mod chapter_actions;
mod chapter_heads;
#[cfg(feature = "more-exports")]
mod chapter_import;
mod chapter_label;
#[cfg(feature = "chapter-notes")]
mod chapter_notes;
mod chapter_registry;
mod choice_row;
mod chrome_dimming;
mod close_guard;
mod closing;
mod context_word;
mod corner_status;
mod cover;
#[cfg(feature = "covers")]
mod covers;
mod cut_date;
mod darling_tools;
mod display_lines;
mod edit_actions;
mod edit_bridge;
mod email_draft;
mod embedded_widgets;
mod enter_controller;
mod enter_gesture;
mod error_text;
mod export_dialog;
mod export_file;
mod export_format;
mod export_job;
mod export_page;
mod exported_cover;
mod failure_text;
mod feature_actions;
mod feature_modules;
mod feature_state;
mod find_bar;
mod find_marks;
mod find_origin;
mod find_tools;
#[cfg(feature = "fixture")]
mod fixture_module;
mod flush_pump;
#[cfg(feature = "focus-mode")]
mod focus_mode;
mod folder_check;
mod fonts;
mod footnote_face;
mod footnote_list;
mod footnote_marks;
mod footnote_tools;
#[cfg(feature = "footnotes")]
mod footnotes;
mod format_tags;
mod go_to;
mod go_to_place;
#[cfg(feature = "goals")]
mod goals;
mod hosts;
mod i18n;
mod interface_language;
mod interface_size;
mod key_caps;
#[cfg(feature = "read-aloud")]
mod language_name;
mod layout_memory;
mod library_dir;
mod library_folder;
mod library_text;
#[cfg(feature = "litrpg")]
mod litrpg;
mod look;
mod look_face;
mod look_store;
mod mail_portal;
mod manuscript_import;
mod manuscript_view;
mod margin_pane;
#[cfg(feature = "fixture")]
mod measure;
#[cfg(feature = "fixture")]
mod measure_whole;
#[cfg(feature = "more-exports")]
mod more_exports;
mod navigation_actions;
mod neo_import;
mod note_pages_face;
mod note_popover;
mod note_tools;
mod outline_face;
mod outline_list;
mod outline_paste;
mod output_text;
mod output_tools;
mod page_area;
mod page_glide;
mod page_keys;
mod page_layer;
mod page_menu;
mod page_place;
mod page_spelling;
mod page_stand_in;
mod page_surface;
mod page_theme;
#[cfg(any(feature = "page-views", feature = "screenplay"))]
#[cfg_attr(
    not(feature = "page-views"),
    allow(dead_code, reason = "a screenplay has one of the layouts")
)]
mod paged;
mod paperback_page;
mod paperback_words;
mod paragraph_space;
mod passage_clipboard;
mod placeholder_tools;
#[cfg(feature = "poetry")]
mod poetry;
mod preferences;
mod preview_dialog;
mod project_window;
#[cfg(feature = "read-aloud")]
mod read_aloud;
mod rename_notice;
mod rename_popover;
mod return_to_text;
mod save_banner;
mod scene_lengths;
#[cfg(feature = "screenplay")]
mod screenplay;
mod script_export;
mod section_pane;
mod sections_face;
mod selection_rows;
mod sheet_fill;
mod sheet_geometry;
mod shortcuts_dialog;
mod sketch_field;
mod sketch_notes;
mod sketch_page;
mod smoke;
mod snapshot_page;
mod snapshot_tools;
mod spelling_tools;
mod start;
mod step_render;
mod structure_edit;
mod structure_face;
mod structure_keys;
mod structure_view;
mod structure_writes;
mod style;
mod title_field;
mod title_marks;
mod typed_character;
mod typewriter;
mod typing_correction;
mod undo_toast;
mod unit_focus;
mod view_zoom;
#[cfg(feature = "vim-keys")]
mod vim_keys;
mod welcome;
mod window;
mod window_actions;
mod writing_day;

pub use folder_check::check_library_folder;
pub(crate) use i18n::init;
pub(crate) use library_dir::{parse as parse_launch, usage as usage_text, LaunchOptions};
pub(crate) use smoke::check_italian_locale;
pub use smoke::{keyboard_smoke, smoke};
pub use window::run;

/// `--measure-editor FIXTURE REPORT`: measures the editor on a copy of the
/// fixture library (feature `fixture` only).
#[cfg(feature = "fixture")]
pub fn measure_editor(
    fixture: &std::path::Path,
    report: &std::path::Path,
) -> std::process::ExitCode {
    measure::run(fixture, report)
}

const APP_ID: &str = "io.github.paolo_santucci.Stesura";
