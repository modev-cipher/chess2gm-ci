# Foundation and plan review of 2026-11-19: correction plan

**Status: approved on 2026-11-19 for this plan and the PR-task briefs, and written into them.** The approval does not cover the [change list](../../../CONTRACT_AND_DATA_CHANGES.md), the [implementation plan](../../../../PLAN.md), [progress](../../PROGRESS.md), the executable specification, code or migrations. Those remain unchanged. Each correction is closed when the named PR tasks are merged with the tests they name.

**Input.**
- A review of `f26a9f0`: two foundation findings and six plan findings. All eight were validated against the source, and all eight are valid. Two severities are lowered (R03, R04).
- The reviewer's reply to the first draft of this plan. Every revision it asked for was validated and is included below.
- A follow-up review of PR #2 at `06194a8`. Its four findings were validated and are corrected below (marked *PR #2 review*), with the owner's decision on a give-up while the first audit runs.
- A second review of PR #2 at `41d4fb7`. Its three findings were validated, three further instances were found, and all are corrected below (marked *second PR #2 review*).
- The final review of PR #2 at `2fe00a6` checked the revised job endings, Progress and guest handoffs. It found that overlapping retries could replace a working browser credential with a revoked one, and that expiry of the original credential could block a retry. R06 specifies a durable result and a separate retry proof, and the Progress brief describes publication through all applicable hooks.
- The two foundation defects were reproduced natively against `cozy-chess` 0.3.4.
- The plan findings were traced through the PR tasks and migrations 0001 to 0008, not executed: no PostgreSQL server was available.

## Order

1. **R02 and R01**, in the chess domain and at acceptance: T-002-10, then T-002-11, before T-002-05.
2. **R03 and R04**, in T-007 and T-012. They are prerequisites of the first training loop whatever their severity labels; the dependencies of T-012-07 and T-013-07 enforce this.
3. **R05**, in T-002-06 and T-013-03.
4. **R06**, in T-037-09 and T-023-04.
5. **R07 and R08**, folded into T-016-03, T-035-01, T-011-04 and T-032.

The stack and the six-skill release scope are unchanged.

## R01 Accepted snapshot can contradict the server replay — P1

**Evidence.** [`storage::validate`](../../../../apps/api/src/storage.rs) replays every path but never compares the replay with `strictlyLegal`, `strictFen`, `firstCorruptionPly` or `corruption`. It accepts:
- a Standard `e2e4` whose `strictFen` is the starting board;
- a Strict `e2e5` marked legal;
- a legal Strict `e2e4` marked `GHOST_ORIGIN`.

It stores those claims while planning work from its own replay.

**Constraint from the reply.** Rejecting such a `2.0.0` snapshot would change the accepted set of `2.0.0` snapshots, which section 4 of the [PR-task rules](../../slices/README.md) forbids. It would also break idempotent replay, because `accept_submission` validates before it reads the idempotency key. Placing the derivation in T-004, as the first draft did, would make T-002 depend on T-004, which already depends on T-002.

**Correction.**
- **T-002-10** adds `derive_legality` and `classify_illegal` to the chess domain, natively and in WASM. `classify_illegal` returns the contract's corruption values.
- **T-002-11** stores the server's facts in an immutable `c2gm.submission_legality` row beside every new submission. A `2.0.0` snapshot is stored as sent. Its declared fields are client-recorded input, never truth and never a reason to refuse it.
- **T-002-11** also makes `accept_submission` read the idempotency key before any semantic validation, so replaying an accepted submission returns its first acceptance unchanged. *PR #2 review:* that early read applies the same active-principal condition as the locked path, so an erased or expired principal never receives a stored result.
- **T-025-02 and T-025-06** apply strict matching from `2.1.0`, refusing a difference with `422 LEGALITY_EVIDENCE_MISMATCH` and leaving the draft untouched. *PR #2 review:* each `2.1.0` corpus entry states a shape verdict, checked on all three targets, and a legality verdict, checked natively and in WASM, because the TypeScript parser checks shape only.
- **Consumers.** The planner (T-007-03), graders and receipts read the facts row only. The client fills the fields with the same function (T-004-01, T-004-02, T-004-04).

