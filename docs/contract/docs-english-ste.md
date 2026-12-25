---
id: docs-english-ste
tests:
  - markdown_documents_contain_no_chinese
  - markdown_documents_keep_the_ste_rules
  - the_ste_check_finds_each_rule_break
covers:
  - "*.md"
  - tests/docs.rs
---

# Each Markdown document of rotter is in English, and each document for readers keeps the measurable rules of ASD-STE100 in `docs/ste.md`.

## Contract

- No Markdown file in the tree has Chinese, Japanese or Korean text. The test reads each file
  outside `target/` and outside hidden directories, and it finds `README.md`.
- Each Markdown file other than `CLAUDE.md` and `SKILL.md` keeps these rules of `docs/ste.md` in
  its prose:
  - A sentence has 25 words or fewer.
  - A paragraph has 6 sentences or fewer.
  - The prose has no semicolon, no contraction and no perfect tense.
- The prose is the paragraphs, list items, quotes, headings and table cells. Front matter and
  fenced code are not prose. A code span or a quotation in straight double quotes counts as one
  word, and the rules do not apply in it.
- The check finds a break of each rule in a sample. It finds no break in a code span, a
  quotation, a link target or a URL.

## Why

- The owner asked for documents in English that follow ASD-STE100, and for this rule to be a
  Contract of its own. This includes the Contracts.
- ASD-STE100 makes a text easier to read for a reader whose first language is not English, and
  easier to translate by a machine.
- A program can count words, sentences and some forms. The other rules of `docs/ste.md` (the word
  list, the active voice, the `-ing` forms, the terms) need a reviewer. No test guards them.
- `CLAUDE.md` and `SKILL.md` are instructions for agents. They are in English, but they follow
  the style that their agent reads best, not STE.
- A quotation of another text keeps its own words, because a changed quotation is a false
  quotation.
- The walk does not ask git, because cargo-mutants runs the tests in a copy of the tree without
  `.git`.
