# Structured Extraction: `PedagogicalRuleSpec` Objects
**Source:** Karsten Müller & Wolfgang Pajeken, *How to Play Chess Endgames* (Gambit Publications, 2008)

---

## Methodological & Epistemic Audit

To adhere strictly to source fidelity, every extracted `PedagogicalRuleSpec` object distinguishes between:
1. **`source_derived_spec`**: Qualitative triggers, board conditions, and sequencing rules explicitly stated or demonstrated via annotated variations in Müller & Pajeken. Where the prompt requests quantitative parameters not present in the book (such as an explicit $8\text{--}14$ ply depth threshold or explicit algebraic tempo-delta formulas), those subfields are marked `"unknown"`.
2. **`proposed_engineering_interpretation`**: Formalized algorithmic thresholds, ply-depth bounds, and mathematical tempo equations ($\Delta T$) proposed to operationalize the authors' qualitative endgame principles in a computational architecture (`Comp 1`, `Comp 2`, `Comp 3`, `Comp 5`).

---

## Part 1: Cognitive Mode Switching (Schematic vs. Exact Counting) (`Comp 1` & `Comp 5`)

### 1.1 Baseline Schematic Mode & Triggers to Switch to Concrete Calculation

```json
[
  {
    "rule_id": "MP_CMS_001",
    "component_mapping": ["Comp 1", "Comp 5"],
    "rule_name": "Schematic Mode Preconditions vs. Race/Tactical Override",
    "source_citations": [
      "Chapter 3 (Intro, p. 65; 3A Ex. 3.02, p. 66)",
      "Chapter 5 (Intro, p. 106; 5A Ex. 5.01, p. 106–107; 5B Ex. 5.02, p. 107–108; 5C, p. 108; 5D, p. 110–112)",
      "Chapter 18 (Section A Rule 4, p. 281; Section B Rules 12, 27–29, 63, p. 282–283)"
    ],
    "source_support_status": {
      "qualitative_triggers": "explicitly_supported",
      "explicit_ply_depth_range_8_to_14": "unknown",
      "algorithmic_switching_function": "unknown"
    },
    "source_derived_spec": {
      "schematic_mode_preconditions": [
        "Possession of a permanent static advantage where the opponent has no active counterplay.",
        "Absence of an active mutual pawn race.",
        "Absence of an immediate tactical candidate move.",
        "Complex multi-piece or minor-piece blockade where direct calculation is intractably branching (e.g., Ex. 5.01 Karttunen–Rasik, p. 106)."
      ],
      "schematic_mode_operations": [
        "Formulate desired target piece configurations ('Target Positions' / 'Make a Wish').",
        "Apply Makogonov's Principle: identify and improve the worst-placed piece (frequently the knight or unactivated king).",
        "Execute preparatory technical measures (e.g., advancing a rook's pawn to reduce future race distance as in Ex. 3.02, p. 66, or securing king shelter) before committing to irreversible pawn advances or exchanges."
      ],
      "mandatory_switch_to_concrete_calculation_triggers": [
        "Initiation of a mutual passed-pawn race (Golden Rule 4, p. 281: 'Do not rush (unless you're in a race)').",
        "Presence of dynamic, short-term advantages that risk evaporating if not exploited immediately (Rule of Thumb 12, p. 282).",
        "Execution of an irreversible structural commitment (pawn move or piece exchange) intended to breach a defensive setup (Ch. 3 Intro, p. 65; Ch. 5D conclusion, p. 112)."
      ],
      "required_calculation_depth_in_source": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_1_mode_selector": "Maintain SCHEMATIC_PLANNING_MODE when opponent_counterplay_score == 0 and is_pawn_race == false. Switch to EXACT_PLY_COUNTING_MODE immediately when is_pawn_race == true or candidate_move.is_irreversible_commitment == true.",
      "comp_5_search_horizon": "Assign a concrete calculation horizon of $d \\in [8, 14]$ plies when transitioning from schematic manoeuvring to race or breakthrough verification."
    }
  },
  {
    "rule_id": "MP_CMS_002",
    "component_mapping": ["Comp 1", "Comp 5"],
    "rule_name": "Transition into a Pure Pawn Ending",
    "source_citations": [
      "Foreword (p. 8–9)",
      "Chapter 4 (Section C, p. 82–85; Ex. 4.05 Topalov–Kasparov; Ex. 4.06 Gavrikov–Yakovich; Ex. 4.07 Ivanchuk–Kasimdzhanov; Ex. 4.08 Kasparov–Vukić)",
      "Chapter 10 (Section C, p. 179–180; Section D, p. 180–181)",
      "Chapter 18 (Section A Rule 16, p. 281; Section B Rules 19, 21, 60, p. 282–283)"
    ],
    "source_support_status": {
      "qualitative_triggers": "explicitly_supported",
      "explicit_ply_depth_range_8_to_14": "unknown",
      "exact_terminal_evaluation_requirement": "explicitly_supported"
    },
    "source_derived_spec": {
      "board_trigger": "A candidate move Exchanges/liquidates the last remaining non-king pieces into a pure king-and-pawn endgame.",
      "cognitive_shift_reason": [
        "General positional evaluations ('initiative', 'compensation', 'unclear') become invalid; only exact ternary outcomes ('win', 'loss', 'draw') exist (Ch. 4C, p. 82).",
        "Reduced material removes error-recovery margin; the first mistake is typically fatal (Foreword, p. 9; Golden Rule 16, p. 281).",
        "Outcome hinges on exact tempo parity: spare pawn moves, triangulation, opposition, and corresponding squares (Ex. 4.05, p. 82–83; Ex. 10.10, p. 180; Ex. 10.12, p. 181)."
      ],
      "directive": "Never liquidate into a pawn ending on general positional intuition or impatience to end defensive pressure; calculate the resulting pawn ending concretely to a definitive terminal assessment (Rule of Thumb 21, p. 282).",
      "required_calculation_depth_in_source": "Calculate 'right to the end' (exact numeric ply bound is 'unknown' in source)."
    },
    "proposed_engineering_interpretation": {
      "comp_1_trigger": "If move.captures_last_minor_or_major_piece == true, disable heuristic positional evaluation weights and invoke exact tempo/opposition solver.",
      "comp_5_search_horizon": "Enforce ply-by-ply search depth $d \\in [8, 14]$ plies (or until promotion/opposition lock) accounting for reserve pawn tempi ($T_{\\text{spare}}$) on both wings."
    }
  },
  {
    "rule_id": "MP_CMS_003",
    "component_mapping": ["Comp 1", "Comp 5"],
    "rule_name": "Pawn Breakthrough & Multi-Pawn Tension Resolution",
    "source_citations": [
      "Chapter 2 (Section B2, p. 52–56; Ex. 2.18 Capablanca–Ed. Lasker; Ex. 2.19 Shikova–Kalmukova; Ex. 2.20 Neubauer–Iliushin; Ex. 2.22 Stean–Sosonko)",
      "Chapter 17 (Section B, Ex. 17.08 Cladouras–Lindinger, p. 271–272)",
      "Chapter 18 (Section B Rule 37, p. 282)"
    ],
    "source_support_status": {
      "qualitative_triggers": "explicitly_supported",
      "explicit_ply_depth_range_8_to_14": "unknown",
      " preparatory_king_placement_prerequisite": "explicitly_supported"
    },
    "source_derived_spec": {
      "board_trigger": [
        "Opposing pawn chains stand in close contact or confrontation (e.g., 3 vs. 3 or multipawn structure with potential sacrificial levers).",
        "Enemy king is maximally distant from the breakthrough sector (Ex. 2.19, p. 52) or blocked from entering the combined square of the remaining pawns (Ex. 2.20, p. 53)."
      ],
      "cognitive_shift_reason": "A pawn breakthrough sacrifices one or more friendly pawns to deflect enemy pawns and clear a promotion file, abruptly sharpening the position and requiring exact move-order verification (Ch. 2B2, p. 52; e.g., immediate 1 g6?? fails in Ex. 2.18 whereas preparatory 1 h6! wins).",
      "required_calculation_depth_in_source": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_1_trigger": "Detect multipawn contact tension where a non-capturing pawn advance attacks an enemy pawn on rank $\\ge 5$ (White) or $\\le 4$ (Black).",
      "comp_5_search_horizon": "Trigger forced capture/push tree expansion for $8\\text{--}14$ plies to verify whether the surviving pawn exits the enemy king's capture square."
    }
  },
  {
    "rule_id": "MP_CMS_004",
    "component_mapping": ["Comp 1", "Comp 5"],
    "rule_name": "Simplification / Transformation & Pre-Promotion Critical Moments",
    "source_citations": [
      "Chapter 4 (Section B Ex. 4.03, p. 80; Section F Ex. 4.18 M. Gurevich–Krasenkow, p. 93–94; Section J, p. 100)",
      "Chapter 11 (Section F Ex. 11.52–11.54, p. 213–215; Ex. E11.41–E11.43, p. 215, 331–332)",
      "Chapter 12 (Section A Ex. 12.02, p. 216–217; Section D Ex. 12.10, p. 220)",
      "Chapter 17 (Section B Ex. 17.07 Rodriguez–Larsen, p. 271)",
      "Chapter 18 (Section B Rules 24, 48, 60, p. 282–283)"
    ],
    "source_support_status": {
      "qualitative_triggers": "explicitly_supported",
      "explicit_ply_depth_range_8_to_14": "unknown",
      "post_promotion_fortress_or_stalemate_check": "explicitly_supported"
    },
    "source_derived_spec": {
      "board_triggers": [
        "Choice between continuing a middlegame/endgame mating attack and liquidating into a simplified endgame (Ex. 4.18, p. 93).",
        "Apassed pawn reaches the 6th or 7th rank and is poised to promote within 1–2 moves (Ch. 11F, p. 213–215; Rule of Thumb 24, p. 282)."
      ],
      "cognitive_shift_reason": [
        "When the character of a position alters radically, previously dormant enemy pieces may gain sudden activity (Ex. 4.03, p. 80) or insufficient winning material may remain.",
        "Imminent pawn promotion frequently induces 'promotion blindness', causing players to overlook that the opponent uses the promotion tempi to erect an impregnable fortress (Ex. 11.52–11.54), force stalemate (Ex. 12.02, Ex. 12.10), or launch a counter-promotion with check (Ex. 17.07, p. 271)."
      ],
      "required_calculation_depth_in_source": "Calculate 'many moves ahead' (p. 93) / '100% sure' before breaking off an attack (exact ply count is 'unknown' in source)."
    },
    "proposed_engineering_interpretation": {
      "comp_1_trigger": "Trigger mandatory deep verification whenever a pawn move reaches rank 7/2 or promotes, or when material exchange delta exceeds $\\ge 6$ points.",
      "comp_5_search_horizon": "Run an $8\\text{--}14$ ply post-promotion/post-liquidation lookahead specifically checking for stalemate traps, perpetual check, and known fortress templates."
    }
  }
]
```

