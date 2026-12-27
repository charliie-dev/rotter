---
id: cli-output-flags
tests:
  - output_flags_are_validated_and_stop_at_the_pathspec
behaviors: [output-pretty, output-color, output-errors, extract-pathspec, extract-cwd]
covers:
  - src/main.rs::USAGE
  - src/main.rs::VALUE_OPTIONS
  - src/main.rs::flag_positions
  - src/main.rs::parse_args
  - src/main.rs::output_flags
  - src/main.rs::main
  - src/main.rs::hook
  - src/main.rs::extract_command
  - src/git.rs::report_json
  - src/render.rs::Color::parse
---

# Rotter reads `--pretty` and `--color` only after the command words and before `--`, and it stops with exit status 2 for a wrong flag.

## Contract

- If the command has `--color=<value>` and no `--pretty`, the error is
  `--color applies only with --pretty`. This is true for `extract` and for `integration status`.
- For a value that is not known, for example `--color=sometimes`, the error is
  `unknown --color value: sometimes`.
- Rotter does not accept `--color always` with a space. The error message shows the form
  `--color=<auto|always|never>`.
- For all these errors, the exit status is 2 and stdout is empty. stderr has the error message and
  `usage:`.
- Rotter does not read `--pretty` or `--color=<value>` before the command words. For example,
  `rotter --pretty extract`, `rotter --color=never extract` and `rotter integration --pretty status`
  stop with exit status 2. stdout is empty, and stderr has `expected the extract command` and
  `usage:`.
- In `extract`, `--help`, `--pretty` and `--color=always` after `--` are pathspecs. Rotter prints
  the JSON report. The `pathspec` array of the report has only that string. No file matches it, so
  `files` is empty and the exit status is 0.
- In `extract`, rotter never uses the value of `-C` as a flag:
  - `-C --pretty`, `-C --color=never` and `-C -h` each name a directory with the same name. The
    `repository` of the report ends with that name.
  - `extract --full --pretty -C --pretty` prints the pretty version for a repository that has the
    name `--pretty`.
- `--help` before `--`, for example `extract --worktree --help`, prints a help text that starts with
  `usage: rotter`. The exit status is 0.
- After the host name, `hook` accepts only `--timeout <seconds>`. With another argument, for
  example `--pretty` or `--color=never`, rotter does not run the hook. stdout is empty, stderr has
  `unknown hook` and the exit status is 0.
- Rotter stops `--skill --pretty` with exit status 2. `--skill` is valid only when it is alone.

## Why

- The command words are `extract`, `integration <action>` and `parser <action>`. The commands
  `hook`, `mcp`, `--skill` and `--version` do not read these two flags.
- `rotter mcp --root -h` prints the usage, because the code looks for `-h` and `--help` in all
  arguments of `mcp` (see `mcp-help`). Thus the rule about the value of an option is not true for
  `mcp`.
- Only `--pretty` sets the format. If `--color` is alone, the user made a mistake. An error is
  better than a silent skip.
- A pathspec and a directory name can be any string. Rotter must not take them as flags.
- The exit status of a hook must be 0. An extra flag must not make the turn of the host fail.
- Other tools read the output of `--skill` as it is, so it has only one form.

## Not guarded

- In `extract`, rotter also never uses the value of `--base` or `--lang` as a flag.
