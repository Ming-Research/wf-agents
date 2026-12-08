-- The messages between the overseer and each project's architect: a request a batch of the tool `act` makes of the
-- overseer, kept with the batch, and the overseer's words to the architect, with how far it had read. A database made
-- before held no such messages, so the table starts empty.

-- A message between the overseer and the architect of a project, its nth counting from one within the project, said at
-- `at` by the side `who`: a request of the architect's (`Architect`), kept with the batch of the tool `act` that made
-- it, or the overseer's words to the architect (`Overseer`). `by` is who made it, JSON, as `acted` names a maker: the
-- architect of the project with its work, run and call, or the session that said the overseer's words. `after`, of the
-- overseer's words alone, is the latest message of the project the overseer had read when it said them: the requests
-- numbered `after` or lower are answered by them, and those numbered higher stay unanswered. The overseer is the
-- session outside the engine that does for the projects' architects what they cannot. The rows are only added to.
CREATE TABLE overseer_messages (
    project TEXT NOT NULL,
    n INTEGER NOT NULL,
    at INTEGER NOT NULL,
    who TEXT NOT NULL CHECK (who IN ('Architect', 'Overseer')),
    by TEXT NOT NULL,
    after INTEGER CHECK ((who = 'Overseer') = (after IS NOT NULL)),
    text TEXT NOT NULL,
    PRIMARY KEY (project, n)
);

-- How far the overseer had read each project's messages, the furthest of its words: which requests are unanswered is
-- worked out of it, by this index, without reading the messages, which grow for as long as the projects run.
CREATE INDEX overseer_messages_read ON overseer_messages (project, who, after);
