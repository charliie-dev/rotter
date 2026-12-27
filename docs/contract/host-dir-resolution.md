---
id: host-dir-resolution
tests:
  - claude_falls_back_to_home_when_its_variable_is_unset_or_relative
  - install_without_home_or_absolute_claude_dir_writes_nothing
  - grok_target_must_exist_and_be_private
  - pi_falls_back_to_home_when_its_variable_is_unset_or_relative
  - opencode_falls_back_to_the_xdg_config_base
  - status_and_uninstall_never_create_an_owned_files_directory
  - host_dirs_must_be_the_users_private_directory
behaviors: [integration-install, integration-uninstall, integration-host-dir-owner]
covers:
  - src/integration.rs::host_dir
  - src/integration.rs::trusted_home
  - src/integration.rs::existing_home
  - src/integration.rs::owned_dir
  - src/integration.rs::owned_file
  - src/integration.rs::install_merged
  - src/integration.rs::install_owned
  - src/integration.rs::install_shim
  - src/integration.rs::uninstall_merged
  - src/integration.rs::uninstall_owned
  - src/integration.rs::uninstall_shim
  - src/integration.rs::shim_path
  - src/integration.rs::owned_status
  - src/hosts.rs::CLAUDE
  - src/hosts.rs::GROK
  - src/hosts.rs::CODEX
  - src/hosts.rs::COPILOT
  - src/hosts.rs::DROID
  - src/hosts.rs::PI
  - src/hosts.rs::LETTA
  - src/hosts.rs::OPENCODE
  - src/config.rs::absolute_var
  - src/config.rs::home
  - src/config.rs::Sources::from_env
---

# `integration` finds the host directory from an absolute environment variable of the host or from the default under HOME.

## Contract

- Rotter uses the first of these that is an absolute path as the host directory:
  - claude: `CLAUDE_CONFIG_DIR`, then `$HOME/.claude`
  - grok: `GROK_HOME`, then `$HOME/.grok`
  - pi: `PI_CODING_AGENT_DIR`, then `$HOME/.pi/agent`
  - opencode: `OPENCODE_CONFIG_DIR`, then `$XDG_CONFIG_HOME/opencode`, then
    `$HOME/.config/opencode`
- If the variable is not set or is a relative path, rotter uses the next item of the list. It does
  not create a relative path in the current directory.
- If the variable cannot be used, and HOME is not set or is not an absolute path, install and
  uninstall stop with exit status 2. The message names the variable (for example `GROK_HOME`).
  Rotter writes no file.
- If the host directory does not exist, install stops with exit status 2. The message contains
  `does not exist`, and rotter does not create the directory.
- If the host directory exists, it must pass the trust check. The last directory must be owned by
  the current user, and the group and other users must not write it. This rule applies to install
  and to uninstall.
  - A directory that root owns does not count, also if it has the sticky bit (`1777`). The normal
    trust check accepts such a sticky directory of root, but the host directory does not. The error
    message contains `owned by you`.
  - Rotter also does not accept a directory that the user owns but that the group can write (for
    example `0770`) or other users can write (for example `0702`).
- The rules are the same for Grok and for Claude.
- Install stops with exit status 2 and writes nothing in each of these cases:
  - For grok, the `hooks/` subdirectory of the host directory is writable by the group.
  - For grok, `hooks/` is a symbolic link.
- If the host directory does not exist, uninstall reports `not_installed` and does not create the
  directory.
- `status` and `uninstall` do not create a subdirectory such as `hooks/` for the files of rotter.
  If the user has no search (execute) permission on the host directory, uninstall stops with exit
  status 2. The message contains `Permission denied`.

## Why

- The host loads hooks only from these locations. A hook in another place does not run.
- A relative path depends on the directory in which rotter runs. Rotter can then write a hook
  into any repository.
- A host directory that does not exist usually means a wrong variable or a host that is not
  installed. If rotter creates it, it leaves files that the host does not read.
- The host runs the hooks or the code in the directory. If other users can write the directory, they
  decide what the agent of the user runs.
- A shared sticky directory such as `/tmp` can keep temporary files. It is not a good place for a
  configuration that the host runs automatically.
- The other hosts follow the same rule. codex uses `CODEX_HOME` and `$HOME/.codex`. droid and
  letta have no variable: they use `$HOME/.factory` and `$HOME/.letta`.
- For copilot, rotter uses `COPILOT_HOME`, then `$HOME/.copilot`. The test
  `new_hosts_install_exactly_their_entry_where_their_variable_points` of
  `host-install-writes-exact-entry` asserts this.
- For `status`, a missing host directory is not a failure. It reports `not_installed`. The test
  `status_document_covers_every_state` of `output-status-document` asserts this for letta and
  opencode.
