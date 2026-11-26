//! Fan-in and fan-out: how many of this project's modules import a module, and
//! how many it imports.
//!
//! - High fan-out is a module that knows about too much — often a "god" module,
//!   though a composition root that wires the app together is high by design.
//! - High fan-in is normal for a stable utility. High fan-in on a module that
//!   also imports a lot is a fragile hub: it changes often and everything feels
//!   it.

use super::graph::ModuleGraph;

/// One module's fan-in and fan-out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fan {
    /// The module measured.
    pub module: String,
    /// How many of this project's modules import it.
    pub fan_in: usize,
    /// How many of this project's modules it imports.
    pub fan_out: usize,
}

/// Which count `highest` ranks by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    /// Incoming imports.
    FanIn,
    /// Outgoing imports.
    FanOut,
}

/// Every module's fan-in and fan-out, in module order.
#[must_use]
pub fn fan_of(graph: &ModuleGraph) -> Vec<Fan> {
    graph
        .modules
        .iter()
        .map(|module| Fan {
            module: module.clone(),
            fan_in: graph.edges.iter().filter(|edge| edge.to == *module).count(),
            fan_out: graph
                .edges
                .iter()
                .filter(|edge| edge.from == *module)
                .count(),
        })
        .collect()
}

/// Martin's instability, `fan_out / (fan_in + fan_out)`: 0 for a module that
/// only gets imported, 1 for one that only imports. A module with neither is 0.
#[must_use]
pub fn instability(fan: &Fan) -> f64 {
    let total = fan.fan_in + fan.fan_out;

    if total == 0 {
        0.0
    } else {
        fan.fan_out as f64 / total as f64
    }
}

/// The `count` highest by `measure`, ties in module order. Zeros are not
/// outliers.
#[must_use]
pub fn highest(fans: &[Fan], measure: Measure, count: usize) -> Vec<Fan> {
    let value = |fan: &Fan| match measure {
        Measure::FanIn => fan.fan_in,
        Measure::FanOut => fan.fan_out,
    };
    let mut ranked = fans
        .iter()
        .filter(|fan| value(fan) > 0)
        .cloned()
        .collect::<Vec<_>>();

    ranked.sort_by(|a, b| {
        value(b)
            .cmp(&value(a))
            .then_with(|| a.module.cmp(&b.module))
    });
    ranked.truncate(count);
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::architecture::graph::Edge;

    fn edge(from: &str, to: &str) -> Edge {
        Edge {
            from: from.to_owned(),
            to: to.to_owned(),
        }
    }

    fn graph() -> ModuleGraph {
        ModuleGraph {
            modules: ["crate::a", "crate::b", "crate::c"]
                .iter()
                .map(|module| (*module).to_owned())
                .collect(),
            edges: vec![edge("crate::a", "crate::b"), edge("crate::a", "crate::c")],
        }
    }

    #[test]
    fn every_module_gets_both_counts() {
        let fans = fan_of(&graph());

        assert_eq!(
            fans,
            vec![
                Fan {
                    module: "crate::a".to_owned(),
                    fan_in: 0,
                    fan_out: 2
                },
                Fan {
                    module: "crate::b".to_owned(),
                    fan_in: 1,
                    fan_out: 0
                },
                Fan {
                    module: "crate::c".to_owned(),
                    fan_in: 1,
                    fan_out: 0
                },
            ]
        );
    }

    #[test]
    fn instability_runs_from_imported_to_importing() {
        let fans = fan_of(&graph());

        assert!((instability(&fans[0]) - 1.0).abs() < f64::EPSILON);
        assert!(instability(&fans[1]).abs() < f64::EPSILON);
        let isolated = Fan {
            module: "crate::d".to_owned(),
            fan_in: 0,
            fan_out: 0,
        };
        assert!(instability(&isolated).abs() < f64::EPSILON);
    }

    #[test]
    fn a_module_that_only_imports_has_instability_one() {
        let fan = Fan {
            module: "crate::root".to_owned(),
            fan_in: 0,
            fan_out: 3,
        };

        assert!((instability(&fan) - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn outliers_skip_zeros_and_rank_by_measure() {
        let fans = fan_of(&graph());
        let out = highest(&fans, Measure::FanOut, 5);
        let inn = highest(&fans, Measure::FanIn, 1);

        assert_eq!(out.len(), 1);
        assert_eq!(out[0].module, "crate::a");
        assert_eq!(inn[0].module, "crate::b");
    }

    #[test]
    fn ties_are_broken_by_module_name() {
        let fans = fan_of(&graph());
        let inn = highest(&fans, Measure::FanIn, 2);

        assert_eq!(inn[0].module, "crate::b");
        assert_eq!(inn[1].module, "crate::c");
    }
}
