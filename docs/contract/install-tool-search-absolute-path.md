---
id: install-tool-search-absolute-path
tests:
  - a_tool_on_path_that_is_not_executable_is_skipped
  - a_git_on_a_relative_path_entry_or_without_execute_permission_is_not_used
  - a_tool_that_others_can_replace_or_the_repository_holds_is_not_used
  - a_toolchain_of_the_repository_does_not_reach_the_compiler
  - a_wrapper_starts_with_the_path_of_its_entry
  - the_compiler_gets_no_empty_path
  - a_link_through_the_repository_counts_whoever_owns_the_directories
  - a_path_through_procfs_is_not_used
behaviors: [parser-install]
covers:
  - src/install.rs::Tool::name
  - src/install.rs::tool_path
  - src/install.rs::usable
  - src/install.rs::leads_to_directory
  - src/install.rs::find_tool
  - src/install.rs::child_env
  - src/install.rs::Build::run
  - src/git.rs::walk
  - src/git.rs::inside
  - src/git.rs::path_entries
  - src/git.rs::ToolPath::new
  - src/git.rs::ToolPath::through_repository
  - src/git.rs::ToolPath::names_repository
  - src/git.rs::ToolPath::links_through_repository
  - src/config.rs::safe_dir
  - src/config.rs::resolve_trusted_entered
  - src/config.rs::trusted_file_entered
---

# `parser install` uses only a `cc` and a `git` that no other user can replace and that are not in the repository.

## Contract

- To find `cc`, rotter skips a file with the same name that has no execute permission.
- To find `cc` and `git`, rotter looks only at the absolute entries of PATH. In the test, a relative
  entry has a `cc` or a `git` that fails, and rotter does not use it.
- Rotter skips a `git` file that has no execute permission in the same way. If no usable `git`
  exists, the error says `cannot find git on the trusted absolute entries of PATH`.
- Rotter skips a PATH entry if a level of it does not pass the rules of `config-trusted-path`. An
  example is a directory that the group can write. It also skips a `cc` or a `git` file that the
  group or other users can write.
- These rules use the owner and the mode. Rotter does not examine the extended ACLs of macOS.
- Rotter skips a PATH entry in the repository of the working directory. This is the tree of the
  topmost directory that has a `.git` entry.
- A link can lead into this repository or be in it. Rotter then skips the PATH entry, the `cc` or
  the `git` that the link leads to.
- The same applies to a path that goes through `/proc`, for example `/proc/self/cwd/bin`.
- A skipped PATH entry is not in the PATH of `cc` and `git`. An entry with a `cc` or a `git` that
  rotter skipped for one of these reasons is also not in it.
- Rotter also skips a PATH entry that other users can write and that root owns, for example `/tmp`.
- A directory with the name `cc` or `git` is not a program, and its PATH entry stays usable. The
  same applies to a link to a directory, if the link passes the rules for a program.
- If `cc` or `git` is a link without a target, rotter skips it. Its PATH entry is then not in the
  PATH of `cc` and `git`.
- Rotter skips a PATH entry if its path without links contains `:`. The error does not name it.
- If no entry is left for the PATH of `cc` and `git`, this PATH is `/dev/null`.
- `DEVELOPER_DIR` and `SDKROOT` do not reach `cc` and `git` if they name a directory of this
  repository. The same applies if a link on the way to that directory is in this repository, or if a
  link has no target. A value with the component `..` also does not reach them.
- If no usable program exists, the installation fails. The error gives this data:
  - each entry and each program that did not pass the rules of `config-trusted-path`, with the
    reason
  - each entry that root owns and that other users can write, with the reason
  - each program outside the repository that is a link into it or through it
  - each program that is a link without a target
  - if there is a repository, its path, with the text `entries inside the repository`
- A `cc` can be a script or a symbolic link, for example the wrapper of a compiler cache. Rotter
  starts it with the name `cc`, in the PATH entry as the user wrote it, also if the entry is a link.
- If `cc` or `git` fails, the `detail` of the grammar starts with the path of the program.

## Why

- Rotter skips a file that is not executable. A broken `cc` at the start of PATH then does not stop
  the installation.
- A relative entry changes with the current directory. The content of a repository can then choose
  the program that rotter runs.
- The output of `cc` is a library that rotter loads in each later run. A `cc` that another user can
  replace gives that user control of these runs. The extraction uses the same rule for its git (see
  `git-untrusted-candidates-skipped`).
- The group can write `/opt/homebrew/bin` by default. Rotter then uses the next `cc`, for example
  `/usr/bin/cc`.
- Only the repository is not usable, and not each directory below the working directory. A user
  often starts `parser install` in the home directory, which holds usual PATH entries. If the home
  directory is a repository, these entries are not usable. If rotter then finds no program, the
  error tells the user.
- A program can read an empty PATH as the working directory. There is no program below `/dev/null`.
- Rotter does not examine what a trusted `cc` starts, for example the interpreter of a script. The
  owner of that `cc` is the user or root, and the owner chose it.
- `/proc/self/cwd` is the working directory of the process that reads it. In a `cc` or a `git` that
  rotter starts, this can be a directory with content of a grammar repository.
- A wrapper can find its toolchain from the path that started it. Each link on this path passes the
  same rules, so the path without links is not safer.
- A compiler cache looks for the real compiler in its PATH. It must not find a program that rotter
  skipped.
- The kernel goes up from the directory that a link names. But for some files, for example
  `SDKSettings.plist`, `xcrun` of macOS removes `..` as text. Such a value can thus name two
  directories.
- On macOS, `/usr/bin/cc` and `/usr/bin/git` start the programs of `DEVELOPER_DIR`. Rotter does not
  apply the rules of `config-trusted-path` to this directory, because the group can write
  `/Applications`, where Xcode usually is.
