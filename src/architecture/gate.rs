//! The architecture gate: which scores fail `just check`, and at what values.
//!
//! - Folder cycles and fan-out are counts, meaningful at any size. They are
//!   always gated.
//! - Folder fit and propagation cost are statistics. On a handful of modules
//!   they swing wildly with one import, so they are gated only from
//!   `min_modules` up. Below that they are still reported.
//! - Fractions are compared as whole percentages, the same figure the report
//!   prints, so a breach never shows a value that looks like it passes.

use super::analysis::Analysis;

/// The architecture gate's thresholds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thresholds {
    /// Folder fit and propagation cost are gated from this many modules up.
    pub min_modules: usize,
    /// Floor for folder fit, in percent.
    pub min_folder_fit: i32,
    /// Ceiling for propagation cost, in percent.
    pub max_propagation_cost: i32,
    /// Ceiling for the number of this project's modules one module imports.
    pub max_fan_out: usize,
}

/// A fraction as the whole percentage the report prints.
#[must_use]
pub fn percent(fraction: f64) -> i32 {
    (fraction * 100.0).round() as i32
}

/// Whether this graph is large enough for the two statistics to mean anything.
#[must_use]
pub fn scores_are_gated(analysis: &Analysis, thresholds: &Thresholds) -> bool {
    analysis.graph.modules.len() >= thresholds.min_modules
}

fn statistic_breaches(analysis: &Analysis, thresholds: &Thresholds) -> Vec<String> {
    let folder_fit = percent(analysis.folder_fit);
    let propagation_cost = percent(analysis.propagation_cost);
    let mut found = Vec::new();

    if folder_fit < thresholds.min_folder_fit {
        found.push(format!(
            "Folder fit is {folder_fit}%, below the {}% floor.",
            thresholds.min_folder_fit
        ));
    }

    if propagation_cost > thresholds.max_propagation_cost {
        found.push(format!(
            "Propagation cost is {propagation_cost}%, above the {}% ceiling.",
            thresholds.max_propagation_cost
        ));
    }

    found
}

fn folder_list(cycle: &[String]) -> String {
    cycle
        .iter()
        .map(|folder| format!("`{folder}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// One line per breach, in the order the report lists the scores. Empty means
/// pass.
#[must_use]
pub fn breaches(analysis: &Analysis, thresholds: &Thresholds) -> Vec<String> {
    let statistics = if scores_are_gated(analysis, thresholds) {
        statistic_breaches(analysis, thresholds)
    } else {
        Vec::new()
    };

    statistics
        .into_iter()
        .chain(
            analysis
                .fans
                .iter()
                .filter(|fan| fan.fan_out > thresholds.max_fan_out)
                .map(|fan| {
                    format!(
                        "`{}` imports {} modules, above the {} ceiling.",
                        fan.module, fan.fan_out, thresholds.max_fan_out
                    )
                }),
        )
        .chain(
            analysis
                .folder_cycles
                .iter()
                .map(|cycle| format!("Folders import each other: {}.", folder_list(cycle))),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::architecture::analysis::analyse;
    use crate::architecture::graph::{Edge, ModuleGraph};

    fn edge(from: &str, to: &str) -> Edge {
        Edge {
            from: from.to_owned(),
            to: to.to_owned(),
        }
    }

    fn analysis(modules: &[&str], edges: Vec<Edge>) -> Analysis {
        let graph = ModuleGraph {
            modules: modules.iter().map(|module| (*module).to_owned()).collect(),
            edges,
        };

        analyse(graph).unwrap_or_else(|err| unreachable!("{err}"))
    }

    fn thresholds() -> Thresholds {
        Thresholds {
            min_modules: 3,
            min_folder_fit: 30,
            max_propagation_cost: 35,
            max_fan_out: 1,
        }
    }

    #[test]
    fn percentages_are_whole_numbers() {
        assert_eq!(percent(0.335), 34);
        assert_eq!(percent(-0.125), -13);
        assert_eq!(percent(0.0), 0);
    }

    #[test]
    fn fan_out_is_gated_at_any_size() {
        let analysis = analysis(
            &["crate::a", "crate::b", "crate::c"],
            vec![edge("crate::a", "crate::b"), edge("crate::a", "crate::c")],
        );

        let thresholds = Thresholds {
            min_modules: 99,
            ..thresholds()
        };

        assert_eq!(
            breaches(&analysis, &thresholds),
            vec!["`crate::a` imports 2 modules, above the 1 ceiling.".to_owned()]
        );
    }

    #[test]
    fn the_statistics_are_left_alone_below_min_modules() {
        let analysis = analysis(
            &["crate::a::x", "crate::a::y", "crate::b::z"],
            vec![
                edge("crate::a::x", "crate::a::y"),
                edge("crate::a::x", "crate::b::z"),
            ],
        );
        let thresholds = Thresholds {
            min_modules: 10,
            min_folder_fit: 99,
            max_propagation_cost: 0,
            max_fan_out: 15,
        };

        assert!(breaches(&analysis, &thresholds).is_empty());
        assert!(!scores_are_gated(&analysis, &thresholds));
    }

    #[test]
    fn a_low_folder_fit_is_a_breach_once_gated() {
        let analysis = analysis(
            &["crate::a::x", "crate::a::y", "crate::b::z"],
            vec![
                edge("crate::a::x", "crate::a::y"),
                edge("crate::a::y", "crate::b::z"),
            ],
        );
        let thresholds = Thresholds {
            min_modules: 3,
            min_folder_fit: 30,
            max_propagation_cost: 100,
            max_fan_out: 15,
        };

        assert_eq!(
            breaches(&analysis, &thresholds),
            vec!["Folder fit is 0%, below the 30% floor.".to_owned()]
        );
    }

    #[test]
    fn a_high_propagation_cost_is_a_breach_once_gated() {
        let analysis = analysis(
            &["crate::a", "crate::b", "crate::c"],
            vec![edge("crate::a", "crate::b"), edge("crate::b", "crate::c")],
        );
        let thresholds = Thresholds {
            min_modules: 3,
            min_folder_fit: 0,
            max_propagation_cost: 60,
            max_fan_out: 15,
        };

        assert_eq!(
            breaches(&analysis, &thresholds),
            vec!["Propagation cost is 67%, above the 60% ceiling.".to_owned()]
        );
    }

    #[test]
    fn a_folder_cycle_is_named_in_the_breach() {
        let analysis = analysis(
            &["crate::a::x", "crate::a::y", "crate::b::x", "crate::b::y"],
            vec![
                edge("crate::a::x", "crate::b::x"),
                edge("crate::b::y", "crate::a::y"),
            ],
        );
        let thresholds = Thresholds {
            min_modules: 99,
            min_folder_fit: 0,
            max_propagation_cost: 100,
            max_fan_out: 15,
        };

        assert_eq!(
            breaches(&analysis, &thresholds),
            vec!["Folders import each other: `crate::a`, `crate::b`.".to_owned()]
        );
    }
}
