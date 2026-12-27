# Rotter

Rotter is a Rust project that checks the comments in program code against a Git diff.
At this time, it is a proof of concept (POC).

`rotter extract` extracts the changed units and the related comments, and prints JSON.
A coding agent does the semantic judgment.
The agent follows the [shared skill](skills/rotter-comment-review/SKILL.md).
The skill ships in the binary through `rotter --skill`.
`rotter integration install claude|grok|codex|copilot|droid|pi|letta|opencode` registers the
end-of-turn hook of each host.

## Development environment

[mise.toml](mise.toml) pins and manages the Rust toolchain, rustfmt and Clippy.
[Cargo.toml](Cargo.toml) and [Cargo.lock](Cargo.lock) pin the Rust package dependencies.
The machine must have Git and a usable C compiler and platform SDK, because Tree-sitter compiles
native C code.

```sh
mise install
mise run check
```

`mise install` installs all the tools that `mise.toml` pins.
These include arbitre for `lint` and the analysis tools for the `sast`, `codeql`, `crap` and
`mutants` tasks.
`check` runs the Rust format check, Clippy, arbitre and all the tests.

To send a change, read [CONTRIBUTING.md](CONTRIBUTING.md) first.

Node and Bun run the shims in the [shim tests](tests/shims.rs) with the engine that the host
really uses.
`mise.toml` pins Node to 26.15.1 and Bun to 1.5.0.
The test runs the Pi shim once under each engine.
It runs the Letta shim under Node and the OpenCode shim under Bun.
If you do not install an engine, the test fails.
It does not skip that engine.

A task does not automatically install the tools that it inherits from the global mise
configuration.
Thus, before the first use, run the install command above.

To run the tasks separately, use these commands:

```sh
mise run fmt
mise run lint
mise run test-parsers
```

## Usage (POC)

```sh
cargo run --locked -- extract --worktree            # HEAD → working tree (staged and unstaged)
cargo run --locked -- extract --staged              # HEAD → index
cargo run --locked -- extract --base <rev>          # a given revision → working tree
cargo run --locked -- extract --worktree --include-untracked -C <repo>
cargo run --locked -- extract --full -- src/ config/  # all tracked files (working tree), no diff
```

The pathspec after `--` applies to all modes.
It is relative to the directory of `-C`, or to the current directory if there is no `-C`.
A path in the report is relative to the top level.
To use such a path as a pathspec, write `':(top,literal)<path>'`.

If the pathspec matches no tracked and no untracked file, rotter gives a note on stderr.
There is no note if each pathspec only excludes files.
A file that git ignores does not count.

If you give no pathspec, rotter uses the whole repository.

By default, a file that has no extension and no shebang is not in scope.
An example is a shell helper that another script sources.
To include such a file, use `--lang <glob>=<language>`.
You can repeat the option, and the first match wins.
`--lang` has priority over the extension and the shebang.
For example:

```sh
rotter extract --full --lang '.mise/tasks/lib/*=bash' --lang '**/lib=bash' -- .mise/tasks
```

The glob is relative to the repository root.
`*` and `?` do not cross a directory.
`**` crosses directories.
The languages are:

