# Dvoretsky Pedagogical Rule Specifications (`Comp 2`, `Comp 3`, `Comp 4`)

## 0. Epistemic Grounding & Source Attribution Protocol

To maintain strict fidelity to the provided primary sources—**ROR** (*Recognizing Your Opponent's Resources: Developing Preventive Thinking*, Russell Enterprises, 2015) and **AM** (*Dvoretsky's Analytical Manual*, Russell Enterprises, 2008)—each `PedagogicalRuleSpec` JSON object enforces a hard schema boundary between:

1. **`source_derived_rules`**: Principles, qualitative heuristics, calculation workflows, and tactical taxonomies explicitly stated or demonstrated by Mark Dvoretsky in the provided texts, cited by work, chapter, game/study identifier, and page number.
2. **`unsupported_source_fields`**: Specific quantitative thresholds, modern neural/AB engine telemetry parameters (e.g., Stockfish 17+, Maia-3), or externally formulated heuristics mentioned in the prompt that do **not** appear in the 2008/2015 texts. These are explicitly marked as `"unknown"` at the source level.
3. **`proposed_engineering_interpretation`**: Formalized algorithmic translations, search-tree ordering policies, Stockfish 17+ / Maia-3 divergence filters, and `Comp 3` Socratic dialogue state machines designed to implement Dvoretsky's pedagogy in a modern computational coaching pipeline.

---

## 1. Asymmetric Verification Ordering (`Comp 2`)

### 1.1 Source Audit & Epistemic Distinction
* **What the Source Explicitly Supports:**
  * **Forcing-First Root Ordering (The "Shrub" & "Backup Plan" Rule):** When choosing between a forcing/combinational line and a quiet/solid positional alternative ("Plan B"), Dvoretsky instructs the player to note the solid backup move first, then calculate the forcing/combinational line first. If the forcing line works, analyzing quiet alternatives is unnecessary; if it is refuted, the player immediately falls back to the solid move (ROR Ch. II Intro, Randviir–Bronstein, p. 139; AM Ch. 3, Akopian–Psakhis, p. 36; AM Ch. 6, The Miles Position, p. 62).
  * **Refutation-First Pruning in the Process of Elimination:** When applying the Process of Elimination across candidate moves, the player identifies sensible candidate moves and immediately searches for the opponent's *strongest* responses to refute and eliminate them until one unrefuted move remains (ROR Ch. II Intro, Kortchnoi–Gipslis & Gruenfeld–Stepak, pp. 138–139).
  * **Opponent's Most Dangerous Threat First:** When an opponent reply creates multiple immediate tactical threats (even if objectively inferior according to engine analysis), the player must calculate and verify the refutation to that forcing/threatening reply first before examining quieter, objectively better opponent responses (ROR Ex. 1-119, Janowski–Burn, p. 91).
  * **Step-by-Step Verification Along a Forcing "Trunk" & Intermediate Checkpointing:** In a long forcing variation ("bare trunk"), the player moves down the line without haste, pausing at each node to verify whether a strong alternative exists for either side (AM Ch. 2, Spraggett–Browne, p. 25). In complex branching trees ("variational debris"), the player pauses periodically to fix a conditional evaluation of an intermediate node in memory, avoiding recalculation from the root if a branch is temporarily set aside to check a simpler root alternative (AM Ch. 4, Simagin–Leonovich, pp. 38–39).
  * **Written Pedagogical Presentation vs. Over-the-Board Ordering:** In written post-mortem analysis (ROR Ex. 1-178, Alekhine–Hofmeister, pp. 132–133), Dvoretsky orders Black's defensive options in *increasing order of strength* (`(a)` through `(f)`) for instructional clarity, but explicitly notes that over the board, a player uses "Ariadne's thread" (the principle of candidate moves) to spot the strongest resource (`1...Re2!!`) and avoid detailed analysis of weaker continuations.
* **What is Marked `"unknown"` in the Source:**
  * The specific symmetric formulation *"testing weak replies first when confident in an idea to verify the framework, vs. testing the strongest refutation first when skeptical to prune fast"* is **not** explicitly stated as an over-the-board calculation rule by Dvoretsky in the provided excerpts (where weak replies are ordered first only in written pedagogical exposition, ROR p. 132). Accordingly, this exact dual-confidence rule is marked `"unknown"` in `source_derived_rules.explicit_confidence_based_weak_first_rule` and formalized as a `proposed_engineering_interpretation` for `Comp 2`.

### 1.2 `PedagogicalRuleSpec` JSON: Asymmetric Verification Ordering

