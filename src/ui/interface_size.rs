//! The size of the interface (OPT-02): a factor on top of the text size that the
//! author chose in the system settings, which stays the starting point.
//!
//! GTK and libadwaita size text, and the lengths that go with it, by the resolution
//! of the type. The page follows, as it does with the system's own setting.

use super::look;

const RESOLUTION: &str = "gtk-xft-dpi";

/// Gives the application the size in use, now and after each change, for as long as
/// `window` lives. Does nothing without a display.
///
/// While the size is not 100 %, a change of the system's text size is taken at the
/// next start or the next choice here: GTK does not tell of it then.
pub(super) fn follow(window: &adw::ApplicationWindow) {
    apply();
    look::connect_changed(window, |_| apply());
}

fn apply() {
    let Some(settings) = gtk::Settings::default() else {
        return;
    };
    let factor = look::current().device.interface_size.factor();
    // Back to the value of the system, which is what the factor is for.
    settings.reset_property(RESOLUTION);
    let system = settings.gtk_xft_dpi();
    // Without a value there is nothing to multiply.
    if system <= 0 || (factor - 1.0).abs() < f64::EPSILON {
        return;
    }
    settings.set_gtk_xft_dpi((f64::from(system) * factor).round() as i32);
}
