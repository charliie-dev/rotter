---
id: extract-untracked-listing
tests:
  - untracked_files_are_listed_unless_explicitly_included
  - untracked_nested_repository_is_not_covered_even_when_included
behaviors: [extract-untracked]
covers:
  - src/git.rs::extract_with
  - src/git.rs::change_kind
  - src/git.rs::report_json
  - src/git.rs::paths
---

# Rotter analyzes untracked files only with `--include-untracked`, and otherwise only lists them in `untracked.not_covered`.

## Contract

- Without `--include-untracked`, untracked files do not appear in `files`. `untracked.included` is
  `false`, and `untracked.not_covered` lists their paths.
- With `--include-untracked`, rotter analyzes untracked files with `change: "untracked_added"`, and
  their comments are `changed: true`.
- Files that `.gitignore` ignores do not appear in either case.
- Rotter lists an untracked nested repository only as one `dir/` record in
  `untracked.not_covered`. It does not read the files in it, also with `--include-untracked`. This
  does not make the report incomplete.

## Why

- New files must also have a review of their comments. The caller must decide explicitly to read
  untracked files.
- With the list of paths that the report does not cover, the agent knows which files rotter did not
  look at.
- The files of a nested repository belong to another repository. They are not part of this change.
