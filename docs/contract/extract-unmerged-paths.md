---
id: extract-unmerged-paths
tests:
  - unmerged_paths_are_reported_even_without_a_diff_record
behaviors: [extract-exit-codes, extract-change-kinds]
covers:
  - src/git.rs::mark_unmerged
  - src/git.rs::change_kind
  - src/git.rs::Run::file
  - src/git.rs::extract_with
---

# Rotter lists a path in a merge conflict as `unmerged` and makes the report incomplete.

## Contract

- A path with unmerged entries in the index appears with `change: "unmerged"` in `--worktree`
  and `--base` modes. `complete` of the report is `false`. The tests check `--worktree` and
  `--base HEAD`.
- Rotter still lists the path if the working tree content is the same as the before side, or if the
  file does not exist. For example, someone writes the HEAD version back (`ours`), so git diff makes
  no record.

## Why

- The diff of HEAD against the working tree treats a conflict path as a normal edit. It does not
  list the path at all if the content is the same. Then the agent does not see the unresolved
  conflict.
- A file in conflict has no definite after content, so the report must not say that the analysis is
  complete.
