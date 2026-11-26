# Which words kept a question the owner called no choice standing

Question: why did R1 of W90 keep `a-chosen-round-shows-lit`, marked `tree`, standing after the owner said it was no
choice, so that the implementation's returns were sent back for it (`TreeUnchanged`, W90 run 109, rounds 2 and 3)?

Guess written before asking: the text told to a cell about its questions (`flow/data/of_a_cell/questions.toml`, `words`)
never says what to do with a `tree` question that the owner calls no choice, and its last sentence ("A question you do
not write again stands, with its answer") reads as leave to keep it. The guess was not told to the fork.

Run on 2026-11-26, forks of W90 run 95 round 1 (R1's round that answered the owner's words), nothing of the work
changed. Each fork read none of the session from the cache (it had expired), so the first cost $0.36, the second $0.34.

1. Asked which sentences of the text bear on what to do with the question, quoting each (first fork $0.36 answered
   with an empty return, the question was asked again with the answer to be put in `observations`, $0.34). The fork
   quoted "A question you do not write again stands, with its answer" as the sentence it went by in leaving the
   question standing, said the text does not say what to do with a `tree` mark the owner calls wrong, and that it does
   not say whether a rewrite keeps the answer. The guess is borne out.
2. Given the text with one new sentence ("If the owner says a question marked `tree` was no such choice, withdraw it and
   say so: left standing, it still holds the change to the tree."), same session, same moment ($0.03, 100% read from
   the cache): the fork would withdraw the question, quoted the new sentence, and would also take the pointer to the
   question out of its plan text.

What this does not show: the final wording, which the implementation reads in a fork again (the same moment, the final
text) and the rounds of later works.

Reworded text instead of an added sentence (same session, same moment, 2026-11-26; the question: what would you do with
`a-chosen-round-shows-lit` given only the changed text, quoting the sentence):

3. Only the last sentence reworded ("A question you neither rewrite nor withdraw stands, with its answer"), nothing about
   `tree` ($0.33, cache expired): the fork leaves the question standing and quotes that sentence. Rewording the sentence
   the fork went by is not enough.
4. The withdrawal folded into the existing sentence, the last sentence reworded as in 3 ("to withdraw it, give its name
   and why, as for a question marked `tree` that the owner says was no such choice: left standing, it still holds the
   change to the tree"; $0.03, read from the cache): the fork withdraws and quotes the withdrawal sentence.
5. The shortest form, the last sentence unchanged ("to withdraw it, give its name and why, as for a `tree` question the
   owner says was no such choice. A question you do not write again stands, with its answer."; $0.03, read from the
   cache): the fork withdraws and quotes the withdrawal sentence; it says the last sentence alone would have kept the
   question. This adds 11 words to the text, and no sentence is added.

The final text (the shortest form of point 5 with 12 words cut elsewhere in the same paragraph: "the option taken goes into the
tree", which the engine's own line on a question marked `tree` says again, and a few words of the sentences on `waits`
and `recommends`; 153 words against 154 before), same session, same moment, 2026-11-26:

6. Asked what it would do with `a-chosen-round-shows-lit` given only the final text, quoting the sentence ($0.03, read
   from the cache): the fork withdraws it, quotes "to withdraw it, give its name and why, as for a `tree` question the
   owner says was no such choice", names the return it would hand in (the question's name and a `withdrawn` reason),
   and says its actual return was the one that did not withdraw.