```json
{
  "spec_id": "DVORETSKY-COMP2-ASYMMETRIC-ORDERING-001",
  "title": "Asymmetric Verification Ordering & Candidate Pruning Policy",
  "target_components": ["Comp 2"],
  "source_metadata": {
    "author": "IM Mark Dvoretsky",
    "works_cited": [
      {
        "title": "Recognizing Your Opponent's Resources",
        "year": 2015,
        "citations": [
          "Ch. I Intro (Short-Miles, pp. 10-11)",
          "Ch. I Sol. 1-119 (Janowski-Burn, p. 91)",
          "Ch. I Sol. 1-178 (Alekhine-Hofmeister, pp. 132-133)",
          "Ch. II Intro (Kortchnoi-Gipslis, Randviir-Bronstein, Gruenfeld-Stepak, pp. 138-140)"
        ]
      },
      {
        "title": "Dvoretsky's Analytical Manual",
        "year": 2008,
        "citations": [
          "Ch. 2 (Spraggett-Browne, pp. 25-26)",
          "Ch. 3 (Smyslov-Gufeld, Akopian-Psakhis, pp. 32-36)",
          "Ch. 4 (Simagin-Leonovich, pp. 38-39)",
          "Ch. 6 (The Miles Position, pp. 61-64)"
        ]
      }
    ]
  },
  "unsupported_source_fields": {
    "explicit_confidence_based_weak_first_rule": "unknown (In ROR Ex. 1-178 pp. 132-133, Dvoretsky orders replies from weakest to strongest for written pedagogical presentation, but explicitly states that at the board a player uses candidate moves to identify the strongest resource and skip detailed analysis of weaker lines.)",
    "numeric_confidence_thresholds": "unknown",
    "engine_centipawn_pruning_margins": "unknown"
  },
  "source_derived_rules": {
    "root_candidate_ordering_with_backup": {
      "rule_name": "Sharp-First Verification with Pre-Identified Backup ('Plan B')",
      "source_basis": "ROR Ch. II Intro (Randviir-Bronstein, p. 139); AM Ch. 3 (Akopian-Psakhis, p. 36); AM Ch. 6 (Miles Position, p. 62)",
      "qualitative_logic": "When a player has both a solid positional continuation and a forcing tactical/combinational candidate move, register the solid move as a 'Plan B' backup first, then calculate the forcing candidate move first. If the forcing move succeeds against all opponent resources, quiet alternatives do not need deep calculation. If the forcing move is refuted, immediately revert to 'Plan B'."
    },
    "elimination_by_strongest_refutation": {
      "rule_name": "Process of Elimination via Opponent's Strongest Reply",
      "source_basis": "ROR Ch. II Intro (Kortchnoi-Gipslis, p. 138; Gruenfeld-Stepak, p. 139)",
      "qualitative_logic": "When comparing multiple candidate moves (or when all moves appear risky), enumerate all sensible candidates and search first for the opponent's strongest, most direct refutation against each candidate to prune inferior branches rapidly."
    },
    "most_threatening_reply_priority": {
      "rule_name": "Tactically Most Threatening Opponent Reply First",
      "source_basis": "ROR Ex. 1-119 (Janowski-Burn, p. 91)",
      "qualitative_logic": "During calculation of an opponent's replies, prioritize calculating the reply that creates the most direct, severe counter-threats (e.g., capturing a piece with simultaneous mating and material threats) before evaluating quieter, objectively superior defensive concessions."
    },
    "counter_refutation_persistence": {
      "rule_name": "Horizon Extension Against Apparent Refutations",
      "source_basis": "ROR Ch. I Intro (Short-Miles, pp. 10-11; Sax-Veingold, p. 11); AM Ch. 6 (Miles Position, pp. 62-63)",
      "qualitative_logic": "Do not abandon a promising candidate move immediately upon spotting a spectacular opponent counter-blow; extend the calculation horizon by at least one additional ply-pair to check whether the opponent's retort itself has a tactical refutation or quiet post-sacrifice resource."
    },
    "complexity_abort_and_checkpointing": {
      "rule_name": "Conditional Node Checkpointing & Complexity Pivot",
      "source_basis": "AM Ch. 4 (Simagin-Leonovich, pp. 38-39)",
      "qualitative_logic": "When calculating 'variational debris' (multi-branching trees), if a line becomes overly complex, store a conditional evaluation of the reached intermediate node in working memory, pause the branch, and check whether a simpler candidate move exists at the root before investing further time."
    }
  },
  "proposed_engineering_interpretation": {
    "component": "Comp 2 (Cognitive Calculation & Tree-Search Simulator)",
    "algorithmic_formalization": {
      "state_variables": {
        "C_idea": "Confidence score in the primary candidate move m_cand in [0.0, 1.0], derived from prior positional/tactical evaluation.",
        "R_opp": "Set of legal opponent replies {r_1, r_2, ..., r_k} at node s'.",
        "T_severity(r_i)": "Tactical threat / refutation severity of opponent reply r_i.",
        "M_natural(r_i)": "Human naturalness / prior probability (Maia-3 policy prior) of opponent reply r_i."
      },
      "asymmetric_reply_ordering_policy": {
        "mode_A_skeptical_fast_pruning": {
          "trigger_condition": "$C_{\\text{idea}} < \\tau_{\\text{conf}}$ (Skeptical / Process of Elimination mode, or when a safe 'Plan B' exists at the root)",
          "ordering_function": "Sort $r_i \\in R_{\\text{opp}}$ in descending order of refutation strength: $$\\text{Score}_{\\text{prune}}(r_i) = w_1 \\cdot (-\\Delta V(s', r_i)) + w_2 \\cdot T_{\\text{severity}}(r_i)$$",
          "pedagogical_rationale": "Matches Dvoretsky's Process of Elimination (ROR pp. 138-139): test the opponent's most lethal refutation first to falsify bad candidate moves with minimal search effort."
        },
        "mode_B_confident_framework_verification": {
          "trigger_condition": "$C_{\\text{idea}} \\ge \\tau_{\\text{conf}}$ (High-conviction combination or pedagogical scaffolding mode, analogous to ROR Ex. 1-178 pp. 132-133)",
          "ordering_function": "Phase 1 (Framework Verification): Test natural/baseline replies ($r_i$ with high $M_{\\text{natural}}(r_i)$ and lower complexity) to verify that the core tactical mechanism functions as intended. Phase 2 (Stress-Testing): Escalate in increasing order of defensive resistance to the opponent's strongest hidden resources (zwischenzugs, counter-sacrifices, stalemate refuges).",
          "horizon_extension_gate": "If an opponent reply $r^*$ in Phase 2 drops the static/shallow evaluation below the acceptability threshold, trigger Dvoretsky's Counter-Refutation Persistence check (+2 plies minimum) to search for deflecting/quiet refutations of $r^*$ before pruning $m_{\\text{cand}}$."
        }
      },
      "checkpoint_memory_cache": {
        "trigger": "Branching factor $b > 3$ at depth $d \\ge 3$ ('variational debris')",
        "action": "Cache tuple $(s_d, \\hat{V}_{\\text{cond}}(s_d), \\text{unresolved\\_threats})$ and pivot to unexamined root candidates before expanding deeper sub-trees."
      }
    }
  }
}
```

