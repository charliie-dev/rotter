---
id: config-off-inside-repository
tests:
  - untrusted_or_repository_config_is_ignored_with_a_note
  - a_config_directory_linked_into_the_repository_is_off
  - a_repository_link_reached_through_an_alias_of_the_repository_turns_the_config_off
  - a_directory_link_in_the_repository_anywhere_on_the_way_turns_the_config_off
  - a_config_in_the_repository_named_through_a_firmlink_is_off
  - a_link_kept_in_the_repository_on_the_way_to_the_config_turns_it_off
  - a_directory_or_repository_that_cannot_be_stated_counts_as_the_repository
  - a_config_inside_the_repository_is_off_on_the_hook_path
  - the_outer_repository_of_a_nested_repository_does_not_turn_the_config_off
behaviors: [config-trust]
covers: [src/config.rs, src/integration.rs]
---

# If the path to the configuration file enters the top directory of the analyzed repository, rotter turns the configuration file off for this repository.

## Contract

- Rotter records each directory below `/` that it enters when it resolves the path of the
  configuration file. This includes the directories that it passes when it follows a link.
- The analyzed repository is the top level that git gives for the run
  ([docs/terms.md](../terms.md)).
- If one of these directories is the top directory of the analyzed repository, rotter does not use
  the configuration file for this extraction.
  - Rotter uses the default configuration.
  - On the CLI, rotter prints this note on stderr:
    `config <path> is inside the repository <repo> or reached through it; it is off for this repository; external languages disabled`.
  - Files of an external language have the status `not_in_scope`.
- Rotter compares the device and the inode to find out if two directories are the same. Therefore,
  all these cases count:
  - The configuration file is in the repository (for example `.config/rotter/config.toml` of the
    repository), or is a link to a file in the repository.
  - The `rotter` configuration directory is a link to a directory in the repository. This is true
    even if the `config.toml` in that directory is a link back to a file outside the repository.
  - The path goes through an alias link outside the repository that points to the repository. Then
    it goes through a link in the repository that points outside.
  - The repository is not on the path but is only on the target of a link. This includes a chain of
    35 links.
  - A relative link on the way to the configuration file passes through a link in the repository.
  - On macOS, the path starts with `/System/Volumes/Data` (a firmlink: another name for the same
    data volume) and leads to a configuration file in the repository.
- Rotter does not record `/` itself, so a repository whose top directory is `/` does not turn the
  configuration file off. The test gives `/` as the repository.
- Rotter compares the recorded directories only with the top directory of the analyzed repository.
  For a nested repository, this is the innermost top directory. The outer repository does not turn
  the configuration file off. In the test, the configuration file is in the outer repository.
- If rotter cannot get the device and the inode of a directory on the way, or of the repository,
  rotter turns the configuration file off.
- The configuration file itself must still pass the owner and permission checks. If it does not
  pass, rotter prints a note with `refused`.
- A `rotter hook` command has the same rule. If the configuration file is in the analyzed
  repository, the hook gives the note with `inside the repository`.
  - The hook does not use an external language of that file.
  - In the test, a changed file of that language does not give `could not be analysed`.

## Why

- A person who controls any directory on the way can decide where the path ends. The content of a
  repository can then choose the configuration file of the user and the library that rotter loads.
- A comparison of path strings is not safe. An alias link, a firmlink or a different letter case can
  get around it. A comparison of the identity of the directory (the device and the inode) does not
  change with the spelling of the path.
- The outer repository of a nested repository can hold the configuration of the user on purpose. An
  example is a home directory that is a repository. For git, the rule is stricter:
  `git-repository-git-never-run` also excludes the outer repository.
- If rotter cannot find the identity, it cannot exclude that the directory is the repository. It is
  safe to treat it as the repository.
- Rotter resolves the path from `/`. A path to any place in the repository enters the top directory
  of the repository first, so a comparison with the top directory is enough.
- Rotter does this check in each command that analyzes a repository: `rotter extract`, the `extract`
  tool of `rotter mcp`, and each `rotter hook` command. The hook calls `config::load` with the top
  directory in `src/integration.rs`. For Claude and Codex, it sends the note as `systemMessage`.
  For the other hosts, it writes the note to stderr. The test
  `a_config_inside_the_repository_is_off_on_the_hook_path` calls `evaluate` with the configuration
  file in the repository, and with the same file outside it.
- The test `a_config_in_the_repository_named_through_a_firmlink_is_off` compiles only on macOS, so
  `imp:run` of this Contract fails on Linux.