**Closed by.** The tests of T-002-10, T-002-11, T-025-02 and T-025-06. They cover:
- the three probes above;
- replay of an accepted submission after a validator change;
- existing roots and drafts in both en-passant spellings;
- the `2.0.0` corpus keeping every verdict and digest.

## R02 Ineffective en-passant target breaks history replay — P2

**Evidence.** After `1.e4`, chess.js 1.4.0 writes `-` and `cozy-chess` writes `e3`. Given history, [`replay_with_history`](../../../../packages/chess-domain/src/lib.rs) compares the two strings exactly and returns `INVALID_REQUEST`. Every valid entry of the snapshot corpus disagrees with the replay, in that field only.

**Correction.**
- **Canonical FEN (T-002-10).** It writes an en-passant square only when a legal en-passant capture exists. This is the rule of the repetition identity and of the position key (T-025-03).
- **Replay comparison.** Replay compares positions in that form; castling rights, side to move and both counters stay strict.
- **Root node.** Its `strictFen` is the stored root, in either spelling. Stored positions are never rewritten, so no insert path changes.
- **Exception.** The narrow `2.0.0` exception is recorded in section 4 of the PR-task rules. A snapshot whose root differs from the position reached through its history only by such a square is now accepted. No snapshot accepted before is rejected. Stored bytes, digests and replays are unchanged.

**Closed by.** T-002-10's tests: history `e2e4` with a `-` root replays; an `e3` root is accepted; a real en-passant chance keeps its square; a pinned capture drops it; native and WASM agree.

## R03 Audit finalization and a learner revision can deadlock — P2 (P1 in the review)

**Evidence.** A revision takes the run lock, then needs a key-share lock on attempt 1 for its `previous_submission_id` foreign key. `finish_audit` locks attempt 1 `FOR UPDATE`, and the first draft of T-012-02 then took the run lock. PostgreSQL detects the deadlock and aborts one side with `40P01`.

T-007-06 had the same inversion, because it set run state inside the finishing transaction. `claim_job`'s exhausted-lease cleanup would have had it too.

**Correction.**
- **T-007-04.** A migration replaces `finish_audit` so that it locks run, then submission, then job. The supervisor retries the whole finishing transaction on `40P01` or `40001` while its lease is live.
- **T-007-08** (new):
  - Its run-stage hook is the only way a job's end changes its run.
  - `reconcile_ended_jobs` brings a run up to date when no job-ending transaction did. The sweep works before the abandonment sweep of T-012-08 exists.
  - *Second PR #2 review:* `claim_job` failed exhausted jobs under the job lock alone and called no hook, and the sweep looked only at unresolved runs. A given-up run's Attempt 1 could therefore stay pending forever, and a benchmark member missed its same-transaction recovery. A migration now stops `claim_job` from failing jobs. `end_exhausted_jobs` ends each exhausted job under the run lock and calls the hook in that transaction. The sweep selects every condition a hook step owns, and also catches jobs failed by the old cleanup.
  - *Second PR #2 review:* the hook is a fixed list of idempotent steps that later tasks extend and never replace: T-011-04's outcome step first, then the stage step.
