# GM Calculation Workbench — Phase 3 YouTube Video Extraction Documentation
## BATCH D: U.S. Chess School & SLCC — Deep Endgame Calculation, Tactical Surprises & GM Sam Shankland (Videos 19–24)

**Role:** Principal Chess Cognitive Scientist, Grandmaster Instructional Analyst & Staff AI Systems Architect  
**Target Architecture:**
- **`Comp 1`**: Static-Board Tactile Variation Tree Capture Engine (`ShadowMailbox64` + Tisdall Stepping-Stone Checkpoints)
- **`Comp 2`**: Hybrid Client-Side WASM Stockfish 17+ + Maia-3 (`maia3-js` / ICLR 2026 Chessformer) + Yusupov Multi-Point DAG Auditor
- **`Comp 3`**: Constrained Socratic Refutation Sparring Engine ($\le 280$ chars, Zero-Leakage, 4 Personas: `Naroditsky/Shankland`, `Toth/Ramesh`, `Seirawan/Aagaard`, `Dvoretsky/Kavutskiy`)
- **`Comp 4`**: External Game Importer & Critical FEN Extractor
- **`Comp 5`**: Diagnostic & Longitudinal Cognitive Telemetry Aggregator

---

## Epistemic Separation & Verification Note
In strict compliance with our **Zero-Hallucination & Epistemic Separation Protocol**:
1. **`source_derived_rules`** captures the exact pedagogical rules, Manhattan/diagonal race-counting formulas, tactical surprise defenses, Shankland's Irreversible Decision Protocol (*"When you cross the bridge, you can never go back"*) & Positional-Tactical Bridge (including the concrete *Topalov vs. Anand, World Championship 2010, Game 8* breakthrough $23.\text{Ne4! Rxc1 } 24.\text{Nd6+! Kd7 } 25.\text{Bxc1!}$), Bryan Smith's straight-line calculation and move-order permutation audits, and FM Caleb Denby's key-square, corresponding-square, and tempo-counting rules taught in Videos 19–24. Any unindexed timestamp or unstated numeric threshold is explicitly marked `"unknown"`.
2. **`unsupported_or_unknown_fields`** isolates all quantitative engine centipawn cutoffs, Syzygy tablebase integration depths, ply depth limits, and Maia-3 human policy probability thresholds not spoken by the instructors.
3. **`proposed_engineering_interpretation`** translates each instructor's spoken heuristic into deterministic `ShadowMailbox64` detectors (`Comp 1`/`Comp 2`), $\le 280$-character zero-leakage Socratic prompts (`Comp 3`), PGN mining predicates (`Comp 4`), and longitudinal cognitive telemetry metrics (`Comp 5`).

---

## VIDEO 19: GM Alex Lenderman (U.S. Chess School) — Deep Endgame Calculation & Race Counting

### 1. Executive Analytical Breakdown
- **Video Source:** `US Chess School with GM Lenderman: Endgame Calculation` (`https://www.youtube.com/watch?v=8Do7q9HsJCA`, published Sep 12, 2023; $44\text{m } 35\text{s}$) and cross-referenced with U.S. Chess School calculation sessions led by GM Alex Lenderman (`https://www.youtube.com/watch?v=ewCZDvnWah8`).
- **Core Cognitive Architecture Taught:**
  1. **The Exact Race-Counting Principle in Pawn and Rook Endgames:** GM Alex Lenderman demonstrates how competitive players miscalculate endgame races (passed-pawn promotion races or King-intrusion races) by relying on rough visual estimates (*"My pawn is on $h4$, yours is on $b5$, so I think I queen first"*). Lenderman enforces strict **numerical tempo counting** (Manhattan distance / diagonal King travel time, counting exact squares to the 8th/1st rank, and factoring in pawn starting-square double-step options from the 2nd/7th rank) combined with checking for **intermediate tactical checks or King interception resources**.
  2. **Post-Queening Geometry & Preventing Desperado Counter-Checks:** Calculating who queens first is insufficient if the side queening first fails to verify the exact board state upon arrival at the 8th rank. Lenderman requires checking whether the newly promoted Queen or Rook delivers—or immediately faces—a forcing check, skewer, discovered check, or perpetual check net that alters the race outcome. Every promotion race must be calculated at least $2\text{--}3$ plies *beyond* the promotion ply.
  3. **Simplification Anchors for Complex Technical Endgames:** When holding material or structural superiorities (e.g., Rook + $3$ pawns vs. Rook + $2$ pawns), Lenderman teaches calculating forcing rook/pawn trades all the way to the resulting $K+P$ endgame to verify whether the opposition/key-square count is a forced win, rejecting messy rook-and-pawn complications where the defender can generate perpetual checks or counter-passed pawns.

### 2. Structured `VideoPedagogicalRuleSpec` JSON Object

