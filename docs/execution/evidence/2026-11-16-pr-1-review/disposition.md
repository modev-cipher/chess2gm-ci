# PR #1 review: disposition of the findings

Written on 2026-11-16, after the [review report](report.md) of PR head `1e7f7e8`. The report is kept as written. This page says what was decided for each finding, where the corrected text is, and what will close it.

**Scope.** Planning documents only. No application code or migration changed, so nothing here is closed by a run of the application. Each finding is closed when the named PR tasks are merged with the tests they name. The documentation checks passed after the corrections; they prove that references, the dependency graph and requirement tags are consistent, and nothing more.

## Findings of the report

All eleven were checked against the task files at `1e7f7e8`, the [exercise model](../../../EXERCISE_MODEL.md), the [telemetry definitions](../../../GRADING_AND_TELEMETRY.md) and migrations 0001 to 0008. All eleven are valid.

| Finding | Verdict | Correction | Corrected tasks | Change list | Closed by |
| --- | --- | --- | --- | --- | --- |
| PR1-R01 Private exercise content missing from erasure | Valid. `exercise_versions.position_id` has no cascade, and `items` had no owner | An item has an optional owner; a trigger keeps a version's position under the same owner. The export registry classifies every table as owned, shared or mixed. Erasure deletes private verification records, versions, items and positions, in that order | [T-025-04](../../slices/T-025.md), [T-037-06, T-037-07](../../slices/T-037.md), [T-015-03](../../slices/T-015.md) | F-21, DC-23 | Erasure after mining and after recall with no foreign-key failure; another player's content untouched; the all-tables registry test |
| PR1-R02 Lesson boards inside a line escape isolation | Valid | Every board of a worked line and of a contrasting line is a lesson position, guarded in both directions and recorded as shown when the lesson is served. Keys are locked in ascending order | [T-029-01, T-029-02, T-029-04, T-029-05](../../slices/T-029.md) | F-17, DC-20 | A benchmark key at an intermediate ply is refused in both orders and under concurrency; that board is not unseen after the lesson |
| PR1-R03 Outcome record cannot feed fault-family rates | Valid | The outcome record carries a status per fault family that applied. Every grader supplies it. A fault-family projection reads it and nothing else | [T-025-01, T-025-08](../../slices/T-025.md), [T-010-02](../../slices/T-010.md), [T-011-03, T-011-04](../../slices/T-011.md), [T-026-01](../../slices/T-026.md), [T-028-03](../../slices/T-028.md), [T-016-02](../../slices/T-016.md) | F-22, CC-19, DC-24 | Equal levels with different failed checks give different family counts; an unassessed family is in neither count; a retry changes none |
| PR1-R04 Projection loses exposure and difficulty | Valid | Evidence rows are keyed by exposure and difficulty band and count the first submission of each run. The exact shape of each count is stated | [T-016-01, T-016-03](../../slices/T-016.md) | F-24, DC-14 | The report's two counterexamples are tests of both tasks |
| PR1-R05 No public input descriptor | Valid | A prompt (question, options, reasons) is stored apart from the truth-source document and is the only exercise content sent before an answer. One function builds the run start view for every route. Options are ordered by a hash per run | [T-025-01, T-025-04, T-025-05](../../slices/T-025.md), [T-026-04, T-026-06](../../slices/T-026.md), [T-031-01](../../slices/T-031.md) | F-23, CC-18, DC-25 | Every answer form is rendered from the response alone; a capture before the commit holds no key |
| PR1-R06 One-ply entry cannot give the key reply | Valid | A new answer kind, move and reply: one line of one or two moves. The reply entry follows the run's mode | [T-025-01](../../slices/T-025.md), [T-026-01, T-026-04, T-026-06](../../slices/T-026.md) | F-23 | Exemplar 1 answered in a browser with its line; the move alone stays incomplete |
| PR1-R07 Recall cannot start | Valid | Recall also selects repertoire positions never practised, as practice. The schedule starts with the first published outcome | [T-030-03](../../slices/T-030.md), [T-016-04](../../slices/T-016.md) | F-27 | From an empty player: add a line, recall with no seeded schedule, find a due date afterwards |
| PR1-R08 Declined claim leaves two cookies | Valid | A named pending state with three choices. Keeping the history apart parks the guest credential in a cookie that never authenticates; sign-out restores it. Sign-in completion is bound to the browser that began it | [T-037-03, T-037-04, T-037-08, T-037-09](../../slices/T-037.md) | F-25, CC-20 | Browser tests for attach, keep apart and reload before answering |
| PR1-R09 Exposure written before presentation | Valid. The change and edge-case paragraphs contradicted each other | The session row reserves the form. A run and its exposure are created when the item is served, by a command that is safe to replay | [T-032-03, T-032-04, T-032-05, T-032-07](../../slices/T-032.md) | F-26, DC-26 | One run and one exposure at creation; abandoned sessions keep the form spent and record only served positions |
| PR1-R10 Mined accept-set against the admission rule | Valid. The exercise model applies the agreement rule to every accept-set | One admit function, by truth-source type. A mined accept-set stays an unscored draft. The alternative, an engine-only class, is left to the owner | [T-031-03](../../slices/T-031.md), [T-015-03](../../slices/T-015.md) | F-28 | A mined multi-move item stays `DRAFT` through the real function; negative cases per truth-source type |
| PR1-R11 Three missing prerequisites | Valid | The three dependencies are added. The milestone plan and the longest chain were regenerated | [T-011-02](../../slices/T-011.md), [T-028-07](../../slices/T-028.md), [T-037-07](../../slices/T-037.md) | — | The verifier's graph checks |

