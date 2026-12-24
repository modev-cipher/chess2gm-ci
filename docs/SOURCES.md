# Sources and provenance

## Authority and review scope

The owner confirmation recorded in [Product decisions](PRODUCT_DECISIONS.md) supersedes historical assistant suggestions. The original discussion and all supplied draft versions are preserved byte-for-byte in the history archive. The existing books/research/extractions remain unchanged. Inventory and identifier indexing establish availability and routing; they do not establish that every original page/video, scientific statement, game line or legal conclusion has been independently verified.

Specific product corrections were traced through the owner messages, later synthesis and current confirmation. This pass checks document structure, executable schema behavior and synthetic chess/protocol fixtures. Historical source truncation notices remain in the archived drafts; do not convert them into an assertion that the local books themselves are truncated.

## Historical inputs

| Input | Role |
| --- | --- |
| [gemini-conversation.md](references/history/gemini-conversation.md) | Historical evidence only; current decisions take precedence |
| [batch-1.txt](references/history/batch-1.txt) | Historical evidence only; current decisions take precedence |
| [batch-2.txt](references/history/batch-2.txt) | Historical evidence only; current decisions take precedence |
| [correction-draft.txt](references/history/correction-draft.txt) | Historical evidence only; current decisions take precedence |
| [core-clarification.txt](references/history/core-clarification.txt) | Historical evidence only; current decisions take precedence |
| [mode-walkthrough-proposal.txt](references/history/mode-walkthrough-proposal.txt) | Historical evidence only; current decisions take precedence |

## Existing corpus inventory

| Corpus | Files observed | Canonical treatment |
| --- | --- | --- |
| `books/` | 26 | Reference data; not application assets |
| `books-extractors/` | 20 | Reference data; not application assets |
| `youtube-extractors/` | 5 | Reference data; not application assets |
| `researches/` | 10 | Reference data; not application assets |

The [hashed inventory](references/inventory.json) records exact paths and bytes. [Rule source index](RULE_SOURCE_INDEX.md) maps the extracted candidates without inventing an “all sources validated” claim.

## Upstream evidence observed on 2026-10-18