---

## Part 2: Pawn Race & King Path Interference Modifiers (`Comp 2` & `Comp 3`)

### 2.1 Mutual Pawn Race Modifiers (Checks, Skewers/Forks, and Shelter Exceptions)

```json
[
  {
    "rule_id": "MP_PR_001",
    "component_mapping": ["Comp 2", "Comp 3"],
    "rule_name": "Simultaneous Promotion & The All-Important First Check",
    "source_citations": [
      "Chapter 1 (Section B Ex. 1.23 Kramnik–Grishchuk, p. 33–34; Ex. E1.21 Brodsky–Yakovenko, p. 36, 288)",
      "Chapter 2 (Section A4 Ex. 2.09 Tyomkin–Krush, p. 45)",
      "Chapter 13 (Section B Ex. 13.04 Fucak–Brkić, p. 223–224; Ex. 13.05 Zhang Pengxiang–Wu Wenjin, p. 224; Ex. E13.03, p. 225, 334)",
      "Chapter 18 (Section B Rules 25, 33, p. 282)"
    ],
    "source_support_status": {
      "first_check_heuristic": "explicitly_supported",
      "king_shelter_exception": "explicitly_supported",
      "explicit_mathematical_tempo_formula": "unknown"
    },
    "source_derived_spec": {
      "race_principle": "In passed-pawn races, the quality of the passed pawns outweighs their quantity (Rule of Thumb 33, p. 282). When both sides promote, the player who delivers the first check typically wins (Ch. 13B, p. 223; Rule of Thumb 25, p. 282).",
      "tactical_mechanisms": [
        "Promoting with check (or delivering the immediate post-promotion check) seizes the initiative to hunt the exposed enemy king or win the newly promoted enemy queen (Ex. 2.09, p. 45; Ex. 13.04, p. 223–224; Ex. E1.21 note b, p. 288).",
        "Sacrificing a piece to deflect an enemy blocker/defender is justified if it ensures promotion with the first check (Ex. 2.09: 1 Rd7!! c2 2 Rd8 c1Q 3 e8Q+ +-)."
      ],
      "exceptions_where_first_check_fails": [
        "Friendly Pawn Obstructing / Sheltering Enemy King: In Ex. 1.23 / E13.03 (p. 34, 334), White promotes and delivers the first check, but White's own g3-pawn shields the Black king on g2 from further checks ('umbrella' shelter), preventing a win.",
        "Exposed King Without Check Sequence: In Ex. 13.05 (p. 224), White promotes first (3 a8Q), but Black promotes with a rook/queen battery and White has no checks while White's king on d7 is exposed, leading to White's loss."
      ],
      "mathematical_tempo_adjustment_in_source": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_2_tempo_formula": "Let $T_W$ and $T_B$ be raw plies to promotion. In a standard race, White wins if $T_W - T_B \\le -2$ (White to move). If White promotes with check (or delivers a forced check on the move immediately following Black's promotion while Black's promotion is non-checking), apply an effective tempo bonus $\\Delta T_{\\text{check}} = -1$ full move ($-2$ plies) to White's race count, provided `enemy_king_has_umbrella_shelter == false`.",
      "comp_3_king_safety_gate": "Invalidate the first-check bonus ($\\Delta T_{\\text{check}} = 0$) if the defending king can step adjacent to an uncapturable pawn of the attacking side that blocks orthogonal/diagonal checking lines."
    }
  },
  {
    "rule_id": "MP_PR_002",
    "component_mapping": ["Comp 2", "Comp 3"],
    "rule_name": "Pre-Promotion King Zwischenzug to Induce Post-Promotion Skewer/Fork",
    "source_citations": [
      "Chapter 2 (Section A2 Ex. 2.05 N. Grigoriev, p. 41–42)",
      "Chapter 3 (Section B, p. 67)"
    ],
    "source_support_status": {
      "zwischenzug_before_promotion": "explicitly_supported",
      "post_promotion_queen_skewer_liquidation": "explicitly_supported",
      "explicit_mathematical_tempo_formula": "unknown"
    },
    "source_derived_spec": {
      "board_trigger": "Both sides have unstoppable passed pawns reaching promotion in the same number of moves, and immediate naive pushing allows the opponent to promote on a square where the new queen is safe or controls key diagonals.",
      "mechanism": "In Ex. 2.05 (Grigoriev, p. 41–42), after 1 Kg4 Ke4 2 b6 f3, White pauses the pawn race to play the king zwischenzug 3 Kg3! Ke3 before resuming 4 b7 f2 5 b8Q f1Q. Because the White king stepped to g3 (and Black's king was drawn to e3/d2), White's newly promoted queen executes a forced checking sequence (6 Qe5+ Kd2 7 Qxa5+ Kd1 8 Qd5+ Kc1 9 Qc5+ Kd1 10 Qd4+ Kc2 11 Qf2+) that skewers/forks the Black king and f1-queen, forcing a transition into a won pawn ending.",
      "mathematical_tempo_adjustment_in_source": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_2_tempo_formula": "If spending 1 tempo ($\\Delta T = +1$) on a king move prior to promotion alters the post-promotion geometry such that the first player promotes with equal tempo ($T_W + 1 = T_B$) but gains a forced check-capture/skewer sequence on the enemy queen ($Q_{\\text{new}}$) along the promotion rank/file/diagonal, evaluate the race outcome as WINNING despite the voluntary $+1$ tempo expenditure.",
      "comp_3_geometry_detector": "Check whether the opponent's promotion square $s_{\\text{prom}}$ and the opponent's king square $s_{K}$ share a rank, file, or diagonal accessible via a 1-step king clearance or 2–4 ply queen checking ladder."
    }
  }
]
```

