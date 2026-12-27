---
id: parser-library-key
tests:
  - keys_cover_location_symbol_and_every_input
  - changed_header_symbol_or_location_needs_a_reinstall
behaviors: [parser-install, parser-not-installed]
covers:
  - src/grammar.rs::Grammar::library
  - src/grammar.rs::LIBRARY_EXTENSION
  - src/grammar.rs::library_file
  - src/grammar.rs::fnv1a
  - src/grammar.rs::key
  - src/grammar.rs::git_key
  - src/grammar.rs::inputs_key
  - src/grammar.rs::read_inputs
  - src/install.rs::install_one
---

# The library file name of an external grammar has a key of its source, so rotter loads a changed source only after a new installation.

## Contract

- The library file name is `<name>-<key>.dylib` on macOS, and `<name>-<key>.so` on other systems.
- For a grammar from git, the key is `<revision>-<h8>`, 49 characters in all.
  - To get `<h8>`, rotter makes a FNV-1a 64-bit hash of the bytes `location`, NUL and `symbol`. It
    takes the high 32 bits and writes them as 8 lowercase hexadecimal digits. If the grammar has no
    `location`, rotter uses an empty string.
  - If `location` or `symbol` changes, the key changes.
  - The pairs (`a`, `b`) and (`ab`, an empty string) give different keys.
- For a grammar from a local path, the key is a hash of 16 hexadecimal digits over all compile
  inputs. The compile inputs are the files that install-local-inputs-checked lists.
  - If the content of one input changes, the key changes.
  - If the content is the same, the key is the same.
  - The hash also covers the name and the length of each input. If only the name of an input
    changes, the key changes. If bytes move from the content of one input to the name of
    the next input, the key changes.
- If the key changes and `parsers/` has no library with the new key, the status of the files of that
  language is `parser_not_installed`. An example is one changed header. After a new installation,
  the status is `ok` again.
- A new installation adds a library with a different file name. The old library stays in `parsers/`.
- Rotter loads the library whose file name has the key of the current source.

## Why

- The file name has the identity of the source. Rotter finds a library by its file name, so it does
  not use a library that another source or an older source built.
- The revision of a git grammar fixes the content. Only the location in the repository and the name
  of the exported function can be different.
- Rotter keeps the old library. If the user changes back to the original source, no new compile is
  necessary.
- A separator between the fields makes sure that two different sets of values do not make the same
  string and so the same key.

## Not guarded

- The key of a local source is also a FNV-1a 64-bit hash.
