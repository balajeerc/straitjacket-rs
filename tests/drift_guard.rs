//! Drift guards.
//!
//! Several rules in `agent_rules/` say "change these two things together", and
//! prose is exactly the kind of instruction that gets followed nine times out
//! of ten. The tenth time nothing fails: the code still compiles, the suite
//! still passes, and the review sees a diff that looks complete. What is
//! actually wrong is that a variable is undocumented, or the walkthrough an
//! agent reads before touching the code no longer describes the code.
//!
//! These are those rules made mechanical. They assert nothing about behaviour
//! — they assert that the repository still says the same thing about itself in
//! every place it says it.
//!
//! Adding a guard here is the right move whenever a rule is written as "keep X
//! and Y in step".

use std::fs;
use std::path::Path;

use straitjacket::env::SCHEMA_KEYS;

/// The package root, at compile time. Repository-consistency guards read from
/// here; mutation testing (cargo-mutants) copies the tree into a sandbox and
/// `CARGO_MANIFEST_DIR` points at the copy, so the guards keep working there.
const ROOT: &str = env!("CARGO_MANIFEST_DIR");

/// Mirrors of `agent_rules/` that every agent tool reads.
const RULE_MIRRORS: [&str; 3] = [".claude/rules", ".clinerules", ".kilocode/rules"];

fn read(relative: &str) -> Result<String, String> {
    let path = Path::new(ROOT).join(relative);
    fs::read_to_string(&path).map_err(|err| format!("could not read {}: {err}", path.display()))
}

/// Unwrap a parse result, failing the test with `what` in the message.
fn must<T>(result: Result<T, String>, what: &str) -> T {
    match result {
        Ok(value) => value,
        Err(err) => unreachable!("{what}: {err}"),
    }
}

/// Read a file, failing the test when it cannot be read.
fn file(relative: &str) -> String {
    must(read(relative), "read failed")
}

fn sorted_unique(values: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut values = values.into_iter().collect::<Vec<_>>();
    values.sort_unstable();
    values.dedup();
    values
}

// ---------------------------------------------------------------------------
// `src/env.rs` and `sample.env`
// ---------------------------------------------------------------------------

/// Keys in `sample.env`: a leading `#` is optional, the key ends at `=`,
/// uppercase with digits and underscores.
fn sample_env_keys(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            let stripped = trimmed.strip_prefix('#').unwrap_or(trimmed);
            let key = stripped.split('=').next()?.trim();
            let valid = !key.is_empty()
                && key.chars().next().is_some_and(char::is_uppercase)
                && key
                    .chars()
                    .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_');
            valid.then(|| key.to_owned())
        })
        .collect()
}

// ---------------------------------------------------------------------------
// `src/` + `tests/` and the walkthrough module map
// ---------------------------------------------------------------------------

/// The first fenced block in the walkthrough.
fn first_fence(source: &str) -> Result<&str, String> {
    let open = source.find("```").ok_or("no fenced block found")?;
    let after_open = &source[open + 3..];
    let close = after_open.find("```").ok_or("unclosed fenced block")?;
    Ok(&after_open[..close])
}

