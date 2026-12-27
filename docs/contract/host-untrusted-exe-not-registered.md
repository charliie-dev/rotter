---
id: host-untrusted-exe-not-registered
tests:
  - untrusted_executable_is_never_registered
behaviors: [integration-install]
covers:
  - src/integration.rs::trusted_exe
  - src/integration.rs::install
  - src/integration.rs::status
  - src/config.rs::safe_dir
  - src/config.rs::resolve_trusted_entered
  - src/config.rs::trusted_file_entered
  - src/config.rs::trusted_file
---

# `integration install` does not register a rotter binary as a hook if its path contains `$` or rotter does not trust the path.

## Contract

- Take a binary whose path contains `$`, or whose directory the group can write. For
  claude and grok, install stops with exit status 2. The message contains `refusing to register`,
  and rotter writes no file.
- In the same case, `status` stops with exit status 0. In `executable`, `trusted` is `false` and
  `path` is that binary. The `detail` starts with `refusing to register`.

## Why

- Grok expands `$VAR` in a hook command before the shell runs the command. The single quotes do
  not stop this. A `$` in the path can then become another path.
- Someone can replace a binary in a directory that other users can write. If rotter registers it,
  the program of another person runs at every Stop.

## Not guarded

- Rotter trusts a path only if the group and other users cannot write the binary or any directory in
  its path. The owner must be the user or root. The only exception is a directory that root owns and
  that has the sticky bit, for example `/tmp` with mode 1777. The tests of `config-trusted-path`
  assert this rule for the configuration file. The listed test uses only a directory that the group
  can write.
- Rotter also does not register a path that contains a backtick, a newline or NUL, or that is not
  UTF-8.
