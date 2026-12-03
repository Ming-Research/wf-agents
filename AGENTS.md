# Working on wf-agents

- [flow/agents/tree_rules.md](flow/agents/tree_rules.md) says how the design tree is read and changed, and what to read
  before designing or changing code. [design/constitution.md](design/constitution.md) decides between designs.
- `docs/` holds designs read as a whole, built or still ahead of the code, and guides such as how wf-agents is tested.
  Read the one of the part your work changes. Where a document describes what is built and differs from the code or the
  design tree, the code and the tree hold, and the work that finds it puts the document right.
- Everything in the repository is written in plain English, as an engineer would write it: short sentences, common
  words, and say who does what.
- Keep keys, credentials, personal paths and machine-local settings out of the repository, its commits and its PR
  descriptions.
- Writing code: a start of an outside program costs milliseconds. Where a change starts one more, say why it must and
  why no cheaper way does; a review challenges that from the opposite side.
- Before a check, run `rustfmt` on each Rust file you changed or added, naming each file: CI checks the format first.
- A fault of the owner's page is seen in a real browser, not in a simulated page (`docs/testing.md`, item 8).
