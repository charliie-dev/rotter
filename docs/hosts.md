# Host contract (hosts)

All integration facts of each host (agent) are in one place: the table in `src/hosts.rs`. This
page records these items:

- the source of each fact
- the exact installed format
- the ownership rules
- if a project setting can inject the environment of the hook process

Before you add a host, every cell of that host on this page must have a source. If the source of
a cell is not available, apply these rules:

- For the note channel, use the default: stderr.
- For the continuation check, use the default: only the limit of rotter.
- For any other cell, mark the host as unsupported.

Host status:

- Supported: claude, grok, copilot, and the experimental hosts codex, droid, pi, letta and
  opencode. The author of rotter did not run rotter with the real programs of the experimental
  hosts. For the experimental hosts, the `support` field of `status` is `experimental`.
- Unsupported after a check: mastracode, devin, cursor, antigravity-cli.
- Marked directly as "not supported yet (TODO)": omp, kilo, hermes. The user decided this in S4,
  and the author of rotter does no more research. `status` lists the reason, and `install` exits
  with status 2. The section "Unsupported" at the end of the S2 addendum has more.
- Out of scope on purpose: the agents of China-based vendors (kimi, qwen, qodercli). They do not
  appear in any table of `src/hosts.rs`.

The author of rotter read most sources on 2026-09-29. A line with a later date names its own date.

## Summary table (S4: 15 hosts in scope)

| Host | Status | Directory | Event | timeout |
|---|---|---|---|---|
| claude | shipped | `CLAUDE_CONFIG_DIR` → `~/.claude` | Stop | 60 (conservative estimate, the documentation says 600) |
| grok | shipped | `GROK_HOME` → `~/.grok` | Stop | 600 |
| copilot | shipped | `COPILOT_HOME` → `~/.copilot` | agentStop | 30 |
| codex | experimental | `CODEX_HOME` → `~/.codex` | Stop | 600 |
| droid | experimental | no variable → `~/.factory` | Stop | 60 |
| pi | experimental (shim) | `PI_CODING_AGENT_DIR` → `~/.pi/agent` | `agent_before_settle` | shim limit 120 |
| letta | experimental (shim) | no variable → `~/.letta` | `turn_end` | shim limit 120 |
| opencode | experimental (shim) | `OPENCODE_CONFIG_DIR` → `$XDG_CONFIG_HOME/opencode` → `~/.config/opencode` | `session.idle` | shim has no limit |
| mastracode | unsupported | `~/.mastracode` (no variable) | — | — |
| devin | unsupported | `XDG_CONFIG_HOME` → `~/.config/devin` | — | — |
| cursor | unsupported | `CURSOR_CONFIG_DIR` (does not include hooks) → `~/.cursor` | — | — |
| antigravity-cli | unsupported | `~/.gemini/config` (no variable) | — | — |
| omp | unsupported: not supported yet (TODO) | — | — | — |
| kilo | unsupported: not supported yet (TODO) | — | — | — |
| hermes | unsupported: not supported yet (TODO) | — | — | — |

The reasons for "unsupported" are in the section "Unsupported" below. kimi, qwen and qodercli are
not in this table (out of scope on purpose, see above).

## Host table

| Item | claude | grok |
|---|---|---|
| Directory | `$CLAUDE_CONFIG_DIR` (must be an absolute path) → `~/.claude` | `$GROK_HOME` (must be an absolute path) → `~/.grok` |
| Install method | merge one entry into `settings.json` (MergeJson) | the file `hooks/rotter.json` that rotter owns (OwnedJson) |
| Event | `Stop` (Rotter handles only a `reason` of `end_turn`, or no `reason`) | `Stop` (Rotter handles only a `reason` of `end_turn`, or no `reason`) |
| session field | `session_id`, then `sessionId` | same (Grok sends `sessionId`) |
| cwd field | `cwd`. If it is not there, the directory of the hook process | `cwd`, then `workspaceRoot`. If neither is there, rotter does nothing |
| Continuation check | `stop_hook_active` or `stopHookActive` is `true` | same |
| Output that asks for a continuation | `{"decision":"block","reason":…}` | same |
| Note channel | `systemMessage` (rotter gives a note again only if its content changed. Without a state directory, it gives the note at each Stop) | stderr (Grok does not show it, rotter writes it every time) |
| Default timeout | the documentation says 600 seconds (field `timeout`, unit seconds). Rotter conservatively estimates 60 seconds | 600 seconds (same) |
| How the command runs | through a shell: `'<exe>' hook claude-stop \|\| true` | through a shell, and Grok expands `$VAR`: `'<exe>' hook grok-stop \|\| true` |
| Load glob | fixed file name `settings.json` | `hooks/*.json` (the temporary file `rotter.json.rotter-tmp` does not match) |
| Project can inject the environment | yes, at host level (see below) | yes, at host level (see below) |
| env-injectable treatment | no | no |

`rotter hook claude` and `rotter hook claude-stop` are the same host. The same is true for
`grok` and `grok-stop`. The host id decides the counter, the dedup field and the state directory.
The state directory keeps the names of S0:

- `claude-stop/`
- `claude-stop-notes/`
- `claude-stop-errors/`
- `claude-stop-count/`
- For grok, the names are `grok-stop…`.

Only the fingerprints that S0 recorded are not valid now, because the hash is different. The hook
can thus repeat each recorded note and request one time in an old session.

`install` always writes `hook claude-stop` or `hook grok-stop`. A file that S0 installed is still
`installed (current)` in S1, and no migration is necessary.

## Ownership

MergeJson (`settings.json` of claude): An entry belongs to rotter if all three conditions are true:

- Its `command` is `'<absolute path>' hook claude-stop || true`, or the same command without
  ` || true` (the form before S0).
- The path is in the quoted form that rotter writes (Rotter writes `'` as `'\''`). Rotter restores
  the path character by character. When rotter quotes the restored path again, the result must be
  the same string.
- The path is the current binary, or it ends with `/rotter`.

Rotter sorts each entry into one of these cases:

- The path is the current binary: the entry is current. If the timeout is the same, the state is
  `installed (current)`.
- The path is the current binary, but the command has no ` || true` (the form before S0): the entry
  is a mismatch. `status` shows `older command`, and `install` rewrites the entry.
- The command has the same shape but another absolute path that ends with `/rotter`: the entry is
  for another rotter binary. `status` shows `installed for another binary`. `install` replaces the
  entry with a current entry.
- Every other entry is a foreign entry. Two examples are `'/x/rotter-proxy' hook codex` and
  `'/opt/rotter-dev' hook claude-stop || true`. `install` and `uninstall` do not touch it.

`uninstall` removes every entry of rotter in the three cases above, not only the entry of the
current binary. `install` also replaces all of them.

The merged file must be a regular file, owned by the user, and not writable by the group or by other
users. If it is not, rotter stops with an error and gives the note `chmod go-w`. The directory must
already exist and must pass the trust check. Rotter does not create it.

Before a rewrite, rotter makes these comparisons:

- It parses the file in a strict mode. This mode does not accept duplicate keys. If the file has one,
  rotter stops with an error. This stops a silent merge of the duplicate keys of other tools.
- It compares the decimal value of each number with the value that serde_json writes. If one is
  different, rotter stops with an error.
- It compares the result of the strict parse with the result of a new serialization with serde_json
  (compared as JSON values). If the two are different, rotter stops with an error. This is an extra
  safeguard: no known file passes the first two comparisons and fails this one.

