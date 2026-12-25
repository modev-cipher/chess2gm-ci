# Source-Grounded Pedagogical Rule Specifications: *Grandmaster Training Camp 1: Calculation!*

---

## 0. Technical Note on PDF Format & Source Coverage

1. **Image-Based / Scanned PDF Verification:** Your observation is correct—this PDF consists of scanned page images rather than a native vector text layer, which is why standard PDF viewers cannot highlight or select text directly.
2. **OCR Extraction Scope:** Through optical character recognition (OCR) and visual page inspection, **Pages 1–100** of the PDF are fully readable in the current context. This covers:
   - **Front Matter & Methodology:** Table of Contents (p. 4), Key to Symbols (p. 5), Preface (pp. 6–7), and Introduction with the fully annotated model game *Shankland – Ehlvest, New York 2013* (pp. 8–13).
   - **All 6 Domain Introductions & Exercise Diagrams:** Chapter 1 *Tactics* (pp. 14–25), Chapter 2 *Candidates* (pp. 26–37), Chapter 3 *Combinations* (pp. 38–49), Chapter 4 *Endgames* (pp. 50–61), Chapter 5 *Defense* (pp. 62–73), and Chapter 6 *Deep Calculation* (pp. 74–85).
   - **Sample Solutions:** Chapter 7 *Solutions to Chapter 1: Exercises 1–15* (pp. 86–100).
   - **Unextracted Pages:** Pages 101–362 (covering Solutions 16–300 and Chapter 8 *Conclusion*) are blank placeholders in the text stream and are marked as `"unknown"` where applicable.

---

## 1. The 3-Stage Technical Conversion Algorithm (`Comp 2` & `Comp 3`)

### Epistemic & Source-Audit Notice
* **Source Discrepancy Identification:** The named 3-stage taxonomy (*Stage 1: Stabilize*, *Stage 2: Make the Right Changes*, *Stage 3: Plan for the Pawn*) originates from GM Sam Shankland's separate instructional material on **Converting an Extra Pawn** (and related passed-pawn/conversion work referenced in the Preface, such as *Small Steps 2 Success*), **not** as an explicitly named 3-stage chapter inside *Grandmaster Training Camp 1: Calculation!*.
* **What IS Explicitly Supported in the Provided PDF:**
  1. **Consolidating After Winning Material (Introduction, *Shankland – Ehlvest, New York 2013*, PDF pp. 8–11):** Shankland analyzes winning a pawn (`16.Nxb5!`) and explicitly contrasts failed conversion (`18.b4?`, miscalculating opponent central counterplay `18...Nxe4! 19.Rxe4 c6` and overlooking the defensive resource `23...dxc4!`) against proper consolidation (`18.Ra3!`, described as *"solid and strong"*, followed by neutralizing dynamic counterplay via `18...c6 19.dxc6! Bxc6 20.Ng5! d5 21.exd5 Bxd5 22.Qe2`, leaving White a solid pawn up with two connected passed pawns and no opponent counterplay).
  2. **Avoiding Theoretical Draw Fortresses & Backward-Chaining in Technical Conversion (Chapter 4 *Endgames* Introduction, PDF p. 52):** Shankland explicitly contrasts middlegame calculation with endgame calculation, detailing how modern neural/NNUE engines (Leela Chess Zero, Stockfish NNUE) evaluate a pawn-up but theoretically drawn $4\text{-vs-}3$ rook endgame as $0.00$ rather than $+0.80$, and prescribes a backward-chaining algorithm from the target known technical position.

Below is the structured `PedagogicalRuleSpec` JSON object that strictly separates `"unknown"` (unattested in this specific PDF), `source_derived_rules` (explicitly supported in this PDF), and `proposed_engineering_interpretations`.

