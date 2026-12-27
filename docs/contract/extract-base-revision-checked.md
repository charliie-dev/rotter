---
id: extract-base-revision-checked
tests:
  - base_mode_requires_a_resolvable_revision
  - an_empty_or_option_like_base_revision_is_refused
behaviors: [extract-modes]
covers:
  - src/git.rs::before_commit
  - src/git.rs::diff_args
  - src/git.rs::report_json
---

# Rotter stops with an error when the `--base` value is empty, starts with `-`, or is not a commit.

## Contract

- If the `--base <rev>` value is empty or starts with `-` (for example `-x` or `--output=x`), the
  extraction stops with an `invalid base revision` error.
- If the value does not resolve to a commit (for example `missing`), the extraction stops with an
  error.
- If the value resolves, the top-level `before.commit` of the report is the full id of that commit.
  Rotter compares that commit directly with the working tree. A commit after it (for example the
  current HEAD) does not change the before side.

## Why

- Rotter does not give an invalid value to git.
- Git treats a value that starts with `-` as an option. For example, `--output=x` makes git write a
  file.
- If rotter silently replaced an unresolvable base with another revision, the report compares the
  wrong range of changes.
