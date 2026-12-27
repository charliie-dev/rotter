---
id: git-hook-apple-stub-stays-outside
tests:
  - developer_dir_never_reaches_the_apple_git_stub
behaviors: [hook-git-environment]
covers:
  - src/git.rs::Git::command
---

# On macOS, the Apple git stub that a hook starts does not run a program from a `DEVELOPER_DIR` in the repository.

## Contract

- On macOS, assume that PATH finds `/usr/bin/git`, the Apple stub that uses xcrun to select the real
  git. Assume also that `DEVELOPER_DIR` in the environment of rotter names a directory in the
  repository. The stub does not run the `git` or the `xcrun` in that directory. The test skips
  itself if `/usr/bin/git` or `/usr/bin/xcrun` does not exist.

## Why

- The Apple git stub selects the real git with `DEVELOPER_DIR`, so if rotter passes it, the stub
  runs a program from that directory.
- The test compiles only on macOS, so this Contract has no `covers`: on other platforms, the test
  cannot run. Thus no hook reminds you of this Contract when you edit `src/git.rs`.
