//! Numbered migrations. They are only ever appended (expand and contract).
//! Every record table carries `row_version` for optimistic concurrency.

/// `(version, name, sql)`.
pub const MIGRATIONS: &[(i64, &str, &str)] = &[
    (
        1,
        "accounts, sessions and records",
        "
        CREATE TABLE users (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            username TEXT NOT NULL UNIQUE COLLATE NOCASE,
            password_hash TEXT NOT NULL,
            role TEXT NOT NULL CHECK (role IN ('admin', 'member')),
            active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
            totp_secret TEXT,
            totp_enabled INTEGER NOT NULL DEFAULT 0 CHECK (totp_enabled IN (0, 1)),
            row_version INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            last_login_at TEXT
        );
        CREATE TABLE recovery_codes (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            code_hash TEXT NOT NULL,
            used_at TEXT
        );
        CREATE INDEX idx_recovery_codes_user ON recovery_codes (user_id);
        CREATE TABLE sessions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            token_hash TEXT NOT NULL UNIQUE,
            user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            csrf_token TEXT NOT NULL,
            mfa_pending INTEGER NOT NULL DEFAULT 0 CHECK (mfa_pending IN (0, 1)),
            created_at TEXT NOT NULL,
            last_seen_at TEXT NOT NULL,
            expires_at TEXT NOT NULL,
            revoked INTEGER NOT NULL DEFAULT 0 CHECK (revoked IN (0, 1))
        );
        CREATE INDEX idx_sessions_user ON sessions (user_id);
        CREATE TABLE prayer_records (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            prayer_date TEXT NOT NULL,
            fajr INTEGER NOT NULL DEFAULT 0 CHECK (fajr IN (0, 1)),
            dhuhr INTEGER NOT NULL DEFAULT 0 CHECK (dhuhr IN (0, 1)),
            asr INTEGER NOT NULL DEFAULT 0 CHECK (asr IN (0, 1)),
            maghrib INTEGER NOT NULL DEFAULT 0 CHECK (maghrib IN (0, 1)),
            isha INTEGER NOT NULL DEFAULT 0 CHECK (isha IN (0, 1)),
            notes TEXT,
            row_version INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            UNIQUE (user_id, prayer_date)
        );
        CREATE INDEX idx_prayer_records_user_date ON prayer_records (user_id, prayer_date);
        CREATE TABLE sadaqah_records (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            month TEXT NOT NULL,
            salary INTEGER NOT NULL CHECK (salary >= 0),
            sadaqah_rate REAL,
            planned_sadaqah INTEGER NOT NULL CHECK (planned_sadaqah >= 0),
            payment_date TEXT,
            notes TEXT,
            row_version INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            CHECK (sadaqah_rate IS NULL OR (sadaqah_rate >= 0 AND sadaqah_rate <= 1)),
            UNIQUE (user_id, month)
        );
        CREATE INDEX idx_sadaqah_records_user_month ON sadaqah_records (user_id, month);
        CREATE TABLE app_settings (
            user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            key TEXT NOT NULL,
            value TEXT NOT NULL,
            PRIMARY KEY (user_id, key)
        );
        ",
    ),
    (
        2,
        "audit, change log, security counters",
        "
        CREATE TABLE audit_log (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            at TEXT NOT NULL,
            actor_id INTEGER,
            actor_name TEXT,
            role TEXT,
            ip TEXT,
            event TEXT NOT NULL,
            result TEXT NOT NULL DEFAULT 'ok',
            record_type TEXT,
            record_id INTEGER,
            session_id INTEGER,
            detail TEXT NOT NULL DEFAULT ''
        );
        CREATE INDEX idx_audit_log_event ON audit_log (event);
        -- append only: rows can never be changed or removed
        CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log
            BEGIN SELECT RAISE(ABORT, 'audit_log is append-only'); END;
        CREATE TRIGGER audit_log_no_delete BEFORE DELETE ON audit_log
            BEGIN SELECT RAISE(ABORT, 'audit_log is append-only'); END;
        CREATE TABLE change_log (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            at TEXT NOT NULL,
            actor_id INTEGER,
            actor_name TEXT,
            owner_id INTEGER,
            record_type TEXT NOT NULL,
            record_id INTEGER NOT NULL,
            action TEXT NOT NULL,
            field TEXT,
            old_value TEXT,
            new_value TEXT
        );
        CREATE INDEX idx_change_log_owner ON change_log (owner_id, id);
        CREATE INDEX idx_change_log_record ON change_log (record_type, record_id);
        CREATE TABLE login_attempts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            username TEXT NOT NULL,
            at TEXT NOT NULL
        );
        CREATE INDEX idx_login_attempts_user ON login_attempts (username, at);
        ",
    ),
    (
        3,
        "idempotency, saved queries, jobs, outbox, data versions",
        "
        CREATE TABLE idempotency_keys (
            user_id INTEGER NOT NULL,
            operation TEXT NOT NULL,
            key TEXT NOT NULL,
            request_hash TEXT NOT NULL,
            response_status INTEGER NOT NULL,
            response_body TEXT NOT NULL,
            created_at TEXT NOT NULL,
            PRIMARY KEY (user_id, operation, key)
        );
        CREATE TABLE saved_queries (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            module TEXT NOT NULL,
            name TEXT NOT NULL,
            request_json TEXT NOT NULL,
            row_version INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL,
            UNIQUE (user_id, module, name)
        );
        CREATE TABLE jobs (
            id TEXT PRIMARY KEY,
            user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            kind TEXT NOT NULL,
            status TEXT NOT NULL CHECK (status IN ('queued','running','succeeded','failed','cancelled','timed_out')),
            progress INTEGER,
            params_json TEXT NOT NULL,
            result_text TEXT,
            result_name TEXT,
            error TEXT,
            attempts INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            started_at TEXT,
            finished_at TEXT
        );
        CREATE INDEX idx_jobs_status ON jobs (status, created_at);
        CREATE TABLE outbox (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            at TEXT NOT NULL,
            kind TEXT NOT NULL,
            topic TEXT NOT NULL,
            owner_id INTEGER,
            payload TEXT NOT NULL,
            processed_at TEXT
        );
        CREATE INDEX idx_outbox_pending ON outbox (processed_at, id);
        -- bumped in the same transaction as every data change; query caches include it in their key
        CREATE TABLE data_versions (
            module TEXT NOT NULL,
            owner_id INTEGER NOT NULL,
            version INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (module, owner_id)
        );
        ",
    ),
];

pub fn latest_version() -> i64 {
    MIGRATIONS.last().map(|m| m.0).unwrap_or(0)
}
