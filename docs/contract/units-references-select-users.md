---
id: units-references-select-users
tests:
  - a_grammar_without_references_never_pulls_in_users
  - a_user_that_starts_where_the_changed_unit_ends_is_a_reference
  - a_go_grouped_declaration_searches_every_name_it_declares
  - a_changed_group_searches_only_the_specs_it_changed
  - a_name_inherited_through_an_aliased_child_is_found
  - an_identifier_in_an_attribute_selects_the_item_it_decorates
  - a_bash_variable_pulls_in_the_units_that_read_it
  - a_name_of_one_character_has_no_reference_units
behaviors: [extract-references]
covers:
  - src/comments.rs::is_spec
  - src/comments.rs::overlap
  - src/comments.rs::KeptSpans::overlap
  - src/comments.rs::MAX_REFERENCES
  - src/comments.rs::File::references
  - src/comments.rs::File::new
  - src/comments.rs::File::scan
  - src/comments.rs::File::decorated
  - src/comments.rs::File::name_line
  - src/comments.rs::File::name_text
  - src/comments.rs::File::own_names
  - src/comments.rs::File::specs
  - src/comments.rs::File::declared_names
  - src/comments.rs::File::changed_names
  - src/comments.rs::File::unit_json
  - src/comments.rs::File::top_level
  - src/grammar.rs::Grammar::builtin
  - src/comments.rs::File::unit_or_top_level
  - src/lib.rs::Language::unit_kinds
---

# Rotter lists the units of the same file that use a changed name as references, and the changed position decides which names it searches.

## Contract

- [docs/terms.md](../terms.md) defines unit, row, gap, diff mode, selected unit and the other terms.
- An identifier is a token that has no children and has a kind that ends in `identifier`. In Bash,
  a `variable_name` and a `word` are also identifiers.
- In the same file, a unit is a user if it holds an identifier exactly equal to a changed name. For
  a reference unit, `selected_by` is `"reference"` and `referenced_name` is that name.
- Rotter does not search for the users of a name of one character.
- If the end byte of one unit is exactly the start of another unit, they do not overlap (the end
  of a range is exclusive). The user is still a reference, before or after the changed unit.
- If `references` of the grammar is false, rotter adds no reference unit and prints only the
  changed units.
- For a Go grouped declaration (`type (…)`, `var (…)`, `const (…)`):
  - If the changed row is outside all specs (for example the `type (` line), rotter searches each
    name that each spec declares. If one spec declares several names (`Vb, Vc = 1, 2`), rotter
    searches each name.
  - If the changed row is only inside one spec, rotter searches only the names of that spec.
  - For a gap, rotter searches only the names of the two specs next to it.
  - An import spec is not a unit. If its row changed, rotter selects the whole import group, but
    it searches only the name of that spec. For `str "strings"` with an alias it searches `str`.
    For `"os"` with no alias it searches no name.
  - Each name has its own limit (20).
- In Lua, the name of `aa = 1` is `aa`, and rotter still searches its users. The grammar puts
  this name in a child with an alias (`variable_list`). The name of `M.setup = function() end` is
  `M.setup`. The name of `local ee` is `ee`.
- If an identifier in a Rust attribute (`#[foo]`) is equal to a changed name, rotter selects the
  item that the attribute decorates. This is true also when other attributes or comments are
  between them. The range starts at that attribute. If no item follows the attribute to the end of
  the file, the `attribute_item` itself is the unit.

## Why

- The comments of code that uses a changed name can describe the old behavior of that name. The
  review must see them.
- The exclusive end of a range is the definition of `range.bytes`. The overlap test must use the
  same rule.
- YAML and TOML have no names to call. A reference there adds only keys that are not related.
- A name of one character is too common. Most of its users are not related to the change.
- A grouped declaration can have thousands of specs. If one spec changed and rotter searched all
  names, the report fills with users that are not related.
- Rotter also reads a name field that the grammar puts in a child with an alias. If it did not, it
  never finds the users of a Lua assignment.
- An attribute belongs to the item that it decorates. A name in an attribute means that the item
  depends on that name.

## Not guarded

- `references` is false for YAML and TOML. It is also false for an external language whose
  configuration sets `references = false`. The test turns off `references` only for the Bash
  grammar.
