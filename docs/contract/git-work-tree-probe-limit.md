---
id: git-work-tree-probe-limit
tests:
  - the_work_tree_probe_gives_up_after_its_limit
behaviors: [integration-host-dir]
covers:
  - src/git.rs::Git::work_tree
  - src/integration.rs::WORK_TREE_LIMIT
  - src/integration.rs::outside_work_tree
---

# When rotter checks if the host directory is in a git work tree, its probe stops at the time limit and reports an error.

## Contract

- When the time limit ends, rotter stops git and reports an error that contains `timed out`.
- If the directory is not in a repository and git answers before the time limit ends, the probe
  gives no top-level path and no error.

## Why

- If the host directory is in a work tree, a checkout or a commit can change or expose the hook. So
  if rotter cannot decide, it must stop with an error.
- A repository configuration can make git hang. Without a time limit, the install waits for ever.
- The caller gives the time limit, and rotter compares the time with it before each check of the git
  process. A limit of 0 thus always times out, even if git exits at once. The test uses this.

## Not guarded

- The probe runs `git rev-parse --show-toplevel`. Only exit status 128 and a line of stderr that
  starts with `fatal: not a git repository` means outside a work tree. Exit status 0 gives the
  top-level path. Each other result is an error.
