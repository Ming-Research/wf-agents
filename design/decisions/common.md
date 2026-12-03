# Common

What is the same in the engine, on the owner's page and in the command line.

### decision a-version-is-numbered-within-its-datum
A version is named, shown and accepted by its number among its datum's versions, counted from one in the order they were written; the position of the entry that wrote it stays inside the engine.
- replaced: Naming and showing a version by the position of the entry that wrote it, which counts every event of the work, was on main; the owner changed it, because "version 42" of a datum written once, or "from 27 to 49", reads as if the datum changed many times and most changes were missed.

### decision a-works-state-is-worked-out-once-by-the-engine
A work's summary gives its state as a key worked out once in the engine; the page and the command line read it and each says it in its own words.
- replaced: The page working the state out from what the work does, what it waits for and its cells, the command line having none, was on main; the owner changed it, because the command line's counts need the same states, and the page's own copy cannot be the one source.
- rejected: an agent proposed a classification of its own in the command line beside the page's; the owner rejected it, because two copies drift and the counts stop agreeing (principle one-count-of-what-waits).

### decision unknown-keys-are-named-by-one-reader
Every TOML file the engine reads is read by one strict reader that names every unknown key with its path, and no struct carries `deny_unknown_fields`.
- replaced: `deny_unknown_fields` on each struct was on main; the owner changed it, because the read stopped at the first unknown key, so a new version that retires several keys told of them one at a time; one reader names them all, and a new struct cannot forget to refuse a key.
