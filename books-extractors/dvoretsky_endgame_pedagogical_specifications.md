# Pedagogical Rule Specifications: Terminal Tabiya Anchors, Counting Algorithms, and Socratic Prompts

## 1. Epistemic & Architectural Framework

To compress deep endgame calculation trees (e.g., reducing a $14$-ply raw search into a $4$-ply forced transition to a known theoretical anchor), the system separates domain knowledge into three functional components:

1. **Tabiya Evaluation Anchors (`Comp 2`)**: Symbolic piece-placement predicates that act as terminal evaluation leaves during search. Once a user's calculation reaches a state satisfying a known predicate, `Comp 2` halts further ply expansion and assigns the theoretical valuation (`WIN`, `DRAW`, `RECIPROCAL_ZUGZWANG`, or `CONDITIONAL_ON_TEMPO_COUNT`).
2. **Endgame Counting Algorithms (`Comp 3`)**: Deterministic step-by-step arithmetic and geometric procedures used to evaluate transitions into or out of an endgame without brute-force move enumeration.
3. **Socratic Prompts (`Comp 4`)**: Targeted diagnostic questions triggered when a user misjudges a terminal tabiya (evaluating a theoretical win as drawn, or a theoretical draw as winning), grounded in the specific mechanisms and "Tragicomedies" documented in the manual.

### Epistemic Separation & Notation Conventions
* **`source_derived_rule`**: Rules, structural conditions, and exceptions explicitly stated in the provided text (paraphrased without verbatim copying).
* **`proposed_engineering_interpretation`**: Formal coordinate mappings, Chebyshev/Manhattan distance predicates, and state-machine triggers designed to operationalize the source rules for `Comp 2`, `Comp 3`, and `Comp 4`.
* **`unsupported_or_unknown_fields`**: Parameters, general formulas, or exhaustive zone tables that the source explicitly declines to formalize or leaves unspecified, marked strictly as `"unknown"`.
* **Coordinate System**: Files are indexed $f \in \{1, 2, \dots, 8\}$ corresponding to $\{a, b, \dots, h\}$, and ranks are indexed $r \in \{1, 2, \dots, 8\}$ from White's perspective (with vertical symmetry applied for Black). Chebyshev (king) distance between squares $s_1 = (f_1, r_1)$ and $s_2 = (f_2, r_2)$ is denoted by:
  $$d_{\infty}(s_1, s_2) = \max(|f_1 - f_2|, |r_1 - r_2|)$$

---

## 2. Structured `PedagogicalRuleSpec` JSON Objects

### 2.1. Key Squares & Rook-Pawn Corner Anchors (Chapter 1)

```json
{
  "rule_id": "SPEC_01_KEY_SQUARES_AND_ROOK_PAWN",
  "name": "Key Squares and Rook-Pawn Corner Evaluation Anchor",
  "source_reference": {
    "chapter": "Chapter 1: Pawn Endgames",
    "sections": ["Key Squares"],
    "pages": [18, 19, 20],
    "diagrams": ["1-1", "1-2", "1-3", "1-4", "1-5", "1-6"]
  },
  "component_targets": ["Comp_2", "Comp_3", "Comp_4"],
  "epistemic_status": {
    "source_derived_rule": "Key squares are squares whose occupation by the attacking king guarantees victory regardless of side to move. For a non-rook pawn on the 2nd, 3rd, or 4th rank, the key squares are the three squares on the pawn's file and adjacent files two ranks ahead of the pawn. When a non-rook pawn stands on the 5th rank, the key squares expand to six squares: one and two ranks ahead of the pawn on its file and adjacent files. For a rook pawn, occupying squares in front of the pawn does not guarantee victory if the defending king reaches the corner or traps the attacking king in front of the pawn; key squares for a rook pawn lie on the adjacent knight file (b6/b7 for an a-pawn; g6/g7 for an h-pawn).",
    "proposed_engineering_interpretation": "Map pawn coordinates (f_P, r_P) for White to a target set K_sq. If f_P in [2..7] and r_P in [2..4], K_sq = {(f_P - 1, r_P + 2), (f_P, r_P + 2), (f_P + 1, r_P + 2)}. If f_P in [2..7] and r_P == 5, K_sq = {(f, r) : f in [f_P - 1, f_P + 1], r in [6, 7]}. If f_P in {1, 8}, K_sq = {(2, 6), (2, 7)} for f_P == 1 and {(7, 6), (7, 7)} for f_P == 8, subject to the defender not blockading the corner.",
    "unsupported_or_unknown_fields": {
      "general_key_square_formula_for_arbitrary_multi_piece_endgames": "unknown"
    }
  },
  "comp_2_tabiya_anchor": {
    "material_signature": "K+P vs K",
    "symbolic_piece_placement_predicates": {
      "non_rook_pawn_win_anchor": "f_P >= 2 && f_P <= 7 && ((r_P <= 4 && r_KW == r_P + 2 && abs(f_KW - f_P) <= 1) || (r_P == 5 && (r_KW == 6 || r_KW == 7) && abs(f_KW - f_P) <= 1))",
      "non_rook_pawn_opposition_draw_anchor": "f_P >= 2 && f_P <= 7 && r_P <= 4 && f_KW == f_P && r_KW == r_P + 1 && f_KB == f_P && r_KB == r_P + 3 && STM == 'W'",
      "rook_pawn_draw_anchor": "(f_P == 1 && ((f_KB == 1 && r_KB > r_P && r_KB >= r_KW) || (f_KW == 1 && r_KW > r_P && f_KB == 2 && (r_KB == 7 || r_KB == 8)))) || (f_P == 8 && ((f_KB == 8 && r_KB > r_P && r_KB >= r_KW) || (f_KW == 8 && r_KW > r_P && f_KB == 7 && (r_KB == 7 || r_KB == 8))))"
    },
    "terminal_evaluation": {
      "non_rook_pawn_win_anchor": "WIN",
      "non_rook_pawn_opposition_draw_anchor": "DRAW",
      "rook_pawn_draw_anchor": "DRAW"
    },
    "horizon_compression_trigger": "Terminate ply expansion immediately when the attacking king occupies K_sq without immediate pawn loss, or when the defending king achieves close vertical opposition against a 4th-rank pawn with attacker to move."
  },
  "comp_3_counting_algorithm": {
    "algorithm_type": "GEOMETRIC_RACE_TO_FARTHEST_KEY_SQUARE",
    "step_by_step_procedure": [
      "Step 1: Identify the pawn's file f_P and rank r_P after any preliminary pawn exchanges or sacrifices.",
      "Step 2: Generate the set of key squares K_sq based on r_P (two ranks ahead if r_P <= 4; one and two ranks ahead if r_P == 5).",
      "Step 3: Identify the key square k_far in K_sq that is geometrically farthest from the defending king's current square s_KB (Diagram 1-3).",
      "Step 4: If the defender threatens to push a pawn to force a recapture that advances the attacker's pawn (e.g., h3 gxh3 in Diagram 1-4), evaluate the option of declining the capture and advancing the pawn voluntarily (g2-g3) so the key squares remain on the 5th rank closer to the attacking king.",
      "Step 5: Compare Chebyshev king distances d_inf(s_KW, k_far) and d_inf(s_KB, k_far) adjusted for side-to-move and opposition along the major file."
    ],
    "decision_threshold": "Attacker wins if their king reaches at least one square in K_sq before the defending king can establish direct opposition blocking all three squares."
  },
  "comp_4_socratic_prompts": {
    "misjudgment_win_as_draw": [
      "If you lose your advanced pawn or exchange pieces, where will the key squares be for the remaining pawn, and whose king is closer to them? (Ref: Coull-Olarasu, Diagram 1-5)",
      "Instead of capturing the enemy pawn and moving your pawn to the 3rd rank—which places its key squares on the 6th rank—what happens if you push your pawn to the 3rd rank first so its key squares stay on the 5th rank? (Ref: Moravec 1952, Diagram 1-4)",
      "Which of the three key squares is farthest from the defending king, and can your king take a wide route toward that specific square? (Ref: Diagram 1-3)"
    ],
    "misjudgment_draw_as_win": [
      "Your king stands directly in front of your 4th-rank pawn, and the kings are in vertical opposition with you to move. Is the square directly in front of a 4th-rank pawn a key square, or does moving first force you to yield the key squares? (Ref: Diagram 1-1)",
      "On the 5th rank, any of the three squares on the 6th rank is a key square, but if you step to c6 instead of a6, what happens when the defending king steps to a7? (Ref: Diagram 1-2)"
    ],
    "tragicomedy_reference": "Coull-Olarasu (Saloniki Olympiad 1988, Diagram 1-5) and Spielmann-Duras (Karlsbad 1907, Diagram 1-6)."
  }
}
```

---

### 2.2. Opposition, Outflanking & Reserve Tempi in Blocked Pawn Structures (Chapter 1)

```json
{
  "rule_id": "SPEC_02_OPPOSITION_OUTFLANKING_RESERVE_TEMPI",
  "name": "Opposition, Major-Line Outflanking, and Knight-File Reserve Tempo Anchor",
  "source_reference": {
    "chapter": "Chapter 1: Pawn Endgames",
    "sections": ["The Opposition", "Reserve Tempi"],
    "pages": [20, 21, 22, 23, 24, 25, 26, 136, 137, 138, 139],
    "diagrams": ["1-7", "1-8", "1-9", "1-10", "1-11", "1-14", "1-15", "1-176", "1-177", "1-179", "1-180"]
  },
  "component_targets": ["Comp_2", "Comp_3", "Comp_4"],
  "epistemic_status": {
    "source_derived_rule": "Opposition (kings on the same file, rank, or diagonal separated by 1, 3, or 5 squares) is used by the stronger side to execute an outflanking maneuver and by the defender to prevent it. Distant opposition is exploited by converting it into close opposition along the 'major line' (the file or rank running through the middle of three connected key squares). If outflanking is impossible (because the edge of the board or one's own pawn blocks the required square), distant opposition is worthless. In the blocked structure White Pa4, Pc4 vs Black Pb6 with kings on b5 and b7 (Diagram 1-7), even possessing close opposition with Black to move is a draw because Black retreats to c7 and meets Ka6-a7-a8 with lateral opposition Kc6-c7-c8. However, White wins if: (a) the entire position is shifted one file toward the center, or (b) White has at least one reserve pawn tempo available (e.g., pawn on a3 instead of a4) after reaching Ka6 vs Kc6.",
    "proposed_engineering_interpretation": "Define major_line as the file or rank of the center square of K_sq. Define outflanking_possible as true iff both flanking files/ranks exist on the board and the stepping square is not occupied by a friendly pawn. For the Diagram 1-7 / 1-14 tabiya, define reserve_tempi_count as the number of safe waiting pawn moves available after the kings reach a6 and c6.",
    "unsupported_or_unknown_fields": {}
  },
  "comp_2_tabiya_anchor": {
    "material_signature": "K+2P vs K+P (Blocked Knight Pawn + Flank Pawn)",
    "symbolic_piece_placement_predicates": {
      "diagram_1_7_drawn_anchor": "P_W == {(1,4), (3,4)} && P_B == {(2,6)} && s_KW == (2,5) && s_KB == (2,7) && STM == 'B'",
      "diagram_1_7_shifted_central_win_anchor": "P_W == {(2,4), (4,4)} && P_B == {(3,6)} && s_KW == (3,5) && s_KB == (3,7) && STM == 'B'",
      "diagram_1_7_reserve_tempo_win_anchor": "P_W == {(1,3), (3,4)} && P_B == {(2,6)} && s_KW == (2,5) && s_KB == (2,7) && STM == 'B'",
      "self_blocked_opposition_draw_anchor": "abs(r_KW - r_KB) in {2, 4, 6} && f_KW == f_KB && exists(p in P_attacker : s_p == (f_KW, r_KW + 1) || s_p == (f_KW, r_KW + 2))"
    },
    "terminal_evaluation": {
      "diagram_1_7_drawn_anchor": "DRAW",
      "diagram_1_7_shifted_central_win_anchor": "WIN",
      "diagram_1_7_reserve_tempo_win_anchor": "WIN",
      "self_blocked_opposition_draw_anchor": "DRAW"
    },
    "horizon_compression_trigger": "Stop search when the blocked knight-pawn structure (b6 vs c4/a-pawn) is reached with kings on b5/b7; evaluate immediately as WIN if the a-pawn is on a3 (or two reserve tempi exist prior to b5/b7 as in Salvioli 1-14) and DRAW if the a-pawn is already on a4."
  },
  "comp_3_counting_algorithm": {
    "algorithm_type": "RESERVE_TEMPO_AND_MAJOR_LINE_CONVERSION",
    "step_by_step_procedure": [
      "Step 1: Identify the three connected key squares for the target pawn (e.g., e6, f6, g6 in Diagram 1-10; c6, c7, c8 in Diagram 1-11).",
      "Step 2: Define the 'major line' passing through the middle key square (f-file in 1-10; 7th rank in 1-11).",
      "Step 3: Check whether any friendly pawn occupies the square required by the king on the major line (as in Neustadtl 1-8 on f3, or Mattison 1-9 on f5). If blocked, mark close opposition on that file as unachievable.",
      "Step 4: Count available reserve pawn tempi (T_res_W vs T_res_B), applying two strict rules: (a) force the opponent to spend their reserve tempi first, and (b) never spend a reserve tempo until the kings have reached the primary reciprocal zugzwang squares (e.g., Ka6 vs Kc6 in 1-7/1-14, or Kd4 vs Kd6 in Kachiani-Maric 1-180)."
    ],
    "decision_threshold": "In the Diagram 1-7/1-14 tabiya, White wins iff T_res_W >= 1 when K_W = b5, K_B = b7 (with Black to move). In mutual pawn-move structures (1-180), the side with (T_res_W - T_res_B) >= 1 at the mined king configuration wins."
  },
  "comp_4_socratic_prompts": {
    "misjudgment_win_as_draw": [
      "Why are you taking distant opposition on a file where your own pawn blocks your king's advance? Which file passes directly through the middle of the three connected key squares? (Ref: Drtina 1907, Diagram 1-10)",
      "If you save your queenside pawn push until the kings stand on a6 and c6 (or d4 and d6), who will be forced to give way when that reserve tempo is finally played? (Ref: Salvioli 1887, Diagram 1-14; Kachiani-Maric 1995, Diagram 1-180)"
    ],
    "misjudgment_draw_as_win": [
      "You have seized the opposition on b5 against b7, but since the b6-pawn is on the knight file, you can only outflank to the a-file. How will Black's king respond on the c-file when your king steps to a6, a7, and a8? (Ref: Diagram 1-7)",
      "If you step forward to take close opposition, what happens when your own pawn on f3 (or f5) occupies the exact square your king needs on the next turn? Can you take distant opposition on the h-file instead? (Ref: Neustadtl 1890, Diagram 1-8; Mattison 1918, Diagram 1-9)"
    ],
    "tragicomedy_reference": "Yates-Tartakower (Bad Homburg 1927, Diagram 1-12), Yusupov-Ljubojevic (Linares 1992, Diagram 1-13), and Kachiani-Maric (Kishinev izt 1995, Diagram 1-180)."
  }
}
```

