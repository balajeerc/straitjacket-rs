---
name: add-dependency
description: Adds a Rust dependency to this project the way its rules require — resolve the real repository, check the star count, pick a version old enough to trust, and confirm the build/lockfile state. Use whenever a crate is about to be added, swapped, or upgraded across a major version, including a pinned third-party binary or cargo subcommand.
---

Adding a dependency here is a procedure, not a judgement call. Work through it
in order. Stop at the first step that fails and report, rather than working
around it.

## 1. Resolve the real repository

The crates.io name is not the repository name. Check it explicitly:

```bash
cargo info <crate>
```

Open the `repository` URL and note the GitHub owner and repo.

## 2. Read the star count

```bash
gh api repos/{owner}/{repo} --jq .stargazers_count
```

**The bar is 2,000 stars.** One thing clears it without meeting it:

- the crate is first-party to a project that clears the bar on its own — an
  official subcommand or plugin counts as the project it plugs into.

If it clears the bar, continue. If it does not:

- **Stop.** Do not add it.
- Report the crate, its repository, and the star count to the user.
- Ask for explicit permission.
- If granted, add a row to _Recorded exceptions to the star threshold_ in
  `agent_rules/02-coding-guidelines.md`. An exception nobody wrote down is
  indistinguishable from the rule not being followed.

Cargo subcommands and scanners are dependencies too, even though they never
appear in `Cargo.toml`. The same check applies to the tool's repository — and
once it passes, pin an exact version in `mise.toml` (or `cargo install --locked
--version <exact>`). Never fetch `latest`, and never pipe a download into a
shell.

## 3. Pick a version that is at least 30 days old

Cargo has no release-age gate, so the 30-day window is a procedure. Check the
publish date of the version you are ranging:

```bash
cargo info <crate>@<version> | grep -i published
```

Range at the newest version at least 30 days old — `x.y = "<mature>"`, not the
one published this week. Confirm the date with evidence before committing.

A crate with a non-trivial `build.rs` runs arbitrary code at build time. Read
it before adding, and record what it does in the commit message or summary.

## 4. Add it with cargo

```bash
cargo add <crate> --vers <mature-version>
```

`cargo` does not run install scripts, but it will resolve and write a new
`Cargo.lock`. Do not hand-edit `Cargo.toml` to pin a transitive dependency — use
`[patch]` or a direct dependency floor only after reading what it does.

Never add a `MAL-*`-flagged crate. If `cargo deny` or osv-scanner flags one,
remove it rather than ignoring the advisory.

## 5. Confirm nothing else moved

```bash
just check
```

`cargo deny check` is the one to watch: a new license or source must still pass
the `deny.toml` policy, and `[advisories]` must stay in sync with
`osv-scanner.toml`.

## 6. Say what changed and why

In the commit message or the summary, name the crate, what it replaced or
added, and the star count if it was an exception. The next person reading the
lockfile diff should not have to reconstruct the reasoning.
