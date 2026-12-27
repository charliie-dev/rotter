---
id: install-local-inputs-checked
tests:
  - unsafe_local_inputs_are_refused_before_cc_runs
  - grammar_sources_are_regular_files_in_real_directories
behaviors: [parser-install]
covers:
  - src/install.rs::check_sources
  - src/install.rs::install_one
  - src/grammar.rs::read_inputs
  - src/grammar.rs::read_input
  - src/grammar.rs::trusted_input
  - src/config.rs::lstat
  - src/config.rs::safe_dir
  - src/grammar.rs::OPEN_FLAGS
---

# `parser install` checks the sources of a grammar before it runs `cc`, and does not install an unsafe or unsupported source.

## Contract

- The installation fails with exit status 2 in these cases. `cc` does not run at all and `parsers/`
  has no new file.
  - The `parser.c` of a local source is writable by the group.
  - The `tree_sitter/` directory is writable by the group.
  - `parser.c` is a symbolic link.
  - The directory has a `scanner.cc`.
- Rotter runs `cc` only if no source has one of these faults: a file that the group can write, a
  symbolic link, or a `scanner.cc`.
- Before `cc` runs, rotter also examines the directory that it compiles. This is the checkout of a
  git grammar, or the copy of a local grammar in the staging directory. In that directory:
  - The compile inputs are these files. All of them must be regular files:
    - `parser.c` (necessary)
    - `scanner.c` (if it exists)
    - the `*.h` files in `tree_sitter/`
  - If a `.h` file in `tree_sitter/` is not a regular file, rotter reports `… is not a regular
    file`. Other subdirectories in `tree_sitter/` are not headers, and rotter ignores them.
  - If `tree_sitter` itself is a symbolic link, rotter reports `… is not a directory`.
  - If the source path is a file, rotter reports the real error (`Not a directory`). It does not
    report that `parser.c` is missing.

## Why

- `cc` compiles and links these files, and the library that it makes runs in the rotter process. If
  another user can write a source or replace it through a symbolic link, that user decides which
  code runs.
- Rotter checks before it runs `cc`. An unsafe input never reaches the compiler.
- A C++ scanner is not supported, because it must have a different toolchain. An early error is
  clearer than a failure in the middle of a compile.
- The error message gives the real cause. The user then knows what to repair.