---

## 2. Hidden Defensive Resource Taxonomy (`Comp 2` & `Comp 4`)

### 2.1 Source Audit & Epistemic Distinction
* **What the Source Explicitly Supports:**
  All five geometric/tactical categories of overlooked opponent resources are extensively documented across both books:
  1. **Intermediate Defensive Checks (`Zwischenschach` / `Zwischenzug`):** Breaking the attacker's expected capture sequence by inserting a check (or a defensive sacrifice that enables a subsequent check-block with check, or a tempo-gaining rook check in an endgame) that alters piece coordination or king safety (ROR Ex. 1-6 Tal–Kortchnoi p. 48; Ex. 1-102 Gutman–Vitolins p. 82; Ex. 1-146 Nezhmetdinov–NN p. 107; Ex. 2-90 Nadareishvili p. 197; Ex. 2-106 Liburkin p. 209; AM Ch. 9 Dolmatov–Kupreichik pp. 93–97; AM Ch. 25 Korchnoi–Karpov p. 296).
  2. **Stalemate Sanctuaries (Stalemate Refuges & "Rabid" Pieces):** Constructing a geometry where the defender's king has zero legal moves and sheds its remaining mobile pieces via checking sacrifices ("rabid rook/queen") or pawn blocks, or marches into a corner "stalemate refuge" so any capture results in an immediate draw (ROR Ch. I Intro Vallin–Nielsen pp. 7–8; Ex. 1-4 Bron p. 48; Ex. 1-7 Azmaiparashvili–Ye Jiangchuan p. 48; Ex. 1-79 Troitsky p. 71; Ex. 1-166 Sumbatyan p. 121; Ex. 3-1 Chigorin–Schlechter p. 229; Ex. 3-12 Honfi–Lengyel p. 232).
  3. **Positional Fortresses (Impenetrable Barriers & Piece Domination/Confinement):** Establishing a static defensive perimeter—via opposite-colored bishop blockades, pawn-chain ossification, rook-and-king cutoff barriers, or knight-vs.-rook corner oscillations—where the attacker's substantial material advantage cannot break through (ROR Ex. 1-164 Bazlov p. 120; Ex. 1-171 Simagin–Kholmov p. 126; Ex. 2-58 Venink p. 181; Ex. 2-61 Kazantsev p. 182; Ex. 2-106 Liburkin p. 209; Ch. III Intro A. Petrosian–Hazai pp. 213–214; Ex. 4-90 Kamsky–Salov p. 316; Ex. 4-120 Larsen–Kavalek pp. 329–330; AM Ch. 14 Karpov–Kavalek p. 132; AM Ch. 33 Em. Lasker–Ed. Lasker p. 416).
  4. **Unexpected Counter-Sacrifices (Deflection, Attraction, & Line-Clearance Blows):** Refuting a natural-looking attacking or consolidating move by sacrificing a defender's piece (often a queen, rook, or knight on a seemingly well-guarded square) to exploit back-rank vulnerabilities, overloaded defenders, or exposed king geometry (ROR Ch. I Intro Taimanov–Vorotnikov p. 8; Short–Miles pp. 10–11; Khodos–Sergievsky p. 16; Ex. 1-25 Seirawan–Lobron p. 53; Ex. 1-32 Mikenas–Bronstein p. 55; Ex. 1-48 Pigusov–Georgiev p. 60; Ex. 1-106 Van der Wiel–Van der Sterren p. 85; Ex. 1-112 Gulko–Karpov p. 87; Ex. 1-128 Shcherbakov–Rublevsky p. 96; Ex. 2-80 D. Gurevich–Schussler p. 192; Ex. 2-89 Anand–Radjabov p. 197; Ch. III Intro Carlsen–Karjakin pp. 217–218).
  5. **Unpinning Maneuvers (Cross-Pins, Royal Support, & Mate-Threat Overrides):** Escaping or refuting a pin by: (a) moving the pinned piece anyway because it delivers a lethal counter-attack or mate threat (ROR Ex. 1-58 Euwe–Alekhine p. 64; Ex. 3-2 Dvoretsky–Zlotnik p. 229); (b) cross-pinning the pinning piece or attacking a second target simultaneously (ROR Ex. 1-38 Spassky–Karpov p. 57; Ex. 1-104 Kasimdzhanov–Stellwagen pp. 83–84; AM Ch. 6 Miles Position pp. 62–64); or (c) stepping the king or a supporting piece onto a square that breaks the pin geometry in advance (ROR Ch. I Intro Khodos–Sergievsky p. 16; Ex. 1-179 Timman–Kasparov p. 134; Ex. 2-86 Feyga & Aloni p. 195; Ex. 2-97 Kasparyan p. 203; AM Ch. 5 Quinteros–Fischer p. 58).
* **What is Marked `"unknown"` in the Source:**
  * Specific Stockfish 17+ centipawn evaluation thresholds, depth parameters, and Maia-3 human policy probability divergence formulas are `"unknown"` in the source texts (which predate Stockfish 17 and Maia-3, referencing only Fritz, Wchess, and 6-piece tablebases). These are isolated inside `proposed_engineering_interpretation`.

### 2.2 `PedagogicalRuleSpec` JSON: Hidden Defensive Resource Taxonomy & `Comp 4` Filters

