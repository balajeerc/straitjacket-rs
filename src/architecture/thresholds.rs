//! Architecture gate thresholds.
//!
//! What each score means is in `src/architecture/`. Each number is a ratchet,
//! like the coverage floor: tighten it as the codebase earns it, never loosen
//! it to get a commit through. The two percentages are starting points rather
//! than measurements — calibrate them once the project has real code.
//!
//! `agent_rules/02-coding-guidelines.md` quotes every number here, and
//! `tests/drift_guard.rs` holds the two in step.

use super::gate::Thresholds;

/// Folder fit and propagation cost are gated from this many modules up.
pub const MIN_MODULES: usize = 20;

/// Floor for folder fit, in percent.
pub const MIN_FOLDER_FIT: i32 = 30;

/// Ceiling for propagation cost, in percent.
pub const MAX_PROPAGATION_COST: i32 = 35;

/// Ceiling for the number of this project's modules one module imports.
pub const MAX_FAN_OUT: usize = 15;

/// The thresholds the gate and the report read.
pub const THRESHOLDS: Thresholds = Thresholds {
    min_modules: MIN_MODULES,
    min_folder_fit: MIN_FOLDER_FIT,
    max_propagation_cost: MAX_PROPAGATION_COST,
    max_fan_out: MAX_FAN_OUT,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::architecture::gate::percent;

    #[test]
    fn the_thresholds_are_the_documented_starting_points() {
        assert_eq!(THRESHOLDS.min_modules, 20);
        assert_eq!(THRESHOLDS.min_folder_fit, 30);
        assert_eq!(THRESHOLDS.max_propagation_cost, 35);
        assert_eq!(THRESHOLDS.max_fan_out, 15);
    }

    #[test]
    fn the_percentages_compare_as_whole_numbers() {
        assert_eq!(percent(f64::from(MIN_FOLDER_FIT) / 100.0), MIN_FOLDER_FIT);
    }
}
