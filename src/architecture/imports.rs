//! The `use` statements of a Rust source file, as paths this crate can resolve.
//!
//! Rust has no dependency-cruiser above the dependency bar, so the graph
//! scanner reads the syntax directly. This module handles one half of that: it
//! finds every `use` statement, expands brace groups and aliases, and resolves
//! the result against the modules the crate owns.
//!
//! It is a line scanner, not a parser. The forms the crate writes are covered:
//! `pub use`, `use`, multi-line brace groups, globs and `as` aliases. A `use`
//! generated inside a macro body would be missed — the scores tolerate that,
//! because one missing import moves a fraction, and the alternative is a
//! parsing dependency.

use std::collections::BTreeSet;

/// The paths of every `use` statement, with brace groups expanded.
pub(crate) fn imported_paths(source: &str) -> Vec<String> {
    let mut paths = Vec::new();
    let mut pending: Option<String> = None;

    for line in source.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with("//") || trimmed.starts_with("/*") || trimmed.starts_with('*') {
            continue;
        }

        match pending.take() {
            Some(mut statement) => {
                statement.push(' ');
                statement.push_str(trimmed);
                pending = finish_statement(statement, &mut paths);
            }
            None => {
                if let Some(rest) = strip_visibility(trimmed).strip_prefix("use ") {
                    pending = finish_statement(rest.to_owned(), &mut paths);
                }
            }
        }
    }

    paths
}

/// Strip the visibility a declaration may carry: `pub`, `pub(crate)`, and the
/// two narrower forms.
pub(crate) fn strip_visibility(line: &str) -> &str {
    let trimmed = line.trim_start();

    trimmed
        .strip_prefix("pub(crate) ")
        .or_else(|| trimmed.strip_prefix("pub(super) "))
        .or_else(|| trimmed.strip_prefix("pub(self) "))
        .or_else(|| trimmed.strip_prefix("pub "))
        .unwrap_or(trimmed)
}

/// Collect a statement once it holds its `;`, or hand it back to keep reading.
fn finish_statement(statement: String, paths: &mut Vec<String>) -> Option<String> {
    let Some(end) = statement.find(';') else {
        return Some(statement);
    };

    paths.extend(expand_paths(&statement[..end]));
    None
}

/// Expand `crate::a::{b, c::{d, e}}` into whole paths.
fn expand_paths(path: &str) -> Vec<String> {
    let Some(open) = path.find('{') else {
        return leaf_path(path).into_iter().collect();
    };

    let Some(close) = matching_brace(path, open) else {
        return Vec::new();
    };

    let prefix = path[..open].trim().trim_end_matches(':');
    let mut paths = Vec::new();

    for item in split_top_level(&path[open + 1..close]) {
        let item = item.trim();

        if item.is_empty() {
            continue;
        }

        let joined = if item == "self" {
            prefix.to_owned()
        } else if prefix.is_empty() {
            item.to_owned()
        } else {
            format!("{prefix}::{item}")
        };

        paths.extend(expand_paths(&joined));
    }

    paths
}

fn leaf_path(path: &str) -> Option<String> {
    let base = path.split(" as ").next().unwrap_or(path).trim();
    let base = base.strip_suffix("::*").unwrap_or(base);
    let base = base.trim_end_matches(':');
    let compact = base
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect::<String>();

    (!compact.is_empty()).then_some(compact)
}

fn matching_brace(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;

    for (index, ch) in text.char_indices().filter(|(index, _)| *index >= open) {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }

    None
}

fn split_top_level(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;

    for ch in text.chars() {
        match ch {
            '{' => {
                depth += 1;
                current.push(ch);
            }
            '}' => {
                depth = depth.saturating_sub(1);
                current.push(ch);
            }
            ',' if depth == 0 => parts.push(std::mem::take(&mut current)),
            _ => current.push(ch),
        }
    }

    if !current.trim().is_empty() {
        parts.push(current);
    }

    parts
}

/// Resolve a `use` path to the module this crate owns that it names.
///
/// A bare path that only reaches the current module or one of its parents is
/// how an external import's first segment looks: `anyhow::anyhow` from
/// `crate::a` would otherwise trim to `crate::a`. Those resolve to `None`.
pub(crate) fn resolve(raw: &str, current: &str, known: &BTreeSet<String>) -> Option<String> {
    candidates(raw, current)
        .into_iter()
        .find_map(|candidate| longest_known_prefix(&candidate, known))
        .filter(|found| found != current && !is_ancestor(found, current))
}

