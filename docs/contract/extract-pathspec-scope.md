---
id: extract-pathspec-scope
tests:
  - pathspecs_limit_every_mode_relative_to_the_working_directory
behaviors: [extract-pathspec]
covers: [src/git.rs]
---

# A pathspec limits the extraction in `--worktree` and `--full` modes, and rotter reads it relative to the start directory.

## Contract

- If the user gives a pathspec, only the paths that match it appear in `files`. This applies to
  `--worktree` and `--full`.
- The start directory is the `dir` argument of `extract` in the library.
- The pathspec is relative to the directory where the extraction runs. In the subdirectory `b/`,
  `two.go` gives only `b/two.go`, and `.` gives only the files in that subdirectory.
- If there is no pathspec, the range is the whole repository, also when the extraction runs in a
  subdirectory.
- Paths in the report are always relative to the repository top level (for example `b/two.go`),
  whatever the directory of the run.

## Why

- For the CLI, the start directory is the `-C <dir>` value, or else the current directory. The test of
  this Contract calls the library and does not assert this.
- In a big repository, a pathspec makes the report smaller. The CLI also gives this advice when
  the output is too big.
- Rotter must read a pathspec the same way as `git diff -- <path>` in the same directory. Then the
  result is not a surprise.
