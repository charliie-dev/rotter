---
id: config-injectable-sources
tests:
  - injectable_sources_ignore_the_environment
  - the_password_database_buffer_doubles_on_erange_up_to_one_mib
  - the_password_database_gives_the_test_user_an_absolute_home
  - the_shim_hooks_ignore_a_config_named_by_the_environment
behaviors: [hook-injected-env]
covers:
  - src/config.rs::Sources::for_host
  - src/config.rs::Sources::injectable
  - src/config.rs::Sources::injectable_at
  - src/config.rs::passwd_home
  - src/config.rs::home_from
  - src/config.rs::getpwuid_dir
  - src/config.rs::user
  - src/config.rs::Passwd
  - src/config.rs::ERANGE
  - src/hosts.rs::CLAUDE
  - src/hosts.rs::GROK
  - src/hosts.rs::CODEX
  - src/hosts.rs::COPILOT
  - src/hosts.rs::DROID
  - src/hosts.rs::PI
  - src/hosts.rs::LETTA
  - src/hosts.rs::OPENCODE
  - src/main.rs::hook
---

# The hook of an injectable host gets the home directory from the password database and ignores the directory variables of the environment.

## Contract

- This applies to the hooks of `pi`, `letta` and `opencode`. The hook of each other host uses the
  environment variables below.
- Rotter does not read `HOME`. It uses these places under the home directory of the password
  database (for the source, see `## Not guarded`):
  - The base of the configuration file is `<home>/.config`.
  - The cache is `<home>/.cache`.
  - The state directory is `<home>/.local/state/rotter`.
  - The root of temporary files is `/tmp`.
  - No host directory variable is used.
- These variables do not change the directories of such a hook:
  - `HOME`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME`, `ROTTER_STATE_DIR` and `TMPDIR`
  - the directory variables of the hosts: `CLAUDE_CONFIG_DIR`, `GROK_HOME`, `CODEX_HOME`,
    `COPILOT_HOME`, `PI_CODING_AGENT_DIR` and `OPENCODE_CONFIG_DIR`
- Rotter still reads `PATH` from the environment.
- When `XDG_CONFIG_HOME` is outside the home directory and its `rotter/config.toml` is not valid,
  `rotter hook` for `pi`, `letta` and `opencode` does not report that file. At the
  first stop of a session in a repository, the hook for `claude` reports it.
- If the entry of the user does not fit in the first buffer, rotter tries again with larger buffers.
  The number of tries has a limit.
- There is no home directory in these cases:
  - The entry does not fit in the largest buffer.
  - The password database gives another error.
  - The user is not found.
  - `pw_dir` is not an absolute path (an empty string is also not absolute).
- With the real password database, rotter gets an absolute home directory for the user who runs the
  tests.

## Why

- On some hosts, the project setting of a repository can rewrite the environment variables of a
  hook. If rotter uses these variables to find the configuration and the cache, the repository can
  choose the configuration and the library that rotter loads.
- The flag `injectable` of a host in `src/hosts.rs` chooses the sources. The hook calls
  `Sources::for_host` in `src/main.rs`. It gives `Sources::injectable` for an injectable host and
  `Sources::from_env` for each other host.
- The buffer starts at 16 KiB. If the answer is `ERANGE`, rotter doubles it, up to 1 MiB, so it
  tries at most 7 times. The number of tries is fixed, so no buffer size can cause an infinite loop.
- A relative home directory changes with the current directory, so it is not reliable.

## Not guarded

- The home directory is `pw_dir` of the effective user in the password database. The tests accept
  each absolute path that the environment does not name.
