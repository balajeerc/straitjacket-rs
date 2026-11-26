//! Entry point for `just check-architecture` and `just report-architecture`.
//!
//! Reads the library sources, scores their import graph, prints the report and
//! exits non-zero when a gate is breached. Only file I/O and stdout live here;
//! everything it calls is tested in the library.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use straitjacket::architecture::{
    analysis, gate, graph, report,
    thresholds::{self, THRESHOLDS},
};

/// Directories directly under `src/` that are not modules of the library.
const NOT_MODULES: [&str; 1] = ["bin"];

fn main() -> std::process::ExitCode {
    match run() {
        Ok(true) => std::process::ExitCode::SUCCESS,
        Ok(false) => std::process::ExitCode::FAILURE,
        Err(err) => {
            let _ = writeln!(io::stderr(), "architecture: {err}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<bool> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let graph = graph::graph_from_sources(&read_sources(&root)?);
    let analysis = analysis::analyse(graph).map_err(io::Error::other)?;
    let breaches = gate::breaches(&analysis, &THRESHOLDS);
    let full = std::env::args().any(|arg| arg == "--full");
    let rendered = report::render_report(
        &report::ReportInput {
            analysis: &analysis,
            thresholds: &thresholds::THRESHOLDS,
            breaches: &breaches,
        },
        full,
    );

    io::stdout().write_all(rendered.as_bytes())?;
    Ok(breaches.is_empty())
}

fn read_sources(root: &Path) -> io::Result<Vec<(String, String)>> {
    let mut sources = Vec::new();

    collect(root, root, &mut sources)?;
    sources.sort();
    Ok(sources)
}

fn collect(root: &Path, dir: &Path, sources: &mut Vec<(String, String)>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();

        if path.is_dir() {
            let skipped = dir == root
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| NOT_MODULES.contains(&name));

            if !skipped {
                collect(root, &path, sources)?;
            }

            continue;
        }

        if path.extension().and_then(|extension| extension.to_str()) != Some("rs") {
            continue;
        }

        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let source = fs::read_to_string(&path)?;

        sources.push((format!("src/{relative}"), source));
    }

    Ok(())
}
