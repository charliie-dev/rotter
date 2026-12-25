---
id: git-zero-count-hunk-is-gap
tests:
  - zero_count_hunks_become_gaps
behaviors: [extract-units]
covers: [src/git.rs]
---

# For a diff hunk with 0 lines on one side, rotter records a position between two lines on that side and not a changed line.

## Contract

- If a hunk has 0 lines on one side, rotter records that side as a gap. For `-5,0`, the gap is at
  row 5. The change is then between row 4 and row 5, counted from 0. These are internal values.
  The JSON shows them as `gaps_between_lines`.
- If the line count is more than 0, rotter records that side as the matching row range that counts
  from 0 (for example `+6,2` is rows 5 and 6, counted from 0).

## Why

- A pure addition has no line on the before side, and a pure deletion has no line on the after side.
  If rotter treats the position as a line, it marks an unchanged unit nearby as changed.
- When rotter records the position, it can select the units that cross this position. So a pure
  addition or deletion still relates to the unit that contains it.
