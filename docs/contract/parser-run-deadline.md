---
id: parser-run-deadline
tests:
  - passed_run_deadline_skips_remaining_files
  - statuses_of_the_sides_after_a_passed_run_deadline
behaviors: [extract-deadline]
covers: [src/git.rs]
---

# When the time limit of the whole extraction is over, rotter skips the files that it did not start.

## Contract

- If the time of `Options.deadline` is over, each file side that is in scope and that rotter must
  still read has the `status` `parse_timeout`.
  - In the test, the before side and the after side of both modified files have this status.
- These statuses stay the same after the deadline:
  - `not_in_scope`, for an extension that is not in scope
  - `skipped_symlink`, for a link that git tracks
  - `skipped_submodule`, for a submodule.
- A side of a regular file without an extension has the status `parse_timeout`, because rotter did
  not read the first line. In the test, the file `script` has no extension.
- An added file has only the after side, and a deleted file has only the before side. Each of
  these sides that is in scope has the status `parse_timeout`.
- The `hunks` of these files are empty. Rotter did not run a diff for them.
- The files are still in the report, and `complete` in the report is `false`.

## Why

- A hook has a total run time. If rotter continues after the time limit, the host stops it by force
  and there is no output.
- Rotter lists the skipped files and marks them as timed out. The agent then knows which files
  rotter did not analyze.
- Rotter checks the time of `Options.deadline` after it decides that a file side is in scope and
  before it reads the file. The mode and the extension can decide the scope without a read.
- A shell dialect that is not supported, such as `.zsh`, is in scope. After the deadline, its status
  is `parse_timeout`. No test guards this yet.
- In the `--staged` mode, the after side of a conflict in the index is `unmerged` also after the
  deadline. No test guards this yet.
- Only a read shows that an untracked path is a link. After the deadline, such a link is
  `parse_timeout` if its extension is in scope or if it has no extension. No test guards this yet.