- go, lua, nix, bash, yaml, toml and rust
- sh (rotter parses it with the Bash grammar)
- the external languages that you turn on in the configuration file (see
  [Configuration file and external parsers](#configuration-file-and-external-parsers-opt-in))

Rotter marks the dialect of an overridden file as `<lang>-by-override`.
The priority order is:

1. `--lang`
2. `[overrides]` in the configuration file
3. the built-in extension and shebang
4. `filenames` of an external language
5. `extensions` of an external language

You must select one mode explicitly.
Rotter does not guess the base.
The exit statuses are:

- `0`: the analysis is complete.
- `1`: rotter printed the JSON, but it cannot analyze one or more files completely. The causes
  include a syntax error, non-UTF-8 content or path, NUL, a zsh or ksh script, and a path in
  conflict.
- `2`: an argument error or a Git error.

If there is a syntax error, the status is `partial`.
Rotter still prints the units that it can parse.
A unit that overlaps the error has the mark `overlaps_syntax_error`.

`--full` starts from each comment and lists the unit that the comment belongs to or explains.
Each comment appears one time.
There is no before side.
In `--full` mode, rotter truncates the original text of a unit that has more than 80 lines
(`text_truncated`).

If the output is more than 5 MiB, rotter writes a note on stderr.
The note tells the user to use a pathspec to make the scope smaller.
Rotter parses `#!/bin/sh`, dash and ash scripts with the Bash grammar.
It marks their dialect as `*-parsed-as-bash`.
It ignores a version after the name of the shell, for example in `bash5`.
If the shebang of a `.sh` file names another program, the status is `unsupported_dialect`.

The JSON schema is `rotter.extract.poc/0`.
It can still change.

For each changed file, rotter lists the before side and the after side separately:

- `units`: the declaration, function, binding or configuration key where the change is, with the
  original text and the range. Rotter also lists the units in the same file that use a changed
  name (`selected_by: "reference"`, at most 20 for each name).
- `comments`: the kinds are
  - `leading`: the comment is immediately above the unit (a Rust attribute line can be between
    them). Or the comment is on the first line of the unit, before the code (for example
    `/* c */ fn f`).
  - `inside`
  - `trailing`: the comment is at the end of the same line.
  - `enclosing_leading`: the comment is above the outer unit.

  Adjacent line comments of the same kind merge into one block.
  A Go directive, a Lua type annotation, a ShellCheck directive, a shebang and similar items get
  the separate mark `directive`.
  Rotter does not merge them with ordinary comments.
- `range.bytes` is a UTF-8 byte offset. The end byte is outside the range.
- `range.lines` is a closed interval of line numbers.
  Line numbers start at 1.
- `text` must be equal to the original text of the snapshot in that range.
  If `text_truncated` is true, `text` has only the first 80 lines of that range.
- `blob` is the Git blob id of that snapshot. You can use it to compare.

The CLI is read-only.
Rotter runs Git with `GIT_OPTIONAL_LOCKS=0` and `core.fsmonitor=false`.
Git reads the index through a private copy (`GIT_INDEX_FILE`).
Therefore `git diff` does not rewrite `.git/index` when it refreshes the index.

Rotter uses only a native `git` from a trusted PATH entry that is not in the current repository.
Rotter skips these PATH entries:

- a relative entry
- a script
- a shim (mise, asdf and others)
- an entry where a directory on the path has an owner that is not you or root
- an entry where a directory on the path is writable by the group or by other users. An example is
  the default Homebrew entry `/opt/homebrew/bin`. Rotter uses it only after you run `chmod g-w`.

`git.detail` of `integration status` lists the skipped entries that come before the selected git.
If rotter finds no git, the error message lists all of them.

The TMPDIR of each git child process is a private scratch directory.
A git in a hook also gets only a fixed set of environment variables.
For the details, see the [host contract](docs/hosts.md).

Rotter analyzes the file content only for built-in languages and for the languages that you turn
on.
For other files, the report has the path but no content.
Rotter can still read such a file to find its language, or for the stat-only check below.

The minimum Git version is 2.39.1.
`safe.bareRepository` exists only from 2.38.
Git 2.39.1 fixes the `.gitattributes` overflow of CVE-2022-23521.
Rotter also does not accept the 2.38 patch versions from 2.38.3.

Before rotter looks for a repository for the first time, it runs `git version` outside the
repository.
This includes the first `rev-parse --show-toplevel` of the CLI and of the hook.

If the version is older or rotter cannot recognize it, the CLI exits with status 2.
The hook does not block.
The hooks of claude and codex give the note in a `systemMessage`, one time in each session.
The hooks of the other hosts write the note on stderr.
Without a state directory, claude and codex give the note at each Stop.

Trust note: Rotter does not trust the content of the repository.
The hook also runs in a folder that the host does not trust yet.
The configuration of the repository can ask git to run commands.
During extraction, every git call disables the following command paths that the repository
controls.
This applies to the CLI and to the hook, in all modes.

- filter driver:
  - First, rotter lists the names with
    `git config --null --name-only --get-regexp '^(filter|hook)\.'`.
  - The name is the text between `filter.` and the last `.`.
    A name keeps any `=`, any `.` and any uppercase letter.
  - Then, for each name, rotter clears the values with
    `--config-env=filter.<name>.<clean|smudge|process|required>=ROTTER_EMPTY_VALUE`.
    This sets an empty value.
  - If the list command fails, rotter stops the extraction with an error.
    A failure is an exit status other than 0 or 1.
  - If the output is not UTF-8, rotter stops the extraction with an error.
- hook: rotter sets `core.hooksPath=/dev/null` and `diff.autoRefreshIndex=false`.
  `git diff` does not write the index.
  Index hooks such as `post-index-change` do not run.
  These are hook files and the configuration-based hooks of git 2.54 and later.
  Rotter also clears the event of a configuration-based hook with
  `--config-env=hook.<name>.event=ROTTER_EMPTY_VALUE`.
  A `hook.event` key that has no name makes rotter stop the extraction with an error.
- promisor lazy fetch:
  - This fetch can run `uploadpack`, `sshCommand`, `credential.helper`, `alternateRefsCommand` and
    other commands of the repository.
  - Rotter sets `GIT_NO_LAZY_FETCH=1`.
  - A missing object shows `read_error` on that side.
  - If HEAD points to a missing commit, this is an extraction error.
    The repository has no commit yet only if git cannot resolve HEAD.
  - With git 2.39.1 to 2.45.0, rotter does not depend on this variable.
    Instead, rotter stops before it reads any object if the repository has one of these keys:
    - `extensions.partialClone`
    - `remote.*.promisor`
    - `remote.*.partialclonefilter`
  - For these keys, the value does not matter.
    The key `remote.promisor` that has no name also counts.
  - In that case:
    - The CLI exits with status 2 and names partial clone or promisor.
    - The hooks of claude and codex give a note in a `systemMessage`.
    - The hooks of the other hosts write a note on stderr. For example, the Grok hook exits with
      status 0 and prints nothing on stdout.
  - Therefore the old Apple Git that macOS includes (for example 2.39.x) cannot process a
    partial clone.
    Put a newer git earlier in PATH.
    Its directory must pass the trust check above.
- submodule: rotter uses `git diff --ignore-submodules=dirty`.
  Then `git diff` does not run `git status` in a submodule with the configuration of the submodule.
  Rotter still lists a change of a gitlink commit, and then skips it.
- implicit bare repository: rotter sets `safe.bareRepository=explicit`.
  Rotter does not use a bare repository that is inside the working tree.

Git does not update the stat information any more.
Therefore rotter itself skips a file whose only change is the stat information.
This applies to the worktree and base modes.
Rotter checks a file for a stat-only change if all these conditions are true:

- The status is `M`.
- The after oid is all 0.
- Both sides are regular files.
- The mode is the same on both sides.

Rotter reads the file in the working tree with a descriptor that does not follow a symbolic link and
does not block.
Rotter writes these bytes to a private copy in its scratch directory.
It hashes the copies in batches of 500 with `git hash-object --no-filters -- <copies>` and compares
each result with the before blob.
Only if rotter cannot write a copy, it gives the bytes of that file to
`git hash-object --no-filters --stdin`.
If the hash and the before blob are the same, rotter skips the file.
Rotter does not skip a rename or any other status.

The comparison uses the raw bytes.
`core.autocrlf`, `ident`, `working-tree-encoding`, `text eol=…` or a clean filter can convert the
content of a file.
Therefore, if you touch such a file, it can show as changed (noise).

Other limits:

- The repository configuration can point `diff.orderFile`, `core.excludesFile` or `include.path` at
  a FIFO or at a very large file. Then git can hang or become slow. In a hook, rotter stops git 5
  seconds after the time limit of the extraction. If git did not list the changed files before that,
  the hook asks for no review.
- `core.worktree` of the repository decides which directory rotter reads. That directory can be
  outside the checkout. Rotter parses the files that it lists into the report. If git finds another
  git directory from that directory, or none, rotter stops with an error.

Temporary files:
Rotter first does the same trust check on `TMPDIR` as on the configuration file.
If `TMPDIR` is not set, rotter uses the platform default.
This is the per-user `/var/folders/…/T` on macOS and `/tmp` on Linux.
In the trust check, rotter resolves symbolic links layer by layer.
Each directory must belong to the user or root, and the group and other users must not be able to
write to it.
The exception is a sticky directory that root owns.

Rotter does not accept an unsafe TMPDIR or a TMPDIR whose resolved path contains `:`.
It stops before it creates any file.
The CLI exits with status 2 and names TMPDIR.
The hooks of claude and codex give a note in a `systemMessage`.
The hooks of grok, copilot and droid write it on stderr.
The hooks of pi, letta and opencode do not use TMPDIR.

A TMPDIR that is writable by the group does not pass this check, for example on shared CI.
Use a directory that only you can write to.

The temporary directory has the mode 0700.
Each diff uses its own `diff-<n>/` subdirectory.
Rotter creates `before` and `after` new, one time each, in a way that does not follow symbolic
links.
Rotter deletes them immediately after Git returns.

If something kills rotter, the directory stays.
A later run deletes it when it is older than one day and no run uses it.
`git diff --no-index` runs with `GIT_CEILING_DIRECTORIES=<temporary root directory>`.

Rotter copies the private index copy only from a regular file.
If `.git/index` is a FIFO, a symbolic link or a device, rotter stops with an error.

## Output format

By default, each command prints one indented JSON document on stdout, with a trailing newline.
The commands are `extract`, `integration status`, `integration install|uninstall`, `parser list`
and `parser install`.
Each document has `"tool": "rotter"` and a `"schema"` key.
The schemas are:

- `rotter.extract.poc/0`: This section does not change its content or its bytes.
- `rotter.status/1`: It lists the 15 hosts in the order of the table.
  First come the 8 supported hosts, then the 7 unsupported hosts.
  Each host has these keys:
  - `id`
  - `support` (stable, experimental or unsupported)
  - `state` (installed, not_installed, mismatch, other_binary, foreign or error). It is null for an
    unsupported host.
  - `path`
  - `detail` (the same text as before)
  - `notes`

  The document also has `compat`, `git` and `executable`.
  If rotter cannot read the hook file of a host (for example it is a symbolic link), only that host
  has the state `error`.
- `rotter.integration/1`: `host`, `action`, `result` (installed, already_installed, updated,
  removed or not_installed), `path` and `notes`.
- `rotter.parsers/1`: `name`, `enabled`, `installed`, `path`, `source` and `detail`.
- `rotter.parser_install/1`: the `result` of each grammar (installed, failed or skipped), and
  `notes`.
  If rotter installs any grammar, `notes` always has a reminder that native code runs.

Every error is `rotter: <message>` on stderr, with exit status 2 and nothing on stdout.
There is one exception.
If `parser install` fails in the middle, it still stops at the first failure.
But stdout has one document.
In this document:

- The grammars that rotter installed before are `installed`.
- The failed grammar is `failed` and has `detail`.
- The other grammars are `skipped`.

Rotter also writes the error to stderr and exits with status 2.
The output of `hook`, `--skill`, `--version` and `--help` does not change.

```sh
rotter extract --worktree --pretty                 # for people: one section for each file, units with line numbers and code
rotter integration status --pretty --color=never
```

`--pretty` prints an aligned version that is easy to read.
For `extract`, the version has these parts:

- One section for each file.
- Each unit has its line range and its original text.
- A changed line has the mark `~`.
- The comment lines have color.
- A file that rotter did not analyze completely shows the status and `detail`.
- The last line is `N files · M units · complete|incomplete`.

The exit status does not change.
Only this flag switches the format.
An environment variable, the configuration file, or the fact that the output is a terminal does
not change it (agents often run under a pty).
The terminal changes only the color.

`--color=auto|always|never` accepts only the `=` form.
It must come with `--pretty`, otherwise the exit status is 2.
The default is `auto`.
With `auto`, rotter uses color only if all these conditions are true:

- stdout is a terminal.
- `NO_COLOR` is not set or is empty.
- `TERM` is not `dumb`.

Rotter uses only ANSI SGR, and it resets the color before the end of each line.

Put the flags after the subcommand.
For `extract`, put them before `--`.
After `--`, everything is a pathspec (this is also true for `--help`).
`hook` does not accept these flags.

Escape rules:
JSON escapes only the control characters (C0, DEL and C1), `"` and `\`.
Therefore this JSON has no ESC, CSI or OSC, in the 7-bit or in the 8-bit form.
But the bidi characters and the zero-width characters stay as they are.
`rotter mcp` and `rotter hook` write messages for a program.
In these messages, the JSON escapes only C0, `"` and `\`.

A string can contain content of the repository, fragments of the configuration file of the host,
and error output of cc or git.
The user of the JSON must show them in a safe way.
Rotter does not change the default JSON in any other way.
This is also true when it prints the JSON to a terminal.

Every value of `--pretty` goes through the same escape function.
The function shows these characters as `\u{…}`:

- all control characters (C0, DEL, C1)
- the line and paragraph separators (U+2028, U+2029)
- the characters that Unicode says a program can ignore (`Default_Ignorable_Code_Point`). These
  include the bidi control characters, the zero-width characters, the soft hyphen and the tags.
- the annotation characters (U+FFF9–U+FFFB)

The variation selectors U+FE00–U+FE0F stay as they are, because usual emoji have them.

In a single-line field, rotter also escapes the newline and the tab.
In code, the tab stays.
In code, rotter also does not show the CR of a CRLF, and it escapes any other CR.
`rotter: <message>` on stderr and each note of a hook go through the same escape function.

In `path`, a non-UTF-8 path shows with replacement characters.
It can look the same as other paths.
Rotter does not analyze such a file when it is in scope.
Its status is `non_utf8_path`.
`detail` lists the raw bytes in escaped form, for example `a\x80.go`.

## Configuration file and external parsers (opt-in)

A Tree-sitter grammar other than the seven built-in languages is an external grammar.
The user must turn it on in the configuration file.
The user must also run `rotter parser install` to install it.
Except for `parser install`, rotter does not download or compile anything.
`extract` and the hook load only the libraries that the user installed.
If the user did not install the library, the status of the file is `parser_not_installed`.

Location of the configuration file:
It is `$XDG_CONFIG_HOME/rotter/config.toml`.
If `XDG_CONFIG_HOME` is not set or is a relative path, rotter uses `$HOME/.config`.
If `HOME` is also not set, there is no configuration file and rotter disables the external
languages.
Rotter does not read the configuration file from the repository or from the current directory.

Rotter gives a note and disables the external languages if one of these conditions is true:

- The configuration file is in the analyzed repository.
- The path of the file goes through the analyzed repository. This includes the target of any
  symbolic link.
- The trust check fails (see the rules above). The file must be a regular file. It must belong to
  the user or root. It must not be writable by the group or by other users.

A home-manager link to a read-only file in `/nix/store` that root owns passes the check.
The environment of the hook can be different from the environment of the shell that ran install.

With `--no-config`, `rotter extract` does not read the configuration file and uses the defaults.
If the file is not valid, the command in the review request of the hook has this flag.

Residual risk:
The analyzed repository is only the innermost top level that git reports.
Assume that rotter runs in a nested repository, for example a submodule.
Then rotter does not disable a configuration file or a cache (see below) in the outer repository.
Do not point `XDG_CONFIG_HOME` or `XDG_CACHE_HOME` into any checkout.

Rotter compares only the innermost repository on purpose.
Otherwise, a dotfiles repository such as `~/.git` causes rotter to disable `~/.config` and
`~/.cache` in each repository under the home directory.

```toml
parse_timeout_seconds = 60        # parse time limit for each file (built-in and external languages), 1..=3600, default 60
languages = ["python", "dockerfile"]  # turn on grammars of the registry

[language.lua2]                   # custom grammar: path, or url + revision (+ location)
path = "/abs/or/relative-to-config-dir/src"   # the directory that has parser.c
# url = "https://…"; revision = "<40-character commit id>"; location = "sub/dir" (the directory of the checkout that contains src/)
symbol = "tree_sitter_lua"        # ^tree_sitter_[a-z0-9_]+$
extensions = ["lua2"]             # must not repeat a built-in extension or another external language
filenames = ["Luafile", "*.lua2rc"]   # a file name or a file name glob (no /, no **, not only wildcards)
units = ["function_declaration"]  # required: the node kinds that count as units
functions = ["function_declaration"]
function_values = ["function_definition"]
attributes = []
comments = ["comment"]            # default ["comment"]
directives = { "---@" = "lua_annotation" }   # comment prefix → directive label; the label "shebang" is valid only on line 1, and like the built-in shebang it belongs to the whole file and not to the next unit
references = true                 # add references in the same file, default true

[overrides]
"scripts/*" = "bash"              # glob = a built-in language or a language that you turn on
```

An unknown field and an invalid value are errors.
The CLI exits with status 2.
The hooks of claude and codex give a note in a `systemMessage`, and the hooks of the other hosts
write the note on stderr.
The hook uses only the built-in languages.

A name must match `^[a-z][a-z0-9_]*$` and must not be a built-in name.
A url must start with `https://`.
A revision must be a full commit id.

The registry:
`rotter parser list` lists the entries that you turn on and the available entries.
Each entry pins the commit of the latest release tag.

| Name | Version | Files |
| --- | --- | --- |
| python | v0.25.0 | `.py`, `.pyi` |
| javascript | v0.25.0 | `.js`, `.mjs`, `.cjs`, `.jsx` |
| typescript | v0.23.2 | `.ts`, `.mts`, `.cts` |
| hcl | v1.2.0 | `.hcl`, `.tf`, `.tfvars` |
| dockerfile | v0.2.0 | `Dockerfile`, `Containerfile`, `Dockerfile.*`, `*.dockerfile` |

```sh
rotter parser list
rotter parser install              # install all external grammars that you turn on
rotter parser install python       # or a given name
```

Installation:
For a git grammar, rotter gets the pinned commit with `git fetch --depth 1`.
The tree must not contain a symbolic link or a submodule.
For a local `path` grammar, rotter copies only these files:

- `parser.c`
- `scanner.c` (if it exists)
- `tree_sitter/*.h`

For a local grammar, a scanner that includes other headers fails to compile.
Rotter does not support a C++ scanner.

Rotter compiles each file with `cc` in a staging directory in the cache, and links the objects.
It uses only a `cc` and a `git` that no other user can replace and that are not in the current
repository.
For example, it skips `/opt/homebrew/bin` if the group can write it.
Rotter puts the library in `$XDG_CACHE_HOME/rotter/parsers/<name>-<key>.{dylib,so}`.
The default for the cache is `~/.cache`.
The directory has the mode 0700.

For a git grammar, the file name contains the revision.
For a local grammar, it contains a hash of the input content.
If the source changes, you must install again.

The child processes get only an allowlist of environment variables.
Therefore:

- The git child process does not read `http.proxy`, `http.sslCAInfo` and similar keys from the git
  configuration.
  Use the environment variables `HTTPS_PROXY`, `SSL_CERT_FILE`, `GIT_SSL_CAINFO` and similar
  variables.
- A toolchain that must have `LD_LIBRARY_PATH` fails (fail closed).
- A ccache or sccache wrapper on PATH can write its own cache under HOME.

Trust note:
If you turn on a grammar, its C code runs inside the rotter process, in each repository that the
hook sees.
Rotter gives the content of the repository to the scanner of the grammar.
This includes old versions in the history.
Therefore a memory-safety error in the scanner is code execution as the user.
The constructor of the library runs when rotter loads it.
Treat an update of a pinned revision as a code review event.

Before rotter loads the library, it checks the owner and the permissions of the library.
It does the same for each directory of the cache.
It does not check macOS extended ACLs (this is the same as OpenSSH).

Rotter does not load the library if one of these conditions is true:

- The cache is in the analyzed repository.
- The path to `parsers/` goes through the analyzed repository. This includes the target of any
  symbolic link.
- `parsers/` itself is a repository.

For the residual risk of nested repositories, see the configuration file section above.

Parse time limit:
Each file has the limit `parse_timeout_seconds`.
If the limit expires, the status is `parse_timeout`.
The rest of the report is normal.

Rotter checks the time limit only between the steps of the parser.
Rotter does not interrupt an external scanner that is stuck in its own C loop.
The hook timeout of the host is the final limit.
The hook also has an overall soft time limit (see the Agent integration section below).

## What is verifiable now

`parse(Language, &str)` selects the Go, Lua, Nix, Bash, YAML, TOML or Rust grammar.
It returns a syntax tree or a clear parse error.
If the syntax tree contains an error, it returns `ParseError::Syntax`.
The ranges of the original text keep the Tree-sitter byte offset and the row and column that start
at zero.
The function does not rewrite newlines.

The [parser tests](tests/parsers.rs) cover these items:

- Fixed before and after files in the seven languages: the program value changes and the comment
  stays as it was.
- Comment symbols in strings, in Bash heredocs, in Lua long strings and in YAML block scalars.
- Rust doc comments and nested block comments, so that the comment collector in the tests does not
  count content child nodes as comments two times.
- The original text, the byte range and the position in UTF-8 and in CRLF, and the syntax errors of
  each language.
- A long Go function: a leading comment that is far from the change is still in the syntax tree.

The comment collector in the tests exists only to test the parser.
These tests do not prove that the link between the Git diff and the comments is correct.
They also do not decide if a natural-language comment matches the code.
The Bash cases do not mean full support for POSIX sh or zsh.

The [extraction tests](tests/extract.rs) use temporary Git repositories to test these items:

- the three diff modes
- no HEAD yet
- added, deleted and renamed files
- untracked files
- paths in conflict
- NUL content
- Unicode, CRLF and special file names
- the association of comments in the seven languages
- function values
- the limit of references in the same file
- the incomplete status and the exit statuses

The tests also make sure that the index, the status and the file content do not change between
before and after the run.
The [repository command tests](tests/repo_commands.rs) use fixtures for a filter, a hook, a promisor
and a submodule.
These fixtures create a marker file if git runs them.
Through the hook and the CLI, the tests make sure that the marker never appears.
For each fixture, ordinary git on a rebuilt fixture is a positive control.

## Installation

When you push a `v<version>` tag, the [release workflow](.github/workflows/release.yml) builds
archives for macOS arm64 and for Linux glibc (x86_64 and arm64).
It publishes them as a GitHub release.
The tag must be `v` and then the version in `Cargo.toml`, and its commit must be on `main`.

A release has these files:

| File | Content |
| --- | --- |
| `rotter-<target>.tar.gz` | the binary for one target |
| `rotter-sbom.cdx.json` | the SBOM (CycloneDX) of the crates for each platform, also a platform without an archive |
| `rotter-sbom.grype.json` | the vulnerability scan of the SBOM with Grype |
| `rotter-sbom.trivy.json` | the vulnerability scan of the SBOM with Trivy |
| `checksums.txt` | the SHA-256 digest of each file above |
| `checksums.txt.sigstore.json` | the signature of `checksums.txt` |
| `packslip.sigstore.json` | the signed manifest of [packslip](https://packslip.dev) |

A known vulnerability of high or critical severity stops the release if a fixed version exists.
The binary holds the list of its crates, so Trivy and Grype can also scan the binary.

### Install with packslip

The install makes sure that the signature and the digest are correct.
It does not run the downloaded code.
To install, use one of these commands:

```sh
packslip install github.com/charliie-dev/rotter
mise use packslip:github.com/charliie-dev/rotter   # or let mise manage it
```

### Install from the archive

Download these files:

- the archive for your target
- `checksums.txt`
- `checksums.txt.sigstore.json`

Use [cosign](https://docs.sigstore.dev/cosign/) to check the signature.
Then check the digest.
Then use `gh` to make sure that GitHub built the archive from this repository:

```sh
tag=v0.1.0   # the version that you downloaded
cosign verify-blob checksums.txt --bundle checksums.txt.sigstore.json \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com \
  --certificate-identity \
  "https://github.com/charliie-dev/rotter/.github/workflows/release.yml@refs/tags/$tag"
sha256sum --check --ignore-missing checksums.txt   # macOS: use shasum -a 256
gh attestation verify rotter-*.tar.gz --repo charliie-dev/rotter
```

The root of the archive has these files:

- `rotter`, the binary
- `skills/rotter-comment-review/`, which the packslip manifest declares as a `skill` resource
- `README.md` and `LICENSE`
- `THIRD-PARTY-LICENSES.txt`, the licenses of the crates in the binary
- `COPYRIGHT-rust-library.html`, the notices of the Rust standard library

There is no musl build.
Rotter must dlopen the grammars that `parser install` compiles, and a static musl binary cannot do
this.
There is also no Windows build, because rotter uses Unix-only APIs.

### Install from the source

Use this command:

```sh
cargo install --path . --locked
```

## MCP server

`rotter mcp` gives a [Model Context Protocol](https://modelcontextprotocol.io/specification/2026-07-28)
server on stdin and stdout.
It supports only the protocol 2026-07-28.
There is no `initialize` handshake.
Each request must have `io.modelcontextprotocol/protocolVersion` and
`io.modelcontextprotocol/clientCapabilities` in `_meta`.

If the version does not match, rotter replies with `-32022` (`data.supported` lists the usable
versions).
A client that knows only the old `initialize` gets `-32601`.
The error message names the supported version.

stdout has only MCP messages.
After stdin closes, rotter answers the requests that it already read, and then stops.
After 10 minutes, it cancels each request that has no answer yet.

The client starts the MCP server.
The read limits and the sandbox of the host do not apply to it.
Therefore the tool reads only a repository whose top-level directory is in a `--root`.
You can repeat `--root`.

If you give no `--root`, the root is the repository of the working directory.
This includes its git directory when that directory is outside the top level (for example a
submodule or `--separate-git-dir`).
If git finds no repository there in 5 seconds, the root is the working directory itself.
This is also true if git finds another git directory from the top level, or none.

Rotter first resolves `directory` to the real path.
It makes sure that the path is in a root.
Only then does rotter run git there.
The git directory of the repository must also be in a root.
The common git directory must be in a root too.
(`commondir` can point an ordinary `.git` at another repository.)

There is one exception: a linked worktree that its main repository registered for this worktree.
All these conditions must be true:

- The registration is under `worktrees/` in the main repository.
- Its `gitdir` file points back to this worktree.
- The `.git` of the worktree is a regular file.

If `--root` points to a subdirectory of a repository, that repository is not in scope.
During extraction, rotter makes sure that it still reads the repository that it checked.

This boundary keeps the model away from a repository outside the scope.
It is not a sandbox.
Another program can change the file system in the root at the same time.
This program can still swap the path between the check and the read.
The common git directory of a linked worktree is also not in the check.

The check looks only at the location of the top level, of the git directory and of the common git
directory.
It does not look at the content of the git directory.
Assume that `objects` or `refs` in it are symbolic links that point outside the root.
Or assume that `objects/info/alternates` points to an object store outside the root.
Then git still reads the data of the outside repository.

The index is also in the git directory.
Assume that someone rewrites the index to list a path such as `../x`.
Rotter itself does not read that path.
But `git diff` in the worktree and base modes still queries that path, and can even read it.
Therefore the report can show if a file outside the root exists.
It can also show how similar that file is to a file in the tree.

The text of an error can show lines of a file outside the root.
This file can be any text file that the server can read, not only a file of a repository.
Assume that `info/grafts` in the git directory is a symbolic link to such a file.
Then git quotes lines of that file on stderr as bad graft data.
If that git command then fails, the `extract` tool returns this stderr text to the model.
A call can make git fail, for example with a pathspec that git does not accept.

A symbolic link at `objects/info/alternates` can show lines in the same way.
`include.path` in the `config` file of the git directory can also name such a file.
Then the error can show names from the file, for example the name in the line `TOKEN=value`.
If the file has git configuration syntax, the error can also show values from it.
These are examples, and other files in the git directory can possibly have the same effect.

| Feature | Content |
| --- | --- |
| `server/discover` | The supported versions, the `tools` and `prompts` capabilities, and the usage instructions |
| tool `extract` | It is read-only and uses the same code as `rotter extract`. The parameters are `mode`, `base`, `directory`, `include_untracked`, `paths`, `lang` and `no_config`, and `mode` is staged, worktree, base or full. The default of `directory` is the working directory of the server. The report is in `structuredContent` and also the first text content. The notes that the CLI prints to stderr come after it. An invalid parameter value or an extraction error gives a result with `isError: true`. |
| prompt `rotter-comment-review` | The review skill that matches this binary (the same as `rotter --skill`). In front of it is a section that maps the CLI flags to the tool parameters and the exit statuses to the results. |

The lists and the discover results have `ttlMs` and `cacheScope: "public"`.

With `notifications/cancelled`, the client can cancel a request that runs or waits in the queue.
Then rotter does not reply to it.
If the request waits in the queue, it does not run.

If the request is an extract that runs, it skips the files that did not start.
It reads no other file side, but it completes the parse of the sides that it already read.
It stops a git child process that runs.
Rotter ignores a cancellation for a request that it already answered or that does not exist.

This is an example of a client configuration (the client must support the protocol 2026-07-28):

```json
{ "mcpServers": { "rotter": { "command": "rotter", "args": ["mcp", "--root", "/path/to/repo"] } } }
```

## Agent integration

The binary includes the skill.
It is not necessary to install or update the skill separately.
`rotter --skill` prints the review skill that matches this version.

```sh
rotter integration install claude     # adds a Stop hook to settings.json of Claude Code
rotter integration install grok       # writes hooks/rotter.json of Grok Build
rotter integration install copilot    # writes hooks/rotter.json of GitHub Copilot CLI
rotter integration install codex      # experimental: adds a Stop hook to hooks.json of Codex
rotter integration install droid      # experimental: adds a Stop hook to hooks.json of Factory Droid
rotter integration install pi         # experimental: writes extensions/rotter-review.ts of Pi
rotter integration install letta      # experimental: writes mods/rotter-review.js of Letta Code
rotter integration install opencode   # experimental: writes plugins/rotter-review.js of OpenCode
rotter integration status             # state of each host, compatibility check and trust check of the binary
rotter integration uninstall claude
rotter integration uninstall grok
```

15 hosts are in scope.
The table shows the status, the environment variable of the directory with its fallback, and the
install command.
An experimental host has `support` = `experimental` in `status`.
For an experimental host, the rotter author did not run rotter on the real host (see the command
list above).

| Host | Status | Directory: environment variable → fallback | Install command |
| --- | --- | --- | --- |
| claude | shipped | `CLAUDE_CONFIG_DIR` → `~/.claude` | `rotter integration install claude` |
| grok | shipped | `GROK_HOME` → `~/.grok` | `rotter integration install grok` |
| codex | experimental | `CODEX_HOME` → `~/.codex` | `rotter integration install codex` |
| copilot | shipped | `COPILOT_HOME` → `~/.copilot` | `rotter integration install copilot` |
| droid | experimental | no variable → `~/.factory` | `rotter integration install droid` |
| pi | experimental | `PI_CODING_AGENT_DIR` → `~/.pi/agent` | `rotter integration install pi` |
| letta | experimental | no variable → `~/.letta` | `rotter integration install letta` |
| opencode | experimental | `OPENCODE_CONFIG_DIR` → `$XDG_CONFIG_HOME/opencode` → `~/.config/opencode` | `rotter integration install opencode` |
| omp | not supported: not yet supported (TODO) | — | stops with an error, exit status 2 |
| kilo | not supported: not yet supported (TODO) | — | stops with an error, exit status 2 |
| hermes | not supported: not yet supported (TODO) | — | stops with an error, exit status 2 |
| mastracode | not supported (see below) | `~/.mastracode` (no variable) | stops with an error, exit status 2 |
| devin | not supported (see below) | `XDG_CONFIG_HOME` → `~/.config/devin` | stops with an error, exit status 2 |
| cursor | not supported (see below) | `CURSOR_CONFIG_DIR` (without hooks) → `~/.cursor` | stops with an error, exit status 2 |
| antigravity-cli | not supported (see below) | `~/.gemini/config` (no variable) | stops with an error, exit status 2 |

The agents of China-based vendors (kimi, qwen, qodercli) are out of scope on purpose.
They are not in the table above.
They are also not in the host list of `status`, `install` and `uninstall`.

The hook commands of the two hosts are `'<absolute rotter path>' hook claude-stop || true` and
`… hook grok-stop || true`.
Assume that you remove the binary, or that you replace it with an older version that does not know
the subcommand.
Even then, the hook command does not force the host to continue with exit status 2.
Each `rotter hook <any name>` ends with exit status 0.
For an unknown name, rotter writes only a note on stderr.

`timeout` is `max(60, parse_timeout_seconds + 30)`.
**After you change `parse_timeout_seconds`, run install again.**
If you do not run install again, `detail` of `status` shows `installed (timeout N, expected M)`, and
`state` is `mismatch`.
Before install, rotter checks the binary itself:

- The binary and each directory above it must belong to the user or root.
- The binary and these directories must not be writable by the group or by other users.
- The path must not contain `$`, `` ` ``, NUL or a newline. (Grok expands `$VAR` in the command.)

If a check fails, the exit status is 2 and rotter writes no file.
`executable` of `status` also shows it (`trusted: false`).
If the host directory is in a git working tree, install always stops with an error.
A checkout or a commit can change the hook.

`git` of `status` shows the git that the hook will use.
If no usable git exists, it shows the reason.
The exact form of the ownership and the sources for each host are in the
[host contract](docs/hosts.md).

Claude Code:
`install` adds the command above to `hooks.Stop` in `$CLAUDE_CONFIG_DIR/settings.json`.
The default is `~/.claude/settings.json`.
Before the change, rotter backs up the original content as `settings.json.rotter-bak` (mode 0600).

A repeated run does not add the entry again.
If the binary path, the timeout or the command form changed (the old form has no `|| true`), rotter
rewrites the first rotter entry where it is. It also removes the other rotter entries.
Other hooks do not move.
Rotter does not change other settings and other hooks.

`uninstall` removes every rotter entry of Claude Code, as install does:

- the current entry of this binary
- the old form of this binary without ` || true`
- the entries of other rotter binaries (the path ends with `/rotter`)

It also deletes `settings.json.rotter-bak`, even if you never installed the Claude integration.
It deletes only a regular file.
It keeps a symbolic link or any other type, and gives a note.

Rotter replaces `settings.json` atomically through a temporary file.
The temporary file has the mode 0600 and rotter does not follow symbolic links for it.
Rotter keeps the original permissions.

`settings.json` itself has these conditions:

- It must be a regular file. A symbolic link or a FIFO is an error.
- It must belong to the user.
- It must not be writable by the group or by other users. Otherwise rotter stops with an error
  that tells you to run `chmod go-w`.
- It must not contain a duplicate key. Otherwise rotter does not rewrite it.
- It must not contain a number whose value changes in a rewrite, such as a fraction with too many
  digits. Otherwise rotter does not rewrite it.

The `CLAUDE_CONFIG_DIR` directory must already exist.
Rotter does not create it.
An entry of rotter has the form `'<path>' hook claude-stop || true`, or the old form without
` || true`.
The path is this binary, or it is another absolute path that ends with `/rotter`.
Rotter does not change other entries.
`uninstall` removes only a group that rotter emptied itself.

Before it writes, rotter reads the file again.
If someone changed the file in the meantime, rotter gives up.

Grok Build:
The home of Grok is `$GROK_HOME` if it is an absolute path.
Otherwise it is `$HOME/.grok`.
Rotter ignores a relative `GROK_HOME`.
If both are missing, the exit status is 2.

The home must already exist.
Rotter resolves the path layer by layer with the same trust check as for the configuration file.
After that, the home and the `hooks/` directory in it must be directories that belong to the user
(rotter does not accept root).
The group and other users must not be able to write to them.

If `hooks/` does not exist, rotter creates it with the mode 0700.
Rotter does not create the parent directories.

`install` writes `hooks/rotter.json`.
Rotter owns this file completely.
It follows the design of `herdr.json` of herdr, and rotter makes no backup.
The content is exactly
`{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"…","timeout":N}]}]}}`.

Rotter first deletes a leftover regular file with the name `rotter.json.rotter-tmp`.
Then it creates `rotter.json.rotter-tmp` with `create_new` and `O_NOFOLLOW` and exactly the mode
0600.
The name does not end with `.json`, so Grok does not load it.
Then rotter renames the file to `rotter.json`.

An existing `rotter.json` can have one of these problems:

- It is a symbolic link or not a regular file.
- It does not belong to the user.
- It is writable by the group or by other users.
- It is not in the format above (it has extra `env`, `matcher`, other events and so on).

In each case, install and uninstall both stop with exit status 2 and keep the original file.
Before rotter writes or deletes, it reads the file again.
If the content changed after the check, install and uninstall also stop with exit status 2 and
keep the file.
They do the same if a file that did not exist appears.
After the second read, a very small window remains.
For the details, see the [host contract](docs/hosts.md).

`uninstall` deletes only a file that passes the checks above.
If the file does not exist, it shows `not installed`.

Codex (experimental):
The file is `$CODEX_HOME/hooks.json`.
The default is `~/.codex`.

The merge method is the same as for Claude (the backup is `hooks.json.rotter-bak`).

Codex runs only the hooks that you trusted in `/hooks`.
After install or update, trust the hook one time in `/hooks`.
`status` also reminds you and shows `[features] hooks`.

Copilot CLI:
The file is `$COPILOT_HOME/hooks/rotter.json`.
The default is `~/.copilot`.
Rotter owns this file, and the rules are the same as for Grok.
The content is `{"version":1,"hooks":{"agentStop":[{"type":"command","bash":"…","timeoutSec":N}]}}`.

Factory Droid (experimental):
The file is `~/.factory/hooks.json`.
There is no directory variable.
The merge method is the same as for Codex.

If `settings.json` or `settings.local.json` still declares `hooks` and `hooks.json` does not exist,
rotter stops with an error.
It does not create `hooks.json`, because Droid reads those hooks only when there is no `hooks.json`.

Rotter does not support mastracode, devin, cursor and antigravity-cli now.
`status` lists the reason.
The fields, the sources and the reasons for no support of each host are in the
[host contract](docs/hosts.md).

Pi, Letta Code and OpenCode (experimental, shim hosts):
These three hosts have no hook of the command type.
They load only code.
Therefore rotter writes a shim: a small program that it owns.
The files are:

- Pi: `$PI_CODING_AGENT_DIR/extensions/rotter-review.ts`. The default is `~/.pi/agent`. Rotter
  ignores a relative variable.
- Letta: `~/.letta/mods/rotter-review.js`. The loader of Letta does not read a directory variable.
- OpenCode: `$OPENCODE_CONFIG_DIR/plugins/rotter-review.js`. If there is no variable with an
  absolute path, the directory is `$XDG_CONFIG_HOME/opencode`. If that is also not available, it is
  `~/.config/opencode`. OpenCode loads both directories.

The host directory must already exist.
If `extensions/`, `mods/` or `plugins/` does not exist, rotter creates it with the mode 0700.
The shim has exactly the mode 0600.
Rotter makes the shim from an embedded template.
The template has only two variables:

- The binary path. It is in one place as a JSON string literal. It must not contain control
  characters, U+2028, U+2029, `$` or `` ` ``.
