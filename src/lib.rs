//! `straitjacket` — a template whose checks pass on the little code that is
//! here, and whose real job is the tooling and rules around the code.
//!
//! Replace `greet`/`run` with the real application, fill in
//! [`env`]-validated configuration in `src/env.rs` and `sample.env`, and keep
//! the module map in `agent_rules/03-code-walkthrough.md` current as files
//! appear and move.

pub mod architecture;
pub mod env;
pub mod env_utils;
pub mod logger;

use env::Env;

/// Greets `name`.
///
/// This is the pure core: given the same name it returns the same string, so
/// it is the part a test pins down directly.
#[must_use]
pub fn greet(name: &str) -> String {
    format!("Hello, {name}!")
}

/// Logs a greeting and returns it.
///
/// `env` is passed as a parameter rather than read from a module singleton:
/// a function that receives what it depends on is one a test can drive without
/// mutating process state. Logging goes through `tracing`, which is ambient;
/// carry per-call context in spans instead of passing a logger object.
#[must_use]
pub fn run(env: &Env, name: &str) -> String {
    let greeting = greet(name);
    tracing::info!(node_env = %env.node_env.as_str(), greeting = %greeting);
    greeting
}

/// Boot wiring: parse the environment once, install the logger, then run.
///
/// This is the only place that reaches for process state. A bad variable fails
/// here — naming itself — rather than somewhere inside a request.
///
/// # Errors
///
/// Returns an error when the process environment is invalid, or when the
/// tracing subscriber cannot be installed.
pub fn main() -> anyhow::Result<()> {
    let env = env::load_env().map_err(|issues| {
        anyhow::anyhow!(
            "Invalid environment:\n{}",
            env_utils::format_issues(&issues)
        )
    })?;
    logger::init(&env)?;
    let _ = run(&env, "world");
    Ok(())
}
