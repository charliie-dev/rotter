---
id: hook-request-limits-the-edit
tests:
  - the_review_request_limits_the_edit_and_has_no_repository_text
behaviors: [hook-block]
covers:
  - src/integration.rs::request
---

# The review request of the hook limits what the agent can edit, and it contains no text of the repository.

## Contract

- The request tells the agent to remove only the unnecessary comments that the agent added or
  changed in this task. It tells the agent to edit nothing else if the user did not ask for it.
- The request has these parts: a fixed text, the number of units, the cwd, the state of the report
  (`complete`), and the path of the binary.
- The request has no comment, no code, no name of a unit and no file name of the report.

## Why

- The report of the hook also has the changes of the user that are not committed. Without the limit,
  the agent can delete comments that the user wrote.
- A comment can contain an order for the agent. The request goes directly into the conversation, so
  it must not carry such a text.
