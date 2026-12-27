---
id: parser-cache-trust
tests:
  - only_a_private_directory_and_a_regular_file_are_accepted
  - inputs_must_be_regular_owned_and_not_writable_by_others
  - a_private_directory_is_created_only_below_an_existing_one
behaviors: [parser-cache-trust, parser-install]
covers:
  - src/grammar.rs::private_dir
  - src/grammar.rs::private_dir_of
  - src/grammar.rs::parsers_dir
  - src/grammar.rs::open_regular
  - src/grammar.rs::trusted_input
  - src/install.rs::ensure_private_dir
---

# Rotter accepts only a private cache directory and a compile input that others cannot write, and it makes no cache directory below a missing parent.

## Contract

- `private_dir` accepts a directory with mode 0700. It does not accept a regular file with mode
  0700.
  - It does not accept a directory with mode 0755, 0750, 0701, 1700 or 0770.
  - It does not accept a directory that another user owns. The test uses `private_dir_of`, which
    takes the user as a parameter.
- `trusted_input` accepts a regular file that belongs to the current user or to root, if group and
  others cannot write it.
  - Rotter accepts mode 0644 and mode 0444 of a file that root owns.
  - Rotter does not accept a file of another user, mode 0664, mode 0646, or a file that is not a
    regular file.
- `open_regular` opens only a regular file. It does not check the owner or the mode of the file.
  - If the file does not exist, it returns `Ok(None)`.
  - If the path is a symbolic link, it does not accept the path and says `is a symbolic link`.
  - If the path is not a regular file (for example a socket), it does not accept the path and says
    `is not a regular file`.
  - If the path goes through a regular file as if it were a directory, it returns an error. It does
    not treat the path as missing.
- `ensure_private_dir` creates one cache directory. If the parent of the directory does not exist,
  it reports `cannot create …`.

## Why

- `private_dir` is part of the load of a library. Rotter uses it for the directories `rotter` and
  `rotter/parsers` in the cache. It also must have the current user as the owner and exactly mode
  0700. The test `loader_refuses_unsafe_cache_layouts` of `install-loader-cache-trust` asserts that
  rotter does not load a library if `rotter` has mode 0750 or `parsers/` has mode 0770.
- Rotter uses `trusted_input` for the compile inputs of a local grammar source and for the `git`
  program that it selects from `PATH`. `open_regular` is a different check, and rotter also uses it
  in `src/git.rs` and `src/integration.rs` to read other files.
- If another user can write the cache directory or an input file, that user can replace the code
  that rotter compiles or loads.
- If rotter reads a file through a symbolic link, it reads the content of another place. If rotter
  opens a FIFO or a socket, it can hang or read data that it does not expect.
- If rotter treats a path through a file as missing, it hides a mistake in the path setting.
- Rotter creates the cache directories one level at a time. At each level it can check the owner and
  the permissions, and it does not create the cache under a directory that another user controls.
  The deepest parent directory that exists must pass the trust check.
- `ensure_private_dir` makes the directory with mode 0700. `parser install` first makes the cache
  base and `rotter`, so the helper never meets a missing parent in this command.
- The test of `extract-uses-installed-library` asserts the rest. For a new cache base, `parser
  install` succeeds if the umask is `002` and `TMPDIR` is not writable. The five directory levels
  have mode `0700`.

## Not guarded

- Rotter does not load a library from a cache directory that another user owns. The listed tests
  check this only for the helper.
