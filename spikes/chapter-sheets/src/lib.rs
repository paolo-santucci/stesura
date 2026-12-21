//! Experiment (a): one sheet per chapter in a single text view.
//!
//! The GTK-free part (fixture, sheet geometry, pixel oracle, latency
//! statistics) is unit-tested with `--no-default-features`. The GUI part is
//! behind the `gui` feature. `stesura-core` is a read-only path dependency.

pub mod fixture;
pub mod latency_stats;
pub mod pixel_oracle;
pub mod sheet_geometry;

/// Exit status when the GTK or libadwaita floor is not met.
pub const EXIT_FLOOR_NOT_MET: i32 = 69;
/// Minimum GTK version (major, minor).
pub const MIN_GTK: (u32, u32) = (4, 22);
/// Minimum libadwaita version (major, minor).
pub const MIN_ADWAITA: (u32, u32) = (1, 9);

/// The runtime libraries are older than the floor of the application.
#[derive(Debug, PartialEq, Eq)]
pub struct FloorError {
    pub gtk: (u32, u32),
    pub adwaita: (u32, u32),
}

/// Compares runtime versions with the floor.
///
/// # Errors
/// [`FloorError`] carrying the found versions; the caller prints it and exits
/// with [`EXIT_FLOOR_NOT_MET`].
pub fn check_floor(gtk: (u32, u32), adwaita: (u32, u32)) -> Result<(), FloorError> {
    if gtk >= MIN_GTK && adwaita >= MIN_ADWAITA {
        return Ok(());
    }
    Err(FloorError { gtk, adwaita })
}

/// Floor check against the libraries loaded in this process.
///
/// # Errors
/// As [`check_floor`].
#[cfg(feature = "gui")]
pub fn check_runtime_floor() -> Result<(), FloorError> {
    check_floor(
        (gtk::major_version(), gtk::minor_version()),
        (adw::major_version(), adw::minor_version()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_met_at_exactly_gtk_4_22_and_adwaita_1_9() {
        assert!(check_floor((4, 22), (1, 9)).is_ok());
        assert!(check_floor((5, 0), (2, 0)).is_ok());
    }

    #[test]
    fn older_gtk_or_adwaita_is_refused_with_exit_code_69() {
        assert_eq!(
            check_floor((4, 21), (1, 9)),
            Err(FloorError {
                gtk: (4, 21),
                adwaita: (1, 9)
            })
        );
        assert!(check_floor((4, 22), (1, 8)).is_err());
        assert_eq!(EXIT_FLOOR_NOT_MET, 69);
    }
}
