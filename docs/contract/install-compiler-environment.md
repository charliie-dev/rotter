---
id: install-compiler-environment
tests:
  - compiler_environment_is_an_allowlist
behaviors: [parser-install]
covers:
  - src/install.rs::child_env
  - src/install.rs::Build::run
  - src/install.rs::Build::compile
  - src/install.rs::install_one
  - src/install.rs::Staging::drop
  - src/install.rs::prepare_cache
  - src/config.rs::absolute_var
  - src/config.rs::home
  - src/git.rs::ToolPath::names_repository
---

# `parser install` runs `cc` with only allowlisted environment variables and keeps all its output in a staging directory in the cache.

## Contract

- Each output file of `cc` is in the staging directory. This is also true for a grammar that has a
  `scanner.c`.
- `cc` runs with a staging directory under `<cache>/rotter/build/` as its working directory.
- The environment of `cc` contains only these variables (the test checks this with
  `DEVELOPER_DIR` set, and with `SDKROOT` and `MACOSX_DEPLOYMENT_TARGET` not set):
  - `PATH` (only the entries that rotter does not skip, see `install-tool-search-absolute-path`)
  - `LANG=C` and `LC_ALL=C`
  - `HOME` (only if it is an absolute path)
  - `TMPDIR`, `TMP`, `TEMP`, `TEMPDIR` and `CLANG_CRASH_DIAGNOSTICS_DIR` (each set to the staging
    directory)
  - `DEVELOPER_DIR` and `SDKROOT` (each only if it is an absolute path that is not in the current
    repository)
  - `MACOSX_DEPLOYMENT_TARGET` (only if it is set)
- If `DEVELOPER_DIR` is a relative path, rotter does not pass it to `cc`.
- Other variables do not reach `cc`, for example `DEPENDENCIES_OUTPUT`, `SUNPRO_DEPENDENCIES`,
  `GIT_DIR`, `CPATH` and `COMPILER_PATH`. The files that `DEPENDENCIES_OUTPUT` and
  `SUNPRO_DEPENDENCIES` name keep their content.
- After the installation is complete, rotter removes its staging directory.

## Why

- Variables such as `CPATH` and `COMPILER_PATH` can make `cc` use other headers or tools. The result
  is code that is different from the source.
- Variables such as `DEPENDENCIES_OUTPUT` can make `cc` write to any file. The allowlist does not
  give these variables to `cc`. It is not a file system sandbox: `cc` runs with the permissions of
  the user.
- `cc` resolves a relative `DEVELOPER_DIR` from the staging directory. That can point to a toolchain
  that nobody intended.
- The temporary files and the crash diagnostic files stay in the staging directory. Rotter removes
  them when the installation of the grammar ends.
- For a grammar with a `scanner.c`, rotter runs `cc` three times. Two compile runs write
  `obj/parser.o` and `obj/scanner.o`, and one link run writes `lib.tmp`.
