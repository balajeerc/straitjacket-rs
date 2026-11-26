//! The module graph, read out of this crate's own source.
//!
//! There is no `dependency-cruiser` for Rust above this template's dependency
//! bar, so the graph is built here instead. It has to be derived rather than
//! imported: `cargo metadata` knows crates, not modules. The `use` syntax is
//! parsed by [`super::imports`]; this module maps files to modules and joins
//! the edges.
//!
//! Two kinds of edge are recorded, because both couple two modules:
//!
//! - `mod child;` — the parent owns the child, and compiles it;
//! - `use path;` — the module names the imported module's items.
//!
//! Only paths that resolve to a module this crate owns become edges. A path to
//! an external crate, or to an item whose module has been excluded, is dropped,
//! so every edge joins two modules this project scores.
//!
//! Excluded from the graph: `src/bin/`. Each file there is its own crate root,
//! an entry-point shell rather than a module of the library, and it is excluded
//! from coverage and mutation for the same reason. Tests are excluded by only
//! reading `src/`.

use std::collections::BTreeSet;

use super::imports::{imported_paths, is_ancestor, resolve, strip_visibility};

/// One dependency: `from` imports `to`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edge {
    /// The importing module.
    pub from: String,
    /// The imported module.
    pub to: String,
}

/// The modules this crate owns, and the imports between them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModuleGraph {
    /// Every module path, sorted.
    pub modules: Vec<String>,
    /// Every distinct edge, sorted by source then target.
    pub edges: Vec<Edge>,
}

/// The module path of a source file, relative to the crate root.
///
/// `src/lib.rs` and `src/main.rs` are the crate root, `src/a/b.rs` is
/// `crate::a::b`, and `src/a/b/mod.rs` is `crate::a::b`. `None` means the file
/// is not part of the library: a path outside `src/`, or a `src/bin/` shell.
#[must_use]
pub fn module_path(file: &str) -> Option<String> {
    let relative = file.strip_prefix("src/")?.strip_suffix(".rs")?;

    if relative.starts_with("bin/") {
        return None;
    }

    let stripped = relative.strip_suffix("/mod").unwrap_or(relative);

    if stripped == "lib" || stripped == "main" {
        return Some("crate".to_owned());
    }

    Some(format!("crate::{}", stripped.replace('/', "::")))
}

/// Build the graph from `(file, source)` pairs, paths relative to the crate.
///
/// Self-imports and repeated imports collapse: a score counts which modules
/// depend on which, not how many statements say so.
#[must_use]
pub fn graph_from_sources(sources: &[(String, String)]) -> ModuleGraph {
    let owned = sources
        .iter()
        .filter_map(|(file, source)| module_path(file).map(|module| (module, source.as_str())))
        .collect::<Vec<_>>();
    let known = owned
        .iter()
        .map(|(module, _)| module.clone())
        .collect::<BTreeSet<_>>();
    let mut edges = BTreeSet::new();

    for (module, source) in &owned {
        collect_edges(module, source, &known, &mut edges);
    }

    ModuleGraph {
        modules: known.into_iter().collect(),
        edges: edges.into_iter().collect(),
    }
}

fn collect_edges(module: &str, source: &str, known: &BTreeSet<String>, edges: &mut BTreeSet<Edge>) {
    for child in declared_modules(source) {
        note_edge(module, &format!("{module}::{child}"), known, edges);
    }

    for path in imported_paths(source) {
        if let Some(target) = resolve(&path, module, known) {
            note_edge(module, &target, known, edges);
        }
    }
}

fn note_edge(from: &str, to: &str, known: &BTreeSet<String>, edges: &mut BTreeSet<Edge>) {
    // An import of a parent module is already recorded by the `mod` edge that
    // makes the child a module at all. Counting it too would turn every inline
    // test module's `use super::*;` into a folder cycle between a module and
    // its own parent.
    if from != to && !is_ancestor(to, from) && known.contains(to) {
        edges.insert(Edge {
            from: from.to_owned(),
            to: to.to_owned(),
        });
    }
}

