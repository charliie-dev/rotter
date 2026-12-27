---
id: git-repository-git-never-run
tests:
  - repository_git_on_path_is_never_run_under_any_spelling
  - git_is_refused_when_the_work_tree_it_reports_holds_its_path_entry
  - excluded_roots_are_the_physical_cwd_and_the_topmost_git_ancestor
  - a_git_outside_the_repository_that_links_into_it_is_not_used
  - git_is_refused_when_the_work_tree_it_reports_holds_another_path_entry
behaviors: [extract-trusted-git]
covers:
  - src/git.rs::walk
  - src/git.rs::identity
  - src/git.rs::inside
  - src/git.rs::path_entries
  - src/git.rs::candidate
  - src/git.rs::Git::new
  - src/git.rs::Git::cli
  - src/git.rs::Git::outside
  - src/git.rs::toplevel
  - src/integration.rs::evaluate
---

# Rotter does not select a git from the repository of the working directory, and it stops if git reports a top level with that git.

## Contract

- Before rotter runs any git, it resolves the working directory to its real path. For `extract`,
  this is the directory of `-C`, or the working directory of the process. For a hook, this is the
  `cwd` field of the input.
- Rotter then goes up to find the topmost directory that has a `.git` entry. The entry can be a file
  or a directory.
- The excluded trees are the real working directory and this topmost directory. Each tree contains
  its root and all directories below it. If no `.git` entry exists, rotter excludes only the tree of
  the working directory. If the working directory does not exist, `extract`
  stops with an error (exit status 2) and a hook writes nothing.
- A PATH entry is in an excluded tree if it has the same file system identity (`st_dev`, `st_ino`)
  as the root of the tree. A PATH entry is also in that tree if a directory above the entry has
  this identity. So a symbolic link,
  a resolved path, and a letter-case variant on a file system that ignores case all point to the
  same directory.
- A PATH entry in an excluded tree is not a git candidate. A `git` outside that is a link to a file
  in an excluded tree is also not a candidate.
- Assume that PATH names the `bin` directory of the repository before all other directories that
  hold a git. PATH can name it with the given path, the resolved path, a path through a symbolic
  link, or a letter-case variant. The letter-case case runs only on a file system that ignores case.
  The `bin/git` in the repository does not run in these cases:
  - Rotter runs in a subdirectory of the repository.
  - Rotter runs in a working directory that rotter enters through a symbolic link.
  - Rotter runs in a directory outside the repository that is a symbolic link into the repository.
- In these cases, `hook claude-stop` and `hook grok-stop` still ask for a review. `extract
  --worktree` ends with exit status 0 and lists the changed files (it uses a later git on PATH).
- The top level of the repository that git reports can differ from the `.git` search result (for
  example because of `GIT_DIR`, `GIT_WORK_TREE` or `core.worktree`). If this top level contains the
  directory of the selected git or another PATH entry that rotter can use, rotter stops. The
  CLI ends with exit status 2, and stderr contains `refusing to run git: ` and `is inside the
  repository`.

## Why

- A repository can commit a native program with the name `git`. To run it is to run the code of the
  repository author.
- One directory has many spellings. A symbolic link or a case variant can bypass a string
  comparison, so rotter compares the file system identity.
- An entry that rotter cannot inspect also counts as a `.git` entry. So rotter does not trust a
  directory that it cannot read.
- Rotter takes the topmost `.git` and not the nearest, because the inner checkout of a nested
  repository is also content of the outer repository. `config-off-inside-repository` is different:
  it uses the top level that git reports.
- The top level that git reports can differ from the `.git` search result, so rotter checks again
  after it gets the top level.
- The positive control in the tests puts the same git outside the repository, and it does run. This
  proves that the location, and not the program, stops the run.
