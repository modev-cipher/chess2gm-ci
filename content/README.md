# Curated Content & Settings Directory

- `settings/current.json` — server-side policy, entitlement quotas, billing grace windows, and rate limits applied via the `settings` binary.
- `items/<skill>/<theme>/<item-id>.json` — canonical item definitions validated and imported as `DRAFT` via `items validate` / `items import`, engine-verified offline via `items verify`, and admitted strictly through `admit()` (`apps/api/src/grading/admit.rs`).

Imported items never carry a private owner and never bypass pool separation (`TRAINING` vs `BENCHMARK`). Never commit third-party copyrighted book positions; only `OWN`, `CC0`, `TABLEBASE`, `PLAYER_GAME`, or documented `CLEARED` sources are permitted.
