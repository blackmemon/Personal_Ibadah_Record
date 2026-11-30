# Capacity

One installation, one Turso file, written by one process at a time. **No load test has been run.** The "1 million concurrent users" target of the standard is not claimed and
is not what this design (ADR 0002) is for. The only concurrency evidence is `tests/concurrency` (parallel writers, parallel set-up, parallel idempotent creates, readers during writes).