```json
{
  "spec_id": "SHANKLAND_GMT1_CONVERSION_COMP2_COMP3",
  "source_metadata": {
    "title": "Grandmaster Training Camp 1 - Calculation!",
    "author": "GM Sam Shankland",
    "trainer_contributor": "GM Jacob Aagaard",
    "publisher": "Quality Chess / Chessable",
    "publication_years": [2022, 2023],
    "extracted_pdf_pages": "1-100 (Pages 101-362 unextracted in text stream)"
  },
  "component_scope": [
    "Comp 2: Technical Conversion Decision Logic",
    "Comp 3: Endgame Transition & Fortress Avoidance"
  ],
  "pedagogical_rule_specs": [
    {
      "stage_id": "STAGE_1_STABILIZE",
      "canonical_stage_name": "Stabilize (Consolidating After Winning Material)",
      "explicit_stage_label_in_source": "unknown (The exact label 'Stage 1: Stabilize' does not appear in GMT1; the concept is explicitly analyzed as 'consolidate his position' in the Introduction, PDF p. 9)",
      "source_derived_rules": {
        "trigger_condition": "Player has just won material (e.g., an extra pawn after 16.Nxb5! in Shankland-Ehlvest, PDF p. 9) and opponent possesses dynamic central or tactical threats (e.g., ...Nxe4 and ...c7-c6).",
        "primary_objective": "Consolidate the position and neutralize opponent counterplay before attempting aggressive expansion.",
        "decision_rules": [
          {
            "rule_id": "CONV_S1_R1",
            "pdf_citation": "Page 9 (Shankland - Ehlvest, move 18)",
            "directive": "Prioritize solid consolidating moves (e.g., 18.Ra3!) over premature expulsions of active enemy pieces (e.g., 18.b4?) until all forcing tactical counter-strikes (such as 18...Nxe4!) are refuted."
          },
          {
            "rule_id": "CONV_S1_R2",
            "pdf_citation": "Page 9 (Shankland - Ehlvest, 18.Ra3! variation)",
            "directive": "Do not overestimate opponent dynamic siege threats (e.g., 18...c6); calculate concrete neutralizing responses (19.dxc6! Bxc6 20.Ng5! forcing 20...d5 21.exd5 Bxd5 22.Qe2) that extinguish counterplay while retaining the extra pawn."
          },
          {
            "rule_id": "CONV_S1_R3",
            "pdf_citation": "Pages 10-11 (Shankland - Ehlvest, moves 22-30)",
            "directive": "When calculating a forcing tactical conversion line, do not stop at an apparently crushing attacking position (e.g., 22.Qh5!); verify opponent defensive intermezzos and captures (22...Bxg5! 23.Bxg5 dxc4!) and assess king safety if the opponent's king can escape (e.g., ...Kf5-e4-d3-c2-b3 on p. 11)."
          }
        ],
        "quantitative_thresholds": "unknown"
      },
      "proposed_engineering_interpretations": {
        "state_machine_gate": "Trigger Stabilization Mode immediately following a positive material delta (+1 pawn or greater) when opponent tactical mobility or forcing checks/captures exceed baseline.",
        "candidate_filter": "Penalize pawn pushes that loosen central control (like 18.b4?) unless tactical verification confirms opponent sacrifices (18...Nxe4!) fail completely."
      }
    },
    {
      "stage_id": "STAGE_2_MAKE_THE_RIGHT_CHANGES",
      "canonical_stage_name": "Make the Right Changes (Trades, Pawn Modifications & Avoiding Theoretical Draw Fortresses)",
      "explicit_stage_label_in_source": "unknown (The exact label 'Stage 2: Make the Right Changes' does not appear in GMT1; the underlying rules are derived from Chapter 4 Intro, PDF p. 52, and Solution 13, PDF p. 97)",
      "source_derived_rules": {
        "trigger_condition": "Transitioning from a middlegame or complex endgame with an advantage into a simplified technical endgame.",
        "primary_objective": "Calculate to a known theoretical endgame position with a 100% certain outcome, avoiding pawn-up theoretical draws.",
        "decision_rules": [
          {
            "rule_id": "CONV_S2_R1",
            "pdf_citation": "Page 52 (Chapter 4 - Endgames Introduction)",
            "directive": "In endgame calculation, do not stop merely at a position that looks pleasant; calculate all the way to a known theoretical position where you are 100% certain of the game result (win vs. draw)."
          },
          {
            "rule_id": "CONV_S2_R2",
            "pdf_citation": "Page 52 (Chapter 4 - Endgames Introduction)",
            "directive": "Distinguish genuinely winning extra-pawn endgames from theoretically drawn extra-pawn endgames (e.g., a technically drawn 4-vs-3 rook endgame, which modern Leela Chess Zero and Stockfish NNUE correctly evaluate as 0.00 rather than +0.80)."
          },
          {
            "rule_id": "CONV_S2_R3",
            "pdf_citation": "Page 97 (Chapter 7 - Solution 13, Wojtaszek - Bluebaum)",
            "directive": "When ahead a full rook but facing king-safety exposure, returning the extra exchange/rook (e.g., 47...Rc2! 48.Rxe6 Rxg2+) to force a trade of queens and rooks into a 3-pawn-up endgame is a valid simplifying transformation to secure the full point."
          }
        ],
        "quantitative_thresholds": {
          "theoretical_draw_4v3_rook_endgame_eval": "0.00 (modern NNUE/Leela evaluation)",
          "legacy_engine_false_positive_eval": "+0.80 (classical engine evaluation of drawn 4v3 rook endgame)"
        }
      },
      "proposed_engineering_interpretations": {
        "terminal_leaf_evaluator": "Attach a theoretical endgame recognizer (or NNUE/tablebase lookup) at leaf nodes of trade sequences so the search tree rejects simplifications into 4-vs-3 single-flank rook endgames despite a +100 centipawn raw material count.",
        "protective_simplification_heuristic": "Allow negative material delta trades (e.g., returning an exchange) if king exposure drops to zero and the resulting pawn endgame or minor-piece endgame exceeds a decisive win threshold."
      }
    },
    {
      "stage_id": "STAGE_3_PLAN_FOR_THE_PAWN",
      "canonical_stage_name": "Plan for the Pawn (Executing the Final Breakthrough)",
      "explicit_stage_label_in_source": "unknown (The exact label 'Stage 3: Plan for the Pawn' does not appear in GMT1; passed-pawn breakthrough calculation is addressed via backward-chaining in Chapter 4 Intro, PDF p. 52, and tactical promotion clearance in Solution 10, PDF pp. 94-95)",
      "source_derived_rules": {
        "trigger_condition": "Endgame or technical conversion position where no immediate tactical win of material exists, or where an advanced passed pawn (e.g., e6) is blockaded/controlled by enemy pieces.",
        "primary_objective": "Force the creation or promotion of a passed pawn via backward-chaining or tactical clearance of key promotion/queening squares.",
        "decision_rules": [
          {
            "rule_id": "CONV_S3_R1",
            "pdf_citation": "Page 52 (Chapter 4 - Endgames Introduction)",
            "directive": "First ask whether there is a direct tactical way to change the character of the game. If the answer is no, work backwards from the finish: define the exact target position you aim to reach, then build a step-by-step move guide to reach that final goal."
          },
          {
            "rule_id": "CONV_S3_R2",
            "pdf_citation": "Page 9 (Shankland - Ehlvest, 18.Ra3! line)",
            "directive": "Favor central pawn exchanges (such as 19.dxc6 Bxc6 20.Ng5 d5 21.exd5 Bxd5) when they leave you with connected passed pawns and strip the opponent of counterplay."
          },
          {
            "rule_id": "CONV_S3_R3",
            "pdf_citation": "Pages 94-95 (Chapter 7 - Solution 10, Duda - Hovhannisyan)",
            "directive": "When an advanced passed pawn (e.g., e6) is restrained, examine exchange sacrifices (28.Rxd6!) that overload the opponent's defenders of the queening path (e7/e8) and critical attacking squares (f7)."
          }
        ],
        "quantitative_thresholds": "unknown"
      },
      "proposed_engineering_interpretations": {
        "backward_chaining_planner": "When root tactical search finds no immediate material gain in a technical endgame, instantiate a goal-state sub-solver targeting pawn promotion or a known winning configuration, and compute the shortest forced path backward to the current board state."
      }
    }
  ]
}
```