- The [official Stockfish 19 release](https://github.com/official-stockfish/Stockfish/releases/tag/sf_19) and [tagged source](https://github.com/official-stockfish/Stockfish/tree/edb0d9db6731067ec50ce619ff372b463bc4dd5d) identify the approved server-native artifact and corresponding source. The [artifact evidence](execution/evidence/2026-11-19-engine/artifact.json) records observed digests and source-offer scope.
- [Stockfish package metadata](https://registry.npmjs.org/stockfish/18.0.0) supplies the historical candidate package identity. Runtime/artifact/browser compatibility remains a spike, not an observation from this documentation pass.
- [maia3-js registry metadata](https://registry.npmjs.org/maia3-js) listed 0.1.0 and 0.2.0, not the draft 0.1.4. The observed adapter metadata declares MIT; no first-party affiliation is inferred from its name.
- [Official Maia-3 repository license](https://github.com/CSSLab/maia3/blob/main/LICENSE) declares AGPL-3.0 for that code. This does not establish the separate license of every model weight or converted asset.
- [5M model metadata](https://huggingface.co/api/models/UofTCSSLab/Maia3-5M) did not include a license field in the inspected cardData. Its observed revision is preserved in [metadata](references/npm-metadata.json); rights remain unresolved.
- [Next.js Route Handlers](https://nextjs.org/docs/app/getting-started/route-handlers) documents same-application HTTP endpoints. Selecting the framework/runtime/version is still a technical decision.

These are limited package/source checks, not blanket legal, security or runtime clearance. No upstream source is treated as an instruction to execute code or expand scope.

## Architecture source checks on 2026-10-20

The owner confirmed one repository in this chat, explicitly leaving the backend choice undecided. Two supplied LLM replies were reviewed as proposals; their ready-to-send decision text was not treated as owner approval. The current dedicated-API recommendation and its alternatives are recorded in [ADR 0001](decisions/0001-composable-capabilities-and-runtime-boundaries.md).

- [Next.js Route Handlers](https://nextjs.org/docs/app/getting-started/route-handlers) documents HTTP request/response handlers. [Next.js self-hosting](https://nextjs.org/docs/app/guides/self-hosting) documents persistent Node.js/Docker deployments and streaming considerations. Route Handlers are not inherently ephemeral serverless functions, and other clients can consume ordinary HTTP endpoints.
- [Lichess API tips](https://lichess.org/page/api-tips) directs callers to make one request at a time and wait a full minute after HTTP 429; it explicitly says limits vary. This does not establish a universal fixed one-concurrent-request-per-IP limit with an automatic one-minute lockout for every endpoint.
- [Chess.com PubAPI guidance](https://support.chess.com/en/articles/9650547-what-is-the-pubapi-and-how-do-i-use-it) describes unlimited serial access, possible rate limiting for parallel requests, and contact information in User-Agent as helpful for resolving blocking. It does not establish the first supplied reply's claim of a fixed per-User-Agent concurrency quota.

These source checks establish documented behavior only. Deployment isolation, background-job recovery, cloud cost, cross-process coordination and offline availability have not been implemented or measured for chess2gm.

## Multi-client Rust/mobile investigation on 2026-10-20

The owner approved `apps/web`, `apps/mobile`, `apps/api` and `packages/*`, then explicitly requested research of Rust/native/WASM/contracts/Tauri candidates rather than mandating them. The [review](STACK_FEASIBILITY_REVIEW.md) records official sources, recommendations and limits. [Scoped evidence](references/stack-review-2026-10-20/evidence.json) records neighboring source hashes, registry observations, the native probe and Android-target type-check. Existing neighboring backend entry points were scaffolds; dated Android device evidence does not prove iOS or chess-engine compatibility. No neighboring product policy was adopted as chess2gm authority.

The research crate in that evidence folder is an isolated documentation experiment, not the application, a selected production dependency set or a completed T-001. Existing executable Zod specifications remain canonical until an approved, parity-tested migration. Browser WASM, app builds/devices, real engines/models, PGN parser behavior, production detector accuracy and backend load/recovery remain unrun in this review.

## Independent hybrid/frontend follow-up on 2026-10-20

The owner's latest message approves Axum/Tokio/SQLx/PostgreSQL and validation safeguards, explicitly separates chess2gm from txtCast, and requests investigation of cozy-chess, engine offload and React/Vite/AI Studio. No shared neighboring infrastructure or policies are assumed. The [follow-up review](HYBRID_EXECUTION_AND_FRONTEND_REVIEW.md) contains primary references and the [new evidence folder](references/hybrid-review-2026-10-20/evidence.json) preserves registry snapshots, native perft/parser checks and the version-compatibility check. These are isolated research artifacts, not an application scaffold or final frontend/mobile/execution approval. Existing historical inputs/corpus and previous probe artifacts remain preserved.

## Owner approval and foundation start on 2026-10-21

The owner explicitly approved the reviewed plan, authorized proceeding and clarified that server compute will scale as users grow. That approval supersedes candidate-only runtime/hybrid language in earlier dated reviews. [Foundation evidence](execution/evidence/2026-10-21-foundation.json) records actual code/check scope; neither owner approval nor compilation establishes model rights, detector accuracy or device behavior. Books/research/archive hashes remain preserved.

## Final core review and evidence — 2026-10-25

The owner requested final core cleanup, preservation of existing work and explicit unresolved decisions, excluding frontend/mobile/UI/UX. [Final review](FINAL_CORE_REVIEW.md) records direct corrections, actual checks and unrun scope. New behavior tests use synthetic/injected evidence; they do not establish book authenticity, engine/model truth or calibrated detectors. Historical source/probe evidence and the original migration bytes remain preserved.

Primary references checked for this review were PostgreSQL 18 [Read Committed isolation](https://www.postgresql.org/docs/18/transaction-iso.html), [explicit locking](https://www.postgresql.org/docs/18/explicit-locking.html), and the [FIDE Laws](https://handbook.fide.com/chapter/E012023) for current versus intended-move claims and automatic draws. No new artifact rights clearance or inference measurement was obtained. Dated evidence uses the owner's 2026-10-25 local work date; the documentation verifier records actual UTC dates, which may still be 2026-10-24 during this session.

## Database design review — 2026-10-25

The owner requested a deep review of schema logic, complexity, scaling and future columns. The [review](DATABASE_DESIGN_REVIEW.md) uses actual migrations/repository/tests plus PostgreSQL 18 constraint/evolution/locking/index documentation. Selected technical schema directions remain distinct from implemented features, owner retention policy and unmeasured production performance. Synthetic correctness/upgrade fixtures do not establish real evaluator accuracy or production operations.

## Core execution review — 2026-10-25

The owner requested the next logical deep review after the database. The [service contract](CORE_EXECUTION_REVIEW.md) examines existing repository/API/SQL paths and draft V2 worker/review semantics. Six contract regressions were reproduced before correction; new positive/boundary cases use synthetic audit evidence. [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.3.3) supplies HTTP acceptance/retry semantics; selected application command rules remain engineering design. The pinned local Tokio 1.54.0 source confirms started blocking tasks are not abortable; the versioned docs.rs page was unavailable through the browser during this review, so no successful online inspection of that page is claimed. Source and verification hashes are recorded in [dated evidence](execution/evidence/2026-10-25-core-execution-review/evidence.json). No public training transport, real worker/engine/model or additional artifact rights was verified.

## Learning-loop review and owner approval — 2026-10-26

The [prototype learning review](../prototype/LEARNING_REVIEW.md) judged each loop idea on chess, learning-science, statistical and UX grounds before comparing it with these documents. Trainer evidence comes from six local extraction files, not re-read PDFs. Research was checked through abstracts or secondary summaries, marked per source; no full texts were read and no source tests chess2gm. The owner approved the resulting policies and answered four follow-up questions on 2026-10-26. They are recorded in [product decisions](PRODUCT_DECISIONS.md). No learning, rating or cognitive effect is claimed.

## Source audit and six-skill planning — 2026-11-13

The owner asked for an audit of every book, extraction, research report and video batch against the originals, then for a six-skill architecture grounded in research. The corpus files were not changed.

- The [source audit](SOURCE_AUDIT.md) counts 40 book PDFs (the table above counts top-level entries), 25 extraction files, 5 research reports and 30 numbered video entries. It records what was read, what was only searched, and what was not reviewed. No book was read cover to cover. Nine scanned books were read through OCR, four in full.
- Chess claims were checked against the Lichess tablebase service and a local Stockfish binary for the positions listed in the audit. Agreement on those positions does not prove a general rule.
- Video checks used titles and automatic captions, not full viewing. Captions for about ten videos were not retrieved.
- The [evidence register](EVIDENCE_REGISTER.md) lists each research paper with its evidence class and how far it was checked. Papers were read at abstract level through Europe PMC, PubMed, Crossref and Springer; none was read in full. The full text of the 2026 Chess.com study is embargoed until June 2027.
- No controlled study of a chess training method with rating as the outcome was found.

Owner decisions that followed are in [product decisions](PRODUCT_DECISIONS.md). No source establishes a learning or rating effect for chess2gm.

## Product logic/training intelligence — 2026-10-25

The owner requested a training-domain review and required questions for ambiguous product choices. Nine policies were explicitly confirmed in the conversation and are transcribed in [product decisions](PRODUCT_DECISIONS.md). The owner additionally emphasized chess accuracy, sustained attention and psychological support; approval of question-matched proof is a product selection, not an assertion of established learning benefit.

The [training review](TRAINING_INTELLIGENCE_REVIEW.md) states actual local source coverage, including all normalized rule/anchor families, the 25-file extraction index/video synthesis matrices, selected source sections and read-only prototype verdict wording. Original book/video attributions and the entire underlying literature were not independently re-audited. Existing research files/hashes remain preserved. Primary/author-hosted learning studies, study abstracts and the author/theory motivation overview are linked with their individual limits in the review; no source directly establishes this product's effect or compares its question variants. The legal pin correction is consistent with [FIDE article 3.9.2](https://handbook.fide.com/chapter/e012023) and a synthetic local legal counterexample. Recomputing the stated 9-game model gives 2123/2187 ≈ 0.9707361683, rather than the extraction's claimed exact 0.970761477; the approximation 0.97 is not a confidence interval or an empirically validated telemetry threshold. Exact observations and hashes are in [dated evidence](execution/evidence/2026-10-25-training-intelligence-review/evidence.json).

## Lichess puzzle export check on 2026-12-23

- The [Lichess open database](https://database.lichess.org/) states that its exports, which include the puzzle file, are released under Creative Commons CC0. The file checked has a server date of 2026-12-01 and SHA-256 `5ca83388981ff2f480ebc2e18f532bef820ec89312ec0583cd5c19a9d52ef12a`. It is not stored in this repository.
- A 300-puzzle quality check and the accepted selection rule are in the [decision record](execution/evidence/2026-12-23-puzzle-set/decision.md). No puzzle has been imported.
