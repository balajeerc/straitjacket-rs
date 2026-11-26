# Coding Guidelines

## Keeping the code walkthrough up-to-date

- The code walkthrough lives in `agent_rules/03-code-walkthrough.md`.
- Split it by area (one file per subsystem) once it outgrows a single file.
- When making changes to source code, update the walkthrough for the area you touched.
- When updating a file, check whether the matching walkthrough section is affected — if so, update it.
- Only update the files under `agent_rules/`. Other copies such as
  `.claude/rules/`, `.clinerules` and `.kilocode/rules/` are symbolic links to
  the `agent_rules` directory.

## Use `cargo` and `just`, never `npm` or aube

- Cargo is the package manager and build tool. The supply-chain guards live in
  `deny.toml`, read only by `cargo deny`.
- Tasks run as `just <recipe>`: `just check`, `just build`, `just test`.
- One-off binaries run as installed cargo subcommands: `cargo deny`, `cargo
  llvm-cov`, `cargo mutants`, `cargo +nightly udeps`.
- Never run `npm install` or `aube install`. There is no `package.json`.
- The toolchain is pinned in `rust-toolchain.toml`. Run `rustup component add
  llvm-tools-preview` if `cargo llvm-cov` asks for it.

## Always run `just check` before marking a task complete

- `just check` runs typecheck, format, lint, dependency rules, duplication
  detection, architecture scores, and tests-with-coverage.
- If it returns errors or warnings, fix them.
- `just fix` clears the mechanical ones — `cargo clippy --fix` plus `cargo fmt`.
  Run it first, then read what is left.
- Do not use `#[allow(...)]` (or `#![allow(...)]`) to silence a check without a
  written reason. Make a genuine effort to fix the issue; if a lint genuinely
  does not apply, switch it off in `Cargo.toml` with a comment saying why.
- Do not lower a coverage threshold or a lint cap to make the gate pass. Both
  are ratchets; they only go up.

## Keep functions and modules small and simple

- Extract as much logic as possible into pure functions in their own modules.
- For a module `my_thing.rs`, put its pure helpers in `my_thing_utils.rs`.
- Abstract complex behaviour into named helpers rather than inlining it.
- The lint config enforces the outer bounds: 500 lines per file, cognitive
  complexity 10, max 5 params. Treat those as the wall, not the target.
- Do not extract a single-use helper purely to get under a cap. A flat, linear
  function is often the honest shape.

## Architecture scores

- `just check-architecture` scores the import graph and fails on a breach.
- `just report-architecture` prints the full report: the scores plus the
  evidence behind them. Read it before restructuring anything.
- It is the check that catches a haphazard layout:
  - **folder fit** — how well the folders match the way modules import each
    other;
  - **propagation cost** — how far a change can ripple;
  - **fan-out** — how many modules one module imports;
  - **folder cycles** — folders that import each other.
- Fix a breach by moving code, not by moving the threshold. The thresholds in
  `src/architecture/thresholds.rs` are ratchets: tighten them, never loosen
  them.
- The report also lists modules that look misplaced. That list is a prompt,
  not a verdict. A composition root is flagged and usually belongs where it is.
- The graph is parsed from this crate's `mod` and `use` statements. There is no
  dependency-cruiser for Rust above the dependency bar, so the parser is ours.
- Once a refactor settles a boundary, write it down in the walkthrough. The
  score says the shape is good; the prose stops the next change undoing it.

## Formatting

- `rustfmt` owns formatting. `clippy` does not.
- Line width is 100 columns, set by `max_width` in `rustfmt.toml`.
- `just check-format` is what fails the gate on unformatted code.

## Deferred work

- A deferral has to carry a date. An undated marker fails the gate.

  ```rust
  // TODO [2026-12-01]: drop the shim once the upstream fix ships
  ```

- On that date the gate fails and someone decides again.
- `tests/deferred_work.rs` enforces it. It scans every source file under
  `src/` and `tests/` for a marker at the start of a comment. Only the
  `[YYYY-MM-DD]` form is supported.
- It is a test, not a lint — `clippy` bans the marker outright if told to, which
  leaves no form of the comment that passes.
- The example lives here, in markdown, because the scan reads source comments
  and a comment demonstrating the marker would itself be an undated marker.

## Types and safety

- `unsafe_code` is forbidden. Do not add an `unsafe` block to make an error go
  away.
- No `unwrap`, no `expect`, no `panic` in library code — all are lint errors.
  Return `Result` (or `Option`) and propagate; the caller deals with the
  `Err`.
- Prefer a `match` over a type to be exhaustive. Adding a variant should break
  the build at every `match`, not fall through at runtime.
- Don't reach for `println!`/`eprintln!`. Use `tracing`; `print_stdout` and
  `print_stderr` are lint errors.

## Configuration and logging

- Read configuration from `env::load_env()` in `src/env.rs`. Never
  `std::env::var` at a call site.
- Add a new variable to `src/env.rs` and `sample.env` in the same change —
  `tests/drift_guard.rs` checks both directions.
- Production logs are newline-delimited JSON; development gets the
  human-readable formatter. That wiring lives in `src/logger.rs`.

