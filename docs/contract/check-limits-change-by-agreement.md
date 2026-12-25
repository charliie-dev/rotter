---
id: check-limits-change-by-agreement
tests: []
covers:
  - deny.toml
  - .cargo/mutants.toml
  - .opengrep/**
  - .codeql/suppressions.json
---

# The limits and the exclusions of the checks change only after the maintainer agrees, and the reason is next to each change.

## Contract

- These files hold limits and exclusions of the checks:
  - `deny.toml`: the advisories, licenses, crates and sources that cargo-deny accepts
  - `.cargo/mutants.toml`: the mutants that cargo-mutants does not test
  - `.opengrep/`: the opengrep rules of rotter, and the files that each rule excludes
  - `.codeql/suppressions.json`: the CodeQL alerts that are false positives
  - `mise.toml`: only the CRAP limit and the alert filter of the `codeql` task
- Before a limit, an exclusion or an opengrep rule in these files changes, the maintainer agrees to
  the change.
- The reason is next to the change: in a comment, or in the `reason` field of
  `.codeql/suppressions.json`.

## Why

- A weaker limit makes each later change pass with less proof, and no check fails because of it.
- A reader who finds an exclusion without a reason cannot know if it is still correct.
- No test guards this Contract, because a program cannot see if the maintainer agreed. A reviewer
  makes sure of it. The `covers` list lets the hooks of the imp plugin show this Contract to an
  agent that edits one of these files.
- `mise.toml` is not in `covers`, because only two parts of it are limits. Its other parts are the
  pinned tools and the tasks.
- `imp:check` accepts a changed Contract without tests only if each changed file is a Markdown file
  or is in `docs/` or `.github/`. A change to this Contract goes in such a pull request.
