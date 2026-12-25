---
id: host-s0-installations-carry-over
tests:
  - s0_installations_and_state_carry_over
behaviors: [integration-install, integration-uninstall, hook-loop-cap]
covers: [src/integration.rs, src/hosts.rs]
---

# The current version still recognizes and uses the hook files and the state that the first version (S0) wrote.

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
- The current version keeps the state that S0 wrote.
  - A note in `claude-stop-notes/<session>` that the hook showed already is not shown again.
  - The deduplication file is still `claude-stop/<session>`.
  - A session without a count file starts at 0. Three Stops in a row that have new reports ask,
    ask, and do not ask.
- If neither HOME nor `XDG_CONFIG_HOME` is set, the hook shows the note `no config location`.

## Why

- A user who already installed the hook does not have to install again after an upgrade of the
  binary. The user must not get the same message again.
- If rotter rewrites an installed file, a host that records trust by content (such as Codex) asks
  for trust again. The rewrite also leaves a difference in the settings of the user that has no
  meaning.
- The state of S0 stays valid only if the current version calculates the same fingerprint for the
  same text. The fingerprint comes from the hasher `DefaultHasher` of the Rust standard library.
  The standard library does not promise that this hasher gives the same output in each version of
  Rust. A new toolchain can therefore make this test fail.
