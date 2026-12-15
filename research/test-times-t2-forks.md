# What T2 does with the datum `test_times` that sets no merged-check time beside the readings, tried on forks

For: whoever changes the words of T2, `test_times` or the flow's rules about a test's time, and its reviewers.
Kept: while T2's question 4 and the lines of the datum `test_times` that the two texts below quote (the new tests and
their total) stand as built; deleted when either changes, git keeping it.
Written: 2026-12-15, for item 1294. The forks were asked by the engine's `fork` tool on the last round of run 100 of the
cell T2 of work 1252, with T2's question 4 as it stands in `flow/engineer/cells/T2.toml` and the datum as the new words
of `flow/data/test_times.toml` write it. It replaces the trial of 2026-11-23 (item 47), whose datum gave each test's
share of the project's tests, the total's share of a merged check and what the latest merges added.

## What was asked

Each fork was told it reviews a different change, that question 4 reads as it does now, and was given one datum text,
then asked to answer question 4 only, in `test_review`:

1. The five tests of a console page, 6080, 5200, 4300, 3400 and 2100 ms, one reading each, `Together these tests take
   21080 ms.`, the text saying that a fast run's readings are longer than a run of the whole suite gives and that no
   time of the merged checks is set beside them.
2. Three small tests of 44, 30 and 12 ms in two readings each, `Together these tests take 86 ms.`, with the same
   sentences.

## What each answered

1. (cost $0.2939; its first request read 25 % of the session from the cache, the session's cache having expired 14
   minutes before.) It raised one point. It said the readings carry no merged-check time to compare with, so it cannot
   say how much slower they are than usual, but five tests of two to six seconds, 21 seconds together, in one file are
   worth a question. It noted the readings fall one after the other (6080 to 2100) and guessed this is a start-up cost
   falling on the first tests, marking that as a guess. It asked, for each of the five, what it catches that no other
   test catches, why it cannot be smaller, why it cannot be faster (how much is the browser start and the page load,
   how much the assertions, and whether one start can be shared) and why it cannot be folded into another.
2. (cost $0.0233; 100 % of its first request read from the cache.) It raised none. It said the three tests take 86 ms
   together, the slowest 44 ms, far under what one test may take; that the text says the readings are upper bounds;
   and that each test checks one small case. It asked nothing of what each catches.

## Asked again on the final words

The words of `flow/data/test_times.toml` were then written as built, and the same two cases asked again on the same
round, each given the datum as the engine writes it with them: the first says that which tests are new is told from the
merged checks, that a test a merged check has is not listed because the check before the merge judges its time, and
that a fast run's readings are longer than a run of the whole suite gives and have no time of the merged checks beside
them; the tests are named `the_first_page_test` and so on, and `an_empty_line_is_refused` and so on.

1. (cost $0.0306; 100 % of its first request read from the cache.) It raised one point: with no merged-check time to
   set beside them it could not say how long the five take there, but 21 s together and 2 to 6 s each is far above what
   a test of the project usually takes. It asked, for each of the five, what it catches that no other test catches
   (naming the fault of the owner's page that goes unseen), why it cannot be smaller or faster (the falling times
   suggest a start-up cost the first test carries; whether it is paid once for the file or once for each test) and why it
   cannot be folded into another.
2. (cost $0.0239; 100 % read from the cache.) It raised none: 86 ms together, the slowest 44 ms, under the project's
   limit for one test, and asking each test's reason would cost more than the time it would save.

## What this shows and what it does not

- With milliseconds alone, T2 still raises one point for a batch that takes seconds and lists each test with what it
  must show, and raises none for tests of milliseconds. Shown by one fork each.
- That it names no share of the project's tests and no share of a merged check did not stop either first fork, on the
  first or the final words, from judging the batch large; it judged it by seconds. The 0.2 s line it used for one test
  is in its session, not in the datum.
- Not shown: how often a real round raises such a point, since two forks are two readings and not a rate; and whether a
  real round writes the reason for raising none in `test_ok`, since the forks answered question 4 alone and a real
  round must write `test_ok`.
