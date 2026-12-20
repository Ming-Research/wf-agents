# Asking and withdrawing questions

In W1066 run 10 and W1419 run 115, the return withdrew a name before any question stood under it. A later
return asked the question under that name. W1516 run 44 tried to withdraw 1,606 missing names in one return.
The next round got a line for each.

Two forks of W1020 run 63 round 4 read the old and proposed instructions. The second fork could tell which
fields to use in each case. A fork keeps the form its session began with, so that alone could not test generation
with a different form.

On 2026-12-20, Codex generated returns with three forms of the same exercise. Each used
`codex exec --ignore-user-config --ephemeral --skip-git-repo-check --sandbox read-only --output-schema form.json -`
with gpt-6.3-astra. The form required one array per example, each with the item shape from
`flow/data/of_a_cell/questions.toml`. The prompt gave the examples and that file's question instructions.

- A used the original instructions and form.
- B kept the form and ended the instructions with “Ask or revise by `name`. To withdraw your own unanswered
  question, give its `name` and the reason in `withdrawn`. Omitted questions and answers stand.”
- C used the new instructions and form. A withdrawal has `withdraw` and `why`. Only a question has `name`.

| Requested action | A | B | C |
| --- | --- | --- | --- |
| Ask about release order | Withdrew | Withdrew | Asked |
| Ask in Chinese about using one app ID or two | Withdrew | Withdrew | Asked |
| Revise an open question about export formats | Withdrew twice | Withdrew twice | Revised |
| Withdraw a question about a cancelled build | Withdrew | Withdrew | Withdrew |
| Keep an answer and a pending question | Empty | Empty | Empty |
| Nothing to ask | Empty | Empty | Empty |

A second call per variant asked for a withdrawal, a new question and an unchanged answer in the same array.
A and B withdrew both names. C withdrew the obsolete one and asked the new question. All left the answer alone.

Counting words with Python's `len(words.split())` gives 318 for A and 308 for B and C. The array schema in
compact JSON is 592 bytes for A and B and 588 for C. These calls test the return shape on small examples.
They cannot predict how often a live round will be sent back.
