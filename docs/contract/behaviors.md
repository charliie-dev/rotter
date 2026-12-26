# Rotter external behaviors

## Extraction

- `extract-modes`: The user must give exactly one of `--staged`, `--worktree`, `--base <rev>` or
  `--full` to `extract`. Rotter does not guess the base.
- `extract-pathspec`: The pathspecs after `--` limit the scope in each mode. They are relative to
  the directory of `-C <dir>`, or to the current directory when there is no `-C`. If they match no
  tracked and no untracked file, rotter gives a note. There is no note if each pathspec only
  excludes files.
- `extract-untracked`: With `--include-untracked`, rotter also analyzes the untracked files. It
  does not accept this flag with `--staged`. An untracked nested repository is not analyzed. Its
  directory is listed in `untracked.not_covered`.
- `extract-cwd`: With `-C <dir>`, rotter extracts from the repository that holds that directory.
- `extract-non-utf8-path`: Rotter does not analyze an in-scope file whose path is not UTF-8. Its
  status is `non_utf8_path`, and `detail` shows the raw bytes in escaped form.
- `extract-lang-override`: Rotter compares the `--lang <glob>=<language>` entries in their order,
  and the first match sets the language. This choice has priority over the `[overrides]` of the
  configuration file, the file extension and the shebang.
- `extract-units`: For each changed file, the before side and the after side list the units that
  hold the change and the related comments. Each comment shows its relation to the unit:
  `leading`, `inside`, `trailing` or `enclosing_leading`. In `--full` mode, a comment can also have
  the relation `nearby`. A directive comment also has a `directive` label.
- `extract-references`: Rotter also lists the units in the same file that use a changed name.
  This applies to Bash, Go, Lua, Nix and Rust, and to an external grammar without
  `references = false`. It does this at most 20 times for each name of each changed unit, and it
  counts the other units in `omitted_reference_units`. A name of one character has no reference
  units.
- `extract-full`: `--full` starts from each comment and lists the unit that holds or documents
  it. Each comment occurs only once. Rotter truncates the text of a unit after 80 lines.
- `extract-ranges`: `range.bytes` is a UTF-8 byte offset, and the end is not part of the range.
  `range.lines` is a closed range that starts at 1. `text` is equal to the snapshot text in that
  range. When `text_truncated` is true, `text` holds only the first 80 lines.
- `extract-partial`: If a file has a syntax error, its status is `partial`. Rotter still shows the
  units that it can parse. It marks the units that overlap the error with `overlaps_syntax_error`.
- `extract-exit-codes`: The exit status is 0 when the report is complete. It is 1 when rotter
  printed the report but the analysis of a file is incomplete. It is 2 when rotter cannot make a
  report. Examples are an argument error, a git error, a configuration file that is not valid and
  an unsafe `TMPDIR`.
- `extract-read-only`: Extraction does not change the index, the working tree or the state of the
  repository.
- `extract-repo-commands`: During extraction, rotter does not run the commands that the repository
  controls: filter drivers, hooks, promisor lazy fetch and submodule status. It also does not use
  an implicit bare repository.
- `extract-git-minimum`: If git is older than 2.39.1, or if rotter cannot identify its version,
  rotter stops with an error. The exit status of the CLI is then 2.
- `extract-trusted-git`: Rotter uses only a native `git` from `PATH` that passes the trust check
  and that is not in the analyzed repository.
- `extract-tmpdir`: If `TMPDIR` is not safe, rotter stops with an error before it creates a file.
- `extract-change-kinds`: The `change` field of each changed path shows its kind: `modified`,
  `added`, `deleted`, `renamed`, `type_changed`, `unmerged` or `untracked_added`. In `--full`
  mode, the kind is `full` for a tracked file, `unmerged` for a file with a conflict and
  `untracked_added` for an untracked file. If git gives a status that rotter does not know, the
  kind is `unknown`. Rotter marks the side of a symbolic link or a submodule as skipped.
- `extract-renames`: For a renamed file, rotter shows both `old_path` and `new_path`.
- `extract-stat-only`: In `--worktree` and `--base` mode, rotter skips a file when only its stat
  data changed and its content did not. It does not skip a renamed file.
- `extract-deadline`: If the time limit is over or the caller cancels the run, rotter marks the
  files that it did not start with `parse_timeout`. The report is then incomplete. Rotter also
  stops a git child process that waits, at the cancellation or 5 seconds after the time limit. But
  each git child process can run for 1 second. If rotter stops git during the list of the files or a
  line comparison, the extraction ends with an error.
