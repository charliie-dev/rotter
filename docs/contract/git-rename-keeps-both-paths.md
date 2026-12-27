---
id: git-rename-keeps-both-paths
tests:
  - raw_records_keep_both_rename_paths
behaviors: [extract-renames]
covers:
  - src/git.rs::parse_raw
---

# When rotter reads the output of `git diff --raw -z`, it keeps both the old path and the new path of a rename entry.

## Contract

- For a record of `git diff --raw -z` output whose status starts with `R`, rotter reads two paths.
  The first path is the before side and the second path is the after side. Rotter keeps the status
  as it is (for example `R090`).
- Rotter keeps spaces in a path as they are.
- A record with status `A` has no before side. Its after side has the new oid from the record.

## Why

- The before side and the after side of a rename have different paths. If rotter keeps only one
  path, it reads the snapshot of one side wrong, and the `old_path` and `new_path` in the report are
  also wrong.
- With `-z`, git does not quote a path. Rotter splits the output only at NUL, so a space in a path
  stays in the path.
