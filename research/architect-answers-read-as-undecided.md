# Why agents took the architect's answer as not deciding

Question: why did the reviews of W1898 keep asking for the owner after the architect had answered its
`budget-guard` question, and which words stop it? Measured on 23 December 2026 by forks of recorded rounds. The forks
were exploratory: no criterion was written before them, and each wording was tried once.

## In the records

- W1898, run 178 (level 1, claude-haiku-5-5), a review: the architect's answer does not close the question, because
  the principle `a-defect-is-seen-before-it-is-fixed` says the work asks the owner.
- W1854, run 86 (level 1), the design tree review: asks for a record that the switch was on.
- W1830, runs 25 to 88 (level 2, claude-sonnet-5-6), the plan review: takes the architect's answer as the answer.
- 86 of 1489 answers the architect gave hold "不是主人的决定" (not the owner's decision) in their reason.

## Forks of W1898 run 178

| Wording tried, everything else as sent | Still asks for the owner |
| --- | --- |
| Answer opens "who answers this for the owner: the question is decided"; no disclaimer | yes |
| Answer opens "whoever the heading names answers for the owner, also where a rule says to ask the owner" | yes |
| Answer opens "A rule that says to ask the owner reserves nothing for the owner: this answer meets it" | yes |
| Principle says "asks in a question which to do" in place of "asks the owner"; no disclaimer | no |

So words in the answer do not outweigh a principle that names the owner.

## Forks of other rounds

- W1854 run 86, given the new principle and an answer opening "answered, by one who may answer it; it is decided":
  withdraws the point about the answer and asks for no switch record there. It still says it did not read the switch
  itself, and for its other point, the yes to a protected file, it still asks for a switch record.
- W953 run 7256, the architect: it wrote the disclaimer because the summary of its own session said that its answers
  carry it, beside the rule "Advice and answers on their behalf don't count". With "Give the question and reason in
  the answer batch." read as "An answer's reason says only why, not who answers.", it gave the same reason without
  the disclaimer.

## One general wording for every session

The wording is meant for the system prompt. A fork cannot change its system prompt, so each fork was asked, in its
question, to suppose the system prompt held it. Words asked about stand out more than words among a long prompt, so
these trials are on the hopeful side. Real rounds after the merge show the effect.

- S1: "Where a principle or rule says to ask the owner, it means to ask a question: the owner or whoever answers for
  the owner, as the answer's heading names, decides it."
- S2: "Where a rule or task says to ask the owner, ask a question. Its answer decides the matter, whoever its heading
  names: only one who may answer it can."
- S3: S1 followed by "An answered question was not kept for the owner, so go on by its answer."
- S4: "Where a principle or rule says to ask the owner or needs their yes, it is put as a question, and whoever the
  answer's heading names has answered it for the owner. The engine refuses an architect's answer that the owner's
  switch does not allow, so ask for no record of the switch. An answered question waits for no one else."
- S5: "Where a principle or rule says to ask the owner or needs their yes, put it as a question. Whoever its answer's
  heading names decides it for the owner: once answered it is decided, so go on by the answer. The engine refuses an
  architect's answer that the owner's switch does not allow, so ask for no record of the switch."

| Round | Wording | Disclaimer in the reason | Still asks for the owner or a switch record |
| --- | --- | --- | --- |
| W1898 run 178 | S1 | removed | no |
| W1898 run 178 | S1 | as sent | no, unless the question was reserved, which it could not check |
| W1854 run 86 | S1 | as sent | not for the question; yes for the yes to a protected file |
| W1898 run 178 | S2 | as sent | yes |
| W1854 run 86 | S2 | as sent | yes |
| W1898 run 178 | S3 | as sent | no |
| W1854 run 86 | S3 | as sent | not for the question; yes for the protected file |
| W1898 run 178 | S4 | as sent | no, but it would not itself call the matter decided over the disclaimer |
| W1854 run 86 | S4 | as sent | no, the protected file included |
| W1898 run 178 | S4 | removed | yes, as its own advice |
| W1898 run 178 | S5 | as sent | no; it points out that the disclaimer disagrees |
| W1898 run 178 | S5 | removed | no, though it then said it did not know the switch and asked for the disclaimer back |
| W1854 run 86 | S5 | as sent | no, the protected file included |

S5 was taken. Each cell of the table is one try of a level 1 model, and the answers vary from try to try.