## Dependencies

- A new dependency is added only when its GitHub repository has at least 2,000
  stars, or it is first-party to a project that clears the bar on its own.
  - Check before adding. The crates.io name is not the repo name — resolve the
    real repository first (`cargo info <crate>` and open the repository URL),
    then read its stars with `gh api repos/{owner}/{repo} --jq .stargazers_count`.
  - If a candidate is below 2,000 stars (and not first-party), do not add it
    silently. Report the star count to the user and ask for explicit permission.
  - Third-party binaries (cargo subcommands, scanners) are dependencies too.
    Apply the same check to the tool's repository, then pin an exact version in
    `mise.toml` (or `cargo install --locked --version <exact>`).
- Cargo has no native release-age gate, so the 30-day maturity window is a
  procedure, not a machine check: range a new dependency at the newest version
  at least 30 days old, and confirm the publish date before committing.
- Use `cargo add` with the resolved, matured version. `cargo` does not run
  install scripts, but build scripts (`build.rs`) run arbitrary code at build
  time — treat a crate with a non-trivial `build.rs` as needing a review.
- `cargo update` refreshes transitive versions. After any lockfile change, check
  the publish date of every newly locked version.
- Vulnerability exceptions are per-advisory and reasoned, in
  `[advisories].ignore` in `deny.toml` and mirrored in `osv-scanner.toml` — not
  a lowered severity threshold. A drift guard holds the two lists together.
- A waiver that waits on a fix expires. It carries `ignoreUntil` in
  `osv-scanner.toml`: the day the fix clears the 30-day gate. On that date the
  commit gate fails until the bump lands.

## Tests

- Unit tests live beside the code, in a `#[cfg(test)]` module in the same file.
- Tests that need a real external service are integration tests under `tests/`
  with a `_integration.rs` suffix, excluded from the default run.
- Coverage has a floor, checked by `just test-coverage`. Deleting or skipping a
  test to get to green fails the gate instead.

### Mutation testing

- `just test-mutation` runs `cargo mutants`. The pre-push hook runs it.
- It changes the source one small edit at a time and reruns the suite: `>`
  becomes `>=`, a string becomes `""`, a branch is dropped.
- A mutant that survives is a line no test pins down. Coverage cannot see this —
  the line ran, nothing asserted on what it did.
- Read a survivor as a missing assertion, not as a line to delete.
- If a line is unkillable because the only caller cannot reach the interesting
  case, extract it to `*_utils.rs` and test it directly. That is how
  `src/env_utils.rs` came to exist.
- The gate is `cargo mutants --exit-code`: any survivor fails. It is a ratchet.
- It is deliberately not in `just check`: that runs on every commit, and a
  mutation run does not fit in a commit gate.

### Duplication

- `just check-duplication` runs `jscpd` over `src/`, with a duplication
  threshold of 0: any block of at least 10 lines repeated anywhere in `src/`
  fails the gate.
- Copy-paste is the one smell coverage and mutation cannot see — the lines run,
  and are tested, in two places. jscpd is the detector for it.
- Fix a report by extracting the shared block into a helper in `*_utils.rs`.

### The numbers, and what actually holds them

Every number below is quoted in prose somewhere in this file or the README, and
enforced by a config file. `tests/drift_guard.rs` reads both and fails when they
disagree, so a cap cannot be relaxed in a config while the rules still claim the
old value.

| Setting                 | Value | Held in       |
| ----------------------- | ----- | ------------- |
| `cognitive-complexity`  | 10    | `clippy.toml` |
| `too-many-arguments`    | 5     | `clippy.toml` |
| `too-many-lines`        | 500   | `clippy.toml` |
| `max_width`             | 100   | `rustfmt.toml`|
| `coverage.thresholds`   | 80    | `justfile`    |
| `duplication.min-lines` | 10    | `justfile`    |
| `duplication.threshold` | 0     | `justfile`    |
| `MIN_MODULES`           | 20    | `src/architecture/thresholds.rs` |
| `MIN_FOLDER_FIT`        | 30    | `src/architecture/thresholds.rs` |
| `MAX_PROPAGATION_COST`  | 35    | `src/architecture/thresholds.rs` |
| `MAX_FAN_OUT`           | 15    | `src/architecture/thresholds.rs` |

Change the config and this table together. Both directions are checked: a row
with no probe behind it fails just as loudly as a probe with no row.

### Drift guards

- `tests/drift_guard.rs` holds the "change these two things together" rules, as
  assertions.
- Today:
  - `src/env.rs` against `sample.env`, both directions;
  - `src/` and `tests/` against the walkthrough's module map, both directions;
  - the agent-rules mirrors (`.claude/rules`, `.clinerules`, `.kilocode/rules`)
    against `agent_rules/`, every file;
  - `AGENTS.md` against the contents of `agent_rules/`;
  - the numbers table above against the configs that hold each number;
  - `[advisories].ignore` in `deny.toml` against `osv-scanner.toml`;
  - every `ignoreUntil` in `osv-scanner.toml` against today's date.
- Add a guard there whenever a rule is written as "keep X and Y in step". Prose
  gets followed nine times in ten, and the tenth failure is silent.
