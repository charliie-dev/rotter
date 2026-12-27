---
id: config-valid-values
tests:
  - valid_config_keeps_file_order_and_resolves_paths
  - relative_language_paths_are_relative_to_the_config_directory
behaviors: [config-file]
covers:
  - src/config.rs::DEFAULT_PARSE_TIMEOUT
  - src/config.rs::Config::default
  - src/config.rs::Config::override_languages
  - src/config.rs::RawLanguage
  - src/config.rs::default_references
  - src/config.rs::load
  - src/config.rs::parse_in
  - src/config.rs::definition
  - src/install.rs::list
  - src/grammar.rs::Grammar::external
---

# A valid configuration file takes effect in the order of the file, and rotter resolves a relative `path` from the directory of the configuration file.

## Contract

- If the file does not set `parse_timeout_seconds`, rotter uses the default 60. If the file sets it,
  rotter uses that value.
- The `[language.<name>]` tables become external languages in the order in which they appear in the
  file. Rotter also keeps the order of `[overrides]` from the file.
- In a `[language.<name>]` table, `references` tells rotter to add the units that use a changed
  name. The default is `true`. If the file sets `false`, rotter uses `false`.
- Rotter resolves a relative `path` from the directory of the configuration file
  (`$XDG_CONFIG_HOME/rotter` in the tests).
  - This is also true if `config.toml` is a symbolic link to another place (for example a
    home-manager store).
  - The `source` that `rotter parser list` shows is still `$XDG_CONFIG_HOME/rotter/<path>`.

## Why

- The order of the external languages and of `[overrides]` decides which entry matches first in
  detection. It must be the same as the order that the user wrote.
- When the user writes a relative path, the user thinks of the configuration directory of the user,
  not of the place where a link points.

## Not guarded

- If `XDG_CONFIG_HOME` is not set, the directory of the configuration file is `$HOME/.config/rotter`
  (see `config-location`). Rotter then resolves a relative `path` from that directory.
