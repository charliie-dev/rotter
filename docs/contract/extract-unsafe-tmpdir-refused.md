---
id: extract-unsafe-tmpdir-refused
tests:
  - unsafe_temp_root_is_refused_before_any_write
behaviors: [extract-tmpdir, hook-failure-notice]
covers: [src/git.rs, src/integration.rs]
---

# Rotter does not accept a `TMPDIR` that the group can write to (unless root owns it and it has the sticky bit), or one whose real path contains `:`.

## Contract

- If `TMPDIR` is writable by the group (for example permission 0770, owned by the user), `rotter
  extract` stops with exit status 2. stderr contains `TMPDIR` and `refused`. Rotter creates no
  file in that directory. A file in the parent directory and `.git/index` do not change.
- In the same case, `rotter hook claude-stop` ends with exit status 0 and does not print
  `decision`. It shows a note in a `systemMessage` that mentions `TMPDIR`. It does not repeat the
  note when it runs again in the same session. In a new session, it shows the note again.
- If the resolved path of `TMPDIR` contains `:`, `rotter extract` stops with exit status 2 and
  stderr contains `':'`.

## Why

- The code accepts a directory that root owns and that has the sticky bit, for example `/tmp` with
  mode 1777. This is the same rule as in `git-unsafe-tmpdir-refused`.
- A temporary directory that is writable by other users lets others put a symbolic link or a
  replacement file there first. Then rotter writes to a wrong place or reads changed content.
- A path with `:` cannot go in `GIT_CEILING_DIRECTORIES`, so `git diff --no-index` can look upward
  and find another repository.
- The hook must not block the turn of the agent, but the user must know that the extraction did not
  run.
- The same note in each turn of one session is only noise.
