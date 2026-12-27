---
id: git-minimum-version
tests:
  - git_below_the_minimum_is_refused_before_repository_discovery
  - git_versions_classify_by_their_leading_triple
behaviors: [extract-git-minimum]
covers:
  - src/git.rs::MIN_GIT
  - src/git.rs::LAZY_FETCH_GIT
  - src/git.rs::classify
  - src/git.rs::Git::new
  - src/git.rs::Git::class
  - src/git.rs::toplevel
  - src/git.rs::walk
  - src/integration.rs::evaluate
---

# Rotter checks the git version before git looks for a repository, and it reads no repository if the version is below 2.39.1 or unknown.

## Contract

- After rotter selects a git, it runs `git version` in `/`. This is the only git that runs before
  the first search for a repository.
- To select the git, rotter looks for `.git` entries itself. It does not use git for this.
- The version is the number triple `X.Y.Z` at the start of the text after `git version `. Rotter
  ignores other suffixes. A `.rc` suffix sorts before the final version with the same number (for
  example `2.39.1.rc1`).
- Rotter treats a version as below the minimum in these cases:
  - There is no `git version ` prefix.
  - There is no complete triple (for example `git version 2.45`, `git version abc` or an empty
    string).
  - The version is lower than 2.39.1 (this includes 2.38.x patch versions and `2.39.1.rc1`).
- Versions from 2.39.1 to 2.45.0 (this includes `2.45.1.rc0`) are in the class where rotter does not
  accept a partial clone (see `git-promisor-never-fetched`).
- Versions 2.45.1 and later (this includes suffixes such as `windows` and `Apple Git`, and 3.0.0)
  are in the class where rotter uses `GIT_NO_LAZY_FETCH`.
- If the version is below the minimum, `extract --worktree` ends with exit status 2 and stderr
  contains `2.39.1`.
- The Claude hook gives a `systemMessage` that contains `2.39.1`. It does not print `decision`. It
  does not repeat this message at the next Stop of the session (see
  `hook-notices-once-per-session`).
- The Grok hook prints nothing on stdout and writes the same text to stderr at each Stop.
- In these three cases (the CLI, the Claude hook and the Grok hook), `git version` is the only git
  call. Rotter does not run `rev-parse --show-toplevel` or another git call.

## Why

- Rotter uses one minimum, 2.39.1. `safe.bareRepository` exists only from 2.38. The `.gitattributes`
  overflow of CVE-2022-23521 was fixed in 2.39.1. A read of a repository with an older git is not
  safe.
- A search for the top level of the repository makes git read the repository configuration. So the
  version check must run before any call that points to a repository, and it must run outside the
  repository.
- Rotter must not treat an unknown version string as new enough, because a faked output can go
  around the check.
- An rc version can lack the fix of the final version, so it sorts before the final version.
