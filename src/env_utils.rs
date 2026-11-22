//! Pure helpers for [`crate::env`].
//!
//! [`Issue`] lives here rather than inline so a test can drive the formatting
//! directly with a nested path — the real schema in `env.rs` is flat, so its
//! issues are always one segment long and a dotted join would be
//! indistinguishable from no join at all, which is exactly the kind of line a
//! passing suite can leave completely unpinned.

/// One validation problem: a dotted path and the message for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// Dotted path naming the field (`server.port`, not `serverport`).
    pub path: String,
    /// The human-readable problem.
    pub message: String,
}

impl Issue {
    /// Build an issue at `path` with the given `message`.
    #[must_use]
    pub fn new(path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
        }
    }
}

/// Render issues as one indented `path: message` line each.
///
/// The newline join keeps a second bad variable visible instead of hidden
/// behind the first.
#[must_use]
pub fn format_issues(issues: &[Issue]) -> String {
    issues
        .iter()
        .map(|issue| format!("  {}: {}", issue.path, issue.message))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dots_a_nested_path_so_the_field_names_itself() {
        let formatted = format_issues(&[Issue::new("server.port", "expected a number")]);

        assert_eq!(formatted, "  server.port: expected a number");
    }

    #[test]
    fn gives_every_issue_its_own_line_so_a_second_is_not_hidden() {
        let formatted = format_issues(&[
            Issue::new("name", "expected a string"),
            Issue::new("server.port", "expected a number"),
        ]);

        let lines = formatted.split('\n').collect::<Vec<_>>();
        assert_eq!(lines.len(), 2);
        assert!(
            lines
                .iter()
                .all(|line| line.starts_with("  ") && line.contains(": "))
        );
    }
}
