---
id: hook-run-budget
tests:
  - grok_run_budget_comes_from_rotter_json
  - a_shim_timeout_of_one_second_leaves_no_budget_and_zero_is_ignored
  - run_budget_uses_the_smaller_timeout_minus_the_reserve
  - grok_budget_uses_rotter_json_or_grok_default
  - a_passed_timeout_only_shortens_the_run
  - a_shim_passed_timeout_actually_shortens_the_run
  - shim_timeouts_are_capped_where_the_host_waits
behaviors: [hook-run-budget, integration-install, parse-timeout]
covers:
  - src/integration.rs::MIN_HOOK_TIMEOUT
  - src/integration.rs::HOOK_RESERVE
  - src/integration.rs::hook_timeout
  - src/integration.rs::shim_timeout
  - src/integration.rs::entry_timeout
  - src/integration.rs::run_budget
  - src/integration.rs::shortened
  - src/integration.rs::installed_timeout
  - src/integration.rs::read_settings
  - src/integration.rs::evaluate
  - src/integration.rs::install
  - src/main.rs::hook
  - src/hosts.rs::CLAUDE
  - src/hosts.rs::GROK
  - src/hosts.rs::PI
  - src/hosts.rs::LETTA
  - src/hosts.rs::OPENCODE
  - src/config.rs::DEFAULT_PARSE_TIMEOUT
  - src/grammar.rs::open_regular
  - src/git.rs::GIT_GRACE
---

# Rotter calculates the hook timeout and the extraction time limit of the hook from the configuration, and a shorter timeout makes the limit shorter.

## Contract

- The hook timeout that rotter calculates is `max(60, parse_timeout_seconds + 30)` seconds. For a
  `parse_timeout_seconds` of 60 it is 90 seconds, for 300 it is 330 seconds and for 1 it is 60
  seconds. The default of `parse_timeout_seconds` is 60.
- The timeout that rotter writes in a shim of a shim host is the same value. But Pi and Letta have a
  maximum of 120 seconds. OpenCode has no maximum. The hosts without a shim, for example Claude,
  have no maximum.
- The extraction time limit of the hook is
  `min(max(60, parse_timeout_seconds + 30), installed timeout, --timeout) − 15` seconds. If the
  result is less than 0, the limit is 0.
- The hook reads the installed timeout from the entry in the hook file of the host that points to
  the current binary. The timeout of an entry counts only if its command is exactly the command that
  this binary writes. If a file has more than one such entry, rotter uses the smallest timeout.
- A timeout counts only if it is a positive whole number of seconds. `0`, a string, a negative
  number and a decimal number count as not set.
- If the file cannot be read (for example, it is a FIFO), or it has no usable entry, the hook uses
  the default timeout from the host table. An entry of another binary is not a usable entry. Rotter
  assumes 60 seconds for Claude and 600 seconds for Grok.
- With that default, the hook of Grok still asks for a review. The hook does not hang when it reads
  the file.
- `--timeout <n>` can only make the limit shorter.
  - `--timeout 1` makes the limit 0. The hook does not ask for a review and shows
    `could not be analysed`.
  - If the command has `--timeout 0`, or no `--timeout`, the limit does not become shorter. The
    hook analyzes and prints `{"decision":"block",…}`.
- If the time limit is 0, the hook does not ask for a review. It prints a note that contains
  `could not be analysed`. For example, if `hooks/rotter.json` of grok has timeout 10, the limit is
  0 and stderr contains `could not be analysed`. If git does not list the changed files in 5
  seconds, the note contains `extract failed` (see `git-child-limit`).

## Why

- The host kills a hook that runs longer than its timeout. Rotter must stop before that and keep
  15 seconds for git and for the output.
- The timeout of the shim is in its code. Rotter can learn it only from the argument. The argument
  must not let the hook run longer than the configuration lets it.
- A user can change `parse_timeout_seconds` and not install again. The shorter installed timeout is
  then the real limit of the host.
- Rotter accepts only an identical command. An entry of another rotter binary or of another tool
  then does not change the time limit of this binary.
- Rotter does not know how the host reads a timeout in a wrong format. The safer choice is to count
  it as not set and use the default of the host.
- Pi and Letta wait for the handler, and the agent can wait too long. For this reason rotter sets a
  maximum.
- The value that the shim passes comes from the host process. If it can only shorten the limit, it
  cannot make rotter run longer.
- Rotter uses the hook timeout that it calculates for the installation and for the status check.
- 0 is not a usable limit. Rotter treats it as not given. Otherwise, every Stop fails analysis.
  Rotter also ignores any other value that is not a positive integer.
- If the time limit is 0, rotter marks each file that did not start as `parse_timeout` and does not
  open it (see `extract-deadline-and-cancel`).

## Not guarded

- For pi, letta, and opencode, the hook does not read the installed timeout from a file. It uses the
  value that rotter calculates from the configuration.
- The time limit is a deadline for the work on each file in the extraction. One slow file can take
  longer. For git commands, see `git-child-limit`.
- Rotter reads the installed timeout only from the hook file of the host in the host directory. For
  Claude, this is the `settings.json` of the user. Rotter does not read the project, local or
  managed settings.
