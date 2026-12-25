---
id: hook-never-runs-a-relative-git
tests:
  - relative_path_git_is_never_run
behaviors: [extract-trusted-git]
covers: [src/git.rs]
---

# The Stop hook never runs a `git` that comes from a relative PATH entry or from the analyzed repository.

## Contract

- In the test, the hook runs in the root of the repository, and the first entry of PATH is `.`. The
  root has an executable `git` script. The hook does not run that script. It uses the trusted
  native `git` from PATH, and its stdout contains a review request (`"decision":"block"`).

## Why

- Other people control the content of the repository. To run a `git` from it is to run any
  program.
- A relative PATH entry depends on the working directory. The working directory of the hook can
  be the analyzed repository.
