---
id: git-fsmonitor-never-runs
tests:
  - a_file_system_monitor_never_runs
behaviors: [extract-repo-commands]
covers:
  - src/git.rs::Git::prepare
---

# Rotter does not start the file system monitor that the configuration of a repository names.

## Contract

- Each git call, except `git version` and the calls of `parser install`, has `-c
  core.fsmonitor=false`. The test of `git-hook-child-environment` makes sure of this for each call
  of a hook.
- A program that `core.fsmonitor` names in the repository does not run in `hook claude-stop`,
  `hook grok-stop`, `extract --worktree` and `extract --base HEAD`. The report still lists the
  changed file.

## Why

- `core.fsmonitor` can hold the path of a program. Git starts that program when it compares the
  index with the working tree. The author of the repository chooses the program.
- The test also runs git without rotter in the same repository, and then the program runs. Thus the
  test repository really has a monitor.