Before the rename, rotter reads the file again and compares it byte for byte. If the file changed
after the first read, rotter does not write. A very small window remains between the second read and
the rename. `uninstall` removes only the groups that rotter emptied. It keeps the groups of other
tools that were already empty.

OwnedJson (`hooks/rotter.json` of grok): The content is exactly
`{"hooks":{"Stop":[{"hooks":[{"type":"command","command":C,"timeout":N}]}]}}`. C is
`'<absolute path>' hook grok-stop || true`. N is a positive integer. Any other content is not a file
of rotter.

OwnedJson and the shim (OwnedShim, see below) also keep the bytes that rotter read at the time of
validation:

- Before the rename, `install` reads the file again and compares it byte for byte. A file that did
  not exist must still not exist.
- Before the unlink, `uninstall` reads the file again and compares it.
- If the file appeared or changed after the validation, rotter does not write or remove it. It keeps
  the original file.
- A very small window remains between the second read and the rename or unlink.

Before the write, both methods stop with an error if the host directory is in a git work tree (see
"The work tree check of install" below).

## Can project settings inject the hook environment

claude: The `.claude/settings.json` file of a project can set environment variables of the session
with `env`. These variables also go to the hook process. But Claude loads this file only after the
user trusts the workspace. At that time, the hooks of the project can already run any command. For
this reason the exposure is at host level, and rotter has no env-injectable treatment for it:

- The git resolution rules below handle PATH.
- HOME, XDG_*, TMPDIR and other directories still go through the trust check of each level in
  `resolve_trusted`.

Sources (read again on 2026-09-29):

- <https://code.claude.com/docs/en/hooks.md>. It gives these facts:
  - The Stop input has `session_id`, `cwd` and `stop_hook_active`.
  - The output `{"decision":"block","reason"}`.
  - `systemMessage` is a general field.
  - The shell form runs with `sh -c` and expands variables.
  - The unit of `timeout` is seconds, and the default of a command hook is 600.
- <https://code.claude.com/docs/en/settings.md> (`CLAUDE_CONFIG_DIR` replaces `~/.claude`).
- <https://code.claude.com/docs/en/env-vars.md> (the `env` block of settings. The project and local
  settings cannot set `CLAUDE_CONFIG_DIR`).

Other hosts also run the hooks in `~/.claude/settings.json`:

- Grok (see below).
- Devin CLI (it reads `~/.claude/settings.json` by default).
- Cursor (third-party hooks).

On these hosts, the claude entry of rotter has the same loop limit and the same shared dedup. Cursor
puts the input after the command as a here-document (see cursor below). Then the rotter before
`|| true` does not get the input and ends silently.

grok: The environment of the hook process is the environment of the Grok process and the `env` of
the handler. The file of rotter does not have `env`, and the strict format does not accept it.
These files run only with folder trust:

- the `.grok/hooks/*.json` files of the project
- the Claude-compatible `.claude/settings.json` of the project

The documentation of `session.load_envrc` says that it injects `.envrc` into the bash tool. The
documentation does not say if `.envrc` also goes into the hook process. For this reason rotter
treats it as an exposure at host level, as for claude. Sources:

- `$GROK_HOME/docs/user-guide/10-hooks.md` (Hook Locations, Environment Variables)
- `05-configuration.md`
- `26-config-reference.md` (`session.load_envrc`)

On 2026-09-29, the author of rotter checked again with the same set of documents that comes with
the local grok 1.0.41.
These facts agree with the table above:

- `stopHookActive`
- `reason` is `end_turn`, `channel_closed` or `shutdown`
- the default of `Stop` is 600 seconds
- a project hook runs only with folder trust

## Choice of git (all hosts and modes)

Before each run of git, rotter does these steps:

1. Rotter gets the physical path of the cwd with realpath. If this fails, the hook is silent and
   the CLI exits with status 2. Then rotter goes up and finds the topmost ancestor that has a `.git`
   entry (a file or a directory).
   - The excluded trees are the physical cwd and that ancestor. Rotter records them as
     `(st_dev, st_ino)`.
   - A symbolic link, a firmlink and a path with different letter case all point to the same
     identity.
   - In hook mode, if there is no `.git` at all in the cwd or above it, rotter does not run any
    git.
2. A PATH entry must meet all these conditions:
   - It is an absolute path.
   - It passes `resolve_trusted`.
   - It is a directory after the resolution.
   - It does not contain `:`.
   - Neither the entry nor any of its ancestors is an excluded tree.
3. A candidate `git` must pass `trusted_file`. The resolved real path decides the result.
   - The file name must be `git`. Rotter does not accept the symbolic links of shims such as mise
     and asdf.
   - The directory of the file must also not be in an excluded tree.
   - Rotter opens the file with `open_regular`. It uses the fstat of that descriptor to make sure
     that these conditions are true:
     - The file belongs to the user or to root.
     - The group and other users cannot write to the file.
     - The file is executable.
   - Then rotter reads the first bytes. On macOS, it accepts only Mach-O and a universal binary with
     `nfat_arch` in 1..=20. (In a Java class file, the same field is a version number ≥ 45.) On
     Linux, it accepts only ELF.
   - Rotter skips a `#!` script, a file that it cannot read and a file of less than 4 bytes. Then it
     continues the search.
   - Rotter never runs a candidate to decide.
4. Rotter runs the checked resolved path.
   - Rotter makes a private scratch directory (0700) before `git version`. It is the TMPDIR of each
     git child process.
   - Rotter stops if the top level that `toplevel` reports contains the selected git or a PATH
     entry of the child process. This can occur when GIT_DIR, `core.worktree` or a gitfile put the
     work tree in a place that the `.git` search did not find. In hook mode the hook is silent. In
     the CLI the exit status is 2.

If rotter finds no usable git, the hook is silent. `rotter extract` exits with status 2, and the
message lists the skipped candidates and the reasons. The field `git` of `integration status` also
shows them.

Remaining risks:

- A native dispatcher that selects a program by the cwd still passes. An example is the native shim
  of proto.
- The `/usr/bin/git` of Apple selects the real git through xcode-select. Hook mode does not send
  `DEVELOPER_DIR`.
- The main checkout of a linked worktree is not in the excluded trees.
- A dotfiles repository such as `~/.git` excludes all PATH entries under home. Because of this,
  rotter can find no git. The hook is silent, and `rotter extract` exits with status 2 and names
  the excluded repository.

## The git environment in hook mode

In hook mode, each git child process starts with `env_clear()`. Then rotter sets only these
variables:

- PATH (the entries that passed the checks above)
- HOME
- `LANG=C`
- `LC_ALL=C`
- TMPDIR (the private scratch directory, not the temp root itself)
- For a repository call: `GIT_OPTIONAL_LOCKS=0`, `GIT_NO_LAZY_FETCH=1` and `ROTTER_EMPTY_VALUE=`
- When necessary: `GIT_INDEX_FILE` and `GIT_CEILING_DIRECTORIES`

The cwd is `/`, and each call gives the directory with `-C`.

Rotter does not send these variables:

- the loader variables (`DYLD_*`, `LD_*`)
- `DEVELOPER_DIR`
- `SDKROOT`
- `TOOLCHAINS`
- XDG_*
- any inherited GIT_*

