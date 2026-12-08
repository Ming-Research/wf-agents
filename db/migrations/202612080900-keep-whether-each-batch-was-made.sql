-- Whether each batch of the tool `act` the engine answered was made, kept under the call that asked for it, in the
-- scope of the store the call opened: the owner's page tells a batch made from one refused by it, and the call's result
-- is words for the agent, which change as the tool's file is reworded. A database made before kept no such rows, so
-- the table starts empty, and a batch answered before reads as one of which it is not known.
CREATE TABLE act_batches (
    work INTEGER NOT NULL,
    call INTEGER NOT NULL,
    made INTEGER NOT NULL CHECK (made IN (0, 1)),
    PRIMARY KEY (work, call),
    FOREIGN KEY (work, call) REFERENCES halted (work, halt)
);
