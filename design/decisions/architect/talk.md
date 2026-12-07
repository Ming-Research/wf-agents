# The talk between the owner and the architect

What the owner and the architect say to each other in an item, and who is given it.

### decision an-items-talk-is-the-owners-and-the-architects-alone
Each item has a talk between the owner and its project's architect, each message an entry of its work in a table of its own; only the architect is given it, and it needs no work that goes on.
- rejected: an agent proposed making the architect another party of the item's discussion, beside the cells; the owner rejected it, because the discussion's words go into agents' input, and this talk must not be given to any agent.
- replaced: No agent being given the talk was on main; the owner changed it, because the architect now runs in the engine, as the work of its project's root item, and answers the owner's words in the talks of the project's items.

### decision a-talk-message-is-given-within-a-bound
`wf-agents talk` gives at most 2,000 characters of each message, saying it was cut and which command gives it whole; the records keep every message whole.
- rejected: an agent proposed refusing a longer message as it is said, in the page's box and in `wf-agents talk-say`; the owner rejected it, because neither could then say a long thing, such as a pasted log, and the page's input and the engine's interface would change.

### decision an-items-talk-is-read-a-page-at-a-time
The page and `wf-agents talk` read an item's talk a page at a time, the latest first; the page reads it again only when a message is said in it, and `m` reads back to what is unread.
- replaced: Reading an item's talk whole, again at each new entry of its work, was on main; the owner changed it, because the talk of a project's root grows for as long as the project runs, and nothing read again and again may grow with it.