- The timeout, `max(60, parse_timeout_seconds + 30)`. Pi and Letta wait for the handler, so rotter
  limits this timeout to 120 seconds for them. OpenCode does not wait, so its timeout has no limit.

Only a file that is byte for byte the same as the output of any template version that rotter shipped
is a file of rotter.
Other content is "foreign code at rotter's path".
Install and uninstall both stop with exit status 2 and keep the file.

Before rotter writes or deletes, it reads the file again.
If the content changed after the check, install and uninstall also stop with exit status 2 and
keep the file.
They do the same if a file that did not exist appears.
After the second read, a very small window remains.

The shim runs at one of these events:

- `agent_before_settle` of Pi, only when the run is `completed`.
- `turn_end` of Letta, only when `stopReason` is `end_turn`.
- `session.idle` of OpenCode. The shim handles only a top-level session that has no `parentID`.
  The last message must be an assistant message that ended the turn in the normal way.
  That message has these properties:
  - It has no error.
  - It finished.
  - It meets the condition under which OpenCode ends its loop (see
    [docs/hosts.md](docs/hosts.md)).

At the event, the shim runs `rotter hook <host> --timeout <n>` directly with `child_process.spawn`.
It does not use a shell, `exec` or `spawnSync`.
stdin has only `session_id` and `cwd`, and in OpenCode `undelivered` after a request that did not
reach the session.
The environment has only PATH and LANG (the shim does not pass `process.env`).

