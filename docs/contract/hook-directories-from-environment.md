---
id: hook-directories-from-environment
tests:
  - relative_state_dir_is_ignored
  - claude_takes_its_directories_from_home
behaviors: [config-file]
covers: [src/config.rs]
---

# The Stop hook of a host without a shim finds its configuration and state directories only from absolute environment paths.

## Contract

- If `ROTTER_STATE_DIR` is not an absolute path, the hook ignores it and uses
  `$XDG_STATE_HOME/rotter` for the deduplication state. The hook does not create a relative
  directory in the cwd or in the repository.
- If `XDG_CONFIG_HOME` is not set, the claude hook reads `$HOME/.config/rotter/config.toml`.

## Why

- The hook process resolves a relative path against its working directory. That directory can be
  the analyzed repository, and rotter then writes state into it.
- The hook must read the configuration file from the location that the CLI documentation gives.
  Then the user knows which file to change.
- The hook takes the state directory from the first of these: `ROTTER_STATE_DIR`,
  `$XDG_STATE_HOME/rotter`, `$HOME/.local/state/rotter`. It uses only absolute paths.
  - An absolute `ROTTER_STATE_DIR` wins over `XDG_STATE_HOME`. The tests of `hook-host-protocol`
    assert this.
  - No test guards the third source, `$HOME/.local/state/rotter`, yet.
