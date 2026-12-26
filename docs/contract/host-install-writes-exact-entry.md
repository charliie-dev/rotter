---
id: host-install-writes-exact-entry
tests:
  - integration_install_creates_missing_settings
  - install_sizes_the_timeout_from_the_config
  - new_hosts_install_exactly_their_entry_where_their_variable_points
  - grok_install_writes_one_private_file_and_uninstall_removes_it
  - only_the_exact_rotter_document_is_managed
  - the_path_that_started_rotter_is_the_one_to_register
  - a_link_that_starts_rotter_is_registered_and_not_its_target
  - copilot_documents_are_flat_and_versioned
behaviors: [integration-install, integration-uninstall]
covers: [src/integration.rs, src/hosts.rs, src/main.rs, src/config.rs]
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
  is 90.
- If rotter does not accept its configuration file `config.toml` (for example, the group can write
  it), rotter uses the default `parse_timeout_seconds`, so N is 90. The output of install and
  `status` then contains `refused`.
- If `config.toml` is not valid, install and `status` stop with exit status 2. Install does not
  change the hook file of the host.
- If the installed timeout is not the computed value, `status` shows `mismatch` and
  `installed (timeout <old>, expected <new>)`. Another install changes the timeout to the computed
  value. `status` then shows `installed (current)`.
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
- A Grok or Copilot file is a file of rotter only if it meets all of these conditions:
  - The shape is exactly the same as above.
  - H has exactly these three keys.
  - `type` is `command`.
  - C is `'<absolute path>' hook <hook name of the host> || true`, with the same quotes as the
    command that rotter makes.
  - N is a positive whole number.
- These contents are not content of rotter:
  - an extra key (`env`, `cwd`, `matcher`, other events, other top-level fields)
  - two handlers or two groups
  - a `timeout` of `0` or a string
  - a `type` that is not `command`
  - no ` || true`
  - a wrong hook name
  - a path with no quotes or a path that is not absolute
  - a command that `;` joins to another command
  - `null` or other content that is not an object
- A Copilot file is not a file of rotter in these cases:
  - `version` is missing.
  - `version` is not the number `1`.
  - The handler is in a group.
  - The command is in `command` and not in `bash`.
  - The timeout is in `timeout` and not in `timeoutSec`.
- A document in the format of one host is not a document of rotter for the other host.
- To calculate the time limit for Copilot, rotter reads the installed timeout from `timeoutSec`. If
  the file has no such entry, rotter uses 30 seconds.

## Why

- `status`, install and uninstall find the entry of another rotter binary by the name `rotter` at
  the end of its path. A link with another name makes an entry that they do not find.
- An upgrade can put the new version in another directory and change only the link. A hook with the
  path of the old directory then runs the old version or nothing.
- The host accepts only its own format. One extra key (for example, in the strict format of grok)
  can make the host stop with an error for the whole file.
- Copilot reads `bash` and `timeoutSec`. A file with other keys behaves differently in Copilot, and
  rotter must not treat it as an installation of rotter.
- If the timeout is too short, the host kills the hook before one full parse ends.
- If a repeated install adds an entry, the same Stop runs rotter two times.
- The host runs the command in the hook file. Other users must not be able to change or read it.
- Rotter owns the whole file of Grok or Copilot. Install overwrites the whole file and uninstall
  deletes the whole file. For this reason rotter can change only content that it wrote.
- If the user adds content such as `env` or `matcher`, the file has another use now. An overwrite or
  a deletion destroys those changes.
- Rotter writes the JSON value as indented text with a final newline. To find its own file, rotter
  compares JSON values, not bytes.
- For its own file, rotter accepts any absolute path in the command. For a shared file, an entry of
  another rotter binary must have a path that ends with `/rotter`. The same command can be an entry
  of rotter in one file and not in the other.
- Install compares only the command and the timeout. It does not repair a file whose only
  difference is the mode.
