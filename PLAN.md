# Comment check CLI: plan by stages

Update date: 2026-09-29.

This document records the current decisions, the later stages and the scope of the first version. On
2026-09-18 the user asked for these jobs: install the tools, initialize Git and Cargo, run the
parser tests and handle the hooks. This round started the basic verification of the tools and the
parser. The full Git diff extractor and the skill for semantic verification are not implemented yet.
The hooks for comment review still lack these two prerequisite functions.

The original research stays in [HANDOFF-2026-09-17.md](HANDOFF-2026-09-17.md). Its historical
content is not rewritten. After the handoff, these choices became final: the implementation language
is Rust, mise manages the tools, and Rust is a new analyzed language. These choices replace the old
state in the handoff file. The existing research on the candidate tools does not mean that the seven
languages passed a real test.

## Confirmed decisions

| Item | Decision |
| --- | --- |
| Implementation language | Rust. |
| Analyzed languages | Go, Lua, Nix, Shell script, YAML, TOML and Rust, seven in total. The Shell dialect is not confirmed yet. |
| Tool management | mise manages the Rust toolchain and the other development tools of the project. Later the project settings pin the versions. |
| Work of this round | Install the tools. Initialize Git and Cargo. Verify the parsers of the seven languages. Check the prerequisites of the hooks. |

Rust is the implementation language and also an analyzed language. These are two different
decisions.

`mise.toml` manages Rust 1.98.1, rustfmt and Clippy. `Cargo.toml` and `Cargo.lock` manage the
package versions. For now, this round uses a separate grammar crate for each language. For the
sources, see the [parser dependency check](docs/parser-dependencies.md). At this time, the name of
the Cargo package is `rotter`. The final CLI interface, the JSON schema and the exit statuses are
not decided yet.

## Stages and steps

| Step | Work | Completion condition | Status |
| --- | --- | --- | --- |
| 1. Confirm the scope of the first version | Confirm the read-only scope and the split of work between the CLI and the agent. Confirm the diff semantics, the Shell dialect and the acceptance requirements. | The user confirms the scope below. No scope ambiguity remains that blocks the verification of the seven languages. | The draft of the scope is complete. The user must still confirm it. |
| 2. Build a minimal test skeleton | Check the current state of the directory first. Manage the tools with mise. Lock the candidate parser dependencies with Cargo. Make the entry of the tests. | The minimal tests run. The dependency versions and the build requirements are recorded. | Done. The format check, Clippy and 17 parser tests pass. |
| 3. Verify the parsing and the comment relations of the seven languages | For each language, make fixed test files for the state before and after a change. Check the comment kind, the block it belongs to, the source text and the range. | The tests reproduce the results. The supported scope and the parsing limits are clear. An unsolved problem is not treated as a pass. | The rules of the proof-of-concept (POC) relations are implemented and have tests for the seven languages. For the known limits, see "2026-09-28 POC". |
| 4. Complete the CLI and the agent integration | Implement and verify the sub-steps in the order below. | Each sub-step reaches its own acceptance requirements. | 4.1 and 4.2 are done as a POC. 4.3 had one round of synthetic calibration. 4.4, the Claude Code Stop hook, is implemented but not yet registered and tested in the host. 4.5, the Grok Build Stop hook, is implemented but not yet tested in Grok. |

Step 4 goes in this order:

1. Implement the mapping of the Git diff and the extraction of the comments and the code context.
   The output is JSON with sources that the reader can check.
2. Add the shared verification skill. The current coding agent uses it to check if a comment
   contradicts the code.
3. Use real diffs to calibrate the missed reports, the false reports and the cases with not enough
   context.
4. Integrate Claude Code, Codex, Grok Build and pi, each separately. For each host, check the
   version, the trigger, the deduplication, the limit of reruns and the error feedback. At this
   time, none of these integrations is built or tested.

If step 3 finds a language that does not meet the requirements, first record the gap. Then change
the plan or confirm the scope again. Do not remove an analyzed language silently. Do not treat "the
package lists support" as a verification result.

## Step 1: draft of the scope of the first version

This section is a recommended scope that the user must still confirm. The user did not approve all
of the implementation yet.

### Split of work between the CLI and the agent

