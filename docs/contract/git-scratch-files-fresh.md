---
id: git-scratch-files-fresh
tests:
  - each_diff_uses_a_fresh_subdirectory_removed_afterwards
  - write_helper_never_follows_a_planted_symlink
  - the_stat_only_check_takes_a_number_from_the_scratch_counter
behaviors: [extract-scratch]
covers: [src/git.rs]
---

# For each diff, rotter writes new files in a new private subdirectory and never reuses or follows an existing entry.

## Contract

- Each time rotter compares two texts with `git diff --no-index`, it creates `diff-<n>/` in the
  scratch directory (n increases by one each time). Rotter deletes the directory after use.
- If `diff-<n>/` already exists, the diff fails, and the error names the directory. The counter
  still increases, so the next diff uses `diff-<n+1>/`.
- If the run has files that can have a change of only stat data, rotter checks them. The check also
  takes a number from the same counter. After the check, the next diff uses `diff-<n+1>/`.
- Rotter writes each of `before` and `after` one time. Rotter opens each file only to create it, and
  it does not follow a symbolic link. If an entry with that name already exists (this includes a
  symbolic link that points elsewhere), the write fails and the error contains `exists`. The content
  of the target of the symbolic link does not change.

## Why

- The mode of `diff-<n>/` is 0700, so only the user can read it. No listed test asserts the mode.
- If rotter reuses an existing directory or file, it reads or writes content that another person can
  put there first. Then git does not compare the two texts that rotter gave.
- If rotter follows a symbolic link, it can change a file outside the scratch directory.
- Rotter deletes each directory after use, so the scratch directory does not collect temporary files
  as the number of files grows.
