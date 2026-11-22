---
name: write-tests
description: Writes tests in this project's house style — hermetic, behaviour-first, assertion-bearing, and able to survive mutation testing. Use when adding or changing tests, when coverage needs to move, or when a test is failing for reasons that look like the test's fault.
---

The failure mode this project cares about is not the missing test. It is the
test that passes without checking anything — and that one is invisible to a
test run, a coverage number and a diff review alike.

Write with that in mind.

## Where a test goes

- Unit tests sit beside the code, in a `#[cfg(test)]` module in the same file.
- They must be **hermetic**: no network, no real service, no clock you do not
  control, no dependence on test ordering.
- A test that needs a real external service lives in `tests/*_integration.rs`,
  excluded from the default suite.
- Pure logic worth testing directly belongs in `*_utils.rs`. Extracting is the
  standard fix when a line cannot be reached meaningfully through its caller.

## What to assert

- Assert on the **value**, not on the fact that something happened.
  `assert!(result.is_ok())`, a bare `is_some()` and a bare `!is_empty()` are how
  a test ends up asserting nothing. Prefer the exact value, or a message that
  would fail if the interesting part changed.
- Test **behaviour**, not implementation. A test that breaks on a rename but not
  on a wrong answer is a test that will be deleted the first time it is
  inconvenient.
- One idea per `#[test]`. The name should say what is true, not what is called:
  `errors_naming_the_offending_variable`, not `test_parse_env`.
- Do not snapshot internals. A snapshot of a structure nobody reads is a record
  that it changed, not a claim that it is right.

## What the linter will not let you do

Clippy runs on every test file. It fails:

- a test that unwraps/expects/panics instead of matching on the `Result`;
- `dbg!`/`println!` in the source under test;
- code that trips `clippy::all`.

Do not silence one of these. A test that trips a rule here is a test that is
not checking what its name says it checks.

## Proving the test is real

```bash
just test-mutation
```

`cargo mutants` changes the source one small edit at a time and reruns the
suite. A **surviving** mutant is a line no test pins down — coverage saw it
execute and nothing asserted on what it did.

- Read a survivor as a missing assertion, not as a line to delete.
- If the mutant is unkillable because the only caller cannot reach the
  interesting case, extract the logic to `*_utils.rs` and test it directly.
- Never lower a coverage floor in the `just test-coverage` recipe, or relax a
  lint cap in `clippy.toml`, to get to green. Both are ratchets.

## Before calling it done

```bash
just check
```

Deleting or skipping a test to make the gate pass fails the gate instead.
