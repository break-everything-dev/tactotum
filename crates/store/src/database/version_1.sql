CREATE TABLE runs (
    id           TEXT PRIMARY KEY,
    task         TEXT,
    title        TEXT NOT NULL,
    instructions TEXT NOT NULL,
    phone        TEXT NOT NULL,
    started      INTEGER NOT NULL,          -- all times are milliseconds since 1970
    ended        INTEGER,
    outcome      TEXT,                      -- JSON
    effort       TEXT NOT NULL,             -- JSON
    film         INTEGER NOT NULL,
    models       TEXT NOT NULL,             -- JSON
    kept         INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;
CREATE INDEX runs_of_task ON runs (task, id);

CREATE TABLE steps (
    run    TEXT NOT NULL REFERENCES runs (id) ON DELETE CASCADE,
    number INTEGER NOT NULL,
    step   TEXT NOT NULL,                   -- JSON
    PRIMARY KEY (run, number)
) WITHOUT ROWID;

CREATE TABLE journal (
    id       INTEGER PRIMARY KEY,
    notebook TEXT NOT NULL,
    run      TEXT NOT NULL,                 -- may be gone already: the journal outlives the runs
    at       INTEGER NOT NULL,
    text     TEXT NOT NULL,
    vector   BLOB,                          -- f32, little endian
    model    TEXT                           -- that has made the vector
);
CREATE INDEX journal_of_notebook ON journal (notebook, at);
CREATE VIRTUAL TABLE journal_words USING fts5 (
    text, content = 'journal', content_rowid = 'id', tokenize = 'porter unicode61 remove_diacritics 2'
);
CREATE TRIGGER journal_added AFTER INSERT ON journal BEGIN
    INSERT INTO journal_words (rowid, text) VALUES (new.id, new.text);
END;
CREATE TRIGGER journal_removed AFTER DELETE ON journal BEGIN
    INSERT INTO journal_words (journal_words, rowid, text) VALUES ('delete', old.id, old.text);
END;

CREATE TABLE notebook_versions (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    at   INTEGER NOT NULL,
    run  TEXT,
    text TEXT NOT NULL
);
CREATE INDEX versions_of_notebook ON notebook_versions (name, id);

CREATE TABLE routes (
    task  TEXT PRIMARY KEY,
    route TEXT NOT NULL                     -- JSON
) WITHOUT ROWID;

-- What the clock has to know after a restart.
CREATE TABLE marks (
    task           TEXT PRIMARY KEY,
    said           TEXT NOT NULL,           -- the schedule as it was written
    read_at        INTEGER NOT NULL,        -- "tomorrow" is counted from here
    done_until     INTEGER NOT NULL,        -- whatever was due until then has been dealt with
    skip_until     INTEGER,
    skip_next      INTEGER NOT NULL DEFAULT 0,
    postponed_from INTEGER,
    postponed_to   INTEGER
) WITHOUT ROWID;

-- Switches that are not settings: they are there if they are on.
CREATE TABLE switches (name TEXT PRIMARY KEY) WITHOUT ROWID;
