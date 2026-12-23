### 1. Critique of Kotov & Exploratory Browsing Pass (`Comp 1` & `Comp 2`)

#### Source-Derived Cognitive & Pedagogical Rules

* **Rejection of Rigid Arboreal Calculation:** Human grandmasters do not think like formal trees, and attempting to calculate like a machine is unnatural and inefficient during practical over-the-board play. Kotov's strict *Tree of Analysis*—listing all candidate moves at every turn and traversing each branch once without revisiting—is primarily suited for training, post-game dissection, or soluble tactical puzzles rather than real-time competition with a ticking clock.


* **The Single-Line Exploratory Pass (Variation Processing):** A player's natural and most efficient initial reflex is to examine a single principal variation first—either the move that appeals most intuitively, the most direct forcing line (such as checks or captures), or the move that best fits the strategic demands of the position. Listing candidate moves is never the primary initial task.


* **Continuous Verbal & Abstract Synthesis:** As the player calculates concrete lines, they must maintain an "internal monologue" that translates concrete tactical findings into verbal, abstract positional themes, key squares, and piece trajectories.


* **Abstract Pruning of Weak Branches:** When facing an opponent's branching replies (such as multiple king retreats), the player conducts a brief internal dialogue ("philosophical chat") to sort and eliminate strategically absurd replies using general principles (e.g., seeing that any move to an open file invites converging checks) rather than calculating every subvariation to a concrete terminal mate.


* **Cross-Branch Motif Transfer & Non-Linear Retracing:** Concrete calculation is naturally iterative and non-linear; players dart back and forth, plunge down a tempting branch, hit a refutation, and peel back to rework the line. Even when an initial variation fails, the concrete motifs discovered inside it (such as a specific defensive resource, a vulnerable square complex, or a latent rook invasion) are verbally extracted and used to construct new candidate moves in subsequent passes. Consequently, a second pass covers more variations using shorter concrete lines.


* **Conditional Triggers for Formal Candidate Enumeration:** A player should pause, lean back, and compile a comprehensive list of candidate moves only at four specific junctures:


1. When the initial intuitive principal variation proves unsatisfactory or fails to achieve the desired goal.


