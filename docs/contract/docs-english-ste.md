---
id: docs-english-ste
tests:
  - markdown_documents_contain_no_chinese
  - markdown_documents_keep_the_ste_rules
  - the_ste_check_finds_each_rule_break
  - a_document_that_is_not_utf8_is_an_error_with_its_path
covers:
  - "*.md"
  - tests/docs.rs
---

# Each Markdown document of rotter is in English, and each document for readers keeps the measurable rules of ASD-STE100 in `docs/ste.md`.

## Contract

- No Markdown file in the tree has Chinese, Japanese or Korean text. The test reads each file
  outside `target/` and outside hidden directories, and it finds `README.md`.
- If a Markdown file is not UTF-8, the test cannot read the documents. The error starts with the
  path of that file.
- Each Markdown file other than `CLAUDE.md` and `SKILL.md` keeps these rules of `docs/ste.md` in
  its prose:
  - A sentence has 25 words or fewer.
  - A paragraph has 6 sentences or fewer.
  - The prose has no semicolon.
  - The prose has no contraction in the forms that `docs/ste.md` lists, with `'` or `’`.
  - The prose has no perfect tense in the forms that `docs/ste.md` lists. They are `has`, `have` or
    `had` with `been`, a word in `-ed` or a listed irregular participle. Some adverbs can stand
    between them.
- The prose is the paragraphs, list items, quotes, headings and table cells. Front matter and
  fenced code (with ``` or ~~~) are not prose. A code span or a quotation in straight double quotes
  counts as one word, and the rules do not apply in it. Text in parentheses counts as a sentence of
  its own.
- The check also reports front matter or fenced code without an end, and an odd number of straight
  double quotes in one paragraph.
- The check finds a break of each of these rules in a sample. It finds no break in a code span, a
  quotation, a link target or a URL, even if it has a `;`.

## Why

- The owner asked for documents in English that follow ASD-STE100, and for this rule to be a
  Contract of its own. This includes the Contracts.
- ASD-STE100 makes a text easier to read for a reader whose first language is not English, and
  easier to translate by a machine.
- A program can count words, sentences and some forms. It cannot judge the other rules of
  `docs/ste.md`.
- `CLAUDE.md` and `SKILL.md` are instructions for agents. They are in English, but they follow
  the style that their agent reads best, not STE.
- A quotation of another text keeps its own words, because a changed quotation is a false
  quotation.
- After front matter, fenced code or a quotation without an end, the check cannot see which text is
  prose. An even number of lone quotes in one paragraph looks like quotations.
- The walk does not ask git, because cargo-mutants runs the tests in a copy of the tree without
  `.git`.
- The `docs` job in CI runs these tests when a Markdown file changes. `mise run verify-full` runs
  them locally.

## Not guarded

Only a reviewer finds a break of these rules:

- The other rules of `docs/ste.md` also apply to these documents. Examples are the word list, the
  active voice, the `-ing` forms and the terms.
- The prose has no contraction and no perfect tense in a form that the check does not find.
- No paragraph has a lone straight double quote. The check finds only an odd number of them.