- **T-012-02.** `classify` replaces the hook's stage step, keeps its other steps, and widens the sweep's selection.
- **T-011-04 and T-032-04** (second PR #2 review). The outcome step writes `NOT_ASSESSED` in whichever transaction ends a job, resolved runs included. The benchmark step starts the bounded recovery or closes the member. Each adds its condition to the sweep.
- **Lock order.** The rule in the PR-task rules now names these transactions.

**Closed by.**
- Two-connection tests in T-007-04 and T-012-02: both orders commit, with no `40P01`.
- T-007-08's exhausted-lease test (the job ends with its hook, in one transaction) and its populated-upgrade test (a job failed by the old cleanup is found by the sweep).
- The exhausted-lease tests of T-011-04 (a given-up Attempt 1 is recorded `NOT_ASSESSED` once) and T-032-04 (a benchmark member gets its recovery, or its final outcome once).

## R04 Blind check depends on the audit — P2 (P1 in the review)

**Evidence.**
- [T-007-05](../../slices/T-007.md) returned the job's real state and allowed cancellation, which the blind check forbids.
- Admission counts the principal's live jobs, so at the per-principal limit the blind revision was refused while attempt 1 ran and accepted after.
- T-007-06 wrote `RECOVERABLE_ERROR` directly. An attempt-1 job failing would therefore replace `BLIND_CHECK`, and an audit failing after a give-up (T-012-05 lets live jobs finish) would replace `RESOLVED`.

**Correction.**
- **Reserved admission (T-012-03).** The first commit of a staged deep-analysis run needs room for two jobs, each run in `BLIND_CHECK` counts as one more pending job, and the blind revision is admitted outside both limits. A per-principal limit below two is refused at start-up.
- **Fixed responses.** During the stage, the job read returns one fixed operational state. Cancel returns one fixed `409` and changes nothing. *PR #2 review:* so does the recover route, which otherwise answered differently while Attempt 1 ran, after it failed and after a baseline existed.
- **Attempt 1 protected (PR #2 review).** In every stage of an unresolved run, learner cancel refuses a job whose baseline the run still needs: Attempt 1's, and the latest submission's. After the stage the refusal is `409 AUDIT_REQUIRED`. A failed Attempt 1 can be recovered only once the blind check is answered.
- **Endings.** Job endings, including `CANCELLED`, reach the run only through the hook, whose stage step `classify` replaces (T-007-05, T-007-06, T-007-08, T-012-02). A resolved run is never reclassified.
- **Client.** T-012-07 polls the review read during the stage.

**Closed by.**
- The tests of T-012-03 and T-012-04: identical bytes on the review read, the job read, the cancel route and the recover route, with the audit pending, complete and failed; the revision admitted at the limit in all three cases.
- After the stage, cancelling Attempt 1's running job through the API is refused and the job completes. And T-012-02's test: old jobs never replace `BLIND_CHECK`, `RESOLVED` or a newer attempt's stage.

## R05 A wrong legal reply blocks the repair — P1

**Evidence.** `challenge_verifications.challenge_id` is `UNIQUE`, the specification's `ChallengeV2` holds one `verification`, and T-013-03 wrote a verification after every legal attempt. In addition, [`receipt_evidence`](../../../../apps/api/src/storage.rs) joins only `final_audit_id`, which is null for a resolution through challenges.

**Correction.**
- **Specification (T-002-06).** One deliberate change: `verifications`, one per verified attempt, carried by `ChallengeV2Schema`, `ReceiptViewV2Schema` and `RunEvidenceV2Schema`.
- **Schema (T-013-03).** A migration changes the key to `UNIQUE(challenge_id, accepted_attempt_id)`. A repaired challenge refuses new attempts.
- **Receipt read (T-013-03).** `receipt_evidence` adds the challenges, their attempts, the verifications completed by the resolution and the repaired canonical audit.

**Closed by.** T-013-03's test through the real route: a wrong legal reply, then a verified repair, then a receipt holding the repaired audit and the repairing verification, including when attempt 2 was the flawed snapshot. Also T-013-07 in a browser.

## R06 A set-aside guest history can be lost at credential expiry — P1

**Evidence.**
- T-037-09 allowed expiry to end a set-aside history, which its own "Do not" and the owner's decision of 2026-11-16 forbid.
- T-037-02 refused to claim an expired principal, and T-023-04 would expire inactive guests, which a parked guest always is.
- The reply added a further gap: renewing on a session read works only while the browser still holds a valid cookie, and the cookie inherited the credential's lifetime.

**Correction.**
- **Retention (T-037-09).** It follows the existing decision. `set-aside` marks the guest principal with `retention_hold_at`, with no reference to the account. A held principal does not expire, and the guest-expiry task skips it (T-023-04). Only claim or erasure ends the hold.
- **Access (T-037-09), as corrected by the PR #2 review.** The first revision had made the guest secret itself non-expiring, and the parked cookie carried that same secret, so a copy would have authenticated forever. Now:
  - `set-aside` revokes the guest secret and issues a `PARKED` credential that expires after `settings.parkedCookieDays`, independent of the original guest lifetime, and is renewed by each session read.
  - The `PARKED` credential is accepted only by the session read, the claim, the guest erasure and the sign-out restore.
  - Sign-out issues a fresh guest credential.
  - No credential is permanent: the hold is on the history.
- **Handoffs (T-037-09, T-037-08).** A lost response formerly left the device with only a revoked credential. The second PR #2 review introduced a retry that rotated the replacement, which still failed if overlapping responses arrived out of order or the original credential expired. The client now obtains a short-lived proof before either command. The transaction revokes the original credential and stores one result. Its authorized retries return the same replacement and expiry, including after the original credential expires. Set-aside retry requires the initiating account session. Sign-out revokes that session at commit, and its retry proof permits only the pending status read and the same restore. The first successful use of the replacement ends replay, as do its revocation, claim, erasure or expiry and the retry deadline.
- **Claim (T-037-02).** A held principal can be claimed after the original lifetime.

**Closed by.** T-037-09 and T-037-08, with a controlled clock:
- A player sets the history aside, makes no visit, and returns after the original guest lifetime. The session read reports the history, the claim works, and sign-out restores a guest that trains with a new credential.
- The old credential is refused after either commit. The prepared proof cannot train, claim or erase, and authorizes no replay after delivery is acknowledged.
- Drop the set-aside or sign-out response after commit in each transport, then retry after the original credential expires. Reverse overlapping response deliveries in Playwright and verify the installed replacement still works.
- A parked credential unused past its lifetime is refused while the history stays held.
- The guest-expiry task skips a held principal.

## R07 Estimates and allocation ignore justification — P2

**Correction.**
- **T-016-03.** It returns a decision estimate and a separate justification estimate per mode. Each has its own assessed sample, excluding `NOT_ASSESSED`, its own interval and its own minimum. The two are never combined.
- **T-035-01.** It drives deep-analysis need from first-exposure justification levels, and the other depths from decision levels.

**Closed by.** Equal decisions with different verified lines give equal decision estimates, different justification estimates and different deep-analysis shares. Below the minimum, the default share applies.

## R08 A benchmark can complete without enough assessed evidence — P2

**Correction.**
- **Eligibility (T-032-05).** A result is a baseline or re-test only when, for every skill of the form's `skill_mix`, the members assessed on first exposure reach `settings.benchmarkMinAssessedShare` of that skill's members. Counts are recorded per skill.
- **Recovery (T-032-04).** A failed deep-analysis audit gets the bounded recovery of T-007-06 before the item resolves as `CLOSED_NOT_ASSESSED`. *PR #2 review:* the recovery starts in the transaction that ends the failed job, and T-032-04 now depends on T-011-04.
- **Finalization (T-032-05, PR #2 review).** The result is written only when every deep-analysis member has a final outcome record: graded, or `NOT_ASSESSED` after its recovery limit. A close requested while a recovery is queued or running waits.
- **Outcome timing (T-011-04).** A failed or partial job alone writes no outcome. `NOT_ASSESSED` is written once, only when no assessment can still arrive. A successful recovery is therefore never shadowed.

**Closed by.**
- A fully submitted form with one thin skill is `INCOMPLETE`.
- A recovery after an operational failure counts as assessed.
- A close during a queued or running recovery waits for its outcome.
- A failed initial job followed by a successful recovery writes one graded outcome.

## Give-up while the first audit runs — owner's decision of 2026-11-19

The owner adopted the PR #2 reviewer's rule. A player can give up at once; the first attempt's assessment stays pending for Progress while its audit runs.

- **No early outcome (T-011-04).** No outcome is written at resolution while a job is live.
- **Late outcome counted once (T-016-01).** A late baseline writes the graded outcome, and a new entry point, `on_late_outcome`, publishes it exactly once.
- **Late failure.** A late failure, with no recovery after resolution, records `NOT_ASSESSED`.
- **Pending count (T-016-01, T-016-03).** Until then the run is counted as `assessment_pending` beside the other pending counts and enters no rate.
- **Effect.** Audit timing no longer decides which first attempts enter the figures. The give-up and its receipt are unchanged (T-012-05).
- **Counting (T-016-01, T-016-02), second PR #2 review.** Three changes:
  - A run is unresolved from the acceptance of its first submission, not from its first outcome.
  - Only a resolved run with an accepted first submission and no outcome yet is `assessment_pending`; a give-up before the first commit never is.
  - `on_late_outcome` updates every first-attempt figure (evidence rows, first-attempt counts and fault families) once. T-016-02 registers all four entry points, and `resolution_metrics` gains `assessment_pending`.
- **Exhausted audit after a give-up (T-007-08, T-011-04), second PR #2 review.** It ends through the hook, so the pending assessment becomes `NOT_ASSESSED`.

**Closed by.**
- In T-011-04 and T-016-01: give-up during a running audit, then a late baseline, then a replay, applied once; give-up, then a late failure, or then an exhausted lease.
- In T-016-01 and T-016-02: a first submission still being audited is unresolved; a give-up before the first commit is in no count; the first-attempt and fault-family figures change once on the late outcome.
- The rebuild agrees in each case.

## Found while validating

| Finding | Handled in |
| --- | --- |
| T-004-01's planned illegal kinds were not the contract's corruption values, and T-004-04 named a third set | R01, T-002-10 |
| The derivation in T-004 would have created a T-002 ↔ T-004 cycle | R01 |
| `accept_submission` validates before the idempotency read | R01, T-002-11 |
| T-007-06 and `claim_job` cleanup changed run state after a job lock | R03 |
| A cancelled latest job left a run in `AUDITING` with no live job | R04, T-007-05 |
| An audit failing after a give-up could overwrite `RESOLVED` | R04, T-007-08, T-012-02 |
| The specification's `ChallengeV2` and `ReceiptViewV2` hold one verification | R05, T-002-06 |
| The T-023-04 guest-expiry sweep targets parked guests | R06 |
| "Terminal for the submission" in T-011-04 was undefined | R08 |
| T-012-02 replaced the whole hook, which would have dropped the steps of T-011-04 and T-032-04 (second PR #2 review) | R03 |
| The PR-task rules and E-17 still named three progression entry points (second PR #2 review) | Give-up section, README |
| Handoff retries could install a revoked credential or depend on an expired source cookie | R06, T-037-08, T-037-09 |

## Remaining decisions

1. **Recovery after the device loses the parked credential, or after it expires unused (owner, product).** The history stays held but cannot be reached from that browser. Whether to offer a recovery path is a separate product decision, and no PR task adds one. A response lost during a handoff is a different case, now handled in T-037-09.
2. **Change list, product decisions, implementation plan and progress (owner, scope).** They are outside this approval. When authorized:
   - the change list gains entries for R01 to R08;
   - the product decisions record the give-up rule above;
   - `PLAN.md`, which still states 200 PR tasks, matches the milestone plan's 212.
3. **The corruption value for a move of the opponent's piece (technical).** T-002-10 settles it against RULE-VSSP-01. A new value would change the executable specification, which needs a separate authorization.
4. **Provisional settings (technical).** `parkedCookieDays`, `justificationEstimateMinSample`, `benchmarkMinAssessedShare` and `CHESS2GM_RECONCILE_SECONDS` need values. Each is versioned and logged under the existing rule, and the per-principal pending limit must now be at least two.

## Limits

- The review checked the first draft and PR #2 at `06194a8`, `41d4fb7` and `2fe00a6`.
- Validation of the deadlock, admission timing, exhausted-lease path and guest handoff is based on source and task briefs. The PostgreSQL and browser acceptance cases await implementation.
- The probes ran natively; the reviewer reran the corpus in WASM.
- The documentation verifier checks references, the dependency graph, requirement tags and milestone coverage. It cannot check that a brief is correct.
