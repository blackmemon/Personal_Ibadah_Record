# 0007 – The worker depends on the backend crate

**Status:** accepted, documented architecture change (the skill asks for such changes to be written down).

`src/project-structure.md` section 7 lists the allowed dependencies of `worker` and does not include `backend`. But section 4 puts "background job
definitions" (`jobs/`), `exports/`, `outbox/` and the audit writer in `backend/`. Copying them into `worker` would duplicate application services.
So `worker -> backend` is allowed. `scripts/check_deps.sh` enforces every other direction exactly as the skill writes it.