- `extract-work-tree-bound`: Rotter itself does not read a file outside the working tree through
  a symbolic-link directory or a `..` path. In `--worktree` and `--base` mode, git can still look
  up such a path when rotter runs `git diff`.
- `extract-scratch`: Rotter puts its temporary files in a new private subdirectory. It does not
  follow symbolic links there, and it deletes the files after use.
- `extract-large-input`: Rotter analyzes a deeply nested file without a stack overflow. It scans a
  line with many comments or attributes one time, not one time for each of them. For deeply nested
  blocks that each have a comment, the time does not grow with the cube of the depth.
- `extract-too-deep`: If a grammar cannot parse a file because the file is nested too deep, the
  status of that side is `parse_error`. An example is a YAML file that is too deep for its scanner.
  Rotter extracts the other files as usual and does not abort.
- `extract-shell-dialects`: Rotter parses `sh`, `dash` and `ash` scripts with the Bash grammar and
  shows the dialect. It marks `zsh`, `ksh`, `mksh`, `fish`, `csh` and `tcsh` scripts as not
  supported. When a shebang goes through `env` or `busybox`, rotter uses the real interpreter. It
  also marks a `.sh` file as not supported if its shebang names another program.

## Output

- `output-json`: `extract`, `integration status`, `integration install|uninstall`, `parser list`
  and `parser install` print one indented JSON document on stdout. The document has `tool` and
  `schema`. `hook`, `--skill`, `--version`, `--help` and `mcp` do not print this document.
