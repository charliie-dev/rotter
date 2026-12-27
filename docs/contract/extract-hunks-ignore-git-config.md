---
id: extract-hunks-ignore-git-config
tests:
  - inter_hunk_context_from_git_config_does_not_widen_hunks
  - attributes_from_git_config_do_not_change_hunks
behaviors: [extract-units]
covers:
  - src/git.rs::diff_in
  - src/git.rs::diff
  - src/git.rs::parse_range
  - src/git.rs::hunks_json
---

# Rotter computes hunks that ignore the diff settings, the color settings and the attributes in the global git configuration of the user.

## Contract

- If the global git configuration of the user has `diff.interHunkContext = 10`, two edits 8 lines
  apart are still two hunks. Each hunk has only the changed lines (for example
  `{"before": [4, 1], "after": [4, 1]}` and `{"before": [12, 1], "after": [12, 1]}`). Rotter does
  not merge them into one hunk that covers the unchanged function between them.
- The result is also the same if that configuration has `color.ui = always`, `color.diff = always`,
  `diff.noprefix = true` and a program in `diff.external`.
- The attributes file of the user (`core.attributesFile`) also does not change the result. In the
  test, it makes each file binary (`* -diff`), or it gives each file a driver with a `textconv`
  program.
- Each hunk has `before` and `after`. Each of them is `[start line, number of lines]`, as in the
  `@@` line of a unified diff.

## Why

- A merged hunk makes rotter treat the unchanged unit between the edits as changed, and the report
  lists unrelated units.
- Rotter finds a hunk by its `@@` line. With color, or with the output of another diff program,
  there is no such line. The file then has no changed unit, and the report looks complete.
- The report of one change must not differ because of the git configuration of each user.
