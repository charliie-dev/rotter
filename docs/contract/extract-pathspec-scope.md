---
id: extract-pathspec-scope
tests:
  - pathspecs_limit_every_mode_relative_to_the_working_directory
  - diff_relative_in_git_config_does_not_limit_the_report
  - a_report_path_is_a_pathspec_with_the_top_level_prefix
  - mcp_returns_the_note_about_pathspecs_that_match_nothing
  - a_pathspec_that_only_excludes_is_known_by_its_magic
behaviors: [extract-pathspec]
covers:
  - src/git.rs::extract_with
  - src/git.rs::args_with
  - src/git.rs::excludes
  - src/git.rs::diff_args
  - src/git.rs::Run::changed
  - src/git.rs::Run::nothing_tracked
  - src/git.rs::Git::prepare
  - src/main.rs::parse_args
  - src/main.rs::extract_parsed
  - src/main.rs::mcp_extract
  - src/mcp.rs::call_tool
  - src/main.rs::extract_command
---

# A pathspec limits the extraction in each mode, and rotter reads it relative to the start directory.

## Contract

- If the user gives a pathspec, only the paths that match it appear in `files`. This applies to
  `--worktree`, `--staged`, `--base` and `--full`.
- The start directory is the `dir` argument of `extract` in the library API. For the CLI, it is the
  `-C <dir>` value, or else the current directory.
- The pathspec is relative to the directory where the extraction runs. In the subdirectory `b/`,
  `two.go` gives only `b/two.go`, and `.` gives only the files in that subdirectory.
- If there is no pathspec, the range is the whole repository, also when the extraction runs in a
  subdirectory. `diff.relative = true` in the git configuration of the user does not change this.
- Paths in the report are always relative to the repository top level (for example `b/two.go`),
  whatever the directory of the run. `:(top,literal)<path>` is the pathspec for such a path, from
  each directory.
- If the pathspecs match no tracked file and no untracked file, the CLI writes a note on stderr that
  contains `the pathspecs match no file`. `rotter mcp` gives the note with the tool result. The exit
  status and the report do not change.
- If a pathspec matches a file, but the file did not change, there is no note. A file that git
  ignores does not count as a match. There is also no note if each pathspec only excludes files
  (`:!`, `:^` or `:(exclude)`).
- `GIT_LITERAL_PATHSPECS` in the environment of the user has no effect.

## Why

- A path of the report without `:(top)` matches nothing in a subdirectory. The report is then empty
  and complete, and looks like a review without a finding. The note shows the difference.
- `:/<path>` is not safe for each path. Git reads a character such as `_` or `^` after `:/` as more
  options of the pathspec. Without `literal`, git also reads `[` and `*` in the path as a pattern.
- In a big repository, a pathspec makes the report smaller. The CLI also gives this advice when
  the output is too big.
- Rotter must read a pathspec the same way as `git diff -- <path>` in the same directory. Then the
  result is not a surprise.
