---
id: integration-hook-injected-sources
tests:
  - injected_sources_are_the_only_environment_on_the_hook_path
behaviors: [hook-injected-env]
covers:
  - src/integration.rs::evaluate
  - src/integration.rs::respond
  - src/integration.rs::hook_config
  - src/integration.rs::host_dir
  - src/integration.rs::exe_path
  - src/config.rs::Sources
  - src/config.rs::Sources::var
  - src/config.rs::location
  - src/config.rs::load
  - src/config.rs::parse_in
  - src/git.rs::Git::new
  - src/git.rs::Git::command
  - src/git.rs::Scratch::new
  - src/grammar.rs::Grammar::library
  - src/grammar.rs::parsers_dir
---

# The core of the Stop hook gets its directories, and the PATH for git, only from injected sources, not from variables in the process environment.

## Contract

- The core of the hook reads the configuration file, the state, the cache, the temporary directory,
  HOME and PATH. It uses only the sources that the caller passes in. For one exception, see
  `## Not guarded`.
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
- All these sources are in one injected parameter. For this reason a test can prove that the
  variables that it sets do not change the result.
- The test sets eight more variables to other directories: `XDG_CACHE_HOME`, `XDG_STATE_HOME`,
  `ROTTER_STATE_DIR`, `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `COPILOT_HOME`, `PI_CODING_AGENT_DIR` and
  `OPENCODE_CONFIG_DIR`. The code also ignores them.
- The core of the hook is `evaluate` in `src/integration.rs`. For Claude, Grok, Codex, Copilot and
  Droid, `rotter hook` makes the sources from the process environment.

## Not guarded

- The core of the hook also ignores `GROK_HOME` in the process environment.
- The review request names the path of the rotter binary. Rotter also uses this path to find its
  hook entry. To find this path, rotter can read the PATH of the process, not the injected PATH.
  For the rules, see `host-install-writes-exact-entry`.