```json
{
  "spec_id": "DVORETSKY-COMP2-COMP4-DEFENSIVE-TAXONOMY-002",
  "title": "Hidden Defensive Resource Taxonomy & Public Game Divergence Miners",
  "target_components": ["Comp 2", "Comp 4"],
  "source_metadata": {
    "author": "IM Mark Dvoretsky",
    "works_cited": [
      {
        "title": "Recognizing Your Opponent's Resources",
        "year": 2015,
        "citations": [
          "Ch. I Intro (Vallin-Nielsen pp. 7-8, Taimanov-Vorotnikov p. 8, Short-Miles pp. 10-11, Khodos-Sergievsky p. 16)",
          "Ch. I Solutions (Ex. 1-4, 1-6, 1-7, 1-20, 1-23, 1-25, 1-28, 1-32, 1-34, 1-37, 1-38, 1-48, 1-58, 1-69, 1-79, 1-102, 1-104, 1-106, 1-112, 1-128, 1-146, 1-164, 1-166, 1-171, 1-179)",
          "Ch. II Solutions (Ex. 2-44, 2-58, 2-61, 2-80, 2-86, 2-89, 2-90, 2-97, 2-106)",
          "Ch. III Intro & Solutions (Najdorf-Curtis p. 213, A. Petrosian-Hazai pp. 213-214, Carlsen-Karjakin pp. 217-218, Ex. 3-1, 3-2, 3-12)",
          "Ch. IV Solutions (Ex. 4-90 pp. 315-316, Ex. 4-110 pp. 324-325, Ex. 4-120 pp. 329-330)"
        ]
      },
      {
        "title": "Dvoretsky's Analytical Manual",
        "year": 2008,
        "citations": [
          "Ch. 1 (Lelchuk-Voronova, pp. 12-24)",
          "Ch. 2 (Kholmov-Jakobsen, p. 28)",
          "Ch. 5 (Quinteros-Fischer, p. 58)",
          "Ch. 6 (The Miles Position, pp. 61-64)",
          "Ch. 9 (Dolmatov-Kupreichik, pp. 93-97)",
          "Ch. 14 (Karpov-Kavalek, p. 132)",
          "Ch. 33 (Em. Lasker-Ed. Lasker, pp. 406-417)"
        ]
      }
    ]
  },
  "unsupported_source_fields": {
    "stockfish_17_evaluation_thresholds": "unknown (Source uses qualitative symbols =, +/-, +-, -+ and references Fritz, Wchess, and 6-piece Thompson/Nalimov tablebases.)",
    "maia_3_policy_divergence_thresholds": "unknown"
  },
  "source_derived_rules": {
    "taxonomy_categories": [
      {
        "category_id": "HDR-01",
        "name": "Intermediate Defensive Checks (Zwischenschach)",
        "geometric_mechanism": "The defender interrupts the attacker's planned capture, promotion, or mating sequence by inserting a check (or a sacrifice that enables recapturing/blocking with check on the next ply). This forces the attacker's king or recapturing piece onto an unfavorable square, wins a vital defensive tempo, or allows the defender to liquidate the attacking unit.",
        "canonical_source_examples": [
          "ROR Ex. 1-6 (Tal-Kortchnoi, p. 48): 35...Nxg3+! refuting White's queen-exchange and promotion combination.",
          "ROR Ex. 1-102 (Gutman-Vitolins, p. 82): 19...Bd3!! 20.Rxd3 Qe7, vacating and covering squares so White's queen check is met by a queen interposition with check.",
          "ROR Ex. 1-146 (Nezhmetdinov-NN, p. 107): 13...Qd3+!! forcing king capture and winning the rook via discovered/subsequent bishop checks.",
          "AM Ch. 9 (Dolmatov-Kupreichik, pp. 95-96): 54...Rc3+! and 59...Rf2+!! driving the opposing king to an inferior rank before executing the main endgame plan."
        ]
      },
      {
        "category_id": "HDR-02",
        "name": "Stalemate Sanctuaries & Rabid Pieces",
        "geometric_mechanism": "When materially or positionally lost, the defender constructs a 'stalemate refuge' (boxing the defender's king into a zero-mobility pocket via enemy control and self-blocking pawns) and sacrifices remaining mobile pieces with checks ('rabid rook/queen') or pin-captures so that capturing the checking unit stalemates the defender.",
        "canonical_source_examples": [
          "ROR Ch. I Intro (Vallin-Nielsen, pp. 7-8): 2...Rg2+!! and 3...Rf1+!! 4.Kxf1 Rf2+! ('rabid rook' on the second rank).",
          "ROR Ex. 1-7 (Azmaiparashvili-Ye Jiangchuan, p. 48) & Ex. 3-1 (Chigorin-Schlechter, p. 229): Queen checks forcing king into a corner/edge where capturing the queen on a8/c8 is stalemate.",
          "ROR Ex. 1-79 (Troitsky, p. 71): King march to a4 ('stalemate refuge') while Black's pawn promotes on h1.",
          "ROR Ex. 1-166 (Sumbatyan, p. 121): Knight sacrifice on g7 followed by ...Kh6! and a 'rabid rook'."
        ]
      },
      {
        "category_id": "HDR-03",
        "name": "Positional Fortresses & Impenetrable Barriers",
        "geometric_mechanism": "The defender accepts a material deficit (piece down, exchange down, or multiple pawns down) but locks the pawn structure or establishes a static geometric blockade (opposite-colored bishop diagonals, rook-and-king cutoff lines, or corner knight oscillations) that the attacker's extra material cannot penetrate.",
        "canonical_source_examples": [
          "ROR Ex. 1-164 (Bazlov, p. 120): Bishop and pinned knight vs. rook fortress where White's rook is permanently tied to the pinned knight.",
          "ROR Ch. III Intro (A. Petrosian-Hazai, pp. 213-214): 1...Qb6!? 2.Nxb6+? cxb6 followed by ...h3! locking all files on the board.",
          "ROR Ex. 4-90 (Kamsky-Salov, p. 316): Pawn sacrifice ...g5! and ...h4!! followed by ...Nh7-f8-g6 to build a rook-and-knight fortress.",
          "AM Ch. 33 (Em. Lasker-Ed. Lasker, p. 416): Knight oscillating between a4 and b2 with king on b4/a3 holding off rook and b3-pawn."
        ]
      },
      {
        "category_id": "HDR-04",
        "name": "Unexpected Counter-Sacrifices",
        "geometric_mechanism": "Instead of passively retreating or defending a threatened target, the defender sacrifices a piece or queen directly into the attacker's formation to deflect a key defender, expose the attacker's back rank or king, or liquidate the attacker's key offensive units.",
        "canonical_source_examples": [
          "ROR Ch. I Intro (Taimanov-Vorotnikov, p. 8): 21...Nf3+!! counter-sacrifice refuting 21.f4?.",
          "ROR Ex. 1-25 (Seirawan-Lobron, p. 53): 22...Rxf2+!! deflecting the king to win the queen and back-rank rook.",
          "ROR Ex. 1-128 (Shcherbakov-Rublevsky, p. 96): 33...Qg3!! and 34...Rxh2+! counter-sacrificing queen and rook to force perpetual check or a drawn endgame.",
          "ROR Ch. III Intro (Carlsen-Karjakin, pp. 217-218): 46...Rxb2+!! 47.Kxb2 fxe4! trapping the white rook."
        ]
      },
      {
        "category_id": "HDR-05",
        "name": "Unpinning Maneuvers & Cross-Pins",
        "geometric_mechanism": "The defender neutralizes a pin by: (1) moving the 'pinned' piece anyway because the resulting counter-threat (mate or heavy material gain) outweighs the loss of the screened piece; (2) executing a cross-pin or double attack along the pin line; or (3) stepping the king or a supporting piece onto a square that breaks the pin geometry.",
        "canonical_source_examples": [
          "ROR Ex. 1-38 (Spassky-Karpov, p. 57): 35...Qd6! unpinning the e5-pawn via a double attack on White's queen and bishop.",
          "ROR Ex. 1-58 (Euwe-Alekhine, p. 64): 31.Nf7!! moving an apparently pinned knight because capturing the queen allows forced mate.",
          "ROR Ex. 1-104 (Kasimdzhanov-Stellwagen, pp. 83-84): 28.Re1! and 31.Kf1! allowing the loss of a pinned piece in order to win it back immediately via a counter-pin.",
          "AM Ch. 6 (Miles Position, pp. 62-64): 4...Rd1!! pinning White's rook from behind Black's own knight, and White's 6.Rc7! / 10.Rb7! quiet unpinning/anti-pin maneuvers."
        ]
      }
    ]
  },
  "proposed_engineering_interpretation": {
    "component": "Comp 4 (Public Game Tactical/Positional Divergence Miner)",
    "pipeline_architecture": {
      "engines": {
        "oracle_engine": "Stockfish 17+ (NNUE + Syzygy 7-piece tablebases, MultiPV = 5, depth >= 28 or nodes >= 5M)",
        "human_prior_engine": "Maia-3 (rating-conditioned human policy network P_Maia(m | s, Elo) and human value head V_Maia(s))"
      },
      "global_divergence_trigger": {
        "description": "Identify positions s_t where a human player plays a natural-looking attacking/consolidating move m_human with high Maia-3 probability, which Stockfish 17+ refutes via a single hidden opponent resource r* that has very low Maia-3 probability.",
        "mathematical_filter": "$$P_{\\text{Maia}}(m_{\\text{human}} \\mid s_t) \\ge 0.25 \\quad \\land \\quad \\Delta E_{\\text{SF17}}(s_t, m_{\\text{human}}) \\le -150\\text{ cp} \\quad \\land \\quad P_{\\text{Maia}}(r^* \\mid s_{t+1}) \\le 0.05 \\quad \\land \\quad \\left(E_{\\text{SF17}}(s_{t+1}, r^*) - E_{\\text{SF17}}(s_{t+1}, r_{\\text{2nd}})\\right) \\ge 150\\text{ cp}$$"
      },
      "category_specific_mining_filters": {
        "HDR-01_intermediate_defensive_check": {
          "board_geometry_filter": "At node $s_t$, $m_{\\text{human}}$ initiates a capture or threat sequence where the naive recapture/response $r_{\\text{naive}}$ has $P_{\\text{Maia}}(r_{\\text{naive}} \\mid s_{t+1}) \\ge 0.40$ and yields $E_{\\text{SF17}} \\ge +150\\text{ cp}$ for the attacker. However, the oracle top reply $r^*$ is a checking move ($\\text{is\\_check}(r^*) = \\text{true}$) or a sacrifice whose principal variation contains a defensive check at ply $t+3$, flipping evaluation to $E_{\\text{SF17}}(s_{t+1}, r^*) \\le 0\\text{ cp}$."
        },
        "HDR-02_stalemate_sanctuary": {
          "board_geometry_filter": "At node $s_{t+1}$, defender material balance $\\Delta M \\le -300\\text{ cp}$, $E_{\\text{SF17}}(s_{t+1}, r^*) = 0\\text{ cp}$ (exact draw), $V_{\\text{Maia}}(s_{t+1}) \\le -0.75$ (human network evaluates defender as dead lost), and along the SF17 principal variation of length $k \\le 10$ plies: (a) defender king legal move count $\\text{deg}(K_{\\text{def}}) = 0$, and (b) terminal leaf is stalemate OR an infinite checking loop where capturing the checking piece results in immediate stalemate."
        },
        "HDR-03_positional_fortress": {
          "board_geometry_filter": "At node $s_{t+1}$ after defender plays $r^*$, defender material deficit $\\Delta M \\le -200\\text{ cp}$ (or $\\le -100\\text{ cp}$ in simplified endgames), shallow Stockfish evaluation ($d = 8$) shows attacker winning ($E_{\\text{SF17}, d=8} \\ge +180\\text{ cp}$), but deep Stockfish / tablebase evaluation ($d \\ge 32$) converges to $|E_{\\text{SF17}, d=32}| \\le 15\\text{ cp}$ with zero pawn-structure changes or irreversible piece captures across 15+ plies of best play."
        },
        "HDR-04_unexpected_counter_sacrifice": {
          "board_geometry_filter": "Defender reply $r^*$ moves a piece of value $v(p) \\ge 3$ onto a square $sq$ where $\\text{SEE}(s_{t+1}, r^*) \\le -200\\text{ cp}$ (Static Exchange Evaluation is strongly negative) and $P_{\\text{Maia}}(r^* \\mid s_{t+1}) \\le 0.03$, yet $E_{\\text{SF17}}(s_{t+1}, r^*) - E_{\\text{SF17}}(s_{t+1}, r_{\\text{2nd}}) \\ge +200\\text{ cp}$."
        },
        "HDR-05_unpinning_maneuver": {
          "board_geometry_filter": "At node $s_{t+1}$, bitboard ray-attack mask detects at least one defender piece $p_{\\text{pinned}}$ geometrically pinned (absolutely or relatively) to $K_{\\text{def}}$, $Q_{\\text{def}}$, or a critical square. Defender's top reply $r^*$ satisfies one of: (a) $r^*$ moves $p_{\\text{pinned}}$ off the pin ray, exposing the screened target to capture while generating a higher-priority mate/tactical threat; (b) $r^*$ pins the attacker's pinning piece (cross-pin); or (c) $r^*$ moves $K_{\\text{def}}$ or a defender unit to break the pin ray with $P_{\\text{Maia}}(r^* \\mid s_{t+1}) \\le 0.05$."
        }
      }
    }
  }
}
```

