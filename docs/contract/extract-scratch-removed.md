---
id: extract-scratch-removed
tests:
  - multi_file_worktree_and_staged_diffs_clean_up_their_scratch
  - fifo_index_fails_fast
  - the_two_snapshots_are_written_directly_into_the_diff_subdirectory
behaviors: [extract-read-only]
covers: [src/git.rs]
---

# The extraction deletes every temporary directory that it makes under `TMPDIR`, and fails at once if the index is not a regular file.

## Contract

- `TMPDIR` is empty before the test. After `--worktree` and after `--staged` extract three changed
  files, `TMPDIR` is empty again. Each file has one hunk and one unit on the after side.
- If `.git/index` is a FIFO, `rotter extract` does not wait to read it. It stops with exit status
  2, stderr contains `not a regular file`, and `TMPDIR` has nothing left.
- `diff_in` writes the two snapshots of a file directly into the directory that it gets, as the
  files `before` and `after`. The directory has no other entry.

## Why

- Rotter makes a private scratch directory under `TMPDIR`. For each diff, rotter uses a new
  subdirectory `diff-<n>/` of it. The test `each_diff_uses_a_fresh_subdirectory_removed_afterwards`
  of `git-scratch-files-fresh` asserts this.
- `diff` gives the subdirectory `diff-<n>/` to `diff_in`. No test guards this yet, because rotter
  deletes the subdirectory after the diff.
- Rotter runs `git diff --no-index` on the two snapshots. No listed test asserts this command.
- The hook runs in each turn. Temporary files that stay slowly fill the temporary directory.
- The temporary diff input contains repository content. Content that stays on disk stays exposed for
  a longer time.
- A read from a FIFO makes the extraction hang until the timeout of the host stops it.
