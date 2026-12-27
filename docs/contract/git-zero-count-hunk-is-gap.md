---
id: git-zero-count-hunk-is-gap
tests:
  - zero_count_hunks_become_gaps
behaviors: [extract-units]
covers:
  - src/git.rs::changes
  - src/comments.rs::File::unit_across
  - src/comments.rs::File::unit_json
  - src/comments.rs::units
---

# For a diff hunk with 0 lines on one side, rotter records a position between two lines on that side and not a changed line.

## Contract

- If a hunk has 0 lines on one side, rotter records that side as a gap. For `-5,0`, the gap is
  between line 5 and line 6. If the gap maps to a unit (see `units-changed-rows-map-to-units`),
  `gaps_between_lines` of that unit has `[5, 6]`. If not, rotter selects no unit for the gap.
- If the line count is more than 0, rotter records that side as the range of these lines (for
  example, `+6,2` is lines 6 and 7).

## Why

- A pure addition has no line on the before side, and a pure deletion has no line on the after side.
  If rotter treats the position as a line, it marks an unchanged unit nearby as changed.
- When rotter records the position, it can select the units that cross this position. So a pure
  addition or deletion still relates to the unit that contains it.