The shim ends silently in these cases:

- stdout is more than 64 KiB.
- stdout is not JSON.
- `continue` is not a string.
- The timeout expires (the shim kills the whole process group).
- Any error occurs.

For each session, the shim runs only one rotter process at a time.
Assume that descendant processes keep stdout open after rotter ends.
Then the shim kills the process group of rotter and closes stdout, so the reply does not wait for
the timeout.
The shim does not kill a descendant process that opened its own session and left the group.
Rotter itself is responsible for the limit of consecutive requests for each session.

Rotter replies with `{"continue":"…"}`.
The shim uses it in one of these ways:

- Pi: the shim adds it as a `custom_message` and asks for one continuation.
- Letta: the shim uses it as the continuation message.
- OpenCode: the shim sends a **visible new user message** with `client.session.promptAsync`. The
  content has only a fixed text, the count, the cwd and the quoted binary path. It has no report
  content and no file names.

Before the shim sends the OpenCode message, it releases the one-at-a-time mark of the session.
Therefore, when the injected turn ends, the shim passes it to rotter to count as usual.

For these three hosts, rotter takes HOME from the password database and always ignores XDG_*,
ROTTER_* and TMPDIR.
See the env-injectable section of the [host contract](docs/hosts.md).
`--timeout` can only make the run time shorter.

