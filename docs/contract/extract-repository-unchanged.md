---
id: extract-repository-unchanged
tests:
  - extraction_does_not_modify_the_repository
behaviors: [extract-read-only]
covers:
  - src/git.rs::Git::prepare
  - src/git.rs::copy_index
  - src/git.rs::extract_with
---

# In each diff mode, the extraction does not change the index, the git status, or the files in the working tree.

## Contract

- After an extraction with `--staged`, `--worktree`, or `--base HEAD` (the last two with
  `--include-untracked`), these are the same as before the extraction:
  - The bytes of `.git/index`.
  - The output of `git status --porcelain=v2`.
  - The content of the changed file.
  - The path and size of each file in the repository directory.
- The same is true if the stat data of a tracked file differs from the index. In the test, that
  file has new content and an old modification time. Such a file makes `git diff <tree>` try to
  write new stat data to the index.

## Why

- The hook runs automatically while the agent works. A change to the index or to the files
  disturbs what the user and the agent do.
- A rewrite of `.git/index` can race with a git command that runs at the same time. It can even
  lose the staged state.
