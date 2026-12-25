---
id: config-invalid-is-error
tests:
  - invalid_config_is_an_error
  - invalid_values_and_unknown_keys_are_errors
behaviors: [config-file]
covers: [src/config.rs, src/main.rs]
---

# When the configuration file has an unknown key or an invalid value, rotter reports an error.

## Contract

- Rotter does not ignore the unknown key or the invalid value.
- Assume that the configuration file passes the owner and permission checks (see
  config-trusted-path). Assume also that it is outside the analyzed repository (see
  config-off-inside-repository).
  - If its content is not valid, `rotter extract` stops with exit status 2.
  - The message on stderr contains `config.toml`.
- Each of these is an error:
  - `parse_timeout_seconds` is not an integer from 1 to 3600 (0, -1, 3601, a string and a decimal
    number are errors).
  - The top level or a `[language.<name>]` table has an unknown key.
  - `languages` lists a name that is not in the registry, lists the same name two times, or lists a
    name that `[language.<name>]` also defines.
  - A language name does not match `^[a-z][a-z0-9_]*$`, or has the name of a built-in language (for
    example `go` or `sh`).
  - `url` does not start with `https://` (for example `-x`, `--upload-pack=x`, `ext::sh -c x` or
    `http://...`), or contains a space.
  - `url` has no `revision`.
  - `revision` does not have 40 characters.
  - `location` is an absolute path or contains `..`.
  - The language sets `url` and `path` together, or sets `path` with `revision`.
  - `path` is an empty string.
  - `symbol` does not match `^tree_sitter_[a-z0-9_]+$`, or points to a scanner function (a name that
    contains `_external_scanner_`).
  - `extensions` contains an extension of a built-in language (for example `lua` or `yml`) or
    contains `/`.
  - Two languages declare the same extension.
  - A `filenames` pattern is `*`, contains `**`, or contains `/`.
  - Two languages declare the same `filenames` pattern (the same text).
  - `units` is an empty array.
  - A prefix of `directives` is an empty string, or a label does not match `^[a-z][a-z0-9_]*$`.
  - `[overrides]` points to a language that is not built-in and is not turned on.

## Why

- If rotter silently ignores a key with a typing error, the user thinks that the setting is active.
- Rotter gives the values of `url`, `revision` and `symbol` to git, to the compiler and to the
  dynamic loader. Rotter must stop a value that a tool can read as an option, or that points to a
  function that is not a grammar.
- If an external language takes a built-in extension, or two external languages overlap, it is not
  clear which grammar to use for a file.
- The code is stricter than the test cases for some values. No test guards this yet:
  - `url` is also an error if it contains any whitespace character or any control character.
  - `revision` must use only the characters `0` to `9` and `a` to `f`, so an uppercase letter is an
    error. The `revision` becomes part of the file name of the library.
  - A `filenames` pattern that has only `*` and `?` characters is an error. An empty pattern is also
    an error.
- The duplicate check for `extensions` and `filenames` compares the text. Two different patterns
  that match the same file name are not an error. The detection order decides which one wins.
