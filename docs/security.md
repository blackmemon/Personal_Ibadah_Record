# Security

* Passwords: Argon2id, run off the async threads. Generic sign-in errors; a wrong name does the same work as a wrong password.
* Sessions: server-side, token stored as a hash, `HttpOnly`, `SameSite=Strict`, `__Host-` prefix and `Secure` when HTTPS is on; new token at every sign-in (the old one dies);
  20-minute idle timeout, 24-hour hard limit, revoked at sign-out, on deactivation, after a password reset and after a restore.
* Two-step verification: TOTP and ten one-time recovery codes (stored as hashes); wrong codes count towards the lock-out.
* Lock-out: 5 failures in 15 minutes, or 15 in 24 hours (stored in the database, shared by all instances).
* CSRF: double submit before sign-in; per-session token afterwards; `Origin` must match the host for every state-changing call.
* Authorization: deny by default; the gateway checks the route's permission and the service checks again; actors are rebuilt from the stored role on every request.
* Injection: all SQL is parameterized; field ids, operators and sort keys are checked against the registry; LIKE wildcards in user text are escaped.
* Headers: strict CSP (no inline script, no remote hosts), `nosniff`, `Referrer-Policy: no-referrer`, frame denial, COOP/CORP, HSTS when HTTPS is on.
* Audit: append-only table (SQL triggers refuse update and delete). It never stores notes, amounts or passwords.
* Not done: encryption of the database and backups, step-up verification, a per-address limit shared across instances, `cargo-audit` / `cargo-deny` runs, an external security review.