Trust:
The shim loads automatically each time the host starts, and it runs in the host process.
The host does not ask.
A person who can rewrite the shim can already rewrite the host configuration of the user and the
other extensions, mods and plugins.
Therefore rotter adds no other protection.
The project plugin of OpenCode in `.opencode/plugins/` already runs any code in the same process.

The release binary of Pi (compiled with Bun) reads the `.env` of the working directory.
This can change the PATH that the Pi process and the shim see.
The git selection rules still limit PATH.
Rotter does not get the other variables.

Compatibility:
By default (`[compat.claude] hooks = true`), Grok also runs the hooks in `~/.claude/settings.json`
(a fixed path).

`status` checks `$HOME/.claude/settings.json` in read-only mode.
If the file contains an entry of rotter, `compat` is `found`.
Then `detail` is
`found a Claude entry that Grok's Claude compatibility can pick up (whether compat is enabled was not checked)`,
a space, and the path of `settings.json` in parentheses.

If rotter cannot read the file, or the file is unusual (mode 0000, a FIFO and so on), `compat` is
only `unknown`.
This does not make `status` fail.
`status` does not check the real setting of `GROK_CLAUDE_HOOKS_ENABLED` or `[compat.claude]`.

Assume that you installed the Claude integration and the compatibility of Grok is on.
Then the Grok integration is optional.
If you do not want the two to overlap, uninstall one, or turn off the Claude compatibility of Grok.
If you turn on both, rotter asks for the same report only once (see the deduplication below).

