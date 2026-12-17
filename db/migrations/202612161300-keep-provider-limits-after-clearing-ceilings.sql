CREATE TABLE account_retained_provider_limits (
    account INTEGER PRIMARY KEY REFERENCES accounts(n),
    limits TEXT NOT NULL
) STRICT;
