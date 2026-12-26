# Writing rotter documents in ASD-STE100 Simplified Technical English

The Markdown documents of rotter are in English. Each document follows the rules on this page,
which are a working summary of ASD-STE100 (Simplified Technical English), not the specification
itself. `CLAUDE.md` and `SKILL.md` are instructions for agents: they are in English, but these
rules do not apply to them.

The tests in `tests/docs.rs` check the rules that a program can measure (see "What the tests
check" below). A reviewer checks the other rules.

## Words

- Use simple, common words, each with one meaning. Use the same name for the same thing every
  time (see the term list below).
- Use American English spelling in prose (color, analyze). Identifiers keep their spelling.
- Technical names and technical verbs are allowed. Examples of technical names: repository,
  commit, hook, parser, grammar, unit, comment, hunk, byte range, exit status, timeout, symbolic
  link, cache, snapshot. Examples of technical verbs: parse, compile, install, run, print, fetch,
  clone, merge, rename, delete, pin, skip, quote, escape, truncate, match, sort, load, hash.
- Do not use `should`, `may`, `might`, `would`, `could` or `shall`. Use `must` for an obligation,
  `can` for an ability or a possibility, and `will` for the future.
- Do not use contractions. Write `do not`, `cannot` and `it is`.
- Replace these words:

| Do not write | Write |
| --- | --- |
| ensure, verify, confirm, check that | make sure that |
| perform, carry out, conduct | do |
| utilize, make use of | use |
| begin, commence, initiate | start |
| terminate, cease | stop |
| obtain, acquire, retrieve | get |
| display, indicate, present | show |
| provide, supply (information) | give |
| allow, permit, enable | let, or "X can ..." |
| require, need (verb) | "X is necessary", or `must` |
| modify, alter | change |
| create, generate, produce | make (but "create a file" is acceptable) |
| locate | find |
| retain, maintain | keep |
| attempt | try |
| prior to | before |
| subsequent to, following | after |
| in order to | to |
| due to, owing to | because of |
| whether | if |
| however | but |
| via | through, with |
| upon | when, on |
| within | in |
| as well as | and |
| e.g. / i.e. / etc. | for example / that is / (list the items) |
| refuse, reject | "does not accept", "stops with an error", "does not do X" |

## Verbs

- Use only these verb forms:
  - the infinitive and the imperative
  - the simple present and the simple past
  - the simple future with `will`
  - the past participle as an adjective ("the installed hook")
- Do not use `-ing` verb forms. For example, `when running` becomes "when rotter runs", and
  `by parsing` becomes "rotter parses ... and". An `-ing` word that is part of a technical name is
  acceptable (warning, setting, string).
- Do not use perfect tenses. For example, `has changed` becomes "changed".
- Use the active voice, and say who does the action: "rotter skips the file", not `the file is
  skipped`. Use the passive voice only when nobody can say who does the action.

## Sentences and paragraphs

- A sentence that tells the reader to do something (a procedure) has 20 words or fewer. Use the
  imperative, and give one instruction in each sentence. Put the condition first: "If the file
  is missing, run `rotter parser install`."
- A sentence that describes something has 25 words or fewer, and it has one topic.
- A code span, a number or a path counts as one word. Text in parentheses counts as a sentence
  of its own. A sentence ends at `.`, `?` or `!` before white space, or at the end of its block.
  A quotation that ends with one of these marks also ends the sentence.
- A paragraph has 6 sentences or fewer, and it has one topic.
- Do not use semicolons. Use two sentences or a vertical list.
- Use a vertical list when a sentence has three or more parallel items or conditions.
- Keep the articles (`the`, `a`) and `that`. Do not remove words to make a sentence shorter.
- A noun cluster has three words or fewer. Break a longer one with `of`, `for` or a hyphen.
- A verbatim quotation of another text keeps its own words. Put it in straight double quotes.

## The product name

Write `Rotter` at the start of a sentence or a heading, and `rotter` everywhere else, as
`skills/rotter-comment-review/SKILL.md` does. Code, commands and paths keep `rotter`.

## Terms

[terms.md](terms.md) defines the terms of the Contracts. Use exactly these terms:

- unit, comment, host, snapshot, cache, owner
- extraction (noun), extract (verb)
- change, changed name
- the analyzed repository
- configuration file
- external language, external grammar, built-in
- turn on (a language or a grammar: "the configuration file turns on a grammar")
- exit status
- timeout (noun), time out (verb), time limit, limit
- continuation
- "does not block" or "lets the host stop", and "block" or "ask for a review"
- trust check, writable by other users
- temporary file, temporary directory
- pin, skip
- working tree (git), working directory (a process)
- incomplete
- note (information for the user), prompt (text for an agent)

## What the tests check

`markdown_documents_contain_no_chinese` finds Chinese, Japanese and Korean text in each Markdown
file. `markdown_documents_keep_the_ste_rules` reads the prose of each Markdown file except
`CLAUDE.md` and `SKILL.md`: the paragraphs, list items, quotes, headings and table cells. Front
matter and fenced code (with ``` or ~~~) are not prose.

A code span and a quotation in straight double quotes count as one word, and the rules do not
apply in them. A link counts as its text, and its target does not count. A URL in the text
counts as one word.

The test counts text in parentheses as a sentence of its own. It reports these breaks:

- a sentence of more than 25 words
- a paragraph of more than 6 sentences
- a semicolon
- a contraction (see below)
- a perfect tense (see below)
- front matter or fenced code without an end, because the test cannot read the prose after it
- an odd number of straight double quotes in one paragraph

A contraction is one of these forms, with the apostrophe `'` or `’`:

- `n't`, `'ll`, `'re`, `'ve`, `'d` or `'m` after a word
- `'s` after `it`, `that`, `there`, `what`, `let`, `he`, `she`, `who`, `here` or `where`

The test does not find `'s` after another word, because it can be a possessive.

A perfect tense is `has`, `have` or `had`, then one of these:

- `been`
- a word that ends in `ed`, but not a noun (`need`, `speed`, `seed`, `feed`, `breed`) or one of
  these adjectives: `related`, `unrelated`, `untracked`, `unstaged`
- an irregular participle from a fixed list, such as `written` or `become`

These words can stand between them: `not`, `never`, `already`, `just`, `also`, `now`, `only` and
an adverb in `-ly`. Examples are `has changed`, `has not changed` and `have quickly written`. The
list has no `read`, because `has read access` is correct. A form that the test does not find needs
a reviewer.

To run the tests, use `cargo test --test docs`.
