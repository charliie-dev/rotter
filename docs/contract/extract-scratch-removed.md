---
id: extract-scratch-removed
tests:
  - multi_file_worktree_and_staged_diffs_clean_up_their_scratch
  - fifo_index_fails_fast
  - the_two_snapshots_are_written_directly_into_the_diff_subdirectory
  - each_diff_compares_the_two_files_of_its_own_subdirectory
  - only_old_scratch_directories_are_removed
behaviors: [extract-read-only]
covers:
  - src/git.rs::Scratch
  - src/git.rs::Scratch::new
  - src/git.rs::Scratch::diff_dir
  - src/git.rs::remove_stale
  - src/git.rs::remove_stale::DAY
  - src/git.rs::scratch_name
  - src/git.rs::private_dir
  - src/git.rs::diff
  - src/git.rs::diff_in
  - src/git.rs::drop_stat_only
  - src/git.rs::copy_index
  - src/git.rs::Scratch::drop
  - src/grammar.rs::open_regular
---

# The extraction deletes every temporary directory that it makes under `TMPDIR`, and fails at once if the index is not a regular file.

## Contract

- After an extraction with `--worktree` or `--staged`, nothing of the extraction stays in `TMPDIR`.
  This is also true for more than one changed file. For example, `TMPDIR` is empty before and after
  an extraction of three changed files. Each file has one hunk and one unit on the after side.
- If `.git/index` is a FIFO, `rotter extract` does not wait to read it. It stops with exit status
  2, stderr contains `not a regular file`, and `TMPDIR` has nothing left.
- For each diff, rotter writes the two snapshots of the file directly into one subdirectory of the
  scratch directory. The subdirectory has no other entry. Rotter gives `git diff --no-index` these
  two files.
- If a signal kills rotter, its scratch directory stays. When rotter makes a scratch directory, it
  deletes each scratch directory of the same user that is older than one day. But it does not delete
  the directory of a run that is still alive. It deletes no other entry of `TMPDIR`, and it does not
  follow a symbolic link.
- The name of a scratch directory contains the time in nanoseconds, and only the user can use it
  (mode `0700`). Thus rotter does not delete a directory `rotter-2026-12-25` of the user. Rotter
  ignores the setgid bit, because on Linux a new directory gets it from `TMPDIR`.
- While rotter runs, it holds a lock (`flock`) on its scratch directory. Thus another rotter does not
  delete the directory of a run that the user suspended.

## Why

- Rotter makes a private scratch directory under `TMPDIR`. For each diff, rotter uses a new
  subdirectory `diff-<n>/` of it. The test `each_diff_uses_a_fresh_subdirectory_removed_afterwards`
  of `git-scratch-files-fresh` asserts this. `diff_in` writes the files `before` and `after` there.
- The hook runs in each turn. Temporary files that stay slowly fill the temporary directory.
- The temporary diff input contains repository content. Content that stays on disk stays exposed for
  a longer time.
- A read from a FIFO makes the extraction hang until the timeout of the host stops it.
