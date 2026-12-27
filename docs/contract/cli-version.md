---
id: cli-version
tests:
  - version_needs_no_repository_git_or_valid_configuration
  - version_is_a_flag_only_when_it_is_alone
  - version_with_a_closed_stdout_exits_0
behaviors: [version-print]
covers:
  - src/main.rs::VERSION
  - src/main.rs::USAGE
  - src/main.rs::flag_positions
  - src/main.rs::parse_args
  - src/main.rs::output_flags
  - src/main.rs::emit
  - src/main.rs::main
  - src/main.rs::extract_command
  - src/git.rs::report_json
---

# `rotter --version` prints the name and the version of the binary in one line on stdout.

## Contract

- `rotter --version` prints `rotter <version>` and a line feed on stdout. stderr is empty, and the
  exit status is 0.
- `<version>` is the `version` of `Cargo.toml` at the build, for example `0.1.0`.
- If the reader closed stdout before the write, the exit status is 0 and stderr is empty.
- Rotter prints this line only when `--version` is the only argument. For
  `rotter --version --pretty` and `rotter extract --version`, stdout is empty and the exit status
  is 2.
- `rotter --version --help` prints the usage, and the exit status is 0.
- In `extract`, `--version` after `--` is a pathspec. For `rotter extract --full -- --version`, the
  `pathspec` array of the report has only `--version`.
- `rotter --version` prints the same line, stderr is empty and the exit status is 0 in each of these
  conditions:
  - The working directory is not in a repository.
  - `PATH` has no `git`.
  - The configuration file is not valid.
- The usage shows `rotter --version`. The sentence of the usage that starts with
  `Every command but` also names `--version`.

## Why

- A user must know which version is installed, to report a bug or to compare it with a release.
- One line with the name and the version is the usual form, so a script can read it.
- The release workflow makes sure that the tag is `v` and then the version in `Cargo.toml`, for
  example `v0.1.0`. Thus the line of a release binary gives its release. A build of another commit
  prints the same line until the version in `Cargo.toml` changes.
- The commit is not in the line. A build from a source archive has no git data.
- `--skill` follows the same rules for other arguments, for `--help` and for a closed stdout (see
  `output-closed-stdout-keeps-exit-status`). One rule for the two flags is easier to remember.
- `output-full-stdout-is-an-error` states the result of another write error. Its test runs only on
  Linux, so the rule is in that Contract.
- A pathspec can be any string, so rotter must not take it as a flag (see `cli-output-flags`).
- `hook` does not change: with an argument that it does not know, its exit status is 0.
- A user can report a bug from any directory, without `git` or with a configuration file that is not
  valid. These conditions must not hide the version.
- The sentence of the usage about `--pretty` must stay true, so it names each command that does
  not take that flag.