### 2.2 King Path Interference, Bodychecks, Barriers, and Dual-Purpose Routing

```json
[
  {
    "rule_id": "MP_KPI_001",
    "component_mapping": ["Comp 2", "Comp 3"],
    "rule_name": "The Bodycheck (King-on-King Path Interference)",
    "source_citations": [
      "Chapter 1 (Section A4, p. 30–32; Ex. 1.20 Ermeni–Cvetković; Ex. 1.21 M. Dvoretsky; Ex. E1.09 Lerner–Dorfman, p. 29, 286; Ex. E1.18 Dobias, p. 32, 287; Ex. E1.20 Moravec, p. 33, 288)",
      "Chapter 11 (Section B1b Ex. 11.21 Topalov–Shirov, p. 192)",
      "Chapter 18 (Section B Rule 6, p. 282)"
    ],
    "source_support_status": {
      "bodycheck_mechanism": "explicitly_supported",
      "explicit_mathematical_tempo_formula": "unknown"
    },
    "source_derived_spec": {
      "definition": "A manoeuvre in which one king becomes active and simultaneously physically denies the opposing king access to critical transit squares along its path (Ch. 1A4, p. 30).",
      "board_applications": [
        "Escorting a Passed Pawn vs. Enemy King: The escorting king steps onto a square adjacent to the pawn's path that blocks the chasing enemy king from approaching the pawn or its queening square (Ex. 1.20: 2 Kb6!, 4 Kb7!, 6 Ka6!; Ex. E1.20, p. 288).",
        "Intercepting an Approaching King in Rook + Pawn Endings: In Ex. 1.21 (p. 31), 1...Kc5!! (instead of 1...Kb5?) occupies c5 so that after 2 Kf7 a5 3 Ke6 a4, White is denied the 4 Kd5 approach square, forcing White to waste a tempo with 4 Ra8 b4 before reaching d5.",
        "Mutual Pawn Race Path Blocking: In Ex. E1.09 (p. 29, 286), 1...Ke5! shoulders the White king from reaching d4/d5 to support the b-pawn."
      ],
      "mathematical_tempo_adjustment_in_source": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_3_path_interference_modifier": "When computing shortest-path Chebyshev distance $D(K_{\\text{enemy}}, s_{\\text{target}})$, if the friendly king $K_{\\text{self}}$ can reach an intersection square $s_{\\text{block}}$ whose king-neighborhood covers the enemy king's optimal geodesic at ply $t$ before $K_{\\text{enemy}}$ arrives, increment $K_{\\text{enemy}}$'s effective arrival time by $\\Delta T_{\\text{bodycheck}} = +1$ to $+2$ tempi (the detour cost around the $3 \\times 3$ exclusion zone of $K_{\\text{self}}$)."
    }
  },
  {
    "rule_id": "MP_KPI_002",
    "component_mapping": ["Comp 2", "Comp 3"],
    "rule_name": "The Réti Manoeuvre (Dual-Target Diagonal King Routing)",
    "source_citations": [
      "Chapter 1 (Section A5, p. 32–33; Ex. 1.22 R. Réti; Ex. E1.19 M. Zinar, p. 33, 287–288)",
      "Chapter 2 (Section E Ex. E2.04 K. Müller–P. Acs, p. 63, 290)",
      "Chapter 18 (Section B Rule 6, p. 282)"
    ],
    "source_support_status": {
      "dual_target_king_routing": "explicitly_supported",
      "explicit_mathematical_tempo_formula": "unknown"
    },
    "source_derived_spec": {
      "definition": "When a king has multiple shortest routes to a destination, routes are not of equal value. By moving diagonally toward the centre, the king can pursue two objectives simultaneously ('chasing two hares', Ex. 1.22, p. 32–33).",
      "mechanism": [
        "In Ex. 1.22 (Réti, p. 32–33), White's king is outside the square of Black's h-pawn. By playing 1 Kg7! h4 2 Kf6 Kb6 3 Ke5!!, White threatens to enter the support zone of his own c6-pawn.",
        "When Black spends a tempo to eliminate or block the c6-pawn (3...Kxc6), White uses that gained tempo (4 Kf4 =) to step into the square of the Black h-pawn.",
        "In Ex. E1.19 (Zinar, p. 33, 287–288), White's king moves 1 Kc5! g4 2 Kd4 to keep an eye on Black's a6-pawn while forcing Black's g-pawn forward, then switches based on Black's response."
      ],
      "mathematical_tempo_adjustment_in_source": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_2_and_3_tempo_coupling": "For a king on $s_K$ with two targets $A$ (defend against enemy pawn $P_E$) and $B$ (support friendly pawn $P_F$), select king step $s' \\in N(s_K)$ that minimizes $\\max(D(s', A), D(s', B))$ simultaneously. If $D(s', B) \\le T_{\\text{threat}}$ forces the opponent to expend $k$ tempi with their king to capture $P_F$, subtract $k$ tempi ($\\Delta T_{\\text{Reti}} = -k$) from the effective distance required for $K_{\\text{self}}$ to enter the square of $P_E$."
    }
  },
  {
    "rule_id": "MP_KPI_003",
    "component_mapping": ["Comp 2", "Comp 3"],
    "rule_name": "Piece Barriers, Cut-Offs, and Self-Interference on Promotion Paths",
    "source_citations": [
      "Chapter 1 (Section A1 Ex. 1.04 Capablanca–Tartakower, p. 18; Section A2 Ex. 1.14–1.16, p. 26–27; Section A3 Ex. 1.18 Chekhover, Ex. 1.19, p. 29–30)",
      "Chapter 13 (Section B Ex. 13.05 Zhang Pengxiang–Wu Wenjin, p. 224)"
    ],
    "source_support_status": {
      "piece_barriers_and_cutoffs": "explicitly_supported",
      "self_blocking_king_and_umbrella": "explicitly_supported",
      "explicit_mathematical_tempo_formula": "unknown"
    },
    "source_derived_spec": {
      "mechanisms": [
        "Rook Cut-Off (Ch. 1A2, p. 24–27): A rook placed along a file or rank (e.g., 2...Re8! in Ex. 1.15, p. 27) creates an impassable line that prevents the enemy king from approaching a passed pawn.",
        "Minor-Piece Barrier (Ch. 1A3, p. 29–30): A knight or bishop combined with the king or pawns creates a 'mined' set of squares (e.g., e7-d7-d6-d5 in Ex. 1.19, p. 30; c-file + b3 in Ex. 1.18, p. 29) that forces the enemy king to detour, gaining the tempi needed to draw or promote.",
        "The 'Umbrella' (Ex. 1.04, p. 18): The attacking king steps directly in front of or behind an enemy pawn (e.g., 6 Kf6! behind Black's f5-pawn) to shield itself from enemy rook checks while supporting its own passed pawn.",
        "Self-Interference Penalty (Ex. 13.05, p. 224): Stepping with one's own king onto a square (1 Kd7?) that blocks friendly piece lines or exposes the king to tempo-gaining checks ruins a winning race."
      ],
      "mathematical_tempo_adjustment_in_source": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_3_barrier_modifier": "Model a rook cut-off as setting orthogonal crossing cost to $\\infty$ until the rook is challenged or deflected. Model a minor-piece barrier as adding $\\Delta T_{\\text{barrier}} = +2$ to $+3$ plies to the enemy king's path around the controlled square cluster. Penalize friendly king moves onto the promotion file or active rook file by $\\Delta T_{\\text{self\\_block}} = +1$ tempo."
    }
  }
]
```

