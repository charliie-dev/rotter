---
id: units-references-need-a-code-change
tests:
  - a_container_whose_own_change_is_a_comment_does_not_look_for_users
  - a_changed_blank_line_changes_no_code_unless_a_token_runs_across_it
  - a_blank_line_in_a_string_or_heredoc_is_code_but_not_one_in_a_comment
  - an_expansion_holds_value_text_also_where_the_grammar_puts_an_error
  - an_error_node_holds_a_blank_row_as_its_nearest_other_ancestor_does
  - a_blank_line_in_a_nix_interpolation_is_no_code_but_one_in_its_string_is
behaviors: [extract-references]
covers: [src/comments.rs]
---

# If no changed row of a unit is code and the unit has no gap, rotter does not look for the users of its name.

## Contract

- A unit is a syntax node of a kind that the grammar lists in `units`, for example a function, a
  declaration or a configuration key. A comment that belongs to no unit is a unit itself (a
  comment unit).
- A row is one line of the file. Rows are numbered from 1, as in `range.lines`.
- A gap is a position between two adjacent rows of one side. At a gap, lines exist only on the
  other side.
- Rotter prints each changed unit. Take a changed unit that has no gap. Rotter searches for the
  users of its name only if one of its own changed rows is code. For a gap, see `## Why`.

  To decide this, rotter uses the changed rows of each unit before it merges the rows of a nested
  unit into the outer unit. A changed row of a nested unit decides only for the nested unit. The
  output merges these rows (see `units-changed-rows-map-to-units`).
- A row is not code if it holds only comments and white space. This holds wherever the comment
  starts. The row where a comment starts after code is code. A later row of that comment is not
  code, unless code follows the comment on its last row (`b */ 2)`).
- If a container changed only on rows that are not code, rotter does not search for the users of
  the container name. A nested unit with changed code still searches for its own name.
- By default, a blank row is not code. An example is a blank line between functions. In these
  cases a blank row is code, because the blank line is part of a value:
  - The smallest node at the start of that row is a token that is not empty. Examples: a row of a
    raw string, a row of heredoc content.
  - The smallest node is a string, a heredoc, a Bash concatenation or a Bash expansion. An
    example is the default value of `${x:-<blank line>$y}`.
- A blank row inside a comment is not code (the Go `/* a<blank line>b */`).
- A blank row in a Bash command substitution, a process substitution, arithmetic, an array
  subscript or a Nix interpolation is not code. This is true also when that code is in a string.
  If a string appears again inside that code, a blank row in that string is code.
- An ERROR node does not decide. Rotter looks upward for the first ancestor that is not ERROR,
  and that ancestor decides. In a string the row is code. In a function body the row is not code.
  A token inside an ERROR makes the row code, like other tokens.
- Known limit: tree-sitter-bash reads a program in an operand of a parameter expansion as a plain
  word. This is a backtick, `$(…)`, `<(…)` or the Bash 5.3 `${ …; }`. A blank row in it is code.
  A blank row whose smallest node is the expansion itself is always code.

## Why

- A unit that has a gap also pulls in users. A hunk that only adds or only deletes lines makes a gap
  on the side that does not have the lines. Rotter counts the gap as a code change, also if the lines
  hold only comments. None of the listed tests asserts this rule. The test `a_changed_group_searches_only_the_specs_it_changed` of
  `units-references-select-users` asserts that a gap searches the names next to it.
- A change only in comments or blank lines does not change what the name means. A search for users
  adds only noise.
- A blank line in a string or heredoc changes the value. A review of the places that use the value
  can be necessary.
- The syntax tree decides, not the characters of the whole row. Only the syntax tree can tell if a
  blank line is in a string or in code.
- If the Bash syntax tree is not reliable, rotter prefers to count a row as code. A missed code
  change hides context. An extra count only adds one unit to the report.