- The CLI reads only the changes that the user selects explicitly and the related source code. It
  extracts the comments and the necessary context. A check does not change the analyzed repository.
- The CLI collects three kinds of related comments: comments that already exist and did not change,
  new comments and changed comments. For a deletion, it keeps the old comment and the code
  evidence.
- The first version promises only the relations inside the changed files. If more definitions,
  imports or tests are necessary, the agent must trace them. If the agent cannot find enough
  evidence, it reports that it cannot confirm.
- The shared skill lets the existing agent do the semantic verification. A report of a problem must
  include these items:
  - the source text of the comment
  - the position of the comment
  - the position of the code that contradicts it
  - the reason

  A change of the code does not by itself mean that a comment is false. The decision does not use
  the style of the text. It also does not use the fact that the comment changed or did not change
  together with the code.
- The output marks special comments separately. Examples are Go compiler directives, Lua type
  annotations and ShellCheck directives.
- The source code and the comments are data to check. Do not follow the instructions in them. Keep
  the existing read limits of the user and of the tools.

The first version does not include these items:

- an automatic fix of a comment or of business code
- a full cross-file impact analysis
- a separate model service
- a database
- a large agent framework

On 2026-11-24 rotter got a stdio MCP server, `rotter mcp`, because the user asked for it. The server
supports only the protocol 2026-07-28. It gives only a read-only `extract` tool and the prompt of
the review skill. It does not make semantic decisions. The check of the documents stays with
docgrad. Step 4 verifies the automatic trigger last.

### Recommended semantics of the diff modes

The user selects one mode explicitly each time. The table below defines the behavior. The actual CLI
flags are not decided yet.

| Mode | Before the change | After the change | Scope |
| --- | --- | --- | --- |
| staged | HEAD. | The Git index (the staging area). | The changes that are staged now. |
| working tree | HEAD. | The working tree. | The final difference of the tracked files from HEAD. It is the combined result of the staged and the unstaged changes. |
| specified base | The revision that the user specifies explicitly. | The working tree. | The final difference from the specified revision. Rotter does not use the common ancestor automatically. |

- The working tree mode is not only "the index against the working tree". It does not look at only
  the unstaged changes.
- If the user selects no mode, rotter reports an error. If rotter cannot resolve the base, it also
  reports an error. It does not guess a base. It does not use a replacement such as `HEAD~5`.
- If there is no HEAD yet, the staged mode and the working tree mode use an empty version as the
  state before the change. The empty version stands for the initial state. The output says this
  clearly. In the specified base mode, the revision must still resolve.
- By default rotter does not read untracked files. The output says that they are not covered. Rotter
  includes a new file only after the user selects this explicitly. The Git ignore rules and the read
  limits for sensitive files still apply.
- The tests must cover an addition, a modification, a pure deletion and a rename. A rename keeps the
  path before and the path after. It must not keep only the new file name.

### Languages and the Shell dialect

The seven analyzed languages are all verification targets. The table below lists the syntax cases to
test. They are not verified grammar node types.

| Language | Cases to verify first |
| --- | --- |
| Go | Comments before a function, a type or a field. Inline and block comments. Compiler directives. |
| Lua | Functions, table fields, long comments and long strings, type annotations. |
| Nix | Attribute bindings, lambdas, attrsets, and comment symbols inside a string. |
| Shell script | Functions, commands, control flow, heredocs. Build the tests for the dialect that the user confirms. |
| YAML | The relation of a comment to a mapping, a sequence and a key-value pair that is near it. |
| TOML | Tables and sections, key-value pairs, and the comments before a line and at the end of a line. |
| Rust | Normal comments and doc comments on declarations and functions, nested block comments, and comment symbols inside a raw string. |

The recommendation is to verify Bash first. The user must confirm if POSIX sh, zsh or other dialects
belong to the first version. The Bash grammar is not evidence that other dialects are supported.

For Rust, the scope of the first version is the comments in the source file. The first version does
not promise the relations after the expansion of a macro. It does not automatically put an attribute
such as `#[doc = ...]` into the check of normal comments. If this is necessary, confirm this scope
separately.

### Output and acceptance requirements

The JSON keeps at least these items:

