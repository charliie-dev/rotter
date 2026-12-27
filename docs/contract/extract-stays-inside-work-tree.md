---
id: extract-stays-inside-work-tree
tests:
  - full_mode_does_not_read_through_a_symlinked_directory
  - a_path_the_index_lists_outside_the_working_tree_is_not_read
behaviors: [extract-work-tree-bound]
covers:
  - src/git.rs::unsafe_disk_path
  - src/git.rs::through_symlink
  - src/git.rs::snapshot_entries
  - src/git.rs::Run::read_disk
  - src/git.rs::Run::load
---

# In `--full` mode, rotter does not read a file outside the working tree through a symbolic-link directory or a `..` path.

## Contract

- In `--full` mode, if a symbolic link replaces the directory of a tracked file (in the test, the
  link points outside the repository), the after status of that file is `skipped_symlink`.
- In this case the report contains no content of the file outside the repository.
- In `--full` mode, if the index lists a path with `..` that points outside the working tree, the
  after status of that file is `read_error`.
- In this case `complete` of the report is `false`, and the report contains no content of the file
  at that place.
- In `--full` mode, the report is exactly the same if a file exists or not at the place where that
  `..` path points.
- This Contract does not apply to `--worktree` and `--base`. In these modes, `git diff` can look up
  a `..` path that the index lists.

## Why

- Rotter does not trust the repository content.
- A rewritten index or a symbolic link directory can make rotter read other files of the user.
  Rotter then puts them in the report and gives them to the agent.
- If the report differs when an outside file exists, it leaks information about the file system
  outside the repository.