---

### 2.3. Corresponding Squares, Mined Squares & Triangulation (Chapter 1)

```json
{
  "rule_id": "SPEC_03_CORRESPONDING_SQUARES_MINED_TRIANGULATION",
  "name": "Mined Squares, Triangulation, and Correspondence Network Specification",
  "source_reference": {
    "chapter": "Chapter 1: Pawn Endgames",
    "sections": ["Mined Squares", "Triangulation", "Other Cases of Correspondence"],
    "pages": [29, 30, 31, 32, 35, 36, 37, 38, 41, 42, 43, 44],
    "diagrams": ["1-19", "1-20", "1-21", "1-22", "1-27", "1-28", "1-29", "1-30", "1-31", "1-35", "1-36", "1-37"]
  },
  "component_targets": ["Comp_2", "Comp_3", "Comp_4"],
  "epistemic_status": {
    "source_derived_rule": "Mined squares are a single pair of corresponding squares of reciprocal zugzwang: whichever king steps onto its mined square first falls into zugzwang. Triangulation is a 3-move king maneuver that loses one tempo to pass the move to the opponent; it works when the stronger side's king has two connected waiting squares adjacent to the base correspondence square while the defending king has only one (or two disconnected squares, as in Fahrni-Alapin 1-29 where White has c4-d4 connected and Black has b8 and d8 disconnected). In complex correspondence networks (Grigoriev 1-35, 1-36; Gulko-Short 1-37), there is no universal mathematical formula; instead, correspondence is derived by identifying key squares, finding base reciprocal zugzwang pairs, and applying the adjoining-squares (neighborhood) principle. When correspondence requires ceding direct opposition to maintain corresponding squares, Dvoretsky defines this as 'anti-opposition'.",
    "proposed_engineering_interpretation": "Represent correspondence as a bipartite graph G = (V_W, V_B, E_corr). Base edges E_0 are direct reciprocal zugzwang pairs (mined squares). Iteratively add edge (u, v) to E_corr if for every neighbor u' of u in V_W, v has a legal neighbor v' in V_B such that (u', v') in E_corr. Triangulation is triggered when there exist u_1, u_2, u_3 in V_W forming a 3-cycle (all mutually adjacent) that map to a bipartite subgraph in V_B containing no 3-cycle (no odd cycle).",
    "unsupported_or_unknown_fields": {
      "closed_form_algebraic_formula_for_arbitrary_corresponding_squares": "unknown"
    }
  },
  "comp_2_tabiya_anchor": {
    "material_signature": "K+Ps vs K+Ps (Blocked/Maneuvering Pawn Endgames)",
    "symbolic_piece_placement_predicates": {
      "untouchable_pawns_draw_anchor_1_19": "P_W == {(2,5), (7,4)} && P_B == {(3,5), (7,5)} && s_KW in {(2,3), (3,3), (4,3)} && s_KB in {(1,7), (2,7), (3,7)}",
      "fahrni_alapin_win_anchor_1_29": "P_W == {(1,5), (3,6)} && P_B == {(1,6)} && s_KW in {(4,5), (3,4), (4,4)} && s_KB in {(3,8), (4,8)}",
      "anti_opposition_draw_anchor_1_35": "P_W == {(3,2), (4,3)} && P_B == {(3,3)} && ((s_KW == (5,1) && s_KB == (6,3) && STM == 'W') || (s_KW == (4,1) && s_KB == (5,3) && STM == 'W'))"
    },
    "terminal_evaluation": {
      "untouchable_pawns_draw_anchor_1_19": "DRAW",
      "fahrni_alapin_win_anchor_1_29": "WIN",
      "anti_opposition_draw_anchor_1_35": "DRAW"
    },
    "horizon_compression_trigger": "Terminate search upon reaching a verified base reciprocal zugzwang pair (mined squares) or a triangulation entry node (such as Fahrni-Alapin 1-29 or Yudasin-Osnos 1-31)."
  },
  "comp_3_counting_algorithm": {
    "algorithm_type": "CORRESPONDENCE_NETWORK_PROPAGATION",
    "step_by_step_procedure": [
      "Step 1: Identify the primary invasion threats (key squares) on both wings (e.g., e2/f2 and b3 in Diagram 1-35; d6/d8 and c5/c7 in Diagram 1-29; g4-g5 vs key square d5 in Diagram 1-30).",
      "Step 2: Establish the base pairs of reciprocal zugzwang ('mined squares') where neither king can advance or attack without losing.",
      "Step 3: Apply the Adjoining-Squares (Neighborhood) Principle: if square u_W borders base squares {x_1, x_2}, then its corresponding square v_B must border the corresponding base squares {y_1, y_2}.",
      "Step 4: Check for Triangulation / Asymmetry: if White possesses two mutually adjacent squares (e.g., c4 and d4 in 1-29, or e3 and f3 in 1-30) that both border the base correspondence squares, whereas Black's corresponding squares (b8 and d8 in 1-29, or only d7 in 1-30) are not mutually adjacent, execute a 3-step triangle with the king to pass the move.",
      "Step 5: Note that any pawn move alters the pawn structure and invalidates the current correspondence network, requiring a recalculation of key squares (Diagram 1-30)."
    ],
    "decision_threshold": "Attacker wins if the correspondence graph contains an asymmetric 3-cycle (triangulation) or if the defender cannot reach the unique corresponding square on their turn (e.g., Black cannot step to f7 in Diagram 1-36)."
  },
  "comp_4_socratic_prompts": {
    "misjudgment_win_as_draw": [
      "You offered or accepted a draw thinking this is a fortress, but compare the squares behind the kings: White has two connected squares (c4 and d4, or e2 and f2) while Black's corresponding squares are disconnected. How can you use a 3-move king triangle to hand the move to your opponent? (Ref: Fahrni-Alapin 1912, Diagram 1-29; Yudasin-Osnos 1987, Diagram 1-31)",
      "When your king retreats one rank to g2, which three squares can it step to next, and is there any single legal square from which the defending king can match all three? (Ref: Grigoriev 1922, Diagram 1-36)"
    ],
    "misjudgment_draw_as_win": [
      "Why did you step onto the mined square first (or take direct vertical opposition on e3) without checking the queenside correspondence packet a2/b4, b1/c5, c1/d4, d1/e3, e1/f3? Does direct opposition put your opponent in zugzwang here, or yourself? (Ref: Grigoriev 1921, Diagram 1-35; Alekhine-Yates 1910, Diagram 1-22)"
    ],
    "tragicomedy_reference": "Kobese-Tu Hoang Thai (Yerevan Olympiad 1996, Diagram 1-23) and Yudasin-Osnos (Leningrad 1987, Diagram 1-31)."
  }
}
```

---

### 2.4. Rule of the Square, Floating Square & Réti's Idea (Chapter 1)

```json
{
  "rule_id": "SPEC_04_SQUARE_FLOATING_SQUARE_RETI",
  "name": "Rule of the Square, Studenecki's Floating Square, and Reti's Dual-Threat Algorithm",
  "source_reference": {
    "chapter": "Chapter 1: Pawn Endgames",
    "sections": ["The Rule of the Square", "Obstacles in the Path of the King", "Reti's Idea", "The Floating Square"],
    "pages": [46, 47, 48, 49, 50, 51, 52, 54, 55, 56],
    "diagrams": ["1-40", "1-41", "1-42", "1-44", "1-45", "1-46", "1-47", "1-48", "1-52", "1-53", "1-54", "1-55", "1-56"]
  },
  "component_targets": ["Comp_2", "Comp_3", "Comp_4"],
  "epistemic_status": {
    "source_derived_rule": "Rule of the Square: A lone passed pawn is caught by the defending king iff the king stands within the square of side length (8 - r_P) or can enter it on its turn (for a pawn on the 2nd rank, the square is constructed from the 3rd rank). Friendly pawns or pieces on the king's path act as obstacles that can cost tempi and prevent catching the pawn. Reti's Idea: A king outside the square by 1 or 2 tempi can still save the game by moving diagonally to 'chase two birds at once'—pursuing the enemy passed pawn while simultaneously approaching its own passed pawn (or threatening mate/promotion). Studenecki's Floating Square Rule (1939): Against two separated passed pawns on the same rank, construct a square with two corners on the pawns. If this square reaches the edge of the board (the 8th/1st rank), one pawn promotes regardless of side to move. If the square does not reach the edge, the defending king holds the pawns; specifically, if there are exactly two files between the pawns, the king captures both pawns, whereas if the distance is greater, the king only prevents their advance.",
    "proposed_engineering_interpretation": "For a single White pawn at (f_P, r_P), effective rank r_eff = max(3, r_P). Defending king catches iff d_inf(s_KB, (f_P, 8)) <= (8 - r_eff) + (1 if STM == 'B' else 0), assuming an unobstructed shortest path. For two separated White pawns on the same rank r_P1 == r_P2 == r with file separation delta_f = abs(f_1 - f_2), the floating square reaches the 8th rank iff r + delta_f >= 8.",
    "unsupported_or_unknown_fields": {}
  },
  "comp_2_tabiya_anchor": {
    "material_signature": "K vs P(s) or K+P vs K+P",
    "symbolic_piece_placement_predicates": {
      "rule_of_square_draw_anchor": "P_W == {(f_P, r_P)} && P_B == {} && d_inf(s_KB, (f_P, 8)) <= (8 - max(3, r_P) + (1 if STM == 'B' else 0))",
      "floating_square_promotion_win_anchor": "P_W == {(f_1, r), (f_2, r)} && r + abs(f_1 - f_2) >= 8 && d_inf(s_KB, (f_1, r)) > 1 && d_inf(s_KB, (f_2, r)) > 1",
      "floating_square_two_files_apart_loss_anchor": "P_W == {(f_1, r), (f_2, r)} && abs(f_1 - f_2) == 3 && r + 3 < 8 && f_KB >= min(f_1, f_2) && f_KB <= max(f_1, f_2) && r_KB > r",
      "floating_square_hold_draw_anchor": "P_W == {(f_1, r), (f_2, r)} && abs(f_1 - f_2) > 3 && r + abs(f_1 - f_2) < 8 && f_KB >= min(f_1, f_2) && f_KB <= max(f_1, f_2) && r_KB > r"
    },
    "terminal_evaluation": {
      "rule_of_square_draw_anchor": "DRAW",
      "floating_square_promotion_win_anchor": "WIN",
      "floating_square_two_files_apart_loss_anchor": "LOSS_OF_BOTH_PAWNS",
      "floating_square_hold_draw_anchor": "DRAW_HOLD_ONLY"
    },
    "horizon_compression_trigger": "Immediately evaluate separated passed pawns on the same rank via the Floating Square inequality r + abs(f_1 - f_2) >= 8 without calculating individual pawn pushes."
  },
  "comp_3_counting_algorithm": {
    "algorithm_type": "GEOMETRIC_BOUNDING_BOX_AND_DUAL_THREAT_TEMPO_RECOVERY",
    "step_by_step_procedure": [
      "Step 1 (Single Passed Pawn): Set r_eff = max(3, r_P). Compute pawn steps to promotion S_P = 8 - r_eff. Compute defending king steps to promotion square S_K = max(abs(f_KB - f_P), 8 - r_KB). Add +1 to S_K for each friendly pawn obstructing the king's diagonal/orthogonal path (Diagram 1-41, 1-43).",
      "Step 2 (Reti Dual-Threat Check): If S_K - S_P == 1 or 2 (king is 1 or 2 tempi outside the square), check whether the defending king has a diagonal path that simultaneously reduces d_inf to the enemy pawn's promotion square AND reduces d_inf to key squares of its own passed pawn (Diagrams 1-44, 1-45). Count how many tempi the opponent must spend capturing or stopping the counter-threat.",
      "Step 3 (Floating Square for Two Separated Pawns): When two passed pawns stand on the same rank r (or after calculating the moves required to align them on rank r), compute file distance delta_f = abs(f_1 - f_2). Check if r + delta_f >= 8.",
      "Step 4: If r + delta_f >= 8, terminate calculation: one pawn queens. If r + delta_f < 8 and delta_f == 3 (two files between pawns), both pawns are lost (Diagram 1-53, 1-55). If r + delta_f < 8 and delta_f >= 4, the king holds both pawns but cannot capture them without zugzwang."
    ],
    "decision_threshold": "Single pawn promotes iff S_P < S_K (with White to move) and no Reti dual-purpose diagonal exists. Separated pawns on rank r promote iff r + abs(f_1 - f_2) >= 8."
  },
  "comp_4_socratic_prompts": {
    "misjudgment_win_as_draw": [
      "Your king is two tempi outside the square of the enemy passed pawn, so a direct chase fails. Is there a diagonal route where each king step chases the enemy pawn while simultaneously threatening to support your own pawn? (Ref: Reti 1921, Diagram 1-44; Prokes 1947, Diagram 1-45; Lasker-Tarrasch 1914, Diagram 1-48)",
      "Construct the 'floating square' using your two separated passed pawns as corners. Does that square touch or cross the 8th rank, or are the pawns separated by only two files short of the edge? (Ref: Studenecki 1939, Diagrams 1-52, 1-53; Khalifman-Belikov 1992, Diagram 1-55)"
    ],
    "misjudgment_draw_as_win": [
      "Before trading rooks or queens into this pawn race, check the floating square of your opponent's separated pawns on d4 and g4: does their square reach the first rank, and where will the enemy king stand to stop both of your pawns? (Ref: Stoltz-Nimzovitch 1928, Diagram 1-56; Yates-Marshall 1929, Diagram 1-47)"
    ],
    "tragicomedy_reference": "Yates-Marshall (Karlsbad 1929, Diagram 1-47), Lasker-Tarrasch (St. Petersburg 1914, Diagram 1-48), and Stoltz-Nimzovitch (Berlin 1928, Diagram 1-56)."
  }
}
```

---

### 2.5. Dvoretsky's Modification of Bähr's Rule (Chapter 1)