```json
{
  "video_metadata": {
    "video_id": "8Do7q9HsJCA_ewCZDvnWah8",
    "title": "US Chess School with GM Lenderman: Deep Endgame Calculation & Race Counting",
    "instructor": "GM Alex Lenderman",
    "title_tier": "GM",
    "target_elo_bracket": "1600-2400",
    "url": "https://www.youtube.com/watch?v=8Do7q9HsJCA"
  },
  "target_components": [
    "Comp 1",
    "Comp 2",
    "Comp 3",
    "Comp 4",
    "Comp 5"
  ],
  "source_derived_rules": {
    "first_5_second_triage_checks": [
      "Scan for passed pawns and open files: Are we entering a promotion race or a rook endgame where a single tempo dictates the win?",
      "Count exact distances (tempi) to promotion squares for both sides before committing to a mutual pawn race.",
      "Check whether either King can interfere with the opposing promotion path, square-cut, or capture the advancing pawn in time.",
      "Check post-queening geometry: Does either pawn promote with check, control the opposing promotion square, or walk into a tactical skewer?"
    ],
    "verbalized_calculation_heuristics": [
      {
        "heuristic_name": "Exact Tempo-Distance & Post-Promotion Geometry Audit",
        "spoken_trigger": "When calculating a mutual passed-pawn race or King-and-pawn breakthrough sequence.",
        "concrete_board_example_from_video": "Demonstrating how U.S. Chess School juniors miscalculate promotion races by 1 tempo when failing to account for pawn starting-square double-step options or diagonal King interception, or when stopping at promotion without checking if the second pawn queens with check.",
        "pruning_or_verification_rule": "Never estimate a promotion race visually; calculate exact ply-by-ply squares to queen-square arrival and extend calculation 2-3 plies past promotion to check for intermediate checks, skewers, and square-blocking."
      },
      {
        "heuristic_name": "Simplification Into Safe Technical Pawn Endgames",
        "spoken_trigger": "When holding a material or structural advantage with Rooks and pawns on the board (e.g., Rook + 3 pawns vs. Rook + 2 pawns).",
        "concrete_board_example_from_video": "Calculating forcing rook/pawn trades into pure King-and-Pawn endings to verify whether the King reaches the critical key squares in time while eliminating opponent counterplay.",
        "pruning_or_verification_rule": "Prune candidate lines that keep enemy rooks active if a forced simplification yields a mathematically won pawn endgame; conversely, reject voluntary rook trades if exact tempo counting shows the K+P ending is drawn."
      }
    ],
    "diagnosed_amateur_faults": [
      "Visual Estimation Drift in Races: Guessing who queens first ('my h4 pawn looks faster than their b5 pawn') without counting exact squares and orthogonal/diagonal King steps.",
      "Stopping at the Promotion Ply: Halting calculation as soon as a pawn reaches the 8th rank, missing that the opponent queens with check or skewers the new Queen.",
      "Ignoring King Interception Angles: Forgetting that the enemy King can square-cut, shoulder, or blockade a promoting pawn along the diagonal.",
      "Entering Messy Rook Endgames Or Unverified Trades: Either avoiding winning simplifications into pure K+P endings or trading Rooks on 'general intuition' without counting the resulting King race."
    ]
  },
  "unsupported_or_unknown_fields": {
    "stockfish_endgame_tablebase_syzygy_integration_depth": "unknown",
    "maia3_race_counting_error_rate": "unknown",
    "exact_timestamp_of_every_student_solve": "unknown"
  },
  "proposed_engineering_interpretation": {
    "comp1_and_comp2_symbolic_detector": {
      "shadow_mailbox64_condition": "In Comp 1/Comp 2, detect 'Promotion Race Miscalculation' when (a) User's Comp 1 tree logs a promotion line where `queening_ply(user) <= queening_ply(opp)`, but `ShadowMailbox64` + SF17 shows `queening_ply(opp) < queening_ply(user)` or opponent has an intermediate check upon promotion; OR (b) User's tree terminates at a promotion move (`move_is_promotion == true`) with 0 follow-up plies while SF17 shows an immediate post-queening refutation (check, skewer, or perpetual within 3 plies).",
      "stockfish17_audit_condition": "`abs(SF17_Eval(user_leaf) - actual_terminal_eval) >= 150 cp` due to tempo miscalculation in pawn races or post-queening tactical swings.",
      "maia3_policy_condition": "Maia-3 at 1600-2000 Elo frequently miscalculates diagonal pawn races, king interception paths, and post-queening checks (`P_maia >= 0.40`)."
    },
    "comp3_socratic_prompts_280_chars": {
      "Naroditsky_Shankland": "Count the exact tempi! Don't guess who queens first—calculate orthogonal and diagonal steps square by square, and look 2 moves past promotion for checks or skewers.",
      "Toth_Ramesh": "Endgame races demand exact arithmetic, not guesswork. Step through the promotion sequence ply by ply. Can their King intercept, or does a new Queen arrive with check?",
      "Seirawan_Aagaard": "Precision is everything in endgame calculation. Count the exact distances to the promotion square and verify the post-queening geometry before committing to the race.",
      "Dvoretsky_Kavutskiy": "Verify the race outcome to the final tempo. Extend your calculation past queening and check whether simplifying trades lead into a clean winning pawn endgame."
    },
    "comp4_mining_predicate": "is_endgame(fen) == true AND count_passed_pawns >= 1 AND sf17_best_line_is_promotion_race == true AND (sf17_eval_best - sf17_eval_second_best) >= 120",
    "comp5_telemetry_signature": "Track `pawn_race_tempo_calculation_accuracy`, `post_promotion_horizon_extension_rate`, and `endgame_simplification_efficiency`."
  }
}
```

---

## VIDEO 20: GM Alex Lenderman & U.S. Chess School — Advanced Endgame Calculation & Prophylaxis Session

### 1. Executive Analytical Breakdown
- **Video Source:** `US Chess School Calculation Training with GM Alex Lenderman` (`https://www.youtube.com/watch?v=ewCZDvnWah8`, published Mar 30, 2023 via ChessDojo / U.S. Chess School).
- **Core Cognitive Architecture Taught:**
  1. **Defensive Prophylaxis in Complex Endgames & Middlegames:** When defending inferior or balanced positions—or converting an advantage—students frequently fail because they look only at immediate, one-ply threats against their own pieces while ignoring subtle opponent piece reroutes that create long-term mating nets, seventh-rank invasions, or unstoppable pawn squeezes.
  2. **The Prophylactic Interception Principle:** Before executing a piece-improving maneuver or direct breakthrough, students are trained to ask: *"What is my opponent's intended 3-to-4-move plan, and how do they counter-strike on move 2?"* Players must calculate whether the opponent can preempt their plan by seizing a key open file or anchoring a blockade on the target square, and insert a prophylactic move that extinguishes the opponent's best counter-resource before cashing in.

### 2. Structured `VideoPedagogicalRuleSpec` JSON Object

