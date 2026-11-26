//! Modules that talk to another folder more than to their own.
//!
//! This is feature envy at file level — the "move this" signal, without needing
//! a function call graph. A module's links are the modules it imports plus the
//! modules that import it. When more of them sit in one other folder than in
//! its own, that folder is the candidate home.
//!
//! It is a prompt, not a verdict, so it is reported and never gated. A shared
//! helper with a single consumer is flagged, and moving it is usually right.
//! An entry point that wires everything together is flagged too, and is usually
//! fine where it is.

use std::collections::BTreeMap;

use super::folders::folder_of;
use super::graph::ModuleGraph;

/// A module with more links into one other folder than into its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MisplacedModule {
    /// The module that looks out of place.
    pub module: String,
    /// Links to modules in its own folder.
    pub own_folder_links: usize,
    /// The folder holding most of its links.
    pub candidate_folder: String,
    /// Links to modules in `candidate_folder`.
    pub candidate_folder_links: usize,
}

/// A single link to another folder is ordinary use, not a pull.
const MIN_LINKS: usize = 2;

fn links_by_folder(graph: &ModuleGraph, module: &str) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();

    for edge in &graph.edges {
        if edge.from != module && edge.to != module {
            continue;
        }

        let other = if edge.from == module {
            &edge.to
        } else {
            &edge.from
        };
        *counts.entry(folder_of(other)).or_default() += 1;
    }

    counts
}

/// The folder holding most of the module's links, first by name on a tie.
fn strongest_folder(counts: &BTreeMap<String, usize>) -> Option<(&String, usize)> {
    counts
        .iter()
        .max_by(|(a_name, a_links), (b_name, b_links)| {
            a_links.cmp(b_links).then_with(|| b_name.cmp(a_name))
        })
        .map(|(folder, links)| (folder, *links))
}

/// Modules pulled harder by another folder than by their own.
///
/// The strongest folder may be the module's own. It is then never flagged: its
/// links cannot outnumber themselves, so the own folder needs no filtering out.
#[must_use]
pub fn misplaced_modules(graph: &ModuleGraph) -> Vec<MisplacedModule> {
    graph
        .modules
        .iter()
        .filter_map(|module| {
            let counts = links_by_folder(graph, module);
            let (candidate_folder, candidate_folder_links) = strongest_folder(&counts)?;
            let own_folder_links = counts.get(&folder_of(module)).copied().unwrap_or(0);

            (candidate_folder_links >= MIN_LINKS && candidate_folder_links > own_folder_links).then(
                || MisplacedModule {
                    module: module.clone(),
                    own_folder_links,
                    candidate_folder: candidate_folder.clone(),
                    candidate_folder_links,
                },
            )
        })
        .collect()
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
    fn a_module_pulled_by_another_folder_is_flagged() {
        let graph = graph(
            &["crate::a::helper", "crate::b::one", "crate::b::two"],
            vec![
                edge("crate::b::one", "crate::a::helper"),
                edge("crate::b::two", "crate::a::helper"),
            ],
        );

        assert_eq!(
            misplaced_modules(&graph),
            vec![MisplacedModule {
                module: "crate::a::helper".to_owned(),
                own_folder_links: 0,
                candidate_folder: "crate::b".to_owned(),
                candidate_folder_links: 2,
            }]
        );
    }

    #[test]
    fn one_link_is_ordinary_use() {
        let graph = graph(
            &["crate::a::helper", "crate::b::one"],
            vec![edge("crate::b::one", "crate::a::helper")],
        );

        assert!(misplaced_modules(&graph).is_empty());
    }

    #[test]
    fn a_module_with_more_links_at_home_stays_put() {
        let graph = graph(
            &["crate::a::one", "crate::a::two", "crate::b::three"],
            vec![
                edge("crate::a::one", "crate::a::two"),
                edge("crate::a::two", "crate::a::one"),
                edge("crate::b::three", "crate::a::one"),
            ],
        );

        assert!(misplaced_modules(&graph).is_empty());
    }

    #[test]
    fn both_import_directions_count() {
        let graph = graph(
            &["crate::a::helper", "crate::b::one", "crate::b::two"],
            vec![
                edge("crate::a::helper", "crate::b::one"),
                edge("crate::b::two", "crate::a::helper"),
            ],
        );

        assert_eq!(misplaced_modules(&graph)[0].candidate_folder_links, 2);
    }
}
