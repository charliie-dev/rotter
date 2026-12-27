---
id: git-stat-only-changes-dropped
tests:
  - stat_only_changes_are_dropped_and_renames_kept
  - line_end_conversion_does_not_keep_a_file_with_only_a_stat_change
  - stat_only_checks_never_read_a_path_that_leaves_the_working_tree
  - stat_only_check_needs_no_room_in_tmpdir
  - a_renamed_file_with_only_a_new_mtime_is_still_reported
behaviors: [extract-stat-only]
covers:
  - src/git.rs::stat_candidate
  - src/git.rs::drop_stat_only
  - src/git.rs::unsafe_disk_path
  - src/git.rs::through_symlink
  - src/git.rs::change_kind
  - src/git.rs::Run::changed
  - src/git.rs::is_zero
  - src/grammar.rs::open_regular
---

# Rotter drops a file with only a stat change, keeps renames, and never reads a path outside the working tree in its stat-only check.

## Contract

- Rotter reads the working-tree file of a candidate with a descriptor that does not follow symbolic
  links. It writes the bytes to a new file in the scratch directory and gives this copy to `git
  hash-object --no-filters`. If the hash is the same as the before blob, rotter removes the entry
  from the report.
- If rotter cannot write the copy, it gives the bytes through stdin to `git hash-object --no-filters
  --stdin`. Rotter can still remove such a file from the report, and the exit status of the CLI is
  0. Example: a file size limit makes the write fail. In the test, the shell that starts rotter
  makes it ignore the signal SIGXFSZ. Rotter does not do this itself.
- A tracked file with only a changed mtime (for example `b.rs` or `README.md`) does not appear in
  the report. A staged rename with the same content still appears, with `change` set to `renamed`
  and `similarity` set to 100. A file that has only a changed mtime after a rename also appears as
  `renamed` with the original `old_path`.
- The hash is the hash of the bytes in the file. If the blob has CRLF line ends and the user has
  `core.autocrlf = input`, a file with only a changed mtime also does not appear.
- A touch of an unchanged file does not change the report. So the next `hook claude-stop` or `hook
  grok-stop` in the same session does not ask for a review again.
- Rotter does not read a candidate whose path contains `..` or goes through a symbolic link
  directory (for example `link/x.go`). It always keeps the entry in the report, even if the file
  that the path reaches has the same content as the before blob.

## Why

- In `--worktree` and `--base` mode, an entry is a candidate for the stat-only check if all of these
  are true:
  - Its status is `M`.
  - Its after oid is all zeros.
  - The modes before and after are the same regular-file mode (`100644` or `100755`).
- Rotter sets `diff.autoRefreshIndex=false`, so git does not write the index and does not
  update the stat data by itself. A touched file then shows as changed, and rotter must compare the
  content itself.
- Rotter hashes with `--no-filters` because a hash with the filters of the repository runs a command
  that the repository chose.
- A shortage of temporary space must not make a normal check fail.
- Git must read the file content to detect a rename, and git already reports the real blob. So
  rotter must not treat a rename as stat-only, and it cannot.
- The index can be rewritten to list paths with `..` or through a symbolic link. A read of such a
  path reads a file outside the working tree.
- If rotter keeps the entry, nothing leaks. The report has only one more entry of noise.
