//! Deferred work has to carry a date.
//!
//! The rule lives in `agent_rules/02-coding-guidelines.md` under "Deferred
//! work": a deferral marker in a comment names the day it expires, and on that
//! day the gate fails and someone decides again. An undated marker is a
//! decision nobody ever has to revisit.
//!
//! It is a test, not a lint, because `clippy` has no equivalent of
//! `unicorn/expiring-todo-comments` — and banning the marker outright leaves no
//! form of the comment that passes. The markers below are written as string
//! literals in code, never at the start of a comment, so this file does not
//! trip its own scan.

use std::fs;
use std::path::{Path, PathBuf};

/// The deferral markers the scanner recognises.
const MARKERS: [&str; 3] = ["TODO", "FIXME", "XXX"];

/// The label recorded for an undated marker.
const UNDATED: &str = "undated";
/// The label recorded for a marker on or past its date.
const EXPIRED: &str = "expired";

/// Directories scanned for deferral markers. Markdown is excluded: the rule's
/// own example lives there.
const SOURCE_DIRS: [&str; 2] = ["src", "tests"];

/// A deferral problem found in one source line.
#[derive(Debug, PartialEq, Eq)]
enum Problem {
    /// The marker is on or past its date.
    Expired,
    /// The marker has no date.
    Undated,
}

/// A line number and the problem on it.
#[derive(Debug, PartialEq, Eq)]
struct Finding {
    line: usize,
    problem: Problem,
}

/// Whether `word` begins with a marker, at a word boundary.
fn marker_prefix(word: &str) -> Option<&'static str> {
    MARKERS.iter().find_map(|marker| {
        let rest = word.strip_prefix(marker)?;
        if rest.is_empty() || !is_word_char(rest.chars().next().unwrap_or(' ')) {
            Some(*marker)
        } else {
            None
        }
    })
}

fn is_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

/// A marker opening a comment: after `//`, after `/*`, or after the leading `*`
/// of a block-comment line. Returns the marker and the rest of the line.
fn strip_comment_marker(line: &str) -> Option<(&'static str, &str)> {
    let trimmed = line.trim_start_matches([' ', '\t']);
    let mut after_comment = None;
    for prefix in ["//", "/*", "*"] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            after_comment = Some(rest.trim_start_matches([' ', '\t']));
            break;
        }
    }
    let after_comment = after_comment?;
    let marker = marker_prefix(after_comment)?;
    let rest = &after_comment[marker.len()..];
    Some((marker, rest))
}

/// The `[YYYY-MM-DD]` straight after a marker, when present.
fn date_of(rest: &str) -> Option<&str> {
    let rest = rest.trim_start_matches([' ', '\t']);
    let inner = rest.strip_prefix('[')?;
    let end = inner.find(']')?;
    let date = &inner[..end];
    let well_formed = date.len() == 10
        && date.as_bytes().get(4) == Some(&b'-')
        && date.as_bytes().get(7) == Some(&b'-');
    well_formed.then_some(date)
}

/// Every marker in `source` with no date, or a date on or before `as_of`.
fn deferral_problems(source: &str, as_of: &str) -> Vec<Finding> {
    source
        .lines()
        .enumerate()
        .filter_map(|(index, line)| {
            let (_, rest) = strip_comment_marker(line)?;
            let problem = match date_of(rest) {
                None => Problem::Undated,
                Some(date) if date <= as_of => Problem::Expired,
                Some(_) => return None,
            };
            Some(Finding {
                line: index + 1,
                problem,
            })
        })
        .collect()
}

/// Today in UTC as `YYYY-MM-DD` — the form markers are written in.
fn today() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};

    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs());
    let (year, month, day) = civil_from_days((secs / 86_400) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Convert days since 1970-01-01 to `(year, month, day)`.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as i64;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as i64;
    (if month <= 2 { y + 1 } else { y }, month, day)
}

/// Source files under `src/` and `tests/`, recursively.
fn source_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in SOURCE_DIRS {
        collect_rs(&root.join(dir), &mut files);
    }
    files
}

fn collect_rs(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs(&path, files);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            files.push(path);
        }
    }
}

fn read(path: &Path) -> String {
    match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(err) => unreachable!("could not read {}: {err}", path.display()),
    }
}

#[test]
fn flags_an_undated_marker() {
    let source = "// TODO: later";
    assert_eq!(
        deferral_problems(source, "2026-01-01"),
        vec![Finding {
            line: 1,
            problem: Problem::Undated
        }]
    );
}

#[test]
fn flags_a_marker_on_and_after_its_date() {
    let source = "const a = 1;\n/* TODO [2026-01-01]: drop the shim */";
    let expected = vec![Finding {
        line: 2,
        problem: Problem::Expired,
    }];
    assert_eq!(deferral_problems(source, "2026-01-01"), expected);
    assert_eq!(deferral_problems(source, "2026-06-01"), expected);
}

#[test]
fn accepts_a_marker_dated_in_the_future() {
    let source = " * TODO [2026-12-01]: drop the shim";
    assert_eq!(deferral_problems(source, "2026-11-30"), vec![]);
}

#[test]
fn ignores_the_word_mid_sentence() {
    let source = "// the TODO list is empty";
    assert_eq!(deferral_problems(source, "2026-01-01"), vec![]);
}

#[test]
fn finds_source_files_so_an_empty_listing_is_not_read_as_clean() {
    let files = source_files(Path::new(env!("CARGO_MANIFEST_DIR")));
    assert!(files.iter().any(|path| path.ends_with("src/lib.rs")));
    assert!(
        files
            .iter()
            .any(|path| path.ends_with("tests/deferred_work.rs"))
    );
}

#[test]
fn has_no_undated_or_expired_deferral_in_any_source_file() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let as_of = today();
    let problems = source_files(root)
        .into_iter()
        .flat_map(|path| {
            let path_for_error = path.clone();
            deferral_problems(&read(&path), &as_of)
                .into_iter()
                .map(move |finding| {
                    let problem = match finding.problem {
                        Problem::Expired => EXPIRED,
                        Problem::Undated => UNDATED,
                    };
                    format!(
                        "{}:{line} {problem}",
                        path_for_error.display(),
                        line = finding.line
                    )
                })
        })
        .collect::<Vec<_>>();

    assert_eq!(problems, Vec::<String>::new());
}
