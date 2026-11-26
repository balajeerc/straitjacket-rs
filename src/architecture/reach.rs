//! Reachability over a directed graph, shared by the module and folder views.
//!
//! Both graphs are small — one node per module or per folder — so a plain
//! breadth-first walk from every node is fast enough, and far easier to trust
//! than a cleverer algorithm.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::graph::Edge;

/// The nodes each node has an edge to.
pub type Successors = BTreeMap<String, Vec<String>>;

/// Group edges by their source, keeping every target.
#[must_use]
pub fn successors_of(edges: &[Edge]) -> Successors {
    let mut successors = Successors::new();

    for edge in edges {
        successors
            .entry(edge.from.clone())
            .or_default()
            .push(edge.to.clone());
    }

    successors
}

/// Every node `start` can reach by following edges, `start` itself included.
#[must_use]
pub fn reachable_from(successors: &Successors, start: &str) -> BTreeSet<String> {
    let mut reached = BTreeSet::from([start.to_owned()]);
    let mut queue = VecDeque::from([start.to_owned()]);

    while let Some(node) = queue.pop_front() {
        for next in successors.get(&node).into_iter().flatten() {
            if reached.insert(next.clone()) {
                queue.push_back(next.clone());
            }
        }
    }

    reached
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

    #[test]
    fn a_walk_reaches_everything_downstream_of_a_node() {
        let successors = successors_of(&[
            edge("a", "b"),
            edge("b", "c"),
            edge("c", "a"),
            edge("d", "c"),
        ]);

        assert_eq!(
            reachable_from(&successors, "a"),
            BTreeSet::from(["a".to_owned(), "b".to_owned(), "c".to_owned()])
        );
    }

    #[test]
    fn a_node_with_no_outgoing_edge_reaches_only_itself() {
        let successors = successors_of(&[edge("a", "b")]);

        assert_eq!(
            reachable_from(&successors, "b"),
            BTreeSet::from(["b".to_owned()])
        );
    }

    #[test]
    fn a_diamond_is_walked_once_per_node() {
        let successors = successors_of(&[
            edge("a", "b"),
            edge("a", "c"),
            edge("b", "d"),
            edge("c", "d"),
        ]);

        assert_eq!(reachable_from(&successors, "a").len(), 4);
    }
}
