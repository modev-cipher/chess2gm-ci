# Pedagogical Rule Specifications: GM RB Ramesh Calculation Framework

This document contains four structured `PedagogicalRuleSpec` JSON objects extracted from GM RB Ramesh's *Improve Your Chess Calculation* (New In Chess, 2022). All rules are paraphrased without verbatim text or puzzle move sequences. Every specification strictly separates **source-derived rules** from **unsupported/unknown fields** (`"unknown"`) and **proposed engineering interpretations**.

```json
{
  "schema_version": "1.0.0",
  "source_metadata": {
    "title": "Improve Your Chess Calculation (The Ramesh Chess Course #1)",
    "author": "GM RB Ramesh",
    "publisher": "New In Chess",
    "publication_year": 2022
  },
  "pedagogical_rule_specs": [
    {
      "spec_id": "MECH_01_STATIC_DYNAMIC_AUDIT",
      "mechanism_name": "Static vs. Dynamic Balance Audit",
      "target_components": ["Comp 2", "Comp 3"],
      "source_citations": [
        "PDF p. 9 (How to use this book, Points 1–2)",
        "PDF pp. 12–13 (Chapter 1: Dynamic and static positions)",
        "PDF p. 20 (Game 3 pre-calculation assessment)",
        "PDF p. 39 (Game 8 concrete action in inferior static balance)",
        "PDF pp. 59–62 (Drawback principle vs. Prophylaxis; Pawn breaks)",
        "PDF p. 70 (Maintaining tension)",
        "PDF pp. 79–83 (Static position areas & 4-tier Assessment of positions)",
        "PDF p. 94 (Game 37 acting within a temporary dynamic window)",
        "PDF p. 131 (Game 39 delaying forcing play when opponent lacks counterplay)",
        "PDF p. 157 (Game 46 forcing play at peak development disparity)",
        "PDF p. 194 (Game 54 4-point criteria for material sacrifice and active counterattack)",
        "PDF p. 258 & p. 551 (Game 58 & Ch. 7 Point 4: quiet king-safety prophylaxis inside dynamic positions)"
      ],
      "source_derived_rules": {
        "pre_calculation_audit_sequence": [
          {
            "step_order": 1,
            "factor": "King Safety",
            "audit_rule": "Compare the safety and exposure of both kings first. In dynamic positions or opposite-side castling, king safety overrides material and pawn structure.",
            "priority_rank": 1
          },
          {
            "step_order": 2,
            "factor": "Piece Placement & Activity (Quality of Units)",
            "audit_rule": "Compare piece coordination, harmony, development completion, and mobility. Assess whether pieces are clustered away from the main theater of action or stepping on each other's toes.",
            "priority_rank": 2
          },
          {
            "step_order": 3,
            "factor": "Material Parity (Quantity of Units)",
            "audit_rule": "Compare material balance third. Material holds high value in static positions but is subordinate to king safety, time, and piece activity in dynamic positions.",
            "priority_rank": 3
          },
          {
            "step_order": 4,
            "factor": "Positional & Structural Factors",
            "audit_rule": "Compare pawn structure (fixed vs. broken, weak base pawns), space advantage, weak/strong squares, passed pawns, central control, and the bishop pair.",
            "priority_rank": 4
          }
        ],
        "position_classification_criteria": {
          "dynamic_position_indicators": [
            "Factors on the board are changing rapidly and in constant flux.",
            "Open lines or complex attacking formations exist.",
            "Pawn breaks are available to open lines or challenge space.",
            "Forcing moves (checks, captures, threats, pawn breaks) are possible.",
            "Time (number of moves required to achieve an objective) is critical."
          ],
          "static_position_indicators": [
            "Factors on the board are not changing rapidly; the position is calm, simple, or closed.",
            "Pawn structures are fixed.",
            "Forcing moves are not possible.",
            "The time factor is minimally relevant compared to long-term structural and material factors."
          ]
        },
        "strategic_mode_selection_rules": {
          "mandate_immediate_forcing_calculation": [
            {
              "condition": "Temporary Dynamic Advantage vs. Long-Term Static Deficit",
              "rule": "If the opponent holds a long-term static or material advantage (e.g., extra pawn, bishop pair, or minor pieces outweighing a queen) and only needs time to coordinate or develop, the player must act immediately with forcing moves/threats to prevent consolidation (p. 39, p. 94)."
            },
            {
              "condition": "Peak Development / Coordination Disparity",
              "rule": "If all of a player's pieces are ideally placed while the opponent has not completed development or has scattered pieces, the player must force matters immediately before the opponent can organize defensive resources (p. 157, p. 335)."
            },
            {
              "condition": "Cramped / Slightly Worse Position",
              "rule": "When pieces lack space or the position is slightly worse, avoid passive defense or aimless drifting moves; use timely pawn breaks, active counterplay, or concrete forcing sequences to equalize or liquidate immediately (p. 39, p. 44, p. 65, p. 102)."
            },
            {
              "condition": "Justified Material Sacrifice Triggers",
              "rule": "A player may sacrifice material (typically a pawn) for dynamic compensation when it achieves at least one of four goals: (1) keeps own king safe or slows enemy attack, (2) weakens enemy king or prevents it from reaching safety, (3) activates own passive pieces, or (4) keeps enemy pieces passive (p. 194)."
            }
          ],
          "mandate_slow_improvement_or_prophylaxis": [
            {
              "condition": "Opponent Lacks Active Counterplay",
              "rule": "When the opponent has a permanently passive piece or no constructive way to improve their position, do not rush into forcing play; use the available time to maximize king and piece placement and prevent opponent checks first (p. 131)."
            },
            {
              "condition": "Forcing Attack Fails Against Best Defense",
              "rule": "When deep calculation proves that an attractive sacrifice or direct forcing attack is neutralized by an opponent's defensive resource, reject the forcing line and play a quiet piece-improving or preparatory move (p. 20, p. 80)."
            },
            {
              "condition": "Own King Vulnerability in Dynamic Positions",
              "rule": "Even in sharp attacking positions, if the opponent possesses a disruptive intermediate check or counter-attack against the player's king, execute a quiet prophylactic king-safety move before launching the forcing attack (p. 258, p. 303, p. 551)."
            },
            {
              "condition": "Maintaining Pawn/Piece Tension",
              "rule": "Withhold exchanges and maintain tension unless: (a) releasing tension yields a concrete gain (open file, passed pawn, initiative, bishop pair, superior structure), (b) the opponent threatens to release tension favorably on their next turn, or (c) keeping tension serves no useful purpose (p. 70)."
            }
          ],
          "tool_selection_mapping": {
            "dynamic_primary_tools": [
              "Calculation",
              "Attack (evaluating pawn vs. piece attack, target weaknesses, front vs. flank, immediate vs. delayed, sacrifice necessity)",
              "Tactics",
              "Forcing moves (Checks, Captures, Threats, Pawn breaks)",
              "Active defence / Counter-attack",
              "The initiative",
              "The drawback principle (exploiting the downside of the opponent's last move)",
              "The pawn break",
              "Maintaining tension",
              "Intermediate moves"
            ],
            "static_primary_tools": [
              "Prophylaxis (preventing the positive intent of the opponent's next move)",
              "Piece improvement / Maneuvering"
            ]
          }
        }
      },
      "unsupported_or_unknown_fields": {
        "centipawn_evaluation_thresholds": "unknown",
        "quantitative_factor_weights": "unknown",
        "thirteen_additional_static_concepts": "unknown (explicitly deferred by author to a subsequent volume on PDF p. 83)",
        "automated_position_classifier_formula": "unknown"
      },
      "proposed_engineering_interpretations": {
        "comp_2_candidate_generator_gate": "Implement a pre-calculation audit step in Comp 2 that requires tagging the position across Ramesh's 4 ordered dimensions (King Safety -> Piece Activity -> Material -> Structure) before unlocking variation tree entry.",
        "comp_3_mode_selector_heuristic": "In Comp 3, classify a root position as DYNAMIC if legal forcing moves (CCTP) alter king safety or piece activity scores, or if a development/coordination differential exists; otherwise classify as STATIC and prioritize prophylaxis and piece-maneuvering prompts over deep tactical tree expansion."
      }
    },
    {
      "spec_id": "MECH_02_FAST_ELIMINATION_PRUNING",
      "mechanism_name": "The 'Fast Elimination' Pruning Heuristic",
      "target_components": ["Comp 2"],
      "source_citations": [
        "PDF p. 20 (Game 3 eliminating easily-refutable moves first to reduce mental clutter)",
        "PDF p. 179 (Game 53 quickly refuting purposeless candidate moves)",
        "PDF pp. 210–211 (Chapter 3: What to do with the list of candidate moves? - 4 methods & conditional mixing rule)",
        "PDF pp. 366, 439–440 (CCTP forcing-move priority order)",
        "PDF pp. 408–409 (Chapter 5, Point 6: Crocodile and rock river-crossing analogy)",
        "PDF pp. 422–423 (Chapter 5, Point 8: Preliminary analysis to avoid long unnecessary variations)",
        "PDF pp. 432–433 (Chapter 5, Point 11: Proper vs. improper use of the elimination technique)"
      ],
      "source_derived_rules": {
        "candidate_list_generation_scope": [
          "Generate a list of reasonable candidate moves at the root position before calculating deep lines (p. 9, p. 374).",
          "Generate candidate lists not only for the player's own moves, but also for the opponent's replies at interior branching nodes where moves are not forced (p. 20, p. 375, p. 387)."
        ],
        "four_candidate_processing_methods": [
          {
            "method_id": 1,
            "name": "Forcing-First Ordering (CCTP)",
            "description": "Identify and analyze the most forcing continuations first in strict order: (1) Checks, (2) Captures, (3) Threats/Attacks, (4) Pawn breaks, before considering quiet moves. When multiple forcing moves exist, prioritize the one that exploits the drawback of the opponent's previous move (p. 210, p. 334, p. 366, p. 439)."
          },
          {
            "method_id": 2,
            "name": "Quick Preliminary Scan",
            "description": "Perform a brief preliminary analysis of each candidate move on the list to eliminate moves that fail early, narrowing options before committing deep bandwidth to a single line (p. 210, p. 423)."
          },
          {
            "method_id": 3,
            "name": "Primary Candidate First",
            "description": "Analyze the most promising candidate move first to try to make it work; only analyze alternatives if the primary move fails (p. 210)."
          },
          {
            "method_id": 4,
            "name": "Fast Elimination of Less-Promising / Easily-Refutable Candidates First",
            "description": "Identify candidate moves (either own options or opponent defensive replies at an interior node) that appear less likely to succeed or are easily refutable. Refute and eliminate them first with minimal effort to clear mental clutter, then dedicate full working memory to the remaining main line (p. 20, p. 211)."
          }
        ],
        "conditional_strategy_selection_rule": {
          "when_objective_feels_achievable": "If the player intuitively believes the positional objective (e.g., a forced win or successful defense) can be met from the candidate list, use Method 4 / Method 2: analyze and eliminate the uncertain or easily-refutable moves first using clear variations or logic to narrow down the list to the truth (p. 20, p. 211).",
          "when_objective_feels_doubtful": "If the player intuitively doubts the candidate moves will achieve the desired objective, use Method 3: analyze the most promising main line first. If it fails, rapidly discard the weaker candidates and either generate a fresh candidate list (looking for special/non-standard moves) or lower the objective expectation for the position (p. 211, p. 400)."
        },
        "refutation_and_pruning_criteria": [
          {
            "criterion": "Concrete Tactical Refutation",
            "rule": "Eliminate a candidate move if a direct forcing reply (checkmate, material loss, or decisive loss of tempo) refutes it with minimal effort (p. 20, p. 211)."
          },
          {
            "criterion": "Logical / Objective Irrelevance",
            "rule": "Quickly eliminate a candidate move using logic, common sense, or chess principles if it fails to address the core demand of the position (e.g., neither stopping the opponent's passed pawn nor advancing one's own pawn in a race), while remaining alert to exceptions where a principle-breaking move is concrete best (p. 179, p. 211)."
          },
          {
            "criterion": "Exhaustive Elimination Deduction",
            "rule": "At an interior opponent branching node, once all easily-refutable replies are eliminated, the sole remaining resilient reply is established as the main line. If that main line cannot be refuted, the player's root candidate move must be eliminated (p. 20)."
          },
          {
            "criterion": "Non-Permanent Pruning across Plies",
            "rule": "Eliminating an idea at node N does not permanently ban that move at node N+2; because board dynamics change with each ply, a previously refuted move may become the winning move later in the variation (p. 179)."
          }
        ],
        "anti_patterns_to_prevent": [
          "Stubbornly re-analyzing a refuted pet move repeatedly instead of eliminating it and moving to the next candidate (p. 86, p. 432).",
          "Eliminating the objectively correct move due to a superficial calculation error or missed defensive resource in its follow-up (p. 49, p. 432, p. 498)."
        ]
      },
      "unsupported_or_unknown_fields": {
        "explicit_1_to_3_ply_numeric_rule": "unknown (The source text demonstrates short 1–3 move refutations in examples such as Game 3 on p. 20 and Game 53 on p. 179, and specifies 'quick preliminary analysis' and 'least effort', but does not state a formal '1–3 plies' numeric threshold rule.)",
        "working_memory_token_budget": "unknown"
      },
      "proposed_engineering_interpretations": {
        "comp_2_fast_pruning_ply_cap": "Operationalize Ramesh's 'quick preliminary analysis' and 'least effort' elimination (p. 20, p. 210) in Comp 2 as a shallow 1–3 ply verification pass: prompt the user to refute blunder/inferior branches within 1–3 plies and lock/collapse those branches in the UI tree before expanding the main line.",
        "comp_2_candidate_ordering_state_machine": "Require users to tag candidate moves as 'Primary/Main' vs. 'Secondary/Easily-Refutable'. When in 'Verify Win/Defense' mode, enforce resolving Secondary candidates first via 1–3 ply refutations to declutter the active workspace."
      }
    },
    {
      "spec_id": "MECH_03_FIVE_TIER_ELO_CALIBRATION",
      "mechanism_name": "5-Tier Elo Calibration",
      "target_components": ["Comp 5"],
      "source_citations": [
        "PDF pp. 9–11 (How to use this book, Point 10: 5-Level Elo definitions)",
        "PDF pp. 76–77 (Game 29: 1800+ student blindfold analysis)",
        "PDF pp. 89–101 (Chapter 2, Games 36 & 37: Live session logs with 1470, 1735, 1830, 1850, 1900, 2050, 2115, 2125 rated students)",
        "PDF p. 152 (Rating-specific mistake differentiation)",
        "PDF pp. 172–173 (Game 50: Upcoming vs. Intermediate vs. Advanced calculation expectations)",
        "PDF pp. 177–180 (Game 53: 2200 USCF student blindfold analysis logs)",
        "PDF p. 210 (Level 1 training priority)",
        "PDF p. 290 (Game 60: 2340 USCF student blindfold timing and depth)",
        "PDF pp. 301, 310–311 (Game 63: 2600+ GM error vs. IM/GM blindfold finds)",
        "PDF p. 320 (Game 64: Training 1400–1800 players to calculate at 2200–2400 levels)",
        "PDF pp. 347–349 (Games 74–75: 1785, 1900, 2150 USCF student errors)",
        "PDF pp. 402–404 (Game 96: Level 1 & Level 2 cognitive failure modes)",
        "PDF pp. 410–411, 484 (Games 98 & 141: 1900 & 2040 USCF student logs)",
        "PDF pp. 438–441 (Chapter 6: Study-solving guidelines for Levels 1 & 2)"
      ],
      "source_derived_rules": {
        "tiers": [
          {
            "level": 1,
            "elo_range": "1200–1600",
            "recommended_thinking_time_minutes": "2 to 8 minutes (up to 10 minutes for tougher mating nets like Game 32)",
            "cognitive_expectations": [
              "Prioritize tactical vision and short-term forcing calculation over positional or opening study (p. 210, p. 552).",
              "Calculate straightforward, single-line forcing variations (checks, captures, threats, pawn races) accurately to the end without moving pieces (p. 172, p. 439).",
              "Learn to value king safety, time, and piece activity over material greed by practicing sacrifices (p. 210, p. 451).",
              "Recognize foundational endgame/study motifs: stalemate, underpromotion, knight forks, and tempo-losing king triangulation (pp. 441–453)."
            ],
            "typical_calculation_errors": [
              "Immediately rejecting sacrifices (e.g., 29.Nxd4 in Game 96) because they look like blunders (p. 403).",
              "Starting analysis with quiet, non-forcing moves instead of checks, captures, and threats (p. 366).",
              "Playing automatic, passive defensive moves when attacked rather than seeking active counterplay (p. 44).",
              "Stopping calculation after finding the first 1–2 moves or making a single threat, relaxing vigilance before the final move (p. 411, p. 415, p. 439).",
              "Difficulty finding or evaluating unforced quiet moves that weave a mating net (p. 81).",
              "Inability to spot non-obvious tactical defensive resources for the opponent (p. 403).",
              "Releasing pawn tension prematurely due to discomfort with tension and complexity (p. 70)."
            ]
          },
          {
            "level": 2,
            "elo_range": "1600–2000",
            "recommended_thinking_time_minutes": "3 to 8 minutes per task (5 to 40 minutes for studies)",
            "cognitive_expectations": [
              "Calculate several moves ahead while finding 1–2 non-obvious/tough moves and handling a few branches (p. 43, p. 173).",
              "Begin integrating chess principles, logic, common sense, the drawback principle, and pattern recognition with concrete calculation (p. 60, p. 173).",
              "Find critical defensive resources for the opponent from the initial position before committing to a line (p. 42–43)."
            ],
            "typical_calculation_errors": [
              "Visualization haziness ('disappearing/reappearing pieces'): forgetting that a pawn or piece has moved or been captured earlier in the variation, blocking legal moves or allowing illegal ones (p. 95, p. 361).",
              "Suggesting 'too creative' or impulsive sacrifices out of excitement when calculating blindfolded without checking refutations (p. 96).",
              "Getting stuck after a short sequence of forced moves (3–4 plies) when the required continuation is a quiet move or piece improvement (p. 95).",
              "Stopping calculation prematurely after seeing an attractive tactical idea (3–6 plies) and making a hasty, naive evaluation without checking the opponent's best defense (p. 97, p. 403).",
              "Treating two similar-looking moves (e.g., king to g2 vs. f2) as identical without investigating concrete move-order nuances (p. 76, p. 423).",
              "Failing to deduce that an earlier move was a mistake when multiple subsequent candidate replies all fail (p. 100).",
              "Miscounting material or misassessing the final position at the end of a 8–10 ply variation (p. 99)."
            ]
          },
          {
            "level": 3,
            "elo_range": "2000–2400",
            "recommended_thinking_time_minutes": "5 to 10 minutes per task (up to 15–30 minutes for full multi-branch blindfold positions/studies)",
            "cognitive_expectations": [
              "Calculate deep, multi-branch variations blindfolded, including defensive resources for both sides, intermediate moves (zwischenzug), and quiet pawn breaks in dynamic positions (pp. 20–27, p. 68, p. 75).",
              "Eliminate easily-refutable candidate moves first to focus bandwidth on the critical main line (p. 20).",
              "Combine prophylactic thinking with concrete tactical calculation (p. 80)."
            ],
            "typical_calculation_errors": [
              "Over-reliance on 'obvious' moves: trusting natural-looking attacks or defenses (e.g., 23...Rf8? or 27.Qd6?) and missing multi-step defensive maneuvers (e.g., ...Rg8-g6) or quiet pawn breaks (p. 23–24, p. 68).",
              "Forgetting distant pieces on the board (e.g., a bishop on b3) deep inside a variation (p. 90).",
              "Getting lost when an unforced variation hits a dead end because alternative candidate moves were not pre-identified at the branching node (p. 99).",
              "Subconsciously rejecting a winning move at node N+2 because the same move failed earlier at node N, ignoring how board dynamics changed (p. 179).",
              "Getting distracted by material capture during a mating attack instead of maintaining attacking momentum (p. 23, p. 347).",
              "Missing unexpected intermediate moves (counter-pins or quiet sacrifices) due to assuming continuity of action (p. 73, p. 75)."
            ]
          },
          {
            "level": 4,
            "elo_range": "2400–2600",
            "recommended_thinking_time_minutes": "5 to 15 minutes per task (15 to 30 minutes for complex studies)",
            "cognitive_expectations": [
              "Navigate highly complex, multi-wave attacks and active defenses blindfolded, finding quiet king-safety moves in the middle of an attack (p. 33, p. 303), backward piece retreats (p. 305, p. 326), and multiple underpromotions or domination themes (pp. 384–387, pp. 514–536).",
              "Accurately evaluate long-term dynamic compensation vs. material deficit and transition seamlessly between middlegame attacks and technical endgames (p. 47, p. 163)."
            ],
            "typical_calculation_errors": [
              "Choice overload in practical play: blundering when faced with multiple equally attractive active continuations under clock pressure (p. 49).",
              "Eliminating the objectively best move from the candidate list due to missing a subtle dual-purpose defensive resource (e.g., 27.Qa1!) deeper in the line (p. 49).",
              "Playing out of inertia / over-consistency with a prior strategic plan instead of recalibrating when the opponent introduces a new dynamic resource (pp. 391–395).",
              "Declining complex, calculable sacrifices out of practical risk-aversion rather than calculating deeply to refute them (pp. 569–570).",
              "Collapsing or blundering in the final phase after defending an inferior position under prolonged psychological pressure (p. 50, p. 187)."
            ]
          },
          {
            "level": 5,
            "elo_range": "2600 & above",
            "recommended_thinking_time_minutes": "3 to 20 minutes per sub-task (up to several hours for complete blindfold tree exhaustion)",
            "cognitive_expectations": [
              "Stretch visualization and calculation to extreme limits blindfolded across labyrinthine trees (often 20–40+ plies with numerous sub-branches), maintaining clarity across sudden structural and endgame transformations (pp. 228–256, pp. 257–281).",
              "Spot computer-caliber quiet resources, multi-purpose prophylactic moves (e.g., 31...Kh7!!), and consecutive major-piece sacrifices (e.g., 24...Re5!!, 25...Rf5!!, 26...Rf3!!) (p. 123, p. 258, pp. 314–316).",
              "Master microscopic move-order nuances and triangulation/zugzwang mechanisms in endgames (pp. 103–112, pp. 138–151)."
            ],
            "typical_calculation_errors": [
              "Implementation / move-order carelessness: spotting the correct tactical concept but executing it in the wrong move order due to getting carried away by the idea (e.g., 17...Bxg3?? instead of 17...Nxe3!, p. 301).",
              "Over-thinking or rejecting the most natural recapture (e.g., 19...Rxc8!) due to missing a deep tactical detail, underestimating dynamic compensation for a pawn, or seeing 'ghosts' due to poor form/self-doubt (pp. 188–189).",
              "Missing a critical moment to force an immediate draw in a slightly worse endgame (e.g., 32...Rb6!), opting instead for a 'logical' status-quo move that causes gradual deterioration (pp. 102–103)."
            ]
          }
        ]
      },
      "unsupported_or_unknown_fields": {
        "explicit_numeric_ply_depth_table_by_level": "unknown (Ramesh does not state a formal rule mapping each Level to a fixed number of plies; he explicitly notes on pp. 10–11, 256, and 320 that even 1400–1800 players can be trained to calculate Level 4/5 deep variations blindfolded with coach guidance.)"
      },
      "proposed_engineering_interpretations": {
        "comp_5_empirical_ply_depth_targets": {
          "description": "Derived from the actual variation lengths of the puzzles/games assigned to each Level in the book for use in Comp 5 calibration:",
          "Level_1_1200_1600": "3 to 7 plies (1.5 to 3.5 moves) for tactical puzzles; up to 10–12 plies for linear, unbranched pawn races or elementary studies.",
          "Level_2_1600_2000": "5 to 11 plies (2.5 to 5.5 moves) with 1–2 primary branches and at least 1 opponent defensive resource.",
          "Level_3_2000_2400": "8 to 16 plies (4 to 8 moves) with 2–4 branches, incorporating intermediate moves, quiet breaks, and non-obvious opponent defenses.",
          "Level_4_2400_2600": "12 to 24 plies (6 to 12 moves) across multiple complex branches, including quiet prophylactic moves inside attacks and phase transitions.",
          "Level_5_2600_plus": "20 to 40+ plies (10 to 20+ moves) across deep, multi-layered trees requiring complete blindfold board retention and exact move-order precision."
        }
      }
    },
    {
      "spec_id": "MECH_04_SOCRATIC_HELPER_QUESTIONS",
      "mechanism_name": "Socratic Helper Divergence Questions",
      "target_components": ["Comp 3"],
      "source_citations": [
        "PDF p. 10 (How to use this book: Helper verification protocol, Points 1, 2, 7, 8)",
        "PDF pp. 85–88 (Chapter 2, Games 34 & 35: 5 student errors & 7-step Coach-Student Socratic protocol)",
        "PDF pp. 89–101 (Chapter 2, Games 36 & 37: Exact coach chat interventions during blindfold group training)",
        "PDF p. 138 & p. 221 (Analytical 'assembly line' vs. avoiding mechanical puzzle solving)",
        "PDF pp. 177–180 (Game 53: Coach interventions for visualization drift and premature idea rejection)",
        "PDF pp. 229–230 (Game 57: Opaque-object move-by-move reveal and self-correction questions)",
        "PDF p. 362 & p. 439 (Verbal repetition protocol for hazy visualization)",
        "PDF p. 489 (Game 144: Helper prompt to calculate skipped critical sidelines)"
      ],
      "source_derived_rules": {
        "core_pedagogical_constraints": [
          "The student must analyze from the initial position without moving pieces on the board (p. 9, p. 87, p. 92).",
          "Never ridicule or pass judgment when a student suggests an illegal move or blunder due to visualization fatigue; praise genuine effort to motivate higher standards (p. 98).",
          "Withhold direct clues or the exact divergence move until the student has attempted to self-correct at least three times, so the student does not become dependent on coach hints (p. 87, Point 3 & Point 6)."
        ],
        "progressive_intervention_stages": [
          {
            "stage": 1,
            "name": "Pre-Feedback Self-Check Mandate",
            "trigger": "Student submits their initial variation/conclusion.",
            "coach_action": "Before evaluating or reacting to the solution, instruct the student to treat their line as a 'preliminary analysis' and check every move—especially opponent replies—for mistakes or sub-par defenses on their own (p. 85–87)."
          },
          {
            "stage": 2,
            "name": "Unassisted Self-Refutation Prompt (Up to 3 Attempts)",
            "trigger": "Student's checked solution still contains an error or misses an interior defensive resource.",
            "coach_action": "Inform the student that the variation does not work, and ask them to find out *why* their solution is incorrect and identify the *exact moment* where they went wrong without telling them the node (p. 10, p. 87)."
          },
          {
            "stage": 3,
            "name": "Interior Divergence Node Pinpointing",
            "trigger": "Student fails to locate the error after 3+ attempts, or is stuck in a deep multi-branch tree.",
            "coach_action": "Point out the exact interior move/node where the mistake occurred (e.g., identifying the specific move that failed) and instruct the student to backtrack to that exact node and find a better alternative for that side (p. 10, p. 87, p. 99)."
          }
        ],
        "targeted_socratic_question_patterns": {
          "combat_aesthetic_over_excitement": [
            {
              "failure_mode": "Student spots a flashy sacrifice, stalemate, or mating idea, gets emotionally carried away, and assumes a sub-par reply for the opponent (p. 85–86, p. 90, p. 96).",
              "coach_question_patterns": [
                "Remind yourself to stay calm and objective: have you checked every move by the opponent in your variation to ensure you didn't choose a sub-par defense just to make your brilliant idea work? (p. 85–86)",
                "Find the defensive resource for the opponent at the end of your line (e.g., after 43.Qh8, how can Black defend?). (p. 90)",
                "Find out why your proposed move is actually losing / refute the move you just played. (p. 90, p. 91, p. 99)"
              ]
            }
          ],
          "combat_mechanical_or_single_track_thinking": [
            {
              "failure_mode": "Student calculates mechanically in a single straight line without pre-identifying candidate branches, or freezes when their only line fails (p. 86, p. 99, p. 221, p. 230).",
              "coach_question_patterns": [
                "When you saw that move, was it forced or the only move? Since it is not forced, backtrack to that exact moment and find another candidate move for that side. (p. 86, p. 99)",
                "Find where White/Black made an earlier mistake in this variation that led to this bad position. (p. 99, p. 100)",
                "In this line, White/Black actually has a win (or a way to be better)—keep looking and find it. (p. 95, p. 97, p. 100)",
                "You found the main line, now go back to move X and calculate this critical alternative sideline to the very end. (p. 489)",
                "Why is the book's move better than the move you chose—is it due to a concrete tactical variation or a logical reason? (p. 229–230)",
                "Why did you miss this resource—was it due to tiredness, lapse in concentration, haste, personal bias against the move, or not understanding the position's demands? (p. 230, p. 231)"
              ]
            }
          ],
          "combat_visualization_haziness_at_interior_nodes": [
            {
              "failure_mode": "Student loses track of piece/pawn locations deep in a line, hallucinates captured pawns, or forgets a piece on the board (p. 90, p. 95, p. 98, p. 99, p. 179).",
              "coach_question_patterns": [
                "Are you able to see the new locations of all the pieces and pawns clearly in your mind at this point? (p. 99, p. 179)",
                "When the position becomes blurry or you forget where the pieces are, start from the initial board position and replay the variation slowly move by move verbally in your mind until you reach this position again. (p. 99, p. 229, p. 362, p. 439)"
              ]
            }
          ]
        }
      },
      "unsupported_or_unknown_fields": {
        "exact_phrase_assembly_line_thinking_as_pejorative": "unknown (Note: In the source text on PDF p. 138, Ramesh uses 'assembly line' positively to describe building a reliable analytical process; for negative/rote calculation, he uses 'too mechanical' on p. 221, 'playing out of inertia' on p. 395, or 'complete trust in obvious moves / impulsiveness' on p. 24.)",
        "automated_nlp_dialogue_tree_weights": "unknown"
      },
      "proposed_engineering_interpretations": {
        "comp_3_socratic_state_machine": {
          "attempt_1_submission": "Trigger Stage 1 Prompt: 'Treat this as your preliminary analysis. Before I verify it, review every opponent reply in your line—did you give your opponent their best defensive resource at each turn?'",
          "attempt_2_and_3_on_divergence": "Trigger Stage 2 Prompt (without revealing the divergence node): 'Your variation has a flaw against best play. Can you refute your own line and pinpoint the exact move where the analysis went wrong?'",
          "attempt_4_or_explicit_stuck_signal": "Trigger Stage 3 Node-Specific Prompt at interior divergence ply K: 'Up to ply K-1 your line holds, but move X at ply K is not forced / misses a resource. Backtrack to ply K: what is the opponent's strongest resource here, or what alternative candidate move can you find?'",
          "visualization_check_trigger": "If the user inputs an illegal move or misses an undefended piece at ply >= 6, trigger the Visualization Reset Prompt: 'Can you see the current squares of all pieces clearly? Replay the moves verbally from the starting diagram up to ply K before choosing your next move.'"
        }
      }
    }
  ]
}
```