---
id: install-git-source-pinned-fetch
tests:
  - git_grammar_installs_from_its_pinned_commit
behaviors: [parser-install]
covers: [src/install.rs]
---

# `parser install` fetches a git grammar at its pinned revision with a depth-1 fetch.

## Contract

- Rotter fetches a git source with `git fetch -q --depth 1 -- <url> <revision>`, and this gets the
  pinned commit.
- After the checkout, `git rev-parse HEAD` must give the pinned revision. If it does not, the
  installation fails with `checked out <commit>, expected <revision>`, and rotter installs no
  library.
- The file name of the library starts with `<name>-<revision>-`. `install-library-keyed-by-inputs`
  defines the rest of the file name.

## Why

- The revision fixes the content of the grammar. A depth-1 fetch of that revision gets exactly that
  commit and no other history.
