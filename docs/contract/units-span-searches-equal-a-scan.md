---
id: units-span-searches-equal-a-scan
tests:
  - two_ranges_overlap_only_when_they_share_a_byte
  - the_error_search_equals_a_scan_of_all_errors
  - the_kept_unit_searches_equal_a_scan_of_all_kept_units
  - the_reference_searches_equal_a_scan_of_all_references
behaviors: [extract-partial, extract-references]
covers:
  - src/comments.rs::Errors::add
  - src/comments.rs::Errors::finish
  - src/comments.rs::Errors::touches
  - src/comments.rs::overlap
  - src/comments.rs::KeptSpans::overlap
  - src/comments.rs::KeptSpans::contain
  - src/comments.rs::ReferenceSpans::add
  - src/comments.rs::ReferenceSpans::contain
  - src/comments.rs::ReferenceSpans::overlap
---

# The searches of the syntax errors, of the kept units and of the references give the same answers as a scan.

## Contract

- Two ranges of one byte or more overlap only when they share a byte. A range that ends where the
  other one starts does not overlap it. The test compares all such ranges in 6 bytes.
- The other tests make random ranges and a random unit, and compare each search with a scan. A scan
  examines each range. The unit has one byte or more, and the end of each range is exclusive.
- Errors: the ranges can be in any order, can overlap and can have a length of zero. The search and
  the scan agree if an error touches the unit.
- Kept units: the starts are in order, the ends always increase, and the units can overlap. The scan
  and the search agree in these two questions:
  - Does a kept unit overlap the unit?
  - Does a kept unit contain the unit?
- References: no two references overlap. The scan and the search agree in the same two questions.

## Why

- A scan for each unit takes quadratic time in a big file (issue #33). A binary search is fast, but
  a wrong boundary gives a wrong answer only for some ranges.
- A scan is slow but simple, so it is a good reference for the answer.
- Each random test uses 1024 inputs with a fixed seed. For this reason each run of CI and each
  mutant gets the same inputs. To try more inputs, set `PROPTEST_CASES`, for example to 1000000.
