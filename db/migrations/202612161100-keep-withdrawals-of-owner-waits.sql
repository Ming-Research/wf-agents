-- A request for the owner to decide was withdrawn, without lifting the pause that made it.
-- `pause` identifies the marked pause. The actor and time are kept in `acted` and `moments`.
CREATE TABLE owner_wait_withdrawals (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    pause INTEGER NOT NULL,
    PRIMARY KEY (work, at),
    UNIQUE (work, pause),
    CHECK (at > pause),
    FOREIGN KEY (work, pause) REFERENCES pauses (work, at)
);
