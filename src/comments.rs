use crate::json::Json;
use crate::{Grammar, Language};
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;
use tree_sitter::{Node, Point, Tree};

/// A changed region on one side of a diff, in 0-based rows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Change {
    Rows(Range<usize>),
    /// Lines exist only on the other side, between rows `n - 1` and `n` of this side.
    Gap(usize),
}

fn has(kinds: &[String], kind: &str) -> bool {
    kinds.iter().any(|known| known == kind)
}

/// A spec of a Go grouped declaration, which declares its own names.
fn is_spec(kind: &str) -> bool {
    kind.ends_with("_spec") || kind == "type_alias"
}

/// Visits `root` and its descendants in document order; `visit` returns whether to go into the
/// node's children. A tree cursor instead of recursion, so a deeply nested file cannot exhaust
/// the stack (an overflow aborts, which no panic guard catches).
/// Visits each node with its parent, which the walk knows: `Node::parent()` searches down from the
/// root, so one call per node costs time quadratic in a long list of siblings.
fn preorder<'t>(root: Node<'t>, mut visit: impl FnMut(Node<'t>, Option<Node<'t>>) -> bool) {
    let mut cursor = root.walk();
    // The nodes above the cursor. A node goes on only once the cursor stands below it, so a pass
    // that leaves the cursor where it was cannot grow the stack past the tree's depth.
    let mut parents = Vec::new();
    loop {
        let node = cursor.node();
        if visit(node, parents.last().copied()) && cursor.goto_first_child() {
            if cursor.node() != node {
                parents.push(node);
            }
            continue;
        }
        // The cursor never leaves `root`: at it, both moves below fail.
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                return;
            }
            parents.pop();
        }
    }
}

/// A file's syntax errors, kept so that whether one touches a unit is found by binary search, not
/// a scan of every error per unit (#33). An ERROR must share a byte with the unit, while a
/// zero-width MISSING node counts inside the unit or on either edge.
#[derive(Default)]
struct Errors {
    /// ERROR byte ranges (end exclusive) by start; after `finish()` each end is the furthest end
    /// of that range and all before it.
    ranges: Vec<(usize, usize)>,
    /// The byte positions of zero-width errors, sorted after `finish()`.
    points: Vec<usize>,
}

impl Errors {
    fn add(&mut self, error: Range<usize>) {
        if error.is_empty() {
            self.points.push(error.start);
        } else {
            self.ranges.push((error.start, error.end));
        }
    }

    /// Sorts what `add()` collected; `touches()` is valid only after it.
    fn finish(&mut self) {
        self.points.sort_unstable();
        self.ranges.sort_unstable();
        let mut furthest = 0;
        for (_, end) in &mut self.ranges {
            furthest = furthest.max(*end);
            *end = furthest;
        }
    }

    /// Whether an error touches the byte range `unit` (end exclusive).
    fn touches(&self, unit: Range<usize>) -> bool {
        // Of the ERRORs that start before the unit ends, the one reaching furthest ends after it
        // starts.
        let before = self.ranges.partition_point(|&(start, _)| start < unit.end);
        let range = before
            .checked_sub(1)
            .is_some_and(|last| self.ranges[last].1 > unit.start);
        let point = self
            .points
            .get(self.points.partition_point(|&point| point < unit.start))
            .is_some_and(|&point| point <= unit.end);
        range || point
    }
}

/// A name as reported in JSON: at most 80 characters, so one long identifier cannot bloat the
/// report. Matching always uses the full name.
fn shown(name: &str) -> String {
    name.chars().take(80).collect()
}

/// Last row that holds text of `node`; Rust doc comments end at column 0 of the next row.
fn last_row(node: Node<'_>) -> usize {
    last_row_of(node.start_position(), node.end_position())
}

fn last_row_of(start: Point, end: Point) -> usize {
    if end.column == 0 && end.row > start.row {
        end.row - 1
    } else {
        end.row
    }
}

/// The node of `nodes` that holds byte `at`. `nodes` is in document order, none inside another.
fn holding<'t>(nodes: &[Node<'t>], at: usize) -> Option<Node<'t>> {
    holding_index(nodes, at).map(|index| nodes[index])
}

fn holding_index(nodes: &[Node<'_>], at: usize) -> Option<usize> {
    let index = nodes
        .partition_point(|node| node.start_byte() <= at)
        .checked_sub(1)?;
    (at < nodes[index].end_byte()).then_some(index)
}

/// A unit's (start byte, end byte), its start taken from start_byte().
type Span = (usize, usize);

fn overlap((a_start, a_end): Span, (b_start, b_end): Span) -> bool {
    a_start < b_end && b_start < a_end
}

/// The kept units' spans, searched, not scanned for every candidate (#33). units() keeps them in
/// order of start byte and keeps a unit only when it ends past every kept one, so the kept units
/// that end past a byte are a suffix whose first unit starts first.
struct KeptSpans<'a>(&'a [Span]);

impl KeptSpans<'_> {
    fn overlap(&self, (start, end): Span) -> bool {
        let first = self.0.partition_point(|&(_, kept_end)| kept_end <= start);
        self.0
            .get(first)
            .is_some_and(|&(kept_start, _)| kept_start < end)
    }

    /// Only a selection that contains a unit shows its text; one nested inside it does not.
    fn contain(&self, (start, end): Span) -> bool {
        let first = self.0.partition_point(|&(_, kept_end)| kept_end < end);
        self.0
            .get(first)
            .is_some_and(|&(kept_start, _)| kept_start <= start)
    }
}

/// Each reference's end by its start. Candidates come by start, longest first, and one inside a
/// chosen reference is skipped, so no two references share a start. A reference overlaps no kept
/// unit and no other reference, so of those that start at or before a byte, only the last can
/// reach past it.
#[derive(Default)]
struct ReferenceSpans(BTreeMap<usize, usize>);

impl ReferenceSpans {
    fn add(&mut self, (start, end): Span) {
        self.0.insert(start, end);
    }

    fn contain(&self, (start, end): Span) -> bool {
        self.0
            .range(..=start)
            .next_back()
            .is_some_and(|(_, &other_end)| end <= other_end)
    }

    fn overlap(&self, span: Span) -> bool {
        self.0
            .range(..span.1)
            .next_back()
            .is_some_and(|(&start, &end)| overlap((start, end), span))
    }
}

/// At most this many units are added per changed name; the rest are counted.
const MAX_REFERENCES: usize = 20;

struct Selected<'t> {
    node: Node<'t>,
    changed: BTreeSet<usize>,
    gaps: BTreeSet<usize>,
    /// Set when the unit was selected because it uses the name of a changed unit.
    reference: Option<String>,
    omitted_references: usize,
    /// Full mode: only these comments (by start byte) are reported with the unit.
    only: Option<BTreeSet<usize>>,
}

impl<'t> Selected<'t> {
    fn new(node: Node<'t>, reference: Option<String>) -> Self {
        Self {
            node,
            changed: BTreeSet::new(),
            gaps: BTreeSet::new(),
            reference,
            omitted_references: 0,
            only: None,
        }
    }
}

struct File<'t> {
    grammar: &'t Grammar,
    source: &'t str,
    root: Node<'t>,
    line_starts: Vec<usize>,
    comments: Vec<Node<'t>>,
    /// Per comment, its parent node, found while scanning.
    comment_parents: Vec<Option<Node<'t>>>,
    /// parent_of() by node id for every other node, once asked. `Node::parent()` searches down
    /// from the root, so asking it again at every step of every walk up a deep tree costs time
    /// cubic in the depth (issue #5). Only the nodes a walk passes get an entry.
    parents: RefCell<HashMap<usize, Option<Node<'t>>>>,
    /// How many times parent_of() asked `Node::parent()`.
    #[cfg(test)]
    parent_calls: std::cell::Cell<usize>,
    /// Standalone comments.
    by_start_row: HashMap<usize, Node<'t>>,
    by_last_row: HashMap<usize, Node<'t>>,
    attributes: Vec<Node<'t>>,
    /// Per attribute, the first byte after it past whitespace and comments (the source's length
    /// when none follows).
    follows: Vec<usize>,
    /// Per attribute, the byte where the code it decorates starts: as `follows`, but also past
    /// the attributes after it.
    decorates: Vec<usize>,
    /// start_row() by node id.
    start_rows: RefCell<HashMap<usize, (usize, usize)>>,
    attribute_rows: BTreeSet<usize>,
    /// Per row, how many of the rows above it hold a file-level comment with only comments before
    /// it (one entry past the last row).
    file_level_above: Vec<usize>,
    /// Per row, the start byte of the last such file-level comment that starts on it: comments
    /// that start or end on the row at or before it describe the file.
    file_region_ends: HashMap<usize, usize>,
    changed_rows: BTreeSet<usize>,
    identifiers: Vec<Node<'t>>,
    /// ERROR and MISSING nodes in a partially parsed tree.
    errors: Errors,
    /// Full mode: unit text longer than this many lines is cut.
    text_limit: Option<usize>,
    /// uncovered() by (row, attributes): every comment or attribute on a row asks about it, each
    /// with its own column.
    uncovered_columns: RefCell<HashMap<(usize, bool), usize>>,
    /// descendant() by node id: the children of each node with many, for a binary search.
    many_children: RefCell<HashMap<usize, Vec<Node<'t>>>>,
    /// follow_from() by row: every comment of a block walks on from the row below it.
    follows_from: RefCell<HashMap<usize, Option<Node<'t>>>>,
}

/// A node with at least this many children is searched by bisection in descendant().
const MANY_CHILDREN: u32 = 32;

/// Unit text in full mode is cut after this many lines; the range still covers the whole unit.
const FULL_TEXT_LINES: usize = 80;

/// 1-based lines of syntax errors, for reporting a partial parse.
pub fn error_lines(tree: &Tree) -> Vec<usize> {
    let mut rows = BTreeSet::new();
    preorder(tree.root_node(), |node, _| {
        if node.is_error() || node.is_missing() {
            rows.insert(node.start_position().row + 1);
            return false;
        }
        node.has_error()
    });
    rows.into_iter().collect()
}

/// Full mode: every unit that has a comment, each with only the comments that belong to it.
pub fn full_units(grammar: &Grammar, source: &str, tree: &Tree) -> Json {
    let mut file = File::new(grammar, source, tree);
    file.text_limit = Some(FULL_TEXT_LINES);
    let mut selected: BTreeMap<(usize, usize), Selected<'_>> = BTreeMap::new();
    // Every comment that shares a row with code maps to that row's unit; found once per row.
    let mut at_row: HashMap<usize, Option<Node<'_>>> = HashMap::new();
    // The comments of a file region on one row lie in one enclosing unit, if any.
    let mut region_at: HashMap<usize, Option<Node<'_>>> = HashMap::new();
    for comment in &file.comments {
        // An inner doc or a shebang, and the comments before it on its row, are not the code's
        // after them, as in leading(); one after code stays that code's. Each is in its
        // enclosing unit, or its own unit when there is none, as unit_for() would give.
        let unit = if file.in_file_region(*comment) {
            region_at
                .entry(last_row(*comment))
                .or_insert_with(|| file.chain(*comment).first().copied())
                .unwrap_or(*comment)
        } else if file.standalone(*comment) {
            file.unit_for(*comment)
        } else {
            let row = comment.start_position().row;
            at_row
                .entry(row)
                .or_insert_with(|| file.node_at_row(row).map(|node| file.unit_for(node)))
                .unwrap_or(*comment)
        };
        selected
            .entry((file.start_byte(unit), unit.end_byte()))
            .or_insert_with(|| Selected::new(unit, None))
            .only
            .get_or_insert_with(BTreeSet::new)
            .insert(comment.start_byte());
    }
    Json::Arr(selected.values().map(|item| file.unit_json(item)).collect())
}

/// Maps the changes on one side of a file to units and their related comments.
pub fn units(grammar: &Grammar, source: &str, tree: &Tree, changes: &[Change]) -> Json {
    let mut file = File::new(grammar, source, tree);
    for change in changes {
        if let Change::Rows(rows) = change {
            file.changed_rows.extend(rows.clone());
        }
    }

    let mut selected: BTreeMap<(usize, Reverse<usize>), Selected<'_>> = BTreeMap::new();
    let mut select = |node, row: Option<usize>, gap: Option<usize>| {
        let entry = selected
            .entry((file.start_byte(node), Reverse(node.end_byte())))
            .or_insert_with(|| Selected::new(node, None));
        entry.changed.extend(row);
        entry.gaps.extend(gap);
    };
    for change in changes {
        match change {
            Change::Rows(rows) => {
                for row in rows.clone() {
                    if let Some(node) = file.node_at_row(row) {
                        select(file.unit_for(node), Some(row), None);
                    }
                }
            }
            Change::Gap(row) => {
                if let Some(node) = file.unit_across(*row) {
                    select(node, None, Some(*row));
                }
            }
        }
    }

    // Keep only outermost selections; nested ones are already inside their container's text.
    // Keys come in order of start byte and, at one start, the longest first, so a container always
    // comes before the units in it.
    // A nested one still names what changed, so its name looks for users too.
    let mut kept: Vec<Selected<'_>> = Vec::new();
    // Per kept unit, its (start byte, end byte): start_byte() goes through a cache, too slow to
    // ask again for every comparison in references().
    let mut spans: Vec<Span> = Vec::new();
    // The names each changed unit looks for users of, with the index of the kept unit that shows
    // it. A kept unit counts only its own rows: a nested unit's changed code names that unit, not
    // the container, so the container is asked before the nested rows join it.
    let mut owners: Vec<(usize, Vec<String>)> = Vec::new();
    for ((start, Reverse(end)), item) in selected {
        // A unit is kept only when it ends past every kept one, so their ends rise: the first
        // that ends at or after this one is found by binary search, not a scan per unit (#29).
        let index = spans.partition_point(|(_, outer_end)| *outer_end < end);
        match (index < spans.len()).then_some(index) {
            Some(index) => {
                if file.code_changed(&item) {
                    owners.push((index, file.changed_names(&item)));
                }
                kept[index].changed.extend(item.changed);
                kept[index].gaps.extend(item.gaps);
            }
            None => {
                if file.code_changed(&item) {
                    owners.push((kept.len(), file.changed_names(&item)));
                }
                spans.push((start, end));
                kept.push(item);
            }
        }
    }
    let references = file.references(&mut kept, &spans, &owners);
    kept.extend(references);
    Json::Arr(kept.iter().map(|item| file.unit_json(item)).collect())
}

