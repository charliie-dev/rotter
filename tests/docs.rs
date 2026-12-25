//! The Markdown documents of rotter are in English, and all but the instructions for agents keep
//! the measurable rules of ASD-STE100 in `docs/ste.md` (Contract `docs-english-ste`).

use std::fs;
use std::path::{Path, PathBuf};

const MAX_WORDS: usize = 25;
const MAX_SENTENCES: usize = 6;
/// Past participles without `-ed` that make a perfect tense after `has`, `have` or `had`.
const IRREGULAR: &[&str] = &[
    "known",
    "written",
    "shown",
    "given",
    "made",
    "done",
    "found",
    "kept",
    "read",
    "run",
    "set",
    "put",
    "sent",
    "taken",
    "held",
    "left",
    "built",
    "bound",
    "chosen",
    "seen",
    "told",
    "lost",
    "cut",
    "hidden",
    "drawn",
    "thrown",
    "broken",
    "spoken",
    "gotten",
    "forbidden",
];
/// Instructions for agents: they are in English, but their style follows the agent, not STE.
const NOT_STE: &[&str] = &["CLAUDE.md", "SKILL.md"];

/// A character of a Chinese, Japanese or Korean script, or full-width punctuation.
fn is_cjk(c: char) -> bool {
    matches!(
        c,
        '\u{3000}'..='\u{303F}'
            | '\u{3040}'..='\u{30FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{AC00}'..='\u{D7AF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{FF00}'..='\u{FFEF}'
    )
}

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The Markdown files under `dir`, outside `target/` and hidden directories. The walk does not
/// ask git: cargo-mutants runs the tests in a copy of the tree without `.git`.
fn markdown_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            if name != "target" && !name.starts_with('.') {
                markdown_files(&entry.path(), found);
            }
        } else if kind.is_file() && name.ends_with(".md") {
            found.push(entry.path());
        }
    }
}

fn documents() -> Vec<PathBuf> {
    let mut files = Vec::new();
    markdown_files(root(), &mut files);
    files.sort();
    assert!(
        files.iter().any(|file| file.ends_with("README.md")),
        "the walk found no README.md under {}",
        root().display()
    );
    files
}

fn flush(found: &mut Vec<(usize, String)>, block: &mut Vec<&str>, start: usize) {
    if !block.is_empty() {
        found.push((start, block.join(" ")));
        block.clear();
    }
}

/// The text after a list marker (`-`, `*`, `+` or a number and `.`), or also after `>` if
/// `quote`, when white space follows the marker.
fn after_marker(line: &str, quote: bool) -> Option<&str> {
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = match line[digits..].strip_prefix('.') {
        Some(rest) if digits > 0 => rest,
        _ if quote => line.strip_prefix(['-', '*', '+', '>'])?,
        _ => line.strip_prefix(['-', '*', '+'])?,
    };
    let text = rest.trim_start();
    (text.len() < rest.len()).then_some(text)
}

/// The prose of a Markdown text, with the line where each part starts: each paragraph, list item,
/// quote line, heading and table cell. Front matter and fenced code are not prose.
fn prose(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut block: Vec<&str> = Vec::new();
    let mut start = 0;
    let (mut in_front, mut in_code) = (false, false);
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        let line = line.trim();
        if number == 1 && line == "---" {
            in_front = true;
        } else if in_front {
            in_front = line != "---";
        } else if line.starts_with("```") {
            in_code = !in_code;
            flush(&mut found, &mut block, start);
        } else if !in_code {
            if line.is_empty()
                || line.starts_with(['#', '|', '>'])
                || after_marker(line, false).is_some()
            {
                flush(&mut found, &mut block, start);
            }
            let rule = |c: char| c.is_whitespace() || matches!(c, ':' | '|' | '-');
            if line.is_empty() || line.chars().all(rule) {
                continue;
            }
            if line.starts_with('|') {
                let cells = line.trim_matches('|').split('|').map(str::trim);
                found.extend(
                    cells
                        .filter(|cell| !cell.is_empty())
                        .map(|cell| (number, cell.into())),
                );
            } else if line.starts_with('#') {
                found.push((number, line.trim_start_matches(['#', ' ']).into()));
            } else {
                if block.is_empty() {
                    start = number;
                }
                block.push(after_marker(line, true).unwrap_or(line));
            }
        }
    }
    flush(&mut found, &mut block, start);
    found
}

/// `text` with each span from `open` to the next `close` replaced by what `with` gives for the
/// text between them. An `open` without a `close` after it stays.
fn replace_spans(text: &str, open: &str, close: &str, with: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(open) {
        let inner = &rest[at + open.len()..];
        let Some(end) = inner.find(close) else { break };
        out.push_str(&rest[..at]);
        out.push_str(&with(&inner[..end]));
        rest = &inner[end + close.len()..];
    }
    out.push_str(rest);
    out
}

