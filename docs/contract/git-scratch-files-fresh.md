---
id: git-scratch-files-fresh
tests:
  - each_diff_uses_a_fresh_subdirectory_removed_afterwards
  - write_helper_never_follows_a_planted_symlink
  - the_stat_only_check_takes_a_number_from_the_scratch_counter
behaviors: [extract-scratch]
covers:
  - src/git.rs::Scratch::diff_dir
  - src/git.rs::private_dir
  - src/git.rs::write_new
  - src/git.rs::diff
  - src/git.rs::diff_in
  - src/git.rs::drop_stat_only
  - src/grammar.rs::create_private
---

# For each diff, rotter writes new files in a new private subdirectory and never reuses or follows an existing entry.

## Contract

- Each time rotter compares two texts with `git diff --no-index`, it creates a new directory in the
  scratch directory. No two diffs of one run use the same directory. Rotter deletes the directory
  after use.
- If the directory for a diff already exists, the diff fails, and the error names the directory. The
  next diff uses another directory.
- If the run has files that can have a change of only stat data, rotter checks them. No diff uses
  the directory of this check.
- Rotter writes each of the two texts to a file one time. Rotter opens each file only to create it,
  and it does not follow a symbolic link. If an entry with that name already exists (this includes a
  symbolic link that points elsewhere), the write fails and the error contains `exists`. The content
  of the target of the symbolic link does not change.

## Why

- The name of the directory is `diff-<n>`. The diffs and the stat-only check take `n` from one
  counter, which increases by one each time, also when the directory already exists.
- If rotter reuses an existing directory or file, it reads or writes content that another person can
  put there first. Then git does not compare the two texts that rotter gave.
- If rotter follows a symbolic link, it can change a file outside the scratch directory.
- Rotter deletes each directory after use, so the scratch directory does not collect temporary files
  as the number of files grows.

## Not guarded

- The mode of the directory of a diff is 0700, so only the user can read it.