/// Word-like tokens: runs of characters that can appear in a file name.
fn word_like_tokens(source: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let is_word = |ch: char| ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' || ch == '-';
    for ch in source.chars() {
        if is_word(ch) {
            current.push(ch);
        } else if !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// `.rs` file names listed in the walkthrough's module map.
fn mapped_rs_files(walkthrough: &str) -> Result<Vec<String>, String> {
    let block = first_fence(walkthrough)?;
    Ok(word_like_tokens(block)
        .into_iter()
        .filter(|token| token.ends_with(".rs"))
        .collect())
}

/// Actual `.rs` file names under `src/` and `tests/`, recursively.
fn actual_rs_files() -> Vec<String> {
    let mut files = Vec::new();
    for dir in ["src", "tests"] {
        collect_rs_basenames(&Path::new(ROOT).join(dir), &mut files);
    }
    files
}

fn collect_rs_basenames(dir: &Path, files: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_basenames(&path, files);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs")
            && let Some(name) = path.file_name().and_then(|name| name.to_str())
        {
            files.push(name.to_owned());
        }
    }
}

// ---------------------------------------------------------------------------
// Agent-rule mirrors and AGENTS.md
// ---------------------------------------------------------------------------

fn agent_rule_files() -> Vec<String> {
    match fs::read_dir(Path::new(ROOT).join("agent_rules")) {
        Ok(entries) => entries
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// `.md` file names referenced as `agent_rules/<name>.md` in AGENTS.md.
fn rules_linked_from_agents(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = source;
    while let Some(index) = rest.find("agent_rules/") {
        let tail = &rest[index + "agent_rules/".len()..];
        let name = tail
            .chars()
            .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-' || *ch == '.')
            .collect::<String>();
        if name.ends_with(".md") {
            names.push(name.clone());
        }
        rest = if name.is_empty() {
            &tail[1..]
        } else {
            &tail[name.len()..]
        };
    }
    names
}

// ---------------------------------------------------------------------------
// The numbers the rules quote, against the configs that hold them
// ---------------------------------------------------------------------------

struct Probe {
    setting: &'static str,
    file: &'static str,
    marker: &'static str,
}

const PROBES: [Probe; 11] = [
    Probe {
        setting: "cognitive-complexity",
        file: "clippy.toml",
        marker: "cognitive-complexity-threshold",
    },
    Probe {
        setting: "too-many-arguments",
        file: "clippy.toml",
        marker: "too-many-arguments-threshold",
    },
    Probe {
        setting: "too-many-lines",
        file: "clippy.toml",
        marker: "too-many-lines-threshold",
    },
    Probe {
        setting: "max_width",
        file: "rustfmt.toml",
        marker: "max_width",
    },
    Probe {
        setting: "coverage.thresholds",
        file: "justfile",
        marker: "--fail-under-lines",
    },
    Probe {
        setting: "duplication.min-lines",
        file: "justfile",
        marker: "--min-lines",
    },
    Probe {
        setting: "duplication.threshold",
        file: "justfile",
        marker: "--threshold",
    },
    Probe {
        setting: "MIN_MODULES",
        file: "src/architecture/thresholds.rs",
        marker: "MIN_MODULES: usize =",
    },
    Probe {
        setting: "MIN_FOLDER_FIT",
        file: "src/architecture/thresholds.rs",
        marker: "MIN_FOLDER_FIT: i32 =",
    },
    Probe {
        setting: "MAX_PROPAGATION_COST",
        file: "src/architecture/thresholds.rs",
        marker: "MAX_PROPAGATION_COST: i32 =",
    },
    Probe {
        setting: "MAX_FAN_OUT",
        file: "src/architecture/thresholds.rs",
        marker: "MAX_FAN_OUT: usize =",
    },
];

/// Rows of the numbers table: a backticked setting, then its value.
fn documented_numbers(guidelines: &str) -> Vec<(String, usize)> {
    guidelines
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if !trimmed.starts_with('|') {
                return None;
            }
            let cells = trimmed.split('|').map(str::trim).collect::<Vec<_>>();
            let setting = cells.get(1).copied().unwrap_or("");
            let value = cells.get(2).copied().unwrap_or("");
            let setting = setting
                .strip_prefix('`')
                .and_then(|setting| setting.strip_suffix('`'))?;
            let value = value.parse::<usize>().ok()?;
            Some((setting.to_owned(), value))
        })
        .collect()
}

/// The first value `marker = value` or `marker value` in `source`.
fn number_after(source: &str, marker: &str) -> Option<usize> {
    let mut rest = source;
    while let Some(index) = rest.find(marker) {
        let after = &rest[index + marker.len()..];
        let mut tail = after.trim_start_matches([' ', '\t']);
        if let Some(after_eq) = tail.strip_prefix('=') {
            tail = after_eq.trim_start_matches([' ', '\t']);
        }
        let digits = tail
            .chars()
            .take_while(|ch| ch.is_ascii_digit())
            .collect::<String>();
        if let Ok(value) = digits.parse::<usize>() {
            return Some(value);
        }
        rest = &rest[index + marker.len()..];
    }
    None
}

fn probe_value(probe: &Probe) -> Result<usize, String> {
    let source = read(probe.file)?;
    number_after(&source, probe.marker)
        .ok_or_else(|| format!("no value for {:?} found in {}", probe.marker, probe.file))
}

/// Every coverage threshold in the justfile, to keep them on one number.
fn coverage_thresholds(justfile: &str) -> Vec<usize> {
    [
        "--fail-under-lines",
        "--fail-under-functions",
        "--fail-under-regions",
    ]
    .iter()
    .filter_map(|marker| {
        let index = justfile.find(marker)?;
        let after = &justfile[index + marker.len()..];
        let tail = after.trim_start_matches([' ', '\t']);
        tail.chars()
            .take_while(|ch| ch.is_ascii_digit())
            .collect::<String>()
            .parse::<usize>()
            .ok()
    })
    .collect()
}

// ---------------------------------------------------------------------------
// Vulnerability-ignore lists and waiver dates
// ---------------------------------------------------------------------------

/// Non-commented `GHSA-xxxx-xxxx-xxxx` identifiers in a text.
fn ghsa_ids(source: &str) -> Vec<String> {
    let mut ids = Vec::new();
    for line in source
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
    {
        let mut rest = line;
        while let Some(index) = rest.find("GHSA-") {
            let tail = &rest[index + "GHSA-".len()..];
            let tail_id = tail
                .chars()
                .take_while(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || *ch == '-')
                .take(14)
                .collect::<String>();
            if tail_id.len() == 14 {
                ids.push(format!("GHSA-{tail_id}"));
            }
            rest = &rest[index + "GHSA-".len()..];
        }
    }
    ids
}

/// Non-commented `id = "GHSA-..."` lines in osv-scanner.toml.
fn osv_ignored_ids(source: &str) -> Vec<String> {
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| {
            let value = line.trim().strip_prefix("id = \"")?.strip_suffix('"')?;
            value.starts_with("GHSA-").then(|| value.to_owned())
        })
        .collect()
}

