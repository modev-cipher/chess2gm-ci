# ADR 0009: Six-skill scope and exercise model

**Status:** Scope confirmed by the owner on 2026-11-13. Amended 2026-11-14. The exercise model is a working design under validation, not a decision.

## Context

The product was specified as a calculation and decision-making workbench. A source audit and research review found that calculation is one of six areas trainers treat as necessary, that chess skill rests largely on knowledge-specific recognition, and that no controlled study shows any training method raises rated strength. The owner approved a six-skill platform with deep analysis kept central. See [product decisions](../PRODUCT_DECISIONS.md) and the [training architecture](../TRAINING_ARCHITECTURE.md).

## Decision / proposal

Confirmed:

- The platform covers tactics, calculation, positional play, strategy, endgames and openings.
- Deep analysis stays central and is balanced by personalization, not required in every session.
- Grading records a decision outcome and, where asked, a justification outcome, never merged.
- A set position may be played out against a tablebase or engine.

Confirmed on 2026-11-14:

- Fluency and lesson items give immediate explanatory feedback; feedback timing is a setting of each exercise.
- Positional understanding counts toward mastery through keyed judgement items, which are exempt from the proving-line rule for question drills.
- A play-out stops and allows a retry in practice and runs uninterrupted in assessment.

Working design, to validate before it is final:

- An exercise is defined by a bounded use of the existing analysis capture, an interaction (single submission or play-out), a truth source and a review policy. See the [exercise model](../EXERCISE_MODEL.md).
- Deep analysis extends to tactics, calculation and endgames; to positional play and strategy only at authored critical moments; not to openings as a separate mode.

Rejected: a separate response format per skill, and nine parallel formats. The existing capture and drill kinds already cover single-move and question exercises.

## Consequences and verification

The executable contracts are unchanged in this planning phase. The changes they need (a play-out interaction, new truth sources, an immediate-feedback review policy) are listed for a later authorized step. The working design becomes a decision after the exemplar payloads validate against the schemas and the founder's trial finds no blocking problem; agreement figures are reported per truth source. None of this needs players, and under the owner's 2026-11-14 constraint no study blocks a launch: an unvalidated truth source ships unscored. The changes and their owning tasks are in the [contract and data change list](../CONTRACT_AND_DATA_CHANGES.md). Learning effects are tested under the [validation plan](../VALIDATION_PLAN.md); none is claimed.