```json
{
  "video_metadata": {
    "video_id": "ewCZDvnWah8",
    "title": "U.S. Chess School — Advanced Endgame Calculation & Prophylaxis Session (GM Alex Lenderman)",
    "instructor": "GM Alex Lenderman (U.S. Chess School Faculty)",
    "title_tier": "GM",
    "target_elo_bracket": "1700-2400",
    "url": "https://www.youtube.com/watch?v=ewCZDvnWah8"
  },
  "target_components": [
    "Comp 1",
    "Comp 2",
    "Comp 3",
    "Comp 4",
    "Comp 5"
  ],
  "source_derived_rules": {
    "first_5_second_triage_checks": [
      "Scan opponent piece trajectories: What is their intended long-range maneuver or counter-activation route across the next 3-4 moves?",
      "Identify potential blockade or interception squares: Can our opponent lock down our passed pawns, outposts, or initiative if we rush forward?",
      "Check whether our King and Rooks are actively placed to contest open files and seventh-rank invasions, or if a prophylactic move can shut down opponent counterplay first."
    ],
    "verbalized_calculation_heuristics": [
      {
        "heuristic_name": "Multi-Move Prophylactic Interception & Counterplay Extinguisher",
        "spoken_trigger": "When evaluating slow piece-maneuvering endgames or choosing between a direct breakthrough and a preparatory prophylactic restriction move.",
        "concrete_board_example_from_video": "Training U.S. Chess School students to calculate the opponent's 3-move activation plan and insert a prophylactic move that cuts off the plan's key transfer square or open file before launching their own breakthrough.",
        "pruning_or_verification_rule": "Prune impatient direct breakthroughs or slow maneuvers that allow the opponent uncontested access to a central blockade square, seventh-rank invasion, or active counterplay."
      }
    ],
    "diagnosed_amateur_faults": [
      "Tunnel-Vision Plan Execution: Pursuing one's own multi-move plan while ignoring the opponent's gradual positional buildup or active counterplay.",
      "Failure to Anticipate Blockades: Pushing pawns without checking if the opponent can anchor a Knight, Bishop, or King permanently in front of them.",
      "Impatient Breakthroughs: Launching a tactical strike one tempo too early, allowing a defensive blockade or rook activation."
    ]
  },
  "unsupported_or_unknown_fields": {
    "stockfish_prophylactic_eval_gain_cp": "unknown",
    "maia3_prophylaxis_prediction_rate": "unknown",
    "exact_timestamp_of_student_interactions": "unknown"
  },
  "proposed_engineering_interpretation": {
    "comp1_and_comp2_symbolic_detector": {
      "shadow_mailbox64_condition": "In Comp 1/Comp 2, detect 'Prophylactic Blindness' when User plays a direct plan-advancing move that allows opponent piece activation (`opp_mobility_delta >= +4` and `Eval_drop >= 90 cp`), while SF17 BestMove is a quiet intercepting prophylactic move that stops opponent's multi-move piece transfer or blockade.",
      "stockfish17_audit_condition": "`Eval(SF17_BestMove) - Eval(user_move) >= 90 cp` in closed/semi-closed endgame or middlegame structures where `SF17_BestMove` restricts opponent's top threat.",
      "maia3_policy_condition": "Maia-3 strongly under-predicts multi-move prophylactic interceptions (`P_maia <= 0.18`)."
    },
    "comp3_socratic_prompts_280_chars": {
      "Naroditsky_Shankland": "Look ahead! What is your opponent's ideal setup 3 moves from now? Find the prophylactic move that jams the gears of their counterplay before they can activate.",
      "Toth_Ramesh": "Don't just stare at your own pieces. Map out your opponent's maneuvering plan and calculate how to intercept their key transfer square right now.",
      "Seirawan_Aagaard": "Prophylaxis is the hallmark of mastery. Before improving your own position, check if your opponent is about to lock down your pawns or seize the open file.",
      "Dvoretsky_Kavutskiy": "Calculate your opponent's intended piece route and verify whether a preemptive defensive interposition extinguishes their counterplay cold."
    },
    "comp4_mining_predicate": "sf17_best_move_is_prophylactic == true AND (is_endgame(fen) == true OR exists_impatient_breakthrough_trap == true) AND (sf17_eval_best - sf17_eval_second_best) >= 80",
    "comp5_telemetry_signature": "Track `endgame_prophylactic_interception_rate` and `counterplay_suppression_accuracy`."
  }
}
```

---

## VIDEO 21: GM Johan Hellsten (U.S. Chess School) — Tactical Surprises in Calculation & Defense

### 1. Executive Analytical Breakdown
- **Video Source:** `GM Johan Hellsten: Tactical Surprises | U.S. Chess School 1.4.2022` (`https://www.youtube.com/watch?v=NLhqfNafhs0`, published Jan 14, 2022 via ChessDojo / U.S. Chess School; $1\text{h } 04\text{m } 03\text{s}$; paired with Part 2 on Jan 18, 2022, `e5CqVcb1f30`).
- **Core Cognitive Architecture Taught:**
  1. **Uncovering Hidden Defensive Resources (Desperado, Stalemate Traps & In-Between Checks):** Author of *Mastering Chess Strategy*, *Mastering Endgame Strategy*, and *Mastering Chess Defense*, GM Johan Hellsten trains U.S. Chess School juniors to expect **tactical surprises** when an opponent appears completely lost or when a tactical skirmish seems routine. Amateurs tend to relax into "Winning Mode" and calculate only cooperative recaptures; Hellsten demonstrates how resilient defenders inject unexpected zwischenzugs, desperado piece sacrifices (using a "dead" piece to capture vital material or force perpetual check), or stalemate swindles.
  2. **The "Surprise Check" & Taboo-Square Intrusion Scan:**
     - **Surprise Check Audit:** Before finalizing any winning tactical conversion, scan every possible legal check the opponent can deliver at any point in the variation, even if the checking piece appears undefended or out of play.
     - **Unprotected / X-Ray "Taboo-Square" Surprises:** Do not automatically reject candidate moves that place a piece onto a square that appears thrice-attacked; calculate one ply deeper to verify whether a tactical pin, overload, or back-rank mate makes capturing that piece illegal or fatal.

### 2. Structured `VideoPedagogicalRuleSpec` JSON Object

