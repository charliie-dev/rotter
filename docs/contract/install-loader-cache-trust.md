---
id: install-loader-cache-trust
tests:
  - loader_refuses_unsafe_cache_layouts
  - cache_inside_the_analysed_repository_is_not_loaded
  - cache_reached_through_a_link_in_the_analysed_repository_is_not_loaded
  - library_inside_the_analysed_repository_is_not_loaded
behaviors: [parser-cache-trust, parser-not-installed]
covers:
  - src/grammar.rs::Grammar::language
  - src/grammar.rs::Grammar::install_hint
  - src/grammar.rs::Grammar::library
  - src/grammar.rs::Grammar::load
  - src/grammar.rs::key
  - src/grammar.rs::parsers_dir
  - src/grammar.rs::cache_base_entered
  - src/grammar.rs::private_dir_of
  - src/config.rs::load
  - src/config.rs::parse_in
  - src/config.rs::through_repository
  - src/config.rs::safe_dir
  - src/config.rs::resolve_trusted_entered
  - src/config.rs::lstat
---

# Rotter does not load an external grammar if the cache path or the library is unsafe or is in the analyzed repository.

## Contract

- In these cases rotter does not load the library. The status of the file is `parser_not_installed`
  and `detail` mentions `rotter parser install <name>`:
  - The library is writable by the group.
  - The library is a symbolic link.
  - `parsers/` is a symbolic link or is writable by the group.
  - `<cache>/rotter` has mode 0750.
  - A directory above them on the path to the cache is writable by the group, and it is not a sticky
    directory that root owns.
  - `XDG_CACHE_HOME` is a symbolic link, and a directory on the path that it points to fails the
    same check.
- If the location of the library is a directory, `detail` says that it `is not a regular file owned
  by you`.
- After the cause is removed (the mode, the link or the owner is correct again), rotter loads the
  library. If `XDG_CACHE_HOME` points through a
  symbolic link and each level of the path is safe, rotter also loads it.
- If the key in the file name is different from the key of the current source, rotter does not load
  the library. `parser-library-key` defines the key.
- If the cache is in the analyzed repository, rotter does not load the library. `detail` says
  `inside the repository`.
- If the cache is outside the repository but `XDG_CACHE_HOME` reaches it through a symbolic link in
  the repository, rotter does not load the library. `detail` says `reached through it`.
- The analyzed repository is the top level that git gives for the run
  ([docs/terms.md](../terms.md)). This is the same rule as in `config-off-inside-repository`.
- If the analyzed repository is `<cache>/rotter` or is `parsers/` itself, rotter does not load the
  library.

## Why

- Rotter also does not load the library if `<cache>/rotter` or `parsers/` is not a directory of the
  current user with mode exactly `0700`. The owner and the other modes of `private_dir` are in the
  test of `parser-cache-trust`.
- When rotter loads a library, the constructor of the library runs in the process at once. If
  another user can change any level of the path, that user can run code in the process of the user.
- The analyzed repository can have content that the user does not trust. If the repository decides
  which library rotter loads, the repository runs code.
- A path that reaches the cache through a symbolic link is also in the repository. If it was not, a
  repository can skip the check with one link.
- Rotter loads only a library with the same key. After the source changes, rotter does not use an
  old compile result by mistake.