impl<'t> File<'t> {
    /// Units elsewhere in the file that use a changed name; their comments may describe it.
    /// `owners` pairs the names each changed unit looks for users of with the index of the kept
    /// unit that shows it; `kept_spans` holds each kept unit's (start byte, end byte). Every name's
    /// users are collected first and taken in document order, enclosing before nested, so the
    /// result does not depend on which name is declared first.
    fn references(
        &self,
        kept: &mut [Selected<'t>],
        kept_spans: &[Span],
        owners: &[(usize, Vec<String>)],
    ) -> Vec<Selected<'t>> {
        debug_assert!(
            kept_spans
                .windows(2)
                .all(|pair| pair[0].0 <= pair[1].0 && pair[0].1 < pair[1].1),
            "kept spans start in order and end in strictly rising order"
        );
        let kept_units = KeptSpans(kept_spans);
        let mut names: Vec<(usize, String)> = Vec::new();
        // A name looks for users once per kept unit: a nested unit can share its container's name
        // (a Go type_spec in its type_declaration), and the cap is per name.
        let mut searched = HashSet::new();
        for (index, declared) in owners {
            for name in declared {
                if name.chars().count() >= 2 && searched.insert((*index, name.clone())) {
                    names.push((*index, name.clone()));
                }
            }
        }
        // Per name, its owners (indexes into `names`): one pass over the identifiers serves every
        // name, so a grouped declaration with many specs does not scan the file once per spec.
        let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
        for (owner, (_, name)) in names.iter().enumerate() {
            by_name.entry(name.as_str()).or_default().push(owner);
        }
        // Per owner, each candidate with its span: start_byte() goes through a cache, too slow to
        // ask again for every comparison below.
        let mut found: Vec<Vec<(usize, Node<'t>, Span)>> = vec![Vec::new(); names.len()];
        let mut seen = HashSet::new();
        for identifier in &self.identifiers {
            let Some(owners) = by_name.get(&self.source[identifier.byte_range()]) else {
                continue;
            };
            let span = (self.start_byte(*identifier), identifier.end_byte());
            let mut unit = None;
            for &owner in owners {
                if overlap(kept_spans[names[owner].0], span) {
                    continue;
                }
                let unit = *unit.get_or_insert_with(|| self.unit_for(*identifier));
                if seen.insert((owner, unit.id())) {
                    found[owner].push((owner, unit, (self.start_byte(unit), unit.end_byte())));
                }
            }
        }
        let mut candidates: Vec<(usize, Node<'t>, Span)> = found.into_iter().flatten().collect();
        // A unit that uses two names goes to the name with fewer users (it is less likely to reach
        // the cap), then to the name first in byte order; not to the name declared first. The
        // count still includes users that end up inside another reference or go to a third name,
        // and when both names are over the cap the choice can still hide one user more than
        // needed: it is greedy, not an optimum. The result never depends on declaration order.
        let mut users = vec![0usize; names.len()];
        for &(owner, _, span) in &candidates {
            // A user that overlaps a kept unit never takes a place under a cap: inside one (a
            // caller changed in the same diff, a user in a changed container) it is already
            // shown; holding one, it is only ever counted as omitted.
            if !kept_units.overlap(span) {
                users[owner] += 1;
            }
        }
        candidates.sort_by(|&(a, _, (a_start, a_end)), &(b, _, (b_start, b_end))| {
            (a_start, Reverse(a_end), users[a], &names[a].1, a).cmp(&(
                b_start,
                Reverse(b_end),
                users[b],
                &names[b].1,
                b,
            ))
        });
        let mut added = vec![0; names.len()];
        // Per kept unit, the units past a cap; counted once every name has picked its users,
        // since another name may select one of them, or a unit containing it, after all.
        let mut omitted: Vec<Vec<(Node<'t>, Span)>> = vec![Vec::new(); kept.len()];
        // (kept unit, unit) pairs already in `omitted`: each unit is counted once per kept unit.
        let mut counted = HashSet::new();
        let mut references: Vec<Selected<'t>> = Vec::new();
        let mut reference_spans = ReferenceSpans::default();
        for (owner, unit, span) in candidates {
            if kept_units.contain(span) || reference_spans.contain(span) {
                continue;
            }
            // It holds a unit already selected (say, a method of this impl), so selecting it
            // too would repeat that text; it stays out of the report, and is counted as such.
            if added[owner] == MAX_REFERENCES
                || kept_units.overlap(span)
                || reference_spans.overlap(span)
            {
                let index = names[owner].0;
                if counted.insert((index, unit.id())) {
                    omitted[index].push((unit, span));
                }
                continue;
            }
            added[owner] += 1;
            references.push(Selected::new(unit, Some(names[owner].1.clone())));
            reference_spans.add(span);
        }
        for (item, omitted) in kept.iter_mut().zip(omitted) {
            item.omitted_references = omitted
                .iter()
                .filter(|(_, span)| !reference_spans.contain(*span))
                .count();
        }
        references
    }

    fn new(grammar: &'t Grammar, source: &'t str, tree: &'t Tree) -> Self {
        let root = tree.root_node();
        let mut file = File {
            grammar,
            source,
            root,
            line_starts: std::iter::once(0)
                .chain(source.match_indices('\n').map(|(index, _)| index + 1))
                .collect(),
            comments: Vec::new(),
            comment_parents: Vec::new(),
            parents: RefCell::new(HashMap::new()),
            #[cfg(test)]
            parent_calls: std::cell::Cell::new(0),
            by_start_row: HashMap::new(),
            by_last_row: HashMap::new(),
            attributes: Vec::new(),
            follows: Vec::new(),
            decorates: Vec::new(),
            start_rows: RefCell::new(HashMap::new()),
            attribute_rows: BTreeSet::new(),
            file_level_above: Vec::new(),
            file_region_ends: HashMap::new(),
            changed_rows: BTreeSet::new(),
            identifiers: Vec::new(),
            errors: Errors::default(),
            text_limit: None,
            uncovered_columns: RefCell::new(HashMap::new()),
            many_children: RefCell::new(HashMap::new()),
            follows_from: RefCell::new(HashMap::new()),
        };
        preorder(root, |node, parent| file.scan(node, parent));
        file.errors.finish();
        file.follows = file
            .attributes
            .iter()
            .map(|attribute| file.after_comments(attribute.end_byte()))
            .collect();
        // From the last attribute back, so a run of attributes shares the code after it.
        file.decorates = file.follows.clone();
        for index in (0..file.attributes.len().saturating_sub(1)).rev() {
            if file.attributes[index + 1].start_byte() == file.follows[index] {
                file.decorates[index] = file.decorates[index + 1];
            }
        }
        // Only attributes on lines of their own sit between a leading comment and its unit; one
        // on a line of code (`#[inline] fn f() {}`) belongs to that line.
        for attribute in file.attributes.clone() {
            let rows = attribute.start_position().row..=last_row(attribute);
            let alone = |row| file.covered(row, usize::MAX, true);
            if alone(*rows.start()) && alone(*rows.end()) {
                file.attribute_rows.extend(rows);
            }
        }
        for comment in file.comments.clone() {
            let first = comment.start_position().row;
            if file.standalone(comment) {
                file.by_start_row.entry(first).or_insert(comment);
                file.by_last_row.insert(last_row(comment), comment);
            }
        }
        // Rows of a file-level comment with only comments before it, also with an attribute
        // after it (`/* c */ /*! docs */ #[allow(..)]`): nothing above them attaches to the code
        // below.
        let file_level: Vec<Node<'t>> = file
            .comments
            .iter()
            .copied()
            .filter(|comment| {
                let start = comment.start_position();
                file.file_level(*comment) && file.covered(start.row, start.column, false)
            })
            .collect();
        let file_level_rows: BTreeSet<usize> = file_level
            .iter()
            .flat_map(|comment| comment.start_position().row..=last_row(*comment))
            .collect();
        // In document order, so the last one on a row wins.
        file.file_region_ends = file_level
            .iter()
            .map(|comment| (comment.start_position().row, comment.start_byte()))
            .collect();
        let mut count = 0;
        // One entry past the last row, where follow() may start.
        file.file_level_above = (0..=file.line_starts.len())
            .map(|row| {
                let above = count;
                if file_level_rows.contains(&row) {
                    count += 1;
                }
                above
            })
            .collect();
        file
    }

    /// Returns whether its children are scanned (not a comment's).
    fn scan(&mut self, node: Node<'t>, parent: Option<Node<'t>>) -> bool {
        if node.is_error() || node.is_missing() {
            self.errors.add(node.byte_range());
        }
        if has(&self.grammar.comment_kinds, node.kind()) {
            self.comments.push(node);
            self.comment_parents.push(parent);
            return false;
        }
        let kind = node.kind();
        if self.grammar.references
            && node.child_count() == 0
            && (kind.ends_with("identifier") || kind == "variable_name" || kind == "word")
        {
            self.identifiers.push(node);
        }
        // `attributes` holds no attribute inside another, so holding() can search it.
        if has(&self.grammar.attribute_kinds, node.kind())
            && self
                .attributes
                .last()
                .is_none_or(|last| last.end_byte() <= node.start_byte())
        {
            self.attributes.push(node);
        }
        true
    }

    /// Whether the text of `row` before byte column `end` lies only in comments (and with
    /// `attributes`, attributes), apart from whitespace.
    fn covered(&self, row: usize, end: usize, attributes: bool) -> bool {
        self.uncovered(row, attributes) >= end.min(self.line(row).len())
    }

    /// Byte column of the first character on `row` that is neither whitespace nor in a comment
    /// (with `attributes`, nor in an attribute); the line's length when there is none.
    fn uncovered(&self, row: usize, attributes: bool) -> usize {
        let key = (row, attributes);
        if let Some(known) = self.uncovered_columns.borrow().get(&key) {
            return *known;
        }
        let known = self.scan_uncovered(row, attributes);
        self.uncovered_columns.borrow_mut().insert(key, known);
        known
    }

    fn scan_uncovered(&self, row: usize, attributes: bool) -> usize {
        let line = self.line(row);
        let base = self.line_starts[row];
        let mut column = 0;
        loop {
            let Some(offset) = line
                .get(column..)
                .and_then(|rest| rest.find(|character: char| !character.is_whitespace()))
            else {
                return line.len();
            };
            column += offset;
            let at = base + column;
            let cover = holding(&self.comments, at)
                .or_else(|| attributes.then(|| holding(&self.attributes, at)).flatten());
            let Some(cover) = cover else {
                return column;
            };
            column = cover.end_byte() - base;
        }
    }

    fn line(&self, row: usize) -> &'t str {
        let start = self.line_starts[row];
        let end = self
            .line_starts
            .get(row + 1)
            .copied()
            .unwrap_or(self.source.len());
        self.source[start..end].trim_end_matches(['\n', '\r'])
    }

    /// Nothing but whitespace before `node` on its first row.
    fn opens_row(&self, node: Node<'_>) -> bool {
        let start = node.start_position();
        self.line(start.row)[..start.column].trim().is_empty()
    }

    /// A comment alone on its lines: nothing but whitespace before it, and nothing but comments
    /// after it. One with code after it (`/* c */ fn f`) belongs to that code.
    fn standalone(&self, node: Node<'_>) -> bool {
        self.opens_row(node) && self.covered(last_row(node), usize::MAX, false)
    }

    fn is_unit(&self, node: Node<'_>) -> bool {
        has(&self.grammar.unit_kinds, node.kind())
    }

    /// Row where a unit begins: that of the topmost attribute that decorates it, when only
    /// whitespace, comments and further attributes come between, and only comments and
    /// attributes come before the attribute on its row.
    fn start_row(&self, node: Node<'_>) -> usize {
        self.topmost(node).0
    }

    /// The row and the first byte of the topmost attribute that decorates `node`, as start_row()
    /// describes it, or the node's own when none does.
    fn topmost(&self, node: Node<'_>) -> (usize, usize) {
        if let Some(start) = self.start_rows.borrow().get(&node.id()) {
            return *start;
        }
        let mut top = node.start_position().row;
        let mut at = node.start_byte();
        let mut index = self
            .attributes
            .partition_point(|attribute| attribute.end_byte() <= at);
        while let Some(previous) = index.checked_sub(1) {
            let attribute = self.attributes[previous];
            if self.follows[previous] != at || !self.leads_row(previous) {
                break;
            }
            top = attribute.start_position().row;
            at = attribute.start_byte();
            index = previous;
        }
        self.start_rows.borrow_mut().insert(node.id(), (top, at));
        (top, at)
    }

    /// Whether `row` holds a file-level comment with only comments before it.
    fn file_level_on(&self, row: usize) -> bool {
        self.file_level_above[row + 1] != self.file_level_above[row]
    }

    /// A file-level comment with only comments before it on its row, or one of those comments,
    /// also one that starts on an earlier row: they describe the file, not the code after them.
    fn in_file_region(&self, comment: Node<'t>) -> bool {
        let start = comment.start_position();
        // One after code on its first row stays that code's trailing comment.
        self.covered(start.row, start.column, false)
            && [start.row, last_row(comment)].iter().any(|row| {
                self.file_region_ends
                    .get(row)
                    .is_some_and(|end| comment.start_byte() <= *end)
            })
    }

    /// Whether only comments and attributes come before attribute `index` on its first row.
    fn leads_row(&self, index: usize) -> bool {
        let start = self.attributes[index].start_position();
        self.covered(start.row, start.column, true)
    }

    /// The first byte at or after `from` that is neither whitespace nor in a comment.
    fn after_comments(&self, from: usize) -> usize {
        let mut at = from;
        loop {
            let Some(offset) = self.source[at..].find(|character: char| !character.is_whitespace())
            else {
                return self.source.len();
            };
            at += offset;
            match holding(&self.comments, at) {
                Some(comment) => at = comment.end_byte(),
                None => return at,
            }
        }
    }

    /// Comments that end on a byte in `(from, to]`.
    fn comments_ending(&self, from: usize, to: usize) -> &[Node<'t>] {
        let first = self
            .comments
            .partition_point(|comment| comment.end_byte() <= from);
        let last = self
            .comments
            .partition_point(|comment| comment.end_byte() <= to);
        &self.comments[first..last.max(first)]
    }

    /// Where a unit's range begins. With the topmost attribute on the unit's own row
    /// (`#[inline] fn f`), at that attribute; a comment before it there stays out. With it on an
    /// earlier row, at the first character of that row that starts on it, so a comment that opens
    /// the row is in, but not a comment or an attribute that only ends there (`*/ #[inline]`,
    /// `)] #[b]`), nor a comment inside such an attribute: the range would start inside it.
    fn start_byte(&self, node: Node<'_>) -> usize {
        let (row, at) = self.topmost(node);
        if row == node.start_position().row {
            return at;
        }
        let base = self.line_starts[row];
        let first = |from: usize| {
            let rest = self.line(row).get(from - base..).unwrap_or_default();
            from + rest.len() - rest.trim_start().len()
        };
        let mut start = first(base);
        // Only comments and attributes come before the topmost attribute on its row. An attribute
        // is asked first, since it can hold a comment that also started above.
        while let Some(cover) = holding(&self.attributes, start)
            .or_else(|| holding(&self.comments, start))
            .filter(|cover| cover.start_byte() < base)
        {
            start = first(cover.end_byte());
        }
        start
    }

    /// The smallest node at byte `at`, as `root.descendant_for_byte_range(at, at)` finds it.
    fn descendant_at_byte(&self, at: usize) -> Node<'t> {
        self.descendant(|node| (node.start_byte(), node.end_byte()), at)
    }

    /// The smallest node at `at`, as `root.descendant_for_point_range(at, at)` finds it.
    fn descendant_at_point(&self, at: Point) -> Node<'t> {
        self.descendant(|node| (node.start_position(), node.end_position()), at)
    }

    /// tree-sitter's descent from the root, but by bisection among the children of a node with
    /// many: it scans them in order, and a long run of comments at one level (extras are not
    /// balanced like repeated nodes) made every lookup linear in that run (issue #29). At each
    /// level it skips the children that end before `at`, or at it unless empty, and goes into
    /// the next one when that starts at or before `at`. Children are in order, so the skipped ones
    /// are a prefix.
    fn descendant<K: Ord + Copy>(&self, span: impl Fn(&Node<'t>) -> (K, K), at: K) -> Node<'t> {
        let passed = |child: &Node<'t>| {
            let (start, end) = span(child);
            end < at || (end == at && start != end)
        };
        let mut node = self.root;
        loop {
            let next = if node.child_count() >= MANY_CHILDREN {
                let mut many = self.many_children.borrow_mut();
                let children = many.entry(node.id()).or_insert_with(|| {
                    let mut cursor = node.walk();
                    node.children(&mut cursor).collect()
                });
                children.get(children.partition_point(passed)).copied()
            } else {
                let mut cursor = node.walk();
                node.children(&mut cursor).find(|child| !passed(child))
            };
            match next {
                Some(child) if span(&child).0 <= at => node = child,
                _ => return node,
            }
        }
    }

    fn node_at_row(&self, row: usize) -> Option<Node<'t>> {
        let line = self.line(row);
        let at = |column| Some(self.descendant_at_point(Point::new(row, column)));
        let mut column = line.len() - line.trim_start().len();
        let node = at(column)?;
        if node == self.root && line.trim().is_empty() {
            return None;
        }
        // The row belongs to code that follows comments on it, not to those comments. A comment
        // that goes on past the row, or with nothing after it, keeps the row.
        let base = self.line_starts[row];
        let first = column;
        while let Some(comment) = holding(&self.comments, base + column) {
            let after = comment.end_byte() - base;
            let rest = line.get(after..).unwrap_or_default();
            let Some(offset) = rest.find(|character: char| !character.is_whitespace()) else {
                return Some(node);
            };
            column = after + offset;
        }
        if column == first {
            return Some(node);
        }
        at(column)
    }