- `output-escaping`: In the documents of `output-json`, JSON escapes only the control characters,
  `"` and `\`.
- `output-pretty`: `--pretty` prints an aligned version for people to read. It shows control
  characters, bidi characters and other hidden characters as `\u{…}`. In the text of code, it keeps
  a tab and starts a new line at a line feed. The exit status does not change.
- `output-color`: `--color=auto|always|never` works only with `--pretty`. With `auto`, rotter uses
  color only on a terminal, when `NO_COLOR` has no value or an empty value, and when `TERM` is not
  `dumb`.
- `output-errors`: When one of these JSON commands fails, rotter prints `rotter: <message>` on
  stderr, exits with status 2 and prints nothing on stdout. The exception is a `parser install`
  that fails part of the way through.
- `output-size-note`: If the report of `extract` is larger than 5 MiB, rotter prints a note on
  stderr. `rotter mcp` gives the note with the tool result. The note tells the user to make the
  scope smaller.
- `version-print`: `--version` prints `rotter <version>` in one line on stdout. The version is the
  version in `Cargo.toml`.

## Host integration

- `integration-install`: `integration install <host>` installs the Stop hook, extension, mod or
  plugin for a supported host. A second install changes nothing and reports `already_installed`.
  Rotter keeps the other settings.
- `integration-uninstall`: `integration uninstall <host>` removes only the items that rotter
  installed.
- `integration-status`: `integration status` lists all 15 hosts, with their support level and
  their state: first the 8 supported hosts, then the 7 unsupported hosts. An unsupported host has
  no state. If rotter cannot read the hook file of a host, only that host has the state `error`.
- `integration-unsupported`: For an unsupported host, `install` stops with exit status 2, and
  `status` shows the reason.
- `integration-host-dir`: Rotter does not install into a host directory that is in a git working
  tree.
- `integration-host-dir-owner`: The host directory must belong to the user, and the group and other
  users must not have write access to it. If not, `install` and `uninstall` stop with an error.
- `shim-spawn`: A shim runs rotter without a shell and gives it only `PATH` and `LANG`. The stdin
  of rotter holds only `session_id` and `cwd`. After a request that did not reach the session, the
  opencode shim adds `undelivered`.
- `shim-settle`: A shim answers the host exactly once and does not throw an exception, for each
  way that rotter can stop. If rotter times out or writes more than 64 KiB, the shim kills the
  process group of rotter.
- `shim-opencode-turn`: The opencode shim asks rotter only when the last message is an assistant
  message that completed its turn.

## Hook

- `hook-exit-zero`: Each `rotter hook …` command exits with status 0.
- `hook-block`: When at least one unit in the report has a comment, the hook tells the agent to
  review the comments with the skill. It does not ask when no unit has a comment. For
  each host and session, rotter keeps a fingerprint of the last report that it blocked on. It does
  not ask again for a report with the same fingerprint as the record of any host. If a shim tells
  rotter that its last request did not reach the session, rotter forgets that record of the host.
- `hook-loop-cap`: Each host has a continuation limit for each session. At the limit, rotter lets
  the host stop.
- `hook-failure-notice`: If extraction fails, rotter writes a note and does not block. For `claude`
  and `codex`, the note is a `systemMessage` that the host shows. Rotter writes it only when it is
  different from the last note of the session. For the other hosts, the note goes to stderr,
  and the host does not show it. Without a session id, or if rotter finds no trusted git or no
  repository, the hook writes nothing.
- `hook-self-continue`: For `claude`, `grok`, `codex`, `copilot` and `droid`, rotter always lets
  the host stop in a turn that continues because rotter asked for it. Claude and Grok mark such a
  turn with `stop_hook_active` or `stopHookActive`, and the other three with `stop_hook_active`.
  `pi`, `letta` and `opencode` give no such mark. For them, the chain stops when no unit
  has a comment, when the fingerprint is already recorded, or at the limit of `hook-loop-cap`.
- `hook-state-fail-closed`: Rotter does not ask for a review if the session id is missing. It
  also does not ask if it cannot read or write the continuation count of the session. A
  fingerprint that rotter cannot read counts as not seen, so rotter can ask again.
- `hook-aliases`: `hook claude` is the same as `hook claude-stop`, and `hook grok` is the same as
  `hook grok-stop`.
- `hook-run-budget`: The time limit for extraction is min(max(60, `parse_timeout_seconds` + 30),
  the installed timeout, `--timeout`), minus 15 seconds.
- `hook-git-environment`: The git that the hook runs gets only a fixed set of environment
  variables.
- `hook-injected-env`: Some hosts let project configuration change the environment of the hook:
  pi, letta and opencode. For these hosts, the hook ignores `HOME`, `XDG_*`, `ROTTER_*` and
  `TMPDIR` from the process environment. It gets the home directory from the password database
  and puts its temporary files under `/tmp`.

## External parsers and the configuration file

- `config-file`: Rotter reads the configuration file only from
  `$XDG_CONFIG_HOME/rotter/config.toml`. If `XDG_CONFIG_HOME` is not an absolute path, it reads
  `$HOME/.config/rotter/config.toml`. An unknown field or a value that is not valid is an error.
  With `--no-config`, `extract` does not read the file and uses the defaults.
- `config-trust`: If the configuration file is in the analyzed repository, rotter does not use the
  external languages. Rotter also does not use them if the file does not pass the owner and
  permission checks.
- `parser-list`: `parser list` shows the grammars that the configuration file turns on and the
  grammars that are available.
- `parser-install`: `parser install` gets each grammar at its pinned commit (or copies a local
  path), compiles it with `cc` and puts it in the cache. Only this command downloads or compiles
  code.
- `parser-not-installed`: If the configuration file turns on a language that is not installed,
  the status of its files is `parser_not_installed`.
- `parser-cache-trust`: Before rotter loads a library, it checks the owner and the permissions of
  each cache directory and of the library. Rotter does not load a library from a cache in the
  analyzed repository.
- `parse-timeout`: Each file has a parse time limit of `parse_timeout_seconds` (default 60). After
  a timeout, the status is `parse_timeout`.
- `config-registry`: `languages = [...]` turns on grammars from the registry that comes with
  rotter: python, javascript, typescript, hcl and dockerfile. The registry pins each grammar to a
  commit.
- `language-detection`: After `--lang` and the `[overrides]` of the configuration file, rotter
  finds the language of a file from the built-in extensions and shebangs. Then it uses the
  `filenames` of the external grammars, and then their `extensions`.
- `parser-loaded-once`: In one process, rotter loads a library only once. If something replaces
  the file on disk later, rotter continues to use the loaded library.

## MCP and the skill

- `mcp-server`: `mcp` serves MCP (version 2026-07-28 only) on stdin and stdout. It gives a
  read-only `extract` tool and the `rotter-comment-review` prompt.
- `mcp-roots`: The tool reads only a repository whose top level is in one of the `--root`
  directories. Its git directory and its common git directory must also be in a root, unless it is a
  linked worktree that its repository registered. Without `--root`, the root is the repository of
  the working directory, or the working directory itself when git finds no repository in 5 seconds.
  When the git directory of that repository is outside its top level, it is a root too. If git finds
  another git directory from the top level, or none, the root is the working directory itself.
- `mcp-stdin-close`: When stdin closes, rotter answers the requests that it already read and that
  the client did not cancel, and then it stops. After 10 minutes, it cancels each request that has
  no answer yet.
- `skill-print`: `--skill` prints the comment review skill that has the same version as this
  binary.
