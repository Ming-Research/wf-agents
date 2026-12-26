-- What the engine kept of an observation of a project's fast requests, so that the same matter is not said again while
-- what was said of it stands. A row kept before has none of it and stands for nothing.
ALTER TABLE reported_loads ADD COLUMN project TEXT;
ALTER TABLE reported_loads ADD COLUMN judged TEXT CHECK (judged IN ('request', 'hour'));
ALTER TABLE reported_loads ADD COLUMN checks TEXT;
ALTER TABLE reported_loads ADD COLUMN job TEXT;
ALTER TABLE reported_loads ADD COLUMN millis INTEGER;
ALTER TABLE reported_loads ADD COLUMN line INTEGER;
ALTER TABLE reported_loads ADD COLUMN usual INTEGER;
ALTER TABLE reported_loads ADD COLUMN more INTEGER CHECK (more IN (0, 1));
ALTER TABLE reported_loads ADD COLUMN heavier INTEGER CHECK (heavier IN (0, 1));