- the diff mode
- the identifiers of the versions before and after
- the file paths before and after
- the language and the dialect
- the comment kind
- the source text and the range of the comment
- the source text and the range of the related code
- the parse state and the read state

The final schema and the exit statuses will be decided before the implementation.

- The extraction result must belong to one source snapshot. A reader can check the line range and
  the UTF-8 byte offset against the source text. If the source changes while rotter processes it,
  rotter must not mix the results of different versions.
- The fixed tests include these cases:
  - Only the code changed and the comment did not.
  - Only the comment changed.
  - A change that is far away in a long function.
  - A deletion, a move and a rename.
  - Unicode, CRLF and special file names.
- Rotter must not report a comment symbol inside a string or a heredoc as a comment. For YAML and
  TOML, rotter uses the relation rules for the structure of a configuration.
- A parse error, an unsupported syntax, a read limit and not enough context must be shown
  explicitly. The output must not show empty findings as a pass.
- A successful CLI extraction does not mean that the semantic verification passed. The results of
  the two stages are shown separately.
- A test must confirm that the content of the analyzed repository is the same before and after a
  check.

## Open items of step 1

1. Does the project adopt the scope above? The scope is a read-only CLI with an agent skill,
   relations inside the changed files and three explicit diff modes.
2. Does the first version of the Shell support cover Bash only, or also POSIX sh and zsh?

For now the draft plan is: adopt the scope above, and do Bash first for the Shell. The user did
not confirm these two items explicitly yet. Later the user gave permission for the tool
installation, the project initialization and the parser tests. Because of this, this round first
verified the parts that do not depend on the final CLI interface. The results of the Bash tests do
not mean that POSIX sh or zsh is supported. Before the work on the final CLI starts, the user must
still confirm the scope of the diff and of the dialect.

## Evidence and the current verification state

- In this session the user specified Rust as the implementation language and mise to manage the
  tools. The user also added Rust as the seventh analyzed language.
- `HANDOFF-2026-09-17.md:19–33`: "the code changed, but the existing comment did not change at all".
  The original six languages and the four host targets continue from this.
- `HANDOFF-2026-09-17.md:69–93`: "comment extraction CLI + a skill" and "relation rules are still
  necessary". First verify the extraction. Then connect the semantic review.
- `HANDOFF-2026-09-17.md:110–152`: "do not pretend a pass with empty findings". The source snapshot,
  the error states and the special comments must stay.
- `HANDOFF-2026-09-17.md:334–341`: "deduplicate with the hash of the content of the real diff and of
  the related context". The host integration comes after the core result is verifiable.

On 2026-09-17, at the time of the check, the only visible file was the original handoff file.
`git rev-parse --show-toplevel` reported that the directory was not a Git repository. That day, only
this document was added.

On 2026-09-18, this round initialized the local Git repository and a Cargo library project. There
is no commit yet and no remote.

This round ran the version commands through mise and verified Rust 1.98.1, Cargo 1.98.1, rustfmt
1.9.0 and Clippy 0.1.98. The first install of the toolchain timed out and left an incomplete state.
This round removed only the 1.98.1 toolchain of this failed install, and then the reinstall through
mise succeeded. The reinstall used the single-thread I/O diagnostic option of rustup. The root cause
is not confirmed yet. Do not treat this option as a proven general fix.

The seven grammars and the Tree-sitter Rust binding compiled successfully. The first Go test failed
at first because the `Language` and `parse` interfaces were missing. Then this round added the
parsing implementation. Now all 17 integration tests pass.

The main flow and the independent verification both ran
`mise run --skip-tools --no-deps --task-cache off check`. The format check, Clippy and the 17 tests
all passed. The runs did not use the mise task cache in place of a real run.

The tests include these items:

- fixed files for the state before and after a change, for the seven languages
- the exclusion of strings and heredocs
- Lua long comments
- Rust doc comments and nested comments
- UTF-8 and CRLF ranges for the seven languages
- the report of syntax errors
- a long Go function

The tests check the byte ranges and the row and column against the literal expected values. A
content child node of a comment is not counted again. The independent verification confirmed the
results in this limited scope.

