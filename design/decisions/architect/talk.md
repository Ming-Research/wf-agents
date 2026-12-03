# The talk between the owner and the architect

What the owner and the architect say to each other in an item, and who is given it.

### decision an-items-talk-is-the-owners-and-the-architects-alone
Each item has a talk between the owner and the architect, kept in a table of its own, each message an entry of its work: no agent is given it, no cell reads it, and it needs no work that goes on.
- rejected: an agent proposed making the architect another party of the item's discussion, beside the cells; the owner rejected it, because the discussion's words go into agents' input, and this talk must not be given to any agent.

### decision a-talk-message-is-given-within-a-bound
`wf-agents talk` gives at most 2,000 characters of each message, saying it was cut and which command gives it whole; the records keep every message whole.
- rejected: an agent proposed refusing a longer message as it is said, in the page's box and in `wf-agents talk-say`; the owner rejected it, because neither could then say a long thing, such as a pasted log, and the page's input and the engine's interface would change.
