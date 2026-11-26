# Source Code Walkthrough

## Module map

```
src/
├── main.rs        # binary shell; delegates to the library
├── lib.rs         # public API: greet, run, main
├── architecture.rs    # facade: re-exports the scoring modules below
├── architecture/
│   ├── analysis.rs    # every score and finding, computed once
│   ├── fan.rs         # fan-in, fan-out, instability
│   ├── folders.rs     # folder of a module, cross-folder links, folder cycles
│   ├── gate.rs        # thresholds and the breaches they produce
│   ├── graph.rs       # the module graph, joined from modules and imports
│   ├── imports.rs     # the `use` syntax: expansion and resolution
│   ├── misplaced.rs   # modules pulled harder by another folder
│   ├── reach.rs       # reachability, shared by the module and folder views
│   ├── report.rs      # the markdown report
│   ├── scores.rs      # folder fit and propagation cost
│   └── thresholds.rs  # the numbers the gate and the report read
├── bin/
│   └── architecture.rs    # CLI: sources in, report out, exit code
├── env.rs         # parsed, validated process environment
├── env_utils.rs   # pure helpers for env
└── logger.rs      # tracing subscriber setup
tests/
├── drift_guard.rs    # asserts the repo still agrees with itself
├── deferred_work.rs  # fails on an undated or expired deferral marker
└── smoke.rs          # boots the library once
```

This map is enforced. `tests/drift_guard.rs` fails when a file under `src/` or
`tests/` is missing from it, or when it names a file that no longer exists.

## Conventions

- Document the ones a reader cannot infer from the code: units, timezones,
  sign conventions, what is authoritative when two sources disagree.
- Record WHY a non-obvious decision was made, not just what it was. The reason
  is what stops it being undone by the next person.

## Areas

### Environment — `env.rs`

- `env::load_env()` is the only sanctioned way to read configuration.
- Never read `std::env::var` directly outside this file.
- Parsing happens once, at boot, in `main()`. A bad variable fails there,
  naming itself.
- `parse_env` is exported for tests, so the failure path is testable without
  mutating the real process environment.
- `SCHEMA_KEYS` is the one list the drift guard and the parser both read.
- Adding a variable means editing `env.rs` **and** `sample.env` together.
- Rust has no import-time side effects, so there is no module-level singleton
  the way the TypeScript template had one; `main()` parses once and passes the
  result where it is needed.

### Environment helpers — `env_utils.rs`

- `Issue` and `format_issues` render validation problems as one indented
  `path: message` line each.
- They live in their own module so a test can drive them with a nested path.
- The real schema is flat, so its issues are always one segment long — inline,
  a dotted join would be a line no test could pin down. Mutation testing is
  what surfaced that.

### Drift guards — `drift_guard.rs`

- Turns the "keep X and Y in step" rules into assertions.
- Guards six pairings today:
  - every key in `SCHEMA_KEYS` is documented in `sample.env`, and the reverse;
  - every file under `src/` and `tests/` appears in the module map above, and
    the reverse;
  - every agent-rules mirror still serves the same content as `agent_rules/`,
    file by file;
  - `AGENTS.md` links every rule file and no others;
  - every number quoted in the table in `agent_rules/02-coding-guidelines.md`
    matches the config that holds it;
  - the advisories waived in `deny.toml` are exactly the ones waived in
    `osv-scanner.toml` — two scanners, one reviewed list.
- It also fails when a waiver in `osv-scanner.toml` reaches its `ignoreUntil`
  date. Dates compare as `YYYY-MM-DD` strings, as in `deferred_work.rs`.
- A probe that stops matching fails the same way a drifted number does: loudly,
  naming the setting.
- It resolves the repo root from `CARGO_MANIFEST_DIR`. `cargo mutants` copies
  the project into a sandbox before mutating it, and these are assertions about
  the repository, not about `std::env::current_dir()`.
- Add a guard here whenever a rule is written as "change these two together".

### Deferred work — `deferred_work.rs`

- Enforces the dated-deferral rule in `agent_rules/02-coding-guidelines.md`.
- Scans every `.rs` file under `src/` and `tests/`, recursively.
- A marker counts only at the start of a comment. The word mid-sentence is not
  a deferral.
