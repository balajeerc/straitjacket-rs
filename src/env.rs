//! Parsed, validated process environment.
//!
//! Read configuration through [`load_env`], never `std::env::var` directly at a
//! call site. `env::var` is `Result<_, VarError>` and the two things a caller
//! can do with that are `.unwrap()` (a lint error here) or fabricate a default
//! that hides a missing variable — both of which turn a configuration mistake
//! into a runtime failure somewhere far away.
//!
//! Parsing happens once, at boot, so a bad or absent variable fails there with
//! a message naming the variable.
//!
//! Add a field here **and** to `sample.env` together. Keep them in step.

use std::str::FromStr;

use crate::env_utils::Issue;

/// The `NODE_ENV` variable name.
pub const NODE_ENV: &str = "NODE_ENV";
/// The `LOG_LEVEL` variable name.
pub const LOG_LEVEL: &str = "LOG_LEVEL";
/// The `EXAMPLE_API_KEY` variable name.
///
/// Recognised by the schema so `sample.env` may document it, but not validated
/// yet: replace it with a real entry of your own.
pub const EXAMPLE_API_KEY: &str = "EXAMPLE_API_KEY";

/// Every key the schema recognises — the one list `parse_env` and
/// `tests/drift_guard.rs` both read.
///
/// [`EXAMPLE_API_KEY`] is included even though nothing parses it, exactly as a
/// commented schema entry in the TypeScript template was included: the drift
/// guard compares membership against `sample.env`, not whether the key is used.
pub const SCHEMA_KEYS: &[&str] = &[NODE_ENV, LOG_LEVEL, EXAMPLE_API_KEY];

/// The environments the application can run in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Environment {
    /// Local development.
    Development,
    /// The test suite.
    Test,
    /// Production.
    Production,
}

impl Environment {
    /// The lower-case wire form used in `NODE_ENV`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Development => "development",
            Self::Test => "test",
            Self::Production => "production",
        }
    }
}

impl FromStr for Environment {
    type Err = String;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw {
            "development" => Ok(Self::Development),
            "test" => Ok(Self::Test),
            "production" => Ok(Self::Production),
            other => Err(format!(
                "expected one of development, test, production; got `{other}`"
            )),
        }
    }
}

/// Log severity levels, ordered least to most verbose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    /// Fatal errors.
    Fatal,
    /// Errors.
    Error,
    /// Warnings.
    Warn,
    /// Informational messages.
    Info,
    /// Debug output.
    Debug,
    /// Trace output.
    Trace,
}

impl LogLevel {
    /// The lower-case wire form used in `LOG_LEVEL`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fatal => "fatal",
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }

    /// The directive `tracing` accepts for this level.
    ///
    /// `tracing` has no `fatal`; the two most severe levels both map to
    /// `error`, which is what a `fatal` log is anyway.
    #[must_use]
    pub const fn tracing_filter(self) -> &'static str {
        match self {
            Self::Fatal | Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }
}

impl FromStr for LogLevel {
    type Err = String;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        match raw {
            "fatal" => Ok(Self::Fatal),
            "error" => Ok(Self::Error),
            "warn" => Ok(Self::Warn),
            "info" => Ok(Self::Info),
            "debug" => Ok(Self::Debug),
            "trace" => Ok(Self::Trace),
            other => Err(format!(
                "expected one of fatal, error, warn, info, debug, trace; got `{other}`"
            )),
        }
    }
}

/// The shape of the validated environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Env {
    /// Which environment the process is running in.
    pub node_env: Environment,
    /// How much to log.
    pub log_level: LogLevel,
}

impl Default for Env {
    fn default() -> Self {
        Self {
            node_env: Environment::Development,
            log_level: LogLevel::Info,
        }
    }
}

/// Parse and validate a flat list of `(key, value)` pairs.
///
/// Each key is taken from its last occurrence, matching how a process
/// environment behaves when a variable is exported twice.
///
/// # Errors
///
/// Returns one [`Issue`] for every variable that fails to parse, so a second
/// bad variable is not hidden behind the first.
pub fn parse_env(vars: &[(String, String)]) -> Result<Env, Vec<Issue>> {
    let mut issues = Vec::new();

    let node_env = match last_value(vars, NODE_ENV) {
        Some(raw) => match raw.parse::<Environment>() {
            Ok(value) => value,
            Err(message) => {
                issues.push(Issue::new(NODE_ENV, message));
                Environment::Development
            }
        },
        None => Environment::Development,
    };

    let log_level = match last_value(vars, LOG_LEVEL) {
        Some(raw) => match raw.parse::<LogLevel>() {
            Ok(value) => value,
            Err(message) => {
                issues.push(Issue::new(LOG_LEVEL, message));
                LogLevel::Info
            }
        },
        None => LogLevel::Info,
    };

    if issues.is_empty() {
        Ok(Env {
            node_env,
            log_level,
        })
    } else {
        Err(issues)
    }
}

/// Parse the real process environment.
///
/// # Errors
///
/// Returns the same issues as [`parse_env`].
pub fn load_env() -> Result<Env, Vec<Issue>> {
    parse_env(&std::env::vars().collect::<Vec<_>>())
}

/// The last value listed for `key`, or `None` when the key is absent.
fn last_value<'a>(vars: &'a [(String, String)], key: &str) -> Option<&'a str> {
    vars.iter()
        .rev()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_defaults_when_optional_variables_are_absent() {
        let env = parse_env(&[]);

        assert_eq!(env, Ok(Env::default()));
    }

    #[test]
    fn keeps_values_that_are_present() {
        let env = parse_env(&[
            (String::from(NODE_ENV), String::from("production")),
            (String::from(LOG_LEVEL), String::from("warn")),
        ]);

        assert_eq!(
            env,
            Ok(Env {
                node_env: Environment::Production,
                log_level: LogLevel::Warn,
            })
        );
    }

    #[test]
    fn errors_naming_the_offending_variable() {
        let result = parse_env(&[(String::from(NODE_ENV), String::from("staging"))]);

        assert!(result.is_err(), "NODE_ENV=staging must fail validation");
        let issues = match result {
            Ok(_) => unreachable!("NODE_ENV=staging must fail validation"),
            Err(issues) => issues,
        };
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].path, NODE_ENV);
    }

    #[test]
    fn errors_for_every_bad_variable_so_none_is_hidden() {
        let result = parse_env(&[
            (String::from(NODE_ENV), String::from("staging")),
            (String::from(LOG_LEVEL), String::from("loud")),
        ]);

        assert!(result.is_err(), "both variables must fail validation");
        let issues = match result {
            Ok(_) => unreachable!("both variables must fail validation"),
            Err(issues) => issues,
        };
        assert_eq!(issues.len(), 2);
    }
}