    /// Enclosing units, innermost first; units inside a function body collapse into it.
    fn chain(&self, node: Node<'t>) -> Vec<Node<'t>> {
        let mut chain = Vec::new();
        let mut value_at = None;
        let mut current = Some(node);
        while let Some(node) = current {
            if self.is_unit(node) {
                chain.push(node);
            } else if value_at.is_none() && has(&self.grammar.value_kinds, node.kind()) {
                value_at = Some(chain.len());
            }
            current = self.parent_of(node);
        }
        let declared = chain
            .iter()
            .position(|node| has(&self.grammar.function_kinds, node.kind()));
        // A function value only counts when a unit (binding, var, field) holds it.
        let value = value_at.filter(|index| *index < chain.len());
        if let Some(index) = [declared, value].into_iter().flatten().min() {
            chain.drain(..index);
        }
        chain
    }

    fn top_level(&self, node: Node<'t>) -> Node<'t> {
        let mut node = node;
        while let Some(parent) = self.parent_of(node) {
            if parent == self.root {
                break;
            }
            node = parent;
        }
        node
    }

    /// The start of the code that an attribute holding `node` decorates, when the attribute leads
    /// its row: one after code on its row stays out of the item's range, so it maps elsewhere.
    fn decorated(&self, node: Node<'t>) -> Option<Node<'t>> {
        let index = holding_index(&self.attributes, node.start_byte())?;
        if !self.leads_row(index) {
            return None;
        }
        let at = self.decorates[index];
        (at < self.source.len()).then(|| self.descendant_at_byte(at))
    }

    fn unit_or_top_level(&self, node: Node<'t>) -> Node<'t> {
        let node = self.decorated(node).unwrap_or(node);
        self.chain(node)
            .first()
            .copied()
            .unwrap_or_else(|| self.top_level(node))
    }

    fn unit_for(&self, node: Node<'t>) -> Node<'t> {
        let mut current = Some(node);
        while let Some(candidate) = current {
            if has(&self.grammar.comment_kinds, candidate.kind()) {
                // A file-level comment, and one before it on its row, is its own unit even right
                // above a declaration, since leading() never attaches it there.
                let standalone = self.standalone(candidate);
                if standalone
                    && !self.in_file_region(candidate)
                    && let Some(unit) = self.follow(candidate)
                {
                    return unit;
                }
                // One that opens its row with code after it on its last row (`/* a\n b */ fn f`)
                // belongs to that code.
                if !standalone
                    && self.opens_row(candidate)
                    && !self.in_file_region(candidate)
                    && let Some(code) = self.node_at_row(last_row(candidate))
                    && holding(&self.comments, code.start_byte()).is_none()
                {
                    return self.unit_or_top_level(code);
                }
                return self.chain(candidate).first().copied().unwrap_or(candidate);
            }
            current = self.parent_of(candidate);
        }
        self.unit_or_top_level(node)
    }

    /// The unit that a standalone comment block sits directly above, if any.
    fn follow(&self, comment: Node<'t>) -> Option<Node<'t>> {
        let mut row = last_row(comment) + 1;
        // Between an attribute and the code it decorates, the comment belongs to that code, when
        // the attribute leads its row as start_row() requires. When that code lies above the
        // comment, the row stays as is; where none follows, or a file-level comment comes
        // between, the rows below say so.
        let previous = self
            .attributes
            .partition_point(|attribute| attribute.end_byte() <= comment.start_byte())
            .checked_sub(1);
        if let Some(index) = previous
            && self.leads_row(index)
            && let Some(target) = self.decorated_row(row, index)
        {
            row = row.max(target);
        }
        self.follow_from(row)
    }

    /// follow() from `row` on: past the comments and attribute rows below, to the unit there.
    /// Every comment of a block walks on from the row below it, so each row's answer is kept,
    /// for every row the walk passed: a block of n comments took time quadratic in n (issue #29).
    fn follow_from(&self, start: usize) -> Option<Node<'t>> {
        let mut passed = Vec::new();
        let mut row = start;
        let found = loop {
            if let Some(known) = self.follows_from.borrow().get(&row) {
                break *known;
            }
            passed.push(row);
            match self.step(row) {
                Some(Some(next)) => row = next,
                Some(None) => break self.unit_below(row),
                None => break None,
            }
        };
        let mut known = self.follows_from.borrow_mut();
        for row in passed {
            known.insert(row, found);
        }
        found
    }

    /// One step of follow_from(): the row after the comment or attribute row at `row`
    /// (`Some(Some(next))`), `Some(None)` when the walk stops at `row`, or None when it finds no
    /// unit.
    fn step(&self, row: usize) -> Option<Option<usize>> {
        if row >= self.line_starts.len() {
            return None;
        }
        if let Some(next) = self.by_start_row.get(&row) {
            // A file-level comment, or one before it on its row, ends the block: nothing above it
            // attaches to the code below, since leading() stops there too.
            if self.in_file_region(*next) {
                return None;
            }
            return Some(Some(last_row(*next) + 1));
        }
        if self.attribute_rows.contains(&row) {
            // On to the code that the row's first attribute decorates, also past a blank line.
            // The row holds only attributes and comments, so that code lies below it.
            let start = self.line_starts[row];
            let index = self
                .attributes
                .partition_point(|attribute| attribute.end_byte() <= start);
            return self.decorated_row(row, index).map(Some);
        }
        Some(None)
    }

    /// The unit whose code starts on `row`, where follow_from() stops.
    fn unit_below(&self, row: usize) -> Option<Node<'t>> {
        let node = self.node_at_row(row)?;
        if self.line(row).trim().is_empty() {
            return None;
        }
        // An inner doc or a shebang before the code on that row ends the block, as in leading().
        let code = node.start_byte();
        let held = holding(&self.comments, code);
        if self
            .comments_ending(self.line_starts[row], code)
            .iter()
            .chain(held.iter())
            .any(|comment| self.in_file_region(*comment))
        {
            return None;
        }
        Some(self.unit_for(node))
    }

    fn row_of(&self, at: usize) -> usize {
        self.line_starts.partition_point(|start| *start <= at) - 1
    }

    /// Row of the code that attribute `index` decorates, reached from row `from` on. None when it
    /// decorates nothing, or a file-level comment stands between, since leading() stops there.
    fn decorated_row(&self, from: usize, index: usize) -> Option<usize> {
        let code = *self.decorates.get(index)?;
        if code >= self.source.len() {
            return None;
        }
        let target = self.row_of(code);
        (self.file_level_above[from] == self.file_level_above[target]).then_some(target)
    }

    /// Innermost unit spanning both sides of a gap between rows `row - 1` and `row`.
    fn unit_across(&self, row: usize) -> Option<Node<'t>> {
        if row == 0 || row >= self.line_starts.len() {
            return None;
        }
        let scope = |node: Node<'t>| {
            let mut chain = self.chain(node);
            chain.push(self.top_level(node));
            chain
        };
        if let Some(unit) = self.decorated_across(row) {
            return Some(unit);
        }
        let (above, below) = (self.node_at_row(row - 1)?, self.node_at_row(row)?);
        // Both rows may belong to one unit only through a leading comment block.
        let unit = self.unit_for(above);
        if unit == self.unit_for(below) {
            return Some(unit);
        }
        let below = scope(below);
        scope(above).into_iter().find(|node| below.contains(node))
    }

    /// The unit whose attributes the gap before `row` separates from its code, with only
    /// whitespace and comments between, when the gap lies in that unit's range. Blank rows there
    /// hold no node of the unit, at the top level or in a body.
    fn decorated_across(&self, row: usize) -> Option<Node<'t>> {
        let start = self.line_starts[row];
        let index = self
            .attributes
            .partition_point(|attribute| attribute.end_byte() <= start)
            .checked_sub(1)?;
        if self.follows[index] < start {
            return None;
        }
        // The unit holds the attribute or starts at it, so it starts above the gap.
        let unit = self.unit_for(self.attributes[index]);
        (row <= last_row(unit)).then_some(unit)
    }

    /// Inner docs and shebangs describe the enclosing file or module, not the next item.
    fn file_level(&self, comment: Node<'t>) -> bool {
        let text = &self.source[comment.byte_range()];
        comment_style(comment, text) == "doc_inner"
            || directive(self.grammar, text, comment.start_position().row) == Some("shebang")
    }

    /// Comments before byte `begin` on `row`, nearest first onto `found`: those before the code
    /// (`/* c */ fn f`) and those before a comment that ends there, while only comments and
    /// attributes precede them. Returns the row to go on up from, or None when the search ends:
    /// after an inner doc or a shebang only the comments after it lead, and one that starts after
    /// code is that code's.
    fn leading_on_row(
        &self,
        mut row: usize,
        mut begin: usize,
        found: &mut Vec<Node<'t>>,
    ) -> Option<usize> {
        loop {
            let line_start = self.line_starts[row];
            if !self.covered(row, begin - line_start, true) {
                return Some(row);
            }
            let before = self.comments_ending(line_start, begin);
            if let Some(index) = before.iter().rposition(|comment| self.file_level(*comment)) {
                found.extend(before[index + 1..].iter().rev());
                return None;
            }
            found.extend(before.iter().rev());
            let Some(first) = before.first() else {
                return Some(row);
            };
            let start = first.start_position();
            if start.row == row {
                return Some(row);
            }
            if !self.covered(start.row, start.column, true) {
                found.pop();
                return None;
            }
            row = start.row;
            begin = first.start_byte();
        }
    }

    fn leading(&self, node: Node<'t>) -> Vec<Node<'t>> {
        // Nearest first until the end: the comments on the unit's own row, then those above it.
        let mut found = Vec::new();
        let Some(mut row) =
            self.leading_on_row(node.start_position().row, node.start_byte(), &mut found)
        else {
            found.reverse();
            return found;
        };
        let top = self.start_row(node);
        // The row of the topmost attribute is walked once, on reaching it, before the comments
        // above it; on the unit's own row the walk above has read it already.
        let mut walked_top = top == node.start_position().row;
        'rows: loop {
            while row > 0 && self.attribute_rows.contains(&(row - 1)) {
                row -= 1;
                if self.file_level_on(row) {
                    break 'rows;
                }
            }
            if row == top && !walked_top {
                walked_top = true;
                // The topmost attribute is the first that starts on that row: one that only ends
                // there starts after code, so start_row() did not climb to it.
                let attribute = self
                    .attributes
                    .partition_point(|attribute| attribute.start_byte() < self.line_starts[top]);
                let before = found.len();
                let next =
                    self.leading_on_row(top, self.attributes[attribute].start_byte(), &mut found);
                // One that starts on that row is in the unit's range, so it is inside, not leading.
                let range = self.start_byte(node);
                let mut walked = found.split_off(before);
                walked.retain(|comment| comment.start_byte() < range);
                found.extend(walked);
                match next {
                    Some(next) => {
                        row = next;
                        continue;
                    }
                    None => break,
                }
            }
            let Some(comment) = row
                .checked_sub(1)
                .and_then(|above| self.by_last_row.get(&above))
            else {
                // Past a blank line, the attributes that still decorate the unit lead on, unless a
                // file-level comment stands on a row from there down.
                if top < row && self.file_level_above[top] == self.file_level_above[row] {
                    row = top;
                    continue;
                }
                break;
            };
            if comment.start_byte() >= node.start_byte() || self.in_file_region(*comment) {
                break;
            }
            found.push(*comment);
            row = comment.start_position().row;
        }
        found.reverse();
        found
    }

    /// The comment after the unit on its last row, with only whitespace, `,` and `;` between.
    /// Only the first comment at or after the unit's end can be it: the text before any later
    /// one holds that first comment.
    fn trailing(&self, node: Node<'t>) -> Option<Node<'t>> {
        let end = node.end_byte();
        let first = self
            .comments
            .partition_point(|comment| comment.start_byte() < end);
        let comment = *self.comments.get(first)?;
        (comment.start_position().row == last_row(node)
            && self.source[end..comment.start_byte()]
                .trim_matches(|character: char| {
                    character.is_whitespace() || ",;".contains(character)
                })
                .is_empty())
        .then_some(comment)
    }

    fn enclosing(&self, node: Node<'t>) -> Vec<Node<'t>> {
        let mut found = Vec::new();
        let mut current = self.parent_of(node);
        while let Some(parent) = current {
            if self.is_unit(parent) {
                found.push(parent);
            }
            current = self.parent_of(parent);
        }
        found
    }

    /// A node's parent: a comment's as the scan found it, another node's from `parents`, else
    /// asked of tree-sitter once and kept. Every walk up the tree goes through here;
    /// `Node::parent()` is called nowhere else (clippy.toml).
    fn parent_of(&self, node: Node<'t>) -> Option<Node<'t>> {
        // The map first: a walk up a deep tree asks about many more other nodes than comments,
        // and a comment never enters the map.
        if let Some(parent) = self.parents.borrow().get(&node.id()) {
            return *parent;
        }
        // The comment holding the node's start byte is the node itself only for a comment: a node
        // that starts at a comment (the root of a file that opens with one) has its own parent.
        if let Some(index) = holding_index(&self.comments, node.start_byte())
            .filter(|index| self.comments[*index] == node)
        {
            return self.comment_parents[index];
        }
        // A token inside a comment (`//` in a Rust comment, found at its row) has its parent
        // within that comment: searched down from it, not from the root through every node
        // before it at the top level (issue #29).
        if let Some(comment) = holding(&self.comments, node.start_byte())
            && node.end_byte() <= comment.end_byte()
        {
            let mut parent = comment;
            while let Some(child) = parent.child_with_descendant(node) {
                if child == node {
                    self.parents.borrow_mut().insert(node.id(), Some(parent));
                    return Some(parent);
                }
                parent = child;
            }
        }
        #[cfg(test)]
        self.parent_calls.set(self.parent_calls.get() + 1);
        #[allow(clippy::disallowed_methods)]
        let parent = node.parent();
        self.parents.borrow_mut().insert(node.id(), parent);
        parent
    }

    fn range(&self, start: usize, end: usize, first: usize, last: usize) -> Json {
        Json::Obj(vec![
            ("lines", vec![first + 1, last + 1].into()),
            ("bytes", vec![start, end].into()),
        ])
    }

    fn node_range(&self, node: Node<'_>) -> Json {
        self.range(
            self.start_byte(node),
            node.end_byte(),
            self.start_row(node),
            last_row(node),
        )
    }

    fn code_changed(&self, item: &Selected<'_>) -> bool {
        !item.gaps.is_empty() || item.changed.iter().any(|row| self.holds_code(*row))
    }

    /// Whether `row` holds code: not only comments, and not only whitespace, unless the blank
    /// row is text of a value. The smallest node at the row decides, not the nodes around it:
    /// - a token other than a comment that runs across the row holds it as text (a line of a raw
    ///   string, of a heredoc, of the unquoted fallback of a Bash `${x:-...}`);
    /// - a string, heredoc or YAML scalar holds it as its own text, between its parts (Bash
    ///   keeps a string's newlines outside its content tokens), and so do a Bash concatenation,
    ///   the parts of one word, and a Bash expansion, whose gaps hold the text of its operands
    ///   (`${x:-<blank row>$y}`, `${x:-a<blank row>$y}`);
    /// - an ERROR node decides nothing of its own: the row counts as its nearest ancestor that
    ///   is not an ERROR holds it, text in a string (`"a ${ b;}<blank row>c"`), whitespace in a
    ///   body;
    /// - any other node holds it as whitespace between tokens. Code embedded in a string (a Bash
    ///   command substitution, a Nix interpolation) is such a node of its own, so its blank rows
    ///   are whitespace of that code, and a string inside it is text again.
    ///
    /// The tree is what decides, and where a Bash tree cannot be trusted the choice leans to
    /// text: a missed code change hides context, while an extra one only adds a unit to the
    /// report. From the tree alone, valid but rare operand text (`"${x:-<blank row>$y;z}"`)
    /// and forms that tree-sitter-bash 0.25.1 cannot parse look the same. So some blank rows of
    /// Bash code count as text: the grammar can read code as text, and next to a form it cannot
    /// parse, the nodes around that form can be wrong too, and a blank row in them counts as
    /// such a node says. The causes found so far are examples, not a complete list:
    /// - the grammar can read code as plain text, a `word` or `regex` token, although Bash runs
    ///   it: in an operand of a parameter expansion (a fallback, a pattern, a replacement), for
    ///   example a backtick, command or process substitution or a Bash 5.3 command block
    ///   (`` ${x:-`a<blank row>b`} ``, `${x%%$(a<blank row>b)}`), and inside an error it puts in
    ///   the tree, where a token counts as text like any token (`${|<blank row>cmd; }`);
    /// - an error in a string holds the row as its nearest other ancestor does, the string or an
    ///   expansion in it, also where the error is a Bash 5.3 command block with the row between
    ///   its commands (`"${ a;<blank row>b; }"`);
    /// - a blank row whose smallest node is the expansion itself counts as text in every case,
    ///   also where Bash refuses the form as a bad substitution (`${#<blank row>x}`) or the
    ///   grammar puts an error in the expansion: for example a Bash 5.3 command block with the
    ///   blank row right after `${`, or a blank row in the arithmetic of a substring
    ///   (`${x:1:<blank row>2}`);
    /// - a concatenation can run on past an error, across a blank row, into the next command
    ///   (`echo $x${|b;}<blank row>c`), which then counts as one word.
    fn holds_code(&self, row: usize) -> bool {
        if !self.line(row).trim().is_empty() {
            return !self.covered(row, usize::MAX, false);
        }
        let at = self.line_starts[row];
        if holding(&self.comments, at).is_some() {
            return false;
        }
        let mut node = self.descendant_at_byte(at);
        while node.is_error() {
            match self.parent_of(node) {
                Some(parent) => node = parent,
                None => break,
            }
        }
        let kind = node.kind();
        // A token that the row is in: the lookup passes over every non-empty node that ends at
        // `at`, so a token it gives holds the row unless it is empty.
        (node.child_count() == 0 && !node.byte_range().is_empty())
            || ["string", "heredoc", "scalar"]
                .iter()
                .any(|text| kind.contains(text))
            || ["concatenation", "expansion"].contains(&kind)
    }

    fn name(&self, node: Node<'_>) -> Json {
        self.name_text(node).map(|name| shown(&name)).into()
    }

    /// The full first line of a name: references() matches identifiers against it exactly, so
    /// only the JSON fields are shortened (shown).
    fn name_line(&self, name: Node<'_>) -> String {
        let text = &self.source[name.byte_range()];
        text.lines().next().unwrap_or_default().to_owned()
    }

    /// The name a unit is reported under: its first, or the first spec's in a Go grouped
    /// declaration. It stops there: every unit and every enclosing unit is named, and a group can
    /// hold thousands of specs.
    fn name_text(&self, node: Node<'_>) -> Option<String> {
        if let Some(name) = ["name", "key", "attrpath"]
            .iter()
            .find_map(|field| node.child_by_field_name(field))
        {
            return Some(self.name_line(name));
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind().ends_with("key") {
                return Some(self.name_line(child));
            }
            if is_spec(child.kind()) {
                return self.name_text(child);
            }
            if child.kind().ends_with("_spec_list") {
                let mut cursor = child.walk();
                let first = child
                    .named_children(&mut cursor)
                    .find(|spec| is_spec(spec.kind()));
                return first.and_then(|spec| self.name_text(spec));
            }
        }
        None
    }

    /// The names a unit declares itself, not through specs: every name of a spec that declares
    /// several (`const a, b = 1, 2`), or its key. None for a Go grouped declaration.
    fn own_names(&self, node: Node<'_>) -> Option<Vec<String>> {
        let mut cursor = node.walk();
        for field in ["name", "key", "attrpath"] {
            let mut names: Vec<String> = node
                .children_by_field_name(field, &mut cursor)
                .map(|name| self.name_line(name))
                .collect();
            // A field inherited through an aliased child (Lua's assignment_statement) is found
            // only this way.
            if names.is_empty() {
                names.extend(
                    node.child_by_field_name(field)
                        .map(|name| self.name_line(name)),
                );
            }
            if !names.is_empty() {
                return Some(names);
            }
        }
        let key = node
            .named_children(&mut cursor)
            .find(|child| child.kind().ends_with("key"));
        key.map(|key| vec![self.name_line(key)])
    }

    /// The specs of a Go grouped declaration (`type (...)`, `const (...)`, `var (...)` through its
    /// spec list, type aliases too); none for any other node.
    fn specs<'n>(&self, node: Node<'n>) -> Vec<Node<'n>> {
        let mut specs = Vec::new();
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind().ends_with("_spec_list") {
                let mut cursor = child.walk();
                specs.extend(
                    child
                        .named_children(&mut cursor)
                        .filter(|spec| is_spec(spec.kind())),
                );
            } else if is_spec(child.kind()) {
                specs.push(child);
            }
        }
        specs
    }

    /// Every name a unit declares: its own, or every spec's in a Go grouped declaration.
    fn declared_names(&self, node: Node<'_>) -> Vec<String> {
        self.own_names(node).unwrap_or_else(|| {
            self.specs(node)
                .into_iter()
                .flat_map(|spec| self.declared_names(spec))
                .collect()
        })
    }

    /// The names whose users a changed unit looks for: every name it declares, but in a Go
    /// grouped declaration only those of the specs that hold a changed row of code or border a
    /// gap, unless a row outside every spec changed (`type (` itself). A deleted line names the
    /// specs around it, and a changed import line only its own spec, not the whole group.
    fn changed_names(&self, item: &Selected<'_>) -> Vec<String> {
        if let Some(names) = self.own_names(item.node) {
            return names;
        }
        let specs = self.specs(item.node);
        let rows = |spec: Node<'_>| spec.start_position().row..=last_row(spec);
        let changed: Vec<usize> = item
            .changed
            .iter()
            .copied()
            .filter(|row| self.holds_code(*row))
            .collect();
        let whole = changed
            .iter()
            .any(|row| !specs.iter().any(|spec| rows(*spec).contains(row)));
        specs
            .into_iter()
            .filter(|spec| {
                let rows = rows(*spec);
                whole
                    || changed.iter().any(|row| rows.contains(row))
                    || item.gaps.iter().any(|gap| {
                        rows.contains(gap)
                            || gap
                                .checked_sub(1)
                                .is_some_and(|above| rows.contains(&above))
                    })
            })
            .flat_map(|spec| self.declared_names(spec))
            .collect()
    }

    /// One JSON entry for a run of adjacent comments that share a relation and style.
    fn comment_json(&self, group: &[Node<'_>], relation: &str) -> Json {
        let (first, last) = (group[0], group[group.len() - 1]);
        let text = &self.source[first.start_byte()..last.end_byte()];
        let rows = first.start_position().row..=last_row(last);
        Json::Obj(vec![
            ("relation", relation.into()),
            ("style", comment_style(first, text).into()),
            (
                "directive",
                directive(self.grammar, text, first.start_position().row).into(),
            ),
            (
                "changed",
                rows.into_iter()
                    .any(|row| self.changed_rows.contains(&row))
                    .into(),
            ),
            (
                "range",
                self.range(
                    first.start_byte(),
                    last.end_byte(),
                    first.start_position().row,
                    last_row(last),
                ),
            ),
            ("text", text.into()),
        ])
    }

    /// Consecutive standalone line comments read as one block; directives stay separate.
    fn joins(&self, previous: Node<'_>, next: Node<'_>) -> bool {
        let text = |node: Node<'_>| &self.source[node.byte_range()];
        let plain = |node: Node<'_>| {
            self.standalone(node)
                && directive(self.grammar, text(node), node.start_position().row).is_none()
        };
        plain(previous)
            && plain(next)
            && comment_style(previous, text(previous)) == comment_style(next, text(next))
            && comment_style(next, text(next)) != "block"
            && next.start_position().row == last_row(previous) + 1
    }

    fn overlaps_error(&self, node: Node<'_>) -> bool {
        self.errors.touches(self.start_byte(node)..node.end_byte())
    }

    /// The comments reported with a unit, by start byte, with their relation to it.
    fn related(
        &self,
        item: &Selected<'t>,
        enclosing: &[Node<'t>],
    ) -> BTreeMap<usize, (Node<'t>, &'static str)> {
        let node = item.node;
        let mut related: BTreeMap<usize, (Node<'t>, &'static str)> = BTreeMap::new();
        // In full mode, a comment that is its own unit and the only comment mapped to it is
        // reported with just itself, so the searches below, each over the comments of a row or
        // the file, are skipped for it.
        if let Some(only) = &item.only
            && only.len() == 1
            && only.contains(&node.start_byte())
            && has(&self.grammar.comment_kinds, node.kind())
        {
            related.insert(node.start_byte(), (node, "inside"));
            return related;
        }
        let mut add = |comment: Node<'t>, relation: &'static str| {
            related
                .entry(comment.start_byte())
                .or_insert((comment, relation));
        };
        for comment in self.leading(node) {
            add(comment, "leading");
        }
        // From the unit's first attribute line: a comment after an attribute is inside too, but
        // not an inner doc or a shebang before the unit's code, nor a comment before it on its
        // row, which leading() leaves out too.
        // Only the comments from the range's start on, while they end in it, are searched, not
        // every comment of the file per unit (issue #29). Comments are in order and disjoint, so
        // their ends rise too.
        let start = self.start_byte(node);
        let first = self
            .comments
            .partition_point(|comment| comment.start_byte() < start);
        for comment in self.comments[first..]
            .iter()
            .copied()
            .take_while(|comment| comment.end_byte() <= node.end_byte())
            .filter(|comment| {
                comment.start_byte() >= node.start_byte() || !self.in_file_region(*comment)
            })
        {
            add(comment, "inside");
        }
        if let Some(comment) = self.trailing(node) {
            add(comment, "trailing");
        }
        for outer in enclosing {
            for comment in self.leading(*outer) {
                add(comment, "enclosing_leading");
            }
        }
        if let Some(only) = &item.only {
            // Each by its start byte, in document order as `only` is sorted; the first comment that
            // starts there.
            for at in only {
                let index = self
                    .comments
                    .partition_point(|comment| comment.start_byte() < *at);
                if let Some(comment) = self.comments.get(index).filter(|c| c.start_byte() == *at) {
                    add(*comment, "nearby");
                }
            }
            related.retain(|start, _| only.contains(start));
        }
        related
    }

    fn unit_json(&self, item: &Selected<'t>) -> Json {
        let node = item.node;
        let enclosing = self.enclosing(node);
        let related = self.related(item, &enclosing);
        let mut groups: Vec<(Vec<Node<'t>>, &str)> = Vec::new();
        for (comment, relation) in related.into_values() {
            match groups.last_mut() {
                Some((group, previous))
                    if *previous == relation && self.joins(group[group.len() - 1], comment) =>
                {
                    group.push(comment);
                }
                _ => groups.push((vec![comment], relation)),
            }
        }
        let comments: Vec<Json> = groups
            .iter()
            .map(|(group, relation)| self.comment_json(group, relation))
            .collect();
        let mut text = &self.source[self.start_byte(node)..node.end_byte()];
        let cut = self
            .text_limit
            .and_then(|limit| text.match_indices('\n').nth(limit - 1))
            .map(|(index, _)| index);
        let truncated = cut.is_some();
        if let Some(index) = cut {
            text = &text[..index];
        }
        Json::Obj(vec![
            ("kind", node.kind().into()),
            ("name", self.name(node)),
            ("range", self.node_range(node)),
            (
                "selected_by",
                (if item.only.is_some() {
                    "full"
                } else if item.reference.is_some() {
                    "reference"
                } else {
                    "change"
                })
                .into(),
            ),
            (
                "referenced_name",
                item.reference.as_deref().map(shown).into(),
            ),
            ("omitted_reference_units", item.omitted_references.into()),
            (
                "changed_lines",
                item.changed
                    .iter()
                    .map(|row| row + 1)
                    .collect::<Vec<_>>()
                    .into(),
            ),
            (
                "gaps_between_lines",
                Json::Arr(
                    item.gaps
                        .iter()
                        .map(|row| vec![*row, row + 1].into())
                        .collect(),
                ),
            ),
            (
                "enclosing",
                Json::Arr(
                    enclosing
                        .iter()
                        .map(|outer| {
                            Json::Obj(vec![
                                ("kind", outer.kind().into()),
                                ("name", self.name(*outer)),
                                ("range", self.node_range(*outer)),
                                ("header", self.line(outer.start_position().row).into()),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("overlaps_syntax_error", self.overlaps_error(node).into()),
            ("text", text.into()),
            ("text_truncated", truncated.into()),
            ("comments", Json::Arr(comments)),
        ])
    }
}

fn comment_style(comment: Node<'_>, text: &str) -> &'static str {
    let mut cursor = comment.walk();
    for child in comment.children(&mut cursor) {
        match child.kind() {
            "outer_doc_comment_marker" => return "doc_outer",
            "inner_doc_comment_marker" => return "doc_inner",
            _ => {}
        }
    }
    let lua_long = text
        .strip_prefix("--[")
        .is_some_and(|rest| rest.trim_start_matches('=').starts_with('['));
    if text.starts_with("/*") || lua_long {
        "block"
    } else {
        "line"
    }
}

/// Comments that tools read as instructions; they must not be treated as prose. A shebang is one
/// only on the first line of the file (`row` 0).
fn directive<'g>(grammar: &'g Grammar, text: &str, row: usize) -> Option<&'g str> {
    let text = text.trim_end();
    let Some(language) = grammar.builtin else {
        return grammar
            .directives
            .iter()
            .find(|(prefix, label)| {
                text.starts_with(prefix.as_str()) && (row == 0 || label != "shebang")
            })
            .map(|(_, label)| label.as_str());
    };
    match language {
        Language::Go => [
            "//go:",
            "//line ",
            "//export ",
            "// +build",
            "//nolint",
            "//lint:",
        ]
        .iter()
        .any(|prefix| text.starts_with(prefix))
        .then_some("go_directive"),
        Language::Lua => text.starts_with("---@").then_some("lua_annotation"),
        Language::Bash if row == 0 && text.starts_with("#!") => Some("shebang"),
        Language::Bash => text
            .strip_prefix('#')
            .is_some_and(|rest| rest.trim_start().starts_with("shellcheck "))
            .then_some("shellcheck_directive"),
        Language::Yaml => text
            .starts_with("# yaml-language-server:")
            .then_some("yaml_language_server"),
        Language::Toml => text.starts_with("#:schema").then_some("toml_schema"),
        Language::Nix | Language::Rust => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Change, Errors, File, Json, KeptSpans, MAX_REFERENCES, ReferenceSpans, Span, directive,
        error_lines, full_units, last_row_of, overlap, units,
    };
    use crate::{Grammar, Language, parse_partial};
    use proptest::collection::vec;
    use proptest::strategy::{Just, Strategy};
    use proptest::test_runner::{Config, RngAlgorithm, RngSeed, TestRunner};
    use proptest::{prop_assert_eq, prop_oneof};
    use std::ops::Range;
    use tree_sitter::Point;

    #[test]
    fn each_builtin_directive_has_its_label() {
        let go = Some("go_directive");
        let shell = Some("shellcheck_directive");
        for (language, text, label) in [
            (Language::Go, "//go:build linux", go),
            (Language::Go, "//line a.go:1", go),
            (Language::Go, "//export F", go),
            (Language::Go, "// +build linux", go),
            (Language::Go, "//nolint:all", go),
            (Language::Go, "//lint:ignore U1000 why", go),
            (Language::Go, "// go:build", None),
            (Language::Go, "// line", None),
            (Language::Lua, "---@param x number", Some("lua_annotation")),
            (Language::Lua, "--- x", None),
            (Language::Bash, "# shellcheck disable=SC1090", shell),
            (Language::Bash, "#shellcheck disable=SC1090", shell),
            (Language::Bash, "# shellchecked", None),
            (
                Language::Yaml,
                "# yaml-language-server: $schema=x",
                Some("yaml_language_server"),
            ),
            (Language::Yaml, "# yaml", None),
            (Language::Toml, "#:schema x.json", Some("toml_schema")),
            (Language::Toml, "# schema", None),
            (Language::Nix, "# x", None),
            (Language::Rust, "// x", None),
        ] {
            let grammar = Grammar::builtin(language);
            assert_eq!(directive(&grammar, text, 1), label, "{text}");
        }
    }

    #[test]
    fn a_grammar_without_references_never_pulls_in_users() {
        let source = "greet() {\n  echo hi\n}\ncaller() {\n  greet\n}\n";
        let tree = parse_partial(Language::Bash, source).unwrap();
        let count = |grammar: &Grammar| match units(grammar, source, &tree, &[Change::Rows(1..2)]) {
            Json::Arr(units) => units.len(),
            other => panic!("{other}"),
        };
        let mut grammar = Grammar::builtin(Language::Bash);
        assert_eq!(count(&grammar), 2, "greet and its caller");
        grammar.references = false;
        assert_eq!(count(&grammar), 1, "greet alone");
    }

    #[test]
    fn a_bash_variable_pulls_in_the_units_that_read_it() {
        let source = "LIMIT=1\nshow() {\n  echo \"$LIMIT\"\n}\n";
        let found = report(Language::Bash, source, &[Change::Rows(0..1)]);
        let show = named(&found, "show");
        assert_eq!(show.get("selected_by").as_str(), Some("reference"));
        assert_eq!(show.get("referenced_name").as_str(), Some("LIMIT"));
    }

    #[test]
    fn a_node_ending_at_column_zero_of_a_later_row_ends_on_the_row_before() {
        let at = |row, column| Point { row, column };
        assert_eq!(last_row_of(at(2, 4), at(3, 0)), 2);
        assert_eq!(last_row_of(at(2, 4), at(5, 0)), 4);
        assert_eq!(last_row_of(at(2, 4), at(3, 1)), 3);
        assert_eq!(last_row_of(at(2, 0), at(2, 0)), 2);
    }

    #[test]
    fn deeply_nested_files_do_not_exhaust_the_stack() {
        // Test threads get a 2 MiB stack; a recursive walk overflows here and aborts the process.
        let depth = 100_000;
        let nested = format!(
            "fn f() -> i32 {{ {}1{} }}\n",
            "(".repeat(depth),
            ")".repeat(depth)
        );
        let grammar = Grammar::builtin(Language::Rust);
        let tree = parse_partial(Language::Rust, &nested).unwrap();
        assert!(error_lines(&tree).is_empty());
        // No comments, so no units are selected; the point is that the walk finishes.
        assert!(
            matches!(full_units(&grammar, &nested, &tree), Json::Arr(units) if units.is_empty())
        );
        // One parenthesis short: the error is found without recursing down the nesting.
        let broken = format!(
            "fn f() -> i32 {{ {}1{} }}\n",
            "(".repeat(depth),
            ")".repeat(depth - 1)
        );
        let tree = parse_partial(Language::Rust, &broken).unwrap();
        assert_eq!(error_lines(&tree), [1]);
    }

    /// (kind, name, first line, last line, comment texts) of one unit.
    type Summary = (String, Option<String>, u64, u64, Vec<String>);

    fn picked(language: Language, source: &str, rows: std::ops::Range<usize>) -> Vec<Summary> {
        changed(language, source, &[Change::Rows(rows)])
    }

    fn changed(language: Language, source: &str, changes: &[Change]) -> Vec<Summary> {
        report(language, source, changes)
            .as_arr()
            .iter()
            .map(summary)
            .collect()
    }

    fn report(language: Language, source: &str, changes: &[Change]) -> Json {
        let tree = parse_partial(language, source).unwrap();
        let grammar = Grammar::builtin(language);
        units(&grammar, source, &tree, changes)
    }

    /// The unit named `name` in a report.
    fn named<'r>(report: &'r Json, name: &str) -> &'r Json {
        report
            .as_arr()
            .iter()
            .find(|unit| unit.get("name").as_str() == Some(name))
            .unwrap_or_else(|| panic!("no unit {name}"))
    }

    #[test]
    fn selections_merge_into_their_container_and_references_reach_users_above() {
        // A unit changed on its first and last rows is one selection, also when an inner unit
        // ends on that last row.
        let source = "package p\n\ntype X struct {\n\tA int\n\tB int\n}\n";
        let found = changed(
            Language::Go,
            source,
            &[Change::Rows(2..3), Change::Rows(5..6)],
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, "type_declaration", "{found:?}");
        // A nested selection's gap moves to the container.
        let source = "impl S {\n    fn f() {\n        1;\n        2;\n    }\n}\n";
        let found = report(
            Language::Rust,
            source,
            &[Change::Rows(0..1), Change::Gap(3)],
        );
        let units = found.as_arr();
        assert_eq!(units.len(), 1);
        assert_eq!(units[0].get("kind").as_str(), Some("impl_item"));
        assert_eq!(units[0].get("gaps_between_lines").as_arr().len(), 1);
        // A user above the changed unit is a reference too.
        let source = "fn user() -> u8 { target() }\nfn target() -> u8 { 1 }\n";
        let found = changed(Language::Rust, source, &[Change::Rows(1..2)]);
        assert!(
            found.iter().any(|unit| unit.1.as_deref() == Some("user")),
            "{found:?}"
        );
    }

    #[test]
    fn a_nested_selection_that_starts_with_its_container_is_printed_once() {
        // The first entry of a YAML file starts at the same byte as the document that holds it.
        let source = "a: 9\nb: 2\nd: 4\n";
        let found = report(
            Language::Yaml,
            source,
            &[Change::Rows(0..1), Change::Gap(2)],
        );
        let units = found.as_arr();
        assert_eq!(units.len(), 1, "{found}");
        assert_eq!(units[0].get("text").as_str(), Some(source));
        assert_eq!(units[0].get("changed_lines").as_arr().len(), 1, "{found}");
        assert_eq!(units[0].get("gaps_between_lines").as_arr().len(), 1);
    }

    #[test]
    fn references_skip_the_changed_unit_and_count_those_that_repeat_selected_text() {
        // The name inside the changed unit itself is not a use of it.
        let source = "package p\n\nfunc G() {\n\tvar helper = func() int {\n\t\treturn 1\n\t}\n}\n";
        let found = report(Language::Go, source, &[Change::Rows(4..5)]);
        let helper = named(&found, "helper");
        assert_eq!(helper.get("omitted_reference_units").as_u64(), Some(0));
        // A user that holds a selected unit (the impl around a changed method) stays out, and
        // is counted.
        let source = "struct Foo {\n    a: u8,\n}\nimpl Foo {\n    fn get(&self) -> u8 {\n        self.a\n    }\n}\n";
        let found = report(
            Language::Rust,
            source,
            &[Change::Rows(0..1), Change::Rows(5..6)],
        );
        let names: Vec<_> = found
            .as_arr()
            .iter()
            .map(|unit| unit.get("name").as_str().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(names, ["Foo", "get"]);
        assert_eq!(
            named(&found, "Foo").get("omitted_reference_units").as_u64(),
            Some(1)
        );
    }

    #[test]
    fn a_comment_that_starts_where_the_unit_ends_trails_it() {
        // No space between the unit's last byte and the comment: trailing() looks it up from the
        // unit's end byte itself.
        let source = "fn ff() {}// t\nfn gg() {}\n";
        let found = report(Language::Rust, source, &[Change::Rows(0..1)]);
        let comments = named(&found, "ff").get("comments").as_arr();
        assert_eq!(comments.len(), 1, "{found:?}");
        assert_eq!(comments[0].get("relation").as_str(), Some("trailing"));
        assert!(
            comments[0]
                .get("text")
                .as_str()
                .unwrap()
                .starts_with("// t")
        );
    }

    #[test]
    fn a_user_that_starts_where_the_changed_unit_ends_is_a_reference() {
        // Spans are end-exclusive: `gb` starts on the byte where `fa` ends, so the two do not
        // overlap, and `gb` is reported as a user of `fa`.
        let source = "fn fa() {}fn gb() { fa(); }\n";
        let found = report(Language::Rust, source, &[Change::Rows(0..1)]);
        let names: Vec<_> = found
            .as_arr()
            .iter()
            .map(|unit| unit.get("name").as_str().unwrap_or_default().to_owned())
            .collect();
        assert_eq!(names, ["fa", "gb"]);
        assert_eq!(
            named(&found, "gb").get("referenced_name").as_str(),
            Some("fa")
        );
        assert_eq!(
            named(&found, "fa").get("omitted_reference_units").as_u64(),
            Some(0)
        );
        // The other way round: `gb` ends on the byte where the changed `fa` starts.
        let source = "fn gb() { fa(); }fn fa() {\n    1;\n}\n";
        let found = report(Language::Rust, source, &[Change::Rows(1..2)]);
        assert_eq!(
            named(&found, "gb").get("referenced_name").as_str(),
            Some("fa")
        );
        assert_eq!(
            named(&found, "fa").get("omitted_reference_units").as_u64(),
            Some(0)
        );
    }

    /// Each unit's (kind, referenced name, omitted reference count), in report order.
    fn reference_rows(found: &Json) -> Vec<(String, Option<String>, u64)> {
        found
            .as_arr()
            .iter()
            .map(|unit| {
                (
                    unit.get("kind").as_str().unwrap().to_owned(),
                    unit.get("referenced_name").as_str().map(str::to_owned),
                    unit.get("omitted_reference_units").as_u64().unwrap(),
                )
            })
            .collect()
    }

    #[test]
    fn a_user_that_partly_overlaps_a_chosen_reference_is_counted_not_shown() {
        // The use_declaration lacks its `;`, so it runs on over `/* c */`; the function's range
        // starts at that comment, above its attribute. The two references overlap without either
        // containing the other, so the later one would repeat the comment and is counted instead
        // (#33: chosen references are searched, not scanned). The search must ask the reference
        // that starts last before the function ends, not the first one (`early`).
        let source = "fn bb() { 1; }\nfn early() { bb(); }\nuse aa::bb\n/* c */ #[cfg(x)]\n\
                      fn user() { bb(); }\n";
        let found = report(Language::Rust, source, &[Change::Rows(0..1)]);
        assert_eq!(
            reference_rows(&found),
            [
                ("function_item".to_owned(), None, 1),
                ("function_item".to_owned(), Some("bb".to_owned()), 0),
                ("use_declaration".to_owned(), Some("bb".to_owned()), 0),
            ]
        );
    }

    #[test]
    fn a_name_is_searched_once_per_kept_unit_with_one_cap() {
        // The closing row of a Go type maps to its type_spec, nested in the type_declaration and
        // named like it: the name still gets 20 users, and the 21st is counted.
        let mut source = String::from("package p\n\ntype Xy struct {\n\tAa int\n}\n");
        for user in 0..=MAX_REFERENCES {
            source.push_str(&format!("func u{user}() Xy {{ return Xy{{}} }}\n"));
        }
        let found = report(
            Language::Go,
            &source,
            &[Change::Rows(2..3), Change::Rows(4..5)],
        );
        let rows = reference_rows(&found);
        assert_eq!(rows.len(), 1 + MAX_REFERENCES, "{rows:?}");
        assert_eq!(rows[0].2, 1, "{rows:?}");
    }

    #[test]
    fn a_nested_changed_unit_counts_its_users_on_the_unit_that_shows_it() {
        // `runner` changed inside `bb`, the second kept unit; its user `mm` holds `bb`, so it is
        // counted on `bb`, not on `aa`.
        let source = "mod aa {\n    fn x1() -> u8 { 1 }\n}\nmod mm {\n    mod bb {\n        \
                      fn runner() -> u8 { 2 }\n    }\n    runner!();\n}\n";
        let found = report(
            Language::Rust,
            source,
            &[Change::Rows(0..1), Change::Rows(4..6)],
        );
        assert_eq!(
            named(&found, "aa").get("omitted_reference_units").as_u64(),
            Some(0)
        );
        assert_eq!(
            named(&found, "bb").get("omitted_reference_units").as_u64(),
            Some(1)
        );
        // A nested unit whose change is only a comment does not look for users.
        let source = "impl<T> C {\n    fn runner() -> u32 {\n        // note\n        2\n    \
                      }\n}\nfn u1() { C::runner(); }\n";
        let found = report(
            Language::Rust,
            source,
            &[Change::Rows(0..1), Change::Rows(2..3)],
        );
        assert_eq!(reference_rows(&found).len(), 1, "{found:?}");
        // Two nested names skip the same user, which holds their container: it counts once.
        let source = "mod mm {\n    impl<T> C {\n        fn aa() -> u8 { 1 }\n        \
                      fn bb() -> u8 { 2 }\n    }\n    aa!();\n    bb!();\n}\n";
        let found = report(Language::Rust, source, &[Change::Rows(1..4)]);
        let rows = reference_rows(&found);
        assert_eq!(rows, [("impl_item".to_owned(), None, 1)]);
    }

    #[test]
    fn a_container_whose_own_change_is_a_comment_does_not_look_for_users() {
        // `mm` changed only a comment; its nested `inner_fn` changed code. `inner_fn`'s users
        // are references, `mm`'s are not.
        let source = "mod mm {\n    // stray\n\n    fn inner_fn() -> u8 { 2 }\n}\n\
                      fn u1() { other(); mm::other(); }\nfn u2() { inner_fn(); }\n";
        let found = report(
            Language::Rust,
            source,
            &[Change::Rows(1..2), Change::Rows(3..4)],
        );
        let rows = reference_rows(&found);
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert_eq!(
            named(&found, "u2").get("referenced_name").as_str(),
            Some("inner_fn")
        );
    }

    #[test]
    fn capped_references_do_not_depend_on_which_name_is_declared_first() {
        // `u0` uses both changed names. Whichever is declared first, and whether the other name
        // sorts before or after `foo`, `u0` goes to the name with one user, so `foo` still
        // shows all 20 of its other users.
        let users: String = (1..=MAX_REFERENCES)
            .map(|user| format!("fn u{user}() {{ foo(); }}\n"))
            .collect();
        for other in ["bar", "zar"] {
            for (first, second) in [("foo", other), (other, "foo")] {
                let source = format!(
                    "pub fn {first}() -> u8 {{ 2 }}\npub fn {second}() -> u8 {{ 2 }}\n\
                     fn u0() {{ foo(); {other}(); }}\n{users}"
                );
                let found = report(Language::Rust, &source, &[Change::Rows(0..2)]);
                assert_eq!(
                    named(&found, "u0").get("referenced_name").as_str(),
                    Some(other),
                    "{first} first"
                );
                assert_eq!(
                    named(&found, "foo").get("omitted_reference_units").as_u64(),
                    Some(0),
                    "{first} first"
                );
                assert_eq!(found.as_arr().len(), 3 + MAX_REFERENCES, "{first} first");
            }
        }
    }

    #[test]
    fn users_inside_kept_units_do_not_count_toward_a_names_users() {
        // `c0` and `c1` call `aoo` and changed too, so `aoo` has 20 users to show, `bar` 21.
        // `u0` uses both and goes to `aoo`, so both names show every user.
        let mut source = String::from(
            "pub fn aoo() -> u8 { 2 }\npub fn bar() -> u8 { 2 }\nfn c0() { aoo(); }\n\
             fn c1() { aoo(); }\nfn u0() { aoo(); bar(); }\n",
        );
        for user in 1..MAX_REFERENCES {
            source.push_str(&format!("fn a{user}() {{ aoo(); }}\n"));
        }
        for user in 1..=MAX_REFERENCES {
            source.push_str(&format!("fn b{user}() {{ bar(); }}\n"));
        }
        let found = report(Language::Rust, &source, &[Change::Rows(0..4)]);
        assert_eq!(
            named(&found, "u0").get("referenced_name").as_str(),
            Some("aoo")
        );
        assert_eq!(
            named(&found, "bar").get("omitted_reference_units").as_u64(),
            Some(0)
        );
        assert_eq!(found.as_arr().len(), 4 + 2 * MAX_REFERENCES);
        // The same for users inside a changed container that is not a user itself.
        let mut source = String::from(
            "pub fn aoo() -> u8 { 2 }\npub fn bar() -> u8 { 2 }\nmod kk {\n    \
             fn k0() { aoo(); }\n    fn k1() { aoo(); }\n}\nfn u0() { aoo(); bar(); }\n",
        );
        for user in 1..MAX_REFERENCES {
            source.push_str(&format!("fn a{user}() {{ aoo(); }}\n"));
        }
        for user in 1..=MAX_REFERENCES {
            source.push_str(&format!("fn b{user}() {{ bar(); }}\n"));
        }
        let found = report(Language::Rust, &source, &[Change::Rows(0..3)]);
        assert_eq!(
            named(&found, "u0").get("referenced_name").as_str(),
            Some("aoo")
        );
        assert_eq!(
            named(&found, "bar").get("omitted_reference_units").as_u64(),
            Some(0)
        );
        // A user that holds a kept unit (an impl around a changed method) is only counted as
        // omitted, so it does not count either: `Foo` has 20 users to show, `bar` 21.
        let mut source = String::from(
            "pub struct Foo { a: u8 }\npub fn bar() -> u8 { 2 }\nimpl Foo {\n    \
             fn get(&self) -> u8 { 1 }\n}\nimpl Mark for Foo {\n    fn mark(&self) -> u8 { 1 }\n}\n\
             fn u0() { let _: Foo; bar(); }\n",
        );
        for user in 1..MAX_REFERENCES {
            source.push_str(&format!("fn a{user}() {{ let _: Foo; }}\n"));
        }
        for user in 1..=MAX_REFERENCES {
            source.push_str(&format!("fn b{user}() {{ bar(); }}\n"));
        }
        let found = report(
            Language::Rust,
            &source,
            &[Change::Rows(0..2), Change::Rows(3..4), Change::Rows(6..7)],
        );
        assert_eq!(
            named(&found, "u0").get("referenced_name").as_str(),
            Some("Foo")
        );
        assert_eq!(
            named(&found, "bar").get("omitted_reference_units").as_u64(),
            Some(0)
        );
    }

    #[test]
    fn a_shared_user_goes_to_the_name_first_in_byte_order_when_counts_tie() {
        // `foo` and `bar` have 21 users each, `u0` shared: whichever is declared first, `u0`
        // goes to `bar`.
        let mut users = String::new();
        for user in 1..=MAX_REFERENCES {
            users.push_str(&format!(
                "fn a{user}() {{ foo(); }}\nfn b{user}() {{ bar(); }}\n"
            ));
        }
        for (first, second) in [("foo", "bar"), ("bar", "foo")] {
            let source = format!(
                "pub fn {first}() -> u8 {{ 2 }}\npub fn {second}() -> u8 {{ 2 }}\n\
                 fn u0() {{ foo(); bar(); }}\n{users}"
            );
            let found = report(Language::Rust, &source, &[Change::Rows(0..2)]);
            assert_eq!(
                named(&found, "u0").get("referenced_name").as_str(),
                Some("bar"),
                "{first} first"
            );
            assert_eq!(
                named(&found, "foo").get("omitted_reference_units").as_u64(),
                Some(0),
                "{first} first"
            );
            assert_eq!(
                named(&found, "bar").get("omitted_reference_units").as_u64(),
                Some(1),
                "{first} first"
            );
        }
    }

    #[test]
    fn units_past_the_cap_are_counted_on_each_kept_unit() {
        // Two changed `new` methods in two kept impls skip the same users past their caps: each
        // kept unit counts them.
        let mut source = String::from(
            "impl<T> A {\n    fn new() -> u8 { 1 }\n}\nimpl<T> B {\n    fn new() -> u8 { 2 }\n}\n",
        );
        for user in 0..45 {
            source.push_str(&format!("fn u{user}() {{ let _ = new(); }}\n"));
        }
        let found = report(
            Language::Rust,
            &source,
            &[Change::Rows(1..2), Change::Rows(4..5)],
        );
        let rows = reference_rows(&found);
        assert_eq!(rows.len(), 2 + 2 * MAX_REFERENCES, "{rows:?}");
        assert_eq!((rows[0].2, rows[1].2), (5, 5), "{rows:?}");
    }

    fn summary(unit: &Json) -> Summary {
        let lines = unit.get("range").get("lines").as_arr();
        (
            unit.get("kind").as_str().unwrap().to_owned(),
            unit.get("name").as_str().map(str::to_owned),
            lines[0].as_u64().unwrap(),
            lines[1].as_u64().unwrap(),
            unit.get("comments")
                .as_arr()
                .iter()
                .map(|comment| comment.get("text").as_str().unwrap().to_owned())
                .collect(),
        )
    }

    fn unit(kind: &str, name: &str, lines: (u64, u64), comments: &[&str]) -> Summary {
        (
            kind.to_owned(),
            Some(name.to_owned()),
            lines.0,
            lines.1,
            comments.iter().map(|text| (*text).to_owned()).collect(),
        )
    }

    #[test]
    fn code_after_a_block_comment_on_its_row_is_that_rows_unit() {
        let source = "/* c */ fn f() { 2; }\nfn g() {}\n";
        assert_eq!(
            picked(Language::Rust, source, 0..1),
            [unit("function_item", "f", (1, 1), &["/* c */"])]
        );
        // An inner doc describes the module, so it is not the function's comment.
        let source = "/*! i */ fn f() { 2; }\nfn g() {}\n";
        assert_eq!(
            picked(Language::Rust, source, 0..1),
            [unit("function_item", "f", (1, 1), &[])]
        );
        // A comment block above still leads through the comment on the unit's own row. The row
        // above is longer, so a column taken from the file's start instead of the row's is past
        // the row's end.
        let source = "// a comment longer than the row below\n/* c */ fn f() { 2; }\n";
        assert_eq!(
            picked(Language::Rust, source, 1..2),
            [unit(
                "function_item",
                "f",
                (2, 2),
                &["// a comment longer than the row below", "/* c */"]
            )]
        );
        // An inner doc above ends that block; it ends at column 0 of the unit's row.
        let source = "//! m\n/* c */ fn f() { 2; }\n";
        assert_eq!(
            picked(Language::Rust, source, 1..2),
            [unit("function_item", "f", (2, 2), &["/* c */"])]
        );
        // After code on the same row, the comment trails that code instead. `a` is a reference
        // too, so the row is asked about up to two different columns.
        let source = "fn foo() { 2; }\nfn a() { foo(); } /* c */ fn f() { foo(); }\n";
        let found = picked(Language::Rust, source, 0..1);
        let reference = found.iter().find(|unit| unit.1.as_deref() == Some("f"));
        assert_eq!(
            reference,
            Some(&unit("function_item", "f", (2, 2), &[])),
            "{found:?}"
        );
    }

    #[test]
    fn a_changed_row_that_starts_with_a_line_comment_in_a_crlf_file() {
        // A line comment holds the `\r` that line() trims off.
        let source = "// lead\r\nfn f() { 2; }\r\n";
        let found = picked(Language::Rust, source, 0..1);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].1.as_deref(), Some("f"));
        let source = "fn f() {\r\n    // c\r\n    2;\r\n}\r\n";
        let found = picked(Language::Rust, source, 1..2);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].1.as_deref(), Some("f"));
        let source = "# lead\r\nf() {\r\n  echo b\r\n}\r\n";
        let found = picked(Language::Bash, source, 0..1);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].1.as_deref(), Some("f"));
    }

    #[test]
    fn a_block_comment_that_ends_on_a_code_row_belongs_to_that_code() {
        let source = "/* a\n   b */ fn f() { 1; }\nfn g() {}\n";
        assert_eq!(
            picked(Language::Rust, source, 0..1),
            [unit("function_item", "f", (2, 2), &["/* a\n   b */"])]
        );
        let tree = parse_partial(Language::Rust, source).unwrap();
        let grammar = Grammar::builtin(Language::Rust);
        let report = full_units(&grammar, source, &tree);
        let found: Vec<_> = report.as_arr().iter().map(summary).collect();
        assert_eq!(
            found,
            [unit("function_item", "f", (2, 2), &["/* a\n   b */"])]
        );
        // Only its first row changed: a comment row, so `foo` looks for no users.
        let source = "/* a\n   b */ fn foo() { 1; }\nfn u() { foo(); }\n";
        assert_eq!(picked(Language::Rust, source, 0..1).len(), 1);
        assert_eq!(picked(Language::Rust, source, 1..2).len(), 2);
    }

    #[test]
    fn comments_before_a_unit_on_its_row_lead_it_past_attributes_and_inner_docs() {
        let source = "/* c */ #[inline] fn f() { 2; }\n";
        assert_eq!(
            picked(Language::Rust, source, 0..1),
            [unit("function_item", "f", (1, 1), &["/* c */"])]
        );
        // After an inner doc on the row, only the comments after it lead, and none above.
        let source = "// above\n/*! i */ /* c */ fn f() { 2; }\n";
        assert_eq!(
            picked(Language::Rust, source, 1..2),
            [unit("function_item", "f", (2, 2), &["/* c */"])]
        );
    }

    #[test]
    fn what_lies_between_an_attribute_and_its_code_past_a_blank_line_is_that_codes() {
        // A doc above an attribute row that opens with a comment leads the item, and a change to
        // it reaches the item once.
        let source = "/// Doc.\n/* c */ #[test]\n\nfn t() { 1; }\n";
        for rows in [0..1, 0..4] {
            assert_eq!(
                picked(Language::Rust, source, rows.clone()),
                [unit(
                    "function_item",
                    "t",
                    (2, 4),
                    &["/// Doc.\n", "/* c */"]
                )],
                "{rows:?}"
            );
        }
        // A comment after the attribute is inside the item, and so is a gap next to the blank
        // line.
        let source = "#[test]\n/// Doc.\n\nfn t() { 1; }\n";
        let t = [unit("function_item", "t", (1, 4), &["/// Doc.\n"])];
        assert_eq!(picked(Language::Rust, source, 1..2), t);
        for gap in [2, 3] {
            assert_eq!(
                changed(Language::Rust, source, &[Change::Gap(gap)]),
                t,
                "{gap}"
            );
        }
        let source = "#[test]\n\nfn t() { 1; }\n";
        for gap in [1, 2] {
            assert_eq!(
                changed(Language::Rust, source, &[Change::Gap(gap)]),
                [unit("function_item", "t", (1, 3), &[])],
                "{gap}"
            );
        }
        // Also in a body, where a blank row holds the body's node.
        let source = "impl S {\n    #[test]\n    /// Doc.\n\n    fn t() { 1; }\n}\n";
        for gap in [3, 4] {
            assert_eq!(
                changed(Language::Rust, source, &[Change::Gap(gap)]),
                [unit("function_item", "t", (2, 5), &["/// Doc.\n"])],
                "{gap}"
            );
        }
        // A comment after an attribute that follows code is not the decorated item's: that
        // item's range does not reach it.
        let source = "fn g() {} #[a]\n// c\n\nfn f() { 1; }\n";
        let found = picked(Language::Rust, source, 1..2);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, "line_comment", "{found:?}");
        // Not when the attribute's code comes before the gap, or the attribute follows code.
        for source in [
            "#[a] fn g() {}\n\nfn f() { 1; }\n",
            "fn g() {} #[a]\n\nfn f() { 1; }\n",
        ] {
            for gap in [1, 2] {
                assert_eq!(
                    changed(Language::Rust, source, &[Change::Gap(gap)]),
                    [],
                    "{source} {gap}"
                );
            }
        }
    }

