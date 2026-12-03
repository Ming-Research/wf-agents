# The accounts

The accounts the agents' program makes its calls under, which the owner adds on the page and switches between.

### decision an-account-is-a-name-and-a-token-or-a-login
An account is a name the owner gives and a token kept in the macOS login keychain, or, for a program with no long-lived token, a login directory in the data directory with the program's sign-in file.
- replaced: An account as the program's own directory, signed in by hand, was on main; the owner changed it, because a sign-in lasts about four weeks, so every account had to be signed in again by hand each month.
- rejected: an agent proposed the engine running the program's device-code login and showing its address and code; the owner rejected it, because it needs a process of the engine's for a long login where a command in the terminal needs none.
- rejected: an agent proposed keeping a login in the macOS keychain by the program's own setting; the owner rejected it, because the file is simplest and needs no keychain authorisation, and a keychain token is no better kept from an agent, no flow rule refusing its `security` command.

### decision no-default-credential
The agents' program runs under no credential except the owner's accounts: with none in use, a round fails as a command line that cannot run, and nothing falls back to another sign-in.
- replaced: Running on the sign-in of the program's own directory when no account was added was on main; the owner changed it, because he wanted no default.

### decision an-accounts-usage-is-shown-only-where-the-programs-stream-says-it
An account's usage is shown only where the program's stream says it; for a program that says none, the account's row says so, and the engine moves at a usage limit by the words of the failure.
- rejected: an agent proposed reading a Codex account's usage windows through the program's app-server, in a short start of its own; the owner rejected it, because it is a new way to start the program, and the simplest way needs no new mechanism.
- rejected: an agent proposed reading a Codex account's usage windows from the program's session file; the owner rejected it, because its format is the program's own and undocumented, which decision a-call-the-stream-does-not-tell-is-a-line-its-hook-appends rejected.
