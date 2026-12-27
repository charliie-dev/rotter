---
id: host-status-reports-each-host
tests:
  - status_reports_each_host_with_its_path
  - status_prints_a_non_integer_timeout_readably
  - owned_file_status_names_other_binaries
  - status_compat_check_is_read_only_and_tolerant
behaviors: [integration-status]
covers:
  - src/integration.rs::status
  - src/integration.rs::describe
  - src/integration.rs::merged_status
  - src/integration.rs::owned_status
  - src/integration.rs::shim_status
  - src/integration.rs::compat_status
  - src/integration.rs::read_settings
  - src/integration.rs::trusted_exe
  - src/integration.rs::ours
  - src/integration.rs::install_owned
  - src/git.rs::Git::summary
  - src/git.rs::select
  - src/git.rs::candidate
  - src/grammar.rs::open_regular
  - src/integration.rs::hook_file
---

# `integration status` reports the install state and the hook file of Claude and Grok, the binary, git and the Grok compatibility, and writes nothing.

## Contract

- For claude and grok, `status` lists `state`, `detail`, and `path` (the path of the hook file).
  - If the hook is not installed, `state` is `not_installed` and `detail` is `not installed`.
  - If the current binary and the correct timeout are installed, `state` is `installed` and
    `detail` is `installed (current)`.
  - If the timeout is different, `state` is `mismatch`. The `detail` starts with
    `installed (timeout <old>, expected <new>)` and ends with the instruction to run
    `rotter integration install <id>`.
  - If the entry is the entry of another rotter binary, `state` is `other_binary`. The `detail`
    starts with `installed for another binary`. For grok, this also applies to a strict-format
    `hooks/rotter.json` with the path of another rotter binary. An install then reports `updated`.
- For claude, a timeout that is not an integer shows in `detail` as the original value, in the form
  `installed (timeout "60" (not a number), expected 90)`.
- `executable` lists `path`, `trusted`, and `detail` of the current binary. If rotter can register
  the binary safely, `detail` is `safe to register`.
- `git` lists the real path of the selected git. Its `detail` starts with `git version `.
  If PATH has only a `git` in script form, `path` is null. The `detail` contains `skipped` and
  `not a native executable`.
- `compat` checks if `$HOME/.claude/settings.json` has an entry of rotter that the Claude
  compatibility of Grok uses.
  - If it has one, `compat.state` is `found`. If not, `compat.state` is `not_found`.
  - If the file is not the hook file of claude (`CLAUDE_CONFIG_DIR` points to another directory),
    and rotter cannot read it or it is not a regular file, `compat.state` is `unknown`. The
    `detail` contains `cannot read` or `not a regular file`. `status` still stops with exit
    status 0.
  - `status` never writes to that file.

## Why

- The user must know which file has the hook, and if a new install of the hook is necessary.
- If `status` shows the original value, the user can find the wrong value in the configuration.
- The compatibility path is only extra information. If rotter cannot read it, the whole `status`
  must not fail.
- If the hook cannot find a usable git, it stays silent. `status` is the place where the user can
  see the reason.
- For grok and copilot, a `rotter.json` whose timeout is not a positive integer is not the file of
  rotter. Its `state` is `foreign`. The test `only_the_exact_rotter_document_is_managed` of
  `host-owned-file-recognized-exactly` asserts this.

## Not guarded

- For codex and droid, a timeout that is not an integer also shows in `detail` as the original
  value.
- The other hosts follow the rules for claude and grok with some differences. A shim host shows the
  path of the other binary without quotes. If the state is `foreign` or `error`, `path` is null.
