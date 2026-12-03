-- A run of the project's CI says how long after the host listed it completed its jobs were listed ended,
-- `settled_millis`, so that how long the host waits for them is judged by the history of such waits. A database kept
-- before has no run whose wait was kept (NULL), which is what it recorded.
ALTER TABLE timed ADD COLUMN settled_millis INTEGER;
