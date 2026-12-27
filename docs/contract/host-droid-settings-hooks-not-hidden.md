---
id: host-droid-settings-hooks-not-hidden
tests:
  - droid_never_hides_hooks_declared_in_its_settings
behaviors: [integration-install]
covers:
  - src/integration.rs::unshadowed
  - src/integration.rs::install_merged
  - src/hosts.rs::DROID
---

# `integration install droid` does not create `hooks.json` when the settings of Droid still declare hooks.

## Contract

- If `~/.factory/hooks.json` does not exist, and `hooks` in `settings.json` or
  `settings.local.json` is not empty (a non-empty object, or a non-empty array), install stops
  with exit status 2. The message contains `declares hooks`, and rotter does not create
  `hooks.json`.
- If one of these two files cannot be parsed as JSON (for example, it has comments), install
  stops with exit status 2. The message contains `cannot tell`.
- If `hooks` is an empty object or an empty array, install exits with status 0.
- If `hooks.json` already exists, rotter does not check `hooks` in the settings. Another install
  reports `already_installed`.

## Why

- Droid reads the hooks in the settings only if `hooks.json` does not exist. If rotter creates
  `hooks.json`, it disables those hooks without a message.
- A file that rotter cannot parse can declare hooks. If rotter cannot tell, it must not take that
  risk, and it creates no `hooks.json`.