---

## 2. 6-Domain Calculation Benchmarks (`Comp 4` & `Comp 5`)

### Summary of Source-Derived Camp Architecture
In the Introduction (PDF pp. 12–13) and the six Chapter Introductions (PDF pp. 16, 28, 40, 52, 64, 76), Shankland provides explicit qualitative and quantitative benchmarks for the 300 calculation exercises (50 per domain) curated by his coach, GM Jacob Aagaard.

```json
{
  "spec_id": "SHANKLAND_GMT1_6_DOMAIN_BENCHMARKS_COMP4_COMP5",
  "source_metadata": {
    "title": "Grandmaster Training Camp 1 - Calculation!",
    "author": "GM Sam Shankland",
    "problem_selector": "GM Jacob Aagaard (selected 100% of the 300 exercises; PDF p. 12)",
    "total_exercises": 300,
    "domains_count": 6,
    "exercises_per_domain": 50,
    "author_solving_duration": "A little over 1 month (full-time Super-GM); estimated at 1 year or more for many players (PDF p. 12)"
  },
  "global_training_protocol": {
    "source_derived_rules": [
      {
        "protocol_id": "PROT_1_BATCH_SOLVING",
        "pdf_citation": "Page 13",
        "rule": "Solve more than one problem at a time before checking solutions to mimic tournament conditions and prevent emotional swings (complacency/arrogance during winning streaks or frustration/quitting during losing streaks). Recommended batch size: 1 page (typically 6 exercises)."
      },
      {
        "protocol_id": "PROT_2_WRITTEN_SOLUTIONS",
        "pdf_citation": "Page 13",
        "rule": "Write down all solutions before checking answers to force slower, more deliberate calculation and preserve an record of what was calculated."
      },
      {
        "protocol_id": "PROT_3_PHYSICAL_BOARD",
        "pdf_citation": "Pages 12-13",
        "rule": "Set up positions on a physical chessboard with no computer/engine turned on (except for trivial warm-up positions solved in a few seconds upon opening the file)."
      }
    ],
    "difficulty_partition": {
      "part_1_foundational": ["Chapter 1: Tactics", "Chapter 2: Candidates", "Chapter 3: Combinations"],
      "part_2_advanced": ["Chapter 4: Endgames", "Chapter 5: Defense", "Chapter 6: Deep Calculation"],
      "easiest_domains_explicit": ["Chapter 1: Tactics", "Chapter 3: Combinations"],
      "hardest_domains_explicit": ["Chapter 4: Endgames", "Chapter 6: Deep Calculation"]
    }
  },
  "domain_benchmarks": [
    {
      "domain_number": 1,
      "domain_name": "Tactics",
      "chapter_reference": "Chapter 1 (Pages 14-25; Solutions on Pages 87-128)",
      "exercise_range": "1-50 (50 exercises)",
      "source_derived_rules": {
        "selection_criteria": [
          "Positions falling into the category of strict tactics (PDF p. 16).",
          "First few positions are easy warm-ups (e.g., Exercises 1-2), scaling up in difficulty very quickly (PDF pp. 16, 87).",
          "Predominantly practical game positions where the player at the board (often a strong player/GM) missed the tactic (PDF pp. 16, 92)."
        ],
        "relative_difficulty_rank": "Tied for easiest section in the book alongside Chapter 3 (PDF p. 12).",
        "target_accuracy_benchmark": "Improve accuracy on easier tactical positions from 80% to 90%; 50/50 (100%) is explicitly not expected even for Super-GMs (PDF p. 16).",
        "decision_and_search_heuristics": [
          "Rule 1: Always examine all checks and captures (PDF p. 16).",
          "Rule 2 ('Do It Anyway' Rule): If there is a move you really want to make and your opponent is stopping you from making it, the first question to ask is: 'What happens if I do it anyway?' (PDF pp. 16, 87-88, 89, 98-99).",
          "Rule 3 (Anti-Automaticity Rule): Be very wary of automatic moves/recaptures that are not 100% forced (PDF pp. 16, 99).",
          "Rule 4: Always stretch your mind to consider candidate moves missed on the first pass (PDF p. 16).",
          "Fallback Diagnostic (Jacob Aagaard's 3 Questions when stuck): (1) Where are the weaknesses? (2) Which is my worst-placed piece? (3) What is your opponent's idea? (PDF p. 16)."
        ]
      },
      "proposed_engineering_interpretations": {
        "benchmark_metric": "Pass@1 accuracy threshold >= 0.90 on shallow-to-medium tactical forcing trees.",
        "move_ordering_prior": "Assign highest priority to all legal checks, captures, and pseudo-sacrifices on squares controlled by the opponent ('Do It Anyway' generator)."
      }
    },
    {
      "domain_number": 2,
      "domain_name": "Candidates",
      "chapter_reference": "Chapter 2 (Pages 26-37; Solutions on Pages 128-167)",
      "exercise_range": "51-100 (50 exercises)",
      "source_derived_rules": {
        "selection_criteria": [
          "Positions featuring one difficult-to-see move within the first 1-2 moves of the root position because it looks wrong or counter-intuitive (PDF p. 28).",
          "Once the key candidate move is identified, the subsequent variation is relatively easy to calculate (PDF p. 28).",
          "Designed to counteract over-pruning of legal moves caused by experienced players relying too heavily on quick intuitive dismissal (PDF p. 28)."
        ],
        "relative_difficulty_rank": "One of the easier chapters (Part 1 foundational tier), though 100% score is not expected (PDF p. 28).",
        "target_accuracy_benchmark": "unknown (No numeric percentage stated; < 100% expected, PDF p. 28).",
        "decision_and_search_heuristics": [
          "Root-Breadth Rule: Focus on broadening candidate generation within the first 1 or 2 moves from the board position (PDF p. 28).",
          "Struggle-Diagnostic Rule: In this training domain, if you are struggling deep inside a variation, you are probably looking in the wrong place and missed a candidate move near the root (PDF p. 28).",
          "Practical Caveat: Do not make a general tournament habit of constantly doubling back to the start of a line whenever a variation gets difficult (PDF p. 28)."
        ]
      },
      "proposed_engineering_interpretations": {
        "search_policy": "Widen root beam width (top-K candidates at ply 1-3) by lowering intuitive policy-network pruning thresholds; if deep rollout variance remains high/unresolved, trigger a single root-level candidate expansion pass."
      }
    },
    {
      "domain_number": 3,
      "domain_name": "Combinations",
      "chapter_reference": "Chapter 3 (Pages 38-49; Solutions on Pages 168-203)",
      "exercise_range": "101-150 (50 exercises)",
      "source_derived_rules": {
        "selection_criteria": [
          "Combinational positions containing a high density of checks and captures in nearly every exercise (PDF p. 40).",
          "Focused on developing combinational vision through repetition of themes (PDF p. 40).",
          "More surface-level and tactical than Chapters 4-6, but selected from real games where strong players frequently misplayed them (PDF p. 40)."
        ],
        "relative_difficulty_rank": "Tied with Chapter 1 as the easiest chapter of the book (PDF pp. 12, 40).",
        "target_accuracy_benchmark": "Improve accuracy from 90% to 95% ('Aim for perfection', though 100% is not expected; PDF p. 40).",
        "decision_and_search_heuristics": [
          "Primary Rule: Always examine all checks and captures at every node of the combination (PDF p. 40)."
        ]
      },
      "proposed_engineering_interpretations": {
        "benchmark_metric": "Pass@1 accuracy threshold >= 0.95 on forcing sacrificial check/capture trees.",
        "quiescence_extension": "Extend forcing check-and-capture sequences exhaustively until quiet terminal states are reached."
      }
    },
    {
      "domain_number": 4,
      "domain_name": "Endgames",
      "chapter_reference": "Chapter 4 (Pages 50-61; Solutions on Pages 204-247)",
      "exercise_range": "151-200 (50 exercises)",
      "source_derived_rules": {
        "selection_criteria": [
          "Reduced-material endgame positions requiring concrete calculation to a known theoretical outcome (100% certainty of win or draw; PDF p. 52).",
          "Includes both tactical/combinational endgame tricks and non-material-winning positions requiring forcing a transition into a technical position with a known outcome (PDF p. 52)."
        ],
        "relative_difficulty_rank": "Tied with Chapter 6 as the hardest section in the book; marks the transition to the advanced second half (Chapters 4-6; PDF pp. 12, 52).",
        "target_accuracy_benchmark": "unknown (No numeric percentage stated; explicitly ranked among the hardest chapters where Shankland failed a fair share, PDF pp. 12, 52).",
        "decision_and_search_heuristics": [
          "Endgame Termination Rule: Unlike middlegame calculation (which stops at a position you understand and are happy with), calculate endgames until reaching a known position where you are 100% sure of the result (PDF p. 52).",
          "Directness Gate: Always ask first whether there is a direct tactical way to change the character of the game (PDF p. 52).",
          "Backward-Chaining Algorithm: If no direct tactical win exists, work backwards from the finish—identify the target technical position and construct a step-by-step move sequence to reach it (PDF p. 52).",
          "Theoretical Evaluation Rule: Use theoretical endgame knowledge (e.g., recognizing a 4-vs-3 rook endgame is 0.00 rather than +0.80) to evaluate leaf positions accurately without needing to calculate additional plies (PDF p. 52)."
        ]
      },
      "proposed_engineering_interpretations": {
        "hybrid_search_architecture": "Combine forward alpha-beta tactical search with backward goal-state planning anchored to endgame tablebases or NNUE theoretical-draw classifiers."
      }
    },
    {
      "domain_number": 5,
      "domain_name": "Defense",
      "chapter_reference": "Chapter 5 (Pages 62-73; Solutions on Pages 248-293)",
      "exercise_range": "201-250 (50 exercises)",
      "source_derived_rules": {
        "selection_criteria": [
          "Bad, unpleasant, or worse positions where the player must defend accurately to contain opponent activity, keep attacks at bay, and save a half point (PDF p. 64)."
        ],
        "relative_difficulty_rank": "Advanced tier (much harder than Chapters 1-3, but subjectively rated by Shankland as slightly easier for him than Chapters 4 and 6; PDF p. 64).",
        "target_accuracy_benchmark": "unknown (No numeric percentage stated; Shankland notes getting some exercises wrong and finding a couple 'impossible', PDF p. 64).",
        "decision_and_search_heuristics": [
          "Activity Containment Rule: Focus calculation on containing opponent piece activity and neutralizing direct attacking threats (PDF p. 64).",
          "Practical Risk-Enablement Principle: Strong defensive calculation builds confidence that entering a sharp/risky position will not automatically lose if things go wrong, enabling higher risk-taking for a full point in tournament play (PDF p. 64)."
        ]
      },
      "proposed_engineering_interpretations": {
        "defensive_mode_objective": "When root evaluation is negative, switch objective function to minimax threat-refutation (minimizing opponent's maximum forcing attack value and maximizing draw/fortress probability)."
      }
    },
    {
      "domain_number": 6,
      "domain_name": "Deep Calculation",
      "chapter_reference": "Chapter 6 (Pages 74-85; Solutions on Pages 294-342)",
      "exercise_range": "251-300 (50 exercises)",
      "source_derived_rules": {
        "selection_criteria": [
          "The 'ultimate test' synthesizing all prior calculation domains into complex, multi-ply problems (PDF p. 76).",
          "Positions where a combination starts several moves deep into a variation rather than at the root position (PDF p. 76).",
          "Positions requiring finding hidden candidate moves deep inside a variation rather than at move 1 (PDF p. 76).",
          "Positions requiring calculating long forcing lines that transition from a middlegame into an endgame (PDF p. 76)."
        ],
        "relative_difficulty_rank": "Tied with Chapter 4 as the hardest section in the book (PDF pp. 12, 76).",
        "target_accuracy_benchmark": "unknown (No numeric percentage stated; 100% is explicitly deemed impossible without engine assistance, PDF p. 76).",
        "decision_and_search_heuristics": [
          "Multi-Domain Synthesis Rule: Apply candidate-move expansion (Domain 2), check/capture combinational vision (Domains 1 & 3), defensive resource verification (Domain 5), and endgame transition evaluation (Domain 4) at interior nodes several plies deep in the calculation tree (PDF p. 76)."
        ]
      },
      "proposed_engineering_interpretations": {
        "deep_tree_policy": "Disable aggressive late-move reductions (LMR) and static null-move pruning along principal forcing variations; trigger full candidate-move and check/capture expansion at interior critical nodes where phase transitions (middlegame-to-endgame) occur."
      }
    }
  ]
}
```

