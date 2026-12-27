---
id: host-s0-installations-carry-over
tests:
  - s0_installations_and_state_carry_over
behaviors: [integration-install, integration-uninstall, hook-loop-cap]
covers:
  - src/integration.rs::command
  - src/integration.rs::ours
  - src/integration.rs::hook_file
  - src/integration.rs::hook_timeout
  - src/integration.rs::owned_handler
  - src/integration.rs::describe
  - src/integration.rs::install_merged
  - src/integration.rs::install_owned
  - src/integration.rs::prune_ours
  - src/integration.rs::write_merged
  - src/integration.rs::backup_path
  - src/integration.rs::uninstall_merged
  - src/integration.rs::uninstall_owned
  - src/integration.rs::evaluate
  - src/integration.rs::first_time
  - src/integration.rs::seen
  - src/integration.rs::record
  - src/integration.rs::fingerprint
  - src/integration.rs::slot
  - src/integration.rs::counter_dir
  - src/integration.rs::read_count
  - src/integration.rs::MAX_REQUESTS
  - src/integration.rs::allow_request
  - src/hosts.rs::CLAUDE
  - src/hosts.rs::GROK
  - src/grammar.rs::fnv1a
  - src/config.rs::load
  - src/config.rs::DEFAULT_PARSE_TIMEOUT
  - tests/fixtures/s0/**
---

# The current version still recognizes and uses the hook files that S0 wrote, and keeps its state in the same places.

## Contract

- Take the claude `settings.json` and the grok `hooks/rotter.json` that S0 installed. The S0 files
  have timeout 90, so they are current with the default `parse_timeout_seconds`.
  - `status` shows `installed (current)`.
  - Install reports `already_installed`, and the file does not change at any byte.
  - Uninstall reports `removed`.
  - The claude file becomes `{"hooks":{"Stop":[]}}` (two-space indentation and a final newline).
  - The `hooks/` directory of grok becomes empty.
- Take the `settings.json` that S0 merged into other settings, and its `.rotter-bak`.
  - `status` shows `installed (current)`.
  - Install does not rewrite the file.
  - Uninstall leaves only the settings of the other tools and deletes the backup.
- The current version uses the same places for the state as S0.
  - The hook does not show a note again if `claude-stop-notes/<session>` has the fingerprint of this
    note, as 16 hexadecimal digits and one newline. The hook writes the record in this form.
  - The deduplication file is still `claude-stop/<session>`.
  - A session without a count file starts at 0. Three Stops in a row that have new reports ask,
    ask, and do not ask.
- If neither HOME nor `XDG_CONFIG_HOME` is set, the hook shows the note `no config location`.

## Why

- A user who already installed the hook does not have to install again after an upgrade of the
  binary.
- S0 is the stage before the host table (see [docs/terms.md](../terms.md)). No release has it.
- If rotter rewrites an installed file, a host that records trust by content (such as Codex) asks
  for trust again. The rewrite also leaves a difference in the settings of the user that has no
  meaning.
- A fingerprint that S0 recorded is not valid now, because S0 used another hash. The hook
  can thus repeat each recorded note and each recorded request one time (see
  `hook-block-once-per-report`).
- The test writes a record with the current hash, because the state of a release must stay valid.
