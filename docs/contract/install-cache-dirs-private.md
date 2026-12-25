---
id: install-cache-dirs-private
tests:
  - a_private_directory_is_created_only_below_an_existing_one
behaviors: [parser-install]
covers: [src/install.rs]
---

# `parser install` creates each missing cache directory with mode 0700, one level at a time, only below a directory that exists and is trusted.

## Contract

- If the parent of the directory does not exist, the helper `ensure_private_dir` reports
  `cannot create …`.

## Why

- Rotter loads a library from the cache and runs it in the process. Only the user can write each
  directory level.
- Rotter creates the directories one level at a time. At each level it can check the owner and the
  permissions, and it does not create the cache under a directory that another user controls.
- The deepest parent directory that exists must pass the trust check.
- The helper makes one directory with mode 0700, and it does not make a missing parent. The test of
  `extract-uses-installed-library` asserts the mode 0700 of the levels that it makes.
- `parser install` first makes the cache base and `rotter`, so the helper never meets a missing
  parent in this command.
- The test of `extract-uses-installed-library` asserts the rest. For a new cache base, `parser
  install` succeeds if the umask is `002` and `TMPDIR` is not writable. The five directory levels
  have mode `0700`.
