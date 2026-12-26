---
id: units-large-files-stay-linear
tests:
  - deeply_nested_files_do_not_exhaust_the_stack
  - descendant_finds_what_tree_sitter_finds_also_among_many_children
  - a_token_inside_a_comment_gets_its_parent_without_asking_tree_sitter
  - many_file_region_comments_on_one_row_take_linear_time_in_full_mode
  - many_attributes_on_one_row_take_linear_time
  - deeply_nested_commented_blocks_do_not_take_cubic_time
behaviors: [extract-large-input]
covers: [src/comments.rs]
---

# Rotter does not use all of the stack on deep nesting, and it limits its row scans and its calls to the tree-sitter `parent()`.

## Contract

- A unit is a syntax node of a kind that the grammar lists in `units`, for example a function, a
  declaration or a configuration key. A comment that belongs to no unit is a unit itself (a
  comment unit).
- A row is one line of the file. Rows are numbered from 1, as in `range.lines`.
- Take a Rust file with 100,000 levels of nested parentheses. `error_lines` and `--full` finish on
  a thread with a 2 MiB stack. If one right parenthesis is missing, the syntax error is on line 1.
- If one row has 20,000 block comments followed by an inner doc, `--full` prints 20,001 units.
  There is one unit for each comment and one for the inner doc. The function on that row has no
  comment, so it does not appear. To find the parent of each comment, rotter does not call the
  tree-sitter `parent()`.
- If one row has 20,000 attributes, the function on the next row is still one unit. The unit
  starts on line 1. Rotter examines that row one time, not one time for each attribute.
- Take a block that has 1,000 levels of nesting with one comment on each level. Rotter still
  lists each comment under the outer function `f`. `--full` and diff mode (`--staged`,
  `--worktree` or `--base`) both print one unit.
- In that block, rotter calls the tree-sitter `parent()` any number of × N + 10 times and at least N
  times. N is the number of levels. In a macro body with N levels, the limit is N + 10. In N
  nested `mod` items, the limit is 2 × N + 10.
- If a node has 32 or more children (32 is a fixed value), rotter uses a binary search among them
  to find the node at a byte or a position.
  - The result is the same as `descendant_for_byte_range` and `descendant_for_point_range` of
    tree-sitter.
  - This includes empty nodes (an empty heredoc body or a missing Nix name).
- To find the parent of a token in a comment, rotter starts at that comment and goes down
  (`child_with_descendant`). It does not call the tree-sitter `parent()`. The result is the same
  as the result of `parent()`.

## Why

- A recursive walk exhausts the stack on deep nesting. A stack overflow stops the process at once,
  and no panic guard can catch it.
- The tree-sitter `parent()` searches from the root down. If rotter calls it at each step, the
  time on deep nesting grows as a cube (issue #5: more than 300 seconds in a debug build).
- The hook has a time limit. One pathological file must not make the whole extraction time out.
- The tests count row scans and calls to `parent()`, not time. The total time is not always linear:
  rotter still walks up through every level for each nested comment (`chain`).
- If the binary search of rotter returns a different node from tree-sitter, rotter lists a comment
  under the wrong unit.