/// The words of a prose block: a code span becomes `CODE`, a quotation in `"` becomes `QUOTE`, a
/// link its text, a URL `URL`, and the emphasis marks `*` and `_` go away. A quotation of another
/// text keeps its own words, so the rules do not apply in it.
fn plain(block: &str) -> String {
    let text = replace_spans(block, "`", "`", |_| " CODE ".into());
    let text = replace_spans(&text, "\"", "\"", |_| " QUOTE ".into());
    let mut linked = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find('[') {
        let after = &rest[at + 1..];
        let link = after.find(']').and_then(|close| {
            let target = after[close + 1..].strip_prefix('(')?;
            Some((close, close + 3 + target.find(')')?))
        });
        if let Some((close, end)) = link {
            linked.push_str(&rest[..at]);
            linked.push_str(&after[..close]);
            rest = &after[end..];
        } else {
            linked.push_str(&rest[..=at]);
            rest = after;
        }
    }
    linked.push_str(rest);
    let mut out = String::new();
    let mut rest = linked.as_str();
    while let Some(at) = rest.find("http") {
        let scheme = &rest[at + 4..];
        let url = scheme
            .strip_prefix('s')
            .unwrap_or(scheme)
            .strip_prefix("://");
        match url.filter(|url| url.starts_with(|c: char| !c.is_whitespace())) {
            Some(url) => {
                out.push_str(&rest[..at]);
                out.push_str(" URL ");
                rest = &url[url.find(char::is_whitespace).unwrap_or(url.len())..];
            }
            None => {
                out.push_str(&rest[..at + 4]);
                rest = scheme;
            }
        }
    }
    out.push_str(rest);
    out.replace(['*', '_'], "")
}

/// `text` split at each `(…)`, with the text in the parentheses as a part of its own, as
/// `docs/ste.md` counts it. Empty parts go.
fn parenthesized(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('(') {
        let Some(close) = rest[open + 1..].find(')') else {
            break;
        };
        parts.push(&rest[..open]);
        parts.push(&rest[open + 1..open + 1 + close]);
        rest = &rest[open + 1 + close + 1..];
    }
    parts.push(rest);
    parts
        .into_iter()
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect()
}

/// The sentences of a plain block. A sentence ends at `.`, `?` or `!` before white space, at `;`
/// before white space, and at a `:` that ends the block.
fn sentences(block: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut from = 0;
    let mut previous = None;
    let mut chars = block.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let space_next = chars.peek().is_some_and(|&(_, next)| next.is_whitespace());
        let ends = (c.is_whitespace() && matches!(previous, Some('.' | '?' | '!')))
            || (c == ';' && space_next)
            || (c == ':' && block[at + 1..].trim().is_empty());
        previous = Some(c);
        if ends {
            parts.extend(parenthesized(&block[from..at]));
            while chars.peek().is_some_and(|&(_, next)| next.is_whitespace()) {
                chars.next();
            }
            from = chars.peek().map_or(block.len(), |&(next, _)| next);
        }
    }
    parts.extend(parenthesized(&block[from..]));
    parts
}

