//! The architecture report, as markdown an agent can read straight off stdout.
//!
//! The short form — scores and breaches — is what the commit gate prints. The
//! full form adds the evidence behind them: every cross-folder import, the fan
//! outliers and the modules that look misplaced. Each section opens with one
//! line saying what to do with it.

use super::analysis::Analysis;
use super::fan::{Fan, Measure, highest, instability};
use super::folders::FolderLink;
use super::gate::{Thresholds, percent, scores_are_gated};
use super::misplaced::MisplacedModule;

/// How many fan outliers the full report lists per direction.
const OUTLIERS: usize = 5;

/// The inputs the report renders, borrowed so nothing is recomputed or cloned.
pub struct ReportInput<'a> {
    /// The analysis to render.
    pub analysis: &'a Analysis,
    /// The thresholds its scores are compared against.
    pub thresholds: &'a Thresholds,
    /// The breaches the gate found; empty means pass.
    pub breaches: &'a [String],
}

fn code(text: &str) -> String {
    format!("`{text}`")
}

fn row(cells: &[String]) -> String {
    format!("| {} |", cells.join(" | "))
}

fn table(header: &[&str], rows: &[Vec<String>]) -> Vec<String> {
    let head = row(&header
        .iter()
        .map(|cell| (*cell).to_owned())
        .collect::<Vec<_>>());
    let rule = row(&header.iter().map(|_| "---".to_owned()).collect::<Vec<_>>());

    std::iter::once(head)
        .chain(std::iter::once(rule))
        .chain(rows.iter().map(|cells| row(cells)))
        .collect()
}

fn percentage(value: i32) -> String {
    format!("{value}%")
}

fn score_rows(analysis: &Analysis, thresholds: &Thresholds) -> Vec<Vec<String>> {
    let busiest = highest(&analysis.fans, Measure::FanOut, 1);
    let gated_from = format!("from {} modules", thresholds.min_modules);

    vec![
        vec![
            "Modules".to_owned(),
            analysis.graph.modules.len().to_string(),
            "none".to_owned(),
        ],
        vec![
            "Folder fit".to_owned(),
            percentage(percent(analysis.folder_fit)),
            format!(
                "at least {}, {gated_from}",
                percentage(thresholds.min_folder_fit)
            ),
        ],
        vec![
            "Propagation cost".to_owned(),
            percentage(percent(analysis.propagation_cost)),
            format!(
                "at most {}, {gated_from}",
                percentage(thresholds.max_propagation_cost)
            ),
        ],
        vec![
            "Highest fan-out".to_owned(),
            busiest.first().map_or_else(
                || "0".to_owned(),
                |fan| format!("{}, {}", fan.fan_out, code(&fan.module)),
            ),
            format!("at most {}", thresholds.max_fan_out),
        ],
        vec![
            "Folder cycles".to_owned(),
            analysis.folder_cycles.len().to_string(),
            "none allowed".to_owned(),
        ],
    ]
}

fn scores_section(analysis: &Analysis, thresholds: &Thresholds) -> String {
    let mut lines = vec!["## Scores".to_owned(), String::new()];
    lines.extend(table(
        &["Score", "Value", "Gate"],
        &score_rows(analysis, thresholds),
    ));

    if !scores_are_gated(analysis, thresholds) {
        lines.push(String::new());
        lines.push(format!(
            "Folder fit and propagation cost are not gated below {} modules; this graph has {}.",
            thresholds.min_modules,
            analysis.graph.modules.len()
        ));
    }

    lines.join("\n")
}

fn breaches_section(breaches: &[String]) -> String {
    let mut lines = vec!["## Breaches".to_owned(), String::new()];

    if breaches.is_empty() {
        lines.push("None.".to_owned());
    } else {
        lines.extend(breaches.iter().map(|breach| format!("- {breach}")));
    }

    lines.join("\n")
}

fn folder_link_lines(link: &FolderLink) -> Vec<String> {
    let head = format!(
        "- {} → {} ({})",
        code(&link.from),
        code(&link.to),
        link.edges.len()
    );

    std::iter::once(head)
        .chain(
            link.edges
                .iter()
                .map(|edge| format!("  - {} → {}", code(&edge.from), code(&edge.to))),
        )
        .collect()
}

fn links_section(links: &[FolderLink]) -> String {
    let mut lines = vec![
        "## Cross-folder imports".to_owned(),
        String::new(),
        "The evidence for a move: a folder pair with many imports may be one folder, or want a boundary rule."
            .to_owned(),
        String::new(),
    ];

    if links.is_empty() {
        lines.push("None: every import stays inside its folder.".to_owned());
    } else {
        lines.extend(links.iter().flat_map(folder_link_lines));
    }

    lines.join("\n")
}

