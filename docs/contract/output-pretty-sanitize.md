---
id: output-pretty-sanitize
tests:
  - values_are_cleaned_per_line_and_code_keeps_tabs
behaviors: [output-pretty]
covers: [src/render.rs]
---

# The `--pretty` sanitize function shows hidden characters as `\u{…}`, keeps tabs in code, and removes the CR of a CRLF.

## Contract

- In the examples of this Contract, `\r`, `\n` and `\t` are the characters CR, LF and tab.
  `\u{d}` is printed text of six characters.
- In a one-line value (a path, a name, a detail, the header of an outer unit or a revision), rotter
  shows these characters as `\u{…}`:
  - all control characters, that is C0, DEL and C1. C0 includes newline and tab.
  - bidi control characters, for example U+202E and U+2067.
- Rotter keeps printable characters as they are, for example `é`.
- Rotter splits code into lines at `\n`. It removes one CR at the end of each line. This is also
  true for the last line, which can end without `\n`. It keeps a tab as it is. It shows other
  hidden characters as in the rule above. This includes a CR that is not at the end of a line and
  DEL.
- Example: `a\r\r\nb` becomes two lines: `a\u{d}` and `b`.
- Example: `f() {\r\n\treturn\r\n}\r` becomes three lines: `f() {`, a tab and `return`, and `}`.

## Why

- The function `hidden()` in `src/render.rs` decides which characters rotter shows as `\u{…}`. It
  has these characters:
  - every control character, that is C0, DEL and C1
  - bidi control characters: U+202A–U+202E, U+2066–U+2069, U+200E, U+200F and U+061C
  - zero-width characters: U+200B–U+200D, U+2060 and U+FEFF.
- The test of this Contract feeds only U+202E and U+2067 of the bidi characters, and no zero-width
  character. The tests of `output-pretty-documents` and `output-pretty-extract` feed U+2066, U+200B
  and U+FEFF to `assert_inert`.
- Rotter also shows the zero-width characters U+200B–U+200D, U+2060 and U+FEFF as `\u{…}` in a
  one-line value. No test of this Contract guards this.
- The content of a repository and the configuration file of a host can have terminal control
  sequences or bidi characters of the Trojan Source type. When rotter shows them in a visible
  escaped form, they have no effect.
- Rotter escapes a newline in a one-line value, so one value cannot make a false extra row.
- Rotter keeps tabs in code and removes the CR of a CRLF. So a CRLF file looks like its source, and
  each line does not get an extra `\u{d}`.
