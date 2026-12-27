---
id: extract-full-mode-comments
tests:
  - full_mode_reports_each_comment_once_with_its_own_unit
  - full_mode_keeps_block_and_doc_comment_styles
  - full_mode_lists_a_deleted_conflict_path_after_the_sorted_paths
behaviors: [extract-full]
covers:
  - src/comments.rs::full_units
  - src/comments.rs::FULL_TEXT_LINES
  - src/comments.rs::comment_style
  - src/comments.rs::File::related
  - src/comments.rs::File::comment_json
  - src/comments.rs::File::unit_json
  - src/git.rs::snapshot_entries
  - src/git.rs::unsafe_disk_path
  - src/git.rs::mark_unmerged
  - src/git.rs::report_json
  - src/git.rs::Run::changed
  - src/git.rs::Run::file
  - src/git.rs::Run::side_json
  - src/git.rs::extract_with
---

# `--full` lists each comment of each tracked file in the working tree with its unit, and each comment appears only once.

## Contract

- In the report of `--full`, `mode` is `"full"`. The top-level `before` of the report is `null`.
  `files` lists the tracked files that still exist in the working tree. Rotter does not list
  deleted files. Rotter lists files that are not in scope.
- There are two exceptions to these rules for `files`:
  - Rotter keeps a path with `..` or a path through a symbolic-link directory, with or without a
    file at that place (see `extract-stays-inside-work-tree`).
  - Rotter keeps a tracked file with a merge conflict that is deleted from the working tree. It is
    after the sorted paths.
- `files` is in the order of the paths. For example, it lists `conf/b.yaml` before `notes.md`, and
  `notes.md` before `src/a.rs`.
- With `--include-untracked`, `files` also contains the untracked files after the tracked files. In
  the test, `new.lua` is after `src/a.rs`.
- Each comment appears in only one unit. An outer unit (for example `impl`) has only its own
  leading comment and not the comments of its members.
- A member unit (a unit in an outer unit) has its own `leading` and `trailing` comments. For a
  member unit, `selected_by` is `"full"`, and all comments have `changed: false`.
- If a unit is longer than the limit, `text` is the first part of the unit text. Then
  `text_truncated` is `true`, and `range.lines` is the full range.
- Comments have `style`. For example, `/* */` has `style: "block"` and `///` has
  `style: "doc_outer"`.

## Why

- Git sorts the tracked files by path, and rotter does not sort them again.
- A complete review of the comments in existing code is necessary also when there is no diff.
- If one comment appears in many units, the agent reviews it more than once. It can change it in
  ways that contradict each other.
- If rotter lists a long function completely, the report gets too big. A comment review uses only
  the first lines of the code.
- The readers of doc comments and plain comments are different. `style` lets the agent judge them
  separately.
