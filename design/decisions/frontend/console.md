# The console

The tree of items in columns, their cards and folds, and how the page lights what runs and what the owner points at.

### decision the-tree-is-drawn-on-a-canvas
PixiJS draws the console's tree in WebGL on a canvas, what is on the screen and half a screen round it, with the titles from one shared set of glyphs; what an item opens is HTML.
- rejected: an agent proposed drawing the tree in HTML and CSS with React, reusing the flowchart's viewer; the owner rejected it, because the nodes must scale one by one, carry animations and keep 60 frames a second with many of them on the screen.
- rejected: an agent proposed three.js; the owner rejected it, because it needs glyph atlases for thousands of characters and its own picking and layout, and no test can see into it.

### decision the-tree-stands-in-columns
Items stand in columns, one for each level from the roots at the left, each in a fixed place: in the middle of the items under it, and as high as its column leaves room for.
- rejected: an agent proposed nested strips, a flame graph; the owner rejected it, because its leaves cannot be seen without zooming.
- rejected: an agent proposed a magnifier over the room each branch gets; the owner rejected it, because a big screen would show little.
- rejected: an agent proposed rectangles packed to the screen's shape; the owner rejected it, because the boxes carry no information.
- replaced: A line across the middle, onto which an item of each column snapped, was on main; the owner changed it, because the snap still jumped, and nothing pulls a block of items away from its parent.
- replaced: A column next to it that could glide against the column it follows, as the wants near the middle changed, was on main; the owner changed it, because the third column ran up off the screen as he dragged the second.
- replaced: Each column scrolled by itself, the one beside it gliding only enough to keep what joins the two level near the middle, was on main; the owner changed it, because he could not move quickly to an item nor make the whole tree smaller.
- rejected: an agent proposed each item level with the first item under it; the owner rejected it, because an item should stand in the middle of its funnel's mouth.

### decision the-tree-is-moved-and-zoomed-as-one-canvas
The wheel and a drag move the whole tree every way; the wheel with Shift held, or a pinch, makes it larger or smaller round the pointer, at most its full size, which the map says.
- rejected: an agent proposed the wheel with Command held to make it larger or smaller; the owner rejected it, because he is used to Shift.

### decision the-tree-follows-what-depends-on-what
The items form one tree by what depends on what: where one item depends on another, the other stands under it, directly or further down, in its order; nothing else shapes the tree.
- rejected: an agent proposed giving each item a parent, besides its dependencies, for the tree to show it under; the owner rejected it, because the parent relation and the dependencies can be one, merged into the dependencies.
- replaced: A flat list of the items by their class was on main; the owner changed it, because a flat list shows no dependencies.
- replaced: A grey padlock on a card with the count of the open items it depends on was on main; the owner changed it, because everything an item waits for stands under it, so the count only said again what the tree shows.
- replaced: The items under an item standing in the order of their numbers was on main; the owner changed it, because the tree is drawn in the order free slots go to the items, the first at the top.

### decision an-item-stands-in-one-place
An item stands whole under its main dependent, the item whose dependency on it the store keeps as main, of its own project; under each other that depends on it, in its order, a shadow points there.
- rejected: an agent proposed a count, on the item, of the other items that depend on it; the owner rejected it, because a count does not say which they are.
- rejected: an agent proposed linking the item to the others that depend on it only while the pointer is on it; the owner rejected it, because the link could not be found without pointing at the item.
- replaced: An item standing under the lowest-numbered item of its own project that depends on it was on main; the owner changed it, because every item depended on has exactly one main dependency at all times, which the rebuild had lost, and the lowest number put open work under a cancelled item.

