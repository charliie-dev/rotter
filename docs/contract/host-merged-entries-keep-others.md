---
id: host-merged-entries-keep-others
tests:
  - integration_install_keeps_other_settings_and_is_idempotent
  - merged_settings_keep_every_other_tools_entry
  - install_claude_migrates_the_old_command_form
  - integration_install_refuses_hooks_of_another_shape
  - uninstall_backup_cleanup_follows_a_successful_read
  - codex_entries_keep_their_positions_and_status_names_the_trust_step
  - ownership_is_the_exact_rendered_command
  - uninstall_removes_only_groups_it_emptied
  - droid_entries_sit_in_top_level_events
behaviors: [integration-install, integration-uninstall]
covers:
  - src/integration.rs::command
  - src/integration.rs::shell_quote
  - src/integration.rs::ours
  - src/integration.rs::shape
  - src/integration.rs::event_groups_mut
  - src/integration.rs::prune_ours
  - src/integration.rs::install_merged
  - src/integration.rs::uninstall_merged
  - src/integration.rs::write_merged
  - src/integration.rs::write_backup
  - src/integration.rs::backup_path
  - src/integration.rs::read_merged
  - src/integration.rs::object
  - src/integration.rs::rewritable
  - src/integration.rs::faithful
  - src/integration.rs::changed_number
  - src/integration.rs::StrictVisitor::visit_map
  - src/integration.rs::describe
  - src/integration.rs::codex_status
  - src/integration.rs::status
  - src/integration.rs::event_list
  - src/integration.rs::remove_ours
  - src/integration.rs::entry_ours
  - src/integration.rs::our_entries
  - src/hosts.rs::CLAUDE
  - src/hosts.rs::GROK
  - src/hosts.rs::CODEX
  - src/hosts.rs::DROID
---

# In a hook file that other tools share, `integration` adds, rewrites, or removes only the entries of rotter.

## Contract

- This applies to `settings.json` of claude and to `hooks.json` of codex and droid.
- An entry of rotter has the command `'<absolute path>' hook <hook name> || true`, exactly. The path
  is in single quotes. Rotter writes a `'` in the path as `'\''`. Rotter reads the path from the
  command and quotes it again. The entry is an entry of rotter only if the result is the same as the
  quoted path in the command.
- The hook name of a host is the name in `rotter hook <name>`: `claude-stop`, `grok-stop`, `codex`,
  `copilot`, `droid`, `pi`, `letta` or `opencode`.
  - If the path is the path of this binary, the entry is the current entry.
  - If the path is another absolute path that ends with `/rotter`, the entry is the entry of
    another rotter binary.
- The old form without ` || true` is an entry of rotter for claude only, because an old version
  wrote it. Hosts such as grok have no old form, and for them such a command is not an entry of
  rotter.
- Any other command is not an entry of rotter. Install and uninstall do not change it. Examples:
  - `'/x/rotter-proxy' hook codex` and `'/opt/rotter-dev' hook claude-stop || true`
  - other file names such as `rotter-proxy` and `rotter-dev`
  - another hook name
  - a path with no quotes or a relative path
  - a command that `;` joins to another command
  - a command with an extra space or a missing space
  - quotes that are not escaped
- Install keeps all other keys, events, groups, and entries in the file. This includes empty groups
  of other tools.
- If an entry is the entry of another rotter binary, install replaces it with one entry for the
  current binary and reports `updated`.
- For the old form of claude:
  - `status` shows `mismatch` and `older command`.
  - Install rewrites the entry in place and reports `updated`.
  - Uninstall also removes the entry.
- For codex, install rewrites the first entry of rotter in its original position. If the file has
  more entries of rotter, install removes them. The `notes` of
  `status` has one item. It says if `hooks` in `[features]` of `$CODEX_HOME/config.toml` (old name
  `codex_hooks`) is on, is off, or cannot be found out. It also tells the user to trust the hook in
  `/hooks`.
- Before install rewrites an existing file, it saves the original as `<file name>.rotter-bak`.
- Uninstall removes the current entry, the old form, and the entries of another rotter binary. If
  there is no backup, the `notes` of the result are empty. They do not show the number of entries.
- A group is one object `{"hooks":[…]}` in the array of an event. `uninstall` deletes a group, with
  all its keys (for example `matcher`), only if the group became empty because rotter removed its
  entry. A group that was empty before, and a group that has other entries, stay where they are.
- If rotter reads the hook file successfully, uninstall deletes the backup and writes
  `removed <backup path>` in `notes`. If rotter cannot read or parse the hook file, uninstall stops
  with exit status 2 and keeps the backup.
- Droid has its events at the top level of `hooks.json` (`{"Stop":[…]}`). A nested `"hooks"` object
  in the same file is not an event table of Droid, and rotter does not change it.
- In each of these cases, install stops with exit status 2. The file and the directory do not
  change, and rotter writes no backup.
  - The top level is not an object (for example `[1]`).
  - The shape of `hooks` or `Stop` is different (`hooks` is not an object, or the value of `Stop`
    is not an array). The message contains `left alone`.
  - A key is duplicate. The message contains `duplicate key` (refer to
    `integration-merged-file-left-alone`).
  - The group or other users can write the file. The message contains `chmod go-w` (refer to
    `integration-merged-file-left-alone`).
  - The file holds a number whose value changes in a rewrite (refer to
    `integration-merged-file-left-alone`).
- In the last three cases, uninstall also stops with exit status 2 and keeps the file.

## Why

- These files also hold the settings of the user and of other tools. If rotter changes them, it
  can disable the hooks of other people. Rotter accepts only the exact form, so a tool with a
  similar name is not deleted or changed by mistake.
- Rotter compares with the same rule for quotes. For this reason it does not judge a path with
  special characters wrong by mistake.
- If the shape is not known, or a key is duplicate, serialization again changes the content of
  other tools without a message. Rotter does not accept such a file.
- Codex records trust by the position of an entry. If rotter moves its entry, the user must trust
  the other hooks again.
- Rotter deletes only the groups that it emptied. The places of other hooks and the empty groups
  then do not change because of `uninstall`.
- Rotter looks for the events in the file shape of each host. It then does not change content that
  the host does not read.
- The backup lets the user restore the file if rotter damages it. After uninstall, no backup must
  stay.
