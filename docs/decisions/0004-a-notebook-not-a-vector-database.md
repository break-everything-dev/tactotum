# 4. A notebook and a journal, not a vector database

**Status:** accepted

**Context.** Tomorrow's run may need to know what today's did: which level was reached, which plan is being
followed, what was tried and did not work. The usual answer is a vector database with retrieval (RAG): cut
everything into pieces, turn them into vectors, and hand the model the pieces nearest to the question.

**Decision.** Two things instead. A *notebook* holds the present state of affairs, a page of Markdown that the
model rewrites after each run and always reads whole. A *journal* holds one entry for each run and is never
changed; the model gets the last few entries and may search the rest. The search is by words (SQLite FTS5) and, if
the owner has chosen a model for it, also by meaning, with vectors kept in the same database.

**Why.** Retrieval answers "what have I read that resembles this?". A plan needs "what is true now?", and there
the nearest pieces are often outdated ones that contradict each other. A page is small enough to be read whole, so
nothing has to be found; and its owner can read, correct and delete it, which nobody can do with vectors.
A daily task fills a few hundred entries a year; comparing with all of them takes less than a millisecond, so
there is nothing for a separate database to speed up.

**Consequences.** The notebook has a limit in size, and the model has to decide what is worth keeping. Former
versions are kept for as long as the runs, so a bad rewrite can be undone.