    #[test]
    fn full_mode_reports_a_lone_comment_unit_with_itself_inside() {
        // (relation, text) of each comment of the one unit full mode finds.
        let relations = |source: &str| -> Vec<(String, String)> {
            let tree = parse_partial(Language::Rust, source).unwrap();
            let grammar = Grammar::builtin(Language::Rust);
            let report = full_units(&grammar, source, &tree);
            let units = report.as_arr();
            assert_eq!(units.len(), 1, "{source}");
            units[0]
                .get("comments")
                .as_arr()
                .iter()
                .map(|comment| {
                    (
                        comment.get("relation").as_str().unwrap().to_owned(),
                        comment.get("text").as_str().unwrap().to_owned(),
                    )
                })
                .collect()
        };
        let pair = |relation: &str, text: &str| (relation.to_owned(), text.to_owned());
        assert_eq!(
            relations("// lone\n\nfn f() {}\n"),
            [pair("inside", "// lone")]
        );
        // With another comment mapped to it, the unit keeps each one's relation.
        assert_eq!(
            relations("/* a */ /* b */\n"),
            [pair("inside", "/* a */"), pair("trailing", "/* b */")]
        );
        assert_eq!(
            relations("/* a */ /* b\n b */\n"),
            [pair("leading", "/* a */"), pair("inside", "/* b\n b */")]
        );
        // A comment unit whose only comment mapped to it is another one keeps that relation:
        // `/* b */` is `g`'s trailing comment, `/* c */` the trailing comment of `/* b */`.
        let source = "fn g() {} /* b\n b */ /* c */\n";
        let tree = parse_partial(Language::Rust, source).unwrap();
        let grammar = Grammar::builtin(Language::Rust);
        let report = full_units(&grammar, source, &tree);
        let comment = report
            .as_arr()
            .iter()
            .find(|unit| unit.get("kind").as_str() == Some("block_comment"))
            .map(|unit| {
                unit.get("comments")
                    .as_arr()
                    .iter()
                    .map(|comment| {
                        (
                            comment.get("relation").as_str().unwrap().to_owned(),
                            comment.get("text").as_str().unwrap().to_owned(),
                        )
                    })
                    .collect::<Vec<_>>()
            });
        assert_eq!(comment, Some(vec![pair("trailing", "/* c */")]));
    }

