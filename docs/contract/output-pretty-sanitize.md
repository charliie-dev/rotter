---
id: output-pretty-sanitize
tests:
  - values_are_cleaned_per_line_and_code_keeps_tabs
behaviors: [output-pretty]
covers:
  - src/render.rs::hidden
  - src/render.rs::push
  - src/render.rs::clean
  - src/render.rs::code_lines
  - src/render.rs::text
---

# The `--pretty` sanitize function shows hidden characters as `\u{…}`, keeps tabs in code, and removes the CR of a CRLF.

## Contract

- In the examples of this Contract, `\r`, `\n` and `\t` are the characters CR, LF and tab.
  `\u{d}` is printed text of six characters.
- In a one-line value (a path, a name, a detail, the header of an outer unit or a revision), rotter
  shows these characters as `\u{…}`:
  - all control characters, that is C0, DEL and C1. C0 includes newline and tab.
  - the line separator U+2028 and the paragraph separator U+2029
  - each `Default_Ignorable_Code_Point` of Unicode 17, except U+FE00–U+FE0F. This includes the bidi
    control characters, the zero-width characters, the soft hyphen U+00AD and the tag characters.
  - the annotation characters U+FFF9–U+FFFB.
- Rotter keeps printable characters as they are, for example `é`.
- Rotter splits code into lines at `\n`. It removes one CR at the end of each line. This is also
  true for the last line, which can end without `\n`. It keeps a tab as it is. It shows other
  hidden characters as in the rule above. This includes a CR that is not at the end of a line and
  DEL.
- Example: `a\r\r\nb` becomes two lines: `a\u{d}` and `b`.
- Example: `f() {\r\n\treturn\r\n}\r` becomes three lines: `f() {`, a tab and `return`, and `}`.

## Why

- The function `hidden()` in `src/render.rs` decides which characters rotter shows as `\u{…}`.
- The test of this Contract gives the 17 bidi and zero-width characters, and the two ends of each
  other range, to `clean` and to `code_lines`. The tests of `output-pretty-documents` and
  `output-pretty-extract` also give some of them to `assert_inert`.
- The agent gets each character in the JSON. A person who reads `--pretty` must see that there is
  something, or the two read different text.
- Usual emoji have the variation selectors U+FE00–U+FE0F. They change only how a character looks.
- The content of a repository and the configuration file of a host can have terminal control
  sequences or bidi characters of the Trojan Source type. When rotter shows them in a visible
  escaped form, they have no effect.
- Rotter escapes a newline in a one-line value, so one value cannot make a false extra row.
- Rotter keeps tabs in code and removes the CR of a CRLF. So a CRLF file looks like its source, and
  each line does not get an extra `\u{d}`.