---

## 3. Summary Comparison Table: Source-Derived Facts vs. Unknowns

| Requirement / Field | Status in Provided PDF (*GMT1: Calculation!*) | Exact Source Citation & Value |
| :--- | :--- | :--- |
| **PDF Text Layer Status** | **Verified Scanned / Image-Only** | Pages 1–100 OCR-extracted; Pages 101–362 unextracted. |
| **3-Stage Conversion Labels (*Stabilize*, *Make the Right Changes*, *Plan for the Pawn*)** | **`unknown` (External to *GMT1*)** | These exact stage titles belong to Shankland's *Converting an Extra Pawn* curriculum, not *GMT1*. |
| **Post-Material-Win Consolidation Rules** | **Explicitly Supported** | Introduction (*Shankland – Ehlvest, 2013*, pp. 8–11): Play solid consolidation (`18.Ra3!`) over premature piece expulsion (`18.b4?`); calculate opponent central counterplay (`18...Nxe4!`, `18...c6`) and defensive intermezzos (`23...dxc4!`). |
| **Theoretical Draw Fortress Avoidance** | **Explicitly Supported** | Chapter 4 Intro (p. 52): Calculate to a known theoretical position ($100\%$ result certainty); recognize $4\text{-vs-}3$ rook endgame as $0.00$ (NNUE/Leela) vs. $+0.80$ (legacy evaluation). |
| **Endgame Backward-Chaining** | **Explicitly Supported** | Chapter 4 Intro (p. 52): Check for direct character-changing tactics first; if none exist, work backwards from the target finish position. |
| **Domain 1 (*Tactics*) Benchmark** | **Explicitly Supported** | Chapter 1 Intro (p. 16): $50$ puzzles; easiest tier; target accuracy increase from $80\%$ to $90\%$; 4 calculation tenets + Aagaard's 3 questions. |
| **Domain 2 (*Candidates*) Benchmark** | **Explicitly Supported** | Chapter 2 Intro (p. 28): $50$ puzzles; easier tier; unintuitive candidate moves within first $1\text{–}2$ moves; struggling deep in a line signals a missed root candidate. |
| **Domain 3 (*Combinations*) Benchmark** | **Explicitly Supported** | Chapter 3 Intro (p. 40): $50$ puzzles; easiest tier (with Ch. 1); target accuracy increase from $90\%$ to $95\%$; examine all checks and captures. |
| **Domain 4 (*Endgames*) Benchmark** | **Explicitly Supported** | Chapter 4 Intro (p. 52): $50$ puzzles; hardest tier (with Ch. 6); calculate to known theoretical outcome; backward-chaining. |
| **Domain 5 (*Defense*) Benchmark** | **Explicitly Supported** | Chapter 5 Intro (p. 64): $50$ puzzles; advanced tier (harder than Ch. 1–3, easier for Shankland than Ch. 4 & 6); contain activity to save $0.5$ pt and enable practical risk-taking. |
| **Domain 6 (*Deep Calculation*) Benchmark** | **Explicitly Supported** | Chapter 6 Intro (p. 76): $50$ puzzles; hardest tier (with Ch. 4); combinations and candidates several moves deep; middlegame-to-endgame transitions. |