---

## Summary Verification Matrix

| Concept / Parameter | Explicitly in Müller & Pajeken? | Location in Source | Handling in Spec |
| :--- | :--- | :--- | :--- |
| Schematic thinking vs. concrete calculation | **Yes** | Ch. 3 (p. 65), Ch. 5 (p. 106–112), Ch. 18B (#29, #63) | Extracted in `MP_CMS_001` |
| Pawn-ending transition requires calculation to the end | **Yes** | Ch. 4C (p. 82–85), Ch. 18B (#21) | Extracted in `MP_CMS_002` |
| Pawn breakthrough requires concrete calculation | **Yes** | Ch. 2B2 (p. 52–55), Ch. 17B (p. 271) | Extracted in `MP_CMS_003` |
| Pre-promotion & simplification critical moments | **Yes** | Ch. 4F (p. 93), Ch. 11F (p. 213–215), Ch. 18B (#24, #60) | Extracted in `MP_CMS_004` |
| Explicit "$8\text{--}14$ ply" numeric threshold | **No** (`"unknown"`) | N/A (Source uses "to the end" / "many moves ahead") | Marked `"unknown"` in source; placed in `proposed_engineering_interpretation` |
| Simultaneous promotion & "All-Important First Check" | **Yes** | Ch. 2A4 (p. 45), Ch. 13B (p. 223–224), Ch. 18B (#25) | Extracted in `MP_PR_001` |
| Pre-promotion king *zwischenzug* for queen skewer | **Yes** | Ch. 2A2 Ex. 2.05 (Grigoriev, p. 41–42) | Extracted in `MP_PR_002` |
| King path interference via Bodycheck & Barriers | **Yes** | Ch. 1A2–A4 (p. 24–31), Ch. 18B (#6) | Extracted in `MP_KPI_001` & `MP_KPI_003` |
| Dual-purpose king routing (Réti Manoeuvre) | **Yes** | Ch. 1A5 (p. 32–33), Ch. 18B (#6) | Extracted in `MP_KPI_002` |
| Explicit mathematical $\Delta T$ equations | **No** (`"unknown"`) | N/A (Source uses verbal rules & annotated lines) | Marked `"unknown"` in source; formalized in `proposed_engineering_interpretation` |