    #[test]
    fn descendant_finds_what_tree_sitter_finds_also_among_many_children() {
        // A run of comments gives the root more children than the bisection threshold. An empty
        // heredoc body and a missing Nix name are empty nodes with a sibling after them, which
        // tree-sitter takes at their own position, where the token before them ends.
        let mut rust: String = (0..40).map(|i| format!("// c{i}\n")).collect();
        rust.push_str("fn ff( {\n    let x = 1\n}\n#[inline]\nfn gg() {}\n\n/* a */ fn hh() {}\n");
        let mut go = String::from("package p\n\n");
        go.extend((0..40).map(|i| format!("/* c{i} */ // d{i}\n")));
        go.push_str("func F( {\n}\n");
        let mut bash: String = (0..40).map(|i| format!("# c{i}\n")).collect();
        bash.push_str("cat <<EOF\nEOF\necho hi\n");
        let mut nix: String = (0..40).map(|i| format!("# c{i}\n")).collect();
        nix.push_str("{ a = ; b = 1; }\n");
        for (language, source) in [
            (Language::Rust, rust.as_str()),
            (Language::Go, go.as_str()),
            (Language::Bash, bash.as_str()),
            (Language::Nix, nix.as_str()),
        ] {
            let tree = parse_partial(language, source).unwrap();
            let grammar = Grammar::builtin(language);
            let file = File::new(&grammar, source, &tree);
            let root = tree.root_node();
            assert!(root.child_count() >= super::MANY_CHILDREN, "{language:?}");
            let mut empty_hits = 0;
            for at in 0..=source.len() + 1 {
                let expected = root.descendant_for_byte_range(at, at);
                assert_eq!(
                    Some(file.descendant_at_byte(at)),
                    expected,
                    "{language:?} byte {at}"
                );
                empty_hits += usize::from(
                    expected.is_some_and(|node| node != root && node.byte_range().is_empty()),
                );
            }
            for (row, line) in source.split('\n').enumerate() {
                for column in 0..=line.len() + 1 {
                    let point = Point::new(row, column);
                    assert_eq!(
                        Some(file.descendant_at_point(point)),
                        root.descendant_for_point_range(point, point),
                        "{language:?} {point:?}"
                    );
                }
            }
            // Only the root has enough children to be kept and bisected.
            let kept = file.many_children.borrow();
            assert!(kept.contains_key(&root.id()), "{language:?}");
            assert_eq!(kept.len(), 1, "{language:?}");
            // tree-sitter answered with the empty heredoc body and the missing Nix name, so the
            // rule for empty nodes was compared.
            if matches!(language, Language::Bash | Language::Nix) {
                assert!(empty_hits > 0, "{language:?}");
            }
        }
    }

