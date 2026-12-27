---
id: host-install-timeout-follows-config
tests:
  - install_sizes_the_timeout_from_the_config
behaviors: [integration-install, integration-status]
covers:
  - src/integration.rs::hook_timeout
  - src/integration.rs::install
  - src/integration.rs::install_merged
  - src/integration.rs::describe
  - src/integration.rs::status
  - src/config.rs::DEFAULT_PARSE_TIMEOUT
  - src/main.rs::document
  - src/main.rs::cli_config
  - src/main.rs::load_config
  - src/config.rs::load
---

# `integration install` writes the hook timeout that follows from the configuration, and `status` shows an installed timeout that is different.

## Contract

- The hook timeout that rotter writes for claude follows from `parse_timeout_seconds` (see
  `hook-run-budget`). For example, 300 gives 330 seconds and 120 gives 150 seconds.
- A new install changes the timeout in the entry of rotter and adds no second entry.
- If rotter does not accept its configuration file `config.toml` (for example, the group can write
  it), rotter uses the default `parse_timeout_seconds`, so the timeout is 90. The output of install
  and `status` then contains `refused`.
- If `config.toml` is not valid, install and `status` stop with exit status 2. Install does not
  change the hook file of the host.
- If the installed timeout is not the computed value, `status` shows `mismatch` and
  `installed (timeout <old>, expected <new>)`. Another install changes the timeout to the computed
  value. `status` then shows `installed (current)`.

## Why

- If the timeout is too short, the host kills the hook before one full parse ends.
- If rotter wrote an entry with a wrong configuration, the user does not see the mistake.