### decision a-hold-is-set-and-shown-in-the-items-window
The item's window puts its item on hold, one on hold with another too, and takes its own hold off, each for a reason; it and the lists say On hold, or On hold with #x, a link.
- rejected: an agent proposed moving an item in the order from its window, first, last or before another, or by dragging it on the tree, and running or stopping it there; the owner rejected it, because the page needs only Hold and Unhold, and the bar one Start and Stop.
- rejected: an agent proposed saying an item is on hold from another in a place of its own on the page; the owner rejected it, because the item's state line, which says what it does now, is where it is told.
- replaced: On hold with (#x) after it and the hold's reason on the work's line was on main; the owner changed it, because nothing said to go to #x, the line was full, and the reason is read on a line of its own.
- replaced: An item on hold with another offering neither Hold nor Unhold was on main; the owner changed it, because a hold of its own keeps the item on hold when #x is let go, and an Unhold there would do nothing.

### decision the-items-window-says-why-its-work-is-first-in-the-merge-queue
While an item's work is first in the merge queue, the item's window says why, who put it there and when; the page has no control that sets it.
- rejected: an agent proposed a button beside Hold that puts the work first or takes it back; the architect rejected it for the owner, because it would be seldom used and the overseer can act on the owner's word.

### decision the-reason-of-a-works-state-stands-on-a-line-of-its-own
Under the item's line and the work's, the item's window writes the reason of the work's state, a hold's or an end's, whole, then who gave it and when; a state with none has no line.
- replaced: The reason of a hold, and a cancel's reason or that none was given, written on the work's line was on main; the owner changed it, because the line is full, and a long reason pushed what else it says away.

### decision an-items-acts-ask-in-a-framed-box-under-them
Each act of the item window asks in a framed box under the acts row: the question, the reason, its confirm and Cancel; one box at a time, and no act's button is hidden.
- replaced: The act's row of question, reason, dismiss and confirm drawn in the acts row beside the other act's button, its dismiss worded as an act (Keep it on hold, Keep it going), was on main; the owner changed it, because the row's dismiss and the item's Cancel beside it could not be told apart.
- rejected: an agent proposed hiding the other acts' buttons while one act's row is open, the row closed by Back; the owner rejected it, because a framed box with its own confirm and Cancel needs nothing hidden.

### decision the-items-cancel-says-cancel-item
The item window's button that cancels the work and its item says Cancel item, and its box asks why before it acts.
- replaced: A button that said Cancel was on main; the owner changed it, because beside an act's open row it could not be told from that row's dismiss.

### decision an-item-put-on-hold-itself-is-marked-on-its-cards-top-right-corner
A card of an item put on hold itself has, centred on its top right corner, a disc in the orange of a hold with two white bars, clear of the count tags; one held only with others has none.
- replaced: Nothing on the tree marking an item put on hold, its card grey as any that does not move by itself, was on main; the owner changed it, because grey on an item is hard to see, and the items put on hold could not be told from the rest.
- rejected: the owner proposed that pointing at the mark say the hold's reason, who and when; the owner rejected it, because the reason is read in the window's reason line, and the console's legend says what the mark is.
- rejected: the owner proposed the mark beside the follow star, on the card's top left corner; the owner rejected it, because among the options shown the top right corner is easier to recognise.

### decision which-dependent-is-main
Of the items that depend on an item, the store keeps as its main dependent one of its own project first, then one not cancelled; one of another project only where none of its own depends on it.
- replaced: A main dependent not cancelled first, whatever its project, for an item not cancelled was on main; the owner changed it, because once an item of another project was its main dependent, the item's own project drew it as a second root.
- replaced: A main dependent not cancelled first, then of the item's own project, for a cancelled item as for any other, was on main; the owner changed it, because a cancelled item stood at its project's root, apart from the cancelled items of its own project that depended on it.

### decision a-cancelled-item-is-no-step-of-a-way-between-items
A main dependent that reaches the item through another dependent is moved by the store unless the write chose it; a cancelled item is no step of that way and no item beside it.
- replaced: Counting a cancelled item as a step of a way, so that an open item reached only through it went round and stayed under it, was on main; the architect changed it for the owner, because an item that has ended waits for nothing, and what it keeps must not block how open items are drawn.

### decision a-blue-number-counts-the-messages-not-read
The console tab, each project and each card show one blue number, the messages to the owner not read; what is new in an item's card is lit in its window and marked nowhere on the tree.
- replaced: One blue number counting what is new in an item, its card's changed sections and its conversation together, with a mark on the card where something was new, was on main; the owner changed it, because the two were mixed and the number counted what is new, not what the owner has not read.

### decision m-and-m-walk-the-messages-not-read
m and M go to the next and the previous message not read, in the item open and then in the next item that has one, opening the fold it stands in; what is new in a card has no key.
- replaced: m and M walking every area that is new, the card's sections and the messages alike, was on main; the owner changed it, because the keys should go to the conversations the blue number counts.

### decision the-windows-place-is-kept-in-the-history-record
The console's item window keeps where it is scrolled in the history record, and goes back to it once on arriving at that record; a record the page makes holds none.
- rejected: an agent proposed keeping the place by item in the browser's sessionStorage and restoring it whenever the item's window is drawn; the owner rejected it, because the window would move to an old place when the owner opens an item anew, which the owner did not ask for.

### decision an-item-is-cleared-once-the-owner-has-looked-at-it
The page clears what an item's window showed as new after the owner has looked at it for 3 seconds with the tab in front, and as the owner shuts it, changes item, hides the tab or leaves.
- replaced: Clearing only as the owner leaves the item, with the sections staying new meanwhile, was on main; the owner changed it, because an item left open stayed new on the page and in `wf-agents show` after the owner had looked at it.

### decision what-is-new-is-told-by-a-word-and-lit-where-it-differs
A section new to the owner is told by the word New in its head, a text in a frame by the word in its version line; the ground of what is new lies only under what differs from the text beside it.
- replaced: A ground under the whole of a new section, and of a draft sharing no line with the policy in force, was on main; the owner changed it, because it spent the strongest mark on a whole text and stood out of line with its frame (principle scarce-emphasis).

### decision the-item-window-has-no-section-of-lots
The item window has no section of a work's lots: the line of what the work does now names the works it waits with, and its time bar says the lot a block lay in.
- replaced: A section Lots in the item window, with the lot the work is in now and a table of each verdict and each work's share, was on main; the owner changed it, because the owner does nothing with it, and the line of what the work does now, its history and the time bar already say it.

### decision an-item-has-one-draft-with-one-chosen-recipient
An item's draft goes to the recipient chosen among buttons, the architect by default, sent by Send or Command+Enter; one that goes or refuses keeps draft and quote, says why and waits for a choice.
- replaced: A recipient chosen in a list, none chosen at first, was on main; the owner changed it, because choosing in a list took a step that single-choice buttons do not, and a single recipient still had to be chosen.
- replaced: A box for Agents, one for each cell's words and one for the talk, a quote moving to the talk's box when its own went, was on main; the owner changed it, because the conversation is one, and moving words meant for a line to the architect sends them to another role unasked.
- rejected: an agent proposed that a quote be removed when its box is no longer drawn; the architect rejected it for the owner, because a quote the owner chose must not vanish without a word.

### decision a-message-is-sent-by-send-or-command-enter
A message of the item window is sent by its Send button or by Command+Enter, or Control+Enter, in its box, and Enter starts a new line.
- replaced: Enter sending, Shift+Enter starting a new line, was on main; the owner changed it, because the owner sends with Command and Enter, and no record shows the owner asked for Enter to send.

### decision an-architects-question-in-an-item-is-picked-then-sent
An architect's question in an item's talk is answered as a cell's is: a press on an option picks it, and the window's Send sends it with every other question picked.
- replaced: Answering an architect's question in an item by one press, sent at once, was on main; the owner changed it, because the owner picks and then confirms with Send, as for a cell's questions, and an option that lets an item go or cancels it must not act on a slip.

### decision a-quote-goes-into-the-item-draft
Quote puts a passage into the item's draft and keeps its recipient; Discuss also selects the line that asked, where it can receive, and only prepares the draft, answering nothing.
- replaced: Quote into Agents' box where drawn, else the talk's, and Discuss into its cell's words box, was on main; the owner changed it, because the item has one draft, whose recipient the owner chooses.

### decision a-quoted-passage-is-kept-with-its-item
The browser keeps a quote with its item's draft until replacement, removal or an accepted send, which can also clear a later quote another tab saved with the same text.
- rejected: an agent proposed that a quote be lost when the owner leaves the item, while the words typed in the box are kept; the architect rejected it for the owner, because a kept quote is not chosen and quoted again on return, the cost being one more copy kept in the browser for each item.
- rejected: an agent proposed keeping only a quote's text, and putting it in the box the rules give on return; the owner rejected it, because the owner sees on return what was there on leaving, and a quote in another box would have to be found.
- rejected: an agent proposed storing an identifier for each quote; the architect rejected it for the owner, because keeping only the text and box was worth having to select the same passage again when that later quote is cleared.

### decision the-quote-button-says-what-it-does-to-the-draft
Pointing at Quote says that the passage goes into the item draft and keeps its recipient; pointing at Discuss says that it also selects the line that asked, where that line can receive.
- rejected: an agent proposed a Quote button with no words, so that the owner learns the box only once the passage is quoted; the architect rejected it for the owner, because a control says what it does when pointed at, and the words cost little.

### decision an-item-holds-one-quote
An item holds one quote at a time, and Quote or Discuss replaces it without notice.
- rejected: an agent proposed several quotes in one box, each with its own mark, all sent with the words; the architect rejected it for the owner, because the box holds one passage, which the owner sees and which is what is sent, and several would make the box and the sent message longer.
