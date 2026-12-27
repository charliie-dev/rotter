---
id: integration-replace-only-unchanged
tests:
  - a_file_changed_after_reading_is_not_replaced
  - a_file_changed_after_reading_is_not_removed
  - temporary_names_match_no_host_load_glob
behaviors: [integration-install, integration-uninstall]
covers:
  - src/integration.rs::temporary_path
  - src/integration.rs::replace_file
  - src/integration.rs::unchanged
  - src/integration.rs::remove_unchanged
  - src/integration.rs::write_merged
  - src/integration.rs::install_owned
  - src/integration.rs::install_shim
  - src/integration.rs::uninstall_owned
  - src/integration.rs::uninstall_shim
---

# Rotter replaces a host file through a temporary file and does not replace or delete the file if it changed after the read.

## Contract

- When rotter writes a host file (`settings.json`, `hooks.json`, `hooks/rotter.json` or a shim), it
  first writes `<file name>.rotter-tmp` in the same directory. Then it renames that file to the
  target file.
- The name of the temporary file always ends with `.rotter-tmp`. It does not end with an extension
  that a host loads (`.ts`, `.js`, `.mjs`, `.tsx`, `.json`).
- Before the rename, rotter reads the target file again. In these cases rotter does not write. It
  deletes the temporary file and reports an error that contains `changed while rotter`. The target
  file stays as it was.
  - The content is different from the bytes that rotter read before.
  - A file that did not exist before now exists.
- If the content did not change, rotter replaces the file. After the replacement the target file has
  the new content.
- Before rotter deletes a host file, it also reads the file again. If the content is different from
  the bytes that showed that the file is its own, rotter does not delete the file. It reports an
  error that contains `changed while rotter`.
- If the file that rotter must delete is not there any more, rotter reports an error. It does not
  say that it deleted the file.

## Why

- The write goes to a temporary file and then a rename. If the write fails in the middle, there is
  no truncated configuration file.
- A host loads the files in a directory by extension. The name of the temporary file does not match.
  Because of this, the host does not run a leftover temporary file as an extension, a plugin or a
  hook configuration.
- If the user or the host changes the file while rotter runs, rotter does not write or delete. The
  change of the other side is then not overwritten.
- Rotter deletes only a file that still has the content of rotter. It then does not delete a file
  that another party just put there.
- A change between the second read and the rename (or the deletion) is still lost. The time window
  is small.
- The read before a deletion applies to the `hooks/rotter.json` of Grok and Copilot and to a shim.
  It does not apply to the `.rotter-bak` backup, which rotter writes directly and not through a
  temporary file.
- If rotter cannot read the target file again, it treats the file as changed.
