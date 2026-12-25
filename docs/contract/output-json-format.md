---
id: output-json-format
tests:
  - an_empty_object_is_written_inline
  - escapes_strings_and_nests
behaviors: [output-json, output-escaping]
covers: [src/json.rs]
---

# The JSON that rotter writes has two spaces of indent for each level, and it escapes only the characters below U+0020, double quotes and backslashes.

## Contract

- For an object that has fields, and for an array that has at least one object or array, each item
  has its own line. Each deeper level has two more spaces of indent. The closing bracket has the
  indent of the line that has the opening bracket.
- Rotter writes an empty object as `{}` on one line. This is also true when the empty object is the
  value of a field of another object.
- An array that has only scalars (strings, numbers, booleans and `null`) is on one line. Rotter
  separates the items with `, `, for example `[1, 2]`.
- In a string, rotter writes `"` as `\"` and `\` as `\\`. It writes newline, CR and tab as `\n`,
  `\r` and `\t`. It writes each other character below U+0020 as `\u` and four hexadecimal
  digits, for example `\u0001`.
- Rotter writes each character from U+0020 up as it is. This includes non-ASCII characters such as
  `é`.
- Rotter writes `null`, `true`, `false` and non-negative integers as literals.

## Why

- The layout is fixed, so the default output can be compared byte for byte with the golden files.
- Rotter escapes only the characters that JSON says it must escape. So the ESC character (U+001B)
  does not appear as it is in the output.
- The hexadecimal digits are lowercase. Space, DEL (U+007F) and the C1 control characters stay as
  they are. An empty array is `[]`.
- No listed test guards these rules yet. The golden file `injection.json` of
  `output-extract-json-golden` shows some of them.
- The other characters stay as they are, so a non-ASCII path or comment is still easy to read in
  the JSON.
