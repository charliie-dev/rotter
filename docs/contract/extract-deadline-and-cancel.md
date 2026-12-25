---
id: extract-deadline-and-cancel
tests:
  - stat_only_check_stops_at_the_run_deadline
  - a_cancelled_run_skips_the_files_it_has_not_started
  - a_cancellation_stops_the_run_before_the_next_side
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
- Each in-scope side that rotter must still read has the status `parse_timeout`. In the test, the
  cancel case checks the after side.
- Rotter reads the cancel flag again before each in-scope side that it must read. If the flag
  becomes `true` after rotter read one side, the next such side is `parse_timeout`.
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
- Some sides keep their status after the deadline, because rotter decides them without a read. The
  rule for these sides is in `parser-run-deadline`.