fn fan_table(title: &str, fans: &[Fan]) -> Vec<String> {
    let rows = fans
        .iter()
        .map(|fan| {
            vec![
                code(&fan.module),
                fan.fan_in.to_string(),
                fan.fan_out.to_string(),
                format!("{:.2}", instability(fan)),
            ]
        })
        .collect::<Vec<_>>();

    std::iter::once(format!("{title}:"))
        .chain(std::iter::once(String::new()))
        .chain(table(
            &["Module", "Fan-in", "Fan-out", "Instability"],
            &rows,
        ))
        .collect()
}

fn fan_section(fans: &[Fan]) -> String {
    let mut lines = vec![
        "## Fan-in and fan-out".to_owned(),
        String::new(),
        "High fan-out may be a god module to split. High fan-in with high instability is a fragile hub."
            .to_owned(),
        String::new(),
    ];
    lines.extend(fan_table(
        "Highest fan-out",
        &highest(fans, Measure::FanOut, OUTLIERS),
    ));
    lines.push(String::new());
    lines.extend(fan_table(
        "Highest fan-in",
        &highest(fans, Measure::FanIn, OUTLIERS),
    ));

    lines.join("\n")
}

fn misplaced_section(misplaced: &[MisplacedModule]) -> String {
    let mut lines = vec![
        "## Possibly misplaced modules".to_owned(),
        String::new(),
        "Each talks to another folder more than to its own. Move it there, unless it wires the app together."
            .to_owned(),
        String::new(),
    ];

    if misplaced.is_empty() {
        lines.push("None.".to_owned());
    } else {
        lines.extend(misplaced.iter().map(|entry| {
            format!(
                "- {}: {} links to {}, {} in its own folder.",
                code(&entry.module),
                entry.candidate_folder_links,
                code(&entry.candidate_folder),
                entry.own_folder_links
            )
        }));
    }

    lines.join("\n")
}

/// Render the report. The full form adds the evidence behind the scores.
#[must_use]
pub fn render_report(input: &ReportInput, full: bool) -> String {
    let mut sections = vec![
        "# Architecture report".to_owned(),
        scores_section(input.analysis, input.thresholds),
        breaches_section(input.breaches),
    ];

    if full {
        sections.push(links_section(&input.analysis.links));
        sections.push(fan_section(&input.analysis.fans));
        sections.push(misplaced_section(&input.analysis.misplaced));
    }

    format!("{}\n", sections.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::architecture::analysis::analyse;
    use crate::architecture::gate::{Thresholds, breaches};
    use crate::architecture::graph::{Edge, ModuleGraph};

    fn edge(from: &str, to: &str) -> Edge {
        Edge {
            from: from.to_owned(),
            to: to.to_owned(),
        }
    }

    fn analysis() -> Analysis {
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

        analyse(graph).unwrap_or_else(|err| unreachable!("{err}"))
    }

    fn thresholds() -> Thresholds {
        crate::architecture::thresholds::THRESHOLDS
    }

    fn render(full: bool) -> String {
        let analysis = analysis();
        let thresholds = thresholds();
        let found = breaches(&analysis, &thresholds);

        render_report(
            &ReportInput {
                analysis: &analysis,
                thresholds: &thresholds,
                breaches: &found,
            },
            full,
        )
    }

    #[test]
    fn the_short_form_has_scores_and_breaches_only() {
        let report = render(false);

        assert!(report.starts_with("# Architecture report"));
        assert!(report.contains("## Scores"));
        assert!(report.contains("## Breaches"));
        assert!(!report.contains("## Cross-folder imports"));
        assert!(report.ends_with('\n'));
    }

    #[test]
    fn the_full_form_adds_the_evidence() {
        let report = render(true);

        assert!(report.contains("## Cross-folder imports"));
        assert!(report.contains("## Fan-in and fan-out"));
        assert!(report.contains("## Possibly misplaced modules"));
    }

    #[test]
    fn a_small_graph_says_the_statistics_are_not_gated() {
        let report = render(false);

        assert!(report.contains("not gated below 20 modules"));
    }

    #[test]
    fn a_breach_is_listed_as_a_bullet() {
        let analysis = analysis();
        let thresholds = Thresholds {
            min_modules: 99,
            min_folder_fit: 0,
            max_propagation_cost: 100,
            max_fan_out: 15,
        };
        let found = vec!["Something is wrong.".to_owned()];
        let report = render_report(
            &ReportInput {
                analysis: &analysis,
                thresholds: &thresholds,
                breaches: &found,
            },
            false,
        );

        assert!(report.contains("- Something is wrong."));
    }

    #[test]
    fn an_empty_breach_list_renders_none() {
        let analysis = analysis();
        let thresholds = thresholds();
        let report = render_report(
            &ReportInput {
                analysis: &analysis,
                thresholds: &thresholds,
                breaches: &[],
            },
            false,
        );

        assert!(report.contains("## Breaches\n\nNone."));
    }
}