Each time the host wants to end a turn, `rotter hook claude-stop` or `rotter hook grok-stop` runs
`rotter extract --worktree --include-untracked` in the working directory of the session.
If a changed unit relates to a comment, the hook returns `decision: "block"`.
This asks the agent to review according to `rotter --skill`:

- Report a contradiction between a comment and the code.
- Delete a comment that the agent added or changed in this task and that is not necessary.
  If the agent cannot be sure that it changed the comment itself, it only reports the comment.

The hook never blocks a continuation that a hook caused (`stop_hook_active` or `stopHookActive`).
Therefore there is at most one more review in each turn.

If `reason` exists and is not `end_turn`, the hook does not block and does not run git.
An example is `channel_closed` or `shutdown` when a Grok session ends.
Grok ignores the decision in these cases.

The session of the Grok hook is from `sessionId`.
The working directory is from `cwd`, or from `workspaceRoot` if there is no `cwd`.
It must be an absolute path and must not contain control characters.
Otherwise rotter does nothing.
Rotter does not print `reason` and `lastAssistantMessage`.

The hooks of claude and codex show a message that does not block, with `systemMessage`.
Grok has no `systemMessage`.
The stdout of the Grok hook is only the decision JSON or empty.
The note goes to stderr, and Grok shows it only on failure.
Therefore rotter does not mark the note as given, and it writes the note each time.

