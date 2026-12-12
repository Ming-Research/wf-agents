# Cost of explaining a refused go_on (item 1041)

Does tracking which acts removed a limit add measurable cost to a regular batch or to one that successfully uses
`go_on`? Compare the base and the change on the NUC with `test-instructions`, using the existing Driver tests
`a_batch_adds_items_named_by_their_place_and_says_the_number_each_got` and
`with_the_switch_on_go_on_lets_a_cell_at_its_limit_go_on_as_the_architect`. Reject the implementation if either test
retires more instructions by more than the declared 1% resolution in a resolved result. The tests count their setup
and assertions as well as the requests.
