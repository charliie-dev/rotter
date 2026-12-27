---
id: extract-cli-mode-and-exit-status
tests:
  - cli_requires_an_explicit_mode_and_reports_incomplete_status
behaviors: [extract-modes, extract-exit-codes, skill-print]
covers:
  - src/main.rs::SKILL
  - src/main.rs::parse_args
  - src/main.rs::mode_arg
  - src/main.rs::main
  - src/main.rs::extract_command
  - src/main.rs::emit
  - src/git.rs::before_commit
---

# `rotter extract` accepts exactly one mode and its exit status separates complete, incomplete and failed results.

## Contract

- The modes are `--staged`, `--worktree`, `--base <rev>` and `--full`. `--base=<rev>` is the same as
  `--base <rev>`.
- `rotter extract` stops with exit status 2 in these cases:
  - The user gives no mode.
  - The user gives two modes.
  - The user gives `--staged` with `--include-untracked`.
  - The `--base` revision does not resolve.
- If the extraction is complete, the exit status is 0 and the JSON on stdout has
  `"complete": true`.
- If rotter cannot analyze a file completely (for example a syntax error makes the status
  `partial`), rotter still prints the JSON on stdout and the exit status is 1.
- `rotter --skill` prints the text of `skills/rotter-comment-review/SKILL.md` unchanged and the
  exit status is 0.

## Why

- If rotter guesses the base, the agent reviews a range of changes that the user did not ask for.
- The caller must use only the exit status to tell "trust the report", "the report has gaps", and
  "there is no report".
- The skill that ships with the binary must match the output format of this version.
