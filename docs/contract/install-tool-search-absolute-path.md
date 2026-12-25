---
id: install-tool-search-absolute-path
tests:
  - a_tool_on_path_that_is_not_executable_is_skipped
  - a_git_on_a_relative_path_entry_or_without_execute_permission_is_not_used
behaviors: [parser-install]
covers: [src/install.rs]
---

# `parser install` looks for `cc` and `git` only in the absolute entries of PATH, and skips a file that is not executable.

## Contract

- To find `cc`, rotter skips a file with the same name that has no execute permission.
- To find `cc` and `git`, rotter looks only at the absolute entries of PATH. In the test, a relative
  entry has a `cc` or a `git` that fails, and rotter does not use it.
- Rotter skips a `git` file that has no execute permission in the same way. If no usable `git`
  exists, the error says `cannot find git on the absolute entries of PATH`.

## Why

- Rotter skips a file that is not executable. A broken `cc` at the start of PATH then does not stop
  the installation.
- A relative entry changes with the current directory. The content of a repository can then choose
  the program that rotter runs.
