---
id: git-work-tree-probe-limit
tests:
  - the_work_tree_probe_gives_up_after_its_limit
behaviors: [integration-host-dir]
covers: [src/git.rs]
---

# When rotter checks if the host directory is in a git work tree, its probe stops at the time limit and reports an error.

## Contract

- The caller gives the time limit. Before each check of the git process, rotter compares the time
  with the limit.
- When the time limit ends, rotter stops git and reports an error that contains `timed out`. If the
  time limit is 0, the probe always times out, even if git exits at once.
- If the directory is not in a repository and the time limit is long enough (the test uses 60
  seconds), the probe gives no top-level path and no error.

## Why

- The probe runs `git rev-parse --show-toplevel`. Only exit status 128 and a line of stderr that
  starts with `fatal: not a git repository` means outside a work tree. Exit status 0 gives the
  top-level path. Each other result is an error. No listed test asserts this rule.
- If the host directory is in a work tree, a checkout or a commit can change or expose the hook. So
  if rotter cannot decide, it must stop with an error.
- A repository configuration can make git hang. Without a time limit, the install waits for ever.
- Rotter checks the time limit before it polls. So the behavior with a limit of 0 seconds is fixed.
- Because of this, the test can trigger the timeout in a stable way.
