---
id: config-injectable-sources
tests:
  - injectable_sources_ignore_the_environment
  - the_password_database_buffer_doubles_on_erange_up_to_one_mib
  - the_password_database_gives_the_test_user_an_absolute_home
  - the_shim_hooks_ignore_a_config_named_by_the_environment
behaviors: [hook-injected-env]
covers: [src/config.rs, src/hosts.rs, src/integration.rs, src/main.rs]
---

# `Sources::injectable` gets the home directory from the password database and ignores the directory variables of the environment.

## Contract

- `Sources::injectable` takes the home directory from `pw_dir` of the effective user in the password
  database. It does not read `HOME`.
  - The base of the configuration file is `<home>/.config`.
  - The cache is `<home>/.cache`.
  - The state directory is `<home>/.local/state/rotter`.
  - The root of temporary files is `/tmp`.
  - No host directory variable is used.
- These variables do not change `Sources::injectable`:
  - `HOME`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME`, `ROTTER_STATE_DIR` and `TMPDIR`
  - the directory variables of the hosts: `CLAUDE_CONFIG_DIR`, `GROK_HOME`, `CODEX_HOME`,
    `COPILOT_HOME`, `PI_CODING_AGENT_DIR` and `OPENCODE_CONFIG_DIR`
- `Sources::injectable` still reads `PATH` from the environment.
- `Sources::for_host` gives `Sources::injectable` for `pi`, `letta` and `opencode`. For each other
  host, it gives `Sources::from_env`.
- In the same environment, `Sources::from_env` uses these environment variables.
- When `XDG_CONFIG_HOME` is outside the home directory and its `rotter/config.toml` is not valid,
  `rotter hook` for `pi`, `letta` and `opencode` does not report that file. At the
  first stop of a session in a repository, the hook for `claude` reports it.
- When rotter asks the password database, the buffer starts at 16 KiB. If the answer is `ERANGE`,
  rotter doubles the buffer, up to 1 MiB. Rotter tries at most 7 times.
- There is no home directory in these cases:
  - The answer is still `ERANGE`.
  - The answer is another error.
  - The user is not found.
  - `pw_dir` is not an absolute path (an empty string is also not absolute).
- For the user who runs the tests, `passwd_home` reads the real password database and gets an
  absolute path.

## Why

- On some hosts, the project setting of a repository can rewrite the environment variables of a
  hook. If rotter uses these variables to find the configuration and the cache, the repository can
  choose the configuration and the library that rotter loads.
- The flag `injectable` of a host in `src/hosts.rs` chooses the sources. The hook calls
  `Sources::for_host` in `src/main.rs`.
- The number of tries is fixed, so no buffer size can cause an infinite loop.
- A relative home directory changes with the current directory, so it is not reliable.
