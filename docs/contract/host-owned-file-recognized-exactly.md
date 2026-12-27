---
id: host-owned-file-recognized-exactly
tests:
  - only_the_exact_rotter_document_is_managed
  - copilot_documents_are_flat_and_versioned
behaviors: [integration-install, integration-uninstall, hook-run-budget]
covers:
  - src/integration.rs::command
  - src/integration.rs::shell_quote
  - src/integration.rs::shape
  - src/integration.rs::event_entries
  - src/integration.rs::owned_document
  - src/integration.rs::owned_handler
  - src/integration.rs::owned_handler::only
  - src/integration.rs::owned_installed
  - src/integration.rs::entry_timeout
  - src/integration.rs::installed_timeout
  - src/hosts.rs::GROK
  - src/hosts.rs::COPILOT
---

# A Grok or Copilot hook file is a file of rotter only if it has exactly the form that rotter writes.

## Contract

- In this Contract, C is the command and N is the timeout of the entry. H is the entry itself.
  `host-install-writes-exact-entry` gives the form for each host.
- A Grok or Copilot file is a file of rotter only if it meets all of these conditions:
  - The shape is exactly the form of that host.
  - H has exactly three keys. They are `type`, `command` and `timeout` for Grok, and `type`, `bash`
    and `timeoutSec` for Copilot.
  - `type` is `command`.
  - C is `'<absolute path>' hook <hook name of the host> || true`, with the same quotes as the
    command that rotter makes.
  - N is a positive whole number.
- These contents are not content of rotter:
  - an extra key (`env`, `cwd`, `matcher`, other events, other top-level fields)
  - two handlers or two groups
  - a timeout of `0` or a string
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

- Rotter owns the whole file of Grok or Copilot. Install overwrites the whole file and uninstall
  deletes the whole file. For this reason rotter can change only content that it wrote.
- If the user adds content such as `env` or `matcher`, the file has another use now. An overwrite or
  a deletion destroys those changes.
- A Copilot file with other keys behaves differently in Copilot, and rotter must not treat it as an
  installation of rotter.
- For its own file, rotter accepts any absolute path in the command. For a shared file, an entry of
  another rotter binary must have a path that ends with `/rotter`. The same command can be an entry
  of rotter in one file and not in the other.
