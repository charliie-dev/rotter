---
id: parser-cache-trust
tests:
  - only_a_private_directory_and_a_regular_file_are_accepted
  - inputs_must_be_regular_owned_and_not_writable_by_others
behaviors: [parser-cache-trust]
covers: [src/grammar.rs]
---

# Rotter accepts a cache directory with mode 0700, and a compile input only if others cannot write it.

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

## Why

- `private_dir` is part of the load of a library. Rotter uses it for the directories `rotter` and
  `rotter/parsers` in the cache. It also must have the current user as the owner and exactly mode
  0700. The test `loader_refuses_unsafe_cache_layouts` of `install-loader-cache-trust` asserts that
  rotter does not load a library if `rotter` has mode 0750 or `parsers/` has mode 0770. No test
  gives a load a directory that another user owns.
- Rotter uses `trusted_input` for the compile inputs of a local grammar source and for the `git`
  program that it selects from `PATH`. `open_regular` is a different check, and rotter also uses it
  in `src/git.rs` and `src/integration.rs` to read other files.
- If another user can write the cache directory or an input file, that user can replace the code
  that rotter compiles or loads.
- If rotter reads a file through a symbolic link, it reads the content of another place. If rotter
  opens a FIFO or a socket, it can hang or read data that it does not expect.
- If rotter treats a path through a file as missing, it hides a mistake in the path setting.
