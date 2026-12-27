---
id: host-table-ids-and-hook-names
tests:
  - usage_names_add_the_hook_name_only_where_it_differs
  - hook_names_and_ids_map_to_one_host
  - ids_and_hook_names_are_unique
  - status_names_every_in_scope_host_exactly_once
behaviors: [integration-status, hook-aliases]
covers:
  - src/hosts.rs::HOSTS
  - src/hosts.rs::CLAUDE
  - src/hosts.rs::GROK
  - src/hosts.rs::CODEX
  - src/hosts.rs::COPILOT
  - src/hosts.rs::DROID
  - src/hosts.rs::PI
  - src/hosts.rs::LETTA
  - src/hosts.rs::OPENCODE
  - src/hosts.rs::UNSUPPORTED
  - src/hosts.rs::by_hook
  - src/hosts.rs::by_id
  - src/hosts.rs::names
  - src/integration.rs::target
  - src/integration.rs::status
  - src/main.rs::hook
---

# The host table maps each id and each hook name to one host, and `status` lists each host in scope once.

## Contract

- The host table is the list `HOSTS` in `src/hosts.rs`.
- The names that `rotter hook` accepts are exactly `claude`, `claude-stop`, `grok`, `grok-stop`,
  `codex`, `copilot`, `droid`, `pi`, `letta`, and `opencode`.
  - `claude` and `claude-stop` are one host. `grok` and `grok-stop` are one host.
  - A name with different letter case, extra spaces, or `-stop` added to another name does not map
    to a host. A name of an unsupported host does not map to a host either.
- The target of `integration install` is a host id. `claude-stop` is not an id. An unsupported
  host is neither an id nor a hook name.
- When `rotter hook` gets an unknown name, stderr lists the hosts after `available:`. The list adds
  the hook name in parentheses only where the hook name is different from the id:
  `claude (claude-stop), grok (grok-stop), codex, copilot, droid, pi, letta, opencode`.
- In the host table, no two hosts share an id or a hook name. The default timeout of each host is
  greater than 0. Each host without a shim has a key where install writes the timeout.
- `hosts` in `integration status` has exactly 15 items. It has one item each for claude, grok, pi,
  omp, codex, copilot, devin, droid, opencode, kilo, hermes, cursor, mastracode,
  antigravity-cli, and letta. The output does not contain kimi, qwen, or qodercli.

## Why

- The host decides the counter and the deduplication file. If one name maps to two hosts, their
  states mix.
- If the install target accepts a hook name, one host has two spellings in the settings and in the
  documents.
- The agents of vendors in China are not in scope on purpose. Their names must not appear in the
  output.