```json
{
  "rule_id": "SPEC_05_BAHR_DVORETSKY_ROOK_PAWN_COUNTING",
  "name": "Dvoretsky's Tempo-Counting Algorithm for Blocked Rook Pawns with an Extra Wing Pawn",
  "source_reference": {
    "chapter": "Chapter 1: Pawn Endgames",
    "sections": ["Two Rook Pawns with an Extra Pawn on the Opposite Wing"],
    "pages": [103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113],
    "diagrams": ["1-129", "1-130", "1-131", "1-132", "1-133", "1-134", "1-135", "1-136", "1-138", "1-139", "1-140", "1-141", "1-142"]
  },
  "component_targets": ["Comp_2", "Comp_3", "Comp_4"],
  "epistemic_status": {
    "source_derived_rule": "In endgames with two mutually blocked rook pawns on one wing (e.g., a-file) and an extra passed pawn for the stronger side on the other wing (d-, e-, f-, g-, or h-file), the stronger side's plan is to sacrifice the extra pawn to decoy the defending king, capture the enemy rook pawn, and queen; the defender's plan is to capture the extra pawn and rush the king back to c8 (or f8) to trap the attacking king in the corner. Exclusions: (a) positions where the stronger side wins even without the rook pawns, and (b) positions with a close, unadvanced center pawn where the defending king can attack the rook pawn directly. Rule 1: If the stronger side's rook pawn has crossed the middle of the board (e.g., White Pa5 vs Black Pa6), White always wins. Rule 2: Define the 'Normal' position (which is a DRAW): White's king stands next to its extra passed pawn (and cannot step in front of it), the blocked rook pawns are separated by the midline (White Pa4 vs Black Pa5), and Black's king can reach c8 without loss of time because White's passed pawn stands on or has crossed the key diagonal h3-c8. Rule 3 (Tempo Count): Each square the extra passed pawn stands behind the h3-c8 diagonal adds +1 tempo for White. If White's king stands in front of the passed pawn rather than beside it, add +1 tempo for White (Exception: if the passed pawn is an h-pawn and White's king is in front of it on the h-file, but Black's king boxes White's king in on the g-file, this +1 bonus is canceled—unless the h-pawn is still on its starting square h2 with Black to move, which loses for Black). Each square the blocked queenside rook pawns stand behind the 'Normal' a4/a5 position adds +1 tempo for Black (a3/a4 = +1; a2/a3 = +2). White wins if and only if the net tempo count is strictly in White's favor.",
    "proposed_engineering_interpretation": "For White (with blocked a-pawns at r_Wa and r_Ba = r_Wa + 1, and extra passed pawn at (f_P, r_P) where f_P in [4..8] after kingside contact): define diag_rank(f) = 11 - f (representing the h3-c8 diagonal: d7=7, e6=6, f5=5, g4=4, h3=3). Check r_Wa >= 5 -> return WIN. Otherwise, compute T_W = max(0, diag_rank(f_P) - r_P) + (1 if r_KW > r_P and not boxed_in_on_rook_file else 0). Compute T_B = 4 - r_Wa. Return WIN iff T_W > T_B, else DRAW.",
    "unsupported_or_unknown_fields": {
      "non_calculative_heuristic_when_extra_pawn_is_unadvanced_center_pawn_attacked_on_rook_file": "unknown (source explicitly states calculation is required)"
    }
  },
  "comp_2_tabiya_anchor": {
    "material_signature": "K+2P vs K+P (Blocked Rook Pawns + Extra Passed Pawn on Opposite Wing)",
    "symbolic_piece_placement_predicates": {
      "rule_1_midline_crossed_win_anchor": "f_Wa == 1 && f_Ba == 1 && r_Ba == r_Wa + 1 && r_Wa >= 5 && f_P >= 4",
      "normal_position_draw_anchor": "f_Wa == 1 && r_Wa == 4 && f_Ba == 1 && r_Ba == 5 && f_P >= 4 && r_P == (11 - f_P) && r_KW == r_P && abs(f_KW - f_P) == 1 && d_inf(s_KB, (f_P, r_P)) == 1",
      "tempo_count_win_anchor": "f_Wa == 1 && r_Wa <= 4 && f_Ba == 1 && r_Ba == r_Wa + 1 && f_P >= 4 && (max(0, (11 - f_P) - r_P) + (1 if (r_KW > r_P && !(f_P == 8 && f_KW == 8 && f_KB == 7)) else 0)) > (4 - r_Wa)",
      "tempo_count_draw_anchor": "f_Wa == 1 && r_Wa <= 4 && f_Ba == 1 && r_Ba == r_Wa + 1 && f_P >= 4 && (max(0, (11 - f_P) - r_P) + (1 if (r_KW > r_P && !(f_P == 8 && f_KW == 8 && f_KB == 7)) else 0)) <= (4 - r_Wa) && !(f_P == 8 && r_P == 2 && f_KW == 8 && f_KB == 7 && STM == 'B')"
    },
    "terminal_evaluation": {
      "rule_1_midline_crossed_win_anchor": "WIN",
      "normal_position_draw_anchor": "DRAW",
      "tempo_count_win_anchor": "WIN",
      "tempo_count_draw_anchor": "DRAW"
    },
    "horizon_compression_trigger": "As soon as a bishop, rook, or multi-pawn endgame liquidates into blocked rook pawns plus a single passed pawn on the other wing (as in Privorotsky-Petersons 1-133 or Matanovic-Botvinnik 1-134/1-136), halt 12-move king-race calculations and evaluate instantaneously via the T_W vs T_B inequality."
  },
  "comp_3_counting_algorithm": {
    "algorithm_type": "DVORETSKY_DIAGONAL_TEMPO_BALANCE",
    "step_by_step_procedure": [
      "Step 1 (Check Midline Rule): Check if the stronger side's blocked rook pawn has crossed the midline (a5/h5 for White; a4/h4 for Black). If yes, terminate and output WIN (Diagram 1-129 with 1.a5!, 1-133 note, 1-140 note).",
      "Step 2 (Identify Key Diagonal): Project the key diagonal from the defending king's target trapping square (c8 for White's a-pawn, f8 for White's h-pawn; c1 for Black's a-pawn, f1 for Black's h-pawn). For White's a-pawn, the diagonal is c8-h3: squares d7, e6, f5, g4, h3.",
      "Step 3 (Count Attacker's Tempi T_W): Count how many ranks the extra passed pawn stands behind the key diagonal: add +1 for each square below the diagonal. Add +1 if the attacking king stands in front of the passed pawn rather than next to it.",
      "Step 4 (Check Rook-File Box-In Exception): If the extra passed pawn is an h-pawn and the attacking king is in front of it on the h-file, check if the defending king is on the g-file boxing it in. If boxed in (and pawn is not on h2 with defender to move), subtract the +1 king-in-front bonus (Diagrams 1-131, 1-132, 1-138).",
      "Step 5 (Count Defender's Tempi T_B): Compare the blocked rook pawns to the 'Normal' midline-straddling configuration (a4/a5). Add +1 tempo for the defender for each rank the blocked pair is shifted back toward the attacker's 1st rank (a3/a4 = +1; a2/a3 = +2).",
      "Step 6 (Compare Net Balance): Compare T_W and T_B. Attacker wins iff T_W > T_B; Defender draws iff T_W <= T_B."
    ],
    "decision_threshold": "T_W - T_B >= 1 for a Win; T_W - T_B <= 0 for a Draw."
  },
  "comp_4_socratic_prompts": {
    "misjudgment_win_as_draw": [
      "Before you step with your king next to your f3-pawn (which would drop your tempo count from 3 to 2), count the tempi using the h3-c8 diagonal: how many squares is your f3-pawn below f5, and how many extra tempi do you get for keeping your king in front of the pawn on e4? (Ref: Diagram 1-130)",
      "Why did you resign with your king on e2 and pawns on a4/a5 and h4/h5? If you march your king to d3-e4-f5 to box White's king in on the h-file, does White's king in front of the h-pawn still count for an extra tempo? (Ref: Colle-Grunfeld 1929, Diagram 1-138)"
    ],
    "misjudgment_draw_as_win": [
      "In this rook-and-knight endgame (Matanovic-Botvinnik), you avoided trading into the pawn endgame because it looked dangerous. Let's apply the tempo-counting rule after 8.gxh4+ Kxh4: Black's f5-pawn is one square above the c1-h6 diagonal (1 tempo for Black), so how can White use 9.Ke3! Kg3 10.Ke2 to force Black's pawn to f4 and reduce Black's tempo count to 0? (Ref: Matanovic-Botvinnik 1969, Diagrams 1-134 to 1-136)",
      "Why did you capture on f3 with 2.gxf3+?? instead of playing 2.g3!? After 2...Kh3!, where is Black's king relative to the f-pawn, and where is the f4-pawn relative to the c1-h6 diagonal? (Ref: Winants-L. Hansen 1994, Diagram 1-139)"
    ],
    "tragicomedy_reference": "Matanovic-Botvinnik (Belgrade 1969, Diagrams 1-134 to 1-137), Colle-Grunfeld (Karlsbad 1929, Diagram 1-138), and Winants-L. Hansen (Wijk aan Zee 1994, Diagram 1-139)."
  }
}
```

---

### 2.6. Steinitz's Rule, Maizelis Position & Rook-Pawn Fortresses (Chapter 1)

```json
{
  "rule_id": "SPEC_06_ROOK_PAWN_FORTRESSES_STEINITZ_MAIZELIS",
  "name": "Steinitz's Rule, g+h vs h, f+h vs h, and the Maizelis Reciprocal Zugzwang Tabiya",
  "source_reference": {
    "chapter": "Chapter 1: Pawn Endgames",
    "sections": ["Stalemate", "The Stalemate Refuge", "Semi-Stalemate", "Steinitz's Rule", "The g- and h-pawns vs. the h-pawn", "The f- and h-pawns vs. the h-pawn"],
    "pages": [129, 130, 134, 143, 144, 145, 146, 147, 148, 149, 150, 151, 152, 153],
    "diagrams": ["1-166", "1-167", "1-168", "1-172", "1-185", "1-187", "1-188", "1-189", "1-190", "1-191", "1-192", "1-193", "1-194", "1-195", "1-196", "1-197"]
  },
  "component_targets": ["Comp_2", "Comp_3", "Comp_4"],
  "epistemic_status": {
    "source_derived_rule": "Steinitz's Rule: Pawns stand best on their original 2nd/7th rank squares because they retain the option of advancing one or two squares to control zugzwang parity. In g- and h-pawns vs. h-pawn on its starting square h7 (Diagram 1-187), the attacker wins only by invading h6 with the king AND keeping at least one pawn on the 2nd rank so it can choose 1 or 2 steps to match Kg8/Kh8. When the defender's pawn is on g7 and h6 (Reti-Mandler 1-188), anti-opposition governs while the pawn is on g7, and direct opposition governs once the pawn advances to g6. In f- and h-pawns vs. h-pawn, if the attacker's rook pawn is still on its starting square, the attacker always wins via Steinitz's Rule (1-191). If the rook pawn has advanced, the key theoretical anchor is the Maizelis Position (Diagram 1-192: Black Ke4, Pf5, Ph4 vs White Ke2, Ph2), which is reciprocal zugzwang: White to move loses (via 3.Kf2 Kd3!! 4.Kf3 h3! and backward outflanking Kd2-e1-f1-g1); Black to move only draws. In approaching this tabiya (Vaganian-Sunye Neto 1-193), when Black's king steps to the 4th rank, White must take direct opposition if Black's h-pawn is on h6 or h4, and anti-opposition if Black's h-pawn is on h5.",
    "proposed_engineering_interpretation": "Encode Steinitz's Rule as a boolean parity flexibility flag flex_tempo = (r_P == 2 for White, r_P == 7 for Black). Encode the Maizelis tabiya and Vaganian-Sunye Neto correspondence switch as a parity function of the h-pawn rank r_hB in {4, 5, 6}: target_opposition = (r_hB % 2 == 0) ? 'DIRECT_OPPOSITION' : 'ANTI_OPPOSITION'.",
    "unsupported_or_unknown_fields": {}
  },
  "comp_2_tabiya_anchor": {
    "material_signature": "K+2P (g+h or f+h) vs K+P (h or g)",
    "symbolic_piece_placement_predicates": {
      "gh_vs_h7_draw_anchor_1_187": "P_W == {(7,4), (8,2)} && P_B == {(8,7)} && s_KW == (7,5) && s_KB == (7,7) && STM == 'W'",
      "gh_vs_h7_win_anchor_1_187": "P_W == {(7,4), (8,2)} && P_B == {(8,7)} && ((s_KW == (7,5) && s_KB == (7,7) && STM == 'B') || (s_KW == (8,6) && exists(p in P_W : r_p == 2)))",
      "maizelis_f_h_vs_h_tabiya_1_192": "P_W == {(8,2)} && P_B == {(6,5), (8,4)} && s_KW == (5,2) && s_KB == (5,4)",
      "stalemate_refuge_a5_c5_1_166": "P_W == {(1,4), (2,3)} && P_B == {(1,6), (2,4), (3,4), (3,5)} && s_KW == (4,6) && s_KB == (1,5)"
    },
    "terminal_evaluation": {
      "gh_vs_h7_draw_anchor_1_187": "DRAW",
      "gh_vs_h7_win_anchor_1_187": "WIN",
      "maizelis_f_h_vs_h_tabiya_1_192": "RECIPROCAL_ZUGZWANG (STM == 'W' ? BLACK_WINS : DRAW)",
      "stalemate_refuge_a5_c5_1_166": "DRAW"
    },
    "horizon_compression_trigger": "When evaluating pawn liquidations into f+h vs h or g+h vs h (such as Fine/Maizelis Diagram 1-194), compress the entire endgame into the Maizelis reciprocal zugzwang anchor (Ke4, Pf5, Ph4 vs Ke2, Ph2) or the h6-invasion + 2nd-rank reserve-option predicate."
  },
  "comp_3_counting_algorithm": {
    "algorithm_type": "PAWN_RANK_PARITY_AND_CORRESPONDENCE_SWITCH",
    "step_by_step_procedure": [
      "Step 1 (Check Starting Square / Steinitz's Rule): In g+h vs h or f+h vs h, check if the attacker's h-pawn (or g-pawn) is still on its starting rank (2nd for White, 7th for Black). If it has already left the starting rank before the king invades h6 (in g+h vs h7) or e3 (in f+h vs h2), flag that the 1-or-2-square parity switch is lost.",
      "Step 2 (g+h vs g7/h6 Switch - Reti/Mandler 1-188): Check the defender's g-pawn rank. While the pawn stands on g7, maintain anti-opposition (cede direct opposition); the instant the pawn advances to g6, switch to seizing direct/distant opposition.",
      "Step 3 (f+h vs h2 Switch - Vaganian/Sunye Neto 1-193): Check the attacker's h-pawn rank (h6, h5, or h4). Whenever the attacking king steps onto the 4th rank (f4 or g4), the defender must step to the 2nd rank (f2 or g2) to take direct opposition if the pawn is on h6 or h4, and anti-opposition if the pawn is on h5.",
      "Step 4 (Transition from Outside Passed Pawn - Fine/Maizelis 1-194): Before trading a protected passed pawn for an outside passed pawn to enter f+h vs h, force a preliminary kingside pawn exchange (3.h5! gxh5) so that after capturing the f5-pawn, the attacker reaches the Maizelis tabiya with the defender to move (7.Kc6! Kf7 8.Kd7! Kf8 9.Kd6!!)."
    ],
    "decision_threshold": "Attacker wins in Maizelis-type f+h vs h iff they reach (K_att = e4, P_att = f5, h4 vs K_def = e2, P_def = h2) with Defender to move, OR if the attacker's h-pawn is still on h7 when the king reaches e3."
  },
  "comp_4_socratic_prompts": {
    "misjudgment_win_as_draw": [
      "Before trading your e5-pawn for Black's a-pawn, what happens if you first undermine the kingside with 3.h5! gxh5 and then maneuver your king via d7 and d6 so that after Kxf5 h4 gxh4, Black cannot step to e7? (Ref: Fine/Maizelis, Diagrams 1-194, 1-195)",
      "Why did you play 1.Kg5?? instead of 1.Kxf5! immediately to reach the Maizelis reciprocal zugzwang with Black to move? (Ref: Azmaiparashvili-Eolian 1979, Diagram 1-197)"
    ],
    "misjudgment_draw_as_win": [
      "You resigned after Black reached the Maizelis position, but how could you have prevented it on move 1? When Black's pawn is on h5, should your king meet Black's king on the 4th rank with direct opposition or anti-opposition? (Ref: Vaganian-Sunye Neto 1979, Diagram 1-193)",
      "Why did you push both black pawns off their starting squares with 1...Ke4?? before your king reached h3? Without a pawn on the 7th rank to choose between a 1-square or 2-square advance, how can you put White's king in zugzwang on g1/h1? (Ref: Marshall-Schlechter 1911, Diagram 1-189)"
    ],
    "tragicomedy_reference": "Marshall-Schlechter (San Sebastian 1911, Diagram 1-189), Chiburdanidze-Watson (Brussels 1987, Diagram 1-190), Vaganian-Sunye Neto (Rio de Janeiro izt 1979, Diagram 1-193), and Azmaiparashvili-Eolian (USSR ch tt 1979, Diagram 1-197)."
  }
}
```

