# chess2gm Operational Scheduling & Deployment Templates

`chess2gm-api` includes an in-process periodic maintenance loop alongside its
audit and game-analysis supervisors, and the workspace also provides standalone
CLI binaries (`maintenance`, `sweep`, `progression`) with `systemd` unit/timer
templates under `deploy/systemd/`.

## Scheduling modes

1. **In-process supervisor (default)**:
   When `DATABASE_URL` is configured and `CHESS2GM_MAINTENANCE_SECONDS` is
   positive (default `60`), `chess2gm-api` periodically executes:
   - `sweep_expired_guests` (skipped cleanly if DB role lacks `pg_database_owner`)
   - `process_pending_erasures` (skipped cleanly if DB role lacks `pg_database_owner`)
   - `close_abandoned` (`sweep runs`)

2. **External `systemd` timers (recommended when separating `pg_database_owner`)**:
   Set `CHESS2GM_MAINTENANCE_SECONDS=0` in `/etc/chess2gm/chess2gm.env` for the
   API service and enable the three periodic timers:
   - `chess2gm-maintenance-erase.timer` (`maintenance erase --limit 200`)
   - `chess2gm-maintenance-guests.timer` (`maintenance guests-expire --limit 200`)
   - `chess2gm-sweep-runs.timer` (`sweep runs`)

   Note: `maintenance erase`, `maintenance guests-expire`, and
   `maintenance reapply-ledger` enforce `pg_has_role(current_user, 'pg_database_owner', 'USAGE')`.
   Use an owner-capable connection string for those services if the API server
   uses a restricted application role.

## Recovery & one-shot jobs (not timer-driven)

- `chess2gm-reapply-ledger.service`: run manually after restoring a PostgreSQL
  backup to re-apply recorded `erasure_tombstones` / erasure ledger entries
  before re-opening traffic (`maintenance reapply-ledger`). Repeat until
  `reapplied_ledger=0`.
- `chess2gm-progression-rebuild.service`: run manually after projection schema
  upgrades or backup recovery to recompute progression read models
  (`progression rebuild`). Live training writes update progression atomically
  in request/resolution transactions.
