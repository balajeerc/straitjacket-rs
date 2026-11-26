//! The folder view of the module graph.
//!
//! A module's folder is the directory that directly holds it. Nested folders
//! are separate folders: `crate::orders::api` and `crate::orders` are two, not
//! one. That is the finest split the module tree makes, and so the one that
//! says most about whether the tree was laid out with the imports in mind.

use std::collections::BTreeSet;

use super::graph::{Edge, ModuleGraph};
use super::reach::{reachable_from, successors_of};

/// The folder directly holding a module. The crate root counts as `crate`.
#[must_use]
pub fn folder_of(module: &str) -> String {
    module
        .rfind("::")
        .map_or_else(|| "crate".to_owned(), |index| module[..index].to_owned())
}

/// Every import from one folder into another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderLink {
    /// The importing folder.
    pub from: String,
    /// The imported folder.
    pub to: String,
    /// The module edges this pair carries.
    pub edges: Vec<Edge>,
}

/// The imports that cross a folder line, grouped by folder pair, busiest first.
#[must_use]
pub fn folder_links(graph: &ModuleGraph) -> Vec<FolderLink> {
    let mut links: Vec<FolderLink> = Vec::new();

    for edge in &graph.edges {
        let from = folder_of(&edge.from);
        let to = folder_of(&edge.to);

        if from == to {
            continue;
        }

        match links
            .iter_mut()
            .find(|link| link.from == from && link.to == to)
        {
            Some(link) => link.edges.push(edge.clone()),
            None => links.push(FolderLink {
                from,
                to,
                edges: vec![edge.clone()],
            }),
        }
    }

    links.sort_by(|a, b| {
        b.edges
            .len()
            .cmp(&a.edges.len())
            .then_with(|| a.from.cmp(&b.from))
            .then_with(|| a.to.cmp(&b.to))
    });

    links
}

/// Groups of folders that import each other, directly or round a longer loop.
///
/// No module-level cycle is needed for one of these: `a::x` → `b::y` and
/// `b::z` → `a::w` is a folder cycle between four modules that never form a
/// loop. It means neither folder can be understood, moved or extracted without
/// the other.
#[must_use]
pub fn folder_cycles(links: &[FolderLink]) -> Vec<Vec<String>> {
    let edges = links
        .iter()
        .map(|link| Edge {
            from: link.from.clone(),
            to: link.to.clone(),
        })
        .collect::<Vec<_>>();
    let successors = successors_of(&edges);
    let folders = edges
        .iter()
        .flat_map(|edge| [edge.from.clone(), edge.to.clone()])
        .collect::<BTreeSet<_>>();
    let reaches = folders
        .iter()
        .map(|folder| (folder.clone(), reachable_from(&successors, folder)))
        .collect::<Vec<_>>();

    reaches
        .iter()
        .filter_map(|(folder, reach)| {
            let mut cycle = reaches
                .iter()
                .filter(|(other, other_reach)| {
                    reach.contains(other) && other_reach.contains(folder)
                })
                .map(|(other, _)| other.clone())
                .collect::<Vec<_>>();

            // Every member finds the same cycle; only its first member reports it.
            cycle.sort();
            (cycle.len() > 1 && cycle.first() == Some(folder)).then_some(cycle)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(from: &str, to: &str) -> Edge {
        Edge {
            from: from.to_owned(),
            to: to.to_owned(),
        }
    }

    fn link(edges: Vec<Edge>) -> FolderLink {
        FolderLink {
            from: folder_of(&edges[0].from),
            to: folder_of(&edges[0].to),
            edges,
        }
    }

    #[test]
    fn a_folder_is_the_last_path_segment_removed() {
        assert_eq!(folder_of("crate"), "crate");
        assert_eq!(folder_of("crate::env"), "crate");
        assert_eq!(folder_of("crate::orders::api"), "crate::orders");
    }

    #[test]
    fn only_crossing_imports_become_links() {
        let graph = ModuleGraph {
            modules: vec![],
            edges: vec![
                edge("crate::a::x", "crate::a::y"),
                edge("crate::a::x", "crate::b::z"),
                edge("crate::a::w", "crate::b::z"),
            ],
        };
        let links = folder_links(&graph);

        assert_eq!(links.len(), 1);
        assert_eq!(links[0].from, "crate::a");
        assert_eq!(links[0].to, "crate::b");
        assert_eq!(links[0].edges.len(), 2);
    }

    #[test]
    fn links_are_busiest_first_then_by_name() {
        let graph = ModuleGraph {
            modules: vec![],
            edges: vec![
                edge("crate::z::a", "crate::y::b"),
                edge("crate::a::x", "crate::b::y"),
                edge("crate::a::w", "crate::b::z"),
            ],
        };
        let links = folder_links(&graph);

        assert_eq!(links[0].from, "crate::a");
        assert_eq!(links[1].from, "crate::z");
    }

    #[test]
    fn two_folders_importing_each_other_are_one_cycle() {
        let links = vec![
            link(vec![edge("crate::a::x", "crate::b::y")]),
            link(vec![edge("crate::b::z", "crate::a::w")]),
        ];

        assert_eq!(
            folder_cycles(&links),
            vec![vec!["crate::a".to_owned(), "crate::b".to_owned()]]
        );
    }

    #[test]
    fn a_one_way_import_is_not_a_cycle() {
        let links = vec![link(vec![edge("crate::a::x", "crate::b::y")])];

        assert!(folder_cycles(&links).is_empty());
    }

    #[test]
    fn a_longer_loop_is_reported_once() {
        let links = vec![
            link(vec![edge("crate::a::x", "crate::b::y")]),
            link(vec![edge("crate::b::z", "crate::c::w")]),
            link(vec![edge("crate::c::v", "crate::a::u")]),
        ];

        assert_eq!(
            folder_cycles(&links),
            vec![vec![
                "crate::a".to_owned(),
                "crate::b".to_owned(),
                "crate::c".to_owned()
            ]]
        );
    }
}
