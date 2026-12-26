# Terms of the Contracts

The [Contracts](contract/) use these terms. This page is a list of definitions and not a Contract.
The rules are in the Contracts.

## Units of a report

- **Unit**: a syntax node of a kind that the grammar lists in `units`. Examples are a function, a
  declaration and a configuration key. If no such node holds some code, the unit of that code is the
  syntax node directly below the root that holds it.
- **Comment unit**: a comment that belongs to no unit. Rotter treats it as a unit.
- **Side**: the snapshot of a file before the change or after the change.
- **Diff mode**: `extract` with `--staged`, `--worktree` or `--base`. In the `--full` mode there is
  no before side.
- **Row**: one line of a file. The report counts rows from 1, as in `range.lines`. If a Contract
  counts from 0, it says so.
- **Gap**: a position between two adjacent rows of one side. At a gap, lines exist only on the other
  side.
- **Changed unit**: a unit to which rotter maps a changed row or a gap.
- **Kept unit**: a changed unit that is not inside another changed unit.
- **Changed name**: a name that a changed unit declares and whose users rotter searches for.
- **User**: a unit in the same file that has a changed name as an identifier, outside the kept unit
  that shows that name.
- **Reference unit**: a user that rotter adds to the report. Its `selected_by` is `"reference"`.
- **Selected unit**: a changed unit or a reference unit. In the `--full` mode, it is a unit under
  which rotter lists a comment.

In diff mode, `units` has each selected unit that is not inside another selected unit, and no other
unit. The text of the outer unit already contains the inner unit. In the `--full` mode, `units` has
each selected unit, and no other unit.

## Files and runs

- **In scope** (a file): rotter knows the language of the file, or marks the file as
  `unsupported_dialect`. That status is for a shell dialect that rotter cannot parse, and for a
  `.sh` file whose shebang names another program. Rotter lists a file that is not in scope and does
  not analyze it.
- **Run**: one extraction. The **run deadline** is the time after which rotter starts no new file
  side. The **parse limit** is the time limit for one side of one file.
- **Top level** (of a repository): the top directory of the working tree that git gives for the
  analyzed directory. For a nested repository, it is the top directory of the inner one.
- **The library**: a compiled grammar in the cache. For the Rust library of rotter, a Contract
  writes "library API". Rotter does not publish that library.

## Hosts

- **Host**: a coding agent that `rotter integration status` lists. Rotter installs its hook only for
  a supported host. [hosts.md](hosts.md) has the facts for each host. If that page and a Contract
  are different, the Contract applies.
- **Shim host**: a host for which rotter installs a small program, the shim. These are pi, letta and
  opencode.
- **Injectable host**: a host with the flag `injectable` in `src/hosts.rs`. For such a host, the
  hook ignores the directory variables of its environment (see `config-injectable-sources`). Today
  these are the same three hosts, but it is another property. Claude is not one of them, although a
  project can set its hook environment. [hosts.md](hosts.md) gives the reason.
- **Hook file**: the file of a host in which the hook is registered.
- **Note**: information for the user that does not ask for a review. The CLI prints a note on
  stderr, and `rotter mcp` gives it with the tool result. A JSON document can also have notes, in
  its field `notes`. For a hook, `hook-failure-notice` in [behaviors.md](contract/behaviors.md)
  gives the channel of each host.
- **S0**: the stage before the host table. No release has it.
