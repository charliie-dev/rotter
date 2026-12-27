---
id: parser-yaml-depth-limit
tests:
  - the_bounded_yaml_grammar_matches_tree_sitter_yaml
  - yaml_nested_too_deep_for_the_scanner_is_refused_without_aborting
  - the_yaml_limit_counts_block_levels_and_not_flow_levels
  - the_checked_pins_are_the_pins_of_the_manifest
  - a_yaml_file_too_deep_for_its_grammar_is_reported_and_the_rest_extracted
behaviors: [extract-too-deep]
covers:
  - csrc/yaml.c
  - build.rs::CHECKED
  - build.rs::main
  - src/grammar.rs::language
  - src/grammar.rs::LANGUAGE
  - src/grammar.rs::take_truncated
  - src/lib.rs::Language::ts
  - src/lib.rs::ParseError::fmt
  - src/lib.rs::checked
  - src/lib.rs::parse_partial
  - src/lib.rs::parse_with_stop
  - src/git.rs::Run::side_json
  - Cargo.toml
---

# When a YAML file has too many nesting levels, rotter marks it `parse_error`, extracts the other files, and does not abort.

## Contract

- Rotter uses the tree-sitter-yaml grammar that `Cargo.toml` pins, through `csrc/yaml.c`. At the
  first use, that file copies the `TSLanguage` value of the grammar and replaces only its
  `serialize` function.
- `csrc/yaml.c` reads `TSLanguage` with the definition of the tree-sitter runtime. `build.rs` stops
  the build if `Cargo.toml` does not pin the two versions that `CHECKED` in `build.rs` lists.
- The copy has the same values as tree-sitter-yaml for these items:
  - ABI version
  - number of node kinds
  - number of parse states
  - number of fields
- For the sample document of the test, the syntax tree of rotter is equal to the tree of
  tree-sitter-yaml. The document has a block mapping, a block sequence, a flow mapping, a block
  scalar and a comment.
- In this Contract, a YAML file with N nesting levels has N keys `k0` to `k<N-1>`. Each key is 2
  spaces deeper than the key before it. The last line is `v: 1`, with 2 × N spaces before it. For
  the scanner, this is N + 1 indentation levels.
- Rotter parses a mapping with 252 nesting levels. `parse` and `parse_with_deadline` give a tree,
  and the tree has no error.
- For a mapping with 253 or more nesting levels, `parse_partial` and `parse_with_deadline` both
  report `TooDeep`. The message is `source is nested too deep for the grammar`. The process does not
  abort. The test uses 253, 254, 300 and 2000 levels.
- In an extraction, the `status` of a file side with 253 or more nesting levels is `parse_error`.
  Its `detail` is `source is nested too deep for the grammar`. Rotter analyzes the other YAML files,
  and their `status` is `ok`. `complete` in the report is `false`.
- The limit also applies to other block shapes:
  - Block sequences on one line (`- - - v`): 253 levels parse, and 254 levels are `TooDeep`.
  - A block mapping in each item of a block sequence: 126 such pairs parse, and 127 are `TooDeep`.
- The limit does not apply to flow sequences (`[[[v]]]`). 2000 levels parse with no error.
- Rotter does not keep the `TooDeep` state. The next `parse_partial` in the same thread gives a
  tree.

## Why

- The original YAML scanner writes outside its buffer when the nesting is too deep, and the whole
  process aborts (issue #28). One malicious or unusual file can then make a hook and the CLI give
  no output.
- Rotter uses its own version that limits the scanner state. The parse result for other input must
  be exactly the same as upstream. Then the decisions about units and comments do not change.
- A syntax tree from a state that rotter cut off is not reliable. Therefore rotter reports an error
  for the whole file and does not use a partial result.
- The limit is on the indentation levels of the scanner (see `csrc/yaml.c`), not on the nesting of
  the data. A flow collection opens no indentation level.

## Not guarded

- Before a pin changes, a person compares these sources:
  - `struct TSLanguage` in `src/parser.h` of tree-sitter and in `src/tree_sitter/parser.h` of
    tree-sitter-yaml. The two definitions must be the same.
  - `serialize` in `src/scanner.c` of tree-sitter-yaml. The header has 10 bytes and each level has 4
    bytes.
