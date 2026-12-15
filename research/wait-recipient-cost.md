# Cost of naming who can end a wait

The attention endpoint and the work page now determine whether the architect can end each wait. Does that add a material cost to reading the two views?

Compare retired user-space instructions on the main commit and the change with `test-instructions` for `routes::attention::what_wait_gives_as_waiting_on_the_owner_is_what_the_page_counts`. It exercises both views with the same waits. Use the same runner and fixture on both commits. An increase of more than 2% calls for isolating the new permission lookup before keeping the change. This comparison covers the fixture's waits and its switch setting.

The NUC ran six rounds on one core. The base was `835441009` and the candidate was `23229091f`. The twin is a second build of the base. Each value is in million retired user-space instructions. [CI measurement](https://github.com/Ming-Research/wf-agents/actions/runs/48986288365)

| Round | Base | Twin | Candidate |
| --- | ---: | ---: | ---: |
| 1 | 158.887162 | 158.849476 | 158.856594 |
| 2 | 158.894202 | 158.854745 | 158.883444 |
| 3 | 158.852206 | 158.875509 | 158.853171 |
| 4 | 158.859499 | 158.853548 | 158.889177 |
| 5 | 158.854892 | 158.896252 | 158.873543 |
| 6 | 158.871965 | 158.861266 | 158.883576 |

The candidate median was 158.878493 million instructions and the base median was 158.865732 million. The 95% interval for the median of the paired changes was −0.02% to +0.02%. The fixture runs with the switch off. It measures steady reads and leaves the cost of rebuilding summaries when the switch changes unmeasured.
