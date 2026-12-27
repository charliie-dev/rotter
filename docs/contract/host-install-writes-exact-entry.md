---
id: host-install-writes-exact-entry
tests:
  - integration_install_creates_missing_settings
  - new_hosts_install_exactly_their_entry_where_their_variable_points
  - grok_install_writes_one_private_file_and_uninstall_removes_it
  - the_path_that_started_rotter_is_the_one_to_register
  - a_link_that_starts_rotter_is_registered_and_not_its_target
behaviors: [integration-install, integration-uninstall]
covers:
  - src/integration.rs::command
  - src/integration.rs::shell_quote
  - src/integration.rs::shape
  - src/integration.rs::exe_path
  - src/integration.rs::invoked
  - src/integration.rs::trusted_exe
  - src/integration.rs::install_merged
  - src/integration.rs::install_owned
  - src/integration.rs::owned_document
  - src/integration.rs::owned_file
  - src/integration.rs::replace_file
  - src/integration.rs::remove_stale
  - src/integration.rs::temporary_path
  - src/integration.rs::prune_ours
  - src/integration.rs::uninstall_merged
  - src/integration.rs::uninstall_owned
  - src/integration.rs::status
  - src/integration.rs::remove_ours
  - src/integration.rs::uninstall
  - src/hosts.rs::CLAUDE
  - src/hosts.rs::GROK
  - src/hosts.rs::CODEX
  - src/hosts.rs::COPILOT
  - src/hosts.rs::DROID
  - src/integration.rs::hook_timeout
  - src/config.rs::DEFAULT_PARSE_TIMEOUT
---

# `integration install` writes exactly one rotter entry in the format of the host.

## Contract

- The command that install writes is exactly `'<rotter path>' hook <hook name> || true`. Call it C.
  H is `{"type":"command","command":C,"timeout":N}`.
  - If the hook file of claude does not exist, install writes
    `{"hooks":{"Stop":[{"hooks":[H]}]}}`.
  - If the hook file of droid does not exist, install writes `{"Stop":[{"hooks":[H]}]}`.
  - If the hook file of codex does not exist, install writes `{"hooks":{"Stop":[{"hooks":[H]}]}}`.
  - The content of `hooks/rotter.json` of grok is exactly `{"hooks":{"Stop":[{"hooks":[H]}]}}`.
  - The content of `hooks/rotter.json` of copilot is exactly
    `{"version":1,"hooks":{"agentStop":[H]}}`. Here H is not in a group (an object `{"hooks":[…]}`).
    It is `{"type":"command","bash":C,"timeoutSec":N}`.
- `<rotter path>` is the absolute path that started rotter. If that path is a symbolic link, rotter
  writes the link and not its target. If the shell found rotter on PATH, rotter looks at the
  absolute entries of PATH for the same file. If rotter finds no such path, it writes the path that
  the operating system gives. It does the same if the last part of the path is not `rotter`. On
  Linux, the operating system gives the target.
- N is the hook timeout that `hook-run-budget` defines. With the default `parse_timeout_seconds` it
  is 90. For other values, see `host-install-timeout-follows-config`.
- If the hook file of the host does not exist, install creates it. A second install reports
  `already_installed` and does not add a second entry.
- If grok has no `hooks/`, install creates `hooks/` with mode 0700. Install writes
  `rotter.json` with mode 0600, also with umask 000.
- If the installed timeout is different, install reports `updated`. It writes `rotter.json` again
  with mode 0600. This is also true if the old file had mode 0644.
- Rotter makes no file under `hooks/` whose name ends in `.json`, other than `rotter.json`.
- If an old regular file `rotter.json.rotter-tmp` exists, rotter deletes it. If it is a symbolic
  link, install stops with exit status 2 and does not write to the file that the link points to.
- Uninstall reports `removed`.
  - For grok and copilot, it deletes `rotter.json`. For copilot, it keeps `hooks/` with mode 0700.
  - For claude, codex, and droid, it removes only the entry of rotter. If that entry was the only
    entry, uninstall leaves an empty `Stop` array.
- A second uninstall reports `not_installed`. If the hook file of the host does not exist,
  uninstall creates no file.
- In `status`, the `support` of copilot is `stable`. The `support` of codex and droid is
  `experimental`.

## Why

- In a shared hook file, rotter finds the entry of another rotter binary by the name `rotter` at the
  end of its path. A link with another name makes an entry that rotter does not find.
- An upgrade can put the new version in another directory and change only the link. A hook with the
  path of the old directory then runs the old version or nothing.
- The host accepts only its own format. One extra key (for example, in the strict format of grok)
  can make the host stop with an error for the whole file.
- Copilot reads `bash` and `timeoutSec`, so rotter writes these keys.
- If a repeated install adds an entry, the same Stop runs rotter two times.
- The host runs the command in the hook file. Other users must not be able to change or read it.
- Rotter owns the whole file of Grok or Copilot. Install overwrites the whole file and uninstall
  deletes the whole file. For this reason rotter can change only content that it wrote (see
  `host-owned-file-recognized-exactly`).
- Rotter writes the JSON value as indented text with a final newline. To find its own file, rotter
  compares JSON values, not bytes.
- Install compares only the command and the timeout. It does not repair a file whose only
  difference is the mode.
