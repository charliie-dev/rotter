---
id: git-hook-child-environment
tests:
  - the_hook_git_child_gets_only_the_allowlist
  - developer_dir_never_reaches_the_apple_git_stub
behaviors: [hook-git-environment]
covers:
  - src/git.rs
  - src/integration.rs
---

# Rotter gives the git of a hook only fixed environment variables, and the git of the CLI keeps the environment of the user.

## Contract

- Rotter starts the git of a hook (`claude-stop`, `grok-stop`) with its resolved real path, even if
  a PATH entry that is a symbolic link found it. The working directory is `/`.
- Rotter first clears the environment. `git version` gets only `PATH`, `HOME`, `LANG`, `LC_ALL` and
  `TMPDIR`. A call for the repository also gets `GIT_OPTIONAL_LOCKS`, `GIT_NO_LAZY_FETCH` and
  `ROTTER_EMPTY_VALUE`. Some calls for the repository also get `GIT_INDEX_FILE` or
  `GIT_CEILING_DIRECTORIES`. No call gets another variable.
- `LANG` and `LC_ALL` are `C`. `HOME` is the home directory of the sources of the hook. For claude
  and grok, this is the `HOME` of rotter (only if it is an absolute path).
- `PATH` has only usable absolute path entries (see `git-untrusted-candidates-skipped`) and no entry
  inside the analyzed repository. In the test, the `PATH` of rotter has a real directory `bin` of
  the repository, and the git of the hook does not get it.
- Rotter does not pass `LD_PRELOAD`, `DYLD_INSERT_LIBRARIES`, `DEVELOPER_DIR`, `SDKROOT`,
  `GIT_CONFIG_GLOBAL`, `GIT_EXEC_PATH` and `XDG_CONFIG_HOME` to git.
- On macOS, assume that PATH finds `/usr/bin/git`, the Apple stub that uses xcrun to select the real
  git. Assume also that `DEVELOPER_DIR` in the environment of rotter names a directory in the
  repository. The stub does not run the `git` or the `xcrun` in that directory. The test for this
  item runs only on macOS, and it skips itself if `/usr/bin/git` or `/usr/bin/xcrun` does not exist.
- `TMPDIR` is a private scratch directory `rotter-…` that rotter creates in the temporary root
  directory. Its mode is 0700 and the user owns it.
- The git of the CLI (`extract`) gets the environment of rotter. Rotter sets `TMPDIR` to the private
  scratch directory.

## Why

- A hook runs in a folder that the host does not yet trust. The host or the repository (for example
  a `.env` file that the host pi reads) can change the environment of rotter.
- Loader variables and `GIT_*` variables can make git load or run other programs.
- The Apple git stub selects the real git with `DEVELOPER_DIR`, so if rotter passes it, the stub
  runs a program from that directory.
- A fixed `LANG=C` makes the output format of git predictable.
- The working directory `/` makes sure that git does not look for a repository in the cwd of the
  child process. Each call names the directory with `-C`.
- A call of the CLI that names a directory with `-C` also gets `GIT_OPTIONAL_LOCKS`,
  `GIT_NO_LAZY_FETCH` and `ROTTER_EMPTY_VALUE`, and these replace the values of the user. No listed
  test asserts this.
- A user runs the CLI, and the kept environment does not break the git settings of that user.
- A private TMPDIR keeps the temporary files of git out of a shared directory.
- The test `developer_dir_never_reaches_the_apple_git_stub` compiles only on macOS, so `imp:run` of
  this Contract fails on Linux.
