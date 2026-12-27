---
id: extract-reference-cap
tests:
  - changed_names_pull_in_same_file_users_with_a_cap
  - units_another_changed_unit_picks_up_are_not_counted_as_omitted
  - an_omitted_unit_stays_counted_when_only_a_nested_unit_is_selected
  - a_user_that_holds_the_changed_unit_is_counted_not_shown
  - nested_omitted_units_are_counted_separately
  - omitted_reference_units_are_counted_once_each
behaviors: [extract-references]
covers: [src/comments.rs]
---

# Rotter lists at most 20 users for each name and counts each user unit that it does not list in `omitted_reference_units`.

## Contract

- The limit is 20 user units for each name of each kept unit ([docs/terms.md](../terms.md) defines
  these terms). Rotter does not list the other users. It counts them in `omitted_reference_units` of
  that changed unit (for example 25 users: 20 listed, count 5). Rotter takes the users in the order
  of the file.
- If two kept units have the same name and neither is in the other, each of them can list 20
  users. A user that one unit cannot list, but that the other unit lists, does not count in
  `omitted_reference_units` of either unit. For example, two changed methods `Run` with 25 users
  list all 25 users, and both counts are 0.
- A user unit counts once, also if it uses the name many times.
- If a user unit contains the changed unit itself (for example a call of a member inside `mod`),
  rotter does not list it and counts it in `omitted_reference_units`.
- An outer user that is over the limit still counts when another name lists a nested unit in it.
  The order of the name declarations does not change the result.
- If the outer unit and the inner unit are both over the limit and rotter lists neither, each counts
  once.

## Why

- A widely used name fills the report with users. The limit keeps the size of the report under
  control.
- The count tells the agent that there are users that it did not see. The agent can search for them
  if necessary.
- If rotter counts a unit that is already in the report as omitted, the agent wastes effort to find
  it.
- The text of a nested unit does not contain the use of that name by the outer unit. If rotter
  does not count the outer unit, the agent believes that it saw all uses.
- If rotter does not count a user whose text is not in the report, the agent believes that it saw
  all users.
- If a nested unit and its container have the same name (the Go `type_spec` and `type_declaration`),
  rotter searches the name once and uses one limit for both. The test of
  `units-references-cap-and-omitted` asserts this.
