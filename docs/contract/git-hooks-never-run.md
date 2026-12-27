---
id: git-hooks-never-run
tests:
  - config_based_hooks_never_run
  - hook_files_never_run
  - a_hook_event_key_refuses_extraction
behaviors: [extract-repo-commands]
covers:
  - src/git.rs::Git::prepare
  - src/git.rs::guard_args
  - src/git.rs::config_keys
  - src/git.rs::extract_with
  - src/integration.rs::evaluate
---

# Rotter does not start the git hooks of a repository and stops the extraction if a `hook.event` key has no name.

## Contract

- Each git call, except `git version` and the calls of `parser install`, has `-c
  core.hooksPath=/dev/null` and `-c diff.autoRefreshIndex=false`. `git diff` does not write the
  index, so index hooks such as `post-index-change` do not start. The test of
  `git-hook-child-environment` reads these arguments of each call.
- These hooks do not run in `hook claude-stop`, `hook grok-stop`, `extract --worktree` and `extract
  --base HEAD`:
  - the file `.git/hooks/post-index-change`
  - a hook file in a repository directory that `core.hooksPath` names
  - a hook that the configuration declares (git 2.54 and later, for example `hook.<name>.event =
    post-index-change`)

  The report still lists the changed file of the repository (`a.rs` in the test fixture). Each
  fixture also has a tracked file. Its mtime is different from the mtime in the index, so that git
  wants to refresh the index.
- If the configuration keys that git reads in that repository (this includes the global and system
  configuration files of git) have a `hook.event` key without a name, the CLI ends with exit status
  2. Then stderr contains `hook.event`.
- The Claude hook gives a `systemMessage` that contains `hook.event`. It does not print `decision`.
  It does not repeat this message at the next Stop of the session (see
  `hook-notices-once-per-session`).
- The Grok hook prints nothing on stdout and writes the same text to stderr at each Stop.

## Why

- A hook runs in a folder that the host does not yet trust. A hook file or a configuration in the
  repository is an arbitrary command that the repository author chose.
- When `git diff` refreshes the stat data, it writes the index, and a write of the index starts
  index hooks. So rotter must also turn off the refresh.
- A `hook.event` key without a name cannot be cleared in the form `hook.<name>.event`, so rotter
  must stop the extraction.
- Git before 2.54 has no hooks in the configuration. In that case the test
  `config_based_hooks_never_run` skips itself, and this does not mean that the behavior fails.
