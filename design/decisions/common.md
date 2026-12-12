# Common

What is the same in the engine, on the owner's page and in the command line.

### decision a-version-is-numbered-within-its-datum
A version is named, shown and accepted by its number among its datum's versions, counted from one in the order they were written; the position of the entry that wrote it stays inside the engine.
- replaced: Naming and showing a version by the position of the entry that wrote it, which counts every event of the work, was on main; the owner changed it, because "version 42" of a datum written once, or "from 27 to 49", reads as if the datum changed many times and most changes were missed.
- replaced: Telling a group's versions, in the reasons a cell runs, by their number among the group's versions was on main; the owner changed it, because the tool `version` takes a block and its number among that block's, so a cell told `plan` 18 and 19 could get no version.

### decision a-works-state-is-worked-out-once-by-the-engine
A work's summary gives its state as a key worked out once in the engine; the page and the command line read it and each says it in its own words.
- replaced: The page working the state out from what the work does, what it waits for and its cells, the command line having none, was on main; the owner changed it, because the command line's counts need the same states, and the page's own copy cannot be the one source.
- rejected: an agent proposed a classification of its own in the command line beside the page's; the owner rejected it, because two copies drift and the counts stop agreeing (principle one-count-of-what-waits).

### decision unknown-keys-are-named-by-one-reader
Every TOML file the engine reads is read by one strict reader that names every unknown key with its path, and no struct carries `deny_unknown_fields`.
- replaced: `deny_unknown_fields` on each struct was on main; the owner changed it, because the read stopped at the first unknown key, so a new version that retires several keys told of them one at a time; one reader names them all, and a new struct cannot forget to refuse a key.

### decision what-is-new-in-a-card-is-new-and-what-of-a-conversation-is-unread
What is new in an item's card is named new or news, a message the owner has not read is unread, what could not be read is unreadable, and no other name (`Fresh`, `unseen`) stands for any.
- replaced: `unread` for the areas new to the owner (the engine's `unread` module, the page's count, marks and words), with `Fresh` and `unseen` as two more names for it, was on main; the owner changed it, because one word named two things and one thing had three names.
- replaced: `unread` for what could not be read (a failure kind, a work's summary, a nightly reading, the page's figures) was on main; the owner changed it, because `unread` now means a message not read; old kept texts are read through aliases.
- rejected: an agent proposed naming the messages not read `new` and keeping `unread` for what could not be read; the owner rejected it, because the card's new sections are also New, so two things main kept apart would share a word and differ by place only.

### decision a-work-that-cannot-go-on-is-stuck
A work with a fault, or stalled, is in the state `stuck`; `halt` names only what a run rests at.
- replaced: The state `halted` for such a work was on main; the owner changed it, because `halted` and a run's halt read as one thing, and the state is worked out by the engine and kept in no table.
- rejected: an agent proposed keeping `halted` for the state and `halt` for what a run rests at; the owner rejected it, because a work `halted` and a run at a `halt` would read as the same, which the principle one-name-one-meaning forbids.
