---
id: extract-mode-snapshots
tests:
  - staged_and_worktree_modes_compare_different_snapshots
  - repository_without_head_uses_an_empty_before_snapshot
behaviors: [extract-modes]
covers:
  - src/git.rs::before_commit
  - src/git.rs::empty_tree
  - src/git.rs::diff_args
  - src/git.rs::report_json
  - src/git.rs::Run::after_side
  - src/git.rs::extract_with
  - src/main.rs::mode_arg
---

# Each diff mode compares its own pair of snapshots, and a repository without a commit uses an empty before snapshot.

## Contract

- The staged mode compares HEAD with the index. The top-level `after` of the report is `"index"`. A
  staged change appears, and an unstaged change does not appear.
- The worktree mode compares HEAD with the working tree. Both staged and unstaged changes appear.
- In the staged mode, if HEAD does not resolve (the repository has no commit), the before side is
  an empty tree. The top-level `before.empty_initial` of the report is `true` and `before.commit`
  is `null`. Rotter lists the files in the
  index with `change: "added"`, and their comments are `changed: true`.

## Why

- The agent decides from the mode which changes to review. If two modes read the same snapshot, the
  review range is wrong.
- A new repository must also have a review before its first commit. It must not fail because it
  has no HEAD.

## Not guarded

- The CLI flags `--staged` and `--worktree` select these modes. The tests call the library API with
  `Mode::Staged` and `Mode::Worktree`.
