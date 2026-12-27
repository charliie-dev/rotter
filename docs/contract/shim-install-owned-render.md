---
id: shim-install-owned-render
tests:
  - shims_install_exactly_their_render_and_leave_foreign_code_alone
  - golden_renders_are_stable
  - shims_are_owned_only_when_byte_equal_to_a_render
  - shipped_shim_templates_still_render_their_goldens
behaviors: [integration-install, integration-uninstall]
covers:
  - src/integration.rs::SHIM_EXE
  - src/integration.rs::SHIM_TIMEOUT
  - src/integration.rs::shim_exe_ok
  - src/integration.rs::render_template
  - src/integration.rs::render_shim
  - src/integration.rs::shim_values
  - src/integration.rs::hook_timeout
  - src/integration.rs::shim_timeout
  - src/integration.rs::shim_installed
  - src/integration.rs::install_shim
  - src/integration.rs::uninstall_shim
  - src/integration.rs::shim_status
  - src/integration.rs::owned_file
  - src/integration.rs::existing_home
  - src/integration.rs::replace_file
  - src/integration.rs::status
  - src/integration.rs::uninstall
  - src/hosts.rs::PI
  - src/hosts.rs::LETTA
  - src/hosts.rs::OPENCODE
  - src/grammar.rs::open_regular
  - src/shims/*
  - tests/fixtures/shim/*.golden.*
  - src/config.rs::DEFAULT_PARSE_TIMEOUT
---

# `integration` installs for pi, letta, and opencode the shim that the embedded template makes, and owns only a file that a shipped template renders.

## Contract

- Install makes the shim from the template of the host, the path of rotter and the timeout. It
  writes the shim to one of these files:
  - `extensions/rotter-review.ts` of pi
  - `mods/rotter-review.js` of letta
  - `plugins/rotter-review.js` of opencode
- The shims of Pi, Letta and OpenCode come from templates. Rotter fills in two values only:
  - The binary path is one JSON string literal. It appears in one place: `const EXE = <literal>;`.
  - Rotter writes the timeout as `const TIMEOUT = <number>;`.
- The binary path must be absolute. It must not contain a control character (for example `\r`, `\n`,
  NUL or U+0085), U+2028, U+2029, `$` or `` ` ``. If it does, rotter does not make the shim. Rotter
  also does not make the shim for an empty string or a relative path.
- If the timeout is 0, rotter does not make the shim.
- If the path has a quote, a backslash, a non-ASCII character or a space, rotter still makes the
  shim. It does the same if the path contains a placeholder string of the template (`__ROTTER_EXE__`
  or `__ROTTER_TIMEOUT__`). Rotter reads the same path and timeout back from the result.
- With the default `parse_timeout_seconds` (60), the timeout is 90.
- The shim has mode 0600. If the directory of the shim did not exist, install creates it with
  mode 0700.
- The first item of `notes` ends with `loads it at its next start`.
- If the host directory does not exist, install stops with exit status 2 (`does not exist`) and
  does not create it.
- A second install reports `already_installed`. In `status`, `support` is `experimental`, `state`
  is `installed`, and `detail` is `installed (current)`.
- Take a file that the same template made for another binary.
  - `status` shows `other_binary` (`installed for another binary: <path>`).
  - Install reports `updated` and rewrites the file for the current binary.
- Take a file that the same template made with another timeout. `status` shows `mismatch`, and
  `detail` contains `timeout <old>, expected <new>`.
- Rotter owns a shim file only if it is equal, byte for byte, to a render of a template version
  that rotter shipped. A render of an older version is a `mismatch` (refer to
  `integration-status-states`).
- To find if a file belongs to rotter, rotter reads the path and the timeout from the file. Then it
  makes the shim again. The file is a file of rotter only if it is byte for byte the same as the new
  result.
- Each other content is foreign code. Examples:
  - a changed comment
  - content that is not UTF-8, or an empty file
  - one extra space at the end
  - a zero in front of the timeout, or a timeout changed to 0
  - a path written with `\u` escapes
  - a path changed to a relative path or to a path with `$`
  - a changed `MAX_STDOUT`
- For foreign code, install and uninstall stop with exit status 2.
  - The message contains `foreign code at rotter's path`. The file does not change.
  - `status` shows `foreign`. The `detail` starts with
    `foreign code at rotter's path, auto-loaded by`.
- If the group or other users can write the shim, install stops with exit status 2
  (`unsafe permissions`). The mode does not change.
- If the shim is a symbolic link, install stops with exit status 2, and the link stays.
- After install, the directory contains only the shim and no temporary file.
- Uninstall deletes the shim and reports `removed`. A second uninstall reports `not_installed`.
- Rotter still has each template version that it shipped for each host. Rotter makes the shim with
  a fixed path and timeout 90. The result is identical to the corresponding golden file in
  `tests/fixtures/shim/`. Take the current shim that rotter makes for a path with quotes,
  backslashes, and non-ASCII characters. It is identical, byte for byte, to the newest golden file
  of the host.

## Why

- The host loads the code in that directory by itself. If rotter rewrites or deletes the code of
  another person, rotter decides what the host runs for that person.
- Rotter decides ownership when it makes the shim again and compares the bytes. If someone
  changes a shipped template in place, rotter treats the old shim as foreign code. If the bytes are
  equal, rotter knows that nobody changed the file, and it does not have to understand JavaScript.
- The path goes into a JavaScript literal. If it contains a newline, a line separator, `$` or a
  backtick, it can change what the program does.
- `render_shim` writes the path as one JSON string literal and the timeout as a number in the
  current template. The current templates are `pi-v2.ts`, `letta-v2.js` and `opencode-v4.js` in
  `src/shims/`. `templates` of `Install::OwnedShim` in `src/hosts.rs` lists the versions, the newest
  first.
- Rotter must still know the shims that an old version wrote. Then the install of the new version
  can update them and uninstall can delete them. The golden files make sure that nobody changes a
  template by accident.
- An existing directory must belong to the user, and the group and other users must not be able
  to write it.
- A temporary file that stays in the directory that the host loads can load as another plugin.
