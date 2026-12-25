---
id: parser-run-deadline
tests:
  - passed_run_deadline_skips_remaining_files
behaviors: [extract-deadline]
covers: [src/git.rs]
---

# When the time limit of the whole extraction is over, rotter skips the files that it did not start.

## Contract

- If the time of `Options.deadline` is over, each file side that is in scope and that rotter did not
  start has the `status` `parse_timeout`.
  - In the test, the before side and the after side of both modified files have this status.
- The `hunks` of these files are empty. Rotter did not run a diff for them.
- The files are still in the report, and `complete` in the report is `false`.

## Why

- A hook has a total run time. If rotter continues after the time limit, the host stops it by force
  and there is no output.
- Rotter lists the skipped files and marks them as timed out. The agent then knows which files
  rotter did not analyze.
- Rotter checks the time of `Options.deadline` after it decides that a file side is in scope. If it
  can decide this from the extension or the mode, a side that is not in scope keeps the status
  `not_in_scope`. An added or a deleted file has only one side. No test guards this yet.
- The hook sets `Options.deadline` from the time budget of the run.
