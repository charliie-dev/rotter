---
id: git-submodule-status-never-runs
tests:
  - dirty_submodule_status_never_runs
behaviors: [extract-repo-commands]
covers:
  - src/git.rs
  - src/integration.rs
---

# The `git diff` of rotter does not go into a submodule to check its working tree, so no command from the configuration of the submodule runs.

## Contract

- The `git diff` of rotter has `--ignore-submodules=dirty`, so it does not check the working tree of
  a submodule for uncommitted changes.
- Assume that the configuration of a submodule and its `info/attributes` apply a filter driver to a
  changed file in the working tree of the submodule. The driver does not run in `hook claude-stop`,
  `hook grok-stop`, `extract --worktree` and `extract --base HEAD`. The report still lists the
  changed file of the outer repository (`a.rs` in the test fixture).

## Why

- When git checks if a submodule is dirty, git goes into the submodule and runs with the
  configuration of the submodule. That runs a command that the author of another repository chose,
  and the clearing arguments of the outer repository do not reach it.
- A change of the commit that the gitlink (the entry of a submodule in the tree) points to is still
  listed.
- So rotter does not read the working tree of the submodule.
- The positive control in the tests uses a plain `git diff`, and it does start the filter of the
  submodule. This proves that the fixture really runs a command.
