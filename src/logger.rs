//! The application logger.
//!
//! `print_stdout`/`print_stderr` are lint errors, so `tracing` plus this
//! subscriber is the only way out. Console output has no level, no structure
//! and no timestamp, which makes it useless the moment logs are aggregated
//! rather than read in a terminal.
//!
//! Production emits newline-delimited JSON, which is what log shippers parse.
//! Everything else gets the human-readable formatter.
//!
//! Carry context down a call path with spans rather than a logger object:
//! `tracing::info_span!("request", request_id = %id).in_scope(|| ...)`.

use tracing_subscriber::EnvFilter;

use crate::env::{Env, Environment};

/// Install the global `tracing` subscriber.
///
/// A second call with a subscriber already installed is a no-op: boot may run
/// more than once when a test exercises [`crate::main`].
///
/// # Errors
///
/// Returns an error when the subscriber cannot be installed for a reason other
/// than "one is already installed".
pub fn init(env: &Env) -> anyhow::Result<()> {
    let filter = EnvFilter::new(env.log_level.tracing_filter());

    let result = match env.node_env {
        Environment::Development | Environment::Test => {
            tracing_subscriber::fmt().with_env_filter(filter).try_init()
        }
        Environment::Production => tracing_subscriber::fmt()
            .json()
            .with_env_filter(filter)
            .try_init(),
    };

    match result {
        Ok(()) => Ok(()),
        Err(err) => {
            if err
                .to_string()
                .contains("a global default trace dispatcher has already been set")
            {
                Ok(())
            } else {
                Err(anyhow::anyhow!("failed to initialise logger: {err}"))
            }
        }
    }
}