/// Whether `ancestor` is a strict parent path of `module`.
pub(crate) fn is_ancestor(ancestor: &str, module: &str) -> bool {
    module
        .strip_prefix(ancestor)
        .is_some_and(|rest| rest.starts_with("::"))
}

fn candidates(raw: &str, current: &str) -> Vec<String> {
    let segments = raw.split("::").collect::<Vec<_>>();
    let Some(first) = segments.first() else {
        return Vec::new();
    };
    let rest = &segments[1..];

    match *first {
        "crate" => vec![raw.to_owned()],
        "self" => vec![join(current, rest)],
        "super" => super_candidates(current, &segments),
        // Uniform paths: a local child first, then the crate root.
        _ => vec![join(current, &segments), join("crate", &segments)],
    }
}

fn super_candidates(current: &str, segments: &[&str]) -> Vec<String> {
    let levels = segments
        .iter()
        .take_while(|segment| **segment == "super")
        .count();

    let Some(base) = ancestor(current, levels) else {
        return Vec::new();
    };

    vec![join(&base, &segments[levels..])]
}

fn ancestor(module: &str, levels: usize) -> Option<String> {
    (0..levels).try_fold(module.to_owned(), |current, _| {
        parent(&current).map(str::to_owned)
    })
}

fn parent(module: &str) -> Option<&str> {
    module.rfind("::").map(|index| &module[..index])
}

fn join(base: &str, rest: &[&str]) -> String {
    let tail = rest.join("::");

    if tail.is_empty() {
        base.to_owned()
    } else {
        format!("{base}::{tail}")
    }
}

fn longest_known_prefix(path: &str, known: &BTreeSet<String>) -> Option<String> {
    let mut segments = path.split("::").collect::<Vec<_>>();

    while !segments.is_empty() {
        let candidate = segments.join("::");

        if known.contains(&candidate) {
            return Some(candidate);
        }

        segments.pop();
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(modules: &[&str]) -> BTreeSet<String> {
        modules.iter().map(|module| (*module).to_owned()).collect()
    }

    #[test]
    fn brace_groups_expand_into_whole_paths() {
        assert_eq!(
            expand_paths("crate::a::{b, c::{self, d}, e as f}"),
            vec![
                "crate::a::b".to_owned(),
                "crate::a::c".to_owned(),
                "crate::a::c::d".to_owned(),
                "crate::a::e".to_owned(),
            ]
        );
    }

    #[test]
    fn a_glob_and_an_alias_both_reach_their_module() {
        assert_eq!(expand_paths("crate::a::*"), vec!["crate::a".to_owned()]);
        assert_eq!(
            expand_paths("crate::a::Item as Alias"),
            vec!["crate::a::Item".to_owned()]
        );
    }

    #[test]
    fn a_visibility_modifier_is_not_part_of_the_path() {
        assert_eq!(
            strip_visibility("pub(crate) use crate::a;"),
            "use crate::a;"
        );
        assert_eq!(strip_visibility("mod a;"), "mod a;");
    }

    #[test]
    fn a_path_lands_on_the_longest_known_prefix() {
        let modules = known(&["crate", "crate::a", "crate::a::b"]);

        assert_eq!(
            resolve("crate::a::b::Thing", "crate", &modules),
            Some("crate::a::b".to_owned())
        );
        assert_eq!(
            resolve("crate::a::Missing::Thing", "crate", &modules),
            Some("crate::a".to_owned())
        );
        assert_eq!(resolve("anyhow::anyhow", "crate::a", &modules), None);
    }

    #[test]
    fn super_and_self_resolve_from_the_current_module() {
        let modules = known(&[
            "crate",
            "crate::a",
            "crate::a::b",
            "crate::a::top",
            "crate::top",
        ]);

        assert_eq!(
            resolve("super::top", "crate::a::b", &modules),
            Some("crate::a::top".to_owned())
        );
        assert_eq!(
            resolve("self::top", "crate::a", &modules),
            Some("crate::a::top".to_owned())
        );
        assert_eq!(
            resolve("super::super::top", "crate::a::b", &modules),
            Some("crate::top".to_owned())
        );
    }

    #[test]
    fn a_multi_line_use_is_one_statement() {
        let paths = imported_paths("use crate::{\n    a::Thing,\n    b::Other,\n};\n");

        assert_eq!(
            paths,
            vec!["crate::a::Thing".to_owned(), "crate::b::Other".to_owned()]
        );
    }
}
