# The Observations page

How the owner browses observations and their tags.

### decision observations-are-paged-with-buttons
The Observations page shows one batch at a time, with Newer and Older buttons to move between batches.
- rejected: an agent proposed loading the next batch at the end of a continuous list; the architect rejected it for the owner, because separate batches make their bounds clear at the cost of a press to go back, while continuous reading can pause as more rows load.

### decision observation-tags-are-paged-by-name
The Observations tag picker shows one batch of names in order, with Previous tags and Next tags buttons.
- rejected: an agent proposed adding a name-prefix input to the paged picker; the architect rejected it for the owner, because buttons work the same way as on the observation list, at the cost of more page turns when typing a known prefix could narrow the choices.
