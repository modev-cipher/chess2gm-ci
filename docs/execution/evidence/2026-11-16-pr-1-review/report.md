# PR #1: detailed review report

**Recommendation: request changes before adopting this revision as the execution plan.**

Reviewed on 2026-11-16. Pull request: [Break the project into milestones and PR tasks](https://github.com/torkiv-labs/chess2gm/pull/1).

| Revision information | Value |
| --- | --- |
| Reviewed head | 1e7f7e8711c588238260ba4e8e9e9c2e2fe1e5d1 |
| Reviewed base | 668fb7566fe9c0448dede541c0752828d2bd70fc |
| Branch | plan/pr-task-breakdown |
| Cumulative diff | 85 files; 5,142 insertions and 67 deletions |
| Task breakdown | 207 PR tasks in 36 work packages; 187 before release and 20 after release |
| Findings | 11 report-local findings, all P2 |
| Review method | Sequential source review, dependency traversal and isolated logical counterexamples |
| Status | Findings documented; no corrective implementation or task execution started |

## Assessment and scope

The PR turns the product roadmap into an execution contract: individual tasks prescribe schemas, routes, ownership boundaries, dependencies, tests and completion criteria. That precision is useful, but it also makes contradictions consequential. An implementer following a task literally can lose evidence needed by a later feature, omit information needed by an input screen, or reach a task before its required artifact exists.

The eleven findings below affect private-data erasure, benchmark isolation, progression, exercise input, opening recall, account transitions, admission rules and dependency order. They should be corrected in the plan before the affected implementation tasks begin. The recommendation concerns the plan's executability and consistency; it is not a claim that these unimplemented features have demonstrated production failures.

P2 means a material correctness or execution problem with a concrete triggering path. No P0 or P1 incident was established. Several findings are incomplete contracts rather than evidence that every possible implementation would fail: a careful implementer could add the missing behavior, but that requires a decision the task breakdown currently leaves unstated or contradicts.

The review covered the cumulative PR diff, all 36 PR-task files, the task rules and milestone plan, the changed verifier, and relevant product decisions, exercise, telemetry, measurement and foundation contracts. Existing migrations and storage code were inspected where they constrain the proposed plan. It did not perform a new comprehensive application-security audit or establish runtime, engine, device, provider, content-rights or learning-effect acceptance. No independent subagent review was used.

The source links in each finding are pinned to the reviewed commit. Report identifiers PR1-R01 through PR1-R11 are local to this report; they do not add findings to the canonical F-series change list or record owner approval.

## Finding index

| ID | Priority | Finding | Primary tasks |
| --- | --- | --- | --- |
| PR1-R01 | P2 | Private exercise ownership is missing from the erasure contract | T-037-06, T-037-07 |
| PR1-R02 | P2 | Lesson intermediate boards escape benchmark isolation and exposure | T-029-02, T-029-05 |
| PR1-R03 | P2 | Outcome records omit evidence required for fault-family metrics | T-025-08, T-016-02 |
| PR1-R04 | P2 | The evidence projection does not specify the dimensions its estimator needs | T-016-01, T-016-03 |
| PR1-R05 | P2 | No public input descriptor supplies quick-item prompts and choices | T-025-05, T-026-06 |
| PR1-R06 | P2 | One-ply quick entry cannot answer the required key-reply exemplar | T-026-01, T-026-06 |
| PR1-R07 | P2 | Repertoire recall has no first-attempt scheduling path | T-030-03, T-016-04 |
| PR1-R08 | P2 | Declining a guest-history claim leaves conflicting cookies | T-037-03, T-037-04, T-037-08 |
| PR1-R09 | P2 | Benchmark creation records exposure before later items are served | T-032-03, T-025-09 |
| PR1-R10 | P2 | Mined accept-set admission contradicts the shared admission rule | T-015-03, T-031-03 |
| PR1-R11 | P2 | Three consumers lack prerequisites for artifacts they use | T-011-02, T-028-07, T-037-07 |

## PR1-R01 — Private exercise ownership is missing from erasure

**Primary location:** [T-037-07, lines 126–130](https://github.com/torkiv-labs/chess2gm/blob/1e7f7e8711c588238260ba4e8e9e9c2e2fe1e5d1/docs/execution/slices/T-037.md#L126-L130).

**Evidence.** T-015-03 creates an item and exercise version for a personal position. T-030-03 creates a private position and exercise version for repertoire recall. T-025-04 defines items without an ownership column. The erasure task then categorically lists items as shared rows that are never deleted. The export registry in T-037-06 does not explicitly classify these private exercise records, and its completeness check centers on tables with a principal_id column.

There is also an existing relational constraint: [migration 0001](../../../../apps/api/migrations/0001_backend_core.sql) defines exercise_versions.position_id as a foreign key to positions, without cascading deletion. Deleting a private position therefore requires first dealing with its dependent exercise versions and their dependents.

**Trigger and consequence.** A player generates a personal exercise or practices repertoire recall, then requests erasure. The plan does not define how the item's private status is derived or how private item/version/verification records enter the purge registry. An implementation that follows the listed registry without those dependents can fail at the position foreign key. Deleting the versions alone still leaves the task's blanket instruction to retain every item, including any private source metadata stored on it.

This is an ownership-contract defect. The foreign-key dependency is source-verified; an actual erasure job was not executed.

**Recommended correction.** Define which exercise records are shared and which are privately owned, either through explicit ownership or a documented, enforced relation to the owned position. Include all indirectly owned dependents in export/erasure registry coverage. Specify a deletion order that removes private exercise dependents before private positions while preserving shared content referenced by other players.

**Acceptance evidence.** Exercise guest and account erasure after personal mining and repertoire recall. Assert that private source metadata, applicable versions and verification records are gone, private positions can be deleted without constraint failures, and another player's shared content and evidence remain intact. Repeat after interruption and through the restore/tombstone procedure.

## PR1-R02 — Lesson intermediate boards escape isolation and exposure

**Primary location:** [T-029-05, lines 88–96](https://github.com/torkiv-labs/chess2gm/blob/1e7f7e8711c588238260ba4e8e9e9c2e2fe1e5d1/docs/execution/slices/T-029.md#L88-L96).

**Evidence.** T-029-01 defines an example as a position with a worked line and a contrasting case. T-029-04 renders example boards with a stepper. T-029-05 prescribes one lesson_positions row for each example position and contrasting position. T-029-02 records exposures from those rows. It does not explicitly register the intermediate boards produced by the worked line.

**Trigger and consequence.** An intermediate board reached by the lesson stepper has the same normalized key as a benchmark item, while the lesson's two initial boards have different keys. Root-only registration misses that board in both the database pool guard and the exposure lookup. The player can consequently study a board that a later benchmark treats as unseen.

The attached reproduction uses a legal worked line from the initial board and a separate contrasting position. Every intermediate board has a different key from the registered roots. This demonstrates the omitted-position case; it does not execute the proposed future SQL triggers.

**Recommended correction.** Replay the full set of lines the lesson can display and register every displayed board key, including applicable contrasting-line continuations. Define how those keys participate in the same transaction and key-lock protocol as the existing two-direction pool guard. Make exposure tracking consume that complete position set.

**Acceptance evidence.** Place a benchmark key at an intermediate ply rather than at an example root. Verify refusal in both insertion orders and under concurrency. Serve the lesson and verify that the intermediate key is no longer unseen. Include duplicate positions, transpositions, old-version backfill and atomic refusal of a colliding lesson.

## PR1-R03 — Outcome records omit required fault-family evidence

**Primary location:** [T-025-08, lines 155–167](https://github.com/torkiv-labs/chess2gm/blob/1e7f7e8711c588238260ba4e8e9e9c2e2fe1e5d1/docs/execution/slices/T-025.md#L155-L167).

**Evidence.** The prescribed outcome record carries coarse decision and justification levels, context, version references and an audit identifier. It does not carry fault families or rule applicability/assessment status. T-016 explicitly forbids reading audit internals, while T-016-02 requires one count per run and fault family.

The [grading specification](../../../GRADING_AND_TELEMETRY.md) defines an initial fault rate as runs containing fault X divided by runs where X was applicable and assessed under the original configuration. Those numerator and denominator memberships require more information than FULL, PARTIAL, NOT_YET or NOT_ASSESSED at the whole-outcome level.

**Trigger and consequence.** Two first attempts receive the same decision and justification levels but fail different required checks. Another attempt has a particular rule unassessed. Their coarse outcome values cannot identify which fault-family numerator or assessed-opportunity denominator to update. An audit_id pointer does not solve that problem while downstream audit inspection is forbidden.

**Recommended correction.** Extend the outcome boundary with a bounded, versioned summary of the verified fault families and applicable/assessed opportunities that progression actually needs, or define a companion immutable summary emitted by the assessment writer. Preserve the stage-safe publication barrier and original evaluator provenance. This summary must not invent psychological causes.

**Acceptance evidence.** Build histories whose coarse levels match but whose fault families or applicability differ. Verify distinct, correct family metrics from the allowed source records alone. Rebuild must agree with incremental updates; retries and later repair must leave the first-attempt family counts unchanged; unassessed rules must enter neither numerator nor denominator.

## PR1-R04 — The projection does not specify the estimator's required dimensions

**Primary locations:** [T-016-01, lines 14–20](https://github.com/torkiv-labs/chess2gm/blob/1e7f7e8711c588238260ba4e8e9e9c2e2fe1e5d1/docs/execution/slices/T-016.md#L14-L20) and [T-016-03, lines 58–62](https://github.com/torkiv-labs/chess2gm/blob/1e7f7e8711c588238260ba4e8e9e9c2e2fe1e5d1/docs/execution/slices/T-016.md#L58-L62).

**Evidence.** The evidence projection is grouped by principal, mode, skill, theme, depth, purpose and truth-source type. It specifies decision/justification counts and separate first-exposure and repeat totals, but no joint outcome-by-exposure structure or difficulty grouping. The estimator must use first exposures, exclude repeats and account for each item's difficulty while reading this projection exclusively.

**Concrete counterexample.** Keep all other grouping fields and the final timestamp equal:

| History | First exposure | Repeat exposure | Aggregate decisions | Exposure totals |
| --- | --- | --- | --- | --- |
| A | FULL | NOT_YET | FULL: 1; NOT_YET: 1 | First: 1; repeat: 1 |
| B | NOT_YET | FULL | FULL: 1; NOT_YET: 1 | First: 1; repeat: 1 |

The prescribed flat counts are identical. The first-exposure success count is one in A and zero in B. Similarly, one success and one failure at difficulty band 1 produce the same flat counts as those outcomes at band 5, with the difficulty distribution lost.

**Consequence and qualification.** These aggregates cannot recover the inputs the later estimator requires. The JSON columns could retain additional dimensions, but their required structure is not specified; this is a missing contract, not a claim that JSONB cannot store them.

**Recommended correction.** Define joint counts or a separate estimator projection preserving first cognitive attempt, exposure kind and frozen difficulty/content provenance, with the mode, purpose and version boundaries already required. Retain raw eligible events if the selected estimator needs more than aggregate counts.

**Acceptance evidence.** Include both counterexamples, retry histories and unknown outcomes. Verify that the required input distinctions survive incremental updates and rebuilds, and that open benchmark outcomes remain unpublished.

## PR1-R05 — The client lacks a public exercise input descriptor

**Primary location:** [T-025-05, line 100](https://github.com/torkiv-labs/chess2gm/blob/1e7f7e8711c588238260ba4e8e9e9c2e2fe1e5d1/docs/execution/slices/T-025.md#L100).

**Evidence.** The start-run response adds interaction and answerKind to the position and run context, while excluding the truth-source document. T-026-06 nevertheless requires a reason chooser, multiple forms of closed answer and plan choices. CLOSED_ANSWER alone does not tell the screen whether to render bands, a square selector, a piece selector, a pawn move or plan options. The response also lacks the item's question and reason identifiers/text. No other task defines a learner-facing route that supplies this public subset.

**Trigger and consequence.** Start a plan-choice or move-plus-reason item. The screen has a position and broad answer category but cannot construct the item-specific question and permitted choices. Returning the whole truth-source document would introduce a separate disclosure failure because it includes keyed correctness information.

**Recommended correction.** Define a public prompt/input projection with the answer subtype, question, non-keyed option identifiers/text and applicable capture requirements. Keep keyed mappings, correct answers, explanations, hidden themes and verification internals outside it. Own this shape in the contract step and use it consistently in practice, lessons and benchmark presentation.

**Acceptance evidence.** Render every supported answer form from the public payload alone. Verify that option identifiers round-trip through validation and that captures contain no key, keyed reason mapping or unreleased explanation. Include reloads and the fixture adapter as well as the HTTP adapter.

## PR1-R06 — One-ply entry cannot answer the key-reply exemplar

**Primary location:** [T-026-06, lines 114–122](https://github.com/torkiv-labs/chess2gm/blob/1e7f7e8711c588238260ba4e8e9e9c2e2fe1e5d1/docs/execution/slices/T-026.md#L114-L122).

**Evidence.** T-026-06 specifies one-ply entry and requires exemplars 1, 2, 5, 6, 7 and 12 to be answerable. Exemplar 1 in the [exercise model](../../../EXERCISE_MODEL.md) requires a move and key reply. T-026-01 explicitly says that a prepared solution with a required key reply gives justification NOT_YET for the move alone.

**Trigger and consequence.** The learner identifies both moves but is restricted to entering the first. Submission supplies incomplete justification, and the immediate policy then closes the item at its first submission. Successful entry of the required exemplar is impossible through the prescribed screen.

This is separate from PR1-R05: supplying the missing public descriptor does not itself add the missing input capability.

**Recommended correction.** Support an authored short-line bound in the quick-item flow, or route that case to a compatible capture flow with immediate review. Tell the client the required input shape without sending the key reply. Preserve each assistance mode's legal-validation and Strict recording rules.

**Acceptance evidence.** Complete exemplar 1 through the browser using the required line and receive the expected separate decision and justification outcomes. Verify that the move alone remains incomplete, no key reply is revealed before submission, and transport replay creates no additional cognitive attempt.

## PR1-R07 — Repertoire recall has no bootstrap path

**Primary location:** [T-030-03, lines 52–56](https://github.com/torkiv-labs/chess2gm/blob/1e7f7e8711c588238260ba4e8e9e9c2e2fe1e5d1/docs/execution/slices/T-030.md#L52-L56).

**Evidence.** T-030-01 stores repertoire moves. T-030-03 chooses a due repertoire position from the retention review schedule. T-016-04 creates that schedule after an outcome. The breakdown does not seed a schedule for newly entered moves or specify selection of never-practised repertoire positions.

**Trigger and consequence.** A new player adds a repertoire line and starts recall. There is no prior recall outcome and therefore no due retention item. The initial attempt needed to create the first schedule cannot be selected. Tests that begin with an already populated due schedule would miss this path.

**Recommended correction.** Define a first-practice path for newly added repertoire positions. Either select never-practised positions alongside due reviews, or create the required item/initial eligibility when the repertoire change is accepted. Distinguish initial practice from measured retention; seeding eligibility must not fabricate a completed attempt.

**Acceptance evidence.** Start with an empty principal, add a line through the real route, and immediately start recall without manually seeding the schedule. Complete the attempt, observe a later retention due date, and test a replacement move, removal, daily limits and benchmark-key refusal.

## PR1-R08 — Declining history attachment leaves conflicting cookies

**Primary location:** [T-037-03, lines 48–52](https://github.com/torkiv-labs/chess2gm/blob/1e7f7e8711c588238260ba4e8e9e9c2e2fe1e5d1/docs/execution/slices/T-037.md#L48-L52).

**Evidence.** Sign-in sets a session cookie. Ordinary requests with both a guest credential and a session are rejected. T-037-04 clears the guest cookie after a successful claim, while T-037-08 asks whether the player wants to attach the device's guest history. The task set does not define a credential transition when the player declines.

**Trigger and consequence.** A device holds guest history. The player signs into an existing account and declines attachment. Both HttpOnly cookies remain, so subsequent ordinary requests meet the explicit rejection rule. JavaScript cannot repair this by deleting the guest cookie. The user has completed sign-in but cannot proceed through the normal authenticated path under the written contract.

**Recommended correction.** Define and test the decline transition. The server must leave an unambiguous active credential state while honoring the player's history-attachment choice. If claim proof is preserved temporarily during sign-in, specify its scope, lifetime and cleanup. Do not silently attach a history to avoid the conflicting-cookie case.

**Acceptance evidence.** Cover sign-in with guest history followed by accept, decline and interrupted claim. After decline, session read, training and sign-out must work. Reconnect and reload must preserve the selected identity, while ambiguous requests remain rejected outside the intentionally authorized transition.

## PR1-R09 — Benchmark creation records exposure before presentation

**Primary location:** [T-032-03, lines 50–54](https://github.com/torkiv-labs/chess2gm/blob/1e7f7e8711c588238260ba4e8e9e9c2e2fe1e5d1/docs/execution/slices/T-032.md#L50-L54).

**Evidence.** The change paragraph creates one run per benchmark item and explicitly writes the exposure records at session creation, while returning only the first item. The edge-case paragraph says exposure is written when an item is served, not when the session opens. T-025-09 already prescribes exposure insertion in the start-run transaction.

**Trigger and consequence.** Open a multi-item benchmark and leave before requesting the second item. The change paragraph records all items as shown, including items never returned to the client. That corrupts exposure semantics and timestamps. Since activity timing is derived from exposure, eager exposure can also include waiting for earlier items in later-item durations.

Spending an abandoned form is an intentional policy. It does not require labeling every unshown position as a presentation; reservation/spent-form state and observed exposure are different records.

**Recommended correction.** Choose a coherent lifecycle: reserve form slots first, then create each run/exposure when served, or explicitly separate run reservation from the existing exposure writer. Keep abandonment and no-form-reuse behavior intact.

**Acceptance evidence.** At session creation, only the first served position has exposure. Requesting the next item records its presentation once. Reload and command replay add no duplicate exposure. Abandonment spends the form while retaining an accurate record of which positions were actually served.

## PR1-R10 — Mined accept-set admission contradicts the shared rule

**Primary location:** [T-015-03, line 50](https://github.com/torkiv-labs/chess2gm/blob/1e7f7e8711c588238260ba4e8e9e9c2e2fe1e5d1/docs/execution/slices/T-015.md#L50).

**Evidence.** T-015-03 automatically constructs a prepared solution when one move is clear and an accept-set when several moves are within the margin. It requires both to become VALIDATED through the shared admit function on engine evidence alone. [T-031-03](../../slices/T-031.md) instead requires the author, engine and an independent reading to agree, with explicit engine/tablebase-only exceptions for prepared solutions and tablebase keys. Accept-sets are not listed as an exception.

**Trigger and consequence.** A mined position has multiple sound moves. The producer has engine evidence but no authored/independent readings. The specified shared admission function must keep it DRAFT, contradicting the producer's promised VALIDATED result. Bypassing that function would undermine the common verification boundary.

**Recommended correction.** Reconcile the rules explicitly. If automatically generated, purely engine-judged move sets are intended to have a different verification class, name its permitted use and limitations in the exercise/admission contracts and tests. Otherwise keep these items unscored until the existing agreement requirement is met. Do not silently weaken the rule for authored positional or strategic judgements.

**Acceptance evidence.** Invoke the real admit function for a mined multi-move item and assert the intended eligibility state and verification provenance. Add negative cases proving that the chosen correction does not admit unverified authored reason choices, keyed judgements or disputed accept-sets.

## PR1-R11 — Three consumers lack consumed prerequisites

**Primary location:** [T-037-07 dependency line](https://github.com/torkiv-labs/chess2gm/blob/1e7f7e8711c588238260ba4e8e9e9c2e2fe1e5d1/docs/execution/slices/T-037.md#L121).

The following omissions were checked against the complete transitive dependency graph, not just the immediate dependency lines:

| Consumer | Required producer | Artifact consumed | Producer is an ancestor |
| --- | --- | --- | --- |
| T-011-02 | T-010-01 | Shared Facts type used by scoring | No |
| T-028-07 | T-028-06 | Engine play-out opponent whose latency is measured | No |
| T-037-07 | T-037-06 | Export registry used as the purge registry | No |

**Trigger and consequence.** Execute only the declared prerequisites, then start one of these consumers. Its specified artifact need not exist. In particular, erasure uses a registry introduced by the separate export task, and the play-out evidence task requires measurements from an opponent that has not necessarily been implemented.

The task rules make these omissions consequential: a task may start once its own dependencies are merged, and an implementer must stop rather than assume undeclared work exists or choose another design. These are named shared artifacts with identifiable producer tasks.

**Recommended correction.** Add the three producer dependencies, regenerate the milestone/task order and recompute any affected critical-path figures. The attached traversal checked the proposed additional edges in memory and found no cycle. The actual task files have not been changed by this report.

**Acceptance evidence.** Require each producer to be reachable from its consumer, keep the whole graph acyclic, and verify the work-package and milestone constraints. If a machine-readable shared-artifact registry is added, check these edges through that registry; do not expect a text-reference regex to infer an unnamed type/file producer.

## Why the existing checks remain green

The documentation suite verifies useful properties: registered documents and relative links, preserved reference hashes, executable examples and fixtures, contract regressions, dependency validity/cycles, requirement tags and task references.

The [new consistency test](../../../verification/consistency.test.cjs) inspects explicit task identifiers in the task text. It can reject an identifier mentioned without an ordering relationship. It cannot identify that a reference to an export registry, a Facts type or an engine opponent implicitly consumes a different task. Its coverage checks also establish that requirements are tagged, not that every proposed schema can carry the information those requirements need.

Likewise, matching aggregate rebuilds do not establish that an aggregation retains the right dimensions. Both implementations can lose the same information. Future browser tests that seed schedules or use hand-built input fixtures can also miss first-use and public-payload gaps unless those paths are explicit.

Passing documentation checks remains valid evidence for their stated scope. It does not close the findings above.

## Verification and reproducibility

The initial review ran the documentation dependency installation and suite successfully: 34 of 34 tests passed. During report preparation, those commands were run again and their output saved beside this report.

| Check | Evidence and interpretation |
| --- | --- |
| Documentation dependency installation | [docs-install.log](docs-install.log) |
| Documentation verification | [docs-verify.log](docs-verify.log); documentation/specification scope only |
| Dependency and isolated counterexamples | [observations.json](observations.json) |
| Reproduction source | [reproduce.cjs](reproduce.cjs) |
| Source identity | Reviewed head/base and SHA-256 hashes of relevant source files in observations.json |
| Environment | Node v24.15.0 and npm 12.0.2 were observed for report preparation |

From the repository root:

    npm --prefix docs ci --ignore-scripts
    npm --prefix docs run verify
    node docs/execution/evidence/2026-11-16-pr-1-review/reproduce.cjs

The reproduction script reads the task files, checks the three dependency pairs, checks the proposed additions for cycles, constructs the projection counterexamples, and replays a legal lesson line using the installed documentation chess.js dependency. It does not execute a future projection, SQL pool guard, account flow or erasure service. The JSON evidence describes that scope explicitly.

The report was added to the documentation registry so its relative artifact links are checked. Verification after report creation applies to the working tree containing this report; the findings and pinned source links still refer to PR head 1e7f7e8. The evidence records whether the reviewed source files differ from HEAD.

Application verification, Rust checks, PostgreSQL integration, real engine searches, provider calls, mobile builds and device tests were not run for this report. No throughput, detector accuracy, chess improvement or content-rights claim is established. The observed report-preparation toolchain also does not claim validation under the root application's separately pinned toolchain.

## Suggested correction order

1. Correct the outcome and estimator contracts first: PR1-R03 and PR1-R04. Their schemas constrain progression, diagnosis and allocation.
2. Define the public input contract and required short-line interaction: PR1-R05 and PR1-R06. Re-run exemplar coverage against both the submission and learner-facing payload shapes.
3. Complete ownership and account transitions: PR1-R01 and PR1-R08. Align the registry and flow tests before account/erasure implementation.
4. Complete position presentation semantics: PR1-R02 and PR1-R09. Test intermediate boards and unshown benchmark members explicitly.
5. Resolve recall bootstrap and admission rules: PR1-R07 and PR1-R10. Exercise the first-use paths through their shared services.
6. Apply PR1-R11's dependency corrections, regenerate the plan and recheck the final graph after all contract ownership changes.

These corrections fit within the existing architecture and retained product scope. Recommendations involving a changed verification policy remain proposed engineering choices until reconciled with the canonical contracts and applicable owner decisions.

## Completion criteria for a follow-up review

Each finding should have a disposition that identifies the corrected task/contract text, the owning implementation task and the evidence required to close it. The follow-up should recheck the cumulative revision and the affected interfaces, not only the individual edited paragraphs. Run documentation verification after the plan changes; run the named application checks when those behaviors are actually implemented.

This report records the review and its evidence. It changes no application code, migration, executable contract, product decision, task dependency or task status.