---

### 2.7. Queen vs. Pawn on the 7th Rank & Pawn Races (Chapter 1 & Chapter 12)

```json
{
  "rule_id": "SPEC_07_QUEEN_VS_PAWNS_AND_RACES",
  "name": "Queen vs. Penultimate-Rank Pawn and Pawn-Race Terminal Anchors",
  "source_reference": {
    "chapter": "Chapter 1: Pawn Endgames & Chapter 12: Queen Endgames",
    "sections": ["Queen vs. Pawns", "Knight or Center Pawn", "Rook or Bishop Pawn", "Pawn Races", "Queen and Pawn vs. Queen"],
    "pages": [60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 613, 614, 615, 616],
    "diagrams": ["1-62", "1-63", "1-64", "1-65", "1-66", "1-67", "1-68", "1-69", "1-72", "1-73", "1-74", "1-75", "12-1", "12-2", "12-3", "12-4"]
  },
  "component_targets": ["Comp_2", "Comp_3", "Comp_4"],
  "epistemic_status": {
    "source_derived_rule": "When a pawn race results in Queen vs. 1 Pawn on the penultimate rank (2nd rank for Black, 7th for White) supported by its king: (1) Against a Center or Knight Pawn (d-, e-, b-, or g-pawn), the Queen generally wins by using checks and threats against the pawn to force the defending king in front of the pawn, then using that gained tempo to bring the attacking king closer, repeating until the pawn is won (exceptions: attacking king blocks the queen's checks on c7/c6/c5 in 1-62, or extra pawns block checks on the rook file as in 1-63). (2) Against a Rook or Bishop Pawn (a-, h-, c-, or f-pawn), this algorithm fails due to stalemate defenses (king hides on a1/h1 for a rook pawn, or goes to a1/h1 allowing capture of the c2/f2 bishop pawn for stalemate, 1-64). The Queen wins against a rook or bishop pawn only if the attacking king is close enough to weave a mating net or force the defending king across the promotion square (1-64 note, 1-65). Dvoretsky explicitly declines to reproduce exhaustive 'winning zone' tables for the king against rook/bishop pawns. In general Pawn Races (pp. 67-68), seven terminal outcomes govern the race: (1) one rook pawn promotes and covers the other rook pawn's queening square, (2) one pawn queens with check, (3) transition to Queen vs. Pawn(s) on the 7th, (4) skewer check winning the newly promoted queen, (5) mate, (6) forced queen exchange into a new pawn endgame, or (7) a full Queen endgame.",
    "proposed_engineering_interpretation": "Classify pawn file f_P at promotion minus 1 ply: if f_P in {2, 4, 5, 7} and no line-obstruction predicate holds, evaluate Q vs P on 7th/2nd as WIN. If f_P in {1, 3, 6, 8}, check king proximity predicate: for a rook pawn at a2 with K_B in {a1, b1, b2}, White wins iff d_inf(s_KW, (2,3)) <= 1 (e.g., Kb5/Kb4/Kd3/Ke4 reaching b3/c2/d3 in time, 1-65); for a bishop pawn at c2 with K_B in {b2, a1, b1}, White wins iff d_inf(s_KW, (3,3)) <= 1 (or K_B is on d2 and must cross c1, giving +1 tempo, 1-64).",
    "unsupported_or_unknown_fields": {
      "exhaustive_king_winning_zone_lookup_tables_for_all_rook_and_bishop_pawn_configurations": "unknown (explicitly omitted by author on p. 62 in favor of calculating the concrete mechanism)"
    }
  },
  "comp_2_tabiya_anchor": {
    "material_signature": "Q vs P (on 7th/2nd rank) or Q+P vs Q",
    "symbolic_piece_placement_predicates": {
      "q_vs_center_or_knight_pawn_win_anchor": "f_P in {2, 4, 5, 7} && r_P == 2 && d_inf(s_KB, (f_P, 2)) == 1 && !king_obstructs_queen_checks",
      "q_vs_bishop_pawn_draw_anchor_1_64": "f_P in {3, 6} && r_P == 2 && s_KB in {(2,2), (1,1), (2,1), (7,2), (8,1), (7,1)} && d_inf(s_KW, (f_P, 2)) >= 3",
      "q_vs_rook_pawn_draw_anchor_1_65": "f_P in {1, 8} && r_P == 2 && d_inf(s_KB, (f_P, 1)) <= 1 && d_inf(s_KW, (f_P, 2)) >= 4",
      "q_vs_rook_or_bishop_pawn_close_king_win_anchor": "f_P in {1, 3, 6, 8} && r_P == 2 && d_inf(s_KW, (f_P, 3)) <= 2"
    },
    "terminal_evaluation": {
      "q_vs_center_or_knight_pawn_win_anchor": "WIN",
      "q_vs_bishop_pawn_draw_anchor_1_64": "DRAW",
      "q_vs_rook_pawn_draw_anchor_1_65": "DRAW",
      "q_vs_rook_or_bishop_pawn_close_king_win_anchor": "WIN"
    },
    "horizon_compression_trigger": "During pawn-race calculations, stop expanding as soon as one side queens and the other side's pawn reaches the 7th/2nd rank without check; evaluate via file class {b,d,e,g} (WIN) vs {a,c,f,h} (DRAW unless attacking king is within the mating zone)."
  },
  "comp_3_counting_algorithm": {
    "algorithm_type": "PAWN_RACE_PLY_DIFF_AND_CHECK_GEOMETRY",
    "step_by_step_procedure": [
      "Step 1: Count raw pawn moves to promotion for White (N_W) and Black (N_B), plus any forced king moves required to clear the path.",
      "Step 2: If N_W == N_B or N_W == N_B - 1, test the 7 terminal race conditions at the queening square: (a) Does the first queen control the opponent's queening square (e.g., a8-h1 diagonal for rook pawns, Diagram 1-73, 1-78)? (b) Does the first queen promote with check (Diagram 1-74, 1-75)? (c) If both queen, is there an immediate skewer check on the file, rank, or diagonal (1-74), or a forced queen trade (1-73)?",
      "Step 3: If one side promotes 1 tempo earlier (leaving the opponent's pawn on the 7th/2nd rank supported by its king), check the file of the lagging pawn: if {b, d, e, g}, evaluate as WIN for the Queen; if {a, c, f, h}, check how many king steps the Queen's king needs to reach a mating square (b3/c3/d3 for a2/c2) and whether the defending king must cross the queening square (c1/f1) to reach the corner, which grants the attacker +1 extra king tempo (Diagram 1-64 note, Timman 1-66, Indjic-Volodin 1-68)."
    ],
    "decision_threshold": "1-tempo race advantage wins unconditionally if the lagging pawn is on {b, d, e, g}, or if the first pawn queens with check; if the lagging pawn is on {a, c, f, h}, it draws unless the attacking king is within 1-2 steps of the mating net."
  },
  "comp_4_socratic_prompts": {
    "misjudgment_win_as_draw": [
      "In this pawn race, if you push your pawn immediately, both pawns queen or the enemy king catches yours. How can you use your king to 'shoulder' the enemy king or decoy it onto a square where your pawn promotes with check? (Ref: Grigoriev 1928, Diagram 1-75; Ljubojevic-Browne 1972, Diagram 1-76)",
      "Before trading rooks and letting Black promote first to a Queen against your a7-pawn, notice that Black's king on e5 is close enough to weave a mating net. How can you first check the black king further away with 1.Rh5+! e6 2.Rh6+! before capturing on h2? (Ref: Indjic-Volodin 2024, Diagram 1-68)"
    ],
    "misjudgment_draw_as_win": [
      "You entered a pawn race where your pawn queens one tempo before White's c-pawn (or a-pawn), reaching Queen vs. Bishop/Rook Pawn on the 7th rank. Why doesn't the standard step-by-step queen-checking algorithm work against a c-pawn or a-pawn when the enemy king can hide in the corner for stalemate? (Ref: Diagrams 1-64, 1-65; Timman 1988, Diagram 1-72)",
      "Why did you capture on g2 and allow Black's queen and king to mate you on the queenside, instead of keeping your bishop on b7 to shield your king? (Ref: Bologan-Vokac 1993, Diagram 1-69)"
    ],
    "tragicomedy_reference": "Bologan-Vokac (Ostrava 1993, Diagram 1-69), Ljubojevic-Browne (Amsterdam 1972, Diagram 1-76), Mohr-Conquest (Gausdal 1989, Diagram 1-77), and Gavrikov-Kharitonov (Sverdlovsk 1984, Diagram 1-78)."
  }
}
```

---

### 2.8. King Bodychecks (Shouldering), Zigzags & Pendulum (Chapters 1, 8, 9)

```json
{
  "rule_id": "SPEC_08_KING_BODYCHECK_SHOULDERING_AND_ROUTES",
  "name": "King Bodycheck (Shouldering), Zigzag Routes, and Pendulum Defense",
  "source_reference": {
    "chapter": "Chapter 1: Pawn Endgames, Chapter 8: Rook vs. Pawns, Chapter 9: Rook Endgames",
    "sections": ["The King Routes", "Zigzag", "The Pendulum", "Shouldering", "Both Sides Have Passed Pawns"],
    "pages": [82, 83, 84, 85, 86, 87, 88, 89, 330, 331, 336, 406, 421, 422, 423, 424],
    "diagrams": ["1-63", "1-75", "1-93", "1-94", "1-95", "1-96", "1-97", "1-98", "1-99", "1-100", "1-101", "8-8", "8-9", "8-13", "8-17", "8-18", "8-20", "9-104", "9-105", "9-109", "9-111"]
  },
  "component_targets": ["Comp_2", "Comp_3", "Comp_4"],
  "epistemic_status": {
    "source_derived_rule": "On the chessboard, a straight line is not the shortest distance between two squares; a diagonal or broken-line path ('zigzag') takes the exact same number of tempi as a straight orthogonal path. Three core king-route techniques govern races: (1) Shouldering (also called a 'bodycheck'): choosing a diagonal or intercepting route for the king that physically blocks the enemy king's path to a key sector of the board while simultaneously approaching one's own objective (e.g., Schlage-Ahues 1-99, Moravec 1-100, Alekhine-Bogoljubow 8-13, Hansen-Ju 8-18, Radjabov-Bruzon 9-105, Debray-Prie 9-111). (2) Zigzag: following a broken-line diagonal path to avoid a pawn check (Grigoriev 1-93) or to avoid stepping onto a square where the enemy pawn promotes with check (Moravec 1-94). (3) The Pendulum: oscillating the king between two squares (e.g., g3 and g2 in 1-97) to threaten capturing an enemy pawn if the opponent's king advances while maintaining readiness to enter the square or block the enemy king.",
    "proposed_engineering_interpretation": "For two points A = (f_A, r_A) and B = (f_B, r_B), any path of length d_inf(A, B) is a shortest path. When |r_A - r_B| > |f_A - f_B|, the king has slack file movements delta_slack = |r_A - r_B| - |f_A - f_B| that can be used at zero tempo cost to: (a) occupy squares at Chebyshev distance 1 from the enemy king to deny its forward/diagonal progress ('bodycheck/shouldering'), or (b) step off the promotion check lines (rank 8/1 or long diagonals) ('zigzag').",
    "unsupported_or_unknown_fields": {}
  },
  "comp_2_tabiya_anchor": {
    "material_signature": "K+P(s) vs K+P(s) or R+K vs K+P",
    "symbolic_piece_placement_predicates": {
      "schlage_ahues_shouldering_win_anchor_1_99": "P_W == {(1,6)} && P_B == {(1,7)} && s_KW == (4,5) && s_KB == (3,3)",
      "pendulum_draw_anchor_1_97": "P_W == {} && P_B == {(6,3)} && s_KW in {(7,2), (7,3)} && s_KB in {(5,2), (5,3)}",
      "rook_vs_pawn_bodycheck_draw_anchor_8_8": "P_B == {(1,2)} && s_KB == (1,3) && s_KW == (3,4) && f_RW >= 3 && STM == 'B'",
      "maizelis_rook_vs_pawn_bodycheck_draw_anchor_8_9": "P_B == {(1,6)} && s_KB == (3,5) && s_KW == (7,8) && s_RW == (8,8)"
    },
    "terminal_evaluation": {
      "schlage_ahues_shouldering_win_anchor_1_99": "WIN",
      "pendulum_draw_anchor_1_97": "DRAW",
      "rook_vs_pawn_bodycheck_draw_anchor_8_8": "DRAW",
      "maizelis_rook_vs_pawn_bodycheck_draw_anchor_8_9": "DRAW"
    },
    "horizon_compression_trigger": "When evaluating a transition from a rook-and-pawn race into R vs P (as in 8-13, 8-18, 9-105, 9-109, 9-111), check if the defending king can step to a bodycheck square (c5/d5/e4) that keeps the attacking king one step away from the pawn; if so, terminate and assign DRAW."
  },
  "comp_3_counting_algorithm": {
    "algorithm_type": "CHEBYSHEV_SLACK_PATH_OPTIMIZATION",
    "step_by_step_procedure": [
      "Step 1: Compute the primary target square T for your king (e.g., capturing a7 in 1-99, returning to c2 in 1-93, or approaching the enemy passed pawn in 8-13/8-18) and the minimum Chebyshev steps N = d_inf(s_K, T).",
      "Step 2: Enumerate all shortest paths of length N from s_K to T. Because diagonal moves change both file and rank simultaneously, identify the lateral slack (available diagonal deviations).",
      "Step 3 (Bodycheck/Shouldering Selection): Select the shortest path that passes through squares adjacent to the enemy king's path, forcing the enemy king to spend extra tempi detouring around your king's 3x3 control zone (e.g., 1.Ke6! Kc3 2.Kd5! in 1-99; 1...Ke4! in 8-13; 1.Kc4! Kf3 2.Kd5! in 8-18).",
      "Step 4 (Zigzag Selection): In mutual pawn races, check if a straight-line king path lands on a square checked by an intermediate pawn push (b5+ in 1-93) or on the same file/rank/diagonal as the enemy promotion square (f6 in 1-94). If so, deviate diagonally at zero tempo cost to avoid the check."
    ],
    "decision_threshold": "A bodycheck/shouldering maneuver changes the race outcome iff it forces the enemy king to deviate by >= 1 tempo from its shortest Chebyshev path while costing the bodychecking king 0 extra tempi."
  },
  "comp_4_socratic_prompts": {
    "misjudgment_win_as_draw": [
      "You marched your king straight to the a7-pawn via d6-c6-b7, which allowed Black's king to reach c7 and trap you in the corner. Since a diagonal path is just as fast as a straight line, what happens if your king steps to d5 instead of d6 to 'shoulder' Black's king away from c7? (Ref: Schlage-Ahues 1921, Diagram 1-99)",
      "Before you push your pawn to g8=Q and allow Black to trade rooks and bodycheck your king with Kd5!, how can you first use a rook move (1.Rc8! or 1.Rg5!) or an intermediate check (Rf8+! and Rg8!) to prevent the bodycheck? (Ref: Pancevski-Morrison 2013, Diagram 9-109; Debray-Prie 2014, Diagram 9-111)"
    ],
    "misjudgment_draw_as_win": [
      "You resigned thinking your king could not stop White's b-pawn, or you played 1.Kb4? instead of 1.Kc4! to bodycheck Black's king. What happens if your king steps toward the enemy king first (1...Ke4! or 1.Kc4! Kf3 2.Kd5!) to shoulder it away from the pawn? (Ref: Alekhine-Bogoljubow 1929, Diagram 8-13; Hansen-Ju 2022, Diagram 8-18)"
    ],
    "tragicomedy_reference": "Schlage-Ahues (Berlin 1921, Diagram 1-99), Rogers-Shirov (Groningen 1990, Diagram 1-101), Alekhine-Bogoljubow (WM 1929, Diagram 8-13), Hansen-Ju (Internet 2022, Diagram 8-18), and Debray-Prie (Montpellier 2014, Diagram 9-111)."
  }
}
```

