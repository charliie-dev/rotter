---
id: install-library-keyed-by-inputs
tests:
  - changed_header_symbol_or_location_needs_a_reinstall
behaviors: [parser-not-installed]
covers: [src/grammar.rs, src/install.rs]
---

# The library file name of an external grammar comes from its source, so rotter loads a changed source only after a new installation.

## Contract

- The key of a local source comes from all compile inputs: `parser.c`, `scanner.c` and
  `tree_sitter/*.h`. If any header changes, the status is `parser_not_installed`. After a new
  installation, the status is `ok` again.
- A new installation adds a library with a different file name. The old library stays in `parsers/`.
- The file name of a git source is `<name>-<revision>-<h8>.<extension>`. To get h8, rotter makes a
  FNV-1a 64-bit hash of the bytes `location`, NUL and `symbol`. If there is no `location`, rotter
  uses an empty string. It takes the high 32 bits and writes them as 8 lowercase hexadecimal digits.
- Rotter loads a library that is at the place with this file name. If `location` or `symbol`
  changes, the file name is different and the status is `parser_not_installed`.

## Why

- The key of a local source is a FNV-1a 64-bit hash (16 hexadecimal digits) of the name, the length
  and the content of each input. The test changes only the content of a header. No test of this
  Contract guards the algorithm, the name or the length. `parser-library-key` asserts the length of
  the key and that a changed content changes it.
- The file name has the identity of the source. Rotter loads only the file with the correct name.
  It does not use a library that another source or an older source built.
- The revision of a git grammar fixes the content. Only the location in the repository and the name
  of the exported function can be different.
- Rotter keeps the old library. If the user changes back to the original source, no new compile is
  necessary.
