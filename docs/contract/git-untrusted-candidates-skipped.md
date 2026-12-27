---
id: git-untrusted-candidates-skipped
tests:
  - untrusted_or_misnamed_candidates_are_skipped
  - script_dispatchers_are_skipped_before_any_probe
  - native_magic_is_checked_per_os_with_fat_header_sanity
  - unusable_git_candidates_are_skipped_and_the_search_continues
  - untrusted_path_entries_before_the_chosen_git_are_named
  - relative_path_git_is_never_run
behaviors: [extract-trusted-git]
covers:
  - src/git.rs::candidate
  - src/git.rs::path_entries
  - src/git.rs::select
  - src/git.rs::native
  - src/git.rs::macos_native
  - src/git.rs::linux_native
  - src/git.rs::Git::new
  - src/git.rs::Git::summary
  - src/config.rs::trusted_file_entered
  - src/config.rs::safe_dir
  - src/config.rs::trusted_file
  - src/grammar.rs::trusted_input
  - src/integration.rs::evaluate
  - src/config.rs::resolve_trusted_entered
---

# Rotter uses only the first trusted native executable named git on PATH, and it skips the other candidates and says why.

## Contract

- Rotter looks only at the absolute path entries in PATH. It skips a relative entry. If there is no
  PATH, this is an error.
- The Stop hook never runs a `git` that comes from a relative PATH entry. For example, the hook runs
  in the root of a repository that has an executable `git` script, and the first entry of PATH is
  `.`. The hook does not run that script. It uses the trusted native `git` from PATH and still asks
  for a review.
- Rotter does not accept a PATH entry if a level of it does not pass the rules of the Contract
  `config-trusted-path` (for example a directory that the group can write, mode 0775). An entry that
  rotter does not accept is not in the PATH of the git child process.
- A PATH entry is usable only if all of these are true:
  - It is absolute.
  - Each level of it passes the trust check.
  - It is a directory.
  - It is not in an excluded tree (see `git-repository-git-never-run`).
  - Its resolved path does not contain `:`. In the test, the entry is a link to a directory with `:`
    in its name.

  A usable git is the first candidate on a usable PATH entry that passes all checks of this
  Contract.
- The resolved file name of a candidate `<entry>/git` must be `git`. Rotter skips a candidate that
  links to a program with another name (for example a shim of a version manager) with `not named
  git`.
- A candidate must be a regular executable file that the user or root owns and that other users
  cannot write. The first bytes of the file (the magic) must show a native executable of this
  operating system:
  - On macOS, the magic is one of the four Mach-O magic values, or a universal binary with
    `nfat_arch` from 1 to 20. A Java class file and an incomplete header do not count.
  - On a system other than macOS, the magic is `\x7fELF`.
- Rotter does not run a candidate that it skips.
- Rotter skips a candidate in these cases:
  - a script
  - a file that is too short for its magic (4 bytes, or 8 for a universal binary)
  - a file that rotter cannot read (for example 0311)
  - a file that is not executable (0644)
  - a file that the group can write (0775)

  The PATH entry of a skipped candidate stays in the PATH of the git child process.
- Rotter does not run a candidate to classify it. It does not run a script dispatcher (for example a
  `#!/usr/bin/env bash` script that hands over to a program in the repository according to
  `.tool-versions`). The message contains `not a native executable`.
- After a skip, rotter continues the search and uses the first usable git. `hook claude-stop` and
  `hook grok-stop` still ask for a review, and `extract --worktree` ends with exit status 0.
- If no usable git exists, the CLI ends with exit status 2, and the error lists the path and the
  reason of each skipped candidate. The stdout of both hooks is empty.
- Rotter records each untrusted PATH entry that it skipped and that comes before the selected git
  (the message contains `writable by other users`). Rotter does not record an entry that comes after
  the selected git. If the entry is a symbolic link, the message gives the entry and its target.

## Why

- A `git` in a directory that the group can write can be replaced by another user. To run it is to
  run the program of someone else as the user.
- Other people control the content of the repository, and the working directory of the hook can be
  that repository. To run a `git` from a relative PATH entry is thus to run any program.
- A shim of a version manager selects git again according to the working directory. A repository can
  use this to replace git with its own program. So rotter does not use a script or a link to a
  program with another name. A native dispatcher with the name `git` still passes.
- To run a candidate for classification already breaks the rule not to run an untrusted program, so
  rotter reads only the magic.
- A Java class file and a universal binary have the same `ca fe ba be`, so rotter must also look at
  `nfat_arch` to tell them apart.
- Rotter lists the skipped entries so that the user knows why it does not use the first git on PATH
  (for example `/opt/homebrew/bin` of Homebrew, which the group can write by default).
- A PATH cannot hold an entry with a colon. With such an entry, the git of a hook gets no PATH.
