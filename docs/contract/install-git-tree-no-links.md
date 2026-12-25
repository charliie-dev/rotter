---
id: install-git-tree-no-links
tests:
  - tree_with_symlink_or_submodule_is_refused
behaviors: [parser-install]
covers: [src/install.rs]
---

# `parser install` does not install a git grammar tree that contains a symbolic link or a submodule.

## Contract

- `check_tree` reads `git ls-tree -r -z FETCH_HEAD`. If the tree has a symbolic link or a submodule,
  it gives an error that names the path.
- If the tree has a symbolic link (mode `120000`), rotter reports `refusing to install: the grammar
  tree contains a symbolic link at <path>`.
- If the tree has a submodule (mode `160000`), rotter reports an error that contains `submodule`.
- Rotter stops with an error only for these two modes. If the tree has no entry with mode `120000`
  or `160000`, rotter continues to the checkout.

## Why

- A symbolic link in the tree can point to a file outside the checkout, for example `/etc/passwd`.
  Rotter then compiles or reads that file as source code.
- A submodule brings in another source that is not in the pinned commit.
- `fetch` calls `check_tree` before the checkout. The check reads the whole tree of `FETCH_HEAD`,
  and not only the `location` directory.
- The setting `core.symlinks=false` already checks out a link as a plain file. The tree check goes
  further: rotter does not accept the tree, and no source in it comes from a link.
