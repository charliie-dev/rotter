---
id: units-references-cap-and-omitted
tests:
  - references_skip_the_changed_unit_and_count_those_that_repeat_selected_text
  - a_user_that_partly_overlaps_a_chosen_reference_is_counted_not_shown
  - a_name_is_searched_once_per_kept_unit_with_one_cap
  - a_nested_changed_unit_counts_its_users_on_the_unit_that_shows_it
  - capped_references_do_not_depend_on_which_name_is_declared_first
  - users_inside_kept_units_do_not_count_toward_a_names_users
  - a_shared_user_goes_to_the_name_first_in_byte_order_when_counts_tie
  - units_past_the_cap_are_counted_on_each_kept_unit
behaviors: [extract-references]
covers: [src/comments.rs]
---

# For each kept unit, rotter lists at most 20 reference units for each changed name, and counts the other users in `omitted_reference_units`.

## Contract

- A unit is a syntax node of a kind that the grammar lists in `units`, for example a function, a
  declaration or a configuration key. A comment that belongs to no unit is a unit itself (a
  comment unit).
- Rotter selects a unit when a changed row, a gap or a changed name maps to it. A kept unit is a
  selected changed unit that is not inside another selected changed unit.
- For each kept unit, rotter adds at most 20 reference units for each changed name of that unit
  (20 is a fixed value). If two kept units have the same changed name, each kept unit has its own
  limit of 20. Rotter does not list the other users. It counts them in `omitted_reference_units`
  of the kept unit that shows the change.
- A name that appears inside the changed unit itself is not a user. Rotter does not list it, and
  it does not add it to `omitted_reference_units`.
- A user that contains a selected unit is not listed, so that the text does not repeat. An example
  is an `impl` that contains a changed method. Rotter counts it in `omitted_reference_units`. It
  does not use one of the 20 reference units of any name.
- A user inside a kept unit is already in the `text` of that kept unit. This is a caller that also
  changed in this change, or a user in a changed container. Rotter does not list it. It does not
  add it to `omitted_reference_units`, and it does not use one of the 20 reference units.
- A user that partly overlaps a selected reference, and does not contain it, is not listed.
  Rotter counts it in `omitted_reference_units`.
- Rotter searches one name only once under one kept unit and uses one limit. This is true also when
  a nested unit and its container have the same name (the Go `type_spec` and `type_declaration`).
- Rotter counts the users of a nested changed unit on the kept unit that shows it. If rotter does
  not list a user for two nested names, it counts that user one time.
- Two kept units can share users past the limit of their names. Each of the two kept units counts
  these users.
- For each changed name, rotter counts its users. The count does not include a user that overlaps
  a kept unit. This is a user inside a kept unit, or a user that holds a kept unit.
- If a unit uses two changed names, rotter sets its `referenced_name` to the name with the lower
  count. If the counts are the same, rotter sets it to the name that comes first when rotter
  compares the bytes of the two names (`bar` comes before `foo`). The result does not depend on
  which name is declared first.

## Why

- A common name can have hundreds of users. Without a limit, the report is too big for the agent
  to read.
- `omitted_reference_units` tells the agent that unlisted users exist. The agent can look for
  them.
- If rotter also listed a user that contains a selected unit, the same text appears twice in the
  report.
- A user that is already in the source must not use one of the 20 reference units. If it did, it
  pushes other users past the limit for no reason.
- A shared user that goes to the name with fewer users is less likely to push the other name past
  the limit.
- The report does not change with the declaration order. The same code gives the same report. The
  hook does not ask two times for the same report in one session (`hook-block`), and this works
  only if the report stays the same.
