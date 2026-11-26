//! Every score and finding for one module graph, computed once. The gate judges
//! it and the report renders it; neither recomputes anything.

use super::fan::{Fan, fan_of};
use super::folders::{FolderLink, folder_cycles, folder_links};
use super::graph::ModuleGraph;
use super::misplaced::{MisplacedModule, misplaced_modules};
use super::scores::{folder_fit, propagation_cost};

/// The scores and evidence for one graph.
#[derive(Clone, Debug, PartialEq)]
pub struct Analysis {
    /// The graph every figure below was computed from.
    pub graph: ModuleGraph,
    /// `scores::folder_fit` of `graph`.
    pub folder_fit: f64,
    /// `scores::propagation_cost` of `graph`.
    pub propagation_cost: f64,
    /// Fan-in and fan-out of every module.
    pub fans: Vec<Fan>,
    /// Every cross-folder import, grouped by folder pair.
    pub links: Vec<FolderLink>,
    /// Folders that import each other.
    pub folder_cycles: Vec<Vec<String>>,
    /// Modules pulled harder by another folder.
    pub misplaced: Vec<MisplacedModule>,
}

/// Analyse a graph, or say why it cannot be scored.
///
/// An empty graph is an error, not a tidy codebase. A scan that found no
/// modules scores every fraction as zero or perfect, which reads as a clean
/// result for a source tree nobody looked at.
///
/// # Errors
///
/// Returns a message when `graph` holds no modules.
pub fn analyse(graph: ModuleGraph) -> Result<Analysis, String> {
    if graph.modules.is_empty() {
        return Err("The source scan found no modules, so there is nothing to score.".to_owned());
    }

    let links = folder_links(&graph);
    let cycles = folder_cycles(&links);

    Ok(Analysis {
        folder_fit: folder_fit(&graph),
        propagation_cost: propagation_cost(&graph),
        fans: fan_of(&graph),
        links,
        folder_cycles: cycles,
        misplaced: misplaced_modules(&graph),
        graph,
    })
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

    #[test]
    fn an_empty_graph_is_refused() {
        let result = analyse(ModuleGraph::default());

        assert!(result.is_err());
    }

    #[test]
    fn every_figure_is_derived_from_the_one_graph() {
        let graph = ModuleGraph {
            modules: ["crate::a::x", "crate::a::y", "crate::b::z"]
                .iter()
                .map(|module| (*module).to_owned())
                .collect(),
            edges: vec![
                edge("crate::a::x", "crate::a::y"),
                edge("crate::a::y", "crate::b::z"),
            ],
        };
        let analysis = analyse(graph.clone()).unwrap_or_else(|err| unreachable!("{err}"));

        assert_eq!(analysis.graph, graph);
        assert_eq!(analysis.fans.len(), 3);
        assert_eq!(analysis.links.len(), 1);
        assert!(analysis.misplaced.is_empty());
        assert!(analysis.folder_cycles.is_empty());
    }
}