---

## 3. Emergency Exit Verification (`Comp 2` & `Comp 3`)

### 3.1 Source Audit & Epistemic Distinction
* **What the Source Explicitly Supports:**
  * **The "Fallback Exit" (Russian: *запасной выход*) in Sacrificial/Risky Forays:** In *Dvoretsky's Analytical Manual* (Ch. 29, Lasker–Marshall, pp. 348–350), Dvoretsky explicitly defines the **"fallback exit"** technique: before entering a dangerous tactical line (such as capturing the poisoned g7-pawn and allowing `19...Nd2! 20.Nxd2 Rg8`), the player identifies a simple reserve line (`21.Qg3!? Rxg3 22.fxg3`) that liquidates the opponent's attack and guarantees a playable material/positional floor without requiring deep calculation. Having verified this fallback exit, the player can confidently enter the line and only later decide at the critical node whether to play the complex main line (`21.Nf4!?`) or take the fallback exit.
  * **Root Evaluation Gating of Draw Floors (When a Draw Floor is Acceptable vs. Unacceptable):**
    * In **AM Ch. 2 (Spraggett–Browne, pp. 25–26; Kholmov–Jakobsen, p. 28; Arnason–Miles, p. 29)** and **ROR Ex. 1-72 (Gheorghiu–Ivanovic, p. 69) & Ex. 1-91 (Svidler–Volokitin, p. 77)**: Dvoretsky establishes that before calculating a sacrificial/forcing variation, one must assess the starting position.
    * If the player **already has a clear or winning advantage** (e.g., Kholmov–Jakobsen, AM p. 28; Gheorghiu–Ivanovic, ROR p. 69), there is *no point* in initiating combinations whose consequences cannot be calculated to a forced win, because allowing the opponent a perpetual check or unclear complications squanders the win.
    * Conversely, if the player **stands worse or is defending a difficult position** (e.g., Arnason–Miles, AM p. 29; Lelchuk–Voronova, AM p. 12; Svidler–Volokitin, ROR p. 77), verifying a forced draw floor (such as perpetual check or forced material recovery into a drawn endgame) justifies entering the combination immediately.
  * **Setting Traps Without Losing the Draw Floor:** In **ROR Ex. 3-6 (Lopez Martinez–Guseinov, p. 230)**, White has an immediate perpetual check (`28.Rg8+`), but first plays the trap move `28.Ba6!` only after verifying that even against Black's sole correct defense (`28...Qxa6!`), the forced perpetual check floor (`29.Rg8+!`) remains intact.
  * **Psychological Diagnosis of Unverified Attacks:** In **ROR Foreword (p. 5)** and **Ch. I Intro (pp. 7–10)**, Dvoretsky notes that "over-self-confident optimists" and players "seduced by a combinational idea" (e.g., Simagin–Beilin, p. 10; Taimanov–Vorotnikov, p. 8; Inarkiev–Vitiugov, pp. 12–13) become absorbed in their own plans and fail to ask how the opponent will react or what emergency exit exists if the attack is parried.
