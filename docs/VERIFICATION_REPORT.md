# Documentation verification report

## Current status — 2026-10-25 core review

The dated sections below retain their historical scope; earlier NOT_STARTED/unimplemented statements are not current task statuses. The [final core review](FINAL_CORE_REVIEW.md) records current corrections and observed checks, and the [task index](execution/README.md) records T-001 CHECKS_PASSED plus partial T-002/T-007 IN_PROGRESS. V2 is a draft contract with complete runtime/controller migration still pending. Frontend/mobile/UI/UX checks were excluded from this pass. Documentation results alone do not establish backend acceptance.

The later [database review](DATABASE_DESIGN_REVIEW.md) records migration 0008, actual database regressions, small populated upgrade/additive-column checks and explicit scale/role/feature-schema limits. Its dated evidence supplements the earlier results below.

The subsequent [core execution review](CORE_EXECUTION_REVIEW.md) records draft service/worker/disclosure contract corrections and their separate [evidence](execution/evidence/2026-10-25-core-execution-review/evidence.json). Six newly reproduced contract regressions do not establish implemented training HTTP routes, real workers or engine truth. Database/runtime sources remain unchanged from the earlier database review.

The later [training-intelligence review](TRAINING_INTELLIGENCE_REVIEW.md) concerns product logic, source interpretation and domain contract meaning. Its [evidence](execution/evidence/2026-10-25-training-intelligence-review/evidence.json) separates owner answers, documentation/shape checks, synthetic chess/model demonstrations and unrun real learning/detector validation. It implements no training backend or UI behavior and does not supersede earlier runtime evidence with a teaching-effectiveness claim.

## Scope

This report covers the consolidated document baseline, normative runtime schemas, full synthetic fixture inputs/examples, relative file links and preserved input hashes. [Machine-readable results](verification/results.json) records the actual toolchain and executed outcomes. This is scoped self-verification, not independent review.

## Checks

- Compile executable contract specifications with TypeScript strict settings and Zod 3.24.4.
- Execute 25 documented chess/protocol cases and validate complete accepted/rejected JSON examples.
- Check canonical document presence and relative file links; reject unresolved chat citation markers in canonical text.
- Verify hashes of the existing corpus and archived supplied drafts/chat.
- Confirm all 24 application task briefs exist; execution statuses are maintained separately in the task index/progress.

## Observed result (2026-10-18)

`npm --prefix docs run verify` passed for the saved baseline: 61 canonical Markdown documents, 567 relative file links, 67 unchanged reference hashes, 25 executable chess/protocol cases and 10 complete JSON examples. TypeScript 5.7.3, Zod 3.24.4, chess.js 1.4.0 and Node v22.23.2 are recorded in the machine-readable result. The source index contains 121 extracted identifiers across 25 extraction files; these are implementation candidates, not 121 verified detectors.

## Limits and remaining gates

The subsequent Rust/mobile research update on 2026-10-20 passed the documentation checks with 62 canonical documents, 595 relative links, 67 preserved reference hashes, 25 executable documentation cases, 10 schema examples and matched coverage of 28 product requirements. Requirement coverage now compares the product inventory with traceability rather than hardcoding the old count. Generated check dates use the execution's UTC date rather than the old fixed baseline date.

Separately, the [stack review](STACK_FEASIBILITY_REVIEW.md) records 11 native chess replay cases passing in each of two Rust libraries, a successful Android ARM64 Rust target type-check, and a Serde/type/schema/JSON-number research probe. This is neither full contract migration nor mobile application acceptance. The regular npm verifier does not execute that separate Cargo probe. All 24 application tasks remain NOT_STARTED.

The repository/backend documentation update was checked on 2026-10-20 with `npm --prefix docs ci --ignore-scripts` followed by `npm --prefix docs run verify`. Both exited successfully: 61 canonical documents, 570 relative links, 67 preserved reference hashes, 25 executable cases and 10 complete schema examples. This verifies the revised documentation baseline, not a web/API implementation or a hosting benchmark.

Application code, actual browser workers, Stockfish/Maia integration, detector accuracy, model licensing/rights clearance, device performance, accessibility behavior, cloud sync/security, deployment and coaching effectiveness remain unimplemented/unrun. No title-improvement, universal zero-regression or zero-leakage guarantee is claimed.

Product scope and the owner's latest mode/discovery/Attempt-1 decisions are specified. Framework/deployment, model adapter/rights, selected asset licenses and later identity/provider/billing decisions are identified in [open questions](OPEN_QUESTIONS.md). Full source availability and an identifier index do not prove every original page/video was audited. Historical examples remain reference material pending grounding.

## Independent hybrid/frontend follow-up

The later independent hybrid/frontend review passed `npm --prefix docs ci --ignore-scripts` and `npm --prefix docs run verify` on 2026-10-20: 63 canonical documents, 67 preserved historical/corpus hashes, 25 fixture cases and 10 complete schema examples. The machine-readable result records the current relative-link count. The separate research probe passed two known perft counts, selected cozy geometry/notation/hash and esca PGN assertions, and dependency compilation for Axum 0.8.9/Tokio 1.54.0/SQLx 0.9.0 on Rust 1.98.0. It did not build an application, connect to PostgreSQL, run engines/WASM/devices or execute inside AI Studio. Proposed latest stable application pins remain distinct from the unchanged docs toolchain and actual tested compiler.

## Next step at the historical review baseline

The original recommendation was to walk through technical choices with the owner, then execute the task plan. The 2026-10-21 approval and current core decision register supersede that walkthrough requirement for already selected choices. Preserve the confirmed product behavior while adapting routine implementation details to verified APIs. The first working flow must demonstrate baseline submission → independent repair/help → resolution → receipt → mode-specific history, with initial mistakes retained.

## Application foundation started on 2026-10-21

Application implementation is now authorized and started. The [separate foundation evidence](execution/evidence/2026-10-21-foundation.json) records real application/core/browser/PostgreSQL/shell checks and their exact limits. The documentation verifier still runs only its own specifications/fixtures/hash/link checks and no longer hardcodes that application implementation has never begun. Historical unrun statements above describe those earlier document-only passes. All remaining training/engine/device/rights gates remain explicit.