/// One `[[IgnoredVulns]]` block's id and `ignoreUntil` date.
#[derive(Debug, PartialEq, Eq)]
struct Waiver {
    id: Option<String>,
    until: Option<String>,
}

fn osv_waivers(source: &str) -> Vec<Waiver> {
    let mut waivers = Vec::new();
    let mut current: Option<Waiver> = None;
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with("[[IgnoredVulns]]") {
            if let Some(waiver) = current.take() {
                waivers.push(waiver);
            }
            current = Some(Waiver {
                id: None,
                until: None,
            });
            continue;
        }
        if let Some(waiver) = current.as_mut() {
            if let Some(value) = trimmed
                .strip_prefix("id = \"")
                .and_then(|value| value.strip_suffix('"'))
            {
                waiver.id = Some(value.to_owned());
            } else if let Some(value) = trimmed.strip_prefix("ignoreUntil = ") {
                waiver.until = Some(value.trim().to_owned());
            }
        }
    }
    if let Some(waiver) = current {
        waivers.push(waiver);
    }
    waivers
}

/// Today in UTC as `YYYY-MM-DD`.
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

// ---------------------------------------------------------------------------
// The guards
// ---------------------------------------------------------------------------

#[test]
fn schema_and_sample_env_agree_in_both_directions() {
    let schema_keys = sorted_unique(SCHEMA_KEYS.iter().map(|key| (*key).to_owned()));
    let sample_keys = sorted_unique(sample_env_keys(&file("sample.env")));

    assert!(!schema_keys.is_empty(), "schema keys must not be empty");
    assert!(!sample_keys.is_empty(), "sample.env keys must not be empty");

    assert_eq!(
        schema_keys
            .iter()
            .filter(|key| !sample_keys.contains(key))
            .cloned()
            .collect::<Vec<_>>(),
        Vec::<String>::new(),
        "schema keys missing from sample.env"
    );
    assert_eq!(
        sample_keys
            .iter()
            .filter(|key| !schema_keys.contains(key))
            .cloned()
            .collect::<Vec<_>>(),
        Vec::<String>::new(),
        "sample.env keys missing from the schema"
    );
}

#[test]
fn walkthrough_module_map_lists_every_source_file() {
    let mapped = sorted_unique(must(
        mapped_rs_files(&file("agent_rules/03-code-walkthrough.md")),
        "module map",
    ));
    let actual = sorted_unique(actual_rs_files());

    assert!(!mapped.is_empty(), "module map must not be empty");
    assert!(!actual.is_empty(), "actual source files must not be empty");

    assert_eq!(
        actual
            .iter()
            .filter(|name| !mapped.contains(name))
            .cloned()
            .collect::<Vec<_>>(),
        Vec::<String>::new(),
        "source files missing from the module map"
    );
    assert_eq!(
        mapped
            .iter()
            .filter(|name| !actual.contains(name))
            .cloned()
            .collect::<Vec<_>>(),
        Vec::<String>::new(),
        "module map names a file that no longer exists"
    );
}

#[test]
fn agent_rule_mirrors_serve_identical_content() {
    let rule_files = agent_rule_files();
    assert!(!rule_files.is_empty(), "agent_rules must not be empty");

    let mut divergent = Vec::new();
    for mirror in RULE_MIRRORS {
        for name in &rule_files {
            let canonical = file(&format!("agent_rules/{name}"));
            let mirrored = file(&format!("{mirror}/{name}"));
            if canonical != mirrored {
                divergent.push(format!("{mirror}/{name}"));
            }
        }
    }

    assert_eq!(divergent, Vec::<String>::new());
}

#[test]
fn agents_md_links_every_rule_file_and_no_others() {
    let linked = sorted_unique(rules_linked_from_agents(&file("AGENTS.md")));
    let actual = sorted_unique(agent_rule_files());

    assert!(
        !linked.is_empty(),
        "AGENTS.md must link at least one rule file"
    );
    assert!(!actual.is_empty(), "agent_rules must not be empty");

    assert_eq!(
        actual
            .iter()
            .filter(|name| !linked.contains(name))
            .cloned()
            .collect::<Vec<_>>(),
        Vec::<String>::new(),
        "rule files AGENTS.md does not link"
    );
    assert_eq!(
        linked
            .iter()
            .filter(|name| !actual.contains(name))
            .cloned()
            .collect::<Vec<_>>(),
        Vec::<String>::new(),
        "AGENTS.md links a rule file that no longer exists"
    );
}

