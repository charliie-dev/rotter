---
id: parser-yaml-depth-limit
tests:
  - the_bounded_yaml_grammar_matches_tree_sitter_yaml
  - yaml_nested_too_deep_for_the_scanner_is_refused_without_aborting
behaviors: [extract-too-deep]
covers: [src/lib.rs, src/grammar.rs, csrc/yaml.c, build.rs, Cargo.toml]
---

# Rotter does not parse a YAML file that has too many nesting levels, and the process does not abort.

## Contract

- Rotter uses a copy of the tree-sitter-yaml 0.7.2 grammar (`csrc/yaml.c`). It has the same values
  as tree-sitter-yaml for these items:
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
- Rotter does not keep the `TooDeep` state. The next `parse_partial` in the same thread gives a
  tree.

## Why

- The original YAML scanner aborts the whole process when the nesting is deeper than its buffer
  (issue #28). A malicious or unusual file can then make a hook and the CLI fail.
- Rotter uses its own version that limits the scanner state. The parse result for other input must
  be exactly the same as upstream. Then the decisions about units and comments do not change.
- A syntax tree from a state that rotter cut off is not reliable. Therefore rotter reports an error
  for the whole file and does not use a partial result.
- The limit is on the indentation levels of the scanner (see `csrc/yaml.c`), not on the nesting of
  the data. The tests use only block mappings that the definition above describes. No test guards
  other shapes of nesting.
