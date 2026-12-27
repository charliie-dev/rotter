---
id: git-embedded-bare-repo-never-used
tests:
  - embedded_bare_repository_is_never_used
behaviors: [extract-repo-commands]
covers:
  - src/git.rs::Git::prepare
  - src/git.rs::Git::new
  - src/integration.rs::evaluate
---

# Rotter does not use a bare repository in the working tree that git finds when it looks for a repository.

Git finds such a repository when it looks from the working directory, and no `--git-dir` and no
`GIT_DIR` names it.

## Contract

- Each git call, except `git version` and the calls of `parser install`, has `-c
  safe.bareRepository=explicit`. `git version` runs in `/` and reads no repository.
- When `extract --worktree -C vendor/evil.git` runs for a bare repository in the working tree, git
  does not use it. Rotter ends with exit status 2, and stderr contains the error of git, which
  contains `bare repository`.
- When `hook claude-stop` runs with that bare repository as `cwd`, git cannot give a top level. Then
  the hook gives no message, and stdout is empty.

## Why

- A repository can commit an embedded bare repository, and its `config` can set commands such as
  filters and hooks.
- If git finds and uses such a repository on its own, git reads a configuration that the repository
  author controls.
- Git accepts only a bare repository that the caller names, so in such a directory git fails at once
  and does not read the configuration.
