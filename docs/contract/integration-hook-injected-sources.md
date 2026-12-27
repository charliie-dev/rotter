---
id: integration-hook-injected-sources
tests:
  - injected_sources_are_the_only_environment_on_the_hook_path
behaviors: [hook-injected-env]
covers: [src/integration.rs, src/config.rs, src/git.rs, src/lib.rs, src/grammar.rs]
---

# The core of the Stop hook gets directories and PATH only from injected sources, not from variables in the process environment.

## Contract

- The core of the hook reads the configuration file, the state, the cache, the temporary directory,
  HOME and PATH. It uses only the sources that the caller passes in.
- When the caller gives the sources, `HOME`, `XDG_CONFIG_HOME` and `TMPDIR` in the process
  environment do not change the result. The core of the hook does not read a `config.toml` in the
  directories that they name, and it writes nothing in them.
- Each git that the hook runs comes from the injected PATH. It gets the injected home as `HOME`, and
  its `TMPDIR` is in the injected temporary directory (`<temp>/rotter-…`). Its environment does not
  contain the directories that the process environment names.

## Why

- The process environment of a shim host can come from the `.env` of a project. If those variables
  decide which configuration rotter reads and where it writes, the analyzed repository controls
  rotter.
- All sources are in one injected parameter. For this reason a test can prove that the hook does not
  read the environment from another place.
- The test sets eight more variables to other directories: `XDG_CACHE_HOME`, `XDG_STATE_HOME`,
  `ROTTER_STATE_DIR`, `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `COPILOT_HOME`, `PI_CODING_AGENT_DIR` and
  `OPENCODE_CONFIG_DIR`. The code also ignores them, and it ignores `GROK_HOME`, which the test does
  not set.
- The core of the hook is `evaluate` in `src/integration.rs`. For Claude, Grok, Codex, Copilot and
  Droid, `rotter hook` makes the sources from the process environment.