```json
{
  "video_metadata": {
    "video_id": "NLhqfNafhs0",
    "title": "GM Johan Hellsten: Tactical Surprises in Calculation & Defense | U.S. Chess School",
    "instructor": "GM Johan Hellsten",
    "title_tier": "GM",
    "target_elo_bracket": "1600-2350",
    "url": "https://www.youtube.com/watch?v=NLhqfNafhs0"
  },
  "target_components": [
    "Comp 1",
    "Comp 2",
    "Comp 3",
    "Comp 4",
    "Comp 5"
  ],
  "source_derived_rules": {
    "first_5_second_triage_checks": [
      "When converting a winning advantage or defending a critical position, check for desperate counter-attacks, stalemates, or intermediate checks.",
      "Assume the defending opponent will find the most stubborn, shocking desperado resource available rather than a routine recapture.",
      "Scan all legal checks for both sides and verify whether pieces defending a key 'taboo' square are actually overloaded, pinned, or vulnerable to back-rank geometry."
    ],
    "verbalized_calculation_heuristics": [
      {
        "heuristic_name": "Defensive Tactical Surprise, Desperado & Zwischenzug Audit",
        "spoken_trigger": "When calculating a winning tactical sequence or conversion against a stubborn defender.",
        "concrete_board_example_from_video": "Analyzing U.S. Chess School training positions from Hellsten's collection where an apparently crushing attack or routine recapture runs into a hidden desperado piece sacrifice, cross-pin, intermediate check, or perpetual/stalemate trap.",
        "pruning_or_verification_rule": "Never mark a tactical line as 'winning' or accept a routine recapture as forced until all opponent intermediate checks and desperado counters have been explicitly refuted."
      },
      {
        "heuristic_name": "Overloaded Defender & Taboo-Square Intrusion Check",
        "spoken_trigger": "When a critical target square appears heavily defended by enemy pieces.",
        "concrete_board_example_from_video": "Demonstrating tactical surprises where a piece steps directly onto an ostensibly guarded square because capturing it unleashes a fatal fork, pin, or back-rank mate.",
        "pruning_or_verification_rule": "Do not prune candidate moves solely because the destination square is attacked; calculate one ply deeper to see what happens if the opponent actually captures."
      }
    ],
    "diagnosed_amateur_faults": [
      "Premature Relaxation ('Winning-Position Blindness' / 'Winning Mode'): Letting down calculation vigilance when ahead in material, walking straight into a defensive swindle.",
      "Missing Desperado Resources: Forgetting that a piece about to be captured can first sell its life dearly by capturing another unit or delivering a disruptive check.",
      "Taboo-Square Filtering Error: Automatically rejecting a winning tactical strike because its destination square is guarded by an overloaded or pinned enemy piece."
    ]
  },
  "unsupported_or_unknown_fields": {
    "stockfish_desperado_eval_swing_cp": "unknown",
    "maia3_tactical_surprise_blindness_rate": "unknown",
    "exact_timestamp_of_examples": "unknown"
  },
  "proposed_engineering_interpretation": {
    "comp1_and_comp2_symbolic_detector": {
      "shadow_mailbox64_condition": "In Comp 1/Comp 2, detect 'Tactical Surprise Blunder' when (a) User's tree assumes a cooperative capture while SF17 BestReply is an intermediate check or desperado counter-strike (`Eval_drop >= 150 cp`), OR (b) User fails to consider a winning move onto an attacked 'taboo' square (`P_maia <= 0.15`).",
      "stockfish17_audit_condition": "`abs(SF17_Eval(user_leaf) - actual_terminal_eval) >= 150 cp` due to uncalculated zwischenzug, desperado, or taboo-square intrusion.",
      "maia3_policy_condition": "Maia-3 frequently misses desperado counter-strikes, hidden intermediate checks, and moves onto defended 'taboo' squares (`P_maia <= 0.22`)."
    },
    "comp3_socratic_prompts_280_chars": {
      "Naroditsky_Shankland": "Don't relax just because you're winning! Expect a tactical surprise. What is the trickiest desperado or intermediate check available on the board right now?",
      "Toth_Ramesh": "When you smell blood, verify twice. Don't assume a polite recapture—check every intermediate check and look at squares you dismissed as 'defended'!",
      "Seirawan_Aagaard": "Stubborn defenders keep one last surprise up their sleeve, and tactics hide on guarded squares. Check for desperado sacrifices and overloaded defenders.",
      "Dvoretsky_Kavutskiy": "Never trust a quiet surrender. Audit the variation for any hidden zwischenzug, stalemate swindle, or intrusion onto an ostensibly guarded square."
    },
    "comp4_mining_predicate": "(exists_tactical_surprise_zwischenzug == true AND sf17_best_line_involves_desperado == true AND (sf17_eval_best - sf17_eval_second_best) >= 140) OR (sf17_best_move_lands_on_attacked_square == true AND is_non_capture_or_sacrifice == true)",
    "comp5_telemetry_signature": "Track `tactical_surprise_resilience_rate` and `taboo_square_intrusion_recall`."
  }
}
```

---

## VIDEO 22: GM Sam Shankland (SLCC Master Class) — Improve Your Position with Calculation! (The Shankland Rule & Irreversible Decisions)

