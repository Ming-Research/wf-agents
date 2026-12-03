# What compressing the console page tests took

For: whoever judges the work on the item "press down the slowest tests and each round's reading of the records" (#392)
and whoever takes up the browser tests of the console again.
Kept: until the console's browser tests are changed again, git keeping it.
Written: 2026-12-02.

## What was measured, and how

The 77 tests of `client/src/console/console.browser.test.tsx`, each reported by the project's fast CI in the same way,
on two commits: the base, main's `c8f4b1d40` (the file as main has it), and the head of the work, `7370ba16d` (the same
file with the changes below). Each commit was asked for three times, each time as one request naming all 77 tests, and
each request ran as a CI run of its own on a machine other runs share. The figure for a test is the median of its three
readings; the figure for the file is the median of the three sums of its 77 readings. A reading is the time the test
reports, not the time of the job, which also holds the build and the browser's start and differs from run to run by
more (71 to 212 s at the base, 255 to 331 s at the head, where the head's code was built after main's cache had gone).

## The file

| | the three sums of the 77 tests, s | median, s |
|---|---|---|
| base | 61.3, 76.5, 60.3 | 61.3 |
| head | 37.1, 42.1, 38.8 | 38.8 |

The file takes 37% less. The dearest run of the base (76.5 s) holds one 12.2 s reading of the legend test against two
of 5.8 s: the spread between runs of one commit is up to 0.4 s for most tests and more for one that waits on the
browser's frames, so a difference under half a second in one test is no result.

## The ten slowest tests of the base

All ten are of the first `describe` of the file, except one of the several-projects `describe`. Readings in seconds,
the three in the order of the runs:

| test | base | median | head | median |
|---|---|---|---|---|
| search dims the tree, lights what it finds, the pointer chooses a row | 7.6, 7.2, 7.1 | 7.20 | 1.2, 1.3, 1.6 | 1.27 |
| search shown only from `/`, finds by number and title, closes | 6.1, 5.9, 6.0 | 6.04 | 3.3, 3.7, 3.6 | 3.56 |
| legend fades in at the question mark and out | 5.8, 12.2, 5.9 | 5.86 | 4.1, 4.4, 4.5 | 4.37 |
| a cancelled item picked from the search ticks Cancelled | 4.6, 5.0, 4.6 | 4.64 | 1.8, 2.3, 2.1 | 2.05 |
| legend laid out across and kept inside the window | 4.5, 5.4, 4.6 | 4.63 | 2.5, 2.9, 2.5 | 2.47 |
| an item picked from the search opens the folds over it | 3.5, 3.7, 3.3 | 3.52 | 1.1, 1.1, 1.4 | 1.13 |
| search names the project of each item (several projects) | 3.0, 4.0, 3.1 | 3.12 | 1.1, 1.1, 1.2 | 1.11 |
| reads again what changed | 3.1, 4.2, 3.1 | 3.11 | 1.0, 1.1, 0.6 | 1.05 |
| walks the stops with n and N | 2.9, 3.9, 2.9 | 2.95 | 0.6, 1.1, 0.7 | 0.74 |
| folds what has no open item into a dot | 1.6, 1.6, 1.7 | 1.65 | 1.1, 1.1, 1.3 | 1.11 |

Together the ten take 42.7 s at the base and 18.9 s at the head (the sums of the medians). Every one is lower. At the
head the ten slowest are the legend's fade (4.37), the search's keys (3.56), the legend's layout (2.47), the
Cancelled tick (2.05), the stops' Next (1.75) and five of 1.1 to 1.5 s.

## Where the time went, and what was changed

Step marks taken in the test file at the base, on one run, which were not kept, said that nearly all of a slow test's
time was in the browser's own calls, each of which waits on the frames the page draws, and the page draws a frame in a
tenth of a second in the CI browser's software WebGL:

- `userEvent.fill` into the search field: about 1.7 s for one fill (ten frames), and `userEvent.keyboard` about 0.5 s a
  key.
- `userEvent.hover` about 1.4 s, `userEvent.click` about 1.5 s, and the browser's `viewport` calls about 1.9 s together
  in the legend's layout test.
- Waits that polled for the scene to come to rest, each poll a frame.

The changes, in the test file only (the page's code is as it was):

- Text for a field is set as typing sets it (`typed`): the field is given the keys, its value is the text, and the page
  is told by the `input` event it listens to. Keys of the tests of what the page does with a key are sent to the page
  as `keydown` events (`key`). Neither waits on a frame.
- A frame the test wants is drawn by hand (`scene.step()`) where it had waited for the browser to draw one (`press`,
  `over`, `walkTo`, the polls for a fold or a fade to come to rest).
- Four tests keep the browser's own calls, because what they pin is what the browser does with them, and no other test
  pays for them: the search's own test (`/`, one fill, `Escape`), the legend's fade (a hover on the mark and a hover
  on the canvas), the Cancelled tick (one click on a row) and the legend's layout (three `viewport` sizes). The
  comments of the file say which they are. The lines of the file that name the browser's own calls (`userEvent`, `viewport`), comments too, went from 32 to 12.

No test was removed, and each keeps its title and the claims it makes: the list of the 77 titles was read from the
sources with `ci/fast_page_tests.py --list` before and after.

## What is left, and what is not known

- The four slowest tests of the head are the four that keep the browser's own calls. By
  the costs the base marks gave for one call, what they keep comes to about 2.7 s for the search's three calls, 2.8 s
  for the legend's two hovers, 1.9 s for the layout's three sizes and 1.5 s for the Cancelled click, against
  3.6, 4.4, 2.5 and 2.1 s read at the head. That the rest of each is the page's own waiting is an estimate from those
  costs: no step marks were taken at the head.
- One test is slower at the head than at the base: "gives the stop n goes to the soft light of a stop chosen, and moves
  it to another stop clicked on its frame" takes 0.67 s at the median at the base (0.67, 1.01, 0.64) and 1.04 s at the
  head (0.93, 1.17, 1.04). Neither the test nor the page's code it runs changed in this work, the difference is about
  0.4 s, the same size as the spread other unchanged tests show between runs, and the cause was not looked for.
- Two others are slower by 0.2 s (the stops' Next, 1.55 to 1.75; the question framed in orange, 0.72 to 0.91): inside
  the same spread.
- What would cut the rest is to take the browser's own calls out of those four tests and keep each kind of call in one
  test. It is not done: those four are the tests of what the browser does with the pointer, the keys and the window,
  and a test that sent them to the page itself would no longer pin that.
