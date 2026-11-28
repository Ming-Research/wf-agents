# The talk between the owner and the architect

What the owner and the architect say to each other in an item, and who is given it.

### decision an-items-talk-is-the-owners-and-the-architects-alone
Each item has a talk between the owner and the architect, kept in a table of its own, each message an entry of its work: no agent is given it, no cell reads it, and it needs no work that goes on.
- rejected: an agent proposed making the architect another party of the item's discussion, beside the cells; the owner rejected it, because the discussion's words go into agents' input, and this talk must not be given to any agent.

### decision an-architects-unanswered-words-are-not-counted-as-waiting-on-the-owner
What the architect says in an item's talk that the owner has not answered is not counted among what waits on the owner: no count, mark or notification of what waits reads it.
- rejected: an agent proposed counting the architect's unanswered words in an item's talk in the red count of what waits on the owner; the owner rejected it, because they are new content of a followed item, as the architect's answers to the owner's words are.

### decision the-architect-lists-the-talks-of-the-items-followed
`wf-agents talks` lists only the items the owner follows that have a talk, those whose owner's words the architect has not answered first.
- replaced: Listing every item that has a talk was on main; the owner changed it, because what is new is shown to the owner only in the items he follows, and an item where he speaks is followed for it.
