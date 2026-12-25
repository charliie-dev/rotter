---
id: parser-deadline-stops-a-parse
tests:
  - a_parse_stopped_by_its_deadline_is_a_timeout_and_a_parse_without_a_tree_is_not
  - zero_limit_times_out_before_parsing
  - cancelled_parse_leaves_the_next_parse_correct
  - parse_errors_say_what_failed
behaviors: [parse-timeout]
covers: [src/lib.rs]
---

# When a parse takes longer than its time limit, rotter reports a timeout and keeps it apart from other parse errors such as "no tree".

## Contract

- The caller gives the time limit of one parse to `parse_with_deadline` as a `Duration`.
- Rotter checks the time limit one time before the parse starts. If the limit is 0, rotter reports
  `Timeout` and does not start the parse.
- During a parse, a progress callback tells the parser that the time limit is over. The parser
  stops, and rotter reports `Timeout`.
- If rotter cannot get the library of an external grammar (for example, the library is not
  installed), there is no syntax tree. If the time limit is not over, rotter reports `NoTree`.
  This is not a timeout.
- Each parse uses a new parser. A parse that rotter stopped does not change the next parse. The next
  parse returns a tree with no error and with two named children.
- These are the error messages:
  - `GrammarLoad`: tree-sitter does not accept the grammar (for example, because of its ABI
    version). The message is `failed to load grammar: <inner error>`. `source()` is the inner error.
  - `NoTree`: `parser returned no tree`.
  - `Syntax`: `source contains syntax errors`.
  - `Timeout`: `parse did not finish before its deadline`.
  - `NoTree`, `Syntax` and `Timeout` have no `source()`.

## Why

- tree-sitter checks the progress only after some number of operations. A small file can finish
  before the first check. Therefore rotter must stop before the parse starts if the limit is 0.
- A timeout and a `GrammarLoad` error are different problems, and the user must do different things.
  For a timeout, the user changes `parse_timeout_seconds`. For a grammar that tree-sitter does not
  accept, the user installs a compatible grammar.
- `rotter extract` takes the limit of one parse from `parse_timeout_seconds` (the default is 60), or
  from the time that is left in the run if that is shorter. No test in this Contract guards this:
  the tests give the limit directly.
- A library caller can give 0. The run deadline can also make the limit 0, if it ends before the
  parse starts. The configuration accepts `parse_timeout_seconds` only from 1 to 3600. No test of
  this Contract guards this.
- Rotter checks the time limit only between the steps of the parser. If the C code of an external
  scanner does not return, the time limit of the host stops rotter.
- A parser that rotter stopped continues the old parse the next time. Therefore each parse must use
  a new parser.
- The error messages appear in `detail` in the report. They must say which step failed.
