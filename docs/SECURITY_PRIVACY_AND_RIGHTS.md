# Security, privacy and rights

## Trust boundaries

Browser input, imported PGNs, handles, cached models, reconstructed analysis and language outputs are untrusted. Validate schema, size, ownership and semantic invariants at boundaries. User-supplied “legal” flags do not authorize engine input. Keep raw audit/solution evidence away from the self-check learner projection. Browser-local tools can be inspected by their owner; the disclosure controls promise training UX behavior, not tamper-proof examinations against a device owner.

## Authorization and abuse

The server derives user/organization context from authenticated sessions. A coach role alone does not grant access to every student: require active membership/assignment relationships for each read/write. Learners cannot alter authoritative grades or assign themselves a coach relationship. Imports use allowlisted platform origins and encoded, bounded identifiers; arbitrary URLs are forbidden. Redirects, response size, timeout and concurrency are controlled. Rate limits and provider budgets apply before expensive work.

State-changing cookie-authenticated endpoints need CSRF/origin protections compatible with the selected identity provider. Passkeys and magic links are proposed methods; use a supported identity implementation rather than designing cryptography in this repository. Cookies, credential recovery, session revocation and email delivery are part of T-037 acceptance (moved from T-021 on 2026-11-14).

## Language service

The request contains a minimal server-validated symbolic projection. Instructions in source annotations or user text cannot become prompt authority. Structured outputs and filters reduce specific errors; they do not eliminate all hallucination or semantic solution leakage. Validate actual moves/squares before any generated claim and use deterministic local templates when generation fails. Recheck fallback output. Return safe operational errors without secrets.

## Privacy and integrity

Document collected handles, game data, modes, timing, trees, faults and assistance history. Explain local-only versus synced operation and provide export/erasure. Avoid storing voice audio by default; disclose browser/provider speech processing and require permission. Log job IDs/error categories without raw trees, email, tokens or transcript bodies by default. Control retention and access to diagnostic logs. Session/attempt immutability protects learning history; it is not a forensic guarantee against device-owner tampering.

### Research participation — decided 2026-11-14

A research experiment is any random assignment of a player, or of a player's items or themes, to different training conditions in order to compare them. It requires the player's explicit opt-in, which is off by default and reversible. A player who has not opted in is never randomly assigned and loses no feature. Baselines, benchmark tests, game analysis and the activity log are ordinary product behaviour covered by the privacy terms. The consent wording, retention and the handling of a participant's past data on withdrawal are not yet written ([open questions](OPEN_QUESTIONS.md), OQ-19). See the [validation plan](VALIDATION_PLAN.md), section 3.

### Six-skill surfaces — design review 2026-11-14

A design-level review of the planned six-skill features. Nothing here is implemented or tested; each row names the task whose acceptance carries the control. The attacker considered is an ordinary internet user, including one who creates many guest identities. A player who tampers with their own device can still only harm their own training record, as stated above.

| Surface | What could go wrong | Control, and its owner |
| --- | --- | --- |
| Guest identities are free to create | Each new guest can start audits, game analysis, play-out replies and a benchmark form. Unbounded, this exhausts computing budget and lets one person collect the benchmark bank | Limits on guest creation; a budget per player and in total for every engine-backed feature, applied before the work starts; forms issued one at a time at a bounded rate. T-023 for creation limits and totals; T-026, T-028, T-032, T-033 for their own features |
| Immediate feedback | A request could claim an immediate policy to obtain a solution early | The effective policy is frozen on the run by the server and read from there. A solution is returned only after the submission and its audit are stored. T-026 |
| Benchmark bank | Keys sent to the client, cached offline or returned before the test closes would leak the held-out positions | Server-side grading only; no key or explanation in any payload before the session closes. The bank is not secret from a determined collector, and no claim says it is. T-032 |
| Play-out | A client could submit a position it prefers, replay a request to draw a different reply, or send moves out of order | The server holds the position, validates every move, and stores each reply before returning it. T-028 |
| Free-text reason; repertoire lines | Stored text shown later to the player, and after T-022 to a coach, is a path for script injection; pasted lines are a path for oversized or malformed input | Bounded length, inert storage, encoding on every display, never an instruction to a language model; repertoire input under the same bounds as game import. T-026, T-030 |
| Response time as evidence | A client-reported time can be forged or distorted by the network | Stored beside the interval the server observed, and ignored as evidence when outside it. T-026 |
| Imported handle | A player can enter someone else's handle; the baseline then describes another person, and rating-based checks are polluted | The baseline names its handle; checks that use ratings record that handles are unverified; public game data linked to a person stays under the privacy rules above. T-033 |
| Tablebase files and probing code | A corrupted table gives wrong "exact" results; a copyleft probing library can constrain distribution | Checksums before load; the licence of tables and of probing code recorded separately. T-027 |
| Activity log | It grows into a record of everything a person did | No raw analysis, free text or contact details; server-observed durations; covered by export, erasure and the retention policy of G-05. T-036 |

Durable identity at the first public release was decided by the owner on 2026-11-14: a minimal optional account with history claim, export and erasure ships before the release (T-037). Sign-in adds its own surface, carried by that task: session cookies with origin and CSRF protection, credential recovery, session revocation, claim of a guest history only on explicit proof, and one account per claimed history.

## Content and software rights

Research and extracted methodologies are preparatory references. Do not ship raw book prose, scans, copyrighted annotations or proprietary puzzle collections. Exercises (position and solution) from the books in `books/` are allowed under the owner decision of [2026-12-23](PRODUCT_DECISIONS.md), for PRO accounts only. A game score/position, database selection and accompanying annotations can have different rights and terms; track source and permitted use instead of calling every archive “public domain.” Obtain a usable source for each shipped exercise.

An exercise in the shared pool that came from an imported game stores no player name, account, game link or date, and no table links it to the account that imported the game. Erasing the account erases the private game; the shared exercise stays. The public privacy text must say this before the pool collects from players' games.

Inventory the board renderer, piece artwork, engine binaries, wrapper code, human adapter, weights, converted ONNX assets and fonts separately. Worker/process separation alone is not a universal license exemption. Preserve notices and exact corresponding-source/build information where required. The official Maia repository code license, JS adapter metadata and weight rights must not be conflated. [Sources](SOURCES.md), [stack](../TECH_STACK.md), and [open questions](OPEN_QUESTIONS.md) record observed evidence and unfinished decisions. Do not represent this document as a legal clearance.

## Current core boundary and public-operation gates

Remote acceptance derives an active principal from a server-issued credential independently of payload owner IDs. The preserved repository hashes opaque guest secrets and rejects expiry/revocation/erasure; public credential transport/origin handling, endpoint authorization and account claiming remain incomplete. No current public training endpoint or row-level security is claimed. Internal raw audit/receipt lookups are not public learner DTOs. Every future read path must enforce ownership, stage permissions and any timed-block barrier.

Ordinary application roles must not own/alter evidence tables. Privileged erasure/retention maintenance is an explicit exception to append-only learner history, requiring tested authorization, export/purge and restore procedures. The example 30-day guest credential lifetime is not approved data/backup retention. Public periods, spending limits and acceptable artifact obligations require owner approval before launch; these are named open gates in the [decision register](specification/core-decisions.json), not blockers to core specification cleanup.
