---
id: install-git-source-pinned-fetch
tests:
  - git_grammar_installs_from_its_pinned_commit
behaviors: [parser-install]
covers:
  - src/install.rs::Build::fetch
  - src/install.rs::install_one
  - src/grammar.rs::git_key
  - src/grammar.rs::library_file
---

# `parser install` fetches a git grammar at its pinned revision with a depth-1 fetch.

## Contract

- For a git source, rotter fetches only the pinned commit, with depth 1. In the arguments of
  `git fetch`, the URL and the revision come after `--`.
- After the checkout, `git rev-parse HEAD` must give the pinned revision. If it does not, the
  installation fails with `checked out <commit>, expected <revision>`, and rotter installs no
  library.
- The attributes in the repository of the grammar do not convert its files at the checkout. In the
  test, `.gitattributes` has `eol=crlf`, `ident` and `working-tree-encoding`, and each file keeps the
  bytes of the commit.
- The file name of the library starts with `<name>-<revision>-`. `parser-library-key`
  defines the rest of the file name.

## Why

- The revision fixes the content of the grammar. A depth-1 fetch of that revision gets exactly that
  commit and no other history. The command is `git fetch -q --depth 1 -- <url> <revision>`.
- After `--`, git cannot read the URL or the revision as an option.
