# The accounts

The accounts the agents' program makes its calls under, which the owner adds on the page and switches between.

### decision an-account-is-a-name-and-a-token-in-the-keychain
An account is a name the owner gives and a token the program in use makes, one-year from `claude setup-token` for Claude Code, kept in the macOS login keychain and not in any file, setting or record.
- replaced: An account as the program's own directory, signed in by hand, was on main; the owner changed it, because a sign-in lasts about four weeks, so every account had to be signed in again by hand each month.

### decision no-default-credential
The agents' program runs under no credential except the owner's accounts: with none in use, a round fails as a command line that cannot run, and nothing falls back to another sign-in.
- replaced: Running on the sign-in of the program's own directory when no account was added was on main; the owner changed it, because he wanted no default.