/// The child modules a source file declares with `mod child;`.
fn declared_modules(source: &str) -> Vec<String> {
    source.lines().filter_map(module_declaration).collect()
}

fn module_declaration(line: &str) -> Option<String> {
    let rest = strip_visibility(line).strip_prefix("mod ")?;
    let rest = rest.trim_start();
    let name = rest
        .chars()
        .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
        .collect::<String>();

    if name.is_empty() {
        return None;
    }

    rest[name.len()..]
        .trim_start()
        .starts_with(';')
        .then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(file, source)| ((*file).to_owned(), (*source).to_owned()))
            .collect()
    }

    fn edge(from: &str, to: &str) -> Edge {
        Edge {
            from: from.to_owned(),
            to: to.to_owned(),
        }
    }

    #[test]
    fn module_paths_follow_the_file_tree() {
        assert_eq!(module_path("src/lib.rs"), Some("crate".to_owned()));
        assert_eq!(module_path("src/main.rs"), Some("crate".to_owned()));
        assert_eq!(module_path("src/env.rs"), Some("crate::env".to_owned()));
        assert_eq!(
            module_path("src/architecture/graph.rs"),
            Some("crate::architecture::graph".to_owned())
        );
        assert_eq!(
            module_path("src/a/b/mod.rs"),
            Some("crate::a::b".to_owned())
        );
        assert_eq!(module_path("src/bin/tool.rs"), None);
        assert_eq!(module_path("tests/smoke.rs"), None);
    }

    #[test]
    fn a_mod_declaration_joins_parent_and_child() {
        let graph = graph_from_sources(&sources(&[
            ("src/lib.rs", "pub mod env;\nmod logger;\n"),
            ("src/env.rs", ""),
            ("src/logger.rs", ""),
        ]));

        assert_eq!(
            graph.edges,
            vec![edge("crate", "crate::env"), edge("crate", "crate::logger")]
        );
    }

    #[test]
    fn a_use_lands_on_the_module_that_holds_the_item() {
        let graph = graph_from_sources(&sources(&[
            (
                "src/lib.rs",
                "pub mod env;\npub mod env_utils;\nuse env::Env;\n",
            ),
            (
                "src/env.rs",
                "use crate::env_utils::format_issues;\nuse anyhow::anyhow;\n",
            ),
            ("src/env_utils.rs", ""),
        ]));

        assert!(graph.edges.contains(&edge("crate", "crate::env")));
        assert!(
            graph
                .edges
                .contains(&edge("crate::env", "crate::env_utils"))
        );
        assert!(
            graph.edges.iter().all(|edge| edge.to.starts_with("crate")),
            "an external import must not become an edge"
        );
    }

    #[test]
    fn duplicates_and_self_imports_collapse() {
        let graph = graph_from_sources(&sources(&[
            ("src/lib.rs", "mod env;\nmod env;\nuse crate::env;\n"),
            ("src/env.rs", "use crate::env::Env;\n"),
        ]));

        assert_eq!(graph.edges, vec![edge("crate", "crate::env")]);
    }

    #[test]
    fn an_import_of_a_parent_module_is_not_a_second_edge() {
        let graph = graph_from_sources(&sources(&[
            ("src/lib.rs", "pub mod architecture;\n"),
            ("src/architecture.rs", "pub mod child;\n"),
            (
                "src/architecture/child.rs",
                "use super::Thing;\n#[cfg(test)]\nmod tests { use super::*; }\n",
            ),
        ]));

        assert!(
            !graph
                .edges
                .contains(&edge("crate::architecture::child", "crate::architecture"))
        );
    }

    #[test]
    fn a_comment_naming_use_is_not_a_statement() {
        let graph = graph_from_sources(&sources(&[
            ("src/lib.rs", "pub mod env;\npub mod other;\n"),
            ("src/other.rs", "// use crate::env;\n"),
        ]));

        assert!(graph.edges.contains(&edge("crate", "crate::other")));
        assert!(!graph.edges.contains(&edge("crate::other", "crate::env")));
    }
}
