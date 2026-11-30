# Database (Turso / libSQL, one file)

Tables: `users`, `recovery_codes`, `sessions`, `prayer_records`, `sadaqah_records`, `app_settings`, `audit_log` (append-only), `change_log`, `login_attempts`,
`idempotency_keys`, `saved_queries`, `jobs`, `outbox`, `data_versions`, `schema_migrations`. Migrations are numbered and only appended (`database/src/migrations.rs`).
Record tables carry `row_version`, `created_at`, `updated_at`, and `user_id` (owner). Constraints: CHECK on flags and rates, UNIQUE (user, date) and (user, month), foreign keys with cascade.
Backups: `VACUUM INTO` a consistent snapshot (daily automatic, newest 7 kept, manual ones never pruned); restore replaces application data, signs everyone out and keeps a safety backup first.
FTS5 is not used: search is `LIKE` over the registered searchable fields (exact, prefix, substring, word-by-word).