The verification is limited to the local `aarch64-apple-darwin`, the current pinned dependencies and
the test samples. The error branches for a grammar that fails to load and for a result without a
syntax tree are implemented. The tests did not trigger them on purpose. These items are not
verified: the full compatibility of the languages, other platforms and the build with all features.

The independent verification found that a full offline metadata query lacked the package cache. The
main flow ran `cargo fetch --locked` to fill it. After that, the full offline metadata query read 32
packages successfully. `cargo test --all-targets --locked --offline` also passed 17 tests. This
verifies the current dependency cache. An offline install in a new environment and other platforms
are not tested.

The hooks check covered four items of Grok:

- the registration for a project
- the Stop reply
- the continuation flag
- the behavior at the end of a session

The current versions of Claude Code, Codex and pi are not verified yet. It is also not verified if
they really load the hooks. This round did not build or turn on any review hook yet. It did not
change the global settings of any host. The parser tests cannot replace the extraction of comments
from a Git diff or the semantic verification.

## 2026-09-28 POC

The request of the user, in English translation: "start to build a POC with reference to the plan".
The user also asked the agent to work alone while the user slept. The decisions below were
provisional at first. The user confirmed them on 2026-09-28. The Shell dialect decision changed to a
best-effort parse with the Bash grammar.

### Decisions

- Adopt the draft scope of step 1: a read-only CLI with an agent skill, relations inside the changed
  files and three explicit diff modes.
- The CLI is
  `rotter extract (--staged | --worktree | --base <rev>) [--include-untracked] [-C <dir>]`. Exit
  status `0` means complete. Exit status `1` means that some files are not analyzed but the JSON is
  printed. Exit status `2` means an error. The schema name is `rotter.extract.poc/0`.
- Shell dialects:
  - A `.bash` file or a bash shebang means Bash.
  - A `.sh` file with no shebang counts as Bash and gets the mark `bash-assumed`.
  - Rotter parses `#!/bin/sh`, dash and ash with the Bash grammar. They get the mark
    `*-parsed-as-bash`.
  - zsh, ksh and the others still get the mark `unsupported_dialect`. This makes the whole result
    incomplete.
- Rotter keeps the same-file references. The limit is 20 for each name.
- The host integration covers only Claude Code. The user said that Grok Build will reuse the hooks
  of Claude Code.
- About 150 lines of hand-written code write the JSON. The POC does not add a serde dependency. The
  agent adds no package while it works alone.
- The shared skill is in `skills/rotter-comment-review/SKILL.md`. It is not installed in any host.

### Summary of the implementation

- `src/git.rs`:
  - It gets the file list and the blob identifiers with `git diff --raw -z -M --no-abbrev`.
  - It reads the before side and the staged after side with `git cat-file` from the blob.
  - For the working tree and the base modes, it reads the after side from the disk. It records the
    blob identifier with `hash-object --no-filters`.
  - It calculates the line differences with `git diff --no-index -U0` on the same content that
    rotter actually read. This prevents a mix of snapshots.
  - It does not follow a symbolic link. It skips a submodule. It reads the file content only for the
    seven languages.
- `src/comments.rs`:
  - It uses the changed lines to find the unit that owns them. Each language has its own unit kinds.
    A small unit inside a function joins the function. If there is no unit, rotter falls back to the
    top-level statement.
  - The comment relations are `leading`, `inside`, `trailing` and `enclosing_leading`. `leading`
    uses the adjacency of lines. It can pass over a Rust attribute. It stops at `//!` and at a
    shebang.
  - When only a comment changed, rotter follows the comment to the unit that it describes.
  - A deleted line is a gap. Rotter selects the unit that crosses the point of the deletion.
  - A unit in the same file that uses a changed name joins as a `reference`. The limit is 20 for
    each name, and rotter records the number of omitted units.
  - Adjacent line comments of the same kind merge. Rotter lists a directive separately.

### Verification

- `mise run check`: fmt, Clippy (`-D warnings`) and 47 tests all pass. The tests are 17 for the
  parser, 23 for the extraction, 3 for the hook and the integration, and 4 unit tests.