---

### 2.9. Rook vs. Pawns: 4th/5th-Rank Cutoff, Underpromotion & Multi-Pawn Rules (Chapter 8 & Chapter 9)

```json
{
  "rule_id": "SPEC_09_ROOK_VS_PAWNS_CUTOFF_AND_UNDERPROMOTION",
  "name": "Rook vs. Pawns: Rank Cutoff, Knight Underpromotion, Connected & Separated Pawns",
  "source_reference": {
    "chapter": "Chapter 8: Rook versus Pawns & Chapter 9: Rook Endgames",
    "sections": ["Rook vs. One Pawn", "Moving Downstairs", "Cutting the King Off", "Pawn Promotion to a Knight", "Stalemate", "Outflanking", "Rook vs. Connected Pawns", "Rook vs. Separated Pawns", "Both Sides Have Passed Pawns"],
    "pages": [327, 328, 329, 330, 331, 339, 340, 346, 347, 420, 421],
    "diagrams": ["8-1", "8-2", "8-3", "8-4", "8-5", "8-6", "8-7", "8-10", "8-21", "8-22", "8-23", "8-33", "8-34", "9-102", "9-103", "9-104", "9-108", "9-110"]
  },
  "component_targets": ["Comp_2", "Comp_3", "Comp_4"],
  "epistemic_status": {
    "source_derived_rule": "(1) Cutting the King Off Along a Rank (8-2, 9-102, 9-103): If the rook cuts off the enemy king along the 5th rank (against a Black pawn on the 5th rank) or along the 4th rank (against a White pawn on the 2nd/3rd/4th rank, e.g., White Kf3, Pg6 vs Black Rc4, Kb1), the rook wins automatically regardless of where its own king stands, because a lone pawn cannot promote past the 3rd/6th rank without king support. (2) Underpromotion to a Knight & Stalemate (8-3 to 8-6): When a central, bishop, or knight pawn reaches the 2nd/7th rank supported by its king with the attacking king and rook adjacent, promoting to a knight with check (b1=N+!) draws provided the knight stays next to its king (separating the knight from the king, e.g., 4...Nb5? in 8-3, loses the knight). However, with a rook pawn (a2/h2, 8-4, 8-5), knight underpromotion loses to zugzwang (1.Kc4 a2 2.Kb3 a1=N+ 3.Kc3), so the defender can only draw via the Kb2-Kc1-Ka1 stalemate maneuver (8-6). (3) Connected Passed Pawns (8-21 to 8-23): Two connected passed pawns both on the 6th/3rd rank (or one on the 7th/2nd and one on the 5th/4th) beat a rook unless the pawn-side king on the edge is exposed to mating threats (8-21). The rook must be placed behind the more advanced pawn (8-23), and the pawns use 'changing the leader' (8-22) if the rook blocks one file. (4) Separated Passed Pawns (8-33, 8-34): If 4 files separate two passed pawns (e.g., b- and g-pawns on the 6th/3rd rank), a lone rook stops them without king help. If 3 or fewer files separate them (e.g., c- and g-pawns, or a- and e-pawns), the rook cannot stop them alone.",
    "proposed_engineering_interpretation": "Define rank_cutoff_win for White Rook vs Black Pawn at (f_P, r_P): r_RW == 5 && r_KB >= 6 && r_P >= 5 (or symmetrically for Black Rook vs White Pawn: r_RB == 4 && r_KW <= 3 && r_P <= 4). For R vs 2 Connected Pawns at (f_1, r_1) and (f_1 + 1, r_2) (Black): pawns win (or draw) iff (r_1 <= 3 && r_2 <= 3) || (min(r_1, r_2) == 2 && max(r_1, r_2) <= 4). For R vs 2 Separated Pawns at f_1, f_2: rook holds alone iff abs(f_1 - f_2) >= 5.",
    "unsupported_or_unknown_fields": {}
  },
  "comp_2_tabiya_anchor": {
    "material_signature": "R vs P, R vs 2P (Connected or Separated), or R+P vs R+P",
    "symbolic_piece_placement_predicates": {
      "fifth_or_fourth_rank_cutoff_win_anchor": "(r_RW == 5 && r_KB >= 6 && r_PB >= 5) || (r_RB == 4 && r_KW <= 3 && r_PW <= 4)",
      "knight_underpromotion_draw_anchor_8_3": "f_PB in {2, 3, 4, 5, 6, 7} && r_PB == 2 && d_inf(s_KB, (f_PB, 1)) == 1 && s_KW == (f_PB + 1, 3)",
      "rook_pawn_knight_underpromotion_loss_anchor_8_4": "f_PB in {1, 8} && r_PB == 2 && s_KB == (2,1) && s_KW == (2,3) && r_RW == 2",
      "connected_pawns_sixth_rank_win_or_draw_anchor": "abs(f_P1 - f_P2) == 1 && ((r_P1 <= 3 && r_P2 <= 3) || (min(r_P1, r_P2) == 2 && max(r_P1, r_P2) <= 4))",
      "separated_pawns_four_files_apart_hold_anchor_8_33": "abs(f_P1 - f_P2) >= 5 && r_P1 == 3 && r_P2 == 3 && r_RW == 1"
    },
    "terminal_evaluation": {
      "fifth_or_fourth_rank_cutoff_win_anchor": "WIN_FOR_ROOK",
      "knight_underpromotion_draw_anchor_8_3": "DRAW",
      "rook_pawn_knight_underpromotion_loss_anchor_8_4": "WIN_FOR_ROOK",
      "connected_pawns_sixth_rank_win_or_draw_anchor": "PAWNS_CANNOT_BE_STOPPED_BY_ROOK_ALONE",
      "separated_pawns_four_files_apart_hold_anchor_8_33": "DRAW_OR_WIN_FOR_ROOK"
    },
    "horizon_compression_trigger": "In R+P vs R+P races (such as Zhukova-Chelushkina 9-102 or Bwalya-Mwale 9-110), if one side can cut off the enemy king on the 4th/5th rank before queening, terminate search and assign WIN."
  },
  "comp_3_counting_algorithm": {
    "algorithm_type": "RANK_CUTOFF_AND_PAWN_SEPARATION_COUNT",
    "step_by_step_procedure": [
      "Step 1 (Check 4th/5th-Rank Cutoff): Before pushing your own passed pawn to queen in R+P vs R+P, check if the enemy king is still on its 1st, 2nd, or 3rd rank. If yes, place your rook on the 4th rank (5th rank from your side) to cut off the enemy king; your pawn will then win the enemy rook while the enemy pawn perishes without king support (Diagrams 8-2, 9-102, 9-103, 9-110, 9-111).",
      "Step 2 (Check Intermediate Check for Tempo): If the enemy king has already crossed the 4th rank, check if an intermediate rook check forces the enemy king to either step backward by 1 square (Korchnoi-Kengis 8-7, Fries-Nielsen-Plachetka 8-12) or step in front of its pawn to obstruct it.",
      "Step 3 (Connected Pawns Evaluation): Check the ranks of the two connected passed pawns. If both reach the 6th/3rd rank (or 7th+5th / 2nd+4th), the rook cannot stop them. If defending with the rook, place the rook behind the more advanced pawn (8-23); if attacking with the pawns, advance the pawn that is not on the rook's file ('change of the leader', Topalov-Beliavsky 8-22).",
      "Step 4 (Separated Pawns File Count): Count the number of files strictly between the two separated passed pawns: F_between = abs(f_1 - f_2) - 1. If F_between >= 4, the rook stops both pawns alone along the 1st/8th rank (8-33); if F_between <= 3, the rook requires king assistance (8-34)."
    ],
    "decision_threshold": "King cut off on rank <= 3 (for White pawn) = automatic WIN for Black Rook. Connected pawns at ranks (6,6) or (7,5) = unstoppable by lone Rook. Separated pawns on 6th/3rd rank stopped by lone Rook iff F_between >= 4."
  },
  "comp_4_socratic_prompts": {
    "misjudgment_win_as_draw": [
      "Instead of pushing your passed pawn immediately and entering a drawn rook-versus-pawn race, look at the enemy king on f3 (or f6): what happens if you first play 1...Rc4! (or 1.Rd5! / 1.Rg5!) to cut the enemy king off along the 4th/5th rank?Can a lone pawn ever promote when its king is cut off on the 3rd rank? (Ref: Zhukova-Chelushkina 2023, Diagram 9-102; Bwalya-Mwale 2022, Diagram 9-110)",
      "When the enemy rook stands behind your a6-pawn on a1, why did you push 1.a7? and allow the enemy king to 'tail-hook' your b5-pawn, instead of playing 1.Kb6 and 2.Ka7! to 'change the leader' and push the b-pawn? (Ref: Topalov-Beliavsky 1995, Diagram 8-22; Maroczy-Tarrasch 1911, Diagram 8-27)"
    ],
    "misjudgment_draw_as_win": [
      "After you promote your knight pawn to a knight with check (2...g8=N+!), why did you move the knight away from your king to g4 where the rook traps it, instead of keeping the knight next to your king? (Ref: Neumann-Steinitz 1870, Diagram 8-11; Diagram 8-3)",
      "Why did you resign against two connected passed pawns on f2 and g3 when your king on e6 can weave mating threats against Black's king on d8 and force perpetual check on the queenside? (Ref: Arulaid-Gurgenidze 1956, Diagram 8-25)"
    ],
    "tragicomedy_reference": "Neumann-Steinitz (Baden-Baden 1870, Diagram 8-11), Arulaid-Gurgenidze (Lugansk tt 1956, Diagram 8-25), Maroczy-Tarrasch (San Sebastian 1911, Diagram 8-27), Zhukova-Chelushkina (Petrovac 2023, Diagram 9-102), and Bwalya-Mwale (Chennai Olympiad 2022, Diagram 9-110)."
  }
}
```

---

### 2.10. Lucena Position, 6th-Rank Pawn & Short/Long Side Rules (Chapter 9)