    #[test]
    fn a_full_mode_comment_with_no_other_relation_is_nearby() {
        // The row maps to `ff`, and `gg` stands between `ff` and the comment, so it does not
        // trail `ff`; it trails `gg`, but full mode makes no unit of `gg`, which no comment maps
        // to. So it is reported under `ff` only because full mode mapped it there. The comment
        // before makes it the second comment of the file, which its lookup by start byte must
        // find.
        let source = "// a\n\nfn ff() {} fn gg() {} // c\n";
        let tree = parse_partial(Language::Rust, source).unwrap();
        let grammar = Grammar::builtin(Language::Rust);
        let found = full_units(&grammar, source, &tree);
        let comments = named(&found, "ff").get("comments").as_arr();
        assert_eq!(comments.len(), 1, "{found:?}");
        assert_eq!(comments[0].get("relation").as_str(), Some("nearby"));
        assert_eq!(comments[0].get("text").as_str(), Some("// c"));
    }

    #[test]
    fn a_token_inside_a_comment_gets_its_parent_without_asking_tree_sitter() {
        let mut source: String = (0..40)
            .map(|i| format!("// c{i}\n/// d{i}\n/* b{i} */\n//! e{i}\n"))
            .collect();
        source.push_str("fn ff() {}\n");
        let tree = parse_partial(Language::Rust, &source).unwrap();
        let grammar = Grammar::builtin(Language::Rust);
        let file = File::new(&grammar, &source, &tree);
        let mut tokens = 0;
        for comment in &file.comments {
            let mut cursor = comment.walk();
            let mut stack = vec![*comment];
            while let Some(node) = stack.pop() {
                stack.extend(node.children(&mut cursor));
                if node == *comment {
                    continue;
                }
                tokens += 1;
                #[allow(clippy::disallowed_methods)]
                let expected = node.parent();
                assert_eq!(file.parent_of(node), expected, "{node:?}");
            }
        }
        assert!(tokens >= 3 * 40, "{tokens}");
        assert_eq!(file.parent_calls.get(), 0);
    }

    #[test]
    fn many_file_region_comments_on_one_row_take_linear_time_in_full_mode() {
        // Each comment before the inner doc is its own unit: none searches the row's comments,
        // and none asks tree-sitter for its parent, which searches down from the root.
        let source = format!("{}/*! i */ fn f() {{ 1; }}\n", "/* c */ ".repeat(20_000));
        let tree = parse_partial(Language::Rust, &source).unwrap();
        let grammar = Grammar::builtin(Language::Rust);
        let report = full_units(&grammar, &source, &tree);
        assert_eq!(report.as_arr().len(), 20_001);
        // A comment's parent comes from the scan, never from tree-sitter, whose search through
        // 20,000 siblings would make the row quadratic.
        let file = File::new(&grammar, &source, &tree);
        for comment in &file.comments {
            assert_eq!(file.parent_of(*comment), Some(tree.root_node()));
        }
        assert_eq!(file.parent_calls.get(), 0);
    }

    #[test]
    fn many_attributes_on_one_row_take_linear_time() {
        // Each attribute asks whether only attributes precede it on the row, each with its own
        // column: the row is scanned once, not once per attribute.
        let source = format!("{}\nfn f() {{ 1; }}\n", "#[a] ".repeat(20_000));
        assert_eq!(
            picked(Language::Rust, &source, 0..1),
            [unit("function_item", "f", (1, 2), &[])]
        );
        let tree = parse_partial(Language::Rust, &source).unwrap();
        let grammar = Grammar::builtin(Language::Rust);
        let file = File::new(&grammar, &source, &tree);
        let root = tree.root_node();
        let f = root
            .named_child(u32::try_from(root.named_child_count() - 1).unwrap())
            .unwrap();
        assert_eq!(f.kind(), "function_item");
        assert_eq!(file.start_row(f), 0);
        assert_eq!(file.uncovered_columns.borrow().len(), 1);
    }

