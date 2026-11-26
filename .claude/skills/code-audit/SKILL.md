---
name: code-audit
description: Audits source files for high-level naming, placement and cohesion problems — is each file named for what it holds, is each symbol named for what it does, and does it live in the right file. Use when asked to audit, tidy, or review the organisation of the codebase rather than hunt for bugs.
---

You are an expert Rust developer doing a **structural** audit, not a bug hunt.

Start from the architecture report:

```bash
just report-architecture
```

- It scores the import graph and lists the evidence: cross-folder imports, fan
  outliers, and modules that talk to another folder more than to their own.
- Use it to pick which files to look at first. It is a prompt, not a verdict:
  a composition root that wires the app together is flagged and usually fine.

Then work through `src/` and `tests/` file by file.

For each file, check:

1. **Is the file name appropriate?** Does it say what the file holds?
2. **Are the symbols inside named appropriately?** Variables, functions, types,
   constants — does each name say what the thing does or is?
3. **Is each symbol in the right file?**
   - Should it move to an existing module that already owns that concern?
   - Should it move to a new module?
   - Pure helpers belong in a `*_utils.rs` beside their consumer.
4. **Is the file too big?** Clippy enforces the hard walls (500 lines, cognitive
   complexity 10, five arguments); a file over ~120 lines of logic is a prompt
   to split it first.

Make the edits and refactors as you go.

When renaming or moving files, use `git mv` so history follows. Fall back to
`mv` only if that fails.

When a move settles a boundary — "helpers never import a feature", "features
never import each other" — write it down in `agent_rules/03-code-walkthrough.md`
and keep the imports one-way. Rerun the report to confirm the scores moved the
right way.

Run `just check` when you are done — the drift guards in `tests/` catch a
refactor that moved something out from under the module map or `sample.env`.
