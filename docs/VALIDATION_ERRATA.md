# Validation and supersession ledger

The latest owner decisions in [Product decisions](PRODUCT_DECISIONS.md) override historical drafts. This ledger records observed corrections, not an assertion that every original book page/video was audited.

| ID | Historical issue | Canonical resolution | Evidence/status |
| --- | --- | --- | --- |
| ERR-01 | State counts and inconsistent section references | Named states/transitions in STATE_MACHINES; no completion claim based on a count | Document checked |
| ERR-02 | Research OCR/transcript machinery turned into product features | Research provenance only; game import remains product scope | Explicit owner correction and original chat |
| ERR-03 | Legal auto-resolution and verified checkpoints in Strict | Strict explicit coordinates, relaxed record, no legal hints/checkpoint correction | Owner confirmed |
| ERR-04 | Different legality rules for tap/drag in Standard | Both validated; all input follows the run's mode | Owner confirmed |
| ERR-05 | Pre-commit impulse prompt in Strict | Silent commit; analysis critique only after submission | Owner confirmed |
| ERR-06 | Grade/breakdown revealed before unassisted discovery | Generic self-check first, then retries/help, receipt after resolution | Owner confirmed |
| ERR-07 | Retry overwrites initial error or score | Immutable Attempt-1 submission/audit plus separate correction/resolution records | Owner confirmed |
| ERR-08 | Undefined schemas and incomplete example objects | Executable contracts are canonical; concrete JSON examples and validation fixtures | Spec compilation/fixture checks |
| ERR-09 | Imagined invalid states sent to engines; terminal treated as invalid | Replay legal ancestors, reject invalid engine input, represent terminal separately | Contract/fixture checks; actual engine integration pending |
| ERR-10 | Linear one-pass candidate tree and upfront forced candidate questionnaire | Exploratory probe, revisiting and cross-branch ideas allowed | Later book-derived synthesis; product intent retained |
| ERR-11 | Negative grading and unbounded/automatic bonus credit | Nonnegative, bounded versioned rubric; authored partial/consolation credit and separate bonuses | Engineering rubric; historical attributions need per-source checks |
| ERR-12 | Missing Component 3/API contracts | Stage-safe review projections, import stream, sync/worker error contracts supplied | Executable specification |
| ERR-13 | Draft requires a committed move or candidate | Draft may be empty; submitted tree requires consistent candidate/commit references | Schema validation |
| ERR-14 | maia3-js 0.1.4 called a verified pin | Not present in inspected npm metadata; observed versions 0.1.0/0.2.0 | Registry response archived; S-02 pending |
| ERR-15 | Maia code, adapter and model weights all called MIT | Artifact-specific inventory; official Python code declares AGPL, adapter metadata MIT, weight rights unresolved | Sources ledger; shipping gate |
| ERR-16 | Worker isolation assumed to settle copyleft | No automatic legal-clearance claim; evaluate exact distributed artifacts/obligations | Open question |
| ERR-17 | Exact colors/frequencies/memory/latency values treated as proven cognitive guarantees | Preserve preferences as proposals and performance budgets as unmeasured | No device/effectiveness benchmark claimed |
| ERR-18 | Book game fragments called golden fixtures without root FEN; illegal king/ray examples | Preserve historical descriptions; replace executable verification fixtures with full synthetic positions | Chess replay checks; historical positions require grounding |
| ERR-19 | Fixed sample/variance formulas and online→FIDE mappings treated universally | Preserve provenance; calibrate an explicit comparable-sample model before trend claims | Unvalidated research translation |
| ERR-20 | Source citations removed without replacement; vague complete-corpus claims | Source inventory/hashes and per-extraction rule locators; record review scope honestly | Document/source checks |
| ERR-21 | Single objective position cache reused across different human histories | Cache keys include adapter-specific history/rating/configuration | Audit specification |
| ERR-22 | Revised architecture drops security/recovery and revised tests drop E2E/leakage | Dedicated security, operations and application acceptance sections retained | Document coverage |
| ERR-23 | Proposed four-position/45-minute schedule read as a confirmed quota | Preset remains proposed; owner confirmed balanced recommendations with override and accepted difficulty changes | Owner answers on 2026-10-25; numeric policy/effects unvalidated |
| ERR-24 | Any entered unfinished alternative, or one repaired flaw, determines resolution | Required task/decision evidence defines blockers; repair all current blockers, keep other observations separate | Owner-confirmed blocker boundary; typed observation binding pending |
| ERR-25 | Pinned pieces cannot move; a shallow/deep comparison proves fortress; branch allocation diagnoses fixation | Correct legal pin exception and require concrete applicability/evidence; keep uncertain psychological/endgame interpretations unassessed | Synthetic pin counterexample and [training review](TRAINING_INTELLIGENCE_REVIEW.md); no general detector accuracy claimed |
| ERR-26 | NO proof endorses a rejected move; verdict symbols can change with player side | Owner confirmed question-matched proof and prototype named-side verdicts; actual question-task binding remains pending | Contract meaning clarified; schema shape is not proof correctness |
| ERR-27 | Sparring repair manufactures a new grade; repeats/raw success rates establish general improvement | Keep submitted grades, repair, exposure, assessed opportunities and selection context separate | Domain consistency correction; transfer/learning validation open |
| ERR-28 | Rook-pawn key squares given as b6/b7 | b7 and b8 (g7 and g8); b6 is not a key square | Tablebase check on 2026-11-13; catalog row corrected |
| ERR-29 | "Passive defence draws only against a knight pawn"; queen against rook and pawn decided by file and rank alone | Passive defence also draws against a rook pawn; the queen ending depends on king placement | Tablebase checks in the [source audit](SOURCE_AUDIT.md); catalog rows corrected or marked |
| ERR-30 | Video sources treated as established attributions | Eight of thirty primary video sources are wrong or missing, and named constructs are absent from the captions; a video citation is not evidence until re-established | Caption and title checks in the source audit; captions for about ten videos were not retrieved |
| ERR-31 | Extractions treated as covering whole books | Four extractions stopped early; their rules cover only the part read | Page ranges compared with book lengths in the source audit |
| ERR-32 | Research reports cited as sources of book claims | The literature report makes at least four claims its books do not make; the cognitive report has two wrong dates; numeric figures are unsourced | Checked against the originals and paper abstracts |
| ERR-33 | Calculation treated as the whole of chess training; the best move earning nothing; self-check offered only when a flaw exists; no instruction | Six-skill scope; decision and justification graded as separate outcomes; blind self-check before any verdict; instruction routed by prior knowledge | Owner decisions of 2026-11-13; no learning effect established |
| ERR-34 | Learning-science findings from other domains read as evidence of chess improvement | Such findings are hypotheses for chess; every recommendation carries an evidence class | Owner principle of 2026-11-13; [evidence register](EVIDENCE_REGISTER.md) |
| ERR-35 | Progress shown as training percentages | Real games, benchmark tests and training are reported apart; a number or percentage appears only when statistically reliable | Owner decision of 2026-11-13; criteria provisional |

