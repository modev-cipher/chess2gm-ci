# Analysis and discovery state machines

## Learner lifecycle

| State | Event/guard | Next state and durable effect | Learner disclosure |
| --- | --- | --- | --- |
| ORIENTATION | Open position and choose assistance | ANALYZING; create run/mode | Objective context and instructions only |
| ANALYZING | Move/fork/prune/evaluate | ANALYZING; ordered draft revision | Mode-permitted input assistance only |
| ANALYZING | Checkpoint | ANALYZING; append declared delta | Guided verification; Standard/Strict silent |
| ANALYZING | Commit; draft structurally valid | AUDITING; append immutable submission | Operational progress only |
| AUDITING | Cancel | ANALYZING; keep submitted snapshot and cancel job | No chess findings |
| AUDITING | Complete, no applicable unresolved fault | RESOLVED; append INITIAL_SUCCESS, INITIAL_ASSISTED_SUCCESS, UNASSISTED_CORRECTION or ASSISTED_CORRECTION from retained original/assistance evidence | Receipt allowed once any timed-block barrier closes |
| AUDITING | Complete, flaw remains and no help delivered | SELF_CHECK; attach internal audit | Generic self-check only |
| AUDITING | Complete after help, flaw remains | SPARRING; attach internal audit | Already permitted assisted context |
| AUDITING | Partial/failure | RECOVERABLE_ERROR | Retry/leave; grade unknown |
| SELF_CHECK | Edit/retry | ANALYZING; new draft based on prior submission | No location/solution hint |
| SELF_CHECK | Explicit help or accepted progression offer | PINPOINT; append stable assistance authorization before returning a clue; acknowledgement is separate | Reveal relevant breakdown location |
| PINPOINT | Start board challenge | SPARRING; use validated legal ancestor/challenge | Location and relevant opponent resource allowed |
| SPARRING | Wrong/incomplete move | SPARRING; append attempt, validate alternatives | Concrete feedback within current assistance tier |
| SPARRING | Request stronger hint | SPARRING; append GEOMETRIC_HINT delivery | Bounded geometric clue |
| SPARRING | Every required fault of the latest snapshot’s canonical completed audit has verified challenge repair | RESOLVED; reference retained challenge attempts/verifications | Full receipt permitted after any block barrier; original flawed submission stays unchanged |
| RESOLVED | View receipt | RECEIPT | Full score, alternatives and supported human probabilities |
| RECEIPT | Next position / finish session | ORIENTATION / SESSION_SUMMARY | Summary/replay |
| Any unresolved state | Leave/skip | SUSPENDED / SKIPPED | No mastery credit; preserve evidence |
| Any unresolved state | Explicit give-up and solution request | RESOLVED with GIVEN_UP | Receipt permitted, not success |
| SUSPENDED | Resume | Restore last durable safe state | Do not replay delivered hints as new events |

Retries after operational failures reuse submission identity; learner revisions create new submissions. Only the review controller releases pinpoint/receipt payloads, based on durable authorization/resolution evidence. Missing network acknowledgement cannot establish that a clue was unseen. Give-up can resolve while original auditing is incomplete, with unknown audit references rather than fabricated findings. In a timed six-position block, disclosure additionally waits for a durable block-completion/explicit-exit barrier; original timed attempts remain unchanged. [Version-2 contracts](specification/backend-core.ts) and the [core blueprint](BACKEND_CORE_BLUEPRINT.md) define these corrected paths.

## Blind self-check stage — approved 2026-11-13

The backend offers a blind self-check in staged deep analysis. The commands store the offer and answer in the review ledger. The learner review view is tracked in T-012-04.

| State | Event/guard | Next state and durable effect | Learner disclosure |
| --- | --- | --- | --- |
| ANALYZING | Commit of a deep-analysis run; no blind check yet offered for this run | BLIND_CHECK; append immutable Attempt 1; its audit may run in the background | "Review your analysis" only. Nothing indicates whether a flaw exists |
| BLIND_CHECK | Confirm unchanged | AUDITING on Attempt 1; record the blind check as confirmed | Operational progress only |
| BLIND_CHECK | Revise and commit | AUDITING on the new snapshot; append a new submission referencing Attempt 1 and marked as a blind-check revision | Operational progress only |
| BLIND_CHECK | Leave, skip or give up | As for any unresolved state | As existing rules |

Rules:

