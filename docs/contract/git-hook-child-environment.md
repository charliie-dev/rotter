---
id: git-hook-child-environment
tests:
  - the_hook_git_child_gets_only_the_allowlist
behaviors: [hook-git-environment]
covers:
  - src/git.rs::Git::command
  - src/git.rs::Git::prepare
  - src/git.rs::Git::new
  - src/git.rs::Git::cli
  - src/git.rs::path_entries
  - src/git.rs::candidate
  - src/git.rs::Scratch::new
  - src/git.rs::private_dir
  - src/integration.rs::evaluate
  - src/config.rs::absolute_var
  - src/config.rs::Sources::from_env
  - src/config.rs::Sources::for_host
  - src/git.rs::select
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
- `TMPDIR` is a private scratch directory `rotter-…` that rotter creates in the temporary root
  directory. Its mode is 0700 and the user owns it.
- The git of the CLI (`extract`) gets the environment of rotter. Rotter sets `TMPDIR` to the private
  scratch directory.

## Why

- A hook runs in a folder that the host does not yet trust. The host or the repository (for example
  a `.env` file that the host pi reads) can change the environment of rotter.
- Loader variables and `GIT_*` variables can make git load or run other programs.
- A fixed `LANG=C` makes the output format of git predictable.
- The working directory `/` makes sure that git does not look for a repository in the cwd of the
  child process. Each call names the directory with `-C`.
- A user runs the CLI, and the kept environment does not break the git settings of that user.
- A private TMPDIR keeps the temporary files of git out of a shared directory.
- On macOS, `git-hook-apple-stub-stays-outside` has the example of `DEVELOPER_DIR`.

## Not guarded

- A call of the CLI that names a directory with `-C` also gets `GIT_OPTIONAL_LOCKS`,
  `GIT_NO_LAZY_FETCH` and `ROTTER_EMPTY_VALUE`. These replace the values of the user.