/// The words of a sentence. A code span, a number or a path is one word.
fn words(sentence: &str) -> usize {
    let mut count = 0;
    let mut in_word = false;
    for c in sentence.chars() {
        if in_word {
            in_word = c.is_ascii_alphanumeric() || "_'./<>=+-".contains(c);
        } else if c.is_ascii_alphanumeric() || c == '_' {
            in_word = true;
            count += 1;
        }
    }
    count
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `don't`, `it'll`, `they're`, `we've`, or `it's`, `that's`, `there's`, `what's` and `let's`.
fn has_contraction(sentence: &str) -> bool {
    let chars: Vec<char> = sentence.chars().map(|c| c.to_ascii_lowercase()).collect();
    let word_at = |at: Option<usize>| at.and_then(|at| chars.get(at)).is_some_and(|&c| is_word(c));
    let text_at = |from: usize, len: usize| chars.get(from..from + len).map(String::from_iter);
    chars
        .iter()
        .enumerate()
        .filter(|&(_, &c)| c == '\'')
        .any(|(at, _)| {
            let not = at >= 2 && chars[at - 1] == 'n' && chars.get(at + 1) == Some(&'t');
            let not = not && word_at(Some(at - 2)) && !word_at(Some(at + 2));
            let short = matches!(text_at(at + 1, 2).as_deref(), Some("ll" | "re" | "ve"));
            let short = short && word_at(at.checked_sub(1)) && !word_at(Some(at + 3));
            let is = chars.get(at + 1) == Some(&'s') && !word_at(Some(at + 2));
            let is = is
                && ["it", "that", "there", "what", "let"].iter().any(|name| {
                    let from = at.checked_sub(name.len());
                    from.is_some_and(|from| text_at(from, name.len()).as_deref() == Some(name))
                        && !word_at(from.and_then(|from| from.checked_sub(1)))
                });
            not || short || is
        })
}

/// `has`, `have` or `had`, then a past participle, with an adverb in `-ly` between them or not.
fn has_perfect_tense(sentence: &str) -> bool {
    let mut tokens = Vec::new();
    let mut start = None;
    for (at, c) in sentence.char_indices().chain([(sentence.len(), ' ')]) {
        match (start, is_word(c)) {
            (None, true) => start = Some(at),
            (Some(from), false) => {
                tokens.push((from, at));
                start = None;
            }
            _ => {}
        }
    }
    let word = |index: usize| {
        tokens
            .get(index)
            .map(|&(from, to)| sentence[from..to].to_ascii_lowercase())
    };
    let spaced = |index: usize| {
        let gap = &sentence[tokens[index].1..tokens[index + 1].0];
        !gap.is_empty() && gap.chars().all(char::is_whitespace)
    };
    let participle = |index: usize| {
        word(index).is_some_and(|word| {
            word == "been"
                || (word.len() >= 3 && word.ends_with("ed"))
                || IRREGULAR.contains(&&*word)
        })
    };
    (0..tokens.len().saturating_sub(1)).any(|index| {
        let auxiliary = matches!(word(index).as_deref(), Some("has" | "have" | "had"));
        let adverb = word(index + 1).is_some_and(|word| word.len() >= 3 && word.ends_with("ly"));
        auxiliary
            && spaced(index)
            && (participle(index + 1)
                || (adverb
                    && index + 2 < tokens.len()
                    && spaced(index + 1)
                    && participle(index + 2)))
    })
}

/// The rules of `docs/ste.md` that a prose block breaks.
fn ste_errors(block: &str) -> Vec<String> {
    let block = plain(block);
    let parts = sentences(&block);
    let mut errors = Vec::new();
    if parts.len() > MAX_SENTENCES {
        errors.push(format!("{} sentences in one paragraph", parts.len()));
    }
    if block.contains(';') {
        errors.push("a semicolon".into());
    }
    for sentence in parts {
        let count = words(sentence);
        if count > MAX_WORDS {
            errors.push(format!("{count} words: {sentence}"));
        }
        if has_contraction(sentence) {
            errors.push(format!("a contraction: {sentence}"));
        }
        if has_perfect_tense(sentence) {
            errors.push(format!("a perfect tense: {sentence}"));
        }
    }
    errors
}

#[test]
fn markdown_documents_contain_no_chinese() {
    let mut lines = Vec::new();
    for file in documents() {
        let text = fs::read_to_string(&file).unwrap();
        for (number, line) in text.lines().enumerate() {
            if line.chars().any(is_cjk) {
                let path = file.strip_prefix(root()).unwrap().display();
                lines.push(format!("{path}:{}: {line}", number + 1));
            }
        }
    }
    assert!(
        lines.is_empty(),
        "Markdown lines with CJK text:\n{}",
        lines.join("\n")
    );
}

#[test]
fn markdown_documents_keep_the_ste_rules() {
    let mut errors = Vec::new();
    for file in documents() {
        let name = file.file_name().unwrap().to_string_lossy();
        if NOT_STE.contains(&name.as_ref()) {
            continue;
        }
        let path = file.strip_prefix(root()).unwrap().display().to_string();
        for (number, block) in prose(&fs::read_to_string(&file).unwrap()) {
            // markdown_documents_contain_no_chinese reports this block.
            if block.chars().any(is_cjk) {
                continue;
            }
            let found = ste_errors(&block).into_iter();
            errors.extend(found.map(|error| format!("{path}:{number}: {error}")));
        }
    }
    assert!(
        errors.is_empty(),
        "prose that breaks the rules of docs/ste.md:\n{}",
        errors.join("\n")
    );
}

#[test]
fn the_ste_check_finds_each_rule_break() {
    let long = ["word"; 26].join(" ");
    for (text, error) in [
        ("One. Two. Three. Four. Five. Six. Seven.", "7 sentences"),
        ("Rotter reads the file; it prints it.", "a semicolon"),
        (long.as_str(), "26 words"),
        ("Rotter doesn't read it, and it's late.", "a contraction"),
        ("Rotter has quickly written the file.", "a perfect tense"),
        ("The hooks have changed.", "a perfect tense"),
    ] {
        let errors = ste_errors(text);
        assert!(
            errors.iter().any(|found| found.starts_with(error)),
            "{text:?}: {errors:?}"
        );
    }
    let kept = "Rotter reads `has been; don't` (one part), \"we've; had run\" and \
                [the link](https://x.y/has_been).";
    assert_eq!(ste_errors(kept), Vec::<String>::new());
    let text = "---\nid: x\n---\n# Title\n\nOne\ntwo.\n\n```\ncode; here\n```\n| a | b |\n| - | - |\n- item\n";
    let found: Vec<(usize, String)> = prose(text);
    let expected = [
        (4, "Title"),
        (6, "One two."),
        (12, "a"),
        (12, "b"),
        (14, "item"),
    ];
    assert_eq!(
        found,
        expected
            .map(|(line, text)| (line, text.to_owned()))
            .to_vec()
    );
}