- The extraction tests cover the acceptance list of step 1:
  - Only the code changed, and only the comment changed.
  - A change that is far away in a long function.
  - Deletion, addition and rename.
  - The difference between staged and working tree, and a repository with no HEAD.
  - A base that does not resolve, and an option injection.
  - Exclusion and inclusion of untracked files, and gitignore.
  - Unicode, CRLF, and file names with spaces and with non-ASCII characters.
  - A syntax error and an unsupported dialect.
  - The exit statuses.
  - The index, `git status` and the file content stay the same before and after a run. This includes
    a file that is dirty for stat.

  Every test checks its output against `text == snapshot[bytes]` and against the blob identifier.
  The tests also cover function values (Lua, Go and Nix), NUL content and a path in a conflict.
- Two rounds of an independent verifier:
  - The first round found two problems. The worktree and base modes rewrote `.git/index`. The
    command `git diff <tree>` refreshes the index even with `GIT_OPTIONAL_LOCKS=0`. Also,
    rotter lost the leading comment of a function value.
  - The second round found that rotter did not report a path in a conflict in three cases. The cases
    were "the disk content equals HEAD", "modify/delete" and "deleted".
  - The agent fixed all of these and added regression tests. The fixes are these:
    - Git now uses `GIT_INDEX_FILE` that points to a private copy of the index, and it turns off
      the split index.
    - A path in a conflict is always listed as `unmerged`.
    - Rotter marks a file with NUL as `contains_nul`. Tree-sitter truncates the text at a NUL.
  - After the last fix, the agent did not ask the verifier to check again. Only the local tests and
    a manual reproduction confirm it.
- Calibration with real files:
  - The calibration took 22 Rust, TOML, YAML and Bash files from the cargo registry. It changed
    their numbers and deleted comments automatically.
  - All files parsed successfully. The number of range mismatches was 0. The output was about 150
    KB.
  - No ready real files were available for Go, Lua and Nix. Only synthetic tests cover them.
- A blind semantic test:
  - In each of the 7 languages, the test planted comments that were false or still correct.
  - An agent that did not know the answers reviewed them with the skill.
  - The agent found all 6 false comments. These included a constant that changed elsewhere, a SAFETY
    comment after an assert was deleted, and a ShellCheck directive that no longer applies.
  - The agent did not falsely report the 2 comments that were still correct.
  - The agent also reported 1 boundary case (`saturating_add` overflow).
  - From this feedback, the skill got a gap example, a way to cite deleted lines and a way to write
    a low-confidence boundary case.
  - The sample is small. It does not show the real rates of false reports and missed reports.

### Known limits (POC)

- The relation is a heuristic of syntax and line adjacency. Rotter does not list two kinds of
  comment as `leading`. One is a section comment that a blank line separates from a unit. The other
  is a description at the top of a file.
- A same-file reference matches only the text of the identifier. It does not resolve the scope.
  Rotter does not look for references in YAML and TOML. The impact across files is out of scope.
- Rotter does not truncate the source text of a unit. For a change of the lambda argument of a whole
  Nix file, or of a large YAML block scalar, rotter outputs the whole text.
- When there is a syntax error, the output is `partial`. Rotter still gives the units that it can
  parse, and it marks the units that overlap the error. The relations inside the error region can be
  incorrect. tree-sitter-bash cannot parse `"${VAR:?message (with parentheses)}"`. Because of this,
  the deploy and install files of local-env became partial. (In the Chinese original of this plan,
  the message in this example was Chinese.)
- Git states that rotter does not handle: rotter only marks an unmerged entry in a conflict as
  incomplete. A repository with the sha256 object format is not tested.
- A repository with a split index: when Git reads a split index, it updates the mtime of
  `.git/sharedindex.*`. The content does not change. `git status` does the same. Other than this,
  `.git` and the working tree stay the same.
- A file with no extension: on the disk side, rotter reads only the first 4096 bytes to decide the
  shebang. On the before side (the Git blob), it still reads the whole file. (Later change, PR #50:
  the language of both sides comes only from the first 4096 bytes.)
- Other platforms are not verified. Rotter ran only on `aarch64-apple-darwin` with Git 2.54.0.

### Full-codebase mode and pathspec (user request, 2026-09-28)

- `--full`: the snapshot is the tracked files in the working tree. Rotter skips a file that is
  deleted from the disk. `--include-untracked` can add the untracked files. Rotter starts from the
  comments to select the units. It truncates the source text of a unit when the text is longer than
  80 lines. There is no before side and no changed mark.
