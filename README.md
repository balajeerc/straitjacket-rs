<p align="center">
  <img src="assets/straitjacket.svg" alt="A canvas straitjacket, sleeves crossed and buckled" width="220">
</p>

<h1 align="center">straitjacket</h1>

<p align="center">
  <strong>A Rust template that keeps coding agents from wriggling out of the rules.</strong>
</p>

<p align="center">
  Rust 2024 · clippy + rustfmt · jscpd · cargo llvm-cov · cargo-mutants · cargo-deny · gitleaks · osv-scanner
</p>

---

## Why

Coding agents are fast, tireless, and very good at _looking_ done. Left loose,
they will:

- write a test that runs the line but asserts nothing;
- add an `#[allow(...)]` and call the warning fixed;
- lower a coverage threshold to get to green;
- install a crate that was published yesterday;
- change the code and leave the docs describing the old version;
- scatter files across folders, with imports wired every which way;
- leave a `TODO` that nobody ever comes back to.

straitjacket makes each of those fail loudly, on your machine, before the
commit lands. It carries the tooling, the gate, and the agent rules and skills —
and almost no application code.

Read the original TypeScript version this was ported from at
[`balajeerc/straitjacket`](https://github.com/balajeerc/straitjacket).

## The buckles

| When an agent tries to…                     | …this stops it                                                        |
| ------------------------------------------- | --------------------------------------------------------------------- |
| silence a lint finding                      | `#[allow]` is discouraged; `-D warnings` fails on the warning          |
| ship a test with no assertion, or `.unwrap` | clippy denies `unwrap`/`expect`/`panic`; tests are linted too          |
| cover a line without really testing it      | `cargo mutants` mutation testing, on `pre-push`                       |
| paste the same block twice                  | `jscpd` duplication gate: threshold 0, 10-line minimum                |
| relax a cap or threshold quietly            | a drift guard checks every quoted number against its config            |
| let the docs drift from the code            | drift guards on the module map, `sample.env` and the rule mirrors      |
| park a `TODO` forever                       | an undated or expired deferral fails the gate                          |
| install something fresh or shady           | a 2,000-star dependency bar, 30-day maturity, cargo-deny + osv-scanner |
| write a 500-line file                       | clippy caps: complexity 10, 5 args, 500 lines                          |
| scatter code across folders, wired anyhow   | architecture scores over the import graph, gated on every commit       |
| reach for `println!` or `std::env::var`     | both are lint errors; `tracing` and `env` are the way out              |
| commit a secret                             | gitleaks scans the whole history on `pre-push`                         |

Like any straitjacket, it only works if the buckles are done up. `--no-verify`
slips straight out of both git hooks — see
[_The gate is two git hooks_](#the-gate-is-two-git-hooks).

## Getting started

```bash
rustup toolchain install           # rustup reads rust-toolchain.toml
cargo install --locked cargo-deny cargo-llvm-cov cargo-mutants jscpd
./scripts/install-hooks.sh         # or: just hooks-install
just check
```

`./scripts/install-hooks.sh` is a separate step on purpose. Nothing installs
git hooks as a side effect of a tool setup — that would be the Rust equivalent of
a lifecycle script. Without it, the hooks never run. `ls .git/hooks` should show
`pre-commit`, `commit-msg` and `pre-push`; check that if a commit sails through
with a failing check.

Then:

1. Set `name`, `description` and `repository` in `Cargo.toml`.
2. Fill in `agent_rules/01-overview.md` — what this project is.
3. Keep `agent_rules/03-code-walkthrough.md` current as the code appears.
4. Put your real variables in `src/env.rs` and `sample.env`.
5. Replace `greet`/`run` in `src/lib.rs`.

`just report-architecture` shows where the folders and the imports disagree.

## What's in the box

### Dev tooling

| Tool              | Role                                                                                             |
| ----------------- | ------------------------------------------------------------------------------------------------ |
| **rustup / rust-toolchain.toml** | pins the exact compiler plus rustfmt, clippy and llvm-tools            |
| **cargo**         | the package manager and build tool; `Cargo.lock` holds the resolution                             |
| **clippy**        | the type-aware linter; `-D warnings`, plus caps in `clippy.toml`                                  |
| **rustfmt**       | formatting, checked by the gate (`max_width = 100`)                                              |
| **just**          | the task runner; `just check` is the gate, `just fix` clears the mechanical noise                  |
| **cargo test**    | unit tests beside the code, integration tests in `tests/`; coverage thresholds                     |
| **cargo llvm-cov**| coverage with an 80% floor, on lines/functions/regions                                            |
| **cargo-mutants** | mutation testing — asks whether a test would have _failed_, not just whether it ran the line        |
| **jscpd**        | copy-paste detector (`src/`, threshold 0) — a clone no coverage or mutation sees                 |
| **cargo-deny**    | supply-chain guard: advisory database, banned sources, licences, in `deny.toml`                     |
| **osv-scanner**   | a second vulnerability scan, plus OSV's malicious-package advisories, on `pre-push`                |
| **gitleaks**      | secret scan over the whole history, on `pre-push`                                                 |
| **architecture scores** | `src/architecture/` — folder fit, propagation cost, fan-out and folder cycles over the parsed module graph |
| **conventional commits** | enforced on `commit-msg` by a local script                                              |

### Agent setup

```
AGENTS.md               # cross-tool entry point; a pointer, guarded by a test
agent_rules/            # the rules — the one real copy
├── 01-overview.md          what this project is (fill in)
├── 02-coding-guidelines.md house style + the `just check` rule
├── 03-code-walkthrough.md  the map agents navigate by
└── 04-committing.md        commit message conventions

.claude/rules  -> agent_rules   # symlinks, so every assistant reads one file
.clinerules    -> agent_rules
.kilocode/rules-> agent_rules

.claude/settings.json   # a read-only-command allowlist, to cut permission prompts
.claude/hooks/
└── format-edited-file.sh   # PostToolUse: rustfmt + clippy --fix, per edit
.claude/skills/
├── code-audit/         # structural audit: naming, placement, cohesion
├── add-dependency/     # the star check, the maturity window, denies
└── write-tests/        # house test conventions, and surviving mutation
```

Edit `agent_rules/` only. The three rule paths are symlinks to it.

`AGENTS.md` is the exception: a file cannot symlink to a directory, so it is a
hand-written pointer at `agent_rules/`. `tests/drift_guard.rs` asserts it still
names every rule file and no others.

**The edit-time hook is the highest-leverage piece here.** `just check` reports
mechanical problems only once a task is finished, by which point the fix is a
diff across many files competing for attention with real findings. Fixing
formatting and autofixable lint at the moment of the edit keeps the check's
output about things that need judgement.

The hook calls `rustfmt` and `cargo clippy --fix` directly, never `just`. `just`
may decide the tree is stale and install before running — from a hook that fires
on every edit, with nobody watching.

## Commands

| Command                          | What it does                                                        |
| -------------------------------- | ------------------------------------------------------------------- |
| `just check`                     | the gate — typecheck, format, lint, dep rules, architecture, coverage |
| `just fix`                       | `cargo fmt` + `cargo clippy --fix`. Run this before reading errors. |
| `just typecheck`                 | `cargo check --all-targets`                                         |
| `just lint`                      | `cargo clippy --all-targets --all-features -- -D warnings`          |
| `just check-format`              | `cargo fmt --all -- --check`                                        |
| `just test`                      | `cargo test`                                                        |
| `just test-coverage`             | `cargo llvm-cov`, thresholds enforced                               |
| `just test-mutation`             | `cargo mutants --exit-code` — any survivor fails                    |
| `just build`                     | `cargo build --release`                                             |
| `just check-duplication`         | `jscpd src`, threshold 0 — duplicated blocks fail                     |
| `just check-architecture`        | scores the import graph; fails on a breach                            |
| `just report-architecture`       | the scores, plus cross-folder imports, fan outliers and misplaced modules |
| `just check-dependency-rules`    | `cargo deny check` (advisories, bans, licences, sources)            |
| `just check-vulnerabilities`     | `cargo deny check advisories` on `pre-push`                         |
| `just scan-osv`                  | `osv-scanner` over `Cargo.lock`                                     |
| `just scan-secrets`              | `gitleaks` over the whole git history                               |
| `just check-unused`              | `cargo +nightly udeps` (needs nightly; see rules)                    |
| `just hooks-install`             | installs the git hooks (needed after a fresh clone)                  |

### The gate is two git hooks

There is no CI. The whole gate is local:

| Hook         | Runs                                                             |
| ------------ | ---------------------------------------------------------------- |
| `commit-msg` | conventional-commit validation                                    |
| `pre-commit` | `just check` — the entire thing, not a staged-files subset        |
| `pre-push`   | secret scan, `cargo deny` advisories, osv-scanner, build, mutants |

They are declared in `scripts/hooks/`. Every hook is a local script this
repository defines; no hook code is fetched from anywhere.

**Both hooks are bypassable.** `git commit --no-verify` and
`git push --no-verify` walk straight past them, and nothing downstream will
notice. This is a gate you choose to keep, not one imposed on you — worth
knowing before trusting a green branch you did not watch go green.

`just test-mutation` is deliberately **not** in `just check` — a mutation run
scales with suite size in a way a commit gate cannot absorb. `pre-push` is where
it runs.

### Verifying the verification

Three of the guards here exist for the failure mode specific to agentic coding:
output that looks verified without being verified.

- **Mutation testing** answers the question coverage cannot. Coverage says the
  line ran. `cargo mutants` changes the line and checks whether anything fails.
  A surviving mutant is a missing assertion.
- **The tests themselves are linted.** `unwrap`, `expect` and `panic` are errors
  even in `#[cfg(test)]`, so a test cannot assert nothing by construction.
- **`tests/drift_guard.rs`** turns the "change these two together" rules into
  assertions: `src/env.rs` against `sample.env`, `src/` against the
  walkthrough's module map, the agent-rule mirrors against `agent_rules/`, the
  rules' numbers table against the configs that hold each one, and the two
  scanners' ignore lists against each other. Those rules are prose, and prose
  fails silently.

## Architecture scores

Agents write code that works but lands anywhere: a helper in whichever folder
was open, imports criss-crossing between features, one module that knows
everything. No lint rule sees that. It only shows up in the shape of the import
graph.

`just check-architecture` measures that shape and fails the commit gate when it
degrades. The graph is parsed from this crate's own `mod` and `use` statements —
Rust has no dependency-cruiser above the dependency bar, so the scanner is ours.

| Score            | What it says                                                    | Gate                      |
| ---------------- | --------------------------------------------------------------- | ------------------------- |
| Folder fit       | how well the folders match the way modules import each other    | at least 30%, 20+ modules |
| Propagation cost | on average, how much of the codebase one change can ripple into | at most 35%, 20+ modules  |
| Fan-out          | how many of the project's modules one module imports            | at most 15                |
| Folder cycles    | folders that import each other, directly or round a loop        | none                      |

- **Folder fit** is Newman's modularity of the folder split: the share of
  imports that stay inside their folder, minus what chance would give. 0 is no
  better than random; a single flat folder is exactly 0; it can go negative.
- **Propagation cost** is MacCormack's: the density of the graph's transitive
  closure.
- The two percentages are statistics. On a handful of modules one import swings
  them, so they gate only from 20 modules up. Below that they are still
  reported.
- The thresholds live in `src/architecture/thresholds.rs`. They are starting
  points — calibrate them once the project has real code — and then ratchets:
  tighten, never loosen.

`just report-architecture` prints the scores plus the evidence an agent needs to
act on them:

- every cross-folder import, grouped by folder pair;
- the fan-in and fan-out outliers, with Martin's instability;
- **possibly misplaced modules** — a module with more links into one other
  folder than into its own. Feature envy at file level: the "move this" signal.
  It is a prompt, never gated.

The loop it is built for:

1. The gate fails, or the `code-audit` skill starts from the report.
2. The agent reads the evidence and decides what to move, merge or split. That
   judgement is the only subjective step.
3. Once a boundary settles, the agent writes it down in the walkthrough. The
   score says the shape is good; the prose keeps it that way.

The CLI under `src/bin/` is a shell around tested library functions. It is
excluded from coverage and mutation, like any entry point.

## Every opinionated choice in here

None of this is a default. Each line is a position someone took, and each one
can be reversed — see _Loosening the straps_.

### Package management

- **`cargo`, never `npm`, aube or a hand-rolled lockfile.** The lockfile and
  every supply-chain guard assume it.
- **`cargo-deny`, not a trust-me advisory flag.** `deny.toml` denies unknown
  registries, unknown git sources, copyleft and unlicensed crates by default.
- **No install scripts, by construction.** Cargo has no post-install hook, but a
  crate's `build.rs` is arbitrary code running at build time — treat one as
  needing review, exactly like an npm install script.
- **New dependencies need ≥2,000 GitHub stars**, or first-party status under a
  project that clears the bar on its own. Below that: stop, report the count,
  ask. Granted exceptions are written down in
  `agent_rules/02-coding-guidelines.md`, not just granted.
- **Nothing published in the last 30 days.** Cargo has no native release-age
  gate, so this is a procedure with evidence, not a machine check. Range a new
  dependency at the newest aged version.
- **Third-party binaries are pinned**, not `curl | sh` against a moving
  `latest`. `mise.toml` (or `cargo install --locked --version <exact>`) pins an
  exact version.
- **Vulnerability exceptions are per-advisory and reasoned**, in
  `[advisories].ignore` in `deny.toml` and mirrored in `osv-scanner.toml` — not
  a lowered severity threshold. A drift guard holds the two lists together.
- **A waiver that waits on a fix expires.** It carries `ignoreUntil` in
  `osv-scanner.toml`. On that date the commit gate fails until the bump lands.

### Types and safety

- **`unsafe_code` forbidden**, and the rest of the Rust safety rules with it:
  `unwrap`, `expect`, `panic`, `dbg!`, `println!` are all lint errors.
- **`unused` is denied.** Dead code, dead imports and dead deps fail the gate.
- **Exhaustive matches.** Adding a variant to the environment enum should break
  the build at every `match`, not fall through at runtime.
- **Pass the parsed environment.** `run(env, name)` receives its configuration;
  only `main()` reaches for process state.

### Lint and format

- **rustfmt owns formatting; clippy never does.** 100 columns
  (`rustfmt.toml`). No line-length lint rule is enabled.
- **clippy `all` is denied**, plus the safety bans above. The caps — cognitive
  complexity 10, five arguments, 500 lines — are the wall, not the target.
- **`-D warnings`.** A warning is a failure; the severity only changes the
  wording.
- **`println!` and `eprintln!` are errors.** `tracing` is the way out.
- **`std::env::var` is an error everywhere except `src/env.rs`.**
- **Deferrals carry a date.** `// TODO [2026-12-01]: ...`, enforced by
  `tests/deferred_work.rs`. A rule that bans the marker outright stays off on
  purpose.

### Tests

- **Unit tests sit beside the code** as `#[cfg(test)]` modules, and must be
  hermetic.
- **Integration tests are `tests/*.rs`.** Tests that need a real external
  service get a `_integration.rs` suffix and their own, excluded run.
- **Coverage has a floor and it is a ratchet.** It only goes up.
- **Mutation testing is a gate too.** `cargo mutants --exit-code` fails on any
  survivor.
- **The tests themselves are linted.** `unwrap`ing a `Result` in a test is a
  lint error, so a test cannot assert nothing by construction.
- **Duplication is a gate too.** `jscpd src`, threshold 0: any block of 10 lines
  or more repeated in `src/` fails. Coverage and mutation both see a copied
  block run and pass; jscpd is the detector for the one smell they cannot see.

### Structure

- **Pure helpers live in `<name>_utils.rs`** beside their consumer.
- **The shape of the import graph is scored**, not left to review. See
  [_Architecture scores_](#architecture-scores).
- **The scorer is part of the library**, so it is tested and mutated like the
  code it scores.
- **Dependencies are parameters.** `run(env, name)` takes its environment; only
  `main()` reads process state.
- **Configuration is parsed once, at boot**, in `src/env.rs`. A bad variable
  fails there, naming itself.
- **Logs are newline-delimited JSON in production**, via `tracing-subscriber`
  `json()`.

### Documentation and agents

- **`agent_rules/` is the one real copy.** `.claude/rules`, `.clinerules` and
  `.kilocode/rules` are symlinks to it; `AGENTS.md` is a pointer at it. Never
  edit a mirror.
- **The walkthrough is enforced, not aspirational.** A file under `src/` or
  `tests/` missing from its module map fails a test.
- **Numbers quoted in the rules are checked against the configs that hold them.**
- **Procedures are skills, not paragraphs.**

### Process

- **Conventional Commits**, enforced on `commit-msg`.
- **`pre-commit` runs the entire `just check`**, not a staged-files subset.
- **`pre-push` runs the slow half**: secret scan, two vulnerability scans,
  build, mutation tests.
- **There is no CI, and both hooks are bypassable.** Wiring `just check` and the
  `pre-push` list into whatever runner you have is the one thing worth adding
  back.

### Deliberately not here (Rust has no >1k-star equivalent)

- **Module-boundary linter.** The TypeScript template uses dependency-cruiser;
  the Rust options (`cargo-modules` and friends) are below the 2,000-star bar,
  so module boundaries live as rules plus the module-map drift guard instead.
- **Data/JSON formatting of Markdown.** Prettier is intentionally dropped; the
  toolchain stays Rust-only.
- **`cargo-audit` as a duplicate scanner.** `cargo-deny` already runs the RustSec
  advisory database; `osv-scanner` is the independent second opinion.

## Supply-chain guards

They live in `deny.toml`. `cargo deny check` is how you confirm a setting is
live.

| Setting                 | Effect                                                                 |
| ----------------------- | ---------------------------------------------------------------------- |
| `[advisories].ignore`   | advisories `cargo deny` is told to ignore, each one reviewed            |
| `[bans].deny`           | crates that would be blocked outright (empty until you have one)        |
| `multiple-versions`     | warns on duplicate transitive versions                                  |
| `[sources]`             | unknown registries and git sources are denied                           |
| `[licenses]`            | deny-by-default, with a reviewed permissive allowlist                   |

On top of those, `osv-scanner` checks the lockfile against OSV's
malicious-package advisories, and `gitleaks` scans the whole git history for
secrets.

There is no Dependabot. `cargo update --dry-run` (then a careful real
`cargo update`) is the manual equivalent; anything it proposes still has to
clear the 30-day window and the star bar.

## Loosening the straps

Every buckle comes undone on its own:

- Don't want the git hooks? Delete `scripts/install-hooks.sh` and run
  `rm .git/hooks/pre-commit .git/hooks/commit-msg .git/hooks/pre-push`.
- Don't want Conventional Commits? Delete `scripts/hooks/commit-msg` and the
  `commit-msg` line in `scripts/install-hooks.sh`.
- Only using one assistant? Delete the other two rule symlinks.
- Finding a rule too noisy? Switch it off in `Cargo.toml`'s `[lints]`, with a
  comment saying why.
- Mutation testing too slow once the suite grows? Drop `just test-mutation` from
  the `pre-push` hook and run it on a schedule instead.
- Don't want architecture scores? Drop `check-architecture` from `just check`,
  delete `src/architecture.rs`, `src/architecture/`, `src/bin/architecture.rs`
  and `.cargo/mutants.toml`, and remove their rows from the numbers table in
  `agent_rules/02-coding-guidelines.md`.
- Don't want a local secret scan? Delete `scan:secrets` and the gitleaks hook.

## Add when you publish

Nothing here assumes the project ships to a registry (`publish = false` in
`Cargo.toml`). When it does, `cargo package --list` and
`cargo publish --dry-run` belong in `just check` — they catch a missing file in
the tarball that no test can see.

`cargo-semver-checks` is the natural next guard. Its repository sits below this
template's 2,000-star dependency bar, so it is not adopted by default; ask
before adding it, as the rules require.

## License

BSD 2-Clause. See [`LICENSE`](./LICENSE).