`hook claude` and `hook grok` are the same hook as `hook claude-stop` and `hook grok-stop`.
For each host, the hook asks for at most two reviews in a row in each session.
The next time is silent, and the count goes back to zero.
A Stop that asks for no review also resets the count.

If rotter cannot read or write the count, it never asks for a review.
It does the same if there is no usable session id (fail closed).

Deduplication:
The state is in `${XDG_STATE_HOME:-~/.local/state}/rotter/`.
You can change it with an absolute `ROTTER_STATE_DIR`.
If there is no usable absolute path, rotter does not deduplicate.
Then rotter also cannot count the loop limit, so it does not ask for a review.

Each host has one field for its last block in each session (`claude-stop/` and `grok-stop/`).
Its content is a fingerprint of the top-level path of the repository and of the report content.
The path is from `git rev-parse --show-toplevel`, not the original cwd.
If the report is the same as the field of any host, rotter does not ask again.

Rotter updates the field of the host that issued the block only after it writes the JSON that
blocks to stdout and flushes it.
Therefore the native Grok hook and the Claude-compatible entry ask only once for the same report.
Assume that the two get different reports because their timeouts are different.
Then each asks once, and after that neither asks again.
Assume that the report changes and then goes back to the earlier content.
Then rotter can ask one more time, unless the last block of the other host was exactly this report.

