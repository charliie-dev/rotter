---
id: hook-directories-from-environment
tests:
  - relative_state_dir_is_ignored
  - claude_takes_its_directories_from_home
behaviors: [config-file]
covers:
  - src/config.rs::absolute_var
  - src/config.rs::home
  - src/config.rs::Sources::from_env
  - src/config.rs::Sources::for_host
  - src/config.rs::location
---

# The Stop hook of a host without a shim finds its configuration and state directories only from absolute environment paths.

## Contract

- If `ROTTER_STATE_DIR` is not an absolute path, the hook ignores it and uses
  `$XDG_STATE_HOME/rotter` for the deduplication state. The hook does not create a relative
  directory in the cwd or in the repository.
- If `ROTTER_STATE_DIR` and `XDG_STATE_HOME` are not absolute paths, the hook uses
  `$HOME/.local/state/rotter`.
- If `XDG_CONFIG_HOME` is not set, the claude hook reads `$HOME/.config/rotter/config.toml`.

## Why

- The hook process resolves a relative path against its working directory. That directory can be
  the analyzed repository, and rotter then writes state into it.
- The hook must read the configuration file from the location that the CLI documentation gives.
  Then the user knows which file to change.
- An absolute `ROTTER_STATE_DIR` wins over `XDG_STATE_HOME`. The tests of `hook-host-protocol`
  assert this.