2. When calculation naturally stalls at an impasse (which can also be cleared by asking prophylactic questions about the opponent's next threat).


3. When confronting a natural branching point containing a wealth of seemingly equivalent alternatives.


4. During a brief final inventory before executing a chosen move, used either to check for overlooked blunders or to apply Lasker's maximalism (seeking an even more decisive blow when nearing victory) without plunging into deep re-calculation that erodes self-confidence.




* **Asymmetric Branch Ordering (Attacking vs. Defending):**
* *Attacking / Sacrificing:* Examine potentially weaker or less natural defensive replies first. If the attacker struggles to break down inferior defences, the entire sacrifice is suspect and can be reassessed early. Furthermore, refuting weaker defences harvests vital tactical motifs that guide the player through the toughest defence last.


* *Defending:* Examine the most critical, dangerous threats and toughest lines first, because the defender's task is survival and there is no value in refuting suspect lines except as a last resort.




* **Pragmatic Early Execution (Risk-Free Floor):** In an attacking line where the initial moves guarantee a risk-free floor (such as a perpetual check) and the opponent faces the earliest branching decisions, the pragmatic player executes the initial forcing moves immediately on the board rather than calculating the entire tree from the root. This puts the opponent under clock pressure and brings the critical branching position closer on the physical board. (Conversely, when defending against a sacrifice without a safe floor, the entire line must be verified from the start position before moving.)


* **Pathological Looping ("Elmer Fudd" Syndrome):** A critical failure mode of non-linear calculation occurs when a player becomes emotionally obsessed with making a tempting sacrifice work ("dizziness due to success"), repeatedly recalculating the same refuted tactical branch instead of stepping back calmly to compile fresh positional candidates.



---

#### Proposed Engineering Interpretations (`Comp 1` & `Comp 2` Mapping)

* **Source vs. Engineering Boundary:** Tisdall's text provides qualitative cognitive rules and workflow sequences, whereas architectural identifiers (`Comp 1`, `Comp 2`, `PedagogicalRuleSpec`) and numerical scoring weights are **not** in the source and are marked as `"unknown"` in source-bound fields below.


* **`Comp 1` (Tree Construction & Non-Linear Scoring Engine):**
* *Permit Single-Line Exploratory Probes:* Do not penalize a user in `Comp 1` for exploring a single forcing principal variation (e.g., checks/captures) at Plies 1–4 before enumerating root or early-ply sibling candidates.


* *Reward Motif-Driven Backtracking:* When a user explores a branch that fails to an opponent refutation (e.g., `4 Bh6 Qc7 5 Rd7? Qxd7!` or `23...Qxd5 24 Qxg6+ Kf8 25 Rh8+!`), `Comp 1` should score subsequent backtracking positively **if** the user uses the refutation's target squares/motifs to select the next candidate (e.g., generating `6 Ba5!!` to block `...Qc7` or `23...Rg8!` to cover `h8/g6/h6`).


* *Penalize Unproductive Recalculation Loops:* Differentiate productive motif-extraction backtracking from "Elmer Fudd" looping—repeatedly re-visiting the exact same refuted sacrificial branch without adding new candidate moves or defensive resources.


* *Context-Sensitive Branch Ordering Score:* In attacking/sacrificial puzzles, award full or bonus ordering credit when the user prunes/verifies inferior opponent defences before tackling the main-line defence. In defensive puzzles, require the user to evaluate the opponent's most critical threat first.




* **`Comp 2` (Verbal/Abstract Synthesis & Candidate Trigger Coach):**
* *Require Verbal Tagging After Concrete Probes:* Prompt the user to articulate abstract takeaways (key squares, piece roles, defensive bottlenecks) after calculating a concrete line.


* *Enforce Impasse Candidate Expansion:* Trigger a mandatory "Lean Back & List Candidates" prompt (or prophylactic "What is the opponent's threat?" prompt) only when the user's primary line stalls or is refuted, rather than at Ply 0.





---

#### `PedagogicalRuleSpec` JSON Objects (Part 1)

```json
[
  {
    "rule_id": "TISDALL_CH1_001_EXPLORATORY_SINGLE_LINE_PASS",
    "source_citation": "[cite: 14, 15, 27, 28, 33, 34]",
    "target_components": ["Comp 1", "Comp 2"],
    "source_derived_specification": {
      "concept_name": "Variation Processing: Single Critical Line First",
      "cognitive_rule": "Initiate calculation by following a single instinctive or forcing principal variation rather than compiling an upfront Kotovian candidate list.",
      "branch_handling_rule": "Deal with sub-branches only when unavoidable to navigate the chief variation; defer wide candidate scans until the primary line stalls, fails, or hits a dense branching node.",
      "prophylactic_fallback": "If concrete candidate trials fail at an impasse, ask what the opponent's next move/threat is to uncover non-obvious candidates.",
      "explicit_numeric_thresholds": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_1_scoring_rule": "Suppress Kotov-style root-candidate-completeness penalties during the initial exploratory pass. Grant positive traversal credit for depth-first forcing probes that terminate at a tactical refutation or positional evaluation.",
      "comp_2_coaching_trigger": "When the initial depth-first probe evaluates as unsatisfactory or stalls, trigger a 'Pause & Expand Candidate List' or 'Identify Opponent Threat' intervention.",
      "suggested_parameters": {
        "initial_pass_candidate_list_required": false,
        "impasse_candidate_list_required": true,
        "numeric_weights": "unknown"
      }
    }
  },
  {
    "rule_id": "TISDALL_CH1_002_NON_LINEAR_MOTIF_EXTRACTION",
    "source_citation": "[cite: 11, 16, 17, 18, 19, 20, 23, 24, 30, 31, 34]",
    "target_components": ["Comp 1", "Comp 2"],
    "source_derived_specification": {
      "concept_name": "Abstract Synthesis & Cross-Branch Motif Transfer",
      "cognitive_rule": "Continuously translate concrete variation outcomes into verbal/abstract positional themes and critical squares; use motifs discovered in failed or secondary branches to generate candidate moves in the main line.",
      "failure_mode": "Obsessive recalculation of a refuted sacrificial line ('Elmer Fudd' / 'Dizziness due to success') without stepping back to generate fresh candidates.",
      "explicit_numeric_thresholds": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_1_scoring_rule": "Score non-linear tree building positively when a retracted branch shares a tactical motif (e.g., critical square, blocking square, piece invasion vector) with the newly spawned sibling branch. Apply a penalty only when the user re-traverses an identical refuted branch without introducing a new candidate.",
      "comp_2_coaching_trigger": "At the leaf of a refuted variation, prompt the user to tag the refuting motif/squares verbally before backtracking to the parent node.",
      "suggested_parameters": {
        "allow_revisiting_nodes_with_new_motifs": true,
        "penalize_identical_refuted_retraversal": true,
        "numeric_weights": "unknown"
      }
    }
  },
  {
    "rule_id": "TISDALL_CH1_003_ASYMMETRIC_BRANCH_ORDERING",
    "source_citation": "[cite: 15, 16, 18, 20, 21, 22, 25]",
    "target_components": ["Comp 1"],
    "source_derived_specification": {
      "concept_name": "Attacking vs. Defending Variation Priority & Risk-Free Execution",
      "attacking_rule": "When attacking or sacrificing, eliminate weaker/unnatural defences first (using brief abstract assessment or short lines) to validate the sacrifice and harvest tactical motifs before tackling the toughest defence.",
      "defending_rule": "When defending, calculate the opponent's most dangerous and critical threat first from the root position; ignore suspect alternatives unless the main defence fails.",
      "pragmatic_execution_rule": "If an attacking sequence guarantees a risk-free outcome (e.g., perpetual check) and forces the opponent to make early branching decisions, execute the initial moves immediately on the board to calculate deeper on the opponent's time.",
      "explicit_numeric_thresholds": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_1_scoring_rule": "Condition branch-ordering evaluation on task polarity: (1) If task == 'attacking_sacrifice', reward ascending defence-difficulty order (weakest replies pruned first, hardest reply solved last) and allow early move commitment if a forced draw floor is proven. (2) If task == 'defensive_survival', require descending threat-severity order (most critical line first) and lock move commitment until full root-to-leaf verification is complete.",
      "suggested_parameters": {
        "attack_branch_order": "weakest_defence_first",
        "defence_branch_order": "most_critical_threat_first",
        "numeric_weights": "unknown"
      }
    }
  }
]

```

---

### 2. Visual Stride Limits & Stepping-Stone Diagrams (`Comp 1` Checkpoint Lock)

#### Source-Derived Cognitive & Visualization Rules

* **Calculation vs. Visualization ("Motion Picture" vs. "Photograph"):** Calculation and visualization are distinct mental processes. Calculation is dynamic—like a motion picture made of rapid frames not perceived independently—operating piecemeal along narrow geometric sectors and lines of piece flow. Visualization is static—like a photograph—requiring a deliberate effort of reconstruction to bring the board into clear focus.


* **Binet's Three Visualization Modes:** Drawing on Alfred Binet's 1894 research, players perceive the mental board in three ways: Group 1 (literal visual replica with square colours, piece shapes, and set details), Group 2 (a "living diagram" in shades of grey where pieces are distinguished by size), and Group 3 (symbolic/abstract perception where colour and shape vanish and pieces are felt by ownership and action/lines of force). During active calculation, perception naturally shifts toward Group 3 (abstract lines of force) while non-participating sectors of the board remain dim or blank.


* **Cognitive Mechanics of Mental Blur & Natural Visual Stride:**
* A player does not stop to visualize the entire 64-square board at every half-move. However, because dynamic calculation tracks narrow sectors of piece movement, the mental image degrades over distance until the player feels they are losing focus or losing the contours of the position ("mental fog").


* Narrow-sector calculation without periodic static refocusing causes peripheral blindness and hallucinations—such as forgetting that a file was opened by a pawn capture, or overlooking an opponent queen or friendly piece operating along a distant rank or diagonal (e.g., missing Black's 5th-rank queen defence `...Qf5`/`...Qh5` in Gaprindashvili–Nikolac, or missing `23 Qa2+!` along the cleared 2nd rank in Tisdall–Østenstad).


* Every player has a natural comfortable calculation depth ("stride length"), which is deeper near the familiar starting position and shorter in complex middlegames. Tisdall cites **three moves** (6 plies) as an example of a student's natural comfortable depth, and places stepping-stone diagrams in his own tactical examples starting as early as Move 2 to Move 4. Attempting to place stepping stones beyond one's natural stride length is unnatural and inefficient.




* **Exact Mechanics of the Stepping-Stone Reconstruction (Mental Reset):**
When approaching the natural stride limit, the player pauses dynamic calculation to project a static "stepping-stone diagram" into the mind's eye by executing three explicit reconstruction steps:


1. **Update Moved Pieces:** Identify which pieces have moved since the original root position and visualize them on their new destination squares.


2. **Purge Captured Pieces:** Explicitly remove any pieces that have been exchanged or captured from the mental board.


3. **Audit Pawn Structure Changes:** Consciously reset the pawn structure, because players naturally track moving pieces in motion but frequently lose track of small pawn structure changes or allow pawns to revert to their original squares in the mind's eye.




* *Distraction Avoidance:* Players must avoid looking at a written list of moves (which induces "lazy focus" and constant re-reading to locate forgotten pieces) and may look away from the physical board so physical pieces do not interfere with the mental diagram.




* **Exact Criteria for Selecting a Stepping-Stone Node:**
Tisdall specifies four exact conditions where a player should establish a static stepping-stone diagram:


1. **At the Natural Stride Limit / Onset of Blur:** Whenever the player approaches their comfortable depth limit (e.g., ~3 moves) and feels the contours of the position starting to blur.


2. **Immediately Prior to a Major Branching Point ("Home Base"):** Right before a critical branching node (often after a forced sequence, such as `3 Nxf7+ Kxh5` in Gaprindashvili–Nikolac or after forcing checks in Boleslavsky–Flohr), allowing the player to extend calculation depth and return to this "home base" node to explore sibling variations without re-calculating from the root.


3. **Post-Capture / Post-Sacrifice Quiescence & Pawn Structure Transformation:** Immediately following a rapid, forcing sequence of captures or a major material sacrifice (e.g., in Binet's Sittenfeld combination `1 Nxd4 Rxd4 2 Rxd4 Rxd4 3 Qxd4+ Qxd4+ 4 Bxd4`, redrawing the mental board after White's 4th move once the d-file capture flurry and queen sacrifice conclude) or whenever a pawn capture alters the pawn structure and opens files/diagonals.


4. **At the Terminal Node of a Variation:** At the end of a calculated line (e.g., after Move 6 in the Sittenfeld combination or at the end of a long forcing line) to take a detached, wide-angle look at the board, cure peripheral blindness, and verify geometric/positional assessments (such as whether the enemy king is outside the square of a promoting pawn).





---

#### Proposed Engineering Interpretations (`ShadowMailbox64` & Checkpoint Lock Mapping)

* **Source vs. Engineering Boundary:** Tisdall explicitly describes the delta-reconstruction steps (updating moved pieces, removing captured pieces, resetting changed pawn structures) and node selection criteria, but system constructs (`Comp 1 Checkpoint Lock`, `ShadowMailbox64`, `Delta Commit`, and fixed ply ranges like `Ply 3–5` / `Plies 5–8`) are engineering abstractions and are marked as `"unknown"` in the raw source fields below.


* **`ShadowMailbox64` Delta Commit Check:**
* Maps directly to Tisdall's three-step reconstruction rule: rather than asking the user to reconstruct all 64 squares from scratch (which Binet and Tisdall note is an amateur trap and a waste of time), the `ShadowMailbox64` checkpoint should audit only the **state delta** from the root (or previous stepping stone):


1. `moved_pieces_to_squares`: User commits new coordinates of pieces that moved since the last anchor.


2. `removed_captured_pieces`: User purges captured/exchanged pieces from the board state.


3. `pawn_structure_delta`: High-priority verification of any pawn captures, newly opened files/diagonals, or rank clearances (e.g., verifying an open g-file after `gxh5` or cleared 2nd rank after `b2-b4`).






* **Stepping-Stone Node Selection & Ply Gating (`Ply 3–5` -> `Plies 5–8`):**
* Tisdall's example stride of "three moves" (6 plies) and his actual diagram placements in Chapters 1, 2, and 4 (e.g., Boleslavsky–Flohr after `2 Qh5+` [Ply 3], `2...Kg8` [Ply 4], `3...Bg7` / `3...Kf7!` [Ply 6]; Gaprindashvili–Nikolac after `3...Kxh5` [Ply 6]; Sittenfeld after `4 Bxd4` [Ply 7]) align closely with placing the first checkpoint lock at the end of an initial forcing sequence around Plies 3–7.


* `Comp 1` should lock deep tree expansion (e.g., Plies 5–8+) at a designated Stepping-Stone node whenever one of Tisdall's triggers fires: (a) immediately after a multi-ply capture exchange or queen/piece sacrifice resolves, (b) after a pawn-structure transformation, or (c) at a forced node immediately preceding a major multi-branch decision. Once the `ShadowMailbox64` Delta Commit passes, that node is locked in as a visual "home base" and deeper plies are unlocked.





---

#### `PedagogicalRuleSpec` JSON Objects (Part 2)

```json
[
  {
    "rule_id": "TISDALL_CH2_001_VISUAL_STRIDE_AND_DELTA_RECONSTRUCTION",
    "source_citation": "[cite: 37, 38, 39, 40, 42, 43, 45, 46, 47]",
    "target_components": ["Comp 1"],
    "source_derived_specification": {
      "concept_name": "Natural Visual Stride & Stepping-Stone Diagram Reconstruction",
      "cognitive_mechanics_of_blur": "Dynamic calculation tracks piece movement piecemeal along narrow geometric lines of force (like a motion picture), causing peripheral sectors to dim and the overall board image to blur once the player reaches their natural stride limit.",
      "natural_stride_length_example": "3 moves (6 plies) cited as a sample comfortable student depth; varies by player skill and proximity to known positions.",
      "reconstruction_protocol": [
        "Identify pieces that have moved since the original position and place them on their new squares.",
        "Explicitly remove pieces that have been exchanged or captured.",
        "Consciously reset changes in the pawn structure, which otherwise tend to remain fixed or revert to their original form in the mind's eye.",
        "Avoid reading written move lists, which causes lazy focus and prevents true visual reconstruction."
      ],
      "explicit_system_ply_bounds": "unknown"
    },
    "proposed_engineering_interpretation": {
      "checkpoint_mechanism": "ShadowMailbox64 Delta Commit Check",
      "engineering_rule": "When calculation reaches the user's stride threshold (e.g., Ply 3–5/6), pause dynamic move input (hide written move history) and require a delta-only board state commit: (1) new squares of moved pieces, (2) removal of captured pieces, and (3) explicit confirmation of altered pawn files/diagonals before unlocking Plies 5–8.",
      "suggested_parameters": {
        "require_full_64_square_reconstruction": false,
        "require_delta_moved_pieces": true,
        "require_delta_removed_pieces": true,
        "require_pawn_structure_audit": true,
        "hide_move_list_during_commit": true,
        "default_stride_ply_trigger": "Ply 3-6 (engineering mapping from Tisdall's 2-4 move diagram placements)"
      }
    }
  },
  {
    "rule_id": "TISDALL_CH2_002_STEPPING_STONE_NODE_SELECTION_CRITERIA",
    "source_citation": "[cite: 15, 16, 17, 37, 39, 45, 46, 101, 102, 103]",
    "target_components": ["Comp 1"],
    "source_derived_specification": {
      "concept_name": "Stepping-Stone Node Selection & Peripheral Blindness Cure",
      "node_selection_criteria": [
        "Pre-Branching 'Home Base': Immediately prior to a major branching point (often after a forced reply), allowing the player to return to the node and explore alternative branches without recalculating from the root.",
        "Post-Capture / Post-Sacrifice Quiescence: Immediately after a rapid, forcing sequence of captures or a major sacrifice (e.g., Move 4 in Binet's Sittenfeld combination after the d-file capture sequence).",
        "Pawn Structure Transformation: At points where pawn captures or advances alter the pawn structure and open new files, ranks, or diagonals.",
        "Terminal Assessment Node: At the end of a calculated variation (e.g., Move 6 in Sittenfeld) to perform a detached wide-angle check for geometric boundaries (e.g., pawn promotion square) and cure peripheral blindness (e.g., distant rank/diagonal queen moves)."
      ],
      "explicit_system_ply_bounds": "unknown"
    },
    "proposed_engineering_interpretation": {
      "checkpoint_lock_trigger": "Comp 1 Stepping-Stone Node Detector",
      "engineering_rule": "Automatically place a Comp 1 Checkpoint Lock at a candidate node in the Ply 3–6 window if: (a) a contiguous capture/exchange chain just terminated, (b) a pawn moved/captured opening a rank, file, or diagonal, or (c) the current move is forced and the next ply has >= 2 critical candidate branches. Upon passing the ShadowMailbox64 Delta Commit, cache this node as a visual 'Home Base' and unlock Plies 5–8+.",
      "suggested_parameters": {
        "trigger_on_capture_chain_end": true,
        "trigger_on_pawn_structure_change": true,
        "trigger_before_multi_branch_node": true,
        "trigger_at_terminal_evaluation_leaf": true,
        "unlock_distant_line_of_sight_hints_after_commit": true
      }
    }
  }
]

```