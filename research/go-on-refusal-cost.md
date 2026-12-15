# Cost of explaining a refused go_on (item 1041)

Does tracking which acts removed a limit add measurable cost to a regular batch or to one that successfully uses
`go_on`? Compare the base and the change on the NUC with `test-instructions`, using the existing Driver tests
`a_batch_adds_items_named_by_their_place_and_says_the_number_each_got` and
`with_the_switch_on_go_on_lets_a_cell_at_its_limit_go_on_as_the_architect`. Reject the implementation if either test
retires more instructions by more than the declared 1% resolution in a resolved result. The tests count their setup
and assertions as well as the requests.

## Results

The NUC ran 12 rounds on `88e0467cc8b96f9cea187e40ddd8de2759f1e878` against
`6789650f85b7050d90245d16693f568309bc101a`. All jobs passed
([rounds 1–6](https://github.com/Ming-Research/wf-agents/actions/runs/48995286160),
[rounds 7–12](https://github.com/Ming-Research/wf-agents/actions/runs/49007220562)).

| Test | Base median, million instructions | Candidate median, million instructions | Candidate over base, 95% interval |
| --- | ---: | ---: | --- |
| Batch adding items | 131.114515 | 131.129025 | +0.00% to +0.02%, higher |
| Successful `go_on` | 204.130285 | 204.161267 | +0.00% to +0.02%, unresolved |

The increase in the batch adding items stayed below the rejection criterion. The successful `go_on` comparison was
unresolved because its twin also measured higher than the base twice in a row. These figures cover whole test
processes.

## A batch with several limited targets

Does recalculating the open dependencies of tracked targets at each edit raise the instruction count of a small
batch? Compare the current implementation to main on the NUC. Use one fixture on both sides: three works at a
send-back limit, two open dependencies added to each, a follow of each to apply the updates, and a refused `go_on`
for each. Use the same reply text on both sides to count the Driver's work without measuring the different text.

Use the same rejection criterion as above. Count the whole test process and state the result for this workload.

### Result

The NUC ran 6 rounds of `test-instructions` on `1339284aafc257d0c7bbae7f854cffb70b16dc50` against its base
`60225564e9dc412ea52b4798e53ec00e2fa5b041`, with the probe test `a_small_batch_changes_dependencies_of_three_limited_works`
added to the base's checkout so that both sides ran the same test. All jobs passed
([run](https://github.com/Ming-Research/wf-agents/actions/runs/49028233657)).

| Side | Median, million instructions | Over base, 95% interval |
| --- | ---: | --- |
| Base | 429.243474 | |
| Twin of the base | 429.238224 | -0.01% to +0.01%, holds 1 |
| Candidate | 429.341226 | +0.01% to +0.03%, higher |

The candidate retires about 0.02% more instructions than the base for this batch: three limited targets, six
dependency edits, three follows and three refused `go_on`. The bound of the interval, +0.03%, is below the 1%
rejection criterion, and the twin held 1, so the measure was not disturbed. This is the result for this workload, whole
test process, including its setup and assertions. The probe's source is in the history at `1339284aaf`; the probe and the
measurement script's lines that gave it to the base were removed once this result was recorded.
