---
id: git-one-git-directory
tests:
  - two_git_directories_for_one_extraction_are_refused
  - usual_layouts_have_one_git_directory
  - the_configuration_of_both_directories_is_reset
  - the_partial_clone_check_reads_both_directories
  - a_repository_named_by_the_environment_does_not_reach_the_diff_of_two_files
behaviors: [extract-repo-commands]
covers:
  - src/git.rs::one_git_dir
  - src/git.rs::git_dir
  - src/git.rs::extract_with
  - src/git.rs::Git::prepare
  - src/git.rs::diff_in
  - src/integration.rs::evaluate
---

# Rotter extracts only if the start directory and the top level that git reports use the same git directory.

## Contract

- The start directory is one of these directories:
  - the directory of `-C`
  - without `-C`, the working directory of the process
  - in a hook, the `cwd` of the hook input
  - in MCP, `directory` of the call, or the working directory of the server
- Rotter asks git for the git directory (`--absolute-git-dir`) of the start directory and of the
  top level.
  - If git finds none for the start directory, the CLI stops with the error of git, and the hook is
    silent.
  - If git finds none for the top level, rotter stops with the error of git.
- If the two are different, rotter stops before it reads an object or a file of the working tree.
  `extract` ends with exit status 2 in each mode, prints nothing on stdout, and stderr contains
  `two git directories`. The hook asks for no review, and its note contains the same text.
- Rotter reads the `filter` and `hook` keys of the configuration in the start directory and in the
  top level. Each later git call in these two directories gets the resets for the keys of both. With
  git before 2.45.1, the check for a partial clone also reads both.
- The call that compares the two versions of a file (`git diff --no-index`) uses no repository.
  `GIT_DIR`, `GIT_WORK_TREE` and `GIT_COMMON_DIR` of the user do not reach it.
- These layouts have one git directory, and rotter extracts from them:
  - an ordinary repository, also from a subdirectory
  - a linked worktree
  - a submodule
  - a repository with a separate git directory (`git init --separate-git-dir`)

## Why

- Some git calls of an extraction run in the start directory, and some run in the top level.
- An extraction reads one repository. One comparison before the first read makes sure of that.
- Git can include a configuration file on a condition that depends on the directory. Thus the two
  directories can have different keys with the same git directory.
