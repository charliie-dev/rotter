---
id: extract-deadline-and-cancel
tests:
  - stat_only_check_stops_at_the_run_deadline
  - a_cancelled_run_skips_the_files_it_has_not_started
behaviors: [extract-deadline]
covers: [src/git.rs]
---

# If `Options.deadline` passes or `Options.cancel` is `true`, rotter skips the files that it did not start and marks the report incomplete.

## Contract

- In `--worktree` mode, git can list a changed file without a hash of its content. The content of
  such a file can be equal to the before blob, with only changed stat data. Rotter compares the
  content to find these files and removes them from `files`.
- If `Options.deadline` is in the past, or the `Options.cancel` flag is `true`, rotter does not do
  these comparisons. The files that it did not compare stay in `files`.
- The status of each in-scope side of a file that rotter did not start is `parse_timeout`. In the
  test, the cancel case checks the after side.
- In both cases, `complete` of the report is `false`.
- `Options.deadline` is the time limit of the full extraction. It is different from the parse time
  limit of one file (`parse_timeout_seconds`).
- If the cancel flag is `false`, rotter analyzes each file, and the report is complete.

## Why

- The hook has an overall soft time limit, and the caller can cancel an MCP request. In both
  cases the extraction must stop soon after the time limit.
- Rotter must not drop a file that it did not compare, as if it had no change. If it does, the
  report omits a file that really changed.
- A skipped file has no analysis result, so the report must not say that it is complete.
- Rotter can decide some sides without a read, from the extension or the mode of the file. A side
  that is `not_in_scope`, `skipped_symlink` or `skipped_submodule` by these rules keeps that status.
  A file without an extension is `parse_timeout`, because rotter did not read its first line. No
  test guards this yet.
