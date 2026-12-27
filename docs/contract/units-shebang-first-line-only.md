---
id: units-shebang-first-line-only
tests:
  - only_the_first_line_holds_a_shebang
  - an_external_shebang_label_holds_only_on_the_first_line
behaviors: [extract-units]
covers:
  - src/comments.rs::File::file_level
  - src/comments.rs::File::comment_json
  - src/comments.rs::File::joins
  - src/comments.rs::directive
---

# Rotter marks a `#!` as a shebang directive only on line 1 of a file.

## Contract

- In built-in Bash, a comment on line 1 that starts with `#!` gets `directive: "shebang"`. A
  `#!…` on any other line is a normal comment. Its `directive` is null, and rotter merges it with
  the adjacent line comments of the same style into one block. In `# lead\n#!important\n# more`,
  the three lines are one `leading` comment of the function `g`.
- In an external language, a prefix with the label `"shebang"` in `directives` of the grammar
  applies only on line 1. The same prefix on other lines is a normal comment. Other labels (for
  example `# noqa` with the label `noqa`) apply on every line, and rotter does not merge them with
  normal comments.
- In `--full`, the comment on line 1 that starts with `#!` has `directive: "shebang"`. No other
  comment has this directive.

## Why

- The system reads a `#!` as an interpreter only on line 1. A `#!` on another line
  is only text.
- A directive is an instruction for tools, not an explanation for people. If rotter marks it
  wrong, the agent can take a normal comment as an instruction. The agent can also do the reverse.
