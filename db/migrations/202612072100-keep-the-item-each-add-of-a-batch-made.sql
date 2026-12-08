-- The number each add of a batch of the tool `act` gave its item, kept with the batch under the call that asked for it,
-- so that what the batch added is named by its number, an add with no `as` among them. A database made before kept no
-- such rows, so the table starts empty, and a batch kept before reads as one whose adds' numbers were not kept. It is
-- kept though the added items' `acted` rows name the call too, since reading them by the call would scan a column of
-- JSON no index holds, and could not tell an add from another act of the call.
CREATE TABLE act_adds (
    work INTEGER NOT NULL,
    call INTEGER NOT NULL,
    n INTEGER NOT NULL,
    item INTEGER NOT NULL REFERENCES items (number),
    PRIMARY KEY (work, call, n),
    FOREIGN KEY (work, call) REFERENCES halted (work, halt)
);