```json
{
  "rule_id": "SPEC_10_LUCENA_AND_6TH_RANK_SIDE_CHECKS",
  "name": "Lucena Position, 3-File Side-Check Distance, Short/Long Side Rule, and 6th-Rank Passive Defense",
  "source_reference": {
    "chapter": "Chapter 9: Rook Endgames",
    "sections": ["Rook and Pawn vs. Rook", "The Pawn on the Seventh Rank", "The Pawn on the Sixth Rank"],
    "pages": [350, 351, 352, 353, 354, 355, 356, 357, 358, 359, 360],
    "diagrams": ["9-1", "9-2", "9-3", "9-4", "9-5", "9-6", "9-7", "9-8", "9-9", "9-10", "9-11", "9-12", "9-13", "9-14", "9-15", "9-16"]
  },
  "component_targets": ["Comp_2", "Comp_3", "Comp_4"],
  "epistemic_status": {
    "source_derived_rule": "(1) Lucena Position (9-1: White Ke8, Pe7, Rf1 vs Black Kg7, Ra2/Rd2): With White to move, White wins either by 'building a bridge' (1.Rg1+ Kh7 2.Rg4!, shielding the king on e4 after Ke8-f7-e6-f6-e5; this is the only winning method with a knight pawn) or by shielding the king from side checks on the d-file (1.Rd1!). With Black to move in 9-1 (rook on a2), Black draws by side checks (1...Ra8+ 2.Kd7 Ra7+ 3.Kd6 Ra6+). (2) Three-File Checking Distance & Short/Long Side Rule (9-1, 9-7, 9-8): Side checks succeed if and only if the defending rook and the pawn are separated by at least three files (delta_f >= 4). A central or bishop pawn divides the board into a 'short side' and a 'long side'; the defender must place their KING on the SHORT side and their ROOK on the LONG side. If the defending rook is on the short side with only two files separating it from a 6th-rank pawn (Diagram 9-8: White Ke7, Pe6, Ra7 vs Black Kg7, Rb8), White wins by triangulating with the king (1.Kd6+! Kf6 2.Kd7! Kg7 3.Ke7!) to put Black in zugzwang. (3) Passive Defense on the 8th Rank against a 6th-Rank Pawn (9-4, 9-5): When the defending king stands in front of a 6th-rank pawn and the defending rook waits passively on the 8th rank, White wins with a central or bishop pawn (via Rb7-g7+-h7 and f7+, unless Black's rook is already on the 7th rank with Black to move to play 1...Rg7+! stalemate/perpetual, 9-4), but Black DRAWS with passive defense against a knight pawn (9-5: 1.Rb7 Rc8 2.Rg7+ Kh8! 3.Rh7+ Kg8=).",
    "proposed_engineering_interpretation": "Define file_distance_to_pawn = abs(f_RB - f_P). Side-check defense is valid iff file_distance_to_pawn >= 4 (i.e., >= 3 empty files between rook and pawn) and K_B is on the short side. Define passive_8th_rank_draw as true iff f_P in {2, 7} && r_P == 6 && s_KB == (f_P, 8) && r_RB == 8 && count(P_W) == 1.",
    "unsupported_or_unknown_fields": {}
  },
  "comp_2_tabiya_anchor": {
    "material_signature": "R+P vs R (Pawn on 6th or 7th Rank)",
    "symbolic_piece_placement_predicates": {
      "lucena_win_anchor_9_1": "r_P == 7 && s_KW == (f_P, 8) && abs(f_KB - f_P) >= 2 && (STM == 'W' || abs(f_RB - f_P) < 4 || f_RW == f_P - 1)",
      "lucena_side_check_draw_anchor_9_1": "r_P == 7 && s_KW == (f_P, 8) && abs(f_RB - f_P) >= 4 && f_RW != f_P - 1 && STM == 'B'",
      "sixth_rank_long_side_draw_anchor_9_7": "r_P == 6 && r_KW == 7 && abs(f_KW - f_P) <= 1 && abs(f_RB - f_P) >= 4 && STM == 'B'",
      "sixth_rank_short_side_rook_win_anchor_9_8": "P_W == {(5,6)} && s_KW == (5,7) && s_RW == (1,7) && s_KB == (7,7) && s_RB == (2,8)",
      "passive_defense_knight_pawn_draw_anchor_9_5": "f_P in {2, 7} && r_P == 6 && s_KB == (f_P, 8) && r_RB == 8 && count(P_W) == 1",
      "passive_defense_center_or_bishop_pawn_win_anchor_9_4": "f_P in {3, 4, 5, 6} && r_P == 6 && s_KB == (f_P, 8) && r_RB == 8 && s_KW == (f_P + 1, 6)"
    },
    "terminal_evaluation": {
      "lucena_win_anchor_9_1": "WIN",
      "lucena_side_check_draw_anchor_9_1": "DRAW",
      "sixth_rank_long_side_draw_anchor_9_7": "DRAW",
      "sixth_rank_short_side_rook_win_anchor_9_8": "WIN",
      "passive_defense_knight_pawn_draw_anchor_9_5": "DRAW",
      "passive_defense_center_or_bishop_pawn_win_anchor_9_4": "WIN"
    },
    "horizon_compression_trigger": "Stop search as soon as the pawn reaches the 6th or 7th rank with the defending king cut off; evaluate immediately by checking (a) whether the defending rook is on the long side (abs(f_RB - f_P) >= 4) and (b) whether the attacking rook shields the file or builds the 4th-rank bridge."
  },
  "comp_3_counting_algorithm": {
    "algorithm_type": "FILE_DISTANCE_AND_SHORT_LONG_SIDE_PARTITION",
    "step_by_step_procedure": [
      "Step 1 (Partition the Board): Given the passed pawn on file f_P, count the number of files to the left (f_P - 1) and to the right (8 - f_P). The side with fewer files is the 'Short Side'; the side with more files is the 'Long Side'.",
      "Step 2 (Verify Defender Piece Allocation): Check if the defending KING is on the Short Side and the defending ROOK is on the Long Side. Count the empty files between the defending rook and the pawn: E_files = abs(f_RB - f_P) - 1.",
      "Step 3 (Evaluate Side-Check Distance): If E_files >= 3 (i.e., abs(f_RB - f_P) >= 4) and the defending rook can give lateral checks before the attacker builds a bridge or shields on the file adjacent to the pawn, the defender draws (Diagrams 9-1 Black to move, 9-2, 9-7). If E_files <= 2 (rook on the short side, Diagram 9-8, 9-14), the defender loses to triangulation and Re1!/Ra1!",
      "Step 4 (Evaluate Passive Defense on 8th Rank): If the defending king is in front of a 6th-rank pawn (e.g., Kg8 vs Pf6 or Pg6), check the pawn's file. If it is a knight pawn (b or g), passive defense on the 8th rank DRAWS (9-5). If it is a central or bishop pawn (c, d, e, f), passive defense on the 8th rank LOSES (9-4), so the defender must either check from the rear/side or play Rg7+! (stalemate resource) from the 7th rank."
    ],
    "decision_threshold": "Side checks hold iff abs(f_RB - f_P) >= 4. Passive 8th-rank defense holds iff f_P in {2, 7} (knight pawn)."
  },
  "comp_4_socratic_prompts": {
    "misjudgment_win_as_draw": [
      "Why did you move your rook away from the d-file with 1.Rh3+? when it was shielding your king from side checks on the long side, instead of playing 1.f7! Rc8 2.Ke7 Rc7+ 3.Rd7? (Ref: Sax-Tseshkovsky 1975, Diagram 9-2)",
      "In this position (Diagram 9-8), Black's rook on b8 is on the short side, separated from your e6-pawn by only two files. Instead of playing 1.Ra1? Rb7+ immediately and letting Black's rook escape to a2, how can you triangulate with your king (1.Kd6+! Kf6 2.Kd7! Kg7 3.Ke7!) to put Black in zugzwang? (Ref: Diagram 9-8; Alburt-Dlugy 1991, Diagram 9-14)"
    ],
    "misjudgment_draw_as_win": [
      "With Black's e3-pawn on the 6th rank and your king in front of it on f1, why did you play 5.Rb3?? and adopt a passive 1st-rank defense against a central pawn, instead of playing 5.Rb2! Ra6 6.Rf2+! to use the stalemate resource? (Ref: Uhlmann-Gulko 1978, Diagram 9-11)",
      "In Capablanca-Menchik (Diagram 9-12), why did Black repeatedly move the rook to a6?? instead of keeping it on b8/b1 (the long side, three files away from the f6-pawn) or retreating the king to g7? (Ref: Capablanca-Menchik 1929, Diagrams 9-12, 9-13)"
    ],
    "tragicomedy_reference": "Sax-Tseshkovsky (Rovinj/Zagreb 1975, Diagram 9-2), Uhlmann-Gulko (Niksic 1978, Diagrams 9-10, 9-11), Capablanca-Menchik (Hastings 1929, Diagrams 9-12, 9-13), and Alburt-Dlugy (Los Angeles 1991, Diagram 9-14)."
  }
}
```

---

### 2.11. Philidor Position, Karstedt's Draw, Frontal Attack & The Umbrella (Chapter 9)

```json
{
  "rule_id": "SPEC_11_PHILIDOR_KARSTEDT_AND_FRONTAL_DEFENSE",
  "name": "Philidor Position, Karstedt's 2nd Method, Frontal Attack (3-Rank Distance), and Umbrella",
  "source_reference": {
    "chapter": "Chapter 9: Rook Endgames",
    "sections": ["The Pawn on the Fifth Rank", "The Umbrella", "The Pawn Has Not Crossed the Mid-Line"],
    "pages": [361, 362, 363, 364, 365, 366, 367, 368, 369, 370, 371, 372, 373, 374, 375, 376],
    "diagrams": ["9-17", "9-18", "9-19", "9-20", "9-21", "9-22", "9-24", "9-25", "9-26", "9-27", "9-28", "9-29", "9-30", "9-31", "9-32", "9-33", "9-34", "9-35", "9-36", "9-37", "9-38", "9-39", "9-40"]
  },
  "component_targets": ["Comp_2", "Comp_3", "Comp_4"],
  "epistemic_status": {
    "source_derived_rule": "(1) Philidor's 1st Method (9-17, 9-18): With the pawn on the 5th rank and defending king in front, keep the defending rook on the 6th rank (e.g., 1...Rb6!) to prevent the attacking king from stepping to the 6th rank; as soon as the pawn advances to the 6th rank (2.e6), drop the rook to the 1st rank (2...Rb1=) for rear checks. (2) Karstedt's 2nd Method (9-19, 9-20): If the attacking king is already on the 6th rank alongside its 5th-rank central or bishop pawn (e.g., Kf6, Pe5, Ra7 vs Ke8, Rb1), Black draws by attacking from the rear (1...Re1! 2.Ke6 Kf8! 3.Ra8+ Kg7), placing the king on the short side and keeping the rook ready to switch to the long side (a1) if White plays Re8. Against a knight pawn (9-21: Pg5, Kf6), Karstedt's rear attack loses because the short side (h-file) is too narrow; Black must instead switch immediately to passive defense on the 8th rank (1...Ra1! 2.Rb6 Ra8=). (3) The Umbrella (9-28 to 9-31, 9-99, 9-100): An enemy pawn in front of or beside the attacking king shields ('umbrellas') the king from vertical or lateral rook checks. (4) Frontal Attack (Pawn Has Not Crossed Midline, r_P <= 4, 9-32 to 9-40): When the pawn is on the 4th rank, there are at least 3 ranks between the pawn and the 8th rank, so frontal checks along the pawn's file draw provided the defending king stays on the 5th or 6th rank (1 file cut off, 9-32). Stepping the defending king back to the 7th/2nd rank (e.g., 1.Ke2?? in Kochiev-Smyslov 9-33 or 1.Kd3?? Re1! 2.Kd2 in Tal-Zaitsev 9-38) loses because the attacking king reaches the square two steps diagonally ahead of the pawn (Ka3/Kb6) and shields the pawn. If the defending king is cut off by two files from a 4th-rank pawn: White wins with a central or bishop pawn (Cheron 9-35, 9-36), but it is a draw with a knight pawn (Cheron 9-37). If the pawn is on the 3rd rank, the king must be cut off by three files to win; with a rook pawn on a4, even three files of cutoff is a draw.",
    "proposed_engineering_interpretation": "Define rank_separation = 8 - r_P (for White pawn) and file_cutoff = abs(f_KB - f_P). Frontal attack draw holds if rank_separation >= 4 && ((file_cutoff <= 1 && r_KB in {5, 6}) || (file_cutoff == 2 && f_P in {2, 7}) || (r_P == 3 && file_cutoff <= 2) || (f_P in {1, 8} && r_P <= 4 && file_cutoff <= 3)).",
    "unsupported_or_unknown_fields": {
      "complete_analytical_trees_for_2nd_and_3rd_rank_pawns_with_multi_file_cutoffs": "unknown (explicitly omitted by author on p. 374 as too rare and complex)"
    }
  },
  "comp_2_tabiya_anchor": {
    "material_signature": "R+P vs R (Pawn on 4th or 5th Rank)",
    "symbolic_piece_placement_predicates": {
      "philidor_first_method_draw_anchor_9_18": "r_P == 5 && r_KW == 5 && s_KB == (f_P, 8) && r_RB == 6",
      "karstedt_second_method_draw_anchor_9_19": "f_P in {3, 4, 5, 6} && r_P == 5 && r_KW == 6 && s_KB in {(f_short, 7), (f_short, 8)} && r_RB == 1",
      "frontal_attack_one_file_cutoff_draw_anchor_9_32": "r_P <= 4 && (8 - r_P) >= 4 && s_RB == (f_P, 8) && abs(f_KB - f_P) == 1 && r_KB in {5, 6}",
      "frontal_attack_two_file_cutoff_center_bishop_win_anchor_9_35": "f_P in {3, 4, 5, 6} && r_P == 4 && abs(f_KB - f_P) >= 2",
      "frontal_attack_two_file_cutoff_knight_pawn_draw_anchor_9_37": "f_P in {2, 7} && r_P == 4 && abs(f_KB - f_P) == 2 && r_KB in {5, 6} && s_RB == (f_P, 8)"
    },
    "terminal_evaluation": {
      "philidor_first_method_draw_anchor_9_18": "DRAW",
      "karstedt_second_method_draw_anchor_9_19": "DRAW",
      "frontal_attack_one_file_cutoff_draw_anchor_9_32": "DRAW",
      "frontal_attack_two_file_cutoff_center_bishop_win_anchor_9_35": "WIN",
      "frontal_attack_two_file_cutoff_knight_pawn_draw_anchor_9_37": "DRAW"
    },
    "horizon_compression_trigger": "Terminate search upon reaching Philidor's 6th-rank rook cutoff (9-18), Karstedt's rear-check setup with king on the short side (9-19), or Cheron's 4th-rank frontal attack predicates (9-32, 9-35, 9-37)."
  },
  "comp_3_counting_algorithm": {
    "algorithm_type": "RANK_SEPARATION_AND_FILE_CUTOFF_MATRIX",
    "step_by_step_procedure": [
      "Step 1 (Check Pawn Rank r_P): Determine whether the pawn has crossed the midline (r_P == 5) or not (r_P <= 4).",
      "Step 2 (If r_P == 5 and Defending King in Front): If the attacking king is still on rank 5, place the defending rook on rank 6 (Philidor's 1st method, 9-18). If the attacking king is already on rank 6: (a) if f_P in {c, d, e, f}, place the rook on rank 1 for rear checks and step the king to the short side (Karstedt's 2nd method, 9-19); (b) if f_P in {b, g}, place the rook on rank 8 for passive defense (9-21).",
      "Step 3 (If r_P <= 4 and Defending King Cut Off): Compute vertical distance between defending rook on rank 8 and the pawn: E_ranks = 8 - r_P - 1. Because r_P <= 4, E_ranks >= 3, enabling Frontal Attack along file f_P.",
      "Step 4 (Compare File Cutoff to Pawn Type): Count files by which the defending king is cut off: C_files = abs(f_KB - f_P) - 1. (a) If C_files == 0 (king on adjacent file) and r_KB in {5, 6}, Frontal Attack DRAWS (9-32)—never retreat the king to rank 7/2 (9-33, 9-38). (b) If C_files == 1 (cut off by 2 files) and r_P == 4: WIN for central/bishop pawn (via Kb6 + Rd1 + Kc7 + Re1, 9-35), DRAW for knight pawn (9-37). (c) If r_P == 3, attacker needs C_files >= 2 (3 files cutoff) to win; if f_P in {a, h} on rank 4, even C_files == 2 is a DRAW."
    ],
    "decision_threshold": "For r_P == 4: Win iff (f_P in {3..6} && abs(f_KB - f_P) >= 3) || (f_P in {2,7} && abs(f_KB - f_P) >= 4) || r_KB >= 7. For r_P == 3: Win iff abs(f_KB - f_P) >= 4."
  },
  "comp_4_socratic_prompts": {
    "misjudgment_win_as_draw": [
      "In Larsen-Tal (Diagram 9-24), Black's king stepped to the long side (c8) instead of the short side (f8-g7). Why did you play 5.Ke6? and allow Karstedt's rear-check defense, instead of 5.Ke7! Rh3 6.Ra4 to shield against side checks and win? (Ref: Larsen-Tal 1965, Diagrams 9-24, 9-25)",
      "When your opponent's king stepped to the 2nd rank (e2 in Kochiev-Smyslov, or d2 in Tal-Zaitsev), why is that a fatal blunder against a 4th-rank pawn? Which square two steps diagonally ahead of the pawn can your king now reach to shield the pawn laterally with Rd5/Rc5? (Ref: Kochiev-Smyslov 1978, Diagram 9-33; Tal-I. Zaitsev 1968, Diagram 9-38)"
    ],
    "misjudgment_draw_as_win": [
      "Before trading into this R+P vs R endgame, notice which way your king moves to recapture on e3: if you play 1...Kxe3?, your king is in front of the pawn and White reaches Karstedt's drawn Philidor position; what happens if you play 1...Kd3! first so White's king is trapped on the long side? (Ref: Lobron-Knaak 1992, Diagram 9-22)",
      "Why did you play 1.Kd3?? before 1.Rb1! (or 1.Ke2?? in Kochiev-Smyslov)? In frontal-attack defenses against a 4th-rank pawn, why must the defending king stay strictly on the 3rd or 4th rank (5th/6th for Black) while the rook occupies the 1st/8th rank first? (Ref: Tal-I. Zaitsev 1968, Diagram 9-38; Arencibia-Vladimirov 1991, Diagram 9-40)"
    ],
    "tragicomedy_reference": "Lobron-Knaak (Baden-Baden 1992, Diagram 9-22), Larsen-Tal (Bled 1965, Diagrams 9-24, 9-25), Kochiev-Smyslov (Lvov zt 1978, Diagram 9-33), Tal-I. Zaitsev (Riga 1968, Diagram 9-38), and Arencibia-Vladimirov (Leon 1991, Diagram 9-40)."
  }
}
```

