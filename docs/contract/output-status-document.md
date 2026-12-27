---
id: output-status-document
tests:
  - status_document_covers_every_state
behaviors: [output-json, integration-status]
covers:
  - src/integration.rs::MIN_HOOK_TIMEOUT
  - src/integration.rs::shim_timeout
  - src/integration.rs::hook_timeout
  - src/integration.rs::trusted_exe
  - src/integration.rs::ours
  - src/integration.rs::read_settings
  - src/integration.rs::object
  - src/integration.rs::owned_installed
  - src/integration.rs::shim_status
  - src/integration.rs::describe
  - src/integration.rs::merged_status
  - src/integration.rs::owned_status
  - src/integration.rs::compat_status
  - src/integration.rs::codex_status
  - src/integration.rs::Status::json
  - src/integration.rs::status
  - src/hosts.rs::CLAUDE
  - src/hosts.rs::GROK
  - src/hosts.rs::COPILOT
  - src/hosts.rs::PI
  - src/hosts.rs::HOSTS
  - src/hosts.rs::UNSUPPORTED
  - src/git.rs::path_entries
  - src/git.rs::select
  - src/git.rs::Git::summary
  - src/config.rs::DEFAULT_PARSE_TIMEOUT
  - src/render.rs::table
  - src/render.rs::status
  - src/main.rs::main
  - src/main.rs::document
  - src/main.rs::finish
  - src/integration.rs::hook_file
  - src/hosts.rs::CODEX
  - src/hosts.rs::DROID
  - src/hosts.rs::LETTA
  - src/hosts.rs::OPENCODE
---

# `rotter integration status` prints one `rotter.status/1` document that lists the state of each host in the order of the table.

## Contract

- stdout is one JSON document that ends with `}\n`. The `tool` is `rotter` and the `schema` is
  `rotter.status/1`. The top-level keys are `tool`, `schema`, `hosts`, `compat`, `git` and
  `executable`, in this order. The exit status is 0.
- `hosts` lists these hosts in this order: claude, grok, codex, copilot, droid, pi, letta, opencode,
  omp, kilo, hermes, mastracode, devin, cursor, antigravity-cli. The keys of each item are `id`,
  `support`, `state`, `path`, `detail` and `notes`, in this order.
- The Claude item for an installed hook is `support: "stable"`, `state: "installed"`,
  `detail: "installed (current)"` and `notes: []`. Its `path` is the path of settings.json.
- The `state` depends on the installation:
  - `mismatch`, if the installed hook is not the hook that `install` writes now. An example is a
    pi shim with the timeout 61, when the expected timeout is 90. The default
    `parse_timeout_seconds` is 60. Then the `detail` starts with
    `installed (timeout 61, expected 90)`. After a semicolon and the word `run`, it ends with the
    command `rotter integration install pi`.
  - `foreign`, if the file at the path of rotter is not what rotter wrote. The `path` is null. For
    grok and copilot (`hooks/rotter.json`), the `detail` is
    `<file> is not managed by rotter; left alone`. For a shim host, see `shim-install-owned-render`.
  - `other_binary`, if the entry was installed for another binary. The `detail` quotes that
    command.
  - `error`, if rotter cannot parse the `settings.json` file of Claude or the `hooks.json` file of
    codex or droid. The `detail` names that file.
  - `not_installed`, if nothing is installed. The `detail` is `not installed`.
- The `notes` of codex remind the user that Codex runs a new or changed hook only after the user
  trusts it in `/hooks`.
- For the 7 hosts that are not supported, `support` is `unsupported`, `state` is null and `detail`
  is a string that gives the reason. For pi, `support` is `experimental`.
- `compat` tells if Grok can run the rotter hook of Claude Code. Grok reads the hooks in
  `$HOME/.claude/settings.json` (its Claude compatibility). Rotter does not check if this
  compatibility is on. `compat` has three cases:
  - If that file has no hook entry of rotter, `compat` is
    `{"state": "not_found", "detail": null}`.
  - If that file has such an entry, `state` is `found`. The `detail` ends with
    `(<path of that file>)`. The entry can be the entry of another rotter binary.
  - If rotter cannot parse that file, `state` is `unknown`. The `detail` starts with
    `Claude compatibility entry unknown: `.
- `git.path` is the real path of the git that rotter uses. `git.detail` starts with `git version `.
  If PATH has a directory that rotter does not trust before that git, the `detail` also has
  `; untrusted PATH entries before it were skipped: PATH entry <directory>`, and then the reason.
  An example is a directory that the group can write to. Rotter lists such a directory also when
  it has no git in it. If PATH has no such directory, this part does not appear.
- If the binary is trusted, `executable` is
  `{"path": <path of the binary>, "trusted": true, "detail": "safe to register"}`.
- `--pretty --color=never` prints a table with no ESC. The first line starts with `host `. The 15
  hosts have one row each in the same order. The `support` column is left aligned and has at least
  two spaces before it. After the table there are three lines that start with `grok compat `,
  `git ` and `executable `.

## Why

- The hosts and the keys have a fixed order, so a program that reads this document does not have to
  guess the format.
- Each `state` other than `installed` is a case where the user must act. The `detail` tells the
  user the next step.
- If the hook file of one host is broken, it affects only the item of that host. Rotter lists the
  state of the other hosts.
- If rotter cannot read the file of `compat`, `status` still stops with exit status 0. The test
  `status_compat_check_is_read_only_and_tolerant` of `host-status-reports-each-host` asserts this
  for a file that is not readable and for a FIFO. The test of this Contract asserts `unknown` for a
  file that rotter cannot parse.
- The entry of rotter for `compat` can be the entry of another rotter binary, because the path of
  such a binary ends with `/rotter`.
- The expected timeout is 90 because the default `parse_timeout_seconds` is 60. Then the timeout is
  the larger of 60 and 60 + 30.
- With `git` and `executable`, the user sees before an install which git the hook will use. The
  user also sees if the binary passes the trust check.
