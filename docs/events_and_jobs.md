# Events and jobs

* **Outbox:** every record change writes an event in the same transaction. The worker marks events processed. Caches are version-keyed, so consumers never invalidate anything by hand.
* **Jobs:** exports above 2,000 rows become a job (`202`). Statuses: queued, running, succeeded, failed, cancelled, timed_out (after 10 minutes). Permissions are re-checked when the job runs.
* **Housekeeping (every minute):** time out stuck jobs, daily backup (keep 7), purge dead sessions and idempotency keys, process the outbox.
* **Worker:** `worker` binary, or the gateway's embedded loop (`IBADAH_EMBEDDED_WORKER`). Communication only through the database. Failures back off up to a minute. Shutdown: Ctrl+C, finish the cycle.
