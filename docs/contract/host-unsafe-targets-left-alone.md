---
id: host-unsafe-targets-left-alone
tests:
  - every_install_kind_refuses_unsafe_or_foreign_targets_and_leaves_them
  - foreign_or_unsafe_rotter_json_is_left_alone
  - symlinked_backup_or_temporary_is_never_followed
  - install_keeps_private_modes_under_umask_022
  - fifo_settings_fail_promptly
behaviors: [integration-install, integration-uninstall]
covers:
  - src/integration.rs::read_settings
  - src/integration.rs::read_merged
  - src/integration.rs::rewritable
  - src/integration.rs::ours
  - src/integration.rs::remove_stale
  - src/integration.rs::temporary_path
  - src/integration.rs::backup_path
  - src/integration.rs::write_backup
  - src/integration.rs::replace_file
  - src/integration.rs::write_merged
  - src/integration.rs::install_merged
  - src/integration.rs::uninstall_merged
  - src/integration.rs::install_owned
  - src/integration.rs::uninstall_owned
  - src/integration.rs::owned_installed
  - src/integration.rs::owned_handler
  - src/integration.rs::owned_handler::only
  - src/integration.rs::installed_timeout
  - src/integration.rs::status
  - src/integration.rs::Refusal::from
  - src/grammar.rs::open_regular
  - src/grammar.rs::create_private
---

# `integration` does not write to or follow unsafe targets or targets that rotter does not own, and keeps the original file mode.

## Contract

- If the hook file of claude, codex, droid, grok, or copilot is a symbolic link, install and
  uninstall stop with exit status 2. The link and the file that it points to do not change. `status`
  stops with exit status 0, and the `state` of that host is `error`.
- If the group or other users can write the hook file (in the test, mode 0666), install stops with
  exit status 2. The content and the mode do not change.
- Take a `rotter.json` of grok or copilot that is not in the strict format of rotter. For example,
  the command is not `'<absolute path>' hook <hook name> || true`, it has an extra `env` or
  `matcher`, it has one more event, or it is not JSON.
  - Install and uninstall stop with exit status 2. The file and its mode do not change.
  - If the command is not in the exact command form, the message contains
    `not managed by rotter`.
  - `status` stops with exit status 0. The `state` of that host is `foreign`. If the mode is 0666,
    or the file is a symbolic link, the `state` is `error`.
- A shared file of claude, codex, or droid can have an entry of another program that looks like
  rotter. Install adds the entry of rotter and keeps the other entry. After uninstall, only the
  other entry stays.
- Take a `settings.json.rotter-bak` or a `settings.json.rotter-tmp` that is a symbolic link.
  - If `settings.json.rotter-bak` is a symbolic link, install stops with exit status 2. The message
    names `rotter-bak`. The settings and the file that the link points to do not change.
  - If `settings.json.rotter-tmp` is a symbolic link, install stops with exit status 2. The
    settings and the file that the link points to do not change.
  - If an old regular file `.rotter-tmp` exists, rotter deletes it, and install exits with
    status 0.
  - If the backup is a symbolic link, uninstall removes the entry of rotter and keeps the link.
    It writes `left <path> alone: it is not a regular file` in `notes`.
- When rotter rewrites `settings.json`, it keeps the original permission bits. Mode 0600 stays 0600
  with umask 022. Mode 0644 stays 0644 with umask 077.
- The backup is always a regular file with mode 0600. After the rewrite, no `.rotter-tmp` stays.
- If the `settings.json` of claude is a FIFO, install and uninstall stop at once with exit status 2.
  The message contains `not a regular file`. `status` stops at once with exit status 0. The `state`
  of claude is `error`, and its `detail` contains the same text.
- If `settings.json` is a FIFO, the Stop hook of claude uses the default timeout and prints
  `{"decision":"block",…}`.

## Why

- If rotter writes through a link, it overwrites a file that the user did not want it to touch.
- Other users can write a hook file, and they can change its command. Rotter must not endorse it
  or rewrite it.
- If rotter deletes or changes code or settings that it does not own, it disables other hooks of
  the user without a message.
- If rotter gives private settings a wider mode, it exposes their content.
- If a FIFO has no writer, the open call waits without end. The CLI and the hook must not hang
  because of this.
- A `rotter.json` in the strict format with another absolute path is the file of another rotter
  binary. The path does not have to end with `/rotter` (see `host-owned-file-recognized-exactly`).
  For the `state` and for install, see `host-status-reports-each-host`.

## Not guarded

- Uninstall deletes the `rotter.json` of another rotter binary.