---

### 2.12. Vancura Position, Kasparian Connected Pawns & 6th-Rank Rook-Pawn + 3v3 Race (Chapter 9)

```json
{
  "rule_id": "SPEC_12_VANCURA_KASPARIAN_AND_6TH_RANK_RACE",
  "name": "Vancura Position, Kasparian Color-Correspondence, and Steckner/Pogosyan/Aagaard/L'Ami 6th-Rank Tabiyas",
  "source_reference": {
    "chapter": "Chapter 9: Rook Endgames",
    "sections": ["A Rook and Rook Pawn vs. a Rook", "The Rook Is in Front of the Pawn and the Pawn Is on the Sixth Rank", "a- and h-Pawns", "Connected Pawns", "The Rook in Front of the Pawn, with the Pawn on the Sixth Rank", "When the Attacker Achieves g3-g4"],
    "pages": [376, 378, 379, 380, 381, 382, 385, 386, 387, 390, 391, 392, 393, 484, 485, 486, 487, 488, 489, 490, 491, 495, 519, 520, 521],
    "diagrams": ["9-41", "9-42", "9-44", "9-45", "9-47", "9-48", "9-50", "9-52", "9-54", "9-55", "9-56", "9-58", "9-62", "9-63", "9-65", "9-190", "9-191", "9-194", "9-195", "9-196", "9-197", "9-198", "9-242", "9-243", "9-246"]
  },
  "component_targets": ["Comp_2", "Comp_3", "Comp_4"],
  "epistemic_status": {
    "source_derived_rule": "(1) Vancura Position (9-47: White Ra8, Pa6 vs Black Rf6, Kg7): When the attacker's rook is trapped in front of a 6th-rank rook pawn, the pawn provides a shelter on a7 against vertical checks, so keeping the defending rook behind the pawn on a1 loses if the attacking king is close enough to reach a7 before the defending king reaches c7. The defender draws by placing their rook on the 6th rank from the side (Rf6, or Rc6/Re6 with >= 3 files of checking distance), attacking the a6-pawn laterally ('pawn in the crosshairs') while checking the attacking king if it approaches. Even adding an attacker's h-pawn (9-54) or a full 3v3 kingside structure (L'Ami 9-197/9-198; Onischuk 9-243) does not break the Vancura defense. (2) Kasparian's Position (9-63: White Pg6, Ph5, Rh7, Ka1 vs Black Kg8, Rg3): White wins iff the white rook reaches the 5th rank. To prevent this, Black's rook must oscillate between g3 and h3 in strict color correspondence with White's king on the 2nd rank: when White's king is on a dark square (b2, d2, f2), Black's rook must stand on h3; when White's king is on a light square (a2, c2, e2), Black's rook must stand on g3. (3) Kantorovich/Steckner/Pogosyan/Aagaard/L'Ami Tabiya (9-190: White Ra7, Pa6, Pf2, Pg3, Ph4, Ke3 vs Black Ra2, Pf7, Pg6, Ph5, Kf6): After 1.Kd4!, capturing 1...Rxf2? loses to Steckner's discovery 2.Rc7! Ra2 3.a7 Kf5 4.Kc4!! (preparing Kb3 and Rc4+-a4 bridge without marching to a7). Instead, Black draws only via 1...g5!!: against 2.Kd5, Black has two drawing methods—(a) Aagaard's 2...Kg6! (threatening ...f6 and ...Kf5 without trading on h4 unless White plays f3), or (b) Pogosyan/L'Ami's 2...g4! 3.Kd6 Rd2+ 4.Kc6 Rc2+ 5.Kb5 Rb2+ 6.Kc4 Rb6! (Vancura defense). Against 2.Kc5, Aagaard's 2...Kg6 fails, but 2...g4! and 2...gxh4! 3.gxh4 Ke5! both draw.",
    "proposed_engineering_interpretation": "Encode Vancura predicate as: s_RW == (1,8) && s_PW == (1,6) && r_RB == 6 && f_RB >= 5 && s_KB in {(7,7), (8,7), (7,8), (8,8)}. Encode Kasparian color-correspondence predicate on rank 2 as: (f_KW % 2 == 0) <==> (f_RB == 8) (since b2=2, d2=4, f2=6 are dark squares requiring Rh3). Encode Steckner bridge trigger: rook must step to c7 (not b7, which blocks the king on b5) so Kc4-b3 enables Rc4+-a4.",
    "unsupported_or_unknown_fields": {}
  },
  "comp_2_tabiya_anchor": {
    "material_signature": "R+P(s) vs R(+Ps)",
    "symbolic_piece_placement_predicates": {
      "vancura_draw_anchor_9_47": "s_RW == (1,8) && (1,6) in P_W && r_RB == 6 && f_RB >= 3 && (f_KW >= 3 || r_KW <= 4) && d_inf(s_KB, (7,7)) <= 1",
      "kling_horwitz_connected_pawns_draw_anchor_9_62": "P_W == {(7,5), (8,6)} && s_KB == (7,6) && r_RB == 6 && f_RB <= 3",
      "kasparian_fifth_rank_win_anchor_9_63": "P_W == {(7,6), (8,5)} && r_RW == 5 && s_KB in {(7,7), (7,8), (8,7)}",
      "steckner_c7_bridge_win_anchor_9_191": "(1,7) in P_W && s_RW == (3,7) && s_KW == (3,4) && s_RB == (1,2) && s_KB == (6,5)",
      "kantorovich_pogosyan_aagaard_lami_draw_anchor_9_194": "P_W == {(1,6), (6,2), (7,3), (8,4)} && P_B == {(6,7), (7,5), (8,5)} && s_RW == (1,7) && s_RB == (1,2) && s_KW == (4,4) && s_KB == (6,6)"
    },
    "terminal_evaluation": {
      "vancura_draw_anchor_9_47": "DRAW",
      "kling_horwitz_connected_pawns_draw_anchor_9_62": "DRAW",
      "kasparian_fifth_rank_win_anchor_9_63": "WIN",
      "steckner_c7_bridge_win_anchor_9_191": "WIN",
      "kantorovich_pogosyan_aagaard_lami_draw_anchor_9_194": "DRAW"
    },
    "horizon_compression_trigger": "Terminate deep calculation in R + a-pawn + 3v3 endgames as soon as the defender establishes the Vancura lateral attack on the 6th rank (9-47, 9-197, 9-243) or triggers the Steckner c7/Kc4 bridge (9-191)."
  },
  "comp_3_counting_algorithm": {
    "algorithm_type": "VANCURA_DISTANCE_AND_KASPARIAN_PARITY_ALGORITHM",
    "step_by_step_procedure": [
      "Step 1 (Rook Pawn on 7th vs 6th Decision): If your rook is in front of your a-pawn on a8, do NOT push the pawn to a7 unless (a) you have a passed/creatable f-pawn (9-45, 9-175), (b) you can trade rooks via a 7th-rank check into a won pawn endgame (9-172, 9-184), or (c) your king can invade h6 to trade the a7-pawn for Black's kingside pawns (Unzicker-Lundin 9-173). Otherwise, keep the pawn on a6 so a7 serves as a king shelter.",
      "Step 2 (Vancura Defense Execution): As the defender against Ra8 + Pa6, before White's king reaches a7, transfer your rook to the 6th rank (Rf6/Rc6) to attack a6 laterally while keeping your king on g7/h7. Ensure your rook stays at least 3 files away from the pawn (on c6/e6/f6) when giving lateral checks.",
      "Step 3 (Steckner/Pogosyan/Aagaard/L'Ami 3v3 Race Protocol): When White's rook is on a7, pawn on a6, and king steps to d4 (9-190): (a) Black must NOT grab 1...Rxf2? (which loses to 2.Rc7! Ra2 3.a7 Kf5 4.Kc4!! Kb3 + Rc4+-a4). (b) Black must play 1...g5!!. (c) If White plays 2.Kd5, Black draws via 2...Kg6! (Aagaard: do not trade on h4 unless White plays f3) or 2...g4! followed by 6...Rb6! (L'Ami Vancura defense). (d) If White plays 2.Kc5, Black plays 2...g4! or 2...gxh4! 3.gxh4 Ke5!.",
      "Step 4 (Kasparian Color-Correspondence Count): In Kasparian's position (Pg6, Ph5, Rh7 vs Kg8, Rg3/h3, 9-63), inspect the color of the square White's king steps onto on the 2nd rank: if Light (a2, c2, e2), Black's rook must be on g3; if Dark (b2, d2, f2), Black's rook must be on h3."
    ],
    "decision_threshold": "Vancura holds iff Black's rook reaches the 6th rank (f6/e6/c6) before White frees the a8-rook. Kasparian holds iff Black matches the 2nd-rank square color parity (Light <-> Rg3, Dark <-> Rh3)."
  },
  "comp_4_socratic_prompts": {
    "misjudgment_win_as_draw": [
      "After Black captures on f2 (1.Kd4 Rxf2?), if you move your rook to b7 and march your king all the way to a7, Black draws by 2 tempi. What happens if you place your rook on c7 instead of b7, push 3.a7, and play 4.Kc4!! aiming for Kb3 and a bridge on c4-a4? (Ref: Kantorovich/Steckner, Diagrams 9-190, 9-191; Svidler-Akopian 2002, Diagram 9-215)",
      "In Kasparian's position (Diagram 9-63), why does the natural 1.Kb2? only draw while the paradoxical 1.Ka2!! wins by force once the white king reaches f2? Which rook square (g3 or h3) corresponds to f2 and e2? (Ref: Kasparian 1946, Diagram 9-63)"
    ],
    "misjudgment_draw_as_win": [
      "Why did you push your pawn to a4?? on move 1 (Suetin-F. Portisch) or move your rook behind the pawn to a4? (Heinemann-Zelbel) instead of keeping your rook on the 4th/6th rank to establish the Vancura lateral defense? (Ref: Suetin-F. Portisch 1977, Diagram 9-55; Heinemann-Zelbel 2014, Diagram 9-246; Ivanchuk-Lautier 1995, Diagram 9-50)",
      "In Caruana-Carlsen (Diagram 9-58), why did capturing 1.Rxa7? immediately allow Black to set up the Vancura draw with 1...Rf5+! 2.Kc4 Kh8 3.a6 Rf6!, whereas delaying the capture to play h5-h6! first would have won? (Ref: Caruana-Carlsen 2024, Diagrams 9-58, 9-59)"
    ],
    "tragicomedy_reference": "Ivanchuk-Lautier (Horgen 1995, Diagram 9-50), Suetin-F. Portisch (Belgrade 1977, Diagram 9-55), Szabo-Tukmakov (Buenos Aires 1970, Diagram 9-56), Caruana-Carlsen (Singapore 2024, Diagram 9-58), Glek-Leitao (Wijk aan Zee 1999, Diagram 9-65), Svidler-Akopian (Kallithea 2002, Diagram 9-213), and Heinemann-Zelbel (Bundesliga 2014, Diagram 9-245)."
  }
}
```

---

### 2.13. Minor-Piece, Rook vs. Minor Piece & Queen vs. Rook Tabiya Anchors (Chapters 2, 4, 5, 6, 11, 13)