* **What is Marked `"unknown"` in the Source:**
  * Automated `Comp 3` Socratic dialogue state machines and multi-turn prompt escalation schemas are not formalized as software specs in the books; they are synthesized in `proposed_engineering_interpretation` directly from Dvoretsky's coaching questions and annotations.

### 3.2 `PedagogicalRuleSpec` JSON: Emergency Exit Verification & `Comp 3` Socratic Prompts

```json
{
  "spec_id": "DVORETSKY-COMP2-COMP3-EMERGENCY-EXIT-003",
  "title": "Emergency Exit ('Fallback Exit') Verification & Socratic Coaching Protocol",
  "target_components": ["Comp 2", "Comp 3"],
  "source_metadata": {
    "author": "IM Mark Dvoretsky",
    "works_cited": [
      {
        "title": "Dvoretsky's Analytical Manual",
        "year": 2008,
        "citations": [
          "Ch. 1 (Lelchuk-Voronova, pp. 12-13)",
          "Ch. 2 (Spraggett-Browne, pp. 25-26; Kholmov-Jakobsen, p. 28; Arnason-Miles, p. 29)",
          "Ch. 6 (The Miles Position, pp. 61-62)",
          "Ch. 20 (Nikolic-Tisdall, pp. 210-212)",
          "Ch. 29 (Lasker-Marshall, pp. 348-350)"
        ]
      },
      {
        "title": "Recognizing Your Opponent's Resources",
        "year": 2015,
        "citations": [
          "Foreword (Tartakower & Kortchnoi quotes, p. 5)",
          "Ch. I Intro (Vallin-Nielsen, Taimanov-Vorotnikov, Simagin-Beilin, Inarkiev-Vitiugov, pp. 7-14)",
          "Ch. I Sol. 1-72 (Gheorghiu-Ivanovic, p. 69)",
          "Ch. I Sol. 1-91 (Svidler-Volokitin, p. 77)",
          "Ch. I Sol. 1-147 (Polugaevsky-Nezhmetdinov, pp. 108-109)",
          "Ch. II Intro (Randviir-Bronstein, p. 139)",
          "Ch. III Sol. 3-6 (Lopez Martinez-Guseinov, p. 230)",
          "Ch. IV Intro (Prophylactic Thinking, pp. 247-249)"
        ]
      }
    ]
  },
  "unsupported_source_fields": {
    "automated_socratic_state_machine": "unknown (Dvoretsky provides diagram questions such as 'Evaluate 21.f4', 'Calculate 37.Bxg6+', and coaching commentary, which are adapted into a multi-turn Socratic state machine in proposed_engineering_interpretation.)",
    "numeric_draw_floor_centipawn_bounds": "unknown"
  },
  "source_derived_rules": {
    "fallback_exit_verification": {
      "rule_name": "The 'Fallback Exit' (Reserve Continuation) Rule",
      "source_basis": "AM Ch. 29 (Lasker-Marshall, pp. 349-350)",
      "qualitative_logic": "Before entering a sharp, risky continuation (such as capturing a poisoned pawn and allowing a strong tactical counter-blow), verify whether a simple 'fallback exit' exists down the line (e.g., returning material to extinguish the opponent's attack and reach an acceptable position) that can be evaluated without deep calculation. If the fallback exit is sound, the player can enter the variation without having to calculate the most complex main line to the very end from the root."
    },
    "baseline_conditioned_floor_requirement": {
      "rule_name": "Root-Evaluation Gating of Sacrificial Complications",
      "source_basis": "AM Ch. 2 (Spraggett-Browne, p. 25; Kholmov-Jakobsen, p. 28; Arnason-Miles, p. 29); ROR Ex. 1-72 (Gheorghiu-Ivanovic, p. 69); ROR Ex. 1-147 (Polugaevsky-Nezhmetdinov, p. 109)",
      "qualitative_logic": "Before calculating or entering a sacrificial/forcing complication, assess the root position and the quiet alternative: (1) If the root position is clearly advantageous or winning, a sacrificial line that only guarantees a draw floor (perpetual check) or leads to irrational, uncalculable risk must be rejected in favor of a quiet consolidating move. (2) If the root position is inferior, a forcing line that guarantees a draw floor (perpetual check or forced endgame equality) is desirable and sufficient. (3) If the root position is desperate/lost, a sacrifice that creates practical complications requires no correctness or floor verification at all (AM Ch. 1, Lelchuk-Voronova, p. 12)."
    },
    "risk_free_trap_insertion": {
      "rule_name": "Preserving the Perpetual Check Floor When Setting a Trap",
      "source_basis": "ROR Ex. 3-6 (Lopez Martinez-Guseinov, p. 230)",
      "qualitative_logic": "When holding a guaranteed draw floor (such as an immediate perpetual check), a player may insert an intermediate trap move only after verifying that against the opponent's sole correct defense, the forced perpetual check remains intact."
    }
  },
  "proposed_engineering_interpretation": {
    "comp_2_verification_gate": {
      "module_name": "EmergencyExitVerifier (Comp 2)",
      "decision_logic": {
        "inputs": {
          "E_root": "Evaluation of the best quiet/consolidating move at root s_0.",
          "m_sac": "Candidate sacrificial or committal attacking move.",
          "Tree(s_0, m_sac)": "Calculation subtree generated after m_sac."
        },
        "verification_regimes": [
          {
            "regime": "REGIME_WINNING_OR_CLEAR_ADVANTAGE",
            "condition": "$E_{\\text{root}} \\ge +150\\text{ cp}$",
            "rule": "Reject $m_{\\text{sac}}$ if the opponent has any forced branch leading to a draw floor ($|E| \\le 25\\text{ cp}$, e.g., perpetual check) or high-variance irrationality where human calculation horizon cannot verify a forced win (Kholmov-Jakobsen, AM p. 28; Gheorghiu-Ivanovic, ROR p. 69)."
          },
          {
            "regime": "REGIME_EQUAL_OR_UNCLEAR",
            "condition": "$-75\\text{ cp} < E_{\\text{root}} < +150\\text{ cp}$",
            "rule": "Require verification of an Emergency Exit node $s_{\\text{exit}}$ along the main critical branch (perpetual check, forced material recovery, or Lasker-style 'fallback exit' return of material) such that $E(s_{\\text{exit}}) \\ge -35\\text{ cp}$ with low tactical variance before committing to $m_{\\text{sac}}$."
          },
          {
            "regime": "REGIME_INFERIOR_DEFENSIVE",
            "condition": "$-250\\text{ cp} < E_{\\text{root}} \\le -75\\text{ cp}$",
            "rule": "Actively search for a sacrificial combination $m_{\\text{sac}}$ that forces a guaranteed draw floor ($E = 0.00$ via perpetual check, stalemate sanctuary, or fortress, as in Arnason-Miles, AM p. 29; Svidler-Volokitin, ROR p. 77)."
          },
          {
            "regime": "REGIME_DESPERATE_SURVIVAL",
            "condition": "$E_{\\text{root}} \\le -250\\text{ cp}$",
            "rule": "Bypass floor verification entirely (Lelchuk-Voronova, AM p. 12); select $m_{\\text{sac}}$ that maximizes opponent cognitive load and refutation narrowness."
          }
        ]
      }
    },
    "comp_3_socratic_coaching_protocol": {
      "module_name": "OpponentResourceSocraticCoach (Comp 3)",
      "trigger_condition": "User plays an aggressive/sacrificial move $m_{\\text{user}}$ without checking opponent resources, resulting in $\\Delta E_{\\text{SF17}} \\le -150\\text{ cp}$ due to an overlooked opponent counter-blow, unpinning move, intermediate check, or missing emergency exit.",
      "socratic_dialogue_stages": [
        {
          "stage": 1,
          "name": "Perspective Shift & Empathy Prompt (ROR Foreword p. 5, Ch. I p. 7, Ch. IV p. 247)",
          "objective": "Interrupt tunnel vision ('absorption in one's own plans') without revealing the refutation.",
          "prompt_template": "Your move {{user_move}} sets up a clear attacking idea, {{user_intended_threat}}. But remember Tartakower's maxim: 'Your opponent also has a right to exist.' If you flip the board and look at this position from your opponent's perspective, what is the most active, forcing resource they have to disrupt your plan?"
        },
        {
          "stage": 2,
          "name": "Baseline vs. Emergency Exit Audit (AM Ch. 2 p. 25, Ch. 29 p. 349; ROR Ex. 1-72 p. 69)",
          "objective": "Force the user to compare the quiet baseline ('Plan B') against the floor of the complication.",
          "prompt_template": "Before entering these complications with {{user_move}}, how did you assess the starting position if you played a calm consolidating move like {{quiet_candidate_hint}}? And if your opponent meets {{user_move}} with their strongest counter-blow, do you have a guaranteed 'fallback exit'—such as a perpetual check or safe material recovery—or has the game spun out of control?"
        },
        {
          "stage": 3,
          "name": "Geometric Resource Localization (ROR Ch. I & II Taxonomy)",
          "objective": "Guide the user to the specific geometric category of the missed resource (HDR-01 through HDR-05).",
          "prompt_templates_by_category": {
            "HDR-01": "Look closely at the move order of your combination. Instead of recapturing passively as you expected, what happens if your opponent inserts an intermediate check (zwischenschach) first?",
            "HDR-02": "Count the legal moves available to your opponent's king. If they start sacrificing their remaining pieces with check ('rabid pieces'), what happens when you capture them?",
            "HDR-03": "Even though you win material at the end of this line, look at the resulting pawn structure and piece mobility. How will your pieces actually break through the blockade your opponent is setting up?",
            "HDR-04": "You assumed your opponent had to retreat or defend passively. What if they counter-sacrifice a piece on {{target_square_hint}} to exploit the geometry of your back rank or king?",
            "HDR-05": "You are relying on the pin along the {{pin_line_hint}}. How can your opponent break that pin—either by stepping the king off the line, cross-pinning your attacker, or moving the 'pinned' piece with a deadlier counter-threat?"
          }
        },
        {
          "stage": 4,
          "name": "Counter-Refutation or Process-of-Elimination Pivot (ROR p. 10, p. 139)",
          "objective": "Determine whether the user's idea can be salvaged via move-order refinement or must be eliminated.",
          "prompt_template": "Now that you've spotted {{opponent_resource}}, we have two choices: can we refute their retort one move deeper, or can we prepare our idea with a prophylactic move first so {{opponent_resource}} no longer works? If neither works, what is our best choice by the process of elimination?"
        }
      ]
    }
  }
}
```

