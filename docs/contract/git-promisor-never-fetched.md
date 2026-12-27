---
id: git-promisor-never-fetched
tests:
  - promisor_objects_are_never_fetched_with_lazy_fetch_git
  - gated_git_refuses_partial_clones_before_reading_objects
behaviors: [extract-repo-commands]
covers:
  - src/git.rs::promisor_gate
  - src/git.rs::LAZY_FETCH_GIT
  - src/git.rs::classify
  - src/git.rs::Git::new
  - src/git.rs::Git::prepare
  - src/git.rs::before_commit
  - src/git.rs::Run::load
  - src/git.rs::extract_with
  - src/integration.rs::evaluate
---

# Rotter never fetches missing objects from a promisor remote and stops on a partial clone first if git is too old to guarantee this.

## Contract

- Each git call, except `git version` and the calls of `parser install`, sets `GIT_NO_LAZY_FETCH=1`.
  `git version` runs in `/` and reads no repository.
- With git 2.45.1 or later, rotter does not fetch a before blob that a partial clone lacks. `extract
  --worktree` and `extract --base HEAD` end with exit status 1, and the `status` of the before side
  of that file is `read_error`. The output of the Claude hook contains `could not be analysed`. The
  Grok hook has empty stdout and stderr contains the same note. For the first test, git 2.45.1 or
  later is necessary.
- With git 2.45.1 or later, in a partial clone, assume that HEAD points to a missing commit. Then
  both CLI modes end with exit status 2. The stderr of `--worktree` contains `HEAD does not name a
  readable commit`. The output of the Claude hook contains `extract failed`. The Grok hook has empty
  stdout and stderr contains the same note.
- When git reports 2.39.1 to 2.45.0 (for example 2.40.0 or 2.44.0), `extract --worktree` ends with
  exit status 2 and stderr contains `partial clone` if the repository configuration has one of these
  keys:
  - `extensions.partialClone`
  - `remote.<name>.promisor`
  - `remote.<name>.partialclonefilter`
  - `remote.promisor` without a name
  The letter case of the section and of the key name does not matter.
- The Claude hook gives a `systemMessage` that contains `partial clone`. It does not print
  `decision`. It does not repeat this message at the next Stop of the session (see
  `hook-notices-once-per-session`).
- The Grok hook prints nothing on stdout and writes the same text to stderr at each Stop.
- This refusal happens before any git call that reads objects. Before the refusal, rotter runs none
  of `cat-file`, `diff`, `rev-parse --verify`, `hash-object` and `ls-files`.
- With such a git version, a normal repository without these settings extracts (exit status 0, and
  the report lists the changed file of the repository, `a.rs` in the test fixture).
- In each case of this Contract, the `uploadpack` command of the repository does not run.

## Why

- A lazy fetch runs commands that the repository configures, such as `uploadpack`, `sshCommand` and
  `credential.helper`. So it runs a program that the repository author chose.
- In a git before 2.45.1, rotter cannot rely on `GIT_NO_LAZY_FETCH`, so it only looks for the
  configuration keys and does not accept the whole repository.
- The refusal must come before a read of any object, because the first read of a missing object can
  start a fetch.
- If HEAD cannot be read, rotter must not treat it as "no commit yet". If it does, rotter
  reports the whole repository as new files.
- The positive control in the tests uses plain git to read the same missing object, and plain git
  does start a fetch. This proves that the fixture really runs a command.
