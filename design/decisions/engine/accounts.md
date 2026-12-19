# The accounts

The accounts the agents' program makes its calls under, which the owner adds on the page and switches between.

### decision an-account-is-a-name-and-a-token-or-a-login
An account is a name the owner gives and a token kept in the macOS login keychain, or, for a program with no long-lived token, a login directory in the data directory with the program's sign-in file.
- replaced: An account as the program's own directory, signed in by hand, was on main; the owner changed it, because a sign-in lasts about four weeks, so every account had to be signed in again by hand each month.
- rejected: an agent proposed the engine running the program's device-code login and showing its address and code; the owner rejected it, because it needs a process of the engine's for a long login where a command in the terminal needs none.
- rejected: an agent proposed keeping a login in the macOS keychain by the program's own setting; the owner rejected it, because the file is simplest and needs no keychain authorisation, and a keychain token is no better kept from an agent, no flow rule refusing its `security` command.

### decision an-account-belongs-to-the-program-it-was-added-for
An account belongs to the program the owner names as they add it, whichever program the engine's other accounts belong to.
- replaced: The engine using only the accounts of the program it runs, for every work, was on main; the owner changed it, because comparing two models means two identical items each pinned to an account, and the accounts belong to two programs.
- replaced: An account's program being the one the engine ran as the account was added was on main; the owner changed it, because adding an account of another program took switching the engine to it, restarting, adding, switching back and restarting again.
- rejected: an agent proposed that accounts stay unnamed by program, the Settings page only saying that the account in use carries over; the owner rejected it, because the gap is then not ended at its root, and switching back finds the old accounts when they are told apart.
- rejected: the owner proposed telling an account's program from its login directory or its credential, only to rule it out; the owner rejected it, because an account is the program's the owner says it is, and a Claude token and a Codex API key are only strings that tell nothing of it.

### decision the-program-follows-the-account-in-use
A round runs with the program of the account it runs under, its item's pinned account or else the one account in use; no setting names a program.
- replaced: The installation naming the program in its settings (`agents.program`) was on main; the owner changed it, because changing the program then took the account, the file and the engine's start, three things to keep matching, where the account in use already says it.
- replaced: One account in use for each program, only the installation's program's running, was on main; the owner changed it, because the program follows the account, so the rounds run under exactly one account in use.
- rejected: an agent proposed that `agents.program` stay in the settings for one version, accepted and ignored, so that the install which drops it passes by itself; the owner rejected it, because the engine would keep a transitional key in its code.

### decision the-settings-view-lists-the-accounts-of-every-program
The Settings view lists the accounts of every program, each marked with its program, looks under and removes each, and offers Use on every one, at its usage limit too.
- replaced: Use turned off on an account at its usage limit was on main; the owner changed it, because a service may reset early or be given more usage, and taking the account, which the engine then checks at once, is the only way to find out.
- replaced: Use offered only on an account of the program the installation names was on main; the owner changed it, because taking an account is how the program the rounds run with is chosen, so no account of another program could be taken.
- replaced: The Settings view listing only the accounts of the program the engine runs was on main; the owner changed it, because an account added for another program could then be neither seen nor removed on the page, and looked as if the adding had failed.
- rejected: an agent proposed listing every program's accounts but looking under none of another program's, showing only what rounds last learned; the owner rejected it, because a login gone stale or an account at its limit would then be known only once an item pinned to it failed.

### decision an-accounts-ceilings-stand-in-its-row-and-are-saved-with-the-page
An account's usage ceilings stand in its row on the Settings view, each a box saved by the page's Save as a key of the file is, and the weekly one is drawn on the bar of the week.
- replaced: A Ceilings button in the row, opening a row for each window with a box, Save ceiling and Clear ceiling, was on main; the owner changed it, because a saved ceiling could not be seen without pressing the button, and setting one took a press, typing and another press.
- rejected: an agent proposed sending a ceiling as Enter is pressed or its box is left; the owner rejected it, because a ceiling is to behave as every other field of the Settings view does.

### decision the-settings-view-lists-every-account-taken-in-the-last-seven-days
The Settings view lists every account taken in the last seven days, by the owner or the engine, and, of the engine's, when the account it left resets, if that was still to come at the move.
- replaced: Listing only the moves the engine made, the latest five, with the reset the check last said, was on main; the owner changed it, because the list did not match what happened: an account the owner took back was missing, and a reset that had already passed was shown as the one waited for.

### decision no-default-credential
The agents' program runs under no credential except the owner's accounts: with none in use, a round fails as a command line that cannot run, and nothing falls back to another sign-in.
- replaced: Running on the sign-in of the program's own directory when no account was added was on main; the owner changed it, because he wanted no default.

