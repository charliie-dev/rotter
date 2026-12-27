---
id: output-color
tests:
  - colour_only_on_a_terminal_without_no_color_or_a_dumb_term
  - colour_is_forced_by_always_and_off_through_a_pipe
  - pretty_without_color_takes_the_auto_choice
behaviors: [output-color]
covers:
  - src/render.rs::Color::parse
  - src/render.rs::color_on
  - src/render.rs::hidden
  - src/render.rs::push
  - src/render.rs::clean
  - src/render.rs::code_lines
  - src/render.rs::Style::paint
  - src/main.rs::output_flags
  - src/main.rs::main
---

# `--pretty` uses color only under the conditions of `--color`, and it resets each style on the same line.

## Contract

- With `--color=auto`, rotter uses color only when all these conditions are true:
  - stdout is a terminal
  - `NO_COLOR` is not set, or it is an empty string
  - `TERM` is not `dumb`.
  If `TERM` is not set, rotter uses color when the other two conditions are true.
- `--color=always` uses color. It does this if stdout is not a terminal and for any value of
  `NO_COLOR` and `TERM`. `--color=never` never uses color.
- If `--pretty` has no `--color`, the choice is `auto`.
- The only values are the lowercase `auto`, `always` and `never`. Rotter does not accept a form
  such as `Always`.
- If `--pretty` has no `--color` and stdout is a pipe, rotter prints no ESC. This is true also when
  `TERM=xterm-256color`.
- When rotter uses color, it uses only SGR sequences, for example `ESC[1m`. It resets each style
  that it opens with `ESC[0m` on the same line. So the last ESC on each line is always a reset.
- Color does not change the rules of `output-pretty-sanitize`. Rotter still shows ESC, C1, CR and
  newline characters in a value as `\u{…}`, for example `\u{1b}[2J`, `\u{9b}` and `\u{a}`. For a
  comment in a CRLF file, no CR stays before the reset code. Rotter removes one CR at the end of
  each line and shows each other CR as `\u{d}`.

## Why

- A `TERM` value alone does not turn color on. stdout must also be a terminal.
- `NO_COLOR` and `TERM=dumb` are the usual ways for a user to turn color off.
- A style does not cross a line. If a tool truncates the output or handles it line by line, the
  color of one line does not change the text after it.
- Color adds only the SGR sequences of rotter. A control sequence in the data still has no effect.
