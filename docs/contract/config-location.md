---
id: config-location
tests:
  - relative_xdg_config_home_is_ignored
  - without_home_no_config_is_read_from_the_working_directory
  - a_relative_home_or_cache_variable_is_not_a_location
behaviors: [config-file]
covers:
  - src/config.rs::absolute_var
  - src/config.rs::home
  - src/config.rs::Sources::from_env
  - src/config.rs::location
  - src/config.rs::Loaded::off
  - src/config.rs::load
  - src/grammar.rs::cache_base_entered
  - src/main.rs::load_config
  - src/main.rs::extract_command
---

# Except in the hooks of the injectable hosts, rotter looks for the configuration file only under an absolute `$XDG_CONFIG_HOME` or `$HOME/.config`.

## Contract

- This applies to each command of rotter, except the hooks of `pi`, `letta` and `opencode` (see
  `config-injectable-sources`).
- Rotter never reads a configuration file from the current directory.
- The configuration file is `$XDG_CONFIG_HOME/rotter/config.toml`. If `XDG_CONFIG_HOME` is not set
  or is a relative path, rotter uses `$HOME/.config/rotter/config.toml`.
- If `XDG_CONFIG_HOME` is a relative path, rotter ignores it. Rotter does not read a configuration
  file at the same path under the current directory. Rotter uses the configuration file in
  `$HOME/.config`.
- If `HOME` and `XDG_CONFIG_HOME` are both not set, rotter reads no configuration file.
  - Rotter prints a note with `no config location` on stderr.
  - Rotter disables the external languages.
  - The missing location does not change the exit status. In the test, the exit status is 0.
  - A file that only an external language can analyze has the status `not_in_scope`.
- In this case, rotter does not use a `.config/rotter/config.toml` in the current directory.
- If `HOME` is a relative path and `XDG_CONFIG_HOME` is not set, rotter reads no configuration file.
  In the test, the working directory has a `.config/rotter/config.toml`, and rotter does not use it.
  The note says `no config location`.
- If `HOME` is not set and `XDG_CACHE_HOME` is a relative path or is not set, rotter loads no library
  of an external language. In the test, the working directory has a `.cache/rotter/parsers` with the
  library. The detail of the file says `no cache location`.

## Why

- With no configuration location, no external language is on, so rotter does not look for a library.
- A relative path changes with the current directory, and the current directory is often in the
  analyzed repository. The content of the repository must not decide the configuration of rotter or
  the library that rotter loads.
- A missing configuration location is not an error. Rotter can still analyze built-in languages. It
  only has to show a note that the external languages are disabled.
- `Sources::from_env` in `src/config.rs` holds this rule.

## Not guarded

- If `HOME` and `XDG_CONFIG_HOME` are both relative paths, there is no configuration location.
- The note about a missing location names `HOME` and `XDG_CONFIG_HOME`. The hooks of `pi`, `letta`
  and `opencode` print the same note when `pw_dir` is not an absolute path.
