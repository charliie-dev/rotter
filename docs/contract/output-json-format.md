---
id: output-json-format
tests:
  - an_empty_object_is_written_inline
  - escapes_strings_and_nests
behaviors: [output-json, output-escaping]
covers:
  - src/json.rs::Json::write
  - src/json.rs::Json::is_scalar
  - src/json.rs::write_inline
  - src/json.rs::write_block
  - src/json.rs::pad
  - src/json.rs::write_str
  - src/json.rs::Json::fmt
---

# The JSON that rotter writes has two spaces of indent for each level, and it escapes only control characters, double quotes and backslashes.

## Contract

- For an object that has fields, and for an array that has at least one object or array, each item
  has its own line. Each deeper level has two more spaces of indent. The closing bracket has the
  indent of the line that has the opening bracket.
- Rotter writes an empty object as `{}` on one line. This is also true when the empty object is the
  value of a field of another object.
- Rotter writes an empty array as `[]`.
- An array that has only scalars (strings, numbers, booleans and `null`) is on one line. Rotter
  separates the items with `, `, for example `[1, 2]`.
- In a string, rotter writes `"` as `\"` and `\` as `\\`. It writes newline, CR and tab as `\n`,
  `\r` and `\t`. It writes each other control character (C0, DEL and C1) as `\u` and four lowercase
  hexadecimal digits, for example `\u001b` and `\u009b`.
- Rotter writes each other character as it is. This includes a space and non-ASCII characters such
  as `é`.
- Rotter writes `null`, `true`, `false` and non-negative integers as literals.

## Why

- The layout is fixed, so the default output can be compared byte for byte with the golden files.
- JSON does not say that a program must escape DEL and C1. But a terminal can read U+009B as the
  start of a control sequence, the same as ESC and `[`. The parsed value does not change.
- The other characters stay as they are, so a non-ASCII path or comment is still easy to read in
  the JSON.
