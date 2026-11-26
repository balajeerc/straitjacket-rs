//! Architecture scores over this crate's own import graph.
//!
//! A haphazard layout passes every other check: the code compiles, the tests
//! pass, the lints are clean. It shows up only in the shape of the import
//! graph. `just check-architecture` scores that shape, and
//! `just report-architecture` prints the scores plus the evidence behind them.
//!
//! The pieces, in the order the report uses them:
//!
//! - [`graph`] — the module graph, read out of `src/`;
//! - [`scores`] — Newman's folder fit and MacCormack's propagation cost;
//! - [`fan`] — fan-in, fan-out and Martin's instability;
//! - [`folders`] — cross-folder imports and folder cycles;
//! - [`misplaced`] — modules another folder pulls harder than their own;
//! - [`gate`] — the thresholds and the breaches they produce;
//! - [`report`] — the markdown both commands print;
//! - [`thresholds`] — the numbers, held to the rules by a drift guard.
//!
//! There is no dependency to add: the graph is parsed from this crate's own
//! `mod` and `use` statements, because no Rust equivalent of dependency-cruiser
//! clears the 2,000-star dependency bar.

pub mod analysis;
pub mod fan;
pub mod folders;
pub mod gate;
pub mod graph;
mod imports;
pub mod misplaced;
pub mod reach;
pub mod report;
pub mod scores;
pub mod thresholds;