If XDG_CONFIG_HOME is absent, git reads `$HOME/.config/git/config`. The CLI `extract` keeps the
environment of the user, with these changes:

- TMPDIR is the scratch directory.
- For each call in a repository, rotter sets `GIT_OPTIONAL_LOCKS=0`, `GIT_NO_LAZY_FETCH=1` and an
  empty `ROTTER_EMPTY_VALUE`.
- For the calls that read the index, it sets `GIT_INDEX_FILE`. For the comparison of two files, it
  sets `GIT_CEILING_DIRECTORIES`.
- The comparison of two files (`git diff --no-index`) does not get `GIT_DIR`, `GIT_WORK_TREE` and
  `GIT_COMMON_DIR`.

## The work tree check of install

A checkout, a pull or a commit can change or publish a hook file in a git work tree. To ignore the
file does not move it out of the work tree. For this reason `install` stops with an error when the
host directory is in a git work tree. It suggests two actions: move the host directory out of the
work tree, or point the environment variable to another place. (`~/.config` is often a dotfiles
repository.)

Rotter does these steps:

1. It does the physical `.git` search first. This search does not use git. If there is no `.git`
   above the directory, rotter installs the file and does not run git.
2. If there is a `.git`, rotter runs `rev-parse --show-toplevel` from `/`. It uses the same git
   choice and the same isolated environment. The environment has no inherited GIT_*. For this
   reason `GIT_CEILING_DIRECTORIES`, `GIT_DIR` and `GIT_WORK_TREE` of the parent process cannot
   hide the work tree.
3. Only a clear "not a git repository" error from git means that the directory is outside a work
   tree.
4. Rotter stops the installation in these cases:
   - It finds no git.
   - Git reports dubious ownership.
   - The run times out (10 seconds).
   - The output is not UTF-8.

## Loop limit

For each host and each session, rotter asks for a review at most 2 times in a row. The next Stop
that normally asks for a review becomes silent. This silent Stop, like any Stop that did not ask,
resets the count to zero.

The count is in `<state>/<hook>-count/<session>`:

- Rotter opens the file with O_NOFOLLOW in the state directory that passed `resolve_trusted`.
- Rotter locks it with `flock(2)`.
- Rotter rewrites it in place on the same descriptor (no rename, no unlink).
- For this reason parallel Stops read and write in order, and rotter loses no count.

The dedup field (`<state>/<hook>/<session>`) and the record of notes that rotter already gave
(`<state>/<hook>-errors|notes/<session>`) use the same checks:

- The state directory passed `resolve_trusted`.
- The user owns the subdirectory, and the group and other users cannot write to it. A new
  subdirectory has mode 0700.
- Rotter opens the file with O_NOFOLLOW and O_NONBLOCK. For this reason a FIFO does not make the
  hook hang.
- The file must be a regular file, owned by the user, and not writable by the group or by other
  users.
- If a check fails, rotter does not read and does not write.

The limit always fails closed. Rotter does not ask for a review in these cases:

- There is no usable state directory.
- Rotter cannot read the count, or the content of the count is damaged.
- Rotter cannot write the count.
- The session id is missing, is empty, is `.` or is `..`.
- The file name that rotter makes from the session id is longer than 255 bytes. Rotter writes each
  byte outside `[A-Za-z0-9._-]` as `%XX`. For this reason a session id of 86 `/` characters is
  already too long.

If rotter cannot open, read or write the counter, the hook is not silent. Examples are a state
directory that the group can write, and a count that is damaged. The hook gives the note "review
request withheld" and the reason. It uses the channel in which the host shows messages. It gives
this note at each Stop, because the directory that keeps the dedup record can also be broken.

Other facts:

- No signal is available for "a new user turn". The prompt that rotter injects also looks like a
  user message.
- With the Claude compatibility of Grok, the native grok handler and the compatible claude handler
  each have their own counter. The native handler skips a Stop with `stopHookActive`. For this
  reason a chain of continuations has at most about 3 requests. The design accepts this.
- On a file system that ignores letter case (the default on macOS), two ids that differ only in
  ASCII letter case share one count and one record.

## env-injectable hosts

`Sources` is the only source of the home, config, state, cache and temp directories and of PATH on
the hook path. An env-injectable host uses `Sources::injectable` instead:

- HOME comes from the password database (`getpwuid_r`). `pw_dir` must be an absolute path. If it is
  not, there is no base. The hook prints a note on stderr and does not ask for a review.
- The config, state and cache directories use the default places under HOME.
- The temp root is always `/tmp`. It still goes through `resolve_trusted` and the private scratch
  check. Rotter does not use the Darwin function `confstr(_CS_DARWIN_USER_TEMP_DIR)`, because, when
  it fails, it reads TMPDIR instead.
- Rotter ignores HOME, XDG_*, ROTTER_* and TMPDIR in the process environment.

No environment variable, argument or file can change this behavior.

## S2 host contract addendum

