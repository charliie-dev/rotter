---
id: extract-reference-cap
tests:
  - changed_names_pull_in_same_file_users_with_a_cap
  - units_another_changed_unit_picks_up_are_not_counted_as_omitted
  - an_omitted_unit_stays_counted_when_only_a_nested_unit_is_selected
  - a_user_that_holds_the_changed_unit_is_counted_not_shown
  - nested_omitted_units_are_counted_separately
  - omitted_reference_units_are_counted_once_each
  - references_skip_the_changed_unit_and_count_those_that_repeat_selected_text
  - a_user_that_partly_overlaps_a_chosen_reference_is_counted_not_shown
  - a_name_is_searched_once_per_kept_unit_with_one_cap
  - a_nested_changed_unit_counts_its_users_on_the_unit_that_shows_it
  - capped_references_do_not_depend_on_which_name_is_declared_first
  - users_inside_kept_units_do_not_count_toward_a_names_users
  - a_shared_user_goes_to_the_name_first_in_byte_order_when_counts_tie
  - units_past_the_cap_are_counted_on_each_kept_unit
behaviors: [extract-references]
covers:
  - src/comments.rs::MAX_REFERENCES
  - src/comments.rs::units
  - src/comments.rs::overlap
  - src/comments.rs::KeptSpans::overlap
  - src/comments.rs::KeptSpans::contain
  - src/comments.rs::ReferenceSpans::contain
  - src/comments.rs::ReferenceSpans::overlap
  - src/comments.rs::File::references
  - src/comments.rs::File::unit_json
  - src/comments.rs::ReferenceSpans::add
---

# For each kept unit, rotter lists at most 20 users for each changed name, and counts the other users in `omitted_reference_units`.

## Contract

- [docs/terms.md](../terms.md) defines unit, kept unit, changed name, user and the other terms.
- For each kept unit, rotter lists at most 20 users for each changed name of that unit (20 is a
  fixed value). Rotter takes the users in the order of the file. It does not list the other users.
  It counts them in `omitted_reference_units` of the kept unit that shows the change. For example,
  of 25 users it lists 20, and the count is 5.
- If two kept units have the same changed name, each kept unit has its own limit of 20. A user that
  one unit cannot list, but that the other unit lists, does not count in `omitted_reference_units`
  of either unit. For example, two changed methods `Run` with 25 users list all 25 users, and both
  counts are 0.
- Two kept units can share users past the limit of their names. Each of the two kept units counts
  these users.
- A user counts once, also if it uses the name many times.
- A name that appears inside the changed unit itself is not a user. Rotter does not list it, and
  it does not add it to `omitted_reference_units`.
- A user that contains a selected unit is not listed, so that the text does not repeat. An example
  is an `impl` that contains a changed method, or a call of a member inside its own `mod`. Rotter
  counts it in `omitted_reference_units`.
- A user inside a kept unit is already in the `text` of that kept unit. This is a caller that also
  changed in this change, or a user in a changed container. Rotter does not list it. It does not
  add it to `omitted_reference_units`, and it does not use one of the 20 places.
- A user that partly overlaps a reference unit, and does not contain it, is not listed.
  Rotter counts it in `omitted_reference_units`.
- An outer user that is over the limit still counts when another name lists a nested unit in it.
  The order of the name declarations does not change the result.
- If the outer unit and the inner unit are both over the limit and rotter lists neither, each counts
  once.
- Rotter searches one name only once under one kept unit and uses one limit. This is true also when
  a nested unit and its container have the same name (the Go `type_spec` and `type_declaration`).
- Rotter counts the users of a nested changed unit on the kept unit that shows it. If rotter does
  not list a user for two nested names, it counts that user one time.
- If a unit uses two changed names, rotter sets its `referenced_name` to the name with the lower
  number of users. If the numbers are the same, rotter sets it to the name that comes first when
  rotter compares the bytes of the two names (`bar` comes before `foo`). The result does not depend
  on which name is declared first.
- The number of users of a name does not include a user that overlaps a kept unit. This is a user
  inside a kept unit, or a user that holds a kept unit.

## Why

- A common name can have hundreds of users. Without a limit, the report is too big for the agent
  to read.
- `omitted_reference_units` tells the agent that there are users that it did not see. The agent can
  search for them if necessary. Without the count, the agent believes that it saw all users.
- If rotter also listed a user that contains a selected unit, the same text appears twice in the
  report.
- A user that is already in the source must not use one of the 20 places. If it did, it pushes other
  users past the limit for no reason.
- If rotter counts a unit that is already in the report as omitted, the agent wastes effort to find
  it.
- The text of a nested unit does not contain the use of that name by the outer unit. If rotter does
  not count the outer unit, the agent believes that it saw all uses.
- A shared user that goes to the name with fewer users is less likely to push the other name past
  the limit.
- The report does not change with the declaration order. The same code gives the same report. The
  hook does not ask two times for the same report in one session (`hook-block`), and this works
  only if the report stays the same.

## Not guarded

- A user that contains a selected unit does not use one of the 20 places of any name.
