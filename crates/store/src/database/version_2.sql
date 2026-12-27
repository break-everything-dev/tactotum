-- Single times that are left out: a JSON list of milliseconds.
ALTER TABLE marks ADD COLUMN skip_at TEXT NOT NULL DEFAULT '[]';
-- The owner knows how it has ended.
ALTER TABLE runs ADD COLUMN seen INTEGER NOT NULL DEFAULT 0;
-- What went wrong before anybody could say so is old news.
UPDATE runs SET seen = 1;
-- Until when a switch is on.
ALTER TABLE switches ADD COLUMN until INTEGER;