The source of each cell is at the end of its section. "Through a shell" means that the host gives
the `command` string to a shell. For this reason rotter writes `'<exe>' hook <host> || true`. The
path of the binary must not contain `$`, `` ` ``, NUL or a newline.

The shipped hosts (claude, grok and copilot, the three hosts that are not experimental) read the
project-level hook settings and run the commands in them. For this reason, if a project can change
the hook environment, it can already run commands directly. This is an exposure at host level, and
rotter has no env-injectable treatment for it. (PATH still goes through the git choice rules.)

### codex (experimental)

| Item | Content |
|---|---|
| Directory | `$CODEX_HOME` (Rotter uses only an absolute path. Codex also accepts a relative path and canonicalizes it) → `~/.codex` |
| Install method | MergeJson: `hooks.json`, `{"hooks":{"Stop":[{"hooks":[H]}]}}`. H is `{"type":"command","command":C,"timeout":N}` |
| Event | `Stop` (does not support a matcher) |
| Input | `session_id`, `cwd` (always there, and the hook process starts in it), `stop_hook_active`, `turn_id`, `transcript_path` and `last_assistant_message` (Rotter reads neither). There is no field for the stop reason |
| Continuation check | `stop_hook_active` is `true` |
| Continuation request | `{"decision":"block","reason":…}`. Exit status 2 also continues. Codex only records any other non-zero status as a failure |
| Note channel | `systemMessage` (Stop supports it, and Codex shows it as a warning) |
| timeout | `timeout`, unit seconds, default 600 |
| How the command runs | through a shell: `$SHELL -lc <command>` (`$SHELL` comes from the environment of Codex. If it is absent, `/bin/sh`. A setting can give another shell) |
| Environment | a snapshot of the environment of the Codex process (`std::env::vars_os`), not a project setting. The `.codex/config.toml` of a project can change only the shell, and a project hook can already run commands: host level |
| Load | fixed file name `hooks.json` (and `[hooks]` in `config.toml`). Codex does not load `hooks.json.rotter-tmp` and `.rotter-bak` |
| Activation | `[features] hooks` is on by default (old name `codex_hooks`). A hook that is not managed runs only after the user trusts it in `/hooks`. Codex records the trust with the hash of the hook content and with "source + event + group index + handler index" |

Ownership is the same as for claude: the `command` is exactly
`'<absolute path>' hook codex || true`. Other forms, for example `'/x/rotter-proxy' hook codex`,
are foreign entries.

Codex records the trust on the index. For this reason `install` does these actions:

- It rewrites the first rotter entry in its place.
- It removes the other rotter entries.
- Only if there is no rotter entry, it adds one group at the end.

`uninstall` removes only the groups that rotter emptied. (The group of rotter is usually the last
one, so its removal does not change the position of other hooks.) The rewritten entry has a
different hash, and Codex asks the user to trust it again. In the `notes` of codex, `status` shows
the state of `[features]` and reminds the user to trust in `/hooks`. Rotter does not check the trust
state and does not change the settings of Codex.

Sources:

- <https://learn.chatgpt.com/docs/hooks> (earlier developers.openai.com/codex/hooks)
- openai/codex commit `5a5a4aa79696a4c8a46dea1c9c04066b22559332`:
  - `codex-rs/utils/home-dir/src/lib.rs` (`CODEX_HOME`)
  - `codex-rs/hooks/src/engine/discovery.rs` (`hooks.json`, default 600, trust key and hash)
  - `codex-rs/hooks/src/engine/command_runner.rs` (`-lc`, environment snapshot)
  - `codex-rs/hooks/src/registry.rs`
  - `codex-rs/hooks/src/events/stop.rs` (input fields, exit status 2)
  - `codex-rs/config/src/hook_config.rs` (the field name `timeout`. `HooksFile` does not accept an
    unknown top-level key)
  - `codex-rs/features/src/lib.rs` (`hooks` is on by default)

### copilot

| Item | Content |
|---|---|
| Directory | `$COPILOT_HOME` (replaces the whole `~/.copilot`) → `~/.copilot` |
| Install method | OwnedJson: `hooks/rotter.json`. The content is exactly `{"version":1,"hooks":{"agentStop":[{"type":"command","bash":C,"timeoutSec":N}]}}` |
| Event | `agentStop` (a camelCase event, and the input is camelCase) |
| Input | `sessionId`, `cwd`, `stopReason` (`end_turn`), `stop_hook_active`, `timestamp`, `transcriptPath` (not read) |
| Continuation check | `stop_hook_active` is `true`. If `stopReason` is there and is not `end_turn`, rotter does nothing |
| Continuation request | `{"decision":"block","reason":…}` (block runs one more turn and uses the reason as the prompt). Exit status 2 is only a warning. Any other non-zero status is fail-open |
| Note channel | stderr (default. The documentation has no field for a user message of Stop) |
| timeout | `timeoutSec`, unit seconds, default 30 (alias `timeout`, and `timeoutSec` has priority). Rotter writes the value of the formula in the file |
| How the command runs | the `bash` field runs with bash ("Bash commands execute as shell scripts"), and it expands `$VAR`. Rotter does not use the `exec` or `args` form |
| Environment | the documentation has no mechanism for a project setting to change the hook environment (the `env` of a handler affects only that handler). The `.github/hooks/*.json` of a repository can already run commands: host level |
| Load | `hooks/*.json` (user level). `rotter.json.rotter-tmp` does not end with `.json`, so Copilot does not load it |

Ownership is the same as the strict format of grok, with these differences:

- `version: 1` is there.
- The handlers are flat, not in a group.
- The key of the command is `bash`.
- The key of the timeout is `timeoutSec`.

Any other content is not a file of rotter. `install` and `uninstall` do not touch it.

Sources:

- <https://docs.github.com/en/copilot/reference/hooks-reference>
- <https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/use-hooks>
- <https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference>
  (`COPILOT_HOME`)

The source code of Copilot CLI is closed (npm `@github/copilot` 1.0.89 has only a native binary).
For how Copilot runs the command, this page relies on the documentation.

### droid (experimental)

| Item | Content |
|---|---|
| Directory | no documented environment variable → `~/.factory` |
| Install method | MergeJson: `hooks.json`, and the events are directly at the top level: `{"Stop":[{"hooks":[H]}]}`. H is `{"type":"command","command":C,"timeout":N}` |
| Event | `Stop` |
| Input | `session_id`, `cwd`, `stop_hook_active`, `transcript_path` (not read), `permission_mode`, `hook_event_name`. There is no field for the stop reason |
| Continuation check | `stop_hook_active` is `true` |
| Continuation request | `{"decision":"block","reason":…}`. Exit status 2 also gives stderr to Droid. Any other non-zero status does not block |
| Note channel | stderr (default. The documentation has no `systemMessage`) |
| timeout | `timeout`, unit seconds, default 60 |
| How the command runs | through a shell ("Hooks run as shell commands". The example uses `"$FACTORY_PROJECT_DIR"`) |
| Environment | the documentation has no mechanism for settings to set environment variables. The `.factory/hooks.json` of a project can already run commands: host level |
| Load | fixed file name `hooks.json`. Droid does not load `hooks.json.rotter-tmp` and `.rotter-bak` |

If `hooks.json` does not exist, Droid reads the `hooks` of `settings.json` in the same directory
(the old format, and `settings.local.json` adds to it). For this reason, if `hooks.json` does not
exist, `install` first reads `~/.factory/settings.json` and `settings.local.json`. `install` stops
with an error and does not create `hooks.json` in these cases:

- One of the files has a `hooks` value that is not empty.
- Rotter cannot parse one of the files as JSON (for example, it has comments).

This stops a silent disable of those hooks. (The `/hooks` command of Droid moves them by itself at
the next save.)

Droid takes a snapshot of the hooks when it starts. A later external change gives only a warning,
and the user must look at it in `/hooks`. Ownership is the same as for claude
(`hook droid`), but without the old form: for Droid, a command without ` || true` is a foreign
entry.

Sources:

- <https://docs.factory.ai/reference/hooks-reference>
- <https://docs.factory.ai/cli/configuration/settings> (no `env` setting, no directory variable)

The source code of Droid is closed.

### Unsupported

- omp, kilo, hermes: The user decided (S4) to mark them unsupported.
  - The author of rotter does not spend more time on the hook contract of these three hosts.
  - The reason in `status` and in `install` is always "not supported yet (TODO)".
  - To ship one of them later, the full contract addendum process is necessary (the rules at the
    start of this document).
- mastracode: The file is `~/.mastracode/hooks.json`. Only `os.homedir()` decides the directory, and
  there is no variable. Mastracode runs the hook with `/bin/sh -c`. The unit of `timeout` is
  milliseconds, and the default is 10000. The input has `session_id`, `cwd` and `stop_reason`. There
  is no continuation flag.
  - But Stop blocks only if the exit status is 2. If the exit status is 0, Mastracode ignores the
    `decision` in stdout.
  - The `|| true` form of rotter always exits with 0.
  - If rotter changes to exit status 2 for a continuation, an old or faulty binary can also force
    a continuation. The plan (Design 5) excludes this change.
  - Source: mastra-ai/mastra commit `65a93a2a3b1434d605a6a417cb83d2d58e16bfc0`:
    `mastracode/sdk/src/hooks/{config,executor,manager,types}.ts` and
    `docs/src/mastra-code/configuration.mdx`.
- devin: The hook is in `hooks` of `~/.config/devin/config.json`. For the Stop input, the
  documentation gives only `stop_hook_active` and `session_id`. The output is
  `{"decision":"block","reason"}`, and exit status 2 blocks. But the documentation does not say any
  of these facts (closed source):
  - if the command runs through a shell
  - if it expands `$VAR`
  - the default timeout
  - the working directory of the hook
  - if the input has `cwd`
  - if `XDG_CONFIG_HOME` changes the location

  Sources:
  - <https://docs.devin.ai/cli/extensibility/hooks/overview>
  - <https://docs.devin.ai/cli/extensibility/hooks/lifecycle-hooks>
  - <https://docs.devin.ai/cli/reference/configuration/read-config-from>
- cursor: The user hook is in `~/.cursor/hooks.json`.
  - `CURSOR_CONFIG_DIR` moves only the `cli-config.json` of the CLI, not the hooks.
  - The `stop` input has `conversation_id`, `session_id`, `status`, `loop_count` and
    `workspace_roots` (no `cwd`).
  - The output is `{"followup_message":…}`. Cursor uses it only if `status` is `completed`, and
    `loop_limit` limits it.
  - But the default `argv_heredoc` transport of cursor-agent (lab 2026.09.26-dd393fe) writes the
    input as `<command> <<'CURSOR_HOOK_EOF'`. The here-document goes only to the `true` after
    `|| true`, and rotter does not get the input.
  - The documentation does not say how the IDE runs the hook.
  - A `sessionStart` hook of a project can use the `env` output to set environment variables for all
    later hooks.
  - Rotter can support cursor only after the plan changes to a command form such as
    `{ '<exe>' hook cursor || true; }` and adds env-injectable treatment.
  - Sources: <https://cursor.com/docs/agent/hooks>,
    <https://cursor.com/docs/cli/reference/configuration>, and
    `https://downloads.cursor.com/lab/2026.09.26-dd393fe/darwin/arm64/agent-cli-package.tar.gz`,
    file `dist-package/190.index.js` (`executeCommandScript`, `buildHookEnvironment`).
- antigravity-cli: The file is `~/.gemini/config/hooks.json`.
  - The top level contains named hooks, and Stop is a flat array of handlers.
  - The unit of `timeout` is seconds, and the default is 30.
  - The input has `conversationId`, `workspacePaths`, `terminationReason` and `fullyIdle`.
  - The output is `{"decision":"continue","reason"}`.
  - But the documentation does not say these facts (closed source):
    - how the command runs (a shell or not)
    - what the exit status means
    - the directory variable

  Source: <https://antigravity.google/docs/hooks/>.

## S3 host contract addendum (shim hosts)

pi, letta and opencode have no hook of the command type. They only load code in their own process.
For this reason rotter installs a shim (OwnedShim). Rotter makes the shim from an embedded template,
and rotter owns the file fully.

The current versions of the templates are:

- `src/shims/pi-v2.ts`
- `src/shims/letta-v2.js`
- `src/shims/opencode-v4.js`

These rules are the same for the three hosts:

- The template has only two variables. Each one appears one time:
  `const EXE = <JSON string literal>;` and `const TIMEOUT = <positive integer>;`.
  - The binary path must be an absolute path in UTF-8. It must not contain a control character,
    U+2028, U+2029, `$` or `` ` ``. (`install` also has a trust check of the binary.)
  - The path appears only in that literal. It does not appear in a comment or in a template literal.
  - The timeout is `max(60, parse_timeout_seconds + 30)`.
  - pi and letta wait for the handler, and their timeout has a limit of 120 seconds. opencode does
    not wait (see below), and its timeout has no limit.
- Ownership: Rotter extracts the two literals from the file, validates them again and makes the
  shim again. The result must be byte for byte the same as one template version that rotter shipped.
  - Rotter embeds all versions. `install` writes the newest one.
  - The golden tests (`tests/fixtures/shim/*.golden.*`) stop a change in place of a shipped
    template.
  - Any other content is foreign code. `install` and `uninstall` exit with status 2 and keep the
    original file.
  - `status` shows `foreign code at rotter's path, auto-loaded by <host>`.
  - The file must be a regular file, owned by the user, and not writable by the group or by other
    users.
  - Rotter writes through `<file>.rotter-tmp` (0600, O_NOFOLLOW). Then it renames the file to a shim
    with mode 0600.
- Run: The shim calls `child_process.spawn(EXE, ["hook", HOST, "--timeout", String(TIMEOUT)],
  {shell:false, detached:true, env:{PATH, LANG}, stdio:["pipe","pipe","ignore"]})`.
  - The child process, stdin and stdout all have an `error` listener.
  - Each callback and each kill has its own try/catch.
  - The result settles only one time.
  - If the timeout expires, or if stdout is more than 64 KiB, the shim sends SIGKILL to the whole
    process group.
  - The shim does this only if it did not see `exit` yet. After `exit`, another process can use the
    id.
  - The shim calls `unref` on the timer when it makes the timer. When the result settles, the shim
    clears the timer.
  - The shim uses the reply only if stdout is JSON and `continue` is a string.
  - The shim does not use `exec`, `execSync`, `spawnSync` or `Bun.$`. It does not give `process.env`
    to rotter.
  - If stdout is still open 500 ms after the shim sees `exit`, a descendant process that rotter left
    holds it. In that case, the shim sends SIGKILL to the process group and closes its end of
    stdout. Without this step, `close` waits until the timeout, and the shim loses the reply.
  - Only `close` cancels this 500 ms timer. For this reason, the timer still ends the process that
    holds stdout, also when the result settles after `exit` (because of the timeout or because of
    more than 64 KiB of output).
  - If the descendant process that holds stdout is in the group, no other process can use the id of
    the group.
  - The shim does not kill a descendant process that left the group (it started its own session).
    That process no longer delays the reply.
  - Suppose the group had no other member when that process left it. Then another process can in
    theory already use the id that this kill reaches. Rotter does not start such a process.
- stdin has only `{"session_id":…,"cwd":…}`. In opencode, it also has `"undelivered":true` if the
  last request of rotter did not reach the session. The reply of rotter is
  `{"continue":<reason>}`, and the note goes to stderr (the shim ignores it).
  - The shim lets only one run be active for the same session. (In v1, only one run was active for
    the whole shim. If another session stopped in this time, the shim did not ask rotter about
    that stop.)
  - The shim gives each stop to rotter.
  - The limit of continuations in a row is only on the rotter side (the count is on disk and fails
    closed). The shim does not count them. Otherwise the shim and rotter both count, and the chain
    is silent one time more than rotter alone.
  - The count, dedup and fail-closed rules on the rotter side are the same as for the other hosts.
- `--timeout <n>` (a positive integer, rotter ignores other values) only makes the soft time limit
  of rotter shorter: `min(computed from the settings, n) − 15 seconds`. It does not make it longer.
- env-injectable: The shim sends only PATH and LANG. Also, the release binary of pi reads the `.env`
  of the working directory. For this reason the three hosts all use `Sources::injectable`.
  - HOME comes from the password database. Rotter ignores XDG_*, ROTTER_* and TMPDIR.
  - PATH still goes through the git choice rules.
  - No test runs `rotter hook pi|letta|opencode` with a change that has a comment, because that
    writes state in the real home.
  - The tests test the core in the process with an injected `Sources`.
- The temporary files `rotter-review.ts.rotter-tmp` and `rotter-review.js.rotter-tmp` do not match
  the load rules of the three hosts (see the tables below).

The shim tests (`tests/shims.rs`) run the shims that rotter makes with the engines that `mise.toml`
pins:

- pi runs one time under Node 26.15.1 and one time under Bun 1.5.0.
- letta uses Node 26.15.1.
- opencode uses Bun 1.5.0.
- The tests use the absolute paths in the install directory of mise. If an engine is not there, the
  test fails and does not skip. The log prints the engine version, and the test also compares it.

The tests use a stub host API (`tests/fixtures/shim/harness.mjs`) and a stub rotter (`stub.cjs`):

- The harness detects `uncaughtException` and `unhandledRejection`. After the handler ends, it
  waits about 1 second. Then it exits directly and does not wait for processes that the shim left.
- The stub rotter runs with Node. It is in a directory that has spaces, quotes and non-ASCII
  characters.
- For opencode, `tests/fixtures/shim/orders.mjs` also runs the shim through each order of the events
  of three stops. One time in each order, a request of rotter can also come at the same moment as
  the end of a read or a prompt. The file gives the answers of the host and of rotter itself, so it
  uses neither stub.

The tests make sure of these facts:

- The run is direct, and argv is exactly `hook <host> --timeout 10`.
- The environment has only PATH and LANG. (The harness set `LD_PRELOAD`, `DYLD_INSERT_LIBRARIES`,
  `DEVELOPER_DIR`, HOME, `GIT_DIR` and `ROTTER_STATE_DIR`.)
- The content of stdin.
- Four stops in one session: each stop goes to rotter. (The stub simulates the limit of rotter. At
  the third stop, rotter is silent, and at the fourth stop it asks as usual.)
- For the same session, two stops at the same time give only one run.
- Two sessions that stop at the same time give one run each.
- The shim uses only a `continue` that is a string.
- Rotter exits after its reply, but a grandchild process still holds stdout. The shim uses the reply
  as usual. The shim kills the grandchild if it is in the process group. A grandchild that started
  its own session stays.
- The cases that end silently and leave no unhandled exception:
  - The exe does not exist (ENOENT).
  - The process exits and does not read stdin (EPIPE).
  - The process hangs. The shim kills the whole process group after 5 seconds. The grandchild
    process sleeps 300 seconds if nobody kills it. This is longer than the harness lives. It must
    not exist any more when the test ends. If you remove `kill()` from the timer, this case fails.
  - The output is garbage.
  - The output is more than 64 KiB (the process hangs or exits).
  - The reply comes exactly at the timeout.
  - The host API throws an exception.
  - A turn that does not end with completed or end_turn.

In each case except two, the tests make the shim with a timeout of 10 seconds. The two exceptions
are the hang with 5 seconds and the reply exactly at the timeout with 2 seconds. A reply that does
not wait for the timeout must arrive in 9 seconds. For this reason a slow start of the Node of the
stub does not look like a wait until the timeout. This is true also on a machine with a high load.

The harness records how many times the shim calls `process.kill`:

- A normal exit and a silent reply: 0 times.
- 1 time each for these cases:
  - a hang
  - an output of more than 64 KiB while the process still runs (`big`)
  - a stdout that stays open 500 ms longer than the `exit` of rotter
  - the case in which a grandchild process makes the output more than 64 KiB after `exit`
    (lateoverflow). The grandchild process must also not exist any more.
- 0 or 1 time for an output of more than 64 KiB from a process that exits (`bigexit`). The process
  can exit before the shim sends the signal.

### pi (experimental)

| Item | Content |
|---|---|
| Directory | `$PI_CODING_AGENT_DIR` (Pi also accepts a relative path and `~`. Rotter uses only an absolute path) → `~/.pi/agent` |
| Install method | OwnedShim: `extensions/rotter-review.ts` |
| Load | files and subdirectories in `extensions/`, with jiti (no compile for TypeScript). See "Load of pi" below |
| Event | `agent_before_settle`: `{type, outcome: "completed"\|"aborted"\|"error", entries, continue, context}`. The handler is `(event, ctx)`. Pi awaits the handlers in order (no timeout), and Pi only reports an exception as an error |
| session / cwd | `ctx.sessionManager.getSessionId()`, `ctx.cwd` |
| Continuation check | there is no continuation flag: only the limit of rotter. The shim handles only a turn with `outcome` `completed` |
| Continuation request | returns `{entries: [...event.entries, {type:"custom_message", customType:"rotter-review", content, display:true}], continue: true}` ("append entries and request one continuation") |
| Note channel | stderr by default (the shim ignores it. It does not use `ctx.ui.notify`) |
| Engine | see "Engine of pi" below |
| project `.env` | see "Project `.env` of pi" below |
| env-injectable treatment | yes |

Load of pi:

- Pi loads the `*.ts` and `*.js` files (or symbolic links) directly in `extensions/`.
- In a subdirectory, Pi loads `index.ts`, `index.js` or the `pi.extensions` of `package.json`.
- `rotter-review.ts.rotter-tmp` does not end with `.ts` or `.js`, so Pi does not load it.

Engine of pi:

- npm version: Node ≥ 22.19.0 (`engines.node`, README). jiti loads the extension.
- Release binary: compiled with Bun 1.4.4 (`build-binaries.yml`, earendil-works/pi `main`, checked
  on 2026-11-24).
  - In the release binary, the embedded `jiti/static` (jiti 2.7.0) loads the extension with
    `{moduleCache:false, tryNative:false}` (`loader.ts`, `jiti-static-loader.ts`).
- The tests run under Node 26.15.1 and under Bun 1.5.0. See "What the tests do not simulate under
  Bun" below.

Project `.env` of pi:

- The build of the release binary uses `bun build --compile --no-compile-autoload-bunfig`.
- It does not turn off the automatic load of `.env` (the default of Bun is on).
- For this reason the `.env` of the working directory goes into the environment of the Pi process.
- The npm version (Node) does not do this.
- A project extension (`.pi/extensions`) loads only with project trust.

What the tests do not simulate under Bun: The harness imports the shim with `import()`. It uses the
TypeScript loader of Bun itself, not the jiti of Pi. The tests also do not simulate these two parts:

- The environment of the single executable that `bun build --compile` makes (embedded modules,
  `virtualModules`).
- The real `ExtensionAPI` of Pi. The stub has only `on` and the fields of `agent_before_settle`.

The tests do run these behaviors of Bun 1.5.0, and the shim really depends on them:

- `node:child_process` (`detached`, SIGKILL of a process group, stdin and stdout events)
- timers
- Promises

On 2026-09-29, the author of rotter also did a manual test. The author loaded the shim with jiti
2.7.0 `jiti/static` from the local Bun cache and with the same options as Pi. The author ran these
cases with the shim: once, loop, hang, garbage and throwing. The results are the same as above. The
author of rotter did not add a test, because jiti is not a dependency of this project.

Sources: <https://github.com/badlogic/pi-mono> (the documentation links point to earendil-works/pi),
commit `fd889a2741891ee45116cb6131052d7fad220886` (2026-09-28):

- `packages/coding-agent/docs/extensions.md`
- `docs/configuration.md`
- `docs/environment-variables.md` (`PI_CODING_AGENT_DIR`)
- `src/config.ts` (`getAgentDir`)
- `src/core/extensions/loader.ts` (`discoverExtensionsInDir`, jiti)
- `src/core/extensions/types.ts` (`AgentBeforeSettleEvent`, `BoundaryResult`, `ExtensionContext`)
- `src/core/extensions/jiti-static-loader.ts`
- `src/core/extensions/runner.ts` (`emitBoundary`)
- `src/core/agent-session.ts` (`_runBeforeSettleBoundary`)
- `package.json`
- `README.md`
- `scripts/build-binaries.sh`
- `.github/workflows/build-binaries.yml`

The default of Bun for the automatic load of `.env` and bunfig is in
<https://bun.com/docs/bundler/executables> (read on 2026-09-29).

### letta (experimental)

| Item | Content |
|---|---|
| Directory | no variable that the loader reads → `~/.letta` (`os.homedir()`). See "Directory of letta" below |
| Install method | OwnedShim: `mods/rotter-review.js` |
| Load | the regular files directly in `mods/` (Letta does not follow symbolic links, and does not load a name that starts with `.`) with the extension `.js`, `.mjs`, `.ts` or `.tsx`. The extension of `rotter-review.js.rotter-tmp` is `.rotter-tmp`, so Letta does not load it. The module must export a function as default (or `activate`) |
| Event | `letta.events.on("turn_end", (event, ctx) => …)`: `{agentId, conversationId, stopReason, assistantMessage?}`, capability `letta.capabilities.events.turns`. Letta awaits the handler (no timeout), and it swallows an exception |
| session / cwd | `event.conversationId`. If it is not there, `ctx.sessionId`. `ctx.cwd` |
| Continuation check | there is no continuation flag: only the limit of rotter. The shim handles only a turn with `stopReason` `end_turn` |
| Continuation request | returns `{continue: "<message>"}` (a string that is not empty). Letta uses it as a new user message and runs one more turn (`--max-turns` limits it) |
| Note channel | stderr by default (the shim ignores it) |
| Engine | Letta bundles the npm `letta.js` with `Bun.build({target:"node"})` and adds `#!/usr/bin/env node`. `engines.node` ≥ 22.19.0 (it also lists `bun` ≥ 1.3.2). The tests run under Node 26.15.1 |
| project `.env` | Node does not load `.env` automatically. The `env` of the settings is only for a few variables of Letta itself, and it does not write to `process.env`. Letta does not support a project mod |
| env-injectable treatment | yes (the shim sends only PATH and LANG) |

Directory of letta:

- Only the diagnostics and the `skills` subcommand use `LETTA_MODS_DIR` and
  `LETTA_EXTENSIONS_DIR`.
- The mod loader always reads `~/.letta/mods` (and also the old `~/.letta/extensions`).
- For this reason rotter does not use these two variables.

Sources: <https://github.com/letta-ai/letta-code> commit `eb5dd97c65fde1168142b5de822f859bc5034059`
(2026-09-28):

- `src/mods/paths.ts`
- `src/mods/mod-sources.ts` (`listModFiles`, `resolveLocalModSources`)
- `src/mods/file-extensions.ts`
- `src/mods/mod-engine.ts` (`getModFactory`, `isTurnEndResultWithContinue`,
  `SUPPORTED_MOD_EVENT_NAMES`)
- `src/mods/types.ts` (`ModTurnEndEvent`, `ModTurnEndResult`, `ModContext`)
- `src/mods/capabilities.ts`
- `src/headless.ts` and `src/cli/app/use-conversation-loop.ts` (`turn_end` and the continuation)
- `src/skills/builtin/creating-mods/` (`letta.events.on`, `~/.letta/mods`)
- `build.js`
- `package.json`

### opencode (experimental)

| Item | Content |
|---|---|
| Directory | `$OPENCODE_CONFIG_DIR` (Rotter uses only an absolute path) → `$XDG_CONFIG_HOME/opencode` (Rotter uses only an absolute `XDG_CONFIG_HOME`) → `~/.config/opencode`. See "Directory of opencode" below |
| Install method | OwnedShim: `plugins/rotter-review.js` |
| Load | `{plugin,plugins}/*.{ts,js}` in each config directory (`Glob.scan`, `dot:true`, follows symbolic links). OpenCode imports them dynamically with a file URL. `rotter-review.js.rotter-tmp` does not end with `.ts` or `.js`, so OpenCode does not load it. See "Load of opencode" below |
| Event | `session.idle`, and `properties` is `{sessionID}`. `SessionStatus.set` emits it when the state becomes idle. The `event` hook of the plugin receives `{event: {id, type, properties}}`. OpenCode calls it with `void hook["event"]?.(...)`, and it **does not await** it. For this reason the handler never ends with a rejected promise. If the handler rejects, the rejection becomes an unhandled rejection in OpenCode |
| session / cwd | `event.properties.sessionID`. The cwd is the `directory` of the plugin input (the directory of that instance. OpenCode sends the event only to the instance that has the same `location.directory`) |
| Child session | The shim gets the session with `client.session.get({path:{id}})`. If `parentID` is there (a subagent), or if the shim cannot get the session, it does nothing |
| Continuation check | There is no continuation flag: only the limit of rotter. The injected prompt is a new user message, and the shim does not treat any user message as a signal to reset the count. A canceled turn and a failed turn also end with `session.idle`. See "The details of the continuation check of opencode" below. |
| Continuation request | see "The details of the continuation request of opencode" below |
| Note channel | stderr by default (the shim ignores it. It does not use `client.app.log`) |
| timeout | The timeout is in the shim. OpenCode does not wait for the handler, and there is no limit of 120 seconds |
| Engine | The build of the release binary uses `Bun.build({compile})`. On macOS and Linux it uses Bun 1.4.4 (`packageManager: bun@1.4.4` in the root `package.json`, checked on 2026-11-24 against anomalyco/opencode commit `b47eb4ed2da71e940248c362d3f9ea175597f9b1`). The tests run under Bun 1.5.0 |
| project `.env` | The build has `autoloadDotenv:false` and `autoloadBunfig:false`. The `.env` of the working directory does not go into the OpenCode process. The `.opencode/plugins/` of a project already runs any code in the same process (host level) |
| env-injectable treatment | yes (the shim sends only PATH and LANG, and the HOME on the rotter side comes from the password database) |

Directory of opencode:

- The global directory of OpenCode comes from `xdg-basedir` (`Global.Path.config`). OpenCode makes
  it with `mkdir -p` at start.
- If the environment has `OPENCODE_CONFIG_DIR`, it is an **extra** directory that OpenCode loads
  (after the global directory and `.opencode`). It does not replace the global directory.
- But `Global.make()` of OpenCode itself also uses it as the config directory. For this reason
  rotter installs under it, with the rule that the environment variable has priority.
- If the variable is absent later, OpenCode does not load the plugin there. (`status` decides with
  the present environment.)
- `xdg-basedir` accepts a relative `XDG_CONFIG_HOME`, and rotter does not. In this case the two
  places are different.

Load of opencode:

- **Each** export of the module must be a plugin function (`getLegacyPlugins`). If not, the whole
  module fails to load.
- For this reason the template has only one export:
  `export const RotterReview = async (input) => ({ event })`.

The details of the continuation check of opencode:

- A canceled turn and a failed turn also end with `session.idle`.
- When an interrupt stops a normal step, `SessionProcessor` sets the `error` of the assistant
  message to `MessageAbortedError`.
- When an interrupt stops a subtask (`handleSubtask`), or when a cancel comes between two steps,
  only `finish: "tool-calls"` stays, and there is no `error`.
- For this reason the shim reads the latest 50 messages with
  `client.session.messages({path:{id}, query:{limit:50}})`.
  - `MessageV2.page` of OpenCode takes `limit` messages from the newest to the oldest. Then it
    reverses them and returns them from the oldest to the newest.
  - If there is no user message in them and there are exactly 50, the turn has more than 50
    messages. In this case the shim reads all messages.
- The shim looks at the last message. It asks rotter only if all these conditions are true:
  - It is an assistant message.
  - It has no `error`.
  - It has `time.completed`.
  - It meets the three conditions that OpenCode uses to end the loop:
    - `finish` is there and is not `tool-calls` or `unknown`.
    - There is no tool part that the provider did not run. A leftover tool part does not count when
      `cleanup` marked it with `status: "error"` and `metadata.interrupted: true` after a retry.
    - `parentID` is the id of the last user message.
- In all other cases, and if the read fails, the shim does nothing.

The details of the continuation request of opencode:

- The shim calls
  `client.session.promptAsync({path:{id}, body:{agent, model, variant, parts:[{type:"text", text}]}})`
  (`POST /session/{id}/prompt_async`, it returns at once).
- The shim calls it after it releases the mark "only one run at the same time" of that session. For
  this reason the shim gives the `session.idle` at the end of the injected turn to rotter, and
  rotter counts it as usual. If the call fails, the shim swallows the failure and tells rotter at
  the next stop that the request did not arrive.
- `agent` and `model` (`providerID`, `modelID`) come from the user message of the turn under review.
  - A prompt without `agent` runs with the default agent of OpenCode (`agents.defaultInfo()` in
    `createUserMessage`). Its tool permissions can be wider than those of the original turn (for
    example a plan agent or a custom agent).
  - If the user message does not have these two items, the shim does not ask rotter.
- The reasoning `variant` comes from `model.variant` of the same message, and the shim sends it as
  the top-level `variant`. If there is no variant, the shim does not send it. If it is not a string,
  the shim does not ask rotter.
- Before the call, the shim reads `session.messages` one more time with `limit:1`.
  - The shim calls only if the last message is still the assistant message that the shim asked
    rotter about (the same `id`).
  - Otherwise the shim sends no prompt. At the next stop, it tells rotter that the request did not
    arrive. This occurs in these cases:
    - While rotter ran, the user started another turn.
    - While rotter ran, the user started and then canceled another turn.
    - The read failed.
  - This stops a restart of a session that the user already stopped.
- The prompt is a new message that the user can see. Its content is the `continue` of rotter.
  These items are in it:
  - a fixed text
  - a number
  - the cwd as an absolute path with no control characters
  - the binary path with shell quoting

  There is no content of the report and no file name.

The tests (Bun 1.5.0) also make sure of these facts:

- The module has only one function export.
- If `session.get` throws an exception, the shim does not run rotter.
- For a child session, the shim does not run rotter.
- The shim does not run rotter in these cases:
  - The last message is a canceled assistant message.
  - The last message is a failed assistant message.
  - The last message is an assistant message that is not complete.
  - The last message has `finish` that is `tool-calls` (a canceled subtask), `unknown` or missing.
  - The last message has a pending tool part.
  - The `parentID` of the last assistant message is not the id of the last user message.
  - The last message is a user message.
  - There are no messages.
  - The assistant message has no `id`.
  - The user message has no `agent`, no `model` or no `modelID`.
  - The `variant` is not a string.
  - `session.messages` throws an exception.
- The shim asks rotter as usual in these cases:
  - The tool parts are only those that a provider ran.
  - The tool parts are only leftover parts that `cleanup` marked as interrupted after a retry.
- In two cases the shim asks rotter, but the shim does not call `promptAsync`:
  - The user started and canceled another turn while rotter ran.
  - The second read after the reply of rotter fails.
- The shim calls `promptAsync` only if rotter asks for a review.
  - The call has the `agent`, the `model` and the `variant` of the user message of the turn under
    review. (If there is no variant, the shim does not send it.)
  - All error paths are silent.
- If the promise of `promptAsync` rejects, the shim swallows the rejection.
- The stub `promptAsync` sends the new user message event and the next `session.idle` before it
  returns. At the second idle, the shim still asks rotter. (The injected turn does not hold the
  mark. If it held the mark, this case fails.)
- The stub simulates the limit of rotter. At the third idle, rotter is silent, and this ends the
  chain. There are 3 idles, 3 runs of rotter and 2 calls of `promptAsync`.
- The stub `session.messages` returns only the newest messages with `limit`, as OpenCode does.
  - In a normal turn, the shim reads two times (`limit` 50 and 1).
  - In a turn of 60 steps, the user message is not in the newest 50 messages. For this reason the
    shim reads all messages and then asks rotter as usual (50, all, 1).

Sources: <https://github.com/sst/opencode> commit `8d05153965bee0a1e46eccffe944dc84d0b0c6f1`
(2026-09-28, read again on 2026-09-29):

- `packages/opencode/src/config/plugin.ts` (the glob of `load`)
- `src/config/paths.ts` (`directories`)
- `src/config/config.ts` (loads the plugins of each directory in turn)
- `packages/core/src/global.ts` (`xdg-basedir`, `Global.make`)
- `packages/opencode/src/plugin/index.ts` (`PluginInput`, `getLegacyPlugins`, `void hook["event"]`)
- `src/plugin/shared.ts` (`readV1Plugin`)
- `src/session/status.ts` (`Event.Idle`)
- `packages/plugin/src/index.ts` (`Hooks.event`)
- `packages/sdk/js/src/gen/sdk.gen.ts` (`Session.get`, `promptAsync`, `messages`)
- `src/server/routes/instance/httpapi/handlers/session.ts` (`messages`: with `limit` it uses
  `MessageV2.page`)
- `src/session/message-v2.ts` (`page`: it takes `limit` messages by `time_created` from the newest
  to the oldest and then reverses them. Read on 2026-11-27)
- `SessionMessagesData.query.limit` (v1 SDK, which makes the `client` of the plugin)
- `packages/sdk/js/src/gen/types.gen.ts` (`Session.parentID`, `EventSessionIdle`,
  `SessionPromptAsyncData`, `SessionMessagesResponses`, `AssistantMessage`, `UserMessage`)
- `packages/opencode/script/build.ts` (`autoloadDotenv`)
- the root `package.json`
- `packages/web/src/content/docs/plugins.mdx`
- `config.mdx` (`OPENCODE_CONFIG_DIR`)
- `packages/opencode/src/server/routes/instance/httpapi/groups/session.ts` (the body of
  `prompt_async` is `PromptPayload`, that is `PromptInput` without `sessionID`)

Sources for the decision about a canceled turn and a failed turn (read on 2026-11-26 in the same
commit):

- `packages/opencode/src/session/processor.ts` (`Effect.onInterrupt` calls `halt(AbortError)`, which
  sets `error` and sets the state to idle. `cleanup` sets `time.completed`)
- `src/session/message-v2.ts` (`AbortedError` of `fromError`)
- `src/session/prompt.ts`:
  - `handleSubtask` sets only `finish: "tool-calls"` and `time.completed` if an interrupt stops
    the subtask.
  - `createUserMessage` uses `agents.defaultInfo()` if there is no `agent`. It takes `model` from
    the input, then the agent, then `currentModel`.
  - `PromptInput` has `variant`.
  - The conditions that end the loop (about lines 1106-1115):
    - `finish` is there and is not `tool-calls` or `unknown`.
    - There is no tool part that is not `providerExecuted` and is not `isOrphanedInterruptedTool`.
    - `lastAssistant.parentID === lastUser.id`.