- The blind check is offered once per run, for every deep-analysis first submission, whether or not Attempt 1 is sound. Its payload carries no audit finding.
- Attempt 1, its audit and its initial faults stay immutable. Initial fault rates still use Attempt 1.
- If the latest snapshot is sound, the run resolves. A flawed Attempt 1 repaired at the blind check is an unassisted correction, recorded as made before any flaw notice. A sound Attempt 1 changed into a flawed snapshot is recorded as such and continues to SELF_CHECK.
- If a flaw remains, the existing SELF_CHECK, PINPOINT and SPARRING transitions apply unchanged.
- The stage does not exist for fluency items, clocked blocks, benchmark tests or play-outs. It belongs to the staged-discovery review policy only.
- It follows the commit, so Strict keeps no pre-commit interventions.
- A blind revision never cancels the audit of Attempt 1. Both audits complete. The run is classified only when the Attempt 1 baseline exists; if that audit cannot complete, the run stays in the recoverable-error state and is not given an outcome that guesses at Attempt 1.
- Nothing the player can observe during the stage depends on the audit: no status, progress figure or timing of the review screen changes with its result.

Review policies other than staged discovery (deferred to the end of a block, and immediate explanatory feedback) and the play-out interaction are described in the [exercise model](EXERCISE_MODEL.md). Their behaviour was confirmed on 2026-11-14 (immediate feedback for fluency and lesson items; stop-and-retry play-out in practice, uninterrupted in assessment). They are working designs in contract terms and have no transitions here yet. Three points are fixed for when they are written ([contract and data change list](CONTRACT_AND_DATA_CHANGES.md), section 3): an item that ends at one submission with a wrong answer resolves as closed without correction, never as a give-up or a success; the effective review policy is frozen on the run when the server creates it; and each play-out attempt is sealed as one immutable submission.

## Input substates

ANALYZING contains idle, dragging, destination disambiguation (Guided/Standard only), evaluation tagging and checkpoint recording. Escape/pointercancel exits transient input without changing a committed node. Outside-board drops register no move. A promotion requires explicit Q/R/B/N selection in every mode; the selector must not recommend which wins. Strict tap is origin then destination, with no legality-filtered menu. Mode change restarts a linked run rather than mixing assistance in one submission.

## Audit jobs

QUEUED → RUNNING → COMPLETE/PARTIAL/FAILED/CANCELLED. Expired running work can be reclaimed only with a new lease epoch. Results match job ID, work-unit ID, submission ID, digest, manifest, coverage key and current lease token. COMPLETE requires every required planned unit; budget-limited/unsupported results remain partial. CANCELLED cannot become COMPLETE from a late message. A RECOVERY job keeps the submission/original evaluator; analytic REPROCESS work keeps explicit supersedes lineage and cannot replace the original completed baseline. Recovery never mutates Attempt 1 or advances a learner attempt count.

## Ordering and finality rules

Run locks serialize commits, help and resolution. Completion of an old audit cannot resolve a newer committed snapshot. For any success, verify the latest snapshot's original-config completed baseline, or all its faults through assisted challenge evidence. Analytic reprocessing is retrospective evidence. Keep the first original baseline separately; `INITIAL_*` names retain original correctness, while first/final submission identities establish actual resolution timing. No post-resolution submissions/help may be added; later audit completion may append evidence without rewriting resolution.

Before the first commit, give-up records null submission/audit IDs and no cognitive attempt. After a commit but before assessment, give-up retains the latest submission with unknown audit references. A solution authorization and terminal give-up commit atomically. Pinpoint/geometric help requires a completed flawed source snapshot; a skipped/failed audit cannot invent one. A pending or cancelled operational job keeps its immutable accepted input; cancellation is not an undo of the submission. V2 learner projection shape and durable disclosure authorization are both required.

The [database transaction contract](DATABASE_DESIGN_REVIEW.md) distinguishes mutable run-state projections from authoritative evidence. Persist self-check opportunities/help requests, commit state transitions with their evidence, and serialize block close/membership. A closed timed block cannot reopen or gain new runs. Complete block start/deadline orchestration and full stage controllers remain future task acceptance.

The [core execution contract](CORE_EXECUTION_REVIEW.md) defines stale-command and repeated-response rules. A new commit names its expected prior submission; replaying an accepted command returns its prior effect before checking a now-stale precondition. Self-check opportunities and explicit help requests precede pinpoint authorization; geometric help follows pinpoint for the same snapshot. Challenge input requires that snapshot to be current at entry and the run unresolved. Historical pre-resolution challenge evidence remains retained when newer work arrives; a late verification cannot change a completed resolution. Stage payloads name the immutable source and assistance authorization. These full service guarantees remain T-002/T-007/T-012/T-013 acceptance work; selected schema checks do not establish runtime sequencing.

Under the owner's [training-policy confirmations](PRODUCT_DECISIONS.md), the faults that block resolution concern required task evidence or evidence supporting the final decision. Non-required abandoned alternatives remain process feedback. This clarifies the fault set; it does not bypass verification of required defenses. At timed-block expiry, close the block barrier and offer review without auto-submitting drafts or auto-giving-up runs. Unsubmitted work remains unsubmitted. A block clock runs through interruptions; 3/6/9 checkpoints instead use paused/resumed active-thinking time and are not automatically cognitive submissions. The full controller/clock/task semantics remain acceptance work described in the [training review](TRAINING_INTELLIGENCE_REVIEW.md).
