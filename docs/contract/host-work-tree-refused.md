---
id: host-work-tree-refused
tests:
  - install_refuses_host_dirs_inside_a_work_tree
  - a_git_entry_above_the_host_dir_is_outside_only_when_git_says_not_a_repository
behaviors: [integration-host-dir]
covers:
  - src/integration.rs::outside_work_tree
  - src/integration.rs::install_merged
  - src/integration.rs::install_owned
  - src/integration.rs::install_shim
  - src/git.rs::walk
  - src/git.rs::Git::work_tree
  - src/git.rs::Git::command
---

# `integration install` does not install into a host directory in a git work tree, and also stops when it cannot tell.

## Contract

- If the host directory is in a git work tree, install stops with exit status 2. The message
  contains `inside the git work tree` and names the variable of the host (`CLAUDE_CONFIG_DIR` for
  claude, `GROK_HOME` for grok). Rotter writes no file in the host directory.
- The variables `GIT_CEILING_DIRECTORIES` and `GIT_DIR` in the environment of rotter do not make
  rotter skip a work tree.
- If no `.git` entry exists above the host directory, install exits with status 0 and runs no git.
- If a `.git` entry exists, rotter runs `rev-parse --show-toplevel` with the git that it selected
  from PATH.
- The host directory is outside a work tree only if git says clearly that it is not a repository
  (for example, an empty `.git` directory above it). Install then exits with status 0.
- Install stops with exit status 2 and a message that contains `cannot tell` in these cases:
  - Rotter cannot find a usable git.
  - git reports another error (for example, a `.git` file has content that git cannot use).

## Why

- A checkout, a pull, or a commit can change the hook file or make it public. This is also true
  when git ignores the file (for example, because of `.gitignore`). The file stays in the work
  tree.
- Inherited `GIT_*` variables can make git not see the work tree. Then the check has no effect.
- If install goes on when rotter cannot tell, it can install into a repository that rewrites the
  file.
