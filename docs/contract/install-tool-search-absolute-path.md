---
id: install-tool-search-absolute-path
tests:
  - a_tool_on_path_that_is_not_executable_is_skipped
behaviors: [parser-install]
covers: [src/install.rs]
---

# `parser install` looks for `cc` and `git` only in the absolute entries of PATH, and skips a file that is not executable.

## Contract

- To find `cc`, rotter skips a file with the same name that has no execute permission.

## Why

- Rotter skips a file that is not executable. A broken `cc` at the start of PATH then does not stop
  the installation.
- No test guards this yet. To find `cc` and `git`, rotter looks only at the absolute entries of
  PATH.
- No test guards this yet. Rotter skips a `git` file that has no execute permission in the same way.
