# Cost of reading talk authors

Talk pages need an actor for each returned message. The talk list needs the last actor of each listed talk. Does reading those actors materially increase the cost of either request?

Compare retired user-space instructions with `test-instructions` on the same runner and fixtures on base and candidate. Use `routes::talks::a_talks_page_asked_with_nothing_is_its_latest_eight_messages` for the HTTP page of a ten-message talk, `store::talks::a_talk_is_read_a_page_at_a_time_from_the_latest_back` for store pages of a thirty-message talk, and `routes::talks::the_list_gives_what_the_owner_said_unanswered_first_the_oldest_first_and_only_a_projects_with_one_named` for the HTTP list. Both page fixtures ask for pages of eight. The figures include fixture setup.

An increase above 2% calls for isolating the author lookup before keeping the change. Check separately in SQLite's query plan that the page still reads a bounded number of messages and seeks to their moments and acts by key. An actor lookup that scans older messages, moments or acts fails that check regardless of the instruction count.

## Result

Six paired rounds on the NUC compared candidate `005ea37e5` with base `b744c7cd4`, the main the work began from. The candidate reads a talk page from the store's file alone: it finds the item's work in the same read transaction and no longer waits for a turn of the engine's loop. The [measurement run](https://github.com/Ming-Research/wf-agents/actions/runs/49473037186) gives each round and the base against a second reading of itself (the twin).

| Fixture | Base median (million instructions) | Candidate median (million instructions) | 95% interval for relative increase |
| --- | ---: | ---: | ---: |
| HTTP talk page, 10 messages | 131.855870 | 132.167432 | 0.22% to 0.27% |
| Store talk pages, 30 messages | 131.199392 | 131.721428 | 0.39% to 0.40% |

Both intervals are below 2%, and the twins' intervals hold no increase. The HTTP talk list was not measured again: the work's last change does not touch it, and its earlier reading, 0.12% to 0.14% over `7da8b53a` (candidate `4a48116b9`, [run](https://github.com/Ming-Research/wf-agents/actions/runs/49020140165)), stands.

SQLite seeks the page by `(item, n)`, the last message by the same key and the item's work by `works_by_item`. For each author it seeks the moment by `(work, place)` and the act by its exact key. The counts above cover each test including its setup. The query plans check the lookups separately. An instruction count does not show the time a request waits for the engine's loop, which the page no longer does: that is the reason for the change, not a saving measured here.