## Pedagogical attribution corrections retained

The historical extractions distinguish Tisdall's task-dependent reply exploration from Dvoretsky's sharp-line verification with a backup; they reject rigid Kotov-style no-return behavior; they report Yusupov-style deferred/partial credit without negative totals; and they separate tactical concrete feedback from quiet-position strategic prompts. Shereshevsky blockade/endgame roles and Ramesh terminology/depth claims remain tied to their extraction files. These are routed in [source index](RULE_SOURCE_INDEX.md); do not infer that this documentation pass re-read and verified every original volume.

## Later 2026-10-20 architecture clarification

The backend is now owner-approved as Rust Axum/Tokio/SQLx/PostgreSQL. chess2gm is independent of txtCast in infrastructure, queues and product policy. The [hybrid/frontend review](HYBRID_EXECUTION_AND_FRONTEND_REVIEW.md) supersedes default mandatory client-engine assumptions as a recommendation under review. Cozy pins/checkers/rays/SAN/UCI exist, but relaxed state, full history, PGN and pedagogical logic are separate work; no universal <1 ms/WASM-size or complete-detector claim is verified. Heavy audits can cover many branch positions and repeated learning stages; precomputed roots do not cover every user line. AI Studio's React default does not establish native Rust backend build support. Current stable SQLx is 0.9.0 and PostgreSQL stable is 18.6; observed prerelease PostgreSQL 19 RC1 is not the production seed.

## Final core corrections — 2026-10-25

The current [final core review](FINAL_CORE_REVIEW.md) and [decision register](specification/core-decisions.json) supersede proposal-only statuses for the approved architecture and selected core design. V1 contracts/examples and historical reviews remain evidence; draft V2 governs new core writes. Existing implementation was preserved, with forward corrections to draft context/revision checks, canonical output bounds, no-attempt give-up, current-snapshot resolution and objective-versus-assessment work.

Original correctness and actual resolution timing are separate dimensions; INITIAL_* outcomes alone cannot classify a raced later commit as first-attempt resolution. Challenge repair uses the latest snapshot's canonical faults. Complete typed controllers, real engines/models, calibrated grading and public security/retention/restore/capacity remain open gates, not “resolved” by schemas. Thirty-day guest fixture credentials do not approve public data/backup retention. The earlier version/license/runtime observations above remain dated evidence, not claims to current releases or clearance.