#[test]
fn numbers_quoted_in_the_rules_match_their_configs() {
    let documented = documented_numbers(&file("agent_rules/02-coding-guidelines.md"));
    let documented_keys = sorted_unique(documented.iter().map(|(setting, _)| setting.clone()));
    let probe_keys = sorted_unique(PROBES.iter().map(|probe| probe.setting.to_owned()));

    assert_eq!(
        documented_keys, probe_keys,
        "every probed setting is documented, and no others"
    );

    let mut drifted = Vec::new();
    for (setting, documented_value) in &documented {
        let probe = PROBES
            .iter()
            .find(|probe| probe.setting == setting)
            .unwrap_or_else(|| unreachable!("documented setting has no probe"));
        let actual = must(probe_value(probe), "probe");
        if *documented_value != actual {
            drifted.push(format!(
                "{setting}: documented {documented_value}, config {actual}"
            ));
        }
    }
    assert_eq!(drifted, Vec::<String>::new());
}

#[test]
fn coverage_thresholds_are_one_number() {
    let justfile = file("justfile");
    let thresholds = coverage_thresholds(&justfile);
    assert!(!thresholds.is_empty(), "no --fail-under thresholds found");
    assert!(
        thresholds.iter().all(|value| *value == thresholds[0]),
        "coverage thresholds drift: {thresholds:?}"
    );
}

#[test]
fn vulnerability_ignore_lists_agree() {
    let deny_source = file("deny.toml");
    assert!(
        deny_source.contains("[advisories]"),
        "deny.toml has no [advisories] section"
    );
    assert!(
        deny_source.contains("ignore"),
        "deny.toml has no ignore list"
    );

    let deny_ids = sorted_unique(ghsa_ids(&deny_source));
    let osv_ids = sorted_unique(osv_ignored_ids(&file("osv-scanner.toml")));

    assert_eq!(
        osv_ids, deny_ids,
        "the two scanners waive different advisories"
    );
}

#[test]
fn osv_waivers_hold_unexpired_dates() {
    let source = file("osv-scanner.toml");
    let waivers = osv_waivers(&source);

    let missing_id = waivers.iter().filter(|waiver| waiver.id.is_none()).count();
    assert_eq!(missing_id, 0, "every waiver must carry an id");

    let today = today();
    let expired = waivers
        .iter()
        .filter(|waiver| {
            waiver
                .until
                .as_deref()
                .is_some_and(|until| until <= today.as_str())
        })
        .count();
    assert_eq!(expired, 0, "a waiver has reached its ignoreUntil date");
}

// ---------------------------------------------------------------------------
// Scanner self-tests: a broken pattern must not read as agreement
// ---------------------------------------------------------------------------

#[test]
fn sample_env_key_parser_skips_non_keys() {
    let keys = sample_env_keys("# NODE_ENV=development\n# LOG_LEVEL=info\n# a plain comment\n");
    assert_eq!(keys, vec!["NODE_ENV", "LOG_LEVEL"]);
}

#[test]
fn ghsa_id_parser_discards_placeholders_and_comments() {
    assert_eq!(
        ghsa_ids("# GHSA-mrhx-c7xc-m3w5 is commented\nignore = [\"GHSA-mrhx-c7xc-m3w5\"]"),
        vec!["GHSA-mrhx-c7xc-m3w5"]
    );
    assert_eq!(
        ghsa_ids("ignore = [\"GHSA-????-????-????\"]"),
        Vec::<String>::new()
    );
    assert_eq!(ghsa_ids("no ids here"), Vec::<String>::new());
}

#[test]
fn osv_ignored_id_parser_skips_comments() {
    let source = "# id = \"GHSA-xxxx-xxxx-xxxx\"\nid = \"GHSA-mrhx-c7xc-m3w5\"\n";
    assert_eq!(osv_ignored_ids(source), vec!["GHSA-mrhx-c7xc-m3w5"]);
}

#[test]
fn osv_waiver_parser_reads_id_and_date_from_uncommented_blocks() {
    let source = concat!(
        "# [[IgnoredVulns]]\n",
        "# id = \"GHSA-xxxx-xxxx-xxxx\"\n",
        "[[IgnoredVulns]]\n",
        "id = \"GHSA-mrhx-c7xc-m3w5\"\n",
        "ignoreUntil = 2026-11-11\n",
        "reason = \"example\"\n",
    );
    assert_eq!(
        osv_waivers(source),
        vec![Waiver {
            id: Some("GHSA-mrhx-c7xc-m3w5".to_owned()),
            until: Some("2026-11-11".to_owned()),
        }]
    );
}