### decision an-accounts-usage-is-read-where-the-program-can-say-it
An account's usage is read from the program's stream and, for a Codex login, by its app-server, beside each check's short request and after each call under it, at most every five minutes.
- replaced: Showing an account's usage only where the program's stream says it was on main; the architect changed it for the owner, because Codex's stream says none, so the page showed no Codex plan's windows and the engine could not move by their resets.
- replaced: Reading a Codex account's usage only beside a check's short request was on main; the architect changed it for the owner, because a Codex account then had no reading while it worked, so it could not be warned about before it ran out.
- replaced: Reading a Codex login's usage by its app-server after a round's try ended was on main; the owner changed it, because a long round left the account's reading as old as the round while the architect chose accounts and the engine warned from it.
- rejected: an agent proposed reading a Codex account's usage windows from the program's session file; the owner rejected it, because its format is the program's own and undocumented, and checking it would take a trial under a test login that spends its quota.

### decision the-engine-looks-under-every-account-as-it-starts
The engine looks under every account as it starts, and under each not heard of in five minutes as the Settings view opens, since it keeps what it heard of their usage in memory only.
- replaced: A look taken only as the Settings view opens was on main; the owner changed it, because a view left open while the engine started again asked for none, so an account no call was made under stayed not seen.
- rejected: an agent proposed that the Settings view ask for a look again each time the engine starts while it is open; the owner rejected it, because the engine would know an idle account's usage after a start only while a view is open, though the architect pins accounts by it.
- rejected: an agent proposed keeping each account's latest reading across a restart, as a ceiling's is kept; the owner rejected it, because a kept reading is as old as the stop, and whether its refusals still stand rests on what was reported after it, which each account would then keep and restore.

### decision no-forecast-of-an-accounts-usage-running-out
The engine works out no forecast of when an account's usage runs out, and the page shows and tells of none: the Settings view shows each account's share used and when it resets.
- replaced: Judging an account's week by its own pace, and telling once a cycle by a browser notification and a mark on its row in the Settings view that it would run out before it reset, was on main; the owner changed it, because they plan the usage themselves and do not need the system to show it.
- rejected: an agent proposed warning about every window of an account; the architect rejected it for the owner, because a busy account fills its five-hour windows in nearly every cycle, so the notices would lose their meaning and bury the weekly one.
- rejected: an agent proposed telling the owner only by a browser notification; the architect rejected it for the owner, because nothing would show if the browser refuses notifications or the owner is looking at the page, since the console then tells nothing.
- rejected: an agent proposed telling only the project's architect and the assistant, by the existing waiting list, with nothing new on the owner's page; the architect rejected it for the owner, because the owner would learn only if they were told, which is the gap this item is about.

### decision an-account-the-owner-took-is-checked-before-its-limit-is-read
An account the owner takes is checked at once by a short request where its provider limit stands, and the engine moves off it for that limit only after the check.
- replaced: Holding the rounds of an account the owner took back to the reset its usage limit's record said was on main; the owner changed it, because the owner can reset an account before the reset its record says, and the engine then held every round to a reset that no longer stood.

### decision the-engine-moves-to-the-account-whose-usage-resets-first
When moving at a limit, the engine checks other accounts open to moves that are free of a ceiling hold and takes the one found able to run whose usage resets first.
- replaced: Taking the first account added that a check found able to run was on main; the owner changed it, because an account's unused quota lapses at its reset, so the account that resets first is the one to use first.
- replaced: Moving among every other account, with no word of the account's own, was on main; the owner changed it, because each account carries a mark, set on the page, that says whether the engine may move to it when usage runs out.
- rejected: an agent proposed moving only among the accounts of the in-use account's program, leaving a change of program to the owner's Use; the owner rejected it, because works then wait while another program's account is free, and one rule needs no new switch.
- rejected: an agent proposed an order of the accounts in the installation's settings, with an account kept for another use last; the owner rejected it, because an unused quota lapses at its reset, so the account that resets first is used first, and no new setting is to be added.

### decision an-account-found-able-to-run-ends-its-usage-limit-for-every-work
A check that finds an account able to run ends the provider limit it met before the check began for every work, while each owner-set ceiling still applies to the current reading.
- replaced: Letting one round go first after such a check, every other round waiting for it to come back, was on main; the owner changed it, because a round takes ten to twenty minutes and one of sixteen slots was used while over a hundred works could begin.
- rejected: an agent proposed ending the limit only at the check as the owner takes the account; the owner rejected it, because one rule has no special case, and after the engine moved accounts only one round would go and the same wait would stay.

### decision a-usage-ceiling-keeps-the-current-reading-across-restarts
The engine keeps the latest valid reading of each window with an owner-set ceiling and uses it after restart until a valid reading supersedes it or its cycle expires.
- rejected: an agent proposed checking each capped account before its first dispatch after a restart; the architect rejected it for the owner, because it adds a request and a wait, and on failure loses the basis for a hold already in force.
