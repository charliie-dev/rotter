---
id: extract-deadline-and-cancel
tests:
  - stat_only_check_stops_at_the_run_deadline
  - a_cancelled_run_skips_the_files_it_has_not_started
  - a_cancellation_stops_the_run_before_the_next_side
  - passed_run_deadline_skips_remaining_files
  - statuses_of_the_sides_after_a_passed_run_deadline
  - a_dialect_a_conflict_and_an_untracked_link_after_a_passed_run_deadline
behaviors: [extract-deadline]
covers:
  - src/git.rs::Run::load
  - src/git.rs::Run::deadline_passed
  - src/git.rs::Run::changed
  - src/git.rs::Run::after_side
  - src/git.rs::Run::file
  - src/git.rs::drop_stat_only
  - src/git.rs::Options::cancelled
  - src/git.rs::extract_with
  - src/git.rs::is_zero
---

# After the run deadline or a cancellation, rotter skips the in-scope files that it did not start and marks the report incomplete.

## Contract

- The run deadline ([docs/terms.md](../terms.md)) applies to the full extraction. It is different
  from the parse limit of one file side (`parse_timeout_seconds`).
- After the run deadline, or if the cancel flag (`Options.cancel` in the library API) is `true`,
  rotter reads no more sides. Each in-scope side that it must still read has the `status`
  `parse_timeout`. After the run deadline, its `detail` is
  `skipped: the run's time budget ran out before this file`.
- Rotter reads the cancel flag again before each in-scope side that it must read. If the flag
  becomes `true` after rotter read one side, the next such side is `parse_timeout`.
- These statuses stay the same after the deadline:
  - `not_in_scope`, for an extension that is not in scope
  - `skipped_symlink`, for a link that git tracks
  - `skipped_submodule`, for a submodule.
- A side of a regular file without an extension has the status `parse_timeout`, because rotter did
  not read the first line.
- An added file has only the after side, and a deleted file has only the before side. Each of
  these sides that is in scope has the status `parse_timeout`.
- A shell dialect that is not supported, such as `.zsh`, is in scope, so its status is
  `parse_timeout`.
- In the `--staged` mode, the after side of a conflict in the index is still `unmerged`. In the
  `--worktree` mode, it is `parse_timeout`.
- An untracked link with an extension that is in scope, or with no extension, is `parse_timeout`.
  With an extension that is not in scope, it is `not_in_scope`.
- The skipped files are still in the report. After the run deadline, their `hunks` are empty,
  because rotter did not run a diff for them.
- In `--worktree` mode, git can list a changed file without a hash of its content. The content of
  such a file can be equal to the before blob, with only changed stat data. Rotter compares the
  content to find these files and removes them from `files`. After the deadline or a cancellation,
  rotter does not do these comparisons. The files that it did not compare stay in `files`.
- If a side has the status `parse_timeout`, `complete` of the report is `false`.
- If the cancel flag is `false`, rotter analyzes each file, and the report is complete.

## Why

- A hook has a total run time. If rotter continues after the time limit, the host stops it by force
  and there is no output. The caller can also cancel an MCP request. In both cases the extraction
  must stop soon.
- Rotter lists the skipped files and marks them as timed out. The agent then knows which files
  rotter did not analyze. A skipped file has no analysis result, so the report must not say that it
  is complete.
- Rotter must not drop a file that it did not compare, as if it had no change. If it does, the
  report omits a file that really changed.
- Rotter checks the time and the flag after it decides that a file side is in scope and before it
  reads the file. The mode and the extension can decide the scope without a read.
- Only a read shows that an untracked path is a link.
- In the library API, the deadline is `Options.deadline`.

## Not guarded

- The path or the mode can show that rotter does not analyze a file. Examples are a `.md` file and a
  link that git tracks. If this is true for each changed file, the run deadline or a cancellation
  does not make the report incomplete.
- A file without an extension is different, because rotter must read its first line.
- After a cancellation, the `detail` and the `hunks` are the same as after the run deadline.
- After a cancellation, an in-scope before side that rotter must still read is also `parse_timeout`.
  The listed tests check only the after side.
