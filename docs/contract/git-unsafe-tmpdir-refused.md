---
id: git-unsafe-tmpdir-refused
tests:
  - unsafe_or_colon_temp_roots_are_refused
  - without_tmpdir_the_scratch_directory_is_in_the_default_root
  - unsafe_temp_root_is_refused_before_any_write
behaviors: [extract-tmpdir, hook-failure-notice]
covers:
  - src/git.rs::temp_root
  - src/git.rs::Scratch::new
  - src/config.rs::safe_dir
  - src/config.rs::resolve_trusted_entered
  - src/config.rs::Sources::from_env
  - src/config.rs::resolve_trusted
  - src/integration.rs::evaluate
---

# Rotter does not accept an unsafe TMPDIR or a TMPDIR that contains `:`, and it checks before it creates any temporary file.

## Contract

- Before rotter creates the scratch directory, it resolves the symbolic links of the temporary root
  directory one level at a time. The temporary root directory is the directory that `TMPDIR` names.
  Rotter checks each level with the rules of the Contract `config-trusted-path`.
- If a level does not pass these rules (for example a directory of the user with mode 0770), rotter
  does not accept the temporary root directory. The error contains `TMPDIR` and `refused`.
- These rules accept a directory that root owns and that has the sticky bit, also if other users can
  write it (for example `/tmp` with mode 1777).
- If the resolved path contains `:`, rotter does not accept it, and the error contains `TMPDIR` and
  `':'`. Rotter also does not accept a path that has no `:` itself but whose symbolic link target
  contains `:`.
- If the directory passes the check, rotter uses its resolved path. The test shows this only on
  macOS, because the default directory there is behind a symbolic link.
- If rotter does not accept the directory, `rotter extract` stops with exit status 2 and prints the
  error on stderr. If the directory is not safe, rotter creates no file in it. A file in the parent
  directory and `.git/index` do not change.
- If the directory is not safe, `rotter hook claude-stop` ends with exit status 0 and does not print
  `decision`. It shows a note in a `systemMessage` that mentions `TMPDIR`. It does not repeat the
  note when it runs again in the same session. In a new session, it shows the note again.
- If `TMPDIR` is not set, the temporary root directory is the default of the platform. In the test,
  it is `/tmp`, or on macOS the user temporary directory. The scratch directory of rotter is in it.

## Why

- For an injectable host, the temporary root directory is `/tmp`. The test
  `injectable_sources_ignore_the_environment` of `config-injectable-sources` asserts this.
- Assume that other users can write a temporary directory, and that it is not a sticky directory of
  root. Then another person can put a file or a symbolic link there first. That changes the index
  copy or the diff input that rotter gives to git.
- Rotter puts the temporary root directory in `GIT_CEILING_DIRECTORIES`. This variable uses `:` as
  the separator, so it cannot express a path that contains `:`. Without this variable,
  `git diff --no-index` can look upward and find another repository.
- Rotter looks at the resolved path because git and the file system finally use the target of the
  symbolic link.
- The hook must not block the turn of the agent, but the user must know that the extraction did not
  run. The same note in each turn of one session is only noise.