- Dates compare as `YYYY-MM-DD` strings in UTC. A marker expires on its date,
  not the day after.
- The scanner is tested against inline samples first. A pattern that silently
  matches nothing would otherwise read as a clean repository.

### Logging — `logger.rs`

- `print_stdout`/`print_stderr` are lint errors. `tracing` is the way out.
- Production emits newline-delimited JSON. That is what log shippers parse.
- Everything else gets the human-readable formatter.
- `init` is idempotent: a second subscriber is not an error, because a test may
  boot the application more than once in a process.
- Carry context in spans rather than passing a logger object.

### Lint — `Cargo.toml`, `clippy.toml`

- `clippy::all` is denied, plus the bans that spell the safety rules: no
  `unsafe`, no `unwrap`, no `expect`, no `panic`, no `println!`, no `dbg!`.
- The caps — cognitive complexity 10, five arguments, 500 lines per file — live
  in `clippy.toml` and are quoted in the rules' numbers table.
- `-D warnings` in the `just lint` recipe is the `denyWarnings` equivalent: a
  warning is a failure, the severity only changes the wording.
- `rustfmt` owns formatting (`rustfmt.toml`); clippy enables no formatting rules.

### Architecture scores — `src/architecture/`

- Scores the shape of the import graph, so a haphazard layout fails the gate
  before anyone has to notice it.
- The graph is parsed from this crate's own source. There is no Rust
  dependency-cruiser above the dependency bar (`cargo-modules` and friends sit
  far below it), so `graph.rs` joins the edges and `imports.rs` reads the `use`
  syntax.
  - A `mod child;` declaration is an edge from parent to child: the parent
    compiles the child.
  - A `use` path is an edge to the module that owns the named item. Brace
    groups, globs and aliases are expanded; `crate::`, `super::` and `self::`
    resolve against the file's own module path.
  - An external crate, or a path to something the crate does not own, is not an
    edge.
  - An import of a parent module is dropped: the `mod` edge already records it,
    and counting it would turn an inline test module's `use super::*;` into a
    folder cycle between a module and its own parent.
  - `src/bin/` is not a module of the library — it is a separate crate root —
    so the CLI is outside the scored graph, coverage and mutation alike.
- A module's folder is the directory that directly holds it. Nested folders
  count as separate folders, because that is the finest split the tree makes.
- The scores:
  - **Folder fit** — directed modularity (Newman) of the folder split. 0 is
    no better than chance; one folder is exactly 0; it can go negative.
  - **Propagation cost** — MacCormack's density of the transitive closure. Each
    module counts as reaching itself, so the floor is `1 / modules`.
  - **Fan-out** — this project's modules a module imports.
  - **Folder cycles** — folders that import each other, directly or round a
    loop. No module cycle is needed for one.
- Evidence, reported but never gated:
  - every cross-folder import, grouped by folder pair;
  - the fan-in and fan-out outliers, with Martin's instability;
  - **misplaced modules** — feature envy at file level. A module with at least
    two links to one other folder, and more than to its own. Both import
    directions count.
- Folder fit and propagation cost are statistics, and swing on one import in a
  small graph. They are gated only from `min_modules` up. Fan-out and folder
  cycles are counts, gated at any size.
- Fractions are compared as whole percentages: the same figure the report
  prints. A breach never shows a value that looks like it passes.
- An empty graph is an error. Every score would read a scan that found nothing
  as a perfectly tidy codebase.
- `src/bin/architecture.rs` is a shell around tested library functions: reads
  `src/`, renders the report, maps breaches to an exit code. It is excluded
  from coverage by `justfile` and from mutation by `.cargo/mutants.toml`.
- The thresholds live in `src/architecture/thresholds.rs`, as constants. They
  are starting points — calibrate them once the project has real code — and
  then ratchets: tighten, never loosen. `tests/drift_guard.rs` holds the rules'
  numbers table to them.

### Entry point — `lib.rs` and `main.rs`

- `run(env, name)` takes the parsed environment as a parameter. That is the
  pattern to copy.
- `main()` is the only place that reaches for process state.
- `src/main.rs` is a two-line shell so boot wiring is testable through the
  library.
