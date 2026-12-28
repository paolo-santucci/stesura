//! A row with a few short choices side by side, one of which is in use.

use adw::prelude::*;

/// Builds the row called `title`; `used` is the place of the choice in use. `chosen` runs
/// with each choice the author makes.
pub(super) fn choice_row<T: Copy + 'static>(
    title: &str,
    choices: Vec<(T, String)>,
    used: usize,
    chosen: impl Fn(T) + 'static,
) -> adw::ActionRow {
    let group = adw::ToggleGroup::builder()
        .valign(gtk::Align::Center)
        .build();
    for (_, name) in &choices {
        group.add(adw::Toggle::builder().label(name).build());
    }
    group.set_active(u32::try_from(used).unwrap_or(0));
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