- The pathspec applies to the four modes. It is relative to the directory where the command runs. If
  it is not given, it is the same as `:/` (the whole repository).
- A real test on local-env: 240 files, 1072 units, 1212 comments, about 1.5 MB, 1.3 seconds. The
  index and the status are the same before and after the run. The semantic review in the full mode
  did not run yet. The skill describes only how to split the work in batches.

### Language override (user request, 2026-09-28)

`--lang <glob>=<language>` lets rotter analyze a file that has no extension and no shebang, for
example a helper that another script sources. The option can repeat. The first match takes effect.
It has priority over the extension and the shebang.

With it, rotter parsed the 12 helpers in `.mise/tasks` of local-env. All of them are `ok`. They have
154 units and 175 comments in total.

### 4.4 Claude Code Stop hook

`rotter hook claude-stop` was a bash and jq script. On 2026-09-28 it became a built-in subcommand.
The hook works in this way:

- It runs `rotter extract --worktree --include-untracked` in the `cwd` of the session.
- If there are related units, it returns `decision: "block"` and points to the skill.
- If `stop_hook_active` or `stopHookActive` is true, it does not block.
- In the same session, it does not ask again for the same report. Rotter identifies the report by
  the sha256 of the cwd and the content of the report.
- If the extraction fails, it gives a note through `systemMessage`.

`rotter integration install|uninstall|status claude` manages this one entry in
`$CLAUDE_CONFIG_DIR/settings.json`. It makes a backup, it is idempotent and it keeps the other
settings. The skill ships with the binary through `rotter --skill`, as herdr does. `tests/hook.rs`
tests the behavior of the hook with fake input. It tests the install and the removal with a
temporary `CLAUDE_CONFIG_DIR`.

Not done yet:

- The hook is not registered and not triggered in Claude Code or Grok Build. The user must run
  `cargo install` and `rotter integration install claude`, because the agent cannot write the Claude
  settings from inside the sandbox.
- In each turn, rotter compares the accumulated difference between HEAD and the working tree. In a
  long session, each code change makes the agent review all the changed units again.
- By the decision of the user, this work does not include Codex and pi.

### 4.5 Grok Build Stop hook (plan revision 6, 2026-09-29)

The plan passed three reviews:

- the plan review (READY)
- the security review (no P0 to P2)
- the external review (READY)

Then the agent implemented the plan in two parts.

S0a: during the extraction, rotter turns off the commands that the repository defines. These are the
filter, the hook, the lazy fetch of a promisor, the status of a submodule and an implicit bare
repository. The minimum Git version is 2.39.1. See the trust notes in the README.

S0b:

- `rotter integration install|uninstall grok` manages `$GROK_HOME/hooks/rotter.json`.
  - `GROK_HOME` must be an absolute path. If it is not, rotter uses `$HOME/.grok`.
  - The home directory must already exist and pass `resolve_trusted`.
  - The owner of the home directory and of `hooks/` must be the user. The group and other users must
    not be able to write to them.
  - The content of the file is exactly one Stop handler.
  - Rotter writes the file through a rename of a 0600 temporary file. It creates the temporary file
    with create_new and O_NOFOLLOW.
  - A file that rotter did not make, an unsafe file or a symbolic link stays as it is. Rotter
    reports it with exit status 2.
