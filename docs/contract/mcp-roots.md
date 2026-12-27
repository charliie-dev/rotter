---
id: mcp-roots
tests:
  - mcp_reads_only_repositories_under_its_roots
  - mcp_default_root_admits_a_separate_git_directory
  - mcp_defaults_to_the_repository_it_starts_in_and_returns_cli_notes
  - mcp_defaults_to_the_working_directory_if_its_top_level_has_another_git_directory
  - within_accepts_only_a_top_level_inside_a_root
  - mcp_roots_take_root_pairs_or_default_to_the_working_repository
  - mcp_does_not_wait_on_a_fifo_worktree_entry
  - mcp_checks_the_roots_before_it_runs_git
behaviors: [mcp-roots]
covers:
  - src/main.rs::mcp_roots
  - src/main.rs::mcp_command
  - src/main.rs::mcp_extract
  - src/main.rs::extract_parsed
  - src/main.rs::check_repository
  - src/main.rs::within
  - src/main.rs::roots_text
  - src/main.rs::canonical
  - src/main.rs::load_config
  - src/git.rs::registered_worktree
  - src/git.rs::git_dir
  - src/git.rs::common_dir
  - src/git.rs::one_git_dir
  - src/grammar.rs::open_regular
  - src/grammar.rs::OPEN_FLAGS
  - src/mcp.rs::call_tool
---

# The MCP `extract` tool reads only a repository in a `--root`, with its git directories, except for a registered linked worktree.

## Contract

- `--root <dir>` of `rotter mcp` can occur more than one time. Rotter does not start the server, and
  it gives an error, in these cases:
  - `--root` has no value
  - an argument other than `--root`, `--help` or `-h` is given, for example `--pretty`
  - the path does not exist or is not a directory.
- If no `--root` is given, the root is the top level of the repository of the working directory.
  If the git directory of the repository is not in the top level, rotter also adds that git
  directory as a root. Examples are `--separate-git-dir`, a submodule and a linked worktree. If git
  is too slow, see `git-child-limit`.
- Without `--root`, rotter also asks git for the git directory from the top level. If this is not
  the git directory of the working directory, or if there is none, the only root is the working
  directory.
- If a call has no `directory`, rotter uses the working directory of the server. In the test, the
  `--root` is the parent of the repository, and the server starts in a directory of the repository.
- If the path of `directory` is not in a root, rotter returns `isError: true`. The text has
  `the roots this server may read`.
- If `directory` does not exist, the text is the same as for a path outside the roots. It is
  `<directory> is not a directory inside the roots this server may read: <roots>`, with the
  directory as the call gave it.
- Rotter resolves `directory` to a real path and makes sure that the path is in a root. Only after
  that, it runs git there. In the test, a `git` wrapper on `PATH` logs no call for a directory
  outside the roots.
- The top level of the repository must be in a root. A top level that is the root itself is in the
  root.
- Rotter does not accept these repositories:
  - a sibling repository whose top level is not in a root
  - a `.git` file that points to the directory of a repository that is not in a root
  - a symbolic link to a repository that is not in a root
  - a repository whose `.git/commondir` points to a repository that is not in a root.
- The only exception is a linked worktree whose top level is in a root. Its git directory and its
  shared git directory can be outside the roots if all these conditions are true:
  - Its git directory is directly in the `worktrees/` directory of its shared git directory.
  - The `gitdir` file of that entry points back to the `.git` of this worktree. The path can be
    absolute or relative.
  - The `.git` of this worktree is a regular file.
- Rotter does not accept these linked worktrees:
  - a worktree that uses the `.git` file of the entry of another worktree
  - a worktree whose `.git` is a symbolic link, also when the content is the same
  - a worktree whose entry has a `gitdir` that is a symbolic link, also when the content is the same
  - an entry that someone wrote by hand in a root and that is not in the `worktrees/` directory of
    its shared git directory. Its `commondir` points outside the roots.
- Rotter reads a linked worktree in a root when its repository is in a root too.
- When rotter reads the `gitdir` file of a worktree entry, it does not wait for a FIFO. If `gitdir`
  is a FIFO, rotter does not wait for it and sends one result for the request. When stdin closes,
  the server stops.
- In MCP, rotter puts each note that the CLI prints on stderr in the result, as a text content
  after the report. An example is `external languages disabled` when the configuration file is not
  usable. The first note is the second text content of the result.

## Why

- A worktree entry is the directory that git keeps for a linked worktree, in
  `<shared git directory>/worktrees/<name>`. It holds the files `gitdir`, `commondir` and `HEAD`.
- If the working directory is not in a repository, the default root is the working directory. The
  test `mcp_serves_extract_and_the_skill_until_stdin_closes` of `mcp-extract-tool` asserts this. It
  starts the server in a directory that is not a repository and reads a repository under it.
- The text for a `directory` that does not exist is the same as for a path outside the roots. Thus a
  call cannot learn from the text if a path outside the roots exists.
- When rotter reads the `gitdir` file, it opens the file with `O_NOFOLLOW`. The path comparison
  itself follows symbolic links (`canonicalize`).
- The `gitdir` file can hold an absolute path or a relative path. The test of the relative path
  runs only with git 2.48 or later, because older git writes an absolute path.
- The CLI prints its notes on stderr. In MCP, rotter collects them and does not print them. If
  there are two or more notes, each note is one text content (see `mcp-extract-tool`).
- The client starts the MCP server. The read limits and the sandbox of the host do not apply to the
  server. The roots are the limit that stops the model from a read of a repository outside the
  scope.
- git reads refs and objects from the git directory and from the shared git directory. If rotter
  checked only the top level, a `.git` file or a `commondir` can point the read to another
  repository.
- git makes a linked worktree in the normal way, so it must work. Only the form that git itself
  records is valid. A forged entry cannot use this exception.
- One FIFO must not block the whole server.
- The default root must include a submodule and a repository with `--separate-git-dir`. If it does
  not, a server that starts in such a repository cannot read its own repository.

## Not guarded

- If rotter does not start the server because of its arguments, it prints `rotter: <message>` and
  the usage on stderr. It stops with exit status 2.