---

## 4. Summary Verification Matrix

| Specification Dimension | Source Text Grounding (ROR 2015 / AM 2008) | Unsupported / Marked `"unknown"` in Source | Engineering Translation (`Comp 2` / `Comp 3` / `Comp 4`) |
| :--- | :--- | :--- | :--- |
| **1. Asymmetric Verification Ordering** | Forcing tries tested first when holding a backup plan (ROR p. 139; AM pp. 36, 62); Process of Elimination tests opponent's strongest refutations to prune candidates (ROR pp. 138–139); written analysis orders options from weakest to strongest (ROR pp. 132–133). | Explicit over-the-board rule of *"weak replies first when confident vs. strongest refutation first when skeptical"*; numeric confidence thresholds. | Dual-mode `Comp 2` ordering policy gated by confidence score $C_{\text{idea}} \lessgtr \tau_{\text{conf}}$ with a $+2$ ply counter-refutation persistence gate and intermediate node checkpointing. |
| **2. Hidden Defensive Resource Taxonomy** | All 5 geometric categories explicitly analyzed across dozens of games and studies: intermediate checks (`HDR-01`), stalemate sanctuaries (`HDR-02`), positional fortresses (`HDR-03`), counter-sacrifices (`HDR-04`), and unpinning maneuvers (`HDR-05`). | Stockfish 17+ NNUE centipawn thresholds and Maia-3 human policy probability formulas. | `Comp 4` divergence pipeline combining $P_{\text{Maia}}$ human naturalness priors, $\Delta E_{\text{SF17}}$ evaluation swings, SEE filters, king-degree stalemate checks, and ray-pin bitboards. |
| **3. Emergency Exit Verification** | Explicit "fallback exit" rule (AM pp. 349–350); root-evaluation gating of sacrifices (AM pp. 12, 25–29; ROR pp. 69, 77, 109); preserving perpetual check floor when setting traps (ROR p. 230). | Automated multi-turn Socratic state machine schemas and numeric centipawn bounds. | `Comp 2` 4-regime `EmergencyExitVerifier` and `Comp 3` 4-stage `OpponentResourceSocraticCoach` mapped to `HDR-01` through `HDR-05`. |