Rotter keeps the notes that do not block separately.
These are the configuration notes, the note that rotter cannot analyze some changed files, and
the extraction failure.
They are in `claude-stop-notes/` and `claude-stop-errors/`.
Rotter compares only with the most recent note.
They have no relation to the fields above.

If two hooks run at the same time, rotter can sometimes ask twice for the same report (this is
acceptable).

The overall soft time limit of the hook is
`min(timeout calculated from the current configuration, timeout of the installed entry) − 15 seconds`.
To find the timeout of the installed entry, the Claude hook reads only the user-level settings.json.
It does not read the project, local or managed settings, so the estimate can be too long.
The Grok hook reads `hooks/rotter.json`.
It does not follow symbolic links, and a FIFO does not make it hang.
If it cannot read the file, it uses the Grok default of 600 seconds.

After the time limit passes, rotter marks the files that did not start as `parse_timeout`.
This covers only these steps for each file: read, diff, parse and relate.
One slow file can still run too long.
Rotter stops a git child process 5 seconds after the time limit, but not before it ran for 1 second.
The timeout of the host is the hard limit.

`|| true` makes sh the parent process of rotter.
If the host timeout kills only sh, rotter runs until the soft time limit.

The rotter author did not yet test the Grok integration in a real Grok session.
For example, the author did not test if Grok runs the Stop handlers in order.
The author also did not test how Grok ends the child process at a timeout.
For the other limits and the progress, see the [phase plan](PLAN.md).
For the source of the packages, see the [parser dependency audit](docs/parser-dependencies.md).
The original research is in the [2026-09-17 handoff](HANDOFF-2026-09-17.md).

## License

Copyright 2026 Charles Chiu.
Rotter has the [Apache License 2.0](LICENSE).
