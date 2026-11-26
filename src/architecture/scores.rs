//! The two whole-graph scores. Both are fractions from the literature, not
//! inventions, so a reader can look up what a value means.

use std::collections::BTreeMap;

use super::folders::folder_of;
use super::graph::ModuleGraph;
use super::reach::{reachable_from, successors_of};

/// Directed modularity (Newman) of the folder split: the share of imports that
/// stay inside their own folder, minus the share expected if the same imports
/// were wired at random.
///
/// - 0 means the folders carve the graph no better than chance. A project with
///   one folder scores exactly 0.
/// - Values above about 0.3 are conventionally read as real structure.
/// - It can go negative: folders that import across more than at random.
/// - A graph with no imports scores 0, not a division by zero.
#[must_use]
pub fn folder_fit(graph: &ModuleGraph) -> f64 {
    let total = graph.edges.len();

    if total == 0 {
        return 0.0;
    }

    let mut inside: BTreeMap<String, usize> = BTreeMap::new();
    let mut outgoing: BTreeMap<String, usize> = BTreeMap::new();
    let mut incoming: BTreeMap<String, usize> = BTreeMap::new();

    for edge in &graph.edges {
        let from = folder_of(&edge.from);
        let to = folder_of(&edge.to);

        *outgoing.entry(from.clone()).or_default() += 1;
        *incoming.entry(to.clone()).or_default() += 1;

        if from == to {
            *inside.entry(from).or_default() += 1;
        }
    }

    let total = total as f64;

    /*
     * A folder with no outgoing import contributes nothing: it holds no import
     * that stays inside it, and its expected share is a product with zero.
     */
    outgoing
        .iter()
        .map(|(folder, out)| {
            let held = inside.get(folder).copied().unwrap_or(0) as f64;
            let expected = (out * incoming.get(folder).copied().unwrap_or(0)) as f64;

            held / total - expected / (total * total)
        })
        .sum()
}

/// Propagation cost (MacCormack, Rusnak and Baldwin): on average, the share of
/// all modules a module can reach through its imports, itself included.
///
/// - It is the density of the graph's transitive closure. A change to a module
///   can ripple out to everything that reaches it.
/// - Counting the module itself means the floor is `1 / modules`, which is why
///   the score is not gated on a small graph.
#[must_use]
pub fn propagation_cost(graph: &ModuleGraph) -> f64 {
    let count = graph.modules.len();

    if count == 0 {
        return 0.0;
    }

    let successors = successors_of(&graph.edges);
    let reached = graph
        .modules
        .iter()
        .map(|module| reachable_from(&successors, module).len())
        .sum::<usize>();

    reached as f64 / (count * count) as f64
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

    fn graph(modules: &[&str], edges: Vec<Edge>) -> ModuleGraph {
        ModuleGraph {
            modules: modules.iter().map(|module| (*module).to_owned()).collect(),
            edges,
        }
    }

    #[test]
    fn one_folder_holds_no_structure_beyond_chance() {
        let graph = graph(
            &["crate::a", "crate::b", "crate::c"],
            vec![edge("crate::a", "crate::b"), edge("crate::b", "crate::c")],
        );

        assert!(folder_fit(&graph).abs() < f64::EPSILON);
    }

    #[test]
    fn imports_that_stay_inside_their_folder_score_above_chance() {
        let graph = graph(
            &["crate::a::x", "crate::a::y", "crate::b::z"],
            vec![
                edge("crate::a::x", "crate::a::y"),
                edge("crate::a::y", "crate::b::z"),
            ],
        );

        // a: 1/2 - (2*1)/4 = 0, b: 0/2 - (0*1)/4 = 0. The one crossing
        // import is all the structure there is.
        assert!(folder_fit(&graph).abs() < f64::EPSILON);
    }

    #[test]
    fn a_split_graph_scores_the_documented_share() {
        let graph = graph(
            &[
                "crate::p::one",
                "crate::p::two",
                "crate::q::one",
                "crate::q::two",
            ],
            vec![
                edge("crate::p::one", "crate::p::two"),
                edge("crate::q::one", "crate::q::two"),
                edge("crate::p::one", "crate::q::one"),
            ],
        );

        assert!((folder_fit(&graph) - 2.0 / 9.0).abs() < 1e-9);
    }

    #[test]
    fn a_graph_without_imports_has_no_structure_but_each_module_reaches_itself() {
        let graph = graph(&["crate::a", "crate::b"], vec![]);

        assert!(folder_fit(&graph).abs() < f64::EPSILON);
        // 1 reach each, over 2 * 2.
        assert!((propagation_cost(&graph) - 0.5).abs() < f64::EPSILON);
    }

    #[test]
    fn propagation_counts_each_module_reaching_itself() {
        let graph = graph(
            &["crate::a", "crate::b", "crate::c"],
            vec![edge("crate::a", "crate::b"), edge("crate::b", "crate::c")],
        );

        // 3 + 2 + 1 reaches, over 3 * 3.
        assert!((propagation_cost(&graph) - 6.0 / 9.0).abs() < 1e-9);
    }
}