## Found while correcting

The same kinds of defect, looked for across every PR task after the eleven were fixed.

| Finding | Correction | Corrected tasks |
| --- | --- | --- |
| A staged run's first outcome changed a progression row named by skill and theme while the run was still in its self-check. That names the theme before resolution | A run's outcomes are published when it is resolved. Before that it changes only the unresolved count | [T-016-01, T-016-02, T-016-06](../../slices/T-016.md) |
| Recall needed a validated version, and the admission rule had no case for a repertoire key | The admit function admits it on the player's own stored move, for a private item only | [T-031-03](../../slices/T-031.md), [T-030-03](../../slices/T-030.md) |
| The resolution metrics read blind-check events without depending on the task that writes them | Dependency added | [T-016-02](../../slices/T-016.md) |
| The tablebase keying task is tested with the key grader and did not depend on it | Dependency added; the task index gains T-027 on T-026 | [T-027-05](../../slices/T-027.md) |
| With runs created when served, a member withdrawn during a session cannot start | The `next` command answers "form retired"; the session closes as abandoned | [T-032-04](../../slices/T-032.md) |
| A third party could sign a browser into another account and then collect its guest history through the claim | Sign-in completion requires the state issued to the same browser | [T-037-03](../../slices/T-037.md) |

## Decided by the owner

Four corrections chose between two workable designs. The owner decided each on 2026-11-16; the decisions are in the [product decisions](../../../PRODUCT_DECISIONS.md) and the way each is built is in the [change list](../../../CONTRACT_AND_DATA_CHANGES.md), section 6.

| Question | Decision | Corrected tasks | Closed by |
| --- | --- | --- | --- |
| A mined position with several sound moves | Approved: unscored. Engine-verified scoring may be added later, once validated | [T-031-03](../../slices/T-031.md), [T-015-03](../../slices/T-015.md) | As PR1-R10 |
| A declined guest history | Approved: separate, deleted only on explicit request, identities never mixed | [T-037-09, T-037-08](../../slices/T-037.md) | Neither identity's export, progression or exposure read contains the other's rows; erasing the set-aside guest leaves the account untouched |
| What counts as shown | Revised: every position actually displayed, including boards inside solution lines; not a hidden or merely stored one | [T-025-09](../../slices/T-025.md), [T-012-04, T-012-06](../../slices/T-012.md), [T-026-02, T-026-03](../../slices/T-026.md), [T-013-02](../../slices/T-013.md), [T-028-02](../../slices/T-028.md), [T-030-01, T-030-02](../../slices/T-030.md), [T-032-04, T-032-05](../../slices/T-032.md) | A board at an intermediate ply of a receipt's line is not unseen afterwards; a held-back solution records nothing; a benchmark member met after the session opened is outside the figures |
| First-attempt figures | Approved on conditions: preserved at once; no bias from pending or abandoned runs; counts shown | [T-025-07](../../slices/T-025.md), [T-012-08](../../slices/T-012.md), [T-016-01, T-016-02, T-016-03, T-016-06](../../slices/T-016.md), [T-034-02, T-034-03](../../slices/T-034.md) | A history where every failed first attempt is abandoned gives the same rows as the same history resolved; stored evidence is byte-identical after the sweep |

**How "actually displayed" is tested.** The server cannot observe a screen. A board counts as shown when the server releases it to the player's client in a payload that draws it, whether or not the player steps to it. A solution still held back, a benchmark member not yet served and a lesson not opened are in no payload and are not recorded. Counting a released board that was not looked at errs on the safe side for a benchmark; the opposite error would call a seen position unseen.

**What was checked for these two revisions.**

- Held-out rule of the measurement specification: unchanged as the fixed rule for start positions and lesson boards; extended per player by exposure.
- Form issuing already refuses a form with an exposed member, so wider exposure needs no new rule there. The cost is that a player's unseen forms run out sooner; the status route already reports when none is left.
- A member met elsewhere after its session opened is served as a repeat exposure and left out of the figures; a session with too many such members is incomplete.
- An abandoned run fits the existing resolution table: a first submission and no final audit, the shape a give-up after a commit already has. The guard refuses it with a live job or inside an open deferred-review session.
- Runs made read-only by an account claim would otherwise stay pending for ever; the same sweep closes them.
- The idle limit and the limit on repeat members are provisional settings.

## Limits

- The corrections were reviewed by the same session that wrote them. No independent review was made.
- The search for further undeclared dependencies read named artifacts in prose by a list of terms. A dependency on something no task names could still be missing.
- `reproduce.cjs` and `observations.json` describe `1e7f7e8` and were not regenerated.
- A line a player draws in Guided and removes before submitting never reaches the server and is not recorded as shown.
- Application, database, engine, provider, mobile and device checks were not run; nothing in this change can be exercised by them.
