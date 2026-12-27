---
id: extract-change-records
tests:
  - file_deletion_addition_and_rename_keep_paths
  - a_symlink_replaced_by_a_file_is_a_type_change_with_the_link_side_skipped
  - a_submodule_entry_is_skipped_on_both_sides
  - an_unknown_status_letter_is_unknown_and_incomplete
behaviors: [extract-change-kinds, extract-renames]
covers:
  - src/git.rs::parse_raw
  - src/git.rs::change_kind
  - src/git.rs::diff_args
  - src/git.rs::Run::load
  - src/git.rs::Run::file
---

# Rotter labels each changed path with its kind of change and its old and new paths, and skips the symbolic link or submodule side.

## Contract

- A deleted file has `change: "deleted"` and `after` is `null`. The before side still lists the
  units and comments.
- An added file has `change: "added"` and `before` is `null`.
- A renamed file has `change: "renamed"`. `old_path` and `before.path` are the old path, and
  `new_path` is the new path. Paths with spaces or non-ASCII characters stay as they are.
- If a symbolic link becomes a regular file, `change` is `type_changed`. The status of the symbolic
  link side is `skipped_symlink`. The status of the file side is `ok`, and the report stays
  complete. The symbolic-link case runs in `--worktree` mode and the submodule case in `--staged`
  mode.
- For a gitlink (submodule) entry, the status of the before side and of the after side is
  `skipped_submodule`, and the report stays complete.
- If git gives a status letter that rotter does not know, `change` is `unknown`, and `complete` of
  the file is `false`.

## Why

- The agent must know if a change added, deleted, or renamed a file, to decide if its comments
  changed with it.
- Rotter does not read the content of a submodule entry.
- The target of a symbolic link and the content of a submodule are not part of the text of this
  file.
- When rotter reads them, it treats content from other places as changes.
- A skipped side is not an analysis failure. It must not make the exit status 1.
