---
id: parser-library-key
tests:
  - keys_cover_location_symbol_and_every_input
behaviors: [parser-install]
covers: [src/grammar.rs]
---

# The library file name of an external grammar contains its source identity, so the name changes with the revision, location, symbol or any compile input.

## Contract

- For a grammar from git, the key is `<revision>-<h8>`, 49 characters in all.
  - `<h8>` is a hash of `location` and `symbol`. If the grammar has no `location`, rotter uses an
    empty string.
  - If `location` or `symbol` changes, the key changes.
  - The pairs (`a`, `b`) and (`ab`, an empty string) give different keys.
- For a grammar from a local path, the key is a hash of 16 hexadecimal digits over all compile
  inputs. The compile inputs are the files that install-local-inputs-checked lists.
  - If the content of one input changes, the key changes.
  - If the content is the same, the key is the same.
  - The hash also covers the name and the length of each input. If only the name of an input
    changes, the key changes. If bytes move from the content of one input to the name of
    the next input, the key changes.

## Why

- `<h8>` is 8 hexadecimal digits. The hash has one NUL byte between `location` and `symbol`. The
  test shows only that a separator exists, and it does not show which one.
- The library file name is `<name>-<key>.dylib` on macOS, and `<name>-<key>.so` on other systems. No
  test in this Contract guards the name. install-library-keyed-by-inputs guards it.
- Rotter finds a library by its file name when it loads the library. If the name changes when the
  source changes, rotter does not load a library that it compiled from an old source.
- A separator between the fields makes sure that two different sets of values do not make the same
  string and so the same key.