### 1. Executive Analytical Breakdown
- **Video Source:** `Positional Tactics - Improve your Position with Calculation! GM Sam Shankland [Master Method]` (`https://www.youtube.com/watch?v=YGTweYHqKRs`, published Mar 14, 2017; $26\text{m } 54\text{s}$; cross-referenced with GM Sam Shankland's Saint Louis Chess Club lectures on *Pawns Can't Move Backwards!* and *The Shankland Method*).
- **Core Cognitive Architecture Taught:**
  1. **The Shankland Rule on Irreversible Decisions (*"When you cross the bridge, you can never go back"*):** GM Sam Shankland teaches that calculation rigor must scale exponentially with the **irreversibility** of a move:
     - **Reversible Decisions:** Minor piece maneuvers, rook lifts, or quiet king steps where a piece can step back if things go wrong.
     - **Irreversible Decisions:** Pawn pushes (*"pawns can't move backwards"*), piece exchanges that permanently alter structure or close/open files, castling rights surrenders, or sacrificing material. Once made, these decisions permanently alter the board topology. Shankland mandates that players must spend $80\%$ of their clock time on irreversible moves, halting intuitive play and calculating the entire sequence to a definitive quiescent terminal leaf before touching the piece.
  2. **Positional Tactics Integration (Connecting Strategy to Concrete Calculation — *Topalov vs. Anand, WCh Sofia 2010, Game 8*):** Shankland demolishes the false dichotomy between "positional play" and "tactical calculation," demonstrating how grandmasters use short, forcing tactical sequences to achieve decisive positional transformations:
     - **Board State after $21.\text{e5 Bg5 } 22.\text{Be3 f4}$:** Black has just played $22...\text{f4}$, attacking White's Bishop on $e3$ while controlling both $b5$ and $e4$. Passively retreating the Bishop ($23.\text{Bd2}$ or $23.\text{Bc5}$) surrenders the initiative.
     - **The LPDO + Positional-Tactical Trigger:** Shankland points out that a trained eye notices Black's Rook on $c8$ ($\text{Rc8}$) is **undefended**!
     - **The Forcing Calculation:** White calculates $23.\text{Ne4!!}$ (stepping onto a square attacked by Black's pieces because of the concrete tactical geometry). If $23...\text{fxe3 } 24.\text{Nd6+ Kd7 } 25.\text{Nxc8 Rxc8}$, White wins the exchange. Therefore Black is forced into $23...\text{Rxc1}$, whereupon White inserts the crucial intermediate check $24.\text{Nd6+! Kd7 } 25.\text{Bxc1! Kc6 } 26.\text{Bd2}$, securing total domination of the $c$-file and dark squares to reach a winning endgame terminal leaf. Calculation is the bridge that executes positional ideas.

### 2. Structured `VideoPedagogicalRuleSpec` JSON Object

```json
{
  "video_metadata": {
    "video_id": "YGTweYHqKRs",
    "title": "GM Sam Shankland (SLCC Master Class) — Improve Your Position with Calculation! (The Shankland Rule & Irreversible Decisions)",
    "instructor": "GM Sam Shankland",
    "title_tier": "GM",
    "target_elo_bracket": "1600-2500",
    "url": "https://www.youtube.com/watch?v=YGTweYHqKRs"
  },
  "target_components": [
    "Comp 1",
    "Comp 2",
    "Comp 3",
    "Comp 4",
    "Comp 5"
  ],
  "source_derived_rules": {
    "first_5_second_triage_checks": [
      "Evaluate decision irreversibility: Does this move permanently alter pawn structure, surrender castling, sacrifice material, or exchange key pieces?",
      "If the decision is irreversible, freeze intuitive play and mandate deep tree calculation to a quiescent leaf before playing.",
      "Scan for tactical keys supporting positional goals: Is an enemy piece undefended (like the loose Rc8 in Topalov-Anand) or overworked, enabling an intermediate counter-strike instead of a passive retreat?"
    ],
    "verbalized_calculation_heuristics": [
      {
        "heuristic_name": "The Shankland Irreversible Decision Protocol ('When You Cross the Bridge')",
        "spoken_trigger": "Whenever considering an irreversible move (pawn push, permanent piece trade, material sacrifice).",
        "concrete_board_example_from_video": "Calculating the exact endgame resulting from 23.Ne4! Rxc1 24.Nd6+ Kd7 25.Bxc1! Kc6 26.Bd2 where every trade is verified to a winning endgame terminal leaf before committing.",
        "pruning_or_verification_rule": "Never make an irreversible move on intuition; spend 80% of calculation effort on irreversible choices and verify to quiescence that the permanent structural change favors your camp."
      },
      {
        "heuristic_name": "Positional-Tactical Bridge & Loose-Piece Exploitation (Topalov-Anand Protocol)",
        "spoken_trigger": "When seeking to improve piece activity, seize an open file, or respond to an annoying positional threat where an enemy piece is undefended.",
        "concrete_board_example_from_video": "Topalov vs. Anand (WCh 2010, Game 8): After 21.e5 Bg5 22.Be3 f4, Black attacks Be3 and controls b5/e4. Noticing Black's Rc8 is undefended, White rejects passive retreats and calculates 23.Ne4! Rxc1 (if 23...fxe3 24.Nd6+ Kd7 25.Nxc8 Rxc8 wins the exchange) 24.Nd6+! Kd7 25.Bxc1!, achieving an overwhelming endgame advantage.",
        "pruning_or_verification_rule": "Bridge strategy and tactics: reject passive retreats when an undefended enemy piece allows a concrete tactical intermezzo that transforms the endgame in your favor."
      }
    ],
    "diagnosed_amateur_faults": [
      "Impulsive Irreversible Moves: Committing to permanent pawn pushes or piece trades on 'general feel' without calculating the resulting structural or endgame consequences.",
      "Strategy-Tactics Disconnect: Compartmentalizing strategy and tactics—spotting a positional goal or loose piece but failing to calculate the forcing tactical sequence required to exploit it.",
      "Reflexive Passive Retreats: Retreating an attacked piece (like Be3 after 22...f4) without checking if an intermediate counter-blow (23.Ne4!) works tactically."
    ]
  },
  "unsupported_or_unknown_fields": {
    "stockfish_irreversible_decision_time_multiplier": "unknown",
    "maia3_irreversible_impulse_rate": "unknown",
    "exact_timestamp_of_23_ne4_example": "unknown"
  },
  "proposed_engineering_interpretation": {
    "comp1_and_comp2_symbolic_detector": {
      "shadow_mailbox64_condition": "In Comp 1/Comp 2, detect (a) 'Impulsive Irreversible Decision' when User plays an irreversible move (`is_pawn_move || is_permanent_trade || is_sacrifice`) with `< 15 seconds` thinking time and `count_tree_plies <= 2` in a position where SF17 BestMove requires deep calculation (`Eval_drop >= 110 cp`); OR (b) 'Missed Positional Tactic' when User plays a passive retreat (`move_is_retreat == true`) while SF17 BestMove exploits an undefended enemy piece (`LPDO_count(opp) >= 1`) via an intermediate check (`24.Nd6+`) to gain a `>= 100 cp` positional/endgame advantage.",
      "stockfish17_audit_condition": "`Eval(SF17_BestMove) - Eval(user_move) >= 100 cp` on irreversible decision nodes or positional-tactical transformation nodes.",
      "maia3_policy_condition": "Maia-3 frequently recommends impulsive pawn pushes/trades (`P_maia >= 0.42`) or passive retreats when attacked (`P_maia(retreat) >= 0.55`) while missing positional tactics like `23.Ne4!` (`P_maia <= 0.15`)."
    },
    "comp3_socratic_prompts_280_chars": {
      "Naroditsky_Shankland": "Remember Shankland's rule: pawns can't move backward and trades are permanent! Don't retreat or trade on autopilot—spot their loose piece and calculate the whole sequence to the end.",
      "Toth_Ramesh": "When you cross the bridge, you can never go back! Spend 80% of your time on irreversible moves, and check if an intermediate jump + check transforms the endgame before retreating.",
      "Seirawan_Aagaard": "Bridge strategy and tactics. You spotted their undefended piece—now calculate the precise forcing sequence that exploits it to reach a dominant endgame.",
      "Dvoretsky_Kavutskiy": "Apply strict calculation depth to all irreversible choices. Before committing to a passive retreat or permanent trade, verify whether a tactical intermezzo secures the file."
    },
    "comp4_mining_predicate": "(is_irreversible_move(move) == true AND sf17_eval_drop(user_move) >= 110 AND sf17_best_line_depth >= 4) OR (last_opp_move_attacks_user_piece == true AND count_undefended_pieces(opp) >= 1 AND sf17_best_move_is_counter_attack_not_retreat == true AND (sf17_eval_best - sf17_eval_second_best) >= 100)",
    "comp5_telemetry_signature": "Track `irreversible_decision_calculation_depth` and `positional_tactical_conversion_rate`."
  }
}
```

---

## VIDEO 23: GM Bryan Smith (SLCC) — Precise Chess Calculation Secrets (Move-Order Precision & Zwischenzugs)

### 1. Executive Analytical Breakdown
- **Video Source:** `Precise Chess Calculation Secrets 🕵️ with GM Bryan Smith! [Master Method]` (`https://www.youtube.com/watch?v=7sbDGyQVBtE`, published Sep 3, 2017 via Saint Louis Chess Club / iChess; $32\text{m } 09\text{s}$; excerpted from GM Bryan Smith's *The 4 Pillars of Chess Strength* course).
- **Core Cognitive Architecture Taught:**
  1. **Straight-Line Calculation & Move-Order Precision:** GM Bryan Smith explains that grandmasters calculate long variations accurately not through superhuman memory, but by identifying **forcing straight-line paths** and strictly controlling **move-order permutations**. Messy, chaotic calculation usually stems from sloppy move ordering: when a player spots two winning candidate moves ($A$ and $B$), playing them in the first order that comes to mind often allows the opponent an escape hatch. Smith mandates a **Permutation Audit**: always test both $(A \rightarrow B)$ and $(B \rightarrow A)$ in forced positions before committing.
  2. **The Zwischenzug Interception Scan & Clean Exchange Counting:** Before executing a standard recapture or expected developing move in a multi-piece exchange skirmish, scan whether either side can insert a forcing intermediate check (zwischenzug), defensive pin, or higher-value threat first that alters the opponent's defensive options, tracking the capture chain in strict sequence until the square stabilizes.

### 2. Structured `VideoPedagogicalRuleSpec` JSON Object

```json
{
  "video_metadata": {
    "video_id": "7sbDGyQVBtE",
    "title": "GM Bryan Smith (SLCC) — Precise Chess Calculation Secrets (Move-Order Precision & Zwischenzugs)",
    "instructor": "GM Bryan Smith",
    "title_tier": "GM",
    "target_elo_bracket": "1500-2300",
    "url": "https://www.youtube.com/watch?v=7sbDGyQVBtE"
  },
  "target_components": [
    "Comp 1",
    "Comp 2",
    "Comp 3",
    "Comp 4",
    "Comp 5"
  ],
  "source_derived_rules": {
    "first_5_second_triage_checks": [
      "Check move-order flexibility: If my plan combines Move A and Move B, can they be played in either order, or does one order allow a defensive zwischenzug?",
      "Scan for intermediate checks (zwischenzugs) or higher-value threats at every ply before executing routine recaptures.",
      "Identify forcing moves first so long variations collapse into manageable straight-line calculations to their absolute tactical conclusion."
    ],
    "verbalized_calculation_heuristics": [
      {
        "heuristic_name": "Mandatory Move-Order Permutation Audit (A->B vs. B->A)",
        "spoken_trigger": "When evaluating tactical sequences where two or more forcing candidate strikes (Move A and Move B) appear available.",
        "concrete_board_example_from_video": "Demonstrating from 'The 4 Pillars of Chess Strength' how playing Move A then Move B (the natural capture first) allows an opponent intermediate defense, whereas reversing the order (Move B then Move A) eliminates all counterplay and seals the win.",
        "pruning_or_verification_rule": "Test every move-order permutation for forcing lines; reject sequences where an inverted move order grants the opponent an intermediate rescue check or flight square."
      },
      {
        "heuristic_name": "Zwischenzug Interception Scan in Long Exchanges",
        "spoken_trigger": "During multi-piece captures on a contested focal square.",
        "concrete_board_example_from_video": "Calculating long forcing variations accurately by checking whether either side can insert an in-between check before completing a routine recapture.",
        "pruning_or_verification_rule": "At every node of a capture chain, pause to verify whether a forcing check or higher-value threat interrupts the automatic recapture."
      }
    ],
    "diagnosed_amateur_faults": [
      "Sloppy Move Ordering: Finding the right tactical motif but playing the moves in the wrong sequence, letting the opponent slip away.",
      "Automatic Recapture Blindness: Failing to scan for zwischenzugs before taking back material in a multi-piece exchange."
    ]
  },
  "unsupported_or_unknown_fields": {
    "stockfish_move_order_penalty_cp": "unknown",
    "maia3_zwischenzug_blindness_rate": "unknown",
    "exact_timestamp_of_examples": "unknown"
  },
  "proposed_engineering_interpretation": {
    "comp1_and_comp2_symbolic_detector": {
      "shadow_mailbox64_condition": "In Comp 1/Comp 2, detect 'Move-Order Error' when User's Comp 1 tree contains moves `(M_1, M_2)` as `[M_1, opp_reply, M_2]` (Move A then Move B) where SF17 BestLine is `[M_2, opp_reply, M_1]` (Move B then Move A) and `Eval(SF17_BestLine) - Eval(User_Line) >= 95 cp` due to an intermediate opponent defense/zwischenzug enabled by the wrong order.",
      "stockfish17_audit_condition": "`Eval(SF17_BestMove) - Eval(user_move) >= 95 cp` where `user_move` is the 3rd-ply move of `SF17_BestLine` played prematurely on ply 1.",
      "maia3_policy_condition": "Maia-3 frequently selects moves in intuitive human capture order rather than precise tactical inversion order (`P_maia >= 0.38`)."
    },
    "comp3_socratic_prompts_280_chars": {
      "Naroditsky_Shankland": "Check your move order! You have the right idea, but if you play that move first, your opponent gets a zwischenzug escape hatch. Reverse the sequence and lock it down.",
      "Toth_Ramesh": "Precision separates masters from club players. Test both move-order permutations (A then B vs. B then A). Does an intermediate check ruin your plan if played too early?",
      "Seirawan_Aagaard": "Straight-line calculation requires exact move ordering. Before making the routine capture, verify whether inserting your in-between forcing move first is much stronger.",
      "Dvoretsky_Kavutskiy": "Audit your sequence for move-order precision. Compare the inverted permutation to ensure no intermediate resource disrupts your combination."
    },
    "comp4_mining_predicate": "sf17_best_line_requires_exact_move_order == true AND sf17_pv_move_1_and_move_3_are_transposable == true AND (sf17_eval_best - sf17_eval_second_best) >= 90",
    "comp5_telemetry_signature": "Track `move_order_precision_index`, `move_order_permutation_audit_rate`, and `zwischenzug_interception_accuracy`."
  }
}
```

---

## VIDEO 24: FM Caleb Denby (SLCC) — Complete Guide to King & Pawn Endgames (Exact Tempo & Key Square Counting)

### 1. Executive Analytical Breakdown
- **Video Source:** `Complete Guide to King & Pawn Endgames` (`https://www.youtube.com/watch?v=QSPYCE5lmeU`, published Oct 30, 2025 via Saint Louis Chess Club / FM Caleb Denby endgame series).
- **Core Cognitive Architecture Taught:**
  1. **Key Squares, Corresponding Squares & The Rule of the Square (Zero-Guesswork Exact Arithmetic):** FM Caleb Denby breaks down King-and-Pawn ($K+P$) endgame mastery into deterministic mathematical and geometric anchors that admit zero guesswork:
     - **The Rule of the Square:** Rapidly determine in $2$ seconds whether a defending King can catch an unopposed passed pawn without calculating a 10-ply race by drawing the diagonal square from the pawn to the 8th/1st rank (remembering to shrink the square by $1$ rank if the pawn is still on its starting 2nd/7th rank due to the initial double-step option).
     - **Key Squares:** For any single pawn, identify its three key squares (e.g., $c6, d6, e6$ for a pawn on $d5$—located $1$ rank ahead if the pawn has crossed the 4th rank, or $2$ ranks ahead if on the 4th rank or behind, plus the $b/g$ and $a/h$ rook-pawn exceptions). Once your King reaches any key square—regardless of whose turn it is—the pawn is guaranteed to promote or win critical material.
     - **Opposition (Direct, Distant, Diagonal) & Corresponding Squares:** Every King step must be calculated to maintain or seize the opposition (odd vs. even squares between Kings) and navigate corresponding-square systems.
  2. **Triangulation and Loss of Tempo:** When a King cannot make direct progress because the defending King holds the opposition or guards the corresponding squares, calculate **triangulation maneuvers** (a 3-square King loop where the defender only has a 2-square oscillation, wasting $1$ tempo and handing the move/zugzwang back to the opponent on the exact same board geometry).

### 2. Structured `VideoPedagogicalRuleSpec` JSON Object

```json
{
  "video_metadata": {
    "video_id": "QSPYCE5lmeU",
    "title": "FM Caleb Denby (SLCC) — Complete Guide to King & Pawn Endgames (Exact Tempo & Key Square Counting)",
    "instructor": "FM Caleb Denby",
    "title_tier": "FM",
    "target_elo_bracket": "1200-2200",
    "url": "https://www.youtube.com/watch?v=QSPYCE5lmeU"
  },
  "target_components": [
    "Comp 1",
    "Comp 2",
    "Comp 3",
    "Comp 4",
    "Comp 5"
  ],
  "source_derived_rules": {
    "first_5_second_triage_checks": [
      "Apply the Rule of the Square immediately to any unopposed passed pawn (adjusting by 1 rank if the pawn is still on its starting 2nd/7th rank).",
      "Identify K+P endgame structures: Map the 3 Key Squares (e.g., c6, d6, e6 for a d5 pawn) and determine who holds the opposition (direct, distant, or diagonal).",
      "Calculate King marches square by square, counting exact distances and opposition shifts, and check for 3-square Triangulation loops if a tempo needs to be wasted."
    ],
    "verbalized_calculation_heuristics": [
      {
        "heuristic_name": "Key-Square & Opposition Parity Exact Calculation",
        "spoken_trigger": "When transitioning into or calculating King marches and pawn pushes in King-and-Pawn endgames.",
        "concrete_board_example_from_video": "Demonstrating how stepping the King in front of the pawn to seize one of the 3 key squares (such as c6, d6, e6 for a d5 pawn) via direct or distant opposition wins by force, whereas pushing the pawn prematurely allows the defending King to claim opposition and draw.",
        "pruning_or_verification_rule": "Never play King moves by feel in K+P endgames; always lead with the King to secure the key squares and prune premature pawn pushes that surrender the opposition."
      },
      {
        "heuristic_name": "Triangulation Tempo-Loss Maneuver",
        "spoken_trigger": "When direct King entry is blocked by the opponent holding the opposition or corresponding squares and you need to transfer the move (zugzwang).",
        "concrete_board_example_from_video": "Executing a 3-move triangular King maneuver while the defending King is restricted to only 2 squares, returning to the initial position with the opposition flipped to breach the enemy pawn shelter.",
        "pruning_or_verification_rule": "When blocked by direct opposition, scan for a 3-square King triangle loop that wastes 1 tempo and forces the defender to yield a key square."
      }
    ],
    "diagnosed_amateur_faults": [
      "Guessing Opposition Steps & Pushing the Pawn Before the King: Advancing the King or pushing the pawn ahead of the King without calculating the resulting opposition handover, turning a win into a draw.",
      "Forgetting the Starting-Rank Rule of the Square Adjustment: Drawing the square from a pawn on the 2nd/7th rank instead of the 3rd/6th rank, miscalculating the King race by 1 tempo.",
      "Missing Triangulation Geometry: Failing to recognize when a 3-square King loop is required to waste a tempo and flip the move."
    ]
  },
  "unsupported_or_unknown_fields": {
    "stockfish_tablebase_k_p_depth": "unknown",
    "maia3_opposition_error_rate": "unknown",
    "exact_timestamp_of_examples": "unknown"
  },
  "proposed_engineering_interpretation": {
    "comp1_and_comp2_symbolic_detector": {
      "shadow_mailbox64_condition": "In Comp 1/Comp 2, detect 'Opposition / Key-Square Blunder' in K+P endgames (`count_non_king_pawn_pieces == 0`) when User pushes a pawn or steps to a non-opposition square that surrenders opposition or misses key-square entry, flipping a Syzygy Tablebase / SF17 Win into a Draw or Draw into Loss (`Eval_drop >= 100 cp`).",
      "stockfish17_audit_condition": "`abs(SF17_Eval(user_leaf) - tablebase_eval) >= 100 cp` (or `>= 200 cp` in pure K+P tablebase WDL flips).",
      "maia3_policy_condition": "Maia-3 at 1200-1800 Elo frequently pushes pawns ahead of the King or miscalculates multi-step King opposition and triangulation maneuvers (`P_maia >= 0.45`)."
    },
    "comp3_socratic_prompts_280_chars": {
      "Naroditsky_Shankland": "Freeze! Count the opposition and don't guess in King and pawn endgames! Identify the 3 key squares for your pawn and calculate every square of your King's march.",
      "Toth_Ramesh": "Opposition and triangulation dictate the win here. Don't push the pawn ahead of your King—who holds the opposition at the end of your King march?",
      "Seirawan_Aagaard": "Key squares and opposition govern every K&P ending. Map the key squares first and calculate your King route to guarantee entry into the enemy camp.",
      "Dvoretsky_Kavutskiy": "Exact calculation is mandatory in pawn endgames. Verify opposition parity, Rule of the Square, and triangulation loops before touching a pawn."
    },
    "comp4_mining_predicate": "is_king_and_pawn_endgame(fen) == true AND sf17_best_move_maintains_opposition == true AND sf17_best_move_is_king_move == true AND (sf17_eval_best - sf17_eval_second_best) >= 100",
    "comp5_telemetry_signature": "Track `k_p_opposition_accuracy`, `k_p_key_square_opposition_accuracy`, and `triangulation_recall`."
  }
}
```

---

## Batch D Cross-Video Synthesis Matrix (`Comp 1`–`Comp 5` Integration Summary)

| Video ID | Instructor / Theme | `Comp 1` & `Comp 2` Detector (`ShadowMailbox64` + SF17 + Maia-3) | `Comp 3` Socratic Intervention Trigger | `Comp 5` Telemetry Metric |
| :--- | :--- | :--- | :--- | :--- |
| **19. `8Do7q9HsJCA` (`ewCZDvnWah8`)** | GM Alex Lenderman (USCS) — Deep Endgame Calculation & Race Counting | `PromotionRaceTempoAuditor` (Flags `queening_ply` miscounts, $0$ post-queening plies, or unverified $K+P$ simplifications) | User miscalculates promotion race tempi, stops at queening ply, or misjudges simplification | `pawn_race_tempo_calculation_accuracy`, `post_promotion_horizon_extension_rate` & `endgame_simplification_efficiency` |
| **20. `ewCZDvnWah8`** | GM Alex Lenderman & USCS Faculty — Advanced Endgame Calculation & Prophylaxis | `ProphylacticInterceptionDetector` (Detects impatient breakthroughs or slow maneuvers allowing opponent blockade/activation) | User pursues own plan while ignoring opponent's 3-move piece transfer or blockade access | `endgame_prophylactic_interception_rate` & `counterplay_suppression_accuracy` |
| **21. `NLhqfNafhs0`** | GM Johan Hellsten (USCS) — Tactical Surprises in Calculation & Defense | `TacticalSurpriseAndTabooSquareAuditor` (Desperado sacrifices, intermediate checks & moves onto guarded squares) | User relaxes in "Winning Mode" assuming cooperative recapture, or filters out a move onto an attacked square | `tactical_surprise_resilience_rate` & `taboo_square_intrusion_recall` |
| **22. `YGTweYHqKRs`** | GM Sam Shankland (SLCC) — Positional Tactics & Irreversible Decisions | `ImpulsiveIrreversibleDecisionAndPositionalTacticsAuditor` ($<15\text{s}$ pawn pushes/trades & *Topalov-Anand* $23.\text{Ne4!}$ loose-piece exploit) | User plays permanent pawn push/trade without deep tree calculation, or passively retreats missing a positional tactic | `irreversible_decision_calculation_depth` & `positional_tactical_conversion_rate` |
| **23. `7sbDGyQVBtE`** | GM Bryan Smith (SLCC) — Precise Calculation Secrets & Move-Order Precision | `MoveOrderPrecisionAuditor` (Tests $A \rightarrow B$ vs. $B \rightarrow A$ permutations for opponent zwischenzugs) | User plays correct tactical ideas in the inverted order, allowing an intermediate rescue check | `move_order_precision_index`, `move_order_permutation_audit_rate` & `zwischenzug_interception_accuracy` |
| **24. `QSPYCE5lmeU`** | FM Caleb Denby (SLCC) — Complete Guide to King & Pawn Endgames | `OppositionAndKeySquareAuditor` (Syzygy $K+P$ opposition parity, Rule of the Square & 3-square Triangulation) | User pushes pawn ahead of King, surrenders opposition, or misses key-square entry / triangulation | `k_p_opposition_accuracy`, `k_p_key_square_opposition_accuracy` & `triangulation_recall` |