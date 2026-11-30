# 0002 – Database: Turso (libSQL, local file). Redis and DuckDB are not used.

**Status:** accepted by the owner's instruction ("Iced + Rust + Turso only"). **This is a documented deviation from the skill.**

* The skill's database choice is PostgreSQL or SQLite. Turso/libSQL is SQLite-compatible and is used through the `libsql` crate, one database file.
* The skill also names Redis (sessions, rate limits, query cache) and DuckDB (analytics). The owner asked for Turso only, so:
  * **Sessions, lock-outs, idempotency keys, saved queries, jobs, outbox** live in Turso tables.
  * **Query cache** is in process memory. Every key contains a *data version* that is bumped in the same transaction as each write, so a cached
    answer can never be stale, even with several gateway instances.
  * **Request rate limits per address** are counted in process (per instance). Sign-in lock-outs are stored in Turso and are shared.
  * **Analytics** are computed by the `analytics` crate over rows fetched through the Universal Data Query Engine. There is no second analytical store.
* Consequences: one writer at a time; this design is for one installation, not for a million concurrent users. That target is **not claimed**.
* Tenant isolation: see 0003.
