---
id: parser-yaml-too-deep
tests:
  - a_yaml_file_too_deep_for_its_grammar_is_reported_and_the_rest_extracted
behaviors: [extract-too-deep]
covers: [src/grammar.rs, src/lib.rs, csrc/yaml.c, src/git.rs, build.rs]
---

# When a YAML file has too many nesting levels, rotter marks it `parse_error`, extracts the other files, and does not abort.

## Contract

- In this Contract, a YAML file with N nesting levels has N keys `k0` to `k<N-1>`. Each key is 2
  spaces deeper than the key before it. The last line is `v: 1`, with 2 × N spaces before it. For
  the scanner, this is N + 1 indentation levels.
- A YAML file has 253 or more nesting levels (the test uses 253). This is more than the state that
  the grammar scanner can keep. Then, for that file side, `status` is `parse_error` and `detail` is
  `source is nested too deep for the grammar`.
- Rotter analyzes the other YAML files in the same extraction. Their `status` is `ok`.
- `complete` in the report is `false`.

## Why

- The scanner of the original tree-sitter-yaml writes outside its buffer for such a file, and the
  whole process aborts (issue #28). One file can then make the whole extraction give no output.
- The scanner drops the levels that do not fit, so the tree is not reliable. Rotter reports an error
  and does not use the tree.