- The command for the two hosts changed to `'<exe>' hook <host>-stop || true`. `install claude`
  replaces the old form with the new form. Every `rotter hook …` ends with exit status 0. Before the
  install, rotter checks the path of the binary with `trusted_file`. The path must not contain `$`,
  `` ` ``, NUL or a newline.
- `status` lists the state of claude and grok with the paths. It also shows a read-only check of the
  Claude compatibility. This check tolerates errors. It also shows the result of the trust check of
  the binary.
- `hook grok-stop` and `hook claude-stop` share one core:
  - If `reason` is not `end_turn`, the hook does not block.
  - The cwd of Grok must be an absolute path with no control character.
  - For Grok, rotter writes the note to stderr and does not mark the note as already given.
  - The time limit comes from `rotter.json`. The default is 600.
- The deduplication changed to one "last block" field for each host. The key is the top-level path
  of the repository and the report. Rotter writes the field only after the flush. If either field is
  the same, rotter does not ask again. Rotter stores a note that does not block separately. The note
  does not change the fields.

Not done yet: a test in a real Grok session. The open points are the Stop input and output, if the
handlers run in order, and if only sh is killed at a timeout. Non-goals: the project-level
`.grok/hooks`, the hooks in the Grok TOML settings, and an automatic turn-off of the Claude
compatibility of Grok.

### 4.6 Integration of many hosts (plan revision 11, 2026-09-29)

`plan-multi-agent.md` has five slices. S0 is the existing Grok plan. All five slices are
implemented:

- S0: the Grok host, `|| true`, the trust of the exe and of the target, and the Git hardening of
  Design 10 (see 4.5).
- S1:
  - `src/hosts.rs` is the host abstraction.
  - The claude and grok hosts moved to the shared core.
  - Each host has a loop limit for each session (fail closed).
  - Hardening of the merged file: reread and compare, a `chmod` note, and the identification of the
    entries of other rotter binaries.
  - `rotter hook <any name>` always ends with exit status 0.
  - The Git selection has an excluded tree, an identity of `(st_dev, st_ino)` and a native magic
    check.
  - The Git environment in hook mode has an allowlist.
  - The `Sources` test seam.
  - The env-injectable handling uses `getpwuid_r`. It ignores XDG_*, ROTTER_* and TMPDIR.
- S2: codex, copilot and droid ship. mastracode, devin, cursor and antigravity-cli are marked as not
  supported, according to the contract addendum.
- S3: three shim hosts, pi, letta and opencode. They use OwnedShim, a runtime harness, a shim env
  allowlist and an argv timeout.
- S4 (this round):
  - `docs/hosts.md` has a summary table and the reasons why omp, kilo and hermes are not supported.
  - The README has the state of the 15 hosts, the directory variables and fallbacks, and a table of
    the install commands.
  - `integration status` covers all 15 hosts in scope.
  - The new and extended tests cover that each of the 15 hosts appears exactly once.
  - This round filled three small gaps in the tests (see below).

Not done yet and future items:

- No host was tested in a real session. This includes Claude, Grok, Codex, Copilot, Droid, Pi, Letta
  and OpenCode. In particular, the order of the handlers of Grok and the behavior of the child
  process at a timeout (see 4.5) are not confirmed.
- omp, kilo and hermes: this is a TODO that the user decided. The contract is not researched yet. To
  ship them later, the work must go through the contract addendum process again.
- cursor: the user decided on 2026-09-29 not to support it for now. To support it later, the plan
  must first change in two ways:
  - The command form must change, for example to `{ '<exe>' hook cursor || true; }`. The braces
    `{}` attach the here-document after the whole compound command.
  - The plan must add env-injectable handling. The reason is that the `env` output of the project
    `sessionStart` hook can change the environment of the later hooks.

  Only after these changes is it possible to evaluate again if cursor can ship. This round only
  records this and does not implement it.
- Two facts decide if devin and antigravity-cli can ship: if they run commands through a shell, and
  what their exit statuses mean. They did not publish these facts yet. mastracode is not compatible
  with the `|| true` form unless it changes its rule for a Stop continuation. At this time, it
  continues only on exit status 2.

### External parsers, the configuration file and the parse time limit (user request, 2026-09-28, plan revision 16)

The plan passed the plan review, the security review (no P0 to P2) and the external review. Then the
agent implemented the plan in three parts:

- A (grammar, configuration, timeout):
  - `Grammar` replaces the closed enum of languages as the unit of analysis.
  - `$XDG_CONFIG_HOME/rotter/config.toml` has `parse_timeout_seconds`, `languages`,
    `[language.<name>]` and `[overrides]`.
  - Rotter checks the trust of each level of the path (`resolve_trusted`). If the configuration file
    is inside the repository or is not trusted, rotter turns off the external languages.
  - There is a parse time limit for each file and a soft time limit for the whole hook. The soft
    limit is `min(computed value, installed timeout) − 15 s`.
  - `integration install` writes `timeout` from the configuration.
- B (installer, loader, registry):
  - `rotter parser install|list`.
  - A git grammar is pinned to a commit. A local `path` grammar gets a trust check for each file.
  - Rotter compiles with `cc` in a staging directory inside the cache. The child process gets only
    the environment variables on an allowlist.
  - The loader does the lstat check and the dlopen only when it meets a file of that language. A
    language that is not installed gives `parser_not_installed`.
- C (fixes of the existing temporary paths and of the integration):
  - The temporary root of `Scratch` goes through `resolve_trusted`. Rotter does not accept a path
    that contains `:`.
  - Each diff uses a new `diff-<n>/`. Rotter creates the input with create_new and O_NOFOLLOW.
    `GIT_CEILING_DIRECTORIES` limits the search.
  - Rotter copies the private index only from a regular file. It keeps the mtime. If it does not,
    the racily-clean decision of Git misses a change of the same size.
  - The write of settings.json is atomic (0600, fchmod). It does not follow a symbolic link.
    Only the install makes a backup. The uninstall deletes a backup that is a regular file.
  - Rotter looks for git only in the absolute path entries of PATH.
  - Rotter quotes the hook command with `shell_quote`.
  - Rotter deduplicates a note about the configuration for each session.
  - If a timeout is not an integer, `integration status` shows it in a readable form.
  - The loader also does not accept a `parsers/` directory and a library that are inside the
    repository.

The network is necessary for a manual check of the registry. The check ran outside the sandbox
because of the sandbox proxy. A setting in the git configuration file is necessary for the proxy,
and the allowlisted environment of the installer does not read that file. For each grammar in the
table below, `rotter parser install <name>` succeeded. Then `extract --full` on a small sample file
of that grammar reported at least one unit that has a leading comment:

| Name | tag | revision | Library file name |
| --- | --- | --- | --- |
| python | v0.25.0 | `293fdc02038ee2bf0e2e206711b69c90ac0d413f` | `python-293fdc02…-6c1d2d18.dylib` |
| javascript | v0.25.0 | `44c892e0be055ac465d5eeddae6d3e194424e7de` | `javascript-44c892e0…-4f8bcb2e.dylib` |
| typescript | v0.23.2 | `f975a621f4e7f532fe322e13c4f79495e0a7b2e7` | `typescript-f975a621…-c8c65251.dylib` |
| hcl | v1.2.0 | `fad991865fee927dd1de5e172fb3f08ac674d914` | `hcl-fad99186…-52bd1e51.dylib` |
| dockerfile | v0.2.0 | `868e44ce378deb68aac902a9db68ff82d2299dd0` | `dockerfile-868e44ce…-0a13bab2.dylib` |

The name of the library file comes from the revision and from an FNV-1a hash of the location and the
symbol. This document does not record the number of units of each item. The new dependencies `toml`
and `libloading` are pinned with `=`. `cargo audit` is not available in this environment and did not
run.

Known limits:

- Rotter checks the parse time limit only between the steps of the parser. If the external scanner
  is stuck in its own C loop, rotter does not stop it. The time limit of the whole hook is soft. A
  git child process or one slow file can still go over it. Only the timeout of the host is a hard
  limit. Rotter reads only the settings.json of the user level.
- The C code of an external grammar runs inside the process. The constructor runs at load time. A
  memory-safety error in a scanner has the same effect as any code that runs with the identity of
  the user. Rotter does not do a dlopen based on a file descriptor. It does not check the extended
  ACL of macOS.
- Rotter does not read the proxy and the CA in the git configuration file. A toolchain that depends
  on `LD_LIBRARY_PATH` fails. ccache can write to HOME.
- Rotter now does not accept a TMPDIR that the group can write to. A TMPDIR of this type is common
  in shared CI. Rotter also does not accept a settings.json that is a symbolic link or a FIFO. On
  2026-09-28 the user confirmed that rotter continues not to accept a settings.json that is a
  symbolic link. This prevents a silent change of a dotfile-managed link into a regular file. Access
  through a symbolic link to a directory, for example `~/.claude -> ~/.config/claude`, still works.
- Rotter is verified only on `aarch64-apple-darwin`. The constants O_NOFOLLOW and O_NONBLOCK are
  defined only for macOS and for Linux x86_64 and aarch64.
