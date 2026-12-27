---
id: extract-reference-users
tests:
  - a_changed_unit_inside_another_still_pulls_in_its_users
  - the_declaration_order_does_not_change_which_references_are_shown
  - long_names_still_pull_in_their_users
  - a_two_letter_name_pulls_in_its_users_but_a_comment_change_does_not
  - users_on_one_line_are_each_pulled_in
  - a_shell_function_pulls_in_its_callers_but_not_a_string_that_names_it
behaviors: [extract-references]
covers:
  - src/comments.rs::units
  - src/comments.rs::shown
  - src/comments.rs::File::references
  - src/comments.rs::File::scan
  - src/comments.rs::File::code_changed
  - src/comments.rs::File::holds_code
  - src/comments.rs::File::changed_names
  - src/comments.rs::File::declared_names
  - src/comments.rs::File::own_names
  - src/comments.rs::File::name_line
  - src/comments.rs::File::name
  - src/comments.rs::File::unit_json
  - src/grammar.rs::Grammar::builtin
---

# Rotter lists the users of the name of a unit with changed code, in the same file, with `selected_by: "reference"`.

## Contract

- If the code of a unit changes, rotter also lists the units in the same file that use its name as
  an identifier. `selected_by` is `"reference"` and `referenced_name` is the name that they use. A
  name of 2 characters (for example `ab`) also pulls in its users.
- A change only to the text of a comment on a line without code does not pull in users, if the unit
  has no gap.
- If the changed unit is in another unit that is also selected (for example a method in `impl`),
  rotter still pulls in its users.
- An outer unit can use one changed name while a unit in it uses a different changed name. If both
  are in the limit, rotter lists only the outer unit, because its `text` contains the inner unit.
  If the outer unit is over the limit, the rules of `extract-reference-cap` apply. The order of the
  name declarations does not change the result.
- Rotter lists each of several users on the same line.
- A name that appears only in a string (for example Bash `echo "greet"`) is not a use. A call in
  command form is a use.
- If a name is longer than 80 characters, `name` and `referenced_name` in the JSON show only the
  first 80 characters. Rotter still uses the full name to find users.

## Why

- A comment next to code that uses a constant or function often describes its behavior (for example
  "retry at most 3 times"). When the definition changes, these comments can become stale.
- A comment-only change does not make the description of a user false. Users that rotter pulls in
  only add noise.
- The same text in a string is not a dependency in the program. If rotter lists it, it misleads the
  review.
- Rotter truncates the name only to control the output size. A match with the truncated name misses
  some users and matches wrong ones.
- A change of a comment on a line with code counts as a code change, because rotter compares lines.

## Not guarded

- A unit with a gap pulls in users, also if the lines hold only comments (see
  `units-references-need-a-code-change`).
