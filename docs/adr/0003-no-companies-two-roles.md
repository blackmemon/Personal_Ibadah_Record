# 0003 – No companies or tenants; two roles; isolation by person

**Status:** accepted (owner instruction). The skill's multi-tenant defaults are replaced by *person-level* isolation:

* Roles: **Admin** and **Member**. The first account created at set-up is the Admin.
* Every personal record carries `user_id`. The query engine adds `user_id = <signed-in person>` to every statement of an owner-scoped module,
  and repositories filter by it. Not even an Admin can read another person's records (they are told "not found").
* Admins manage people, roles, the audit log, the change log and backups. Notes and amounts are masked in the change log and never written to the audit log.
* The skill's "tenant isolation tests" are the *owner isolation* tests in `tests/authorization`, `tests/query_engine` and `tests/concurrency`.
* No contract carries an owner or tenant id (a static test checks `shared/`).
