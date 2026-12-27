---
id: install-git-tree-no-links
tests:
  - tree_with_symlink_or_submodule_is_refused
  - a_git_grammar_tree_with_a_symlink_is_refused_before_the_checkout
behaviors: [parser-install]
covers:
  - src/install.rs::check_tree
  - src/install.rs::Build::fetch
  - src/install.rs::Staging::drop
---

# `parser install` does not install a git grammar tree that contains a symbolic link or a submodule.

## Contract

- Rotter reads the whole tree of the fetched commit, and not only the `location` directory. If the
  tree has a symbolic link or a submodule, rotter gives an error that names the path.
- If the tree has a symbolic link (mode `120000`), rotter reports `refusing to install: the grammar
  tree contains a symbolic link at <path>`.
- If the tree has a submodule (mode `160000`), rotter reports an error that contains `submodule`.
- `parser install` of a git grammar whose tree has a symbolic link stops with exit status 2 and
  the error `refusing to install`. Rotter runs no `checkout`, and it installs no library. It leaves
  no staging directory.
- Rotter stops with an error only for these two modes. If the tree has no entry with mode `120000`
  or `160000`, rotter continues to the checkout.

## Why

- A symbolic link in the tree can point to a file outside the checkout, for example `/etc/passwd`.
  Rotter then compiles or reads that file as source code.
- A submodule brings in another source that is not in the pinned commit.
- `fetch` calls `check_tree` with the output of `git ls-tree -r -z FETCH_HEAD` before the checkout.
  The test of `parser install` uses a `git` wrapper on `PATH` that changes the `https` URL to a
  local `file` URL.
- The setting `core.symlinks=false` already checks out a link as a plain file. The tree check goes
  further: rotter does not accept the tree, and no source in it comes from a link.
