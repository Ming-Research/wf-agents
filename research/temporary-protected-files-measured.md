# Protected-file questions about temporary workflows

Measured on 2026-12-22 on the engine's records. It asks how many of the engine's questions about protected files
(`protected_files`) are of temporary workflows only, and which way of knowing such a file would cover them.

## What was read

Each version of the question that asked, from the `*_questions` blocks in `contents`, up to 60,000 bytes (12 larger
records of any question were left out). A file is one `diff --git a/` line. A temporary workflow is a file under
`.github/workflows/` whose name starts with `tmp`, as Whitefoot names them. Answers and their authors are from
`answers` and `acted`; cost is from `spent`.

## What it showed

- Whitefoot: 324 versions, of 2026-11-25 to 2026-12-22 (the dates the works were added). 72 (22%) were of temporary
  workflows only, in 39 works. 33 more held one beside other files. No other project had one named so.
- Of the 72, 38 were answered: 34 by the architect (18 and 16 split between "let it merge" and "take it back" over all
  38), 1 by the owner, 3 with no author recorded. 34 were not answered.
- The architect's 34 answers were in 20 runs that cost 4.54 USD together; their share by the number of things each run
  did is 3.28 USD, about 0.10 USD an answer.
- Knowing a temporary workflow by its content (every file new, each naming `wf-try/`) covers 59 of the 72. Of the other
  13, 10 are workflows with another trigger (`push` on the work's branch, a bare `push`, a `paths` filter,
  `workflow_dispatch`) and 3 are a workflow with a companion file. The name covers all 72.

## Limits

The content rule was tried as a text match, not by reading each workflow's triggers as YAML. The counts are of
question versions, not of rounds sent back for a missing reason, which were not counted.
