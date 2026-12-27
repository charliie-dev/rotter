---
id: git-filter-drivers-never-run
tests:
  - filter_drivers_never_run
  - failing_filter_listing_refuses_extraction
  - guard_args_reset_exact_filter_and_hook_names
behaviors: [extract-repo-commands]
covers:
  - src/git.rs::guard_args
  - src/git.rs::config_keys
  - src/git.rs::Git::prepare
  - src/git.rs::extract_with
  - src/git.rs::before_commit
  - src/git.rs::empty_tree
  - src/git.rs::drop_stat_only
  - src/git.rs::Run::changed
  - src/git.rs::Run::nothing_tracked
  - src/git.rs::Run::read
  - src/git.rs::Run::blob_id
  - src/integration.rs::evaluate
---

# Rotter does not run the filter drivers of a repository and stops the extraction if it cannot list them.

## Contract

- Before rotter reads any object, it lists the configuration keys that git reads in that repository
  (this includes the global and system configuration files of git). It uses `git config --null
  --name-only --get-regexp '^(filter|hook)\.'`.
- For each key `filter.<name>.<var>`, the name is the text between `filter.` and the last `.`.
  Rotter keeps `=`, `.`, letter case and the empty string in the name as they are. Rotter makes the
  four clearing arguments one time for each different name.
- For each name, each later git call in that repository has
  `--config-env=filter.<name>.<clean|smudge|process|required>=ROTTER_EMPTY_VALUE`.
  `ROTTER_EMPTY_VALUE` is an empty string, so the driver is cleared.
- A key without a middle part (for example `filter.clean`) does not make a clearing argument.
- A key `hook.<name>.event` makes one `--config-env=hook.<name>.event=ROTTER_EMPTY_VALUE`, even if
  the listing shows the key two times.
- If a listed key is not UTF-8, rotter makes no clearing arguments, and it gives an error.
- If the listing itself fails (the exit status is not 0 or 1), the CLI ends with exit status 2 and
  stderr contains `refusing to read`.
- The Claude hook gives a `systemMessage` that contains `refusing to read`. It does not print
  `decision`. It does not repeat this message at the next Stop of the session (see
  `hook-notices-once-per-session`).
- The Grok hook prints nothing on stdout and writes the same text to stderr at each Stop.
- A driver that is set with `clean` or `process` does not run in `hook claude-stop`, `hook
  grok-stop`, `extract --worktree` and `extract --base HEAD`. The section can be `filter "x"`,
  `filter "x=y"`, `filter "a.b"`, `FILTER "X"` or `filter ""`, and `.git/info/attributes` applies
  the driver to `*.rs`.
- In these cases, the report still lists the changed file of the repository (`a.rs` in the test
  fixture). Each fixture also has a staged rename whose new file has different content (`-M` must
  read the working tree).

## Why

- A hook runs in a folder that the host does not yet trust. A filter driver that the repository
  configures is an arbitrary command that the repository author chose.
- Git calls a driver according to `.gitattributes`. It does this when it reads the working tree or
  compares content.
- So each call must have the clearing arguments, and not only the diff.
- Rotter keeps `=`, `.` and letter case in the names because git matches these names as they are.
- A changed name does not clear the real driver.
- If rotter cannot list the names, it does not know what to clear. A read of the repository can then
  run a driver, so rotter must stop.
- The positive control in the tests uses plain git on the same fixture, and plain git does start the
  driver. This proves that the fixture really runs a command.