    #[test]
    fn deeply_nested_commented_blocks_do_not_take_cubic_time() {
        // Issue #5: each comment walks up to its unit. `Node::parent()` searches down from the
        // root, so asking it at every step cost time quadratic per walk and cubic in all (a
        // debug build took over 300 s at this depth). parent_of() asks it once per node, so the
        // calls stay linear in the nodes the walks pass: a few per level.
        let depth = 1_000;
        let grammar = Grammar::builtin(Language::Rust);
        let source = format!(
            "fn f() {{\n{}{}}}\n",
            "{ // c\n".repeat(depth),
            "}\n".repeat(depth)
        );
        let tree = parse_partial(Language::Rust, &source).unwrap();
        // Checked after every walk, and before full_units() and units() below, so a cache that
        // stops working fails within the first hundred comments, before the walks get deep.
        // Each bound is the nodes per level that the walk passes, plus a little: a level more
        // per comment (a comment asked of tree-sitter, a lost cache) goes over it.
        let bounded = |file: &File<'_>, per_level: usize| {
            assert!(
                file.parent_calls.get() <= per_level * depth + 10,
                "{}",
                file.parent_calls.get()
            );
        };
        let file = File::new(&grammar, &source, &tree);
        assert_eq!(file.comments.len(), depth);
        for comment in &file.comments {
            assert_eq!(
                file.name_text(file.unit_for(*comment)).as_deref(),
                Some("f")
            );
            bounded(&file, 2);
        }
        // Each level adds a block the walks pass, so tree-sitter is asked about it once: a
        // counter that stops counting would let a lost cache through.
        assert!(
            file.parent_calls.get() >= depth,
            "{}",
            file.parent_calls.get()
        );
        let full = full_units(&grammar, &source, &tree);
        assert_eq!(full.as_arr().len(), 1);
        assert_eq!(full.as_arr()[0].get("name").as_str(), Some("f"));
        assert_eq!(full.as_arr()[0].get("comments").as_arr().len(), depth);
        let changed = units(&grammar, &source, &tree, &[Change::Rows(1..depth + 1)]);
        assert_eq!(changed.as_arr().len(), 1);
        assert_eq!(changed.as_arr()[0].get("name").as_str(), Some("f"));
        // No unit holds the blocks of a macro body, so each comment's walk goes on to
        // top_level().
        let source = format!(
            "m! {{\n{}{}}}\n",
            "{ // c\n".repeat(depth),
            "}\n".repeat(depth)
        );
        let tree = parse_partial(Language::Rust, &source).unwrap();
        let file = File::new(&grammar, &source, &tree);
        let top = tree.root_node().named_child(0).unwrap();
        assert_eq!(file.comments.len(), depth);
        for comment in &file.comments {
            assert_eq!(file.top_level(*comment), top);
            bounded(&file, 1);
        }
        let source = format!(
            "{}{}",
            (0..depth)
                .map(|level| format!("mod m{level} {{ // c\n"))
                .collect::<String>(),
            "}\n".repeat(depth)
        );
        let tree = parse_partial(Language::Rust, &source).unwrap();
        let file = File::new(&grammar, &source, &tree);
        assert_eq!(file.comments.len(), depth);
        for (level, comment) in file.comments.iter().enumerate() {
            assert_eq!(file.enclosing(*comment).len(), level + 1);
            bounded(&file, 2);
        }
    }

    #[test]
    fn a_changed_attribute_row_shows_in_the_unit_it_decorates() {
        // A comment after an attribute is inside the unit, whose range starts at the attribute.
        let source = "#[test]\n#[cfg_attr(miri, ignore)] // slow\nfn t() { 1; }\n";
        assert_eq!(
            picked(Language::Rust, source, 1..2),
            [unit("function_item", "t", (1, 3), &["// slow"])]
        );
        // The range reaches the attribute above a doc comment, which still leads.
        let source = "#[cfg(feature = \"b\")]\n/// Only with b.\npub fn f() {}\n";
        assert_eq!(
            picked(Language::Rust, source, 0..1),
            [unit("function_item", "f", (1, 3), &["/// Only with b.\n"])]
        );
        // And past a blank line, as the attribute still decorates the item.
        let source = "#[cfg(feature = \"x\")] // only with x\n\nfn f() { 1; }\n";
        assert_eq!(
            picked(Language::Rust, source, 0..1),
            [unit("function_item", "f", (1, 3), &["// only with x"])]
        );
        // Up through an attribute on the code's row, to those on lines of their own above it.
        let source = "#[test]\n#[inline] fn f() { 1; }\n";
        assert_eq!(
            picked(Language::Rust, source, 0..1),
            [unit("function_item", "f", (1, 2), &[])]
        );
        let source = "#[cfg(\n    x\n)] fn f() { 1; }\n";
        assert_eq!(
            picked(Language::Rust, source, 0..1),
            [unit("function_item", "f", (1, 3), &[])]
        );
        // Not to an attribute after code on its row: it decorates `f`, but its row is `g`'s.
        let source = "fn g() {} #[a]\nfn f() { 1; }\n";
        assert_eq!(
            picked(Language::Rust, source, 1..2),
            [unit("function_item", "f", (2, 2), &[])]
        );
        // A doc comment above an attribute that a blank line separates from the item leads it,
        // and a change to the doc reaches the item.
        let source = "/// Doc for t.\n#[test]\n\nfn t() { 1; }\n";
        for rows in [0..1, 1..2] {
            assert_eq!(
                picked(Language::Rust, source, rows.clone()),
                [unit("function_item", "t", (2, 4), &["/// Doc for t.\n"])],
                "{rows:?}"
            );
        }
        // Also with the attribute indented, as in an impl.
        let source = "impl S {\n    /// Doc for f.\n    #[inline]\n\n    fn f() { 1; }\n}\n";
        assert_eq!(
            picked(Language::Rust, source, 1..2),
            [unit("function_item", "f", (3, 5), &["/// Doc for f.\n"])]
        );
        // An attribute that ends the file, without a newline, decorates nothing: the doc above
        // it is its own unit.
        let source = "/// Doc.\n#[a]";
        let found = picked(Language::Rust, source, 0..1);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, "line_comment", "{found:?}");
        // Nor past an inner doc between the attribute and the item, where leading() stops.
        let source = "/// Doc.\n#[a]\n//! inner\nfn f() { 1; }\n";
        let found = picked(Language::Rust, source, 0..1);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, "line_comment", "{found:?}");
        // Not to a field: the struct's attribute and doc are not the field's.
        let source =
            "pub struct Tee;\n\n#[derive(Debug)]\n/// A wrapper.\npub struct S { pub a: Tee }\n";
        let found = picked(Language::Rust, source, 0..1);
        let field = found.iter().find(|unit| unit.0 == "field_declaration");
        assert_eq!(
            field.map(|unit| (unit.2, unit.3)),
            Some((5, 5)),
            "{found:?}"
        );
    }

    #[test]
    fn leading_comments_on_the_units_row_after_attributes_above_it() {
        let source = "// r\n#[test]\n/* c */ fn f() { 2; }\n";
        assert_eq!(
            picked(Language::Rust, source, 2..3),
            [unit("function_item", "f", (2, 3), &["// r", "/* c */"])]
        );
        // A comment that starts after code stays that code's: neither it nor what is above it
        // leads the next unit.
        let source = "// about a\nfn a() {} /* x\n   y */ fn b() { 2; }\n";
        let found = picked(Language::Rust, source, 2..3);
        assert_eq!(
            found,
            [unit("function_item", "b", (3, 3), &[])],
            "{found:?}"
        );
        // Comments that open the row before a comment that ends on the unit's row lead too.
        let source = "/* a */ /* b\n c */ fn f() { 2; }\n";
        assert_eq!(
            picked(Language::Rust, source, 1..2),
            [unit(
                "function_item",
                "f",
                (2, 2),
                &["/* a */", "/* b\n c */"]
            )]
        );
    }

    #[test]
    fn a_comment_above_follows_through_to_the_code_it_leads() {
        // Through a block comment that ends on the code row.
        let source = "// lead\n/* a\n   b */ fn f() { 1; }\nfn g() {}\n";
        assert_eq!(
            picked(Language::Rust, source, 0..1),
            [unit(
                "function_item",
                "f",
                (3, 3),
                &["// lead", "/* a\n   b */"]
            )]
        );
        // Not past an inner doc on the code row, where leading() stops too, also when the inner
        // doc starts on a row above it.
        for source in [
            "// x\n/*! i */ fn f() { 1; }\n",
            "// x\n/*! i\n i */ fn f() { 1; }\n",
        ] {
            let found = picked(Language::Rust, source, 0..1);
            assert_eq!(found.len(), 1, "{found:?}");
            assert_eq!(found[0].0, "line_comment", "{found:?}");
            assert_eq!(found[0].4, ["// x"], "{found:?}");
        }
    }

    #[test]
    fn full_mode_gives_a_comment_before_code_on_its_row_to_that_code() {
        let source = "/* c */ fn f() { 2; }\nfn g() {}\n";
        let tree = parse_partial(Language::Rust, source).unwrap();
        let grammar = Grammar::builtin(Language::Rust);
        let report = full_units(&grammar, source, &tree);
        let found: Vec<_> = report.as_arr().iter().map(summary).collect();
        assert_eq!(found, [unit("function_item", "f", (1, 1), &["/* c */"])]);
        // But not an inner doc, also before an attribute: it describes the file.
        for source in [
            "/*! i */ fn f() { 1; }\n",
            "/*! Crate docs. */ #[allow(dead_code)]\nfn f() { 1; }\n",
        ] {
            let tree = parse_partial(Language::Rust, source).unwrap();
            let report = full_units(&grammar, source, &tree);
            let found: Vec<_> = report.as_arr().iter().map(summary).collect();
            assert_eq!(found.len(), 1, "{source} {found:?}");
            assert_eq!(found[0].0, "block_comment", "{source} {found:?}");
        }
    }

    #[test]
    fn a_unit_starts_at_an_attribute_on_its_own_row() {
        // (text, first byte) of the unit named `f`, in diff mode and in full mode.
        let grammar = Grammar::builtin(Language::Rust);
        let start = |found: &Json| {
            let unit = named(found, "f");
            (
                unit.get("text").as_str().unwrap().to_owned(),
                unit.get("range").get("bytes").as_arr()[0].as_u64().unwrap(),
            )
        };
        for (source, text, first) in [
            ("#[inline] fn f() { 1; }\n", "#[inline] fn f() { 1; }", 0),
            ("#[a] #[b] fn f() { 1; }\n", "#[a] #[b] fn f() { 1; }", 0),
            // A comment before the attribute stays out of the range, and still leads.
            (
                "/* c */ #[inline] fn f() { 1; }\n",
                "#[inline] fn f() { 1; }",
                8,
            ),
        ] {
            let found = report(Language::Rust, source, &[Change::Rows(0..1)]);
            assert_eq!(start(&found), (text.to_owned(), first), "{source}");
        }
        let source = "/* c */ #[inline] fn f() { 1; }\n";
        let found = report(Language::Rust, source, &[Change::Rows(0..1)]);
        assert_eq!(
            named(&found, "f").get("comments").as_arr()[0]
                .get("relation")
                .as_str(),
            Some("leading")
        );
        // Full mode lists a unit that holds a comment; its range starts at the attribute too. An
        // attribute after code does not decorate the unit, as start_row() says, so the range of
        // `f` after `struct S;` starts at `fn`.
        for (source, text, first) in [
            (
                "#[inline] fn f() { /* i */ 1; }\n",
                "#[inline] fn f() { /* i */ 1; }",
                0,
            ),
            (
                "struct S; #[inline] fn f() {\n    /* i */ 1;\n}\n",
                "fn f() {\n    /* i */ 1;\n}",
                20,
            ),
        ] {
            let tree = parse_partial(Language::Rust, source).unwrap();
            let full = full_units(&grammar, source, &tree);
            assert_eq!(start(&full), (text.to_owned(), first), "{source}");
        }
    }

    #[test]
    fn a_comment_before_the_topmost_attribute_leads_past_a_blank_line() {
        // (relation, text) of each comment of the unit named `f`.
        let relations = |found: &Json| -> Vec<(String, String)> {
            named(found, "f")
                .get("comments")
                .as_arr()
                .iter()
                .map(|comment| {
                    (
                        comment.get("relation").as_str().unwrap().to_owned(),
                        comment.get("text").as_str().unwrap().to_owned(),
                    )
                })
                .collect()
        };
        let pair = |relation: &str, text: &str| (relation.to_owned(), text.to_owned());
        // A multi-row comment that ends on the attribute row: a change to its first row reaches
        // `f`, and the comment leads it in diff and full mode, with a blank line or without one,
        // and above more attributes.
        let grammar = Grammar::builtin(Language::Rust);
        for source in [
            "/* a\n b */ #[test]\n\nfn f() { 1; }\n",
            "/* a\n b */ #[test]\nfn f() { 1; }\n",
            "/* a\n b */ #[a]\n#[b]\nfn f() { 1; }\n",
        ] {
            let found = report(Language::Rust, source, &[Change::Rows(0..1)]);
            assert_eq!(
                relations(&found),
                [pair("leading", "/* a\n b */")],
                "{source}"
            );
            let tree = parse_partial(Language::Rust, source).unwrap();
            let full = full_units(&grammar, source, &tree);
            assert_eq!(
                relations(&full),
                [pair("leading", "/* a\n b */")],
                "{source}"
            );
        }
        // A blank row between the comment and the attribute separates them.
        let source = "// c\n\n#[test]\nfn f() { 1; }\n";
        let found = report(Language::Rust, source, &[Change::Rows(3..4)]);
        assert_eq!(relations(&found), []);
        let tree = parse_partial(Language::Rust, source).unwrap();
        let full = full_units(&grammar, source, &tree);
        let kinds: Vec<_> = full
            .as_arr()
            .iter()
            .map(|unit| unit.get("kind").as_str())
            .collect();
        assert_eq!(kinds, [Some("line_comment")]);
        // A comment before an attribute on the unit's own row is read once.
        let found = report(
            Language::Rust,
            "/* c */ #[inline] fn f() { 1; }\n",
            &[Change::Rows(0..1)],
        );
        assert_eq!(relations(&found), [pair("leading", "/* c */")]);
        // With more attributes and a comment between them.
        let source = "/* a\n b */ #[a]\n// l\n#[b]\n\nfn f() { 1; }\n";
        let found = report(Language::Rust, source, &[Change::Rows(5..6)]);
        assert_eq!(
            relations(&found),
            [pair("leading", "/* a\n b */"), pair("inside", "// l")]
        );
        // An inner doc above the attribute still ends the search.
        let source = "// License\n//! inner\n#[a]\n\nfn f() { 1; }\n";
        let found = report(Language::Rust, source, &[Change::Rows(4..5)]);
        assert_eq!(relations(&found), []);
        // So does an inner doc that opens an attribute row: the climb over the attribute rows stops
        // there, and the attribute above it and the comment above that are not the unit's.
        let source = "// c\n#[x]\n/*! i */ #[a]\nfn f() { 1; }\n";
        let found = report(Language::Rust, source, &[Change::Rows(3..4)]);
        assert_eq!(relations(&found), []);
        // So does an inner doc between the attributes, or between the topmost attribute and the
        // blank line: the jump past the blank line does not cross it, in diff mode as in full mode.
        for source in [
            "// c\n#[a]\n//! inner\n#[b]\n\nfn f() { 1; }\n",
            "// c\n#[a]\n\n//! inner\n\nfn f() { 1; }\n",
        ] {
            let found = report(Language::Rust, source, &[Change::Rows(1..2)]);
            assert_eq!(relations(&found), [], "{source}");
            // Full mode lists only the units that hold a comment: `// c` is its own unit, and `f`
            // holds none.
            let tree = parse_partial(Language::Rust, source).unwrap();
            let full = full_units(&grammar, source, &tree);
            assert!(
                full.as_arr()
                    .iter()
                    .all(|unit| unit.get("name").as_str() != Some("f")),
                "{source}"
            );
        }
        // The walk starts at the attribute that starts on the topmost row, not at one that only
        // ends there after code.
        let source = "struct S; #[a(\n)] #[b]\n\nfn f() { 1; }\n";
        let found = report(Language::Rust, source, &[Change::Rows(3..4)]);
        assert_eq!(relations(&found), []);
        let source = "struct S; #[a(\n)] /* c */ #[b]\n\nfn f() { 1; }\n";
        let found = report(Language::Rust, source, &[Change::Rows(3..4)]);
        assert_eq!(relations(&found), [pair("inside", "/* c */")]);
        // A comment that opens the attribute's row is in the unit's range: inside, not leading.
        let source = "/* c */ #[test]\n\nfn f() { 1; }\n";
        let found = report(Language::Rust, source, &[Change::Rows(2..3)]);
        assert_eq!(relations(&found), [pair("inside", "/* c */")]);
        // A comment that ends on the row above the topmost attribute does not cut the walk of
        // that row short, with a blank line or without one.
        for source in [
            "/* p */ /* a\n b */ #[test]\nfn f() { 1; }\n",
            "/* p */ /* a\n b */ #[test]\n\nfn f() { 1; }\n",
            "/* p */ /* a\n b */ #[a]\n#[b]\nfn f() { 1; }\n",
        ] {
            let found = report(Language::Rust, source, &[Change::Rows(0..1)]);
            assert_eq!(
                relations(&found),
                [pair("leading", "/* p */"), pair("leading", "/* a\n b */")],
                "{source}"
            );
            let tree = parse_partial(Language::Rust, source).unwrap();
            let full = full_units(&grammar, source, &tree);
            assert_eq!(
                relations(&full),
                [pair("leading", "/* p */"), pair("leading", "/* a\n b */")],
                "{source}"
            );
        }
    }

    #[test]
    fn an_inner_doc_before_an_attribute_is_not_inside_the_item() {
        let source = "/*! Crate docs. */ #[allow(dead_code)]\nfn f() { 1; }\n";
        assert_eq!(
            picked(Language::Rust, source, 0..1),
            [unit("function_item", "f", (1, 2), &[])]
        );
        // Nor does a comment above it reach the item, in diff or full mode.
        let source = "// License.\n/*! Crate docs. */ #[allow(dead_code)]\nfn f() { 1; }\n";
        let found = picked(Language::Rust, source, 0..1);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, "line_comment", "{found:?}");
        let tree = parse_partial(Language::Rust, source).unwrap();
        let grammar = Grammar::builtin(Language::Rust);
        let report = full_units(&grammar, source, &tree);
        let found: Vec<_> = report.as_arr().iter().map(summary).collect();
        assert!(
            found.iter().all(|unit| unit.0 != "function_item"),
            "{found:?}"
        );
        // A change to the item does not take the comment above as leading, past a blank line
        // either.
        assert_eq!(
            picked(Language::Rust, source, 2..3),
            [unit("function_item", "f", (2, 3), &[])]
        );
        let spaced = "// License.\n/*! Crate docs. */ #[allow(dead_code)]\n\nfn f() { 1; }\n";
        assert_eq!(
            picked(Language::Rust, spaced, 3..4),
            [unit("function_item", "f", (2, 4), &[])]
        );
        // Also with a comment before the inner doc on its row, with or without the attribute:
        // that comment is the file's too.
        for source in [
            "// License.\n/* c */ /*! Crate docs. */ #[allow(dead_code)]\nfn f() { 1; }\n",
            "// License.\n/* c */ /*! Crate docs. */\nfn f() { 1; }\n",
        ] {
            let found = picked(Language::Rust, source, 2..3);
            assert_eq!(found.len(), 1, "{source} {found:?}");
            assert_eq!(found[0].1.as_deref(), Some("f"), "{source} {found:?}");
            assert_eq!(found[0].4, Vec::<String>::new(), "{source} {found:?}");
            // A changed attribute row still maps to the item the attribute decorates; the
            // comment rows above do not.
            let attribute = source.contains("#[");
            for row in if attribute { 0..1 } else { 0..2 } {
                let found = picked(Language::Rust, source, row..row + 1);
                assert!(
                    found.iter().all(|unit| unit.1.as_deref() != Some("f")),
                    "{source} {row} {found:?}"
                );
            }
            if attribute {
                assert_eq!(
                    picked(Language::Rust, source, 1..2),
                    [unit("function_item", "f", (2, 3), &[])]
                );
            }
            let tree = parse_partial(Language::Rust, source).unwrap();
            let report = full_units(&grammar, source, &tree);
            let found: Vec<_> = report.as_arr().iter().map(summary).collect();
            assert!(
                found.iter().all(|unit| unit.0 != "function_item"),
                "{source} {found:?}"
            );
        }
        // So is a comment that starts on an earlier row and ends before the inner doc.
        for (source, f_row) in [
            (
                "// License.\n/* c\n c */ /*! Crate docs. */\nfn f() { 1; }\n",
                3,
            ),
            (
                "// License.\n/* c\n c */ /*! Crate docs. */ #[allow(dead_code)]\nfn f() { 1; }\n",
                3,
            ),
            ("// License.\n/* c\n c */ /*! i */ fn f() { 1; }\n", 2),
        ] {
            let found = picked(Language::Rust, source, f_row..f_row + 1);
            assert_eq!(found.len(), 1, "{source} {found:?}");
            assert_eq!(found[0].1.as_deref(), Some("f"), "{source} {found:?}");
            assert_eq!(found[0].4, Vec::<String>::new(), "{source} {found:?}");
            // The comment above is its own unit, and so is the one that ends on the row.
            let found = picked(Language::Rust, source, 0..1);
            assert_eq!(found.len(), 1, "{source} {found:?}");
            assert_eq!(found[0].0, "line_comment", "{source} {found:?}");
            let found = picked(Language::Rust, source, 1..2);
            assert!(
                found.iter().all(|unit| unit.1.as_deref() != Some("f")),
                "{source} {found:?}"
            );
            let tree = parse_partial(Language::Rust, source).unwrap();
            let report = full_units(&grammar, source, &tree);
            let found: Vec<_> = report.as_arr().iter().map(summary).collect();
            assert!(
                found
                    .iter()
                    .all(|unit| unit.0 != "function_item" || unit.4.is_empty()),
                "{source} {found:?}"
            );
        }
        // Every row of a multi-row inner doc bounds the region, the attribute row too.
        let source = "// L\n/* n\n n */ /*! x\n y */ #[a]\nfn f() { 1; }\n";
        let found = picked(Language::Rust, source, 4..5);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].1.as_deref(), Some("f"), "{found:?}");
        assert_eq!(found[0].4, Vec::<String>::new(), "{found:?}");
        // In full mode a region comment in a body belongs to the enclosing unit; the last inner
        // doc on a row bounds the region, at its start.
        let full = |source: &str| -> Vec<Summary> {
            let tree = parse_partial(Language::Rust, source).unwrap();
            let report = full_units(&grammar, source, &tree);
            report.as_arr().iter().map(summary).collect()
        };
        let found = full("/*! F */ mod m { /* b\n b */ /*! G */ }\n");
        let m = found.iter().find(|unit| unit.1.as_deref() == Some("m"));
        assert!(
            m.is_some_and(|m| m.4 == ["/* b\n b */", "/*! G */"]),
            "{found:?}"
        );
        let found = full("//! crate\nmod m {\n    //! inner\n}\n");
        let m = found.iter().find(|unit| unit.1.as_deref() == Some("m"));
        assert!(
            m.is_some_and(|m| m.4.iter().any(|text| text.starts_with("//! inner"))),
            "{found:?}"
        );
        let comment = |lines: (u64, u64), text: &str| -> Summary {
            (
                "block_comment".to_owned(),
                None,
                lines.0,
                lines.1,
                vec![text.to_owned()],
            )
        };
        assert_eq!(
            full("/* a */ /* c */ /*! x\n y */ fn f() { 1; }\n"),
            [
                comment((1, 1), "/* a */"),
                comment((1, 1), "/* c */"),
                comment((1, 2), "/*! x\n y */"),
            ]
        );
        let found = full("/*! a */ /* c */ /*! b */ fn f() { 1; }\n");
        assert!(
            found.iter().all(|unit| unit.0 != "function_item"),
            "{found:?}"
        );
        assert!(full("/*! i *//* c */ fn f() { 1; }\n").contains(&unit(
            "function_item",
            "f",
            (1, 1),
            &["/* c */"]
        )));
        // A comment after code that ends on an inner doc's row stays that code's trailing one.
        let found = full("#![allow(dead_code)] /* c\n c */ /*! Crate docs. */\nfn f() { 1; }\n");
        let inner = found.iter().find(|unit| unit.0 == "inner_attribute_item");
        assert!(
            inner.is_some_and(|inner| inner.4 == ["/* c\n c */"]),
            "{found:?}"
        );
        // A comment after the inner doc on its row still leads the code, in full mode too.
        let source = "/*! i */ /* c */ fn f() { 2; }\nmod m {\n    //! later\n}\n";
        let tree = parse_partial(Language::Rust, source).unwrap();
        let report = full_units(&grammar, source, &tree);
        let found: Vec<_> = report.as_arr().iter().map(summary).collect();
        assert!(
            found.contains(&unit("function_item", "f", (1, 1), &["/* c */"])),
            "{found:?}"
        );
        // An inner doc after code on its row stays that code's trailing comment in full mode.
        let source = "fn g() { 1; } //! trailing inner\n";
        let tree = parse_partial(Language::Rust, source).unwrap();
        let report = full_units(&grammar, source, &tree);
        let found: Vec<_> = report.as_arr().iter().map(summary).collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].1.as_deref(), Some("g"), "{found:?}");
    }

    #[test]
    fn an_attribute_after_code_on_its_row_maps_to_no_item_it_does_not_reach() {
        // Its continuation rows and the names in it stay out of the item below.
        let source = "fn g() {} #[cfg(\n    x\n)]\nfn f() { 1; }\n";
        let found = picked(Language::Rust, source, 1..2);
        assert!(
            found.iter().all(|unit| unit.1.as_deref() != Some("f")),
            "{found:?}"
        );
        let source = "pub fn foo() -> u8 { 1 }\nfn g() {} #[foo]\nfn f() { 1; }\n";
        let found = picked(Language::Rust, source, 0..1);
        assert!(
            found.iter().all(|unit| unit.1.as_deref() != Some("f")),
            "{found:?}"
        );
        // A comment on the last row, without a newline, after an attribute's code.
        let source = "#[a] fn f() { 1; }\n// c";
        let found = picked(Language::Rust, source, 1..2);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, "line_comment", "{found:?}");
    }

    #[test]
    fn an_attribute_on_a_line_of_code_does_not_extend_the_next_unit() {
        let source = "// r\n#[inline] fn f() {}\nfn g() { 1; }\n";
        assert_eq!(
            picked(Language::Rust, source, 2..3),
            [unit("function_item", "g", (3, 3), &[])]
        );
        // Attributes on their own line still belong to the item below, with its comment.
        let source = "// r\n#[a] #[b]\nfn g() { 1; }\n";
        assert_eq!(
            picked(Language::Rust, source, 2..3),
            [unit("function_item", "g", (2, 3), &["// r"])]
        );
    }

    #[test]
    fn an_identifier_in_an_attribute_selects_the_item_it_decorates() {
        let source = "pub fn foo() -> u8 { 2 }\n#[foo]\nfn g() {\n    foo();\n}\n";
        let found = picked(Language::Rust, source, 0..1);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[1].0, "function_item");
        assert_eq!(found[1].1.as_deref(), Some("g"));
        assert_eq!((found[1].2, found[1].3), (2, 5));
        // Past further attributes and comments between the attribute and the item.
        let source = "pub fn foo() -> u8 { 2 }\n#[foo]\n// c\n#[inline]\nfn g() {}\n";
        let found = picked(Language::Rust, source, 0..1);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[1].1.as_deref(), Some("g"));
        // An attribute that ends the file decorates nothing: it is its own unit, as before.
        let source = "pub fn foo() -> u8 { 2 }\n#[foo]\n// c\n";
        let found = picked(Language::Rust, source, 0..1);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found[1].0, "attribute_item", "{found:?}");
    }

    #[test]
    fn only_the_first_line_holds_a_shebang() {
        let source =
            "#!/bin/bash\nf() {\n  echo a\n}\n# lead\n#!important\n# more\ng() {\n  echo b\n}\n";
        let found = picked(Language::Bash, source, 8..9);
        assert_eq!(
            found,
            [unit(
                "function_definition",
                "g",
                (8, 10),
                &["# lead\n#!important\n# more"]
            )]
        );
        let tree = parse_partial(Language::Bash, source).unwrap();
        let grammar = Grammar::builtin(Language::Bash);
        let report = units(&grammar, source, &tree, &[Change::Rows(8..9)]);
        let comment = &report.as_arr()[0].get("comments").as_arr()[0];
        assert_eq!(comment.get("directive"), &Json::Null);
        // The first line is still one.
        let report = full_units(&grammar, source, &tree);
        let shebangs = report
            .as_arr()
            .iter()
            .flat_map(|unit| unit.get("comments").as_arr())
            .filter(|comment| comment.get("directive").as_str() == Some("shebang"))
            .count();
        assert_eq!(shebangs, 1);
    }

    #[test]
    fn an_external_shebang_label_holds_only_on_the_first_line() {
        let mut grammar = Grammar::builtin(Language::Bash);
        grammar.builtin = None;
        grammar.directives = vec![
            ("#!".to_owned(), "shebang".to_owned()),
            ("# noqa".to_owned(), "noqa".to_owned()),
        ];
        let source = "#!/bin/sh\n# x\n#!mid\n# noqa\nf() {\n  echo\n}\n";
        let tree = parse_partial(Language::Bash, source).unwrap();
        let report = full_units(&grammar, source, &tree);
        let mut found: Vec<(String, Option<String>)> = report
            .as_arr()
            .iter()
            .flat_map(|unit| unit.get("comments").as_arr())
            .map(|comment| {
                (
                    comment.get("text").as_str().unwrap().to_owned(),
                    comment.get("directive").as_str().map(str::to_owned),
                )
            })
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                ("# noqa".to_owned(), Some("noqa".to_owned())),
                ("# x\n#!mid".to_owned(), None),
                ("#!/bin/sh".to_owned(), Some("shebang".to_owned())),
            ]
        );
    }

    #[test]
    fn errors_touch_a_unit_only_when_they_share_a_byte() {
        // Each error as (start byte, end byte), end exclusive.
        let touches = |found: &[(usize, usize)], unit: Range<usize>| {
            let mut errors = Errors::default();
            for &(start, end) in found {
                errors.add(start..end);
            }
            errors.finish();
            errors.touches(unit)
        };
        assert!(
            !touches(&[(20, 21)], 10..20),
            "an ERROR right after the unit"
        );
        assert!(
            !touches(&[(9, 10)], 10..20),
            "an ERROR right before the unit"
        );
        assert!(touches(&[(19, 21)], 10..20));
        assert!(touches(&[(5, 11)], 10..20));
        assert!(touches(&[(20, 20)], 10..20));
        assert!(touches(&[(10, 10)], 10..20));
        assert!(touches(&[(15, 15)], 10..20));
        assert!(!touches(&[(21, 21)], 10..20));
        assert!(!touches(&[(9, 9)], 10..20));
        assert!(!touches(&[], 10..20));
        // Issue #33: the errors are searched, not scanned, and the search must still see a long
        // ERROR that starts before a short one, whatever order they were found in.
        assert!(
            touches(&[(5, 6), (0, 30)], 10..20),
            "an ERROR around the unit"
        );
        assert!(!touches(&[(0, 9), (5, 6)], 10..20));
        assert!(touches(&[(21, 21), (15, 15), (30, 30)], 10..20));
        assert!(!touches(&[(21, 21), (2, 2), (9, 9)], 10..20));
        assert!(touches(&[(0, 5), (25, 40), (18, 19)], 10..20));
    }

    /// Runs `check` on random spans and a random unit. The seed is fixed, so every run (and every
    /// mutant) sees the same inputs; `PROPTEST_CASES` asks for more of them.
    fn search_equals_scan(
        spans: impl Strategy<Value = Vec<Span>>,
        check: impl Fn(&[Span], Span) -> Vec<(bool, bool)>,
    ) {
        let defaults = Config::default();
        let config = Config {
            cases: defaults.cases.max(1024),
            rng_algorithm: RngAlgorithm::ChaCha,
            rng_seed: RngSeed::Fixed(33),
            failure_persistence: None,
            ..defaults
        };
        TestRunner::new(config)
            .run(
                &(spans, 0usize..40, 1usize..12),
                |(spans, start, length)| {
                    let unit = (start, start + length);
                    for (searched, scanned) in check(&spans, unit) {
                        prop_assert_eq!(searched, scanned, "{:?} in {:?}", unit, spans);
                    }
                    Ok(())
                },
            )
            .unwrap();
    }

    /// Small steps from one span to the next, so edges that meet are common.
    fn steps() -> impl Strategy<Value = Vec<(usize, usize)>> {
        vec((0usize..6, 0usize..6), 0..12)
    }

    fn overlap_by_scan(spans: &[Span], (start, end): Span) -> bool {
        spans.iter().any(|span| span.0 < end && start < span.1)
    }

    fn contain_by_scan(spans: &[Span], (start, end): Span) -> bool {
        spans.iter().any(|span| span.0 <= start && end <= span.1)
    }

    #[test]
    fn two_ranges_overlap_only_when_they_share_a_byte() {
        let spans: Vec<Span> = (0..6)
            .flat_map(|start| (start + 1..7).map(move |end| (start, end)))
            .collect();
        for &a in &spans {
            for &b in &spans {
                let shared = (a.0..a.1).any(|byte| (b.0..b.1).contains(&byte));
                assert_eq!(overlap(a, b), shared, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn the_error_search_equals_a_scan_of_all_errors() {
        search_equals_scan(
            // In any order; many are zero-width, and few enough that one can be alone at an edge.
            vec(
                (0usize..50, prop_oneof![Just(0), 1usize..4, 1usize..40])
                    .prop_map(|(start, length)| (start, start + length)),
                0..6,
            ),
            |errors, (start, end)| {
                let mut found = Errors::default();
                for error in errors {
                    found.add(error.0..error.1);
                }
                found.finish();
                let scanned = errors.iter().any(|error| {
                    if error.0 == error.1 {
                        start <= error.0 && error.0 <= end
                    } else {
                        error.0 < end && start < error.1
                    }
                });
                vec![(found.touches(start..end), scanned)]
            },
        );
    }

    #[test]
    fn the_kept_unit_searches_equal_a_scan_of_all_kept_units() {
        search_equals_scan(
            // As units() keeps them: starts in order, ends rising; they can overlap.
            steps().prop_map(|steps| {
                let (mut start, mut end) = (0, 0);
                let kept = steps.iter().map(|&(step, more)| {
                    start += step;
                    end = end.max(start) + 1 + more;
                    (start, end)
                });
                kept.collect()
            }),
            |kept, unit| {
                let search = KeptSpans(kept);
                vec![
                    (search.overlap(unit), overlap_by_scan(kept, unit)),
                    (search.contain(unit), contain_by_scan(kept, unit)),
                ]
            },
        );
    }

    #[test]
    fn the_reference_searches_equal_a_scan_of_all_references() {
        search_equals_scan(
            // As references() chooses them: none overlaps another.
            steps().prop_map(|steps| {
                let mut at = 0;
                let chosen = steps.iter().map(|&(gap, more)| {
                    let start = at + gap;
                    at = start + 1 + more;
                    (start, at)
                });
                chosen.collect()
            }),
            |chosen, unit| {
                let mut search = ReferenceSpans::default();
                for &span in chosen {
                    search.add(span);
                }
                vec![
                    (search.overlap(unit), overlap_by_scan(chosen, unit)),
                    (search.contain(unit), contain_by_scan(chosen, unit)),
                ]
            },
        );
    }

    #[test]
    fn a_changed_blank_line_changes_no_code_unless_a_token_runs_across_it() {
        // Issue #23: the container of a changed blank line looks for no users.
        let source = "mod mm {\n    fn first() -> u8 { 1 }\n  \n    fn inner_fn() -> u8 { 2 }\n}\n\
                      fn u1() { mm::other(); }\n";
        let found = report(Language::Rust, source, &[Change::Rows(2..3)]);
        assert_eq!(
            reference_rows(&found),
            [("mod_item".to_owned(), None, 0)],
            "{found:?}"
        );
        // A blank line inside a string is part of the string's text.
        let source = "mod mm {\n    const SS: &str = \"a\n\nb\";\n}\nfn u1() { mm::SS; }\n";
        let found = report(Language::Rust, source, &[Change::Rows(2..3)]);
        assert_eq!(
            named(&found, "u1").get("referenced_name").as_str(),
            Some("SS"),
            "{found:?}"
        );
    }

    #[test]
    fn a_blank_line_in_a_string_or_heredoc_is_code_but_not_one_in_a_comment() {
        let usage = |source: &str, row: usize| {
            let found = report(Language::Bash, source, &[Change::Rows(row..row + 1)]);
            referenced(&found)
        };
        let main = [("main".to_owned(), "usage".to_owned())];
        // Bash keeps a string's newlines outside its content tokens.
        assert_eq!(
            usage("usage() {\n  echo \"a\n\nb\"\n}\nmain() {\n  usage\n}\n", 2),
            main
        );
        let source = "usage() {\n  cat <<EOF\nUsage: $0\n\n  -h $x\nEOF\n}\nmain() {\n  usage\n}\n";
        assert_eq!(usage(source, 3), main);
        assert_eq!(
            usage(
                "usage() {\n  cat <<EOF\n\nUsage\nEOF\n}\nmain() {\n  usage\n}\n",
                2
            ),
            main
        );
        // A blank line between the commands of a command substitution in a string is shell
        // whitespace, not text of that string; one in a string inside it is text again.
        assert_eq!(
            usage(
                "usage() {\n  echo \"$(a\n\nb)\"\n}\nmain() {\n  usage\n}\n",
                2
            ),
            []
        );
        assert_eq!(
            usage(
                "usage() {\n  echo \"x $(a\n\nb) y\"\n}\nmain() {\n  usage\n}\n",
                2
            ),
            []
        );
        assert_eq!(
            usage(
                "usage() {\n  echo \"$(echo \"a\n\nb\")\"\n}\nmain() {\n  usage\n}\n",
                2
            ),
            main
        );
        // The text of a value: the fallback of an expansion, quoted or not, also next to `<(`
        // text or with a quoted `<(`; and `<(` in a double-quoted string, which is text.
        let wrap = |body: &str| format!("usage() {{\n  {body}\n}}\nmain() {{\n  usage\n}}\n");
        for body in [
            "local result=${missing:-\n\n}",
            "local result=\"${missing:-\n\n}\"",
            "x=${m:-a\n\nb $y}",
            "x=${a:-foo\n\nbar<(echo hi)}",
            "x=${a:-'<('x\n\ny)}",
            "echo \"<(a\n\nb)\"",
            "echo \"${a:-<(echo hi\n\necho there)}\"",
            // A fallback of several parts is a concatenation, the row between two parts; a row
            // before the fallback's first part lies in the expansion itself.
            "x=${m:-a\n\n$y}",
            "x=${m:-$y\n\n$z}",
            "x=\"${m:-a\n\n$y}\"",
            "x=\"${m:-$y\n\n$z}\"",
            "x=${m:-\n\n$y}",
            "x=\"${m:-\n\n$y}\"",
            "x=${m:-\n\n\"$y\"}",
            // tree-sitter-bash puts an error in these fallbacks (a nested Bash 5.3 command
            // block, valid text after an expansion); the text still counts.
            "x=\"${m:-\n\n$y${ echo hi; }}\"",
            "x=${m:-\n\n$y${ echo hi; }}",
            "echo \"${m:-\n\n$y;z}\"",
        ] {
            assert_eq!(usage(&wrap(body), 2), main, "{body:?}");
        }
        assert_eq!(usage(&wrap("cat <<EOF\n${m:-$y\n\n$z}\nEOF"), 3), main);
        // Whitespace of code: arithmetic and a subscript, in a string or not, and a process
        // substitution, also in a here-string, which runs it.
        for body in [
            "x=$((1 +\n\n2))",
            "echo \"$((1 +\n\n2))\"",
            "x=${a[\n\n1]}",
            "echo \"${a[\n\n1]}\"",
            "cat <(a\n\nb)",
            "cat <<< <(a\n\nb)",
        ] {
            assert_eq!(usage(&wrap(body), 2), [], "{body:?}");
        }
        // Known limits, where the tree counts code as text (holds_code()): tree-sitter-bash can
        // read code in an operand of a parameter expansion (a fallback, a pattern, a
        // replacement) as plain text, and a blank row whose smallest node is the expansion
        // counts as text, also where the grammar puts an error in it. Bash runs all of these.
        // This pins what the parser gives.
        for body in [
            "x=${m%%$(a\n\nb)}",
            "x=${m#$(a\n\nb)}",
            "x=${m%`a\n\nb`}",
            "x=${m//a/`b\n\nc`}",
            "x=${m:=`a\n\nb`}",
            "x=${m:+`a\n\nb`}",
            "cat ${a:-<(echo hi\n\necho there)}",
            "cat <<< ${a:-<(x\n\ny)}",
            "x=${m:->(a\n\nb)}",
            "x=${m:-`a\n\nb`}",
            "echo ${m:-`a\n\nb`}",
            "x=${m:-x`a\n\nb`}",
            "x=${m:-$y`a\n\nb`}",
            "x=${m:-${ echo hi;\n\n echo b; }}",
            "x=${ \n\necho hi; }",
            "x=${\n\necho a; }",
            // An error in a string holds the row as its nearest other ancestor does, here an
            // expansion in the string.
            "x=\"${ a;\n\n b; }\"",
            // A concatenation runs on past an error into the next command.
            "echo $x${|b;}\n\nc",
        ] {
            assert_eq!(usage(&wrap(body), 2), main, "{body:?}");
        }
        // A blank line in a comment after code is no code.
        let source = "package p\n\nfunc Ff() int {\n\tx := 1 /* a\n\n\tb */\n\treturn x\n}\n\
                      func Uu() int { return Ff() }\n";
        let found = report(Language::Go, source, &[Change::Rows(4..5)]);
        assert_eq!(referenced(&found), [], "{found:?}");
        // So are the later rows of such a comment, but not a last row with code after it.
        let source = "package p\n\nfunc Ff() int {\n\tx := 1 /* a\n\tmore\n\tb */\n\treturn x\n}\n\
                      func Uu() int { return Ff() }\n";
        for row in [4, 5] {
            let found = report(Language::Go, source, &[Change::Rows(row..row + 1)]);
            assert_eq!(referenced(&found), [], "row {row}: {found:?}");
        }
        let found = report(Language::Go, source, &[Change::Rows(3..4)]);
        assert_eq!(
            referenced(&found),
            [("Uu".to_owned(), "Ff".to_owned())],
            "{found:?}"
        );
        let source = source.replace("1 /*", "g(1, /*").replace("b */", "b */ 2)");
        let found = report(Language::Go, &source, &[Change::Rows(5..6)]);
        assert_eq!(
            referenced(&found),
            [("Uu".to_owned(), "Ff".to_owned())],
            "{found:?}"
        );
    }

    #[test]
    fn an_expansion_holds_value_text_also_where_the_grammar_puts_an_error() {
        // Checked on holds_code() itself: around a parse error, the references a report finds
        // depend on how the parser recovered, not only on the row. By choice, every one of
        // these blank rows counts as code: the smallest node at each is an expansion, with an
        // error from valid fallback text, a nested or a leading Bash 5.3 command block or the
        // arithmetic of a substring, or with no error, in a form that Bash refuses as a bad
        // substitution and in a plain fallback.
        let grammar = Grammar::builtin(Language::Bash);
        for body in [
            "x=\"${m:-\n\n$y;z}\"",
            "x=\"${m:-\n\n$y${ echo hi; }}\"",
            "x=${ \n\necho hi; }",
            "x=${s:1:\n\n2}",
            "x=${s:\n\n1}",
            "x=${#\n\nx}",
            "x=${m:-\n\n$y}",
        ] {
            let source = format!("usage() {{\n  {body}\n}}\n");
            let tree = parse_partial(Language::Bash, &source).unwrap();
            let file = File::new(&grammar, &source, &tree);
            assert!(file.holds_code(2), "{body:?}");
        }
    }

    #[test]
    fn an_error_node_holds_a_blank_row_as_its_nearest_other_ancestor_does() {
        let grammar = Grammar::builtin(Language::Bash);
        let wrap = |body: &str| format!("usage() {{\n  {body}\n}}\nmain() {{\n  usage\n}}\n");
        // The smallest node at row 2 is an ERROR in each: in a string the row is text, in a body
        // it is whitespace.
        let in_strings = [
            "x=\"a ${ b;}\n\nc\"",
            "echo \"${|REPLY=1;}\n\ntext\"",
            "x=\"a ${|b;}\n\nc\"",
            "x=\"a ${x@}\n\nc\"",
        ];
        for (body, value) in in_strings
            .iter()
            .map(|body| (*body, true))
            .chain([("( a b\n\n c ]]", false), ("if then\n\n fi fi", false)])
        {
            let source = wrap(body);
            let tree = parse_partial(Language::Bash, &source).unwrap();
            let file = File::new(&grammar, &source, &tree);
            let at = file.line_starts[2];
            assert!(
                tree.root_node()
                    .descendant_for_byte_range(at, at)
                    .is_some_and(|node| node.is_error()),
                "{body:?}"
            );
            assert_eq!(file.holds_code(2), value, "{body:?}");
        }
        // A token that the grammar puts in an error counts as text like any token.
        let source = wrap("${|\n\necho a; }");
        let tree = parse_partial(Language::Bash, &source).unwrap();
        assert!(File::new(&grammar, &source, &tree).holds_code(2));
        let main = [("main".to_owned(), "usage".to_owned())];
        for body in in_strings {
            let found = report(Language::Bash, &wrap(body), &[Change::Rows(2..3)]);
            assert_eq!(referenced(&found), main, "{body:?}");
        }
    }

    #[test]
    fn a_blank_line_in_a_nix_interpolation_is_no_code_but_one_in_its_string_is() {
        // Row 1 (or 3) is blank; `bb` uses `aa`, so it is a reference only when the row is code.
        let refs = |value: &str, row: usize| {
            let source = format!("let aa = x: {value}; bb = aa \"x\"; in bb\n");
            let found = report(Language::Nix, &source, &[Change::Rows(row..row + 1)]);
            referenced(&found)
        };
        let bb = [("bb".to_owned(), "aa".to_owned())];
        // Whitespace of the expression in an interpolation is not text of the string.
        assert_eq!(refs("\"${(\n\nx\n)}\"", 1), []);
        assert_eq!(refs("''a\n\n${(\n\nx)}''", 3), []);
        // The string's own blank rows, and those of a string inside the interpolation, are text.
        assert_eq!(refs("\"a\n\nb\"", 1), bb);
        assert_eq!(refs("''a\n\n${(\n\nx)}''", 1), bb);
        assert_eq!(refs("\"${\"a\n\nb\"}\"", 1), bb);
    }

    #[test]
    fn a_unit_range_starts_after_a_node_that_only_ends_on_its_first_row() {
        // Issue #25: the comment ends on the attribute's row, so `foo`'s user starts after it and
        // overlaps no selected unit.
        let source = "/*! doc\n */ #[inline]\nfn user() { foo(); }\nfn foo() -> u8 { 1 }\n";
        let found = report(
            Language::Rust,
            source,
            &[Change::Rows(0..1), Change::Rows(3..4)],
        );
        assert_eq!(
            referenced(&found),
            [("user".to_owned(), "foo".to_owned())],
            "{found:?}"
        );
        assert_eq!(
            named(&found, "foo").get("omitted_reference_units").as_u64(),
            Some(0)
        );
        let user = named(&found, "user");
        assert_eq!(
            user.get("text").as_str(),
            Some("#[inline]\nfn user() { foo(); }")
        );
        assert_eq!(
            user.get("range").get("bytes").as_arr()[0].as_u64(),
            Some(12)
        );
        // An attribute that starts after code and ends on that row stays out too.
        let source = "fn g() {} #[cfg(\n    xx\n)] #[b]\nfn ff() { 1; }\n";
        let found = report(Language::Rust, source, &[Change::Rows(3..4)]);
        assert_eq!(
            named(&found, "ff").get("text").as_str(),
            Some("#[b]\nfn ff() { 1; }"),
            "{found:?}"
        );
        // A comment inside such an attribute, at the row's start or before its tail.
        for source in [
            "fn g() {} #[cfg(\n    all()\n/* c */)] #[b]\nfn ff() { 1; }\n",
            "fn g() {} #[cfg(\n    /* c\n */ all())] #[b]\nfn ff() { 1; }\n",
        ] {
            let found = report(Language::Rust, source, &[Change::Rows(3..4)]);
            assert_eq!(
                named(&found, "ff").get("text").as_str(),
                Some("#[b]\nfn ff() { 1; }"),
                "{source:?}"
            );
        }
        // A comment that opens the row is still in the range.
        let source = "/* c */ #[inline]\nfn ff() { 1; }\n";
        let found = report(Language::Rust, source, &[Change::Rows(1..2)]);
        assert_eq!(
            named(&found, "ff").get("text").as_str(),
            Some("/* c */ #[inline]\nfn ff() { 1; }"),
            "{found:?}"
        );
    }

    /// Each reference's (name, referenced name), in report order.
    fn referenced(found: &Json) -> Vec<(String, String)> {
        found
            .as_arr()
            .iter()
            .filter_map(|unit| {
                Some((
                    unit.get("name").as_str()?.to_owned(),
                    unit.get("referenced_name").as_str()?.to_owned(),
                ))
            })
            .collect()
    }

    #[test]
    fn a_go_grouped_declaration_searches_every_name_it_declares() {
        // Issue #24: a changed group looks for the users of every spec, not only the first's.
        let pair = |user: &str, name: &str| (user.to_owned(), name.to_owned());
        let source = "package p\n\ntype (\n\tAa struct{ X int }\n\tBb = int\n)\n\
                      func ua() Aa { return Aa{} }\nfunc ub() Bb { return 0 }\n";
        let found = report(Language::Go, source, &[Change::Rows(2..3)]);
        assert_eq!(
            named(&found, "Aa").get("kind").as_str(),
            Some("type_declaration")
        );
        assert_eq!(referenced(&found), [pair("ua", "Aa"), pair("ub", "Bb")]);
        // A var group wraps its specs in a list, and one spec can declare several names.
        let source = "package p\n\nvar (\n\tVa int\n\tVb, Vc = 1, 2\n)\n\
                      func ua() int { return Va }\nfunc uc() int { return Vc }\n";
        let found = report(Language::Go, source, &[Change::Rows(2..3)]);
        assert_eq!(referenced(&found), [pair("ua", "Va"), pair("uc", "Vc")]);
        // One changed spec still searches only its own names.
        let found = report(Language::Go, source, &[Change::Rows(4..5)]);
        assert_eq!(referenced(&found), [pair("uc", "Vc")]);
        // Each name keeps its own cap: the 21st user of `Ca` is counted, `Cb`'s one user shown.
        let mut source = String::from("package p\n\nconst (\n\tCa = 1\n\tCb = 2\n)\n");
        for user in 0..=MAX_REFERENCES {
            source.push_str(&format!("func u{user}() int {{ return Ca }}\n"));
        }
        source.push_str("func ub() int { return Cb }\n");
        let found = report(Language::Go, &source, &[Change::Rows(2..3)]);
        let rows = reference_rows(&found);
        assert_eq!(rows.len(), 2 + MAX_REFERENCES, "{rows:?}");
        assert_eq!(rows[0].2, 1, "{rows:?}");
        assert_eq!(referenced(&found).last(), Some(&pair("ub", "Cb")));
    }

    #[test]
    fn a_changed_group_searches_only_the_specs_it_changed() {
        let pair = |user: &str, name: &str| (user.to_owned(), name.to_owned());
        // A deleted line between two specs names those two, not the whole group.
        let source = "package p\n\nconst (\n\tCa = 1\n\tCb = 2\n\tCc = 3\n)\n\
                      func ua() int { return Ca }\nfunc ub() int { return Cb }\n\
                      func uc() int { return Cc }\n";
        let found = report(Language::Go, source, &[Change::Gap(5)]);
        assert_eq!(
            named(&found, "Ca").get("kind").as_str(),
            Some("const_declaration")
        );
        assert_eq!(referenced(&found), [pair("ub", "Cb"), pair("uc", "Cc")]);
        // An import spec is no unit, so its line selects the group: only its own name is searched.
        let source = "package p\n\nimport (\n\t\"fmt\"\n\t\"os\"\n\tstr \"strings\"\n)\n\
                      func ua() { str.ToUpper(\"\"); fmt.Println(); os.Exit(0) }\n";
        let found = report(Language::Go, source, &[Change::Rows(4..5)]);
        assert_eq!(referenced(&found), [], "{found:?}");
        let found = report(Language::Go, source, &[Change::Rows(5..6)]);
        assert_eq!(referenced(&found), [pair("ua", "str")]);
        // The `import (` line itself changes the whole group.
        let found = report(Language::Go, source, &[Change::Rows(2..3)]);
        assert_eq!(referenced(&found), [pair("ua", "str")]);
    }

    #[test]
    fn a_name_inherited_through_an_aliased_child_is_found() {
        // Lua's assignment_statement inherits its name field from an aliased variable_list.
        // `local ee` without a value keeps its name in an aliased list too.
        let source = "aa = 1\nM.setup = function() end\nlocal ee\n\
                      function ua() return aa end\nfunction ub() return M.setup() end\n";
        let found = report(Language::Lua, source, &[Change::Rows(0..1)]);
        assert_eq!(
            referenced(&found),
            [("ua".to_owned(), "aa".to_owned())],
            "{found:?}"
        );
        let name = |row| {
            report(Language::Lua, source, &[Change::Rows(row..row + 1)]).as_arr()[0]
                .get("name")
                .as_str()
                .map(str::to_owned)
        };
        assert_eq!(name(1).as_deref(), Some("M.setup"));
        assert_eq!(name(2).as_deref(), Some("ee"));
    }
}
