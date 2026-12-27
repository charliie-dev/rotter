---
id: git-hook-skips-git
tests:
  - no_git_runs_without_a_git_directory_above_the_cwd
  - the_hook_is_silent_without_git
behaviors:
  - hook-exit-zero
  - hook-self-continue
covers:
  - src/integration.rs::evaluate
  - src/integration.rs::turn_ended
  - src/integration.rs::cwd
  - src/git.rs::walk
  - src/hosts.rs::CLAUDE
  - src/hosts.rs::GROK
  - src/hosts.rs::by_hook
---

# Outside a repository, in its own continuation, after another end reason, and without a usable git, a hook runs no git and stdout is empty.

## Contract

- When `hook claude-stop` or `hook grok-stop` runs, the hook runs no git and stdout is empty if no
  `.git` entry exists. The search starts in the directory of the `cwd` field of the input and goes
  up.
- In a continuation that the hook caused (`stop_hook_active: true` for Claude, `stopHookActive:
  true` for Grok), the hook runs no git and stdout is empty. The same is true if the Grok input has
  the field `reason` and its value is not `end_turn` (for example `shutdown`).
- Positive control: for the same repository, a normal Stop (`hook claude`, the same as `hook
  claude-stop`) runs git and asks for a review.
- If no usable git is on PATH, both hooks print nothing on stdout.

## Why

- The host calls the hook each time that it ends a turn. Outside a repository, a run of git wastes
  time and can make git read the configuration of an unrelated directory.
- In a continuation and at the end of a session, the host does not accept a decision to block. So a
  run of git has no use.
- If no git exists, any decision or error can make the host not respond, so the hook lets the
  host stop and prints nothing.
