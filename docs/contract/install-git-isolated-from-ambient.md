---
id: install-git-isolated-from-ambient
tests:
  - git_ignores_ambient_repositories_and_config
  - outside_or_missing_common_dir_stops_before_fetch_or_config
  - common_dir_outside_staging_or_missing_is_refused
behaviors: [parser-install]
covers:
  - src/install.rs::GIT_FLAGS
  - src/install.rs::GIT_NETWORK_VARS
  - src/install.rs::child_env
  - src/install.rs::Build::run
  - src/install.rs::Build::git
  - src/install.rs::Build::fetch
  - src/install.rs::check_git_dirs
  - src/install.rs::Staging::drop
  - src/install.rs::Build::src
  - src/config.rs::absolute_var
  - src/config.rs::home
  - src/git.rs::ToolPath::names_repository
---

# `parser install` fetches a git grammar only in a new repository in the staging directory and ignores the ambient repositories and git configuration.

## Contract

- These ambient settings do not change the installation: `GIT_DIR`, `GIT_COMMON_DIR`,
  `GIT_CONFIG_PARAMETERS` and `init.templateDir` in `~/.gitconfig`. The repositories that they name
  keep their content.
- Each git command is `git -C <cache>/rotter/build/<staging>/src …`. Each command has these `-c`
  options:
  - `core.symlinks=false`
  - `core.hooksPath=/dev/null`
  - `protocol.allow=never`
  - `protocol.https.allow=always`
  - `submodule.recurse=false`
  - `core.fsmonitor=false`
  - `credential.helper=`
  - `core.attributesFile=/dev/null`
- The environment of git contains only these variables (the test checks this with `DEVELOPER_DIR`
  and `HTTPS_PROXY` set, and with `SDKROOT` not set):
  - `PATH`, `HOME`, `LANG`, `LC_ALL`, `TMPDIR`, `TMP`, `TEMP`, `TEMPDIR`
  - `DEVELOPER_DIR` and `SDKROOT` (each only if it is an absolute path that is not in the current
    repository)
  - `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_CONFIG_NOSYSTEM=1`, `GIT_TERMINAL_PROMPT=0` and
    `GIT_LFS_SKIP_SMUDGE=1`
  - if they are set: `HTTPS_PROXY`, `HTTP_PROXY`, `NO_PROXY`, `ALL_PROXY`, the same four names in
    lowercase, `SSL_CERT_FILE`, `SSL_CERT_DIR`, `NIX_SSL_CERT_FILE`, `GIT_SSL_CAINFO` and
    `GIT_SSL_CAPATH`
- Rotter makes the repository with an empty template. The common directory of this repository is its
  own `.git`. Rotter runs no `config` and no `fetch` before it knows that the repository is in the
  staging directory.
- Rotter resolves the results of `rev-parse --git-common-dir` and `--git-dir` to real paths. The
  real paths must be in the staging directory. The staging path can contain a symbolic link.
- Rotter reports `refusing to install` and exits with status 2 in these cases:
  - A result is outside the staging directory (the message contains `outside the staging`).
  - A result points to a location that does not exist (the message contains `cannot be resolved`, or
    git itself stops with an error).
  - Rotter cannot resolve the staging directory (the message contains `staging directory`).
- In these cases rotter does not run `config` or `fetch`, and `build/` has nothing left.

## Why

- An environment variable or a global setting can make `git init` and `git config` write into
  another repository of the user. It can also run a hook or a credential helper during the fetch.
- The fixed `-c` options make git not follow a symbolic link, not run a hook and use https only. The
  fetched content is the commit and nothing else.
- Rotter finds the location of the repository before it writes a setting or uses the network. If the
  environment misleads git, the command stops at a harmless read-only check. The first three
  commands are `init` and two `rev-parse` commands.
- These git calls have their own list of options and variables. The rules of the `git-*` Contracts
  for each git call do not apply to them.