```json
{
  "rule_id": "SPEC_13_MINOR_PIECE_AND_QUEEN_ROOK_ANCHORS",
  "name": "Cross-Chapter Theoretical Anchors: Knight, Bishop, Rook vs. Bishop, and Queen vs. Rook",
  "source_reference": {
    "chapter": "Chapters 2, 4, 5, 6, 11, 13",
    "sections": ["Knight vs. Rook Pawn", "Bishop and Rook Pawn (Rauzer)", "Ponziani Fortress", "Opposite-Color Bishops", "Same-Color Bishops (Centurini)", "Rook vs. Bishop", "Queen vs. Rook and Pawn"],
    "pages": [161, 195, 196, 207, 221, 256, 257, 580, 582, 583, 586, 593, 602, 649, 650, 652, 653, 656, 659, 662],
    "diagrams": ["2-10", "2-11", "4-2", "4-21", "5-2", "5-13", "6-1", "6-2", "11-1", "11-3", "11-4", "11-11", "11-24", "11-38", "13-11", "13-14", "13-15", "13-17", "13-21", "13-24", "13-27", "13-32"]
  },
  "component_targets": ["Comp_2", "Comp_3", "Comp_4"],
  "epistemic_status": {
    "source_derived_rule": "(1) Knight vs. Rook Pawn (2-10, 2-11): A lone knight draws against a rook pawn iff it can control any square in the pawn's path except the final corner square (e.g., touching h2 against an h-pawn). If trapped in the corner (h1), it draws only if the king arrives in time aided by a knight barrier (Ng3 + Ph2). (2) Rauzer's Zone in B+RP vs KP (4-2): With White Pa3, Bb4 vs Black Pa4, Black draws iff the black king stays inside the zone a7-b6-c5-d4-e5-f4-g5-h6. (3) Ponziani's Fortress (4-21): White Pg6, Bh7 vs Black Kh8/Kg8 is drawn. (4) Opposite-Color Bishops + 2 Connected Pawns (5-2): Drawn if the defending bishop stands on a square where it blocks one pawn's advance while simultaneously attacking the other pawn (e.g., Bd7 vs Pe5, Pf5). (5) Same-Color Bishops (Centurini 6-1, 6-2): If the defending king cannot stand in front of the pawn, it must stand 'king behind king' (e.g., Kc5 vs Kc7, Pd6) to prevent bishop interference; however, the defender still loses if one of the bishop's restraining diagonals is a 'short diagonal' of only 3 squares (c8-a6 in 6-2). (6) Rook vs. Bishop (Ch. 11): Without pawns, R vs B wins iff the defending king is trapped in the 'dangerous corner' (same color as the bishop, 11-1). In the 'safe corner' (opposite color to the bishop) with an h-pawn, Black draws if the white pawn is on h6 or h5 (Cozio/Lequesne/Berger 11-3), and loses only if the pawn has not crossed the midline (h4, Guretzky-Cornitz 11-4). With a bishop pawn on the 6th rank (f6, Del Rio 11-11), Black draws. With Pg5 vs Ph7 and dark-squared bishop (Elkies 11-24), White wins by domination. With g3/h2 vs g6/h5 and light-squared bishop (11-38), Black has a fortress. (7) Queen vs. Rook and Pawn (Ch. 13): When the defending king supports the pawn and the rook has two safe protected squares behind/beside the pawn, Philidor's position with a central/bishop pawn on the 2nd/7th rank is a DRAW (13-11: Black Kd7/e7, Pd7, Re6/c6) unless White's king has already crossed the 6th rank with White to move (Khenkin 13-12). With a central or bishop pawn on the 3rd/6th or 4th/5th rank, the Queen WINS (Philidor 13-17). With a knight pawn on the 2nd/7th, 3rd/6th (king behind pawn, 13-21), or 4th/5th rank (Guretzky-Cornitz 13-24), it is a DRAW. With a rook pawn on the 2nd/7th rank, Black LOSES (Berger 13-14, only one safe rook square), but with a rook pawn on the 3rd/6th rank, Black DRAWS (Guretzky-Cornitz 13-15).",
    "proposed_engineering_interpretation": "Encode each of these 7 cross-chapter theoretical fortresses as discrete lookup predicates for Comp 2 horizon termination.",
    "unsupported_or_unknown_fields": {}
  },
  "comp_2_tabiya_anchor": {
    "material_signature": "N vs P, B+P vs P, OCB, SCB, R vs B(+P), Q vs R+P",
    "symbolic_piece_placement_predicates": {
      "knight_touches_penultimate_rook_pawn_square_draw_2_10": "f_P in {1, 8} && exists(s in knight_attacks(s_N) : f_s == f_P && r_s >= 2 && r_s <= r_P)",
      "rauzer_zone_draw_anchor_4_2": "P_W == {(1,3)} && P_B == {(1,4)} && color(B_W) == 'LIGHT' && s_KB in rauzer_zone(a7_b6_c5_d4_e5_f4_g5_h6)",
      "ponziani_fortress_draw_anchor_4_21": "P_W == {(7,6)} && s_BW == (8,7) && s_KB in {(7,8), (8,8)}",
      "ocb_connected_pawns_block_and_attack_draw_5_2": "P_W == {(f, 5), (f+1, 5)} && s_BV == (f-1, 7) && s_KW == (f, 4) && s_KB in {(f, 7), (f+1, 7)}",
      "centurini_short_diagonal_win_6_2": "P_W == {(2,6)} && s_KW == (1,7) && s_KB == (1,5) && color(B_W) == 'DARK' && color(B_B) == 'DARK'",
      "del_rio_bishop_pawn_draw_11_11": "P_W == {(6,6)} && s_KW == (5,5) && s_KB in {(6,8), (7,8)} && color(B_B) == 'LIGHT'",
      "q_vs_rp_rank_matrix_anchor_ch13": "(f_PB in {3,4,5,6} && r_PB == 7 && r_KW <= 6) ? 'DRAW_13_11' : (f_PB in {3,4,5,6} && r_PB in {4,5,6}) ? 'WIN_13_17' : (f_PB in {2,7} && r_PB in {4,5,6,7}) ? 'DRAW_13_13_21_24' : (f_PB in {1,8} && r_PB == 7) ? 'WIN_13_14' : (f_PB in {1,8} && r_PB == 6) ? 'DRAW_13_15' : 'WIN'"
    },
    "terminal_evaluation": {
      "knight_touches_penultimate_rook_pawn_square_draw_2_10": "DRAW",
      "rauzer_zone_draw_anchor_4_2": "DRAW",
      "ponziani_fortress_draw_anchor_4_21": "DRAW",
      "ocb_connected_pawns_block_and_attack_draw_5_2": "DRAW",
      "centurini_short_diagonal_win_6_2": "WIN",
      "del_rio_bishop_pawn_draw_11_11": "DRAW",
      "q_vs_rp_rank_matrix_anchor_ch13": "MATRIX_DEPENDENT"
    },
    "horizon_compression_trigger": "Terminate search immediately when any minor-piece, R vs B, or Q vs R+P line reaches one of the above structural predicates."
  },
  "comp_3_counting_algorithm": {
    "algorithm_type": "STRUCTURAL_CLASSIFICATION_AND_DIAGONAL_LENGTH_CHECK",
    "step_by_step_procedure": [
      "Step 1 (Same-Color Bishops - Centurini Check): When the pawn is on the 6th/7th rank and the defending king is behind the attacking king, count the number of squares on the shorter of the two diagonals intersecting the pawn's advance square. If the diagonal has >= 4 squares, 'king behind king' DRAWS (6-1); if the diagonal has only 3 squares (e.g., a6-c8 against a b6-pawn, 6-2), the attacker WINS by controlling 2 squares and forcing zugzwang.",
      "Step 2 (Rook vs. Bishop Safe-Corner Check): If the defending king is in the safe corner (opposite color to the bishop) with a single rook pawn on the board, check the pawn's rank: if r_P in {5, 6}, it is a DRAW (11-3); if r_P <= 4 (has not crossed the midline), the Rook WINS (11-4).",
      "Step 3 (Queen vs. Rook and Pawn Matrix): Identify the file class and rank (from Black's perspective, where Black's starting rank is 7th) of Black's pawn supported by its king: (a) Central/Bishop pawn: DRAW on 7th rank (if White's king is below 6th rank, 13-11), LOSS on 6th or 5th rank (13-17). (b) Knight pawn: DRAW on 7th, 6th (with king behind pawn, 13-21), or 5th/4th rank (13-24). (c) Rook pawn: LOSS on 7th rank (only 1 protected rook square, 13-14), DRAW on 6th rank (13-15), LOSS on 5th/4th rank."
    ],
    "decision_threshold": "Deterministic lookup via the steps above."
  },
  "comp_4_socratic_prompts": {
    "misjudgment_win_as_draw": [
      "In this Queen vs. Rook and Pawn endgame, why is a rook pawn on the 7th rank (h7/a7) lost for the defender—unlike a central, bishop, or knight pawn on the 7th rank—whereas pushing that rook pawn one step to the 6th rank (h6/a6) creates a drawn fortress? How many safe squares protected by the pawn does the rook have in each case? (Ref: Berger 1921, Diagram 13-14; Guretzky-Cornitz 1864, Diagram 13-15)",
      "In Khalifman-Leko (Diagram 11-41), why was the structure with White's pawns on g5 and h4 against Black's pawn on g6, h7, and a dark-squared bishop mistakenly considered drawn for decades? What happens when White prepares h4-h5 to reach the Elkies domination position? (Ref: Elkies 1993, Diagram 11-24; Khalifman-Leko 2000, Diagram 11-41)"
    ],
    "misjudgment_draw_as_win": [
      "Why did you capture the h7-pawn with your bishop (1.Bxh7?) and allow 1...g5+! 2.hxg6+ Kg7, trapping your own bishop in Ponziani's 1782 fortress even with rooks still on the board? (Ref: Sax-Kovacevic 1982, Diagram 4-23; Paulsen-Metger 1888, Diagram 4-22)",
      "In Zviagintsev-Chernin (Diagram 6-12), when White's b-pawn advances to b6, why does the 'king behind the king' defense (Kb4-a5 behind Ka7) fail to save Black? Count the squares on the a6-c8 diagonal! (Ref: Diagram 6-2; Zviagintsev-Chernin 1997, Diagram 6-12)"
    ],
    "tragicomedy_reference": "Paulsen-Metger (Nuremberg 1888, Diagram 4-22), Sax-Kovacevic (Sarajevo 1982, Diagram 4-23), Zviagintsev-Chernin (Portoroz 1997, Diagram 6-12), Levitina-Gaprindashvili (Tsqaltubo ct 1988, Diagram 11-14), and Penrose-Hartston (Coventry 1970, Diagram 13-20)."
  }
}
```

---

## 3. Formal Mathematical Summary of `Comp 3` Counting Algorithms

For rapid runtime evaluation in `Comp 3`, the five primary quantitative counting algorithms extracted from the manual are formalized below using LaTeX notation:

### 3.1. Dvoretsky's Rook-Pawn & Opposite-Wing Passed Pawn Tempo Balance (Pages 104–106)
Given mutually blocked rook pawns on the $a$-file at White rank $r_{Wa}$ and Black rank $r_{Ba} = r_{Wa} + 1$, and an extra White passed pawn on file $f_P \in \{4, 5, 6, 7, 8\}$ at rank $r_P$:

1. **Midline Override**:
   $$\text{If } r_{Wa} \ge 5 \implies \text{Eval} = \text{WIN}$$
2. **Key Diagonal Rank ($c8\text{--}h3$)**:
   $$r_{\text{diag}}(f_P) = 11 - f_P$$
3. **White Tempo Count ($T_W$)**:
   $$T_W = \max\left(0, \, r_{\text{diag}}(f_P) - r_P\right) + I_{\text{front}}$$
   where the king-in-front indicator $I_{\text{front}} \in \{0, 1\}$ is defined as:
   $$I_{\text{front}} = \begin{cases} 0 & \text{if } f_P = 8 \land f_{KW} = 8 \land f_{KB} = 7 \text{ (boxed in on } h\text{-file, } r_P > 2\text{)} \\ 1 & \text{if } r_{KW} > r_P \text{ (and not boxed in)} \\ 0 & \text{otherwise (king beside pawn)} \end{cases}$$
4. **Black Tempo Count ($T_B$)**:
   $$T_B = 4 - r_{Wa}$$
5. **Terminal Decision**:
   $$\text{Eval} = \begin{cases} \text{WIN} & \text{if } T_W - T_B \ge 1 \\ \text{DRAW} & \text{if } T_W - T_B \le 0 \end{cases}$$

### 3.2. Studenecki's Floating Square Inequality (Pages 54–56)
Given two separated White passed pawns on the same rank $r_{P1} = r_{P2} = r$ on files $f_1$ and $f_2$ with file distance $\Delta f = |f_1 - f_2|$ (and the Black king unable to capture either pawn immediately):
$$\text{Eval} = \begin{cases} \text{WIN (1 pawn queens alone)} & \text{if } r + \Delta f \ge 8 \\ \text{LOSS OF BOTH PAWNS} & \text{if } r + \Delta f < 8 \land \Delta f = 3 \text{ (2 files between pawns)} \\ \text{DRAW (King holds pawns)} & \text{if } r + \Delta f < 8 \land \Delta f \ge 4 \end{cases}$$

### 3.3. Rook vs. Separated Passed Pawns File-Separation Threshold (Pages 346–347)
Given a lone Rook against two separated passed pawns on their 6th rank ($r = 3$ for Black) on files $f_1$ and $f_2$:
$$F_{\text{between}} = |f_1 - f_2| - 1$$
$$\text{Rook stops both pawns without King help} \iff F_{\text{between}} \ge 4 \quad (|f_1 - f_2| \ge 5)$$

### 3.4. Rook and Pawn vs. Rook Distance Matrix (Pages 350–376)
Let $f_P$ be the pawn's file, $r_P$ be the pawn's rank (for White), $\Delta f_R = |f_{RB} - f_P|$ be the file distance of the defending rook from the pawn, and $\Delta f_K = |f_{KB} - f_P|$ be the file cutoff distance of the defending king:
* **6th/7th Rank Side-Check Condition ($r_P \in \{6, 7\}$)**:
  $$\text{Side checks draw} \iff \Delta f_R \ge 4 \text{ (at least 3 empty files between rook and pawn)} \land K_B \in \text{Short Side}$$
* **4th-Rank Frontal Attack Condition ($r_P = 4$, where $8 - r_P = 4 \ge 4$)**:
  $$\text{Frontal checks draw} \iff r_{KB} \in \{5, 6\} \land \begin{cases} \Delta f_K \le 1 & \text{if } f_P \in \{3, 4, 5, 6\} \text{ (Center/Bishop pawn)} \\ \Delta f_K \le 2 & \text{if } f_P \in \{2, 7\} \text{ (Knight pawn)} \\ \Delta f_K \le 3 & \text{if } f_P \in \{1, 8\} \text{ (Rook pawn)} \end{cases}$$