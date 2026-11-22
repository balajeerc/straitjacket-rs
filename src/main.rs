//! Binary entry point.
//!
//! Deliberately a two-line shell around [`straitjacket::main`]: boot wiring
//! lives in the library, where an integration test can reach it.

fn main() -> anyhow::Result<()> {
    straitjacket::main()
}
