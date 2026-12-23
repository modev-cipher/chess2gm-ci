# Pre-Theoretical Endgame Pattern Specifications & 1-Ply Fault Detectors
**Source Corpus:**
1. GM Jesús de la Villa, *100 Endgame Patterns You Must Know* (New In Chess, 2021) — Cited as `[DE_LA_VILLA_2021]`
2. GM Jesús de la Villa, *100 Endgames You Must Know* (New In Chess, 2008) — Cited as `[DE_LA_VILLA_2008]`

---

## 0. Epistemic & Schema Conventions

To adhere strictly to source-grounded extraction without inventing unsupported rules or numerical thresholds:
1. **`source_grounding` vs. `engineering_interpretation`:** Every specification object separates rules, geometric triggers, and calculation steps explicitly stated by De la Villa (`source_derived`) from formal board-state predicates proposed for `Comp 2` (Fault Detector) and `Comp 4` (Curriculum/Pattern Coach) implementation (`proposed_engineering_interpretation`).
2. **Unsupported Fields Marked `"unknown"`:** Where the source text does not define quantitative parameters (such as centipawn evaluation thresholds, clock time-pressure cutoffs, or exact Elo bounds for specific patterns), those fields are explicitly marked `"unknown"`.
3. **Target Rating Calibration:**
   - `[DE_LA_VILLA_2008, Intro, pp. 11, 13]` explicitly defines a multi-stage progression: Stage 1 (basic mates, $K+P$ vs. $K$, basic Philidor/Lucena, and core pawn/opposite-coloured bishop ideas: Chapter 1 plus Endings 41, 42, 44–46, 65, 79, 80, 82, 86, 89–92) suffices up to approximately $1900\text{--}2000$ FIDE ("1st Category player"). Stage 2 (exact mastery of the 100 theoretical endings) is required from $2000$ FIDE up to IM level ($\approx 2400$ FIDE).
   - `[DE_LA_VILLA_2021, Intro, pp. 13-16, 25]` defines its scope as the practical phase immediately preceding theoretical endgames, where the stronger side has at most one non-king piece (excluding queens in two-piece endings), drawn from Youth/Junior Championships (U14–U20) and amateur-to-GM practice (games in the text span Elo ratings from $1423$ to $2881$).

---

## 1. Pre-Theoretical Practical Endgame Patterns (`Comp 2` & `Comp 4`)

### 1.1 Distant Passed Pawn & Bahr's Collision Rule
```json
{
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "DLV_PAT_01_DISTANT_PASSED_PAWN",
  "pattern_name": "The Distant Passed Pawn and Bahr's Collision Line",
  "target_components": ["Comp_2_Fault_Detector", "Comp_4_Pattern_Coach"],
  "source_citations": [
    "DE_LA_VILLA_2021: Chapter 1, Pattern 1, pp. 32-40 (Series Pos. 1-3; Fischer-Larsen 1971; Larsen-Gligoric 1956; Lombardy-Fischer 1960)",
    "DE_LA_VILLA_2021: Chapter 16, Exercise 56, p. 801 & Solution, p. 894 (Jansa-Watson 1991)",
    "DE_LA_VILLA_2008: Chapter 12, Ending 83, pp. 181-184 (Pos. 12.15-12.18, Bahr's Rule) & Ending 90, p. 200 (Pos. 12.38)"
  ],
  "target_rating_band": {
    "user_prompt_scope": "1400-2100",
    "source_explicit_scope": "Stage 1 foundational up to 1900-2000 FIDE (Ending 83, 90); developing/junior players to master level (Pattern 1)"
  },
  "source_derived": {
    "endgame_material_domain": "Pawn endings (and minor-piece transitions into pawn endings, e.g., Fischer-Larsen 39.Bc3!)",
    "geometric_triggers": [
      "Both sides have pawns on one wing (the main theater), and one side possesses a passed pawn (or a majority capable of creating one) on the opposite wing or at a wider file distance from the main theater.",
      "Alternatively, both sides have passed pawns, but one passed pawn is further from the main cluster of remaining pawns than the opponent's passed pawn (Pattern 1, Series Pos. 1 & 2)."
    ],
    "calculation_rules": [
      "Step 1 (Neutralize Target Wing): Before mobilizing the distant passed pawn, fix or restrain the opponent's pawn majority on the main wing (e.g., 1...b4! holding two white queenside pawns in Series Pos. 1, p. 35).",
      "Step 2 (Deflection / Decoy): Advance the distant passed pawn to force the defending king into its square and away from the main wing.",
      "Step 3 (Exchange & King Race): Force the exchange of the two passed pawns; because the distant passed pawn is further from the remaining pawns, the stronger side's king finishes the capture closer to the remaining wing pawns and raids them.",
      "Step 4 (Mandatory Tempo Verification): The king raid frequently wins by a single tempo (Series Pos. 1, p. 35); players must calculate the exact king race rather than assuming an automatic win.",
      "Exception 1 (Remaining Rook's Pawn Draw): If trading the passed pawns leaves only a single rook's pawn (a- or h-file) on the other wing, the distant passed pawn fails to win if the defending king can return to the queening square or the c1/c2 (or f1/f2) trapping squares (Pattern 1, Series Pos. 3, p. 35; Exercise 56, Jansa-Watson, p. 894).",
      "Exception 2 (Bahr's Rule for Blocked Rook's Pawns + Distant Passed Pawn, Ending 83, pp. 181-184): When only blocked rook's pawns (e.g., White h-pawn vs. Black h-pawn) and one distant passed pawn remain: (a) If the stronger side's rook's pawn is already on the 5th or 6th rank, it is always a win. (b) If the stronger side's rook's pawn is on the 2nd, 3rd, or 4th rank, keep the distant passed pawn as far back as possible so the defending king must travel further to capture it. (c) Define the f-file (for h-pawns; c-file for a-pawns) as the 'collision line'. Project a diagonal ray from the square where the defending king captures the distant pawn toward f8/f7, and a diagonal ray from the square where the attacking king captures the blocked rook's pawn toward the f-file. If the defender's diagonal crosses the f-file closer to the 8th rank (above) than the attacker's diagonal, the defender passes and draws; if it crosses on the same square or lower, the kings collide (shouldering) and the attacker wins."
    ],
    "quantitative_thresholds": "unknown"
  },
  "proposed_engineering_interpretation": {
    "comp_2_4_trigger_predicate": "is_pawn_endgame(pos) && has_passed_pawn(side) && file_distance(passed_pawn(side), centroid(remaining_pawns)) >= 3",
    "bahr_rule_evaluator": "Let P_dist = distant_pawn_sq, P_EnemyRook = enemy_rook_pawn_sq. Project ray R_def from P_dist with slope (+1, +1) to file_f -> rank_def. Project ray R_att from P_EnemyRook with slope (-1, +1) to file_f -> rank_att. Win iff rank_att >= rank_def."
  }
}
```

### 1.2 The Protected Passed Pawn
```json
{
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "DLV_PAT_02_PROTECTED_PASSED_PAWN",
  "pattern_name": "The Protected Passed Pawn: Tethering, Deflection, and Boundary Limits",
  "target_components": ["Comp_2_Fault_Detector", "Comp_4_Pattern_Coach"],
  "source_citations": [
    "DE_LA_VILLA_2021: Chapter 1, Pattern 2, pp. 40-47 (Jakovenko-Akobian 2000; Votava-Simacek 2003; Capablanca-Conde 1919; Andres-De la Villa 1999; Grochowalski-Chapman 2010)",
    "DE_LA_VILLA_2021: Chapter 9, Pattern 63, pp. 471-480 (Protected passed pawn in knight endings)",
    "DE_LA_VILLA_2008: Chapter 12, Ending 89, pp. 198-200 (Pos. 12.35-12.37) & Final Test 14.32, p. 239"
  ],
  "target_rating_band": {
    "user_prompt_scope": "1400-2100",
    "source_explicit_scope": "Stage 1 foundational up to 1900-2000 FIDE (Ending 89); practical tournament play (Pattern 2)"
  },
  "source_derived": {
    "endgame_material_domain": "Pawn endings and Knight endings",
    "geometric_triggers": [
      "A passed pawn is defended by an adjacent friendly pawn on a neighbouring file.",
      "The defending king is restricted to the geometric square of the passed pawn and cannot capture the supporting pawn without stepping into check or allowing promotion."
    ],
    "calculation_rules": [
      "Rule 1 (King Freedom & Outflanking): Because the defending king is tethered to the square of the protected passed pawn, the stronger side's king enjoys freedom to invade the opposite wing (Jakovenko-Akobian, pp. 41-42).",
      "Rule 2 (Deflection Sacrifice of the Protected Passed Pawn): If the defending king blocks the invasion entry points while staying inside the square, calculate sacrificing the protected passed pawn (pushing it so the defending king must capture it) to decoy the enemy king away from the other wing's pawns (Jakovenko-Akobian note 49...Kb6 50.e6!+-).",
      "Rule 3 (6th-Rank Dominance, Ending 89, Pos. 12.37): When a protected passed pawn has reached the 6th rank (unless it is a rook's pawn), it always wins against a defender's single pawn because pushing to the 7th rank forces the trade of the passed pawn for both enemy pawns.",
      "Rule 4 (1-File Boundary Limit for Drawing Defense, Ending 89, Pos. 12.35-12.36; Pattern 2, Votava-Simacek & Andres-De la Villa): Against a protected passed pawn on the 5th rank or lower, the defender draws if his king can simultaneously remain inside the promotion square of the protected passed pawn AND defend his own isolated/passed pawn. This is geometrically possible ONLY if the defender's pawn lies inside the square of the protected passed pawn or at most ONE file outside that square. If the defender's pawn lies TWO or more files outside the square, the defending king cannot defend both and loses.",
      "Rule 5 (Structural Rigidity Hazard, Capablanca-Conde 1919, pp. 43-44): A central protected passed pawn (e.g., Black d4 supported by c5) can render its own structure rigid; if the opponent can create two widely separated passed pawns on the wings (a-file and g-file), the two separated passed pawns defeat the protected passed pawn.",
      "Rule 6 (Knight Ending Reversal, Pattern 63, pp. 471-480): In knight endings, a protected passed pawn is much less effective than in pawn endings because the defending knight can blockade the passed pawn directly in front while simultaneously attacking its supporting pawn."
    ],
    "quantitative_thresholds": "Maximum 1-file distance outside the promotion square for defending king dual-duty (Ending 89, p. 199)."
  },
  "proposed_engineering_interpretation": {
    "comp_2_4_trigger_predicate": "is_passed_pawn(P, side) && is_defended_by_pawn(P, side)",
    "dual_duty_draw_check": "Let Sq(P) = promotion_square_zone(P, side_to_move). Let Def_Zone = attack_squares(defender_pawn). Draw_Feasible iff intersection(King_Neighborhood(Def_Zone), Sq(P)) != empty (i.e., file_distance(defender_pawn, Sq(P)) <= 1)."
  }
}
```

### 1.3 Quality of Pawn Majorities
```json
{
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "DLV_PAT_03_PAWN_MAJORITY_QUALITY",
  "pattern_name": "Classification and Transformation of Pawn Majorities",
  "target_components": ["Comp_2_Fault_Detector", "Comp_4_Pattern_Coach"],
  "source_citations": [
    "DE_LA_VILLA_2021: Introduction, p. 30 (Algernoon-Ngazio2000)",
    "DE_LA_VILLA_2021: Chapter 1, Pattern 3, pp. 47-56 (Abrisqueta-Labiano 2016; Hernandez-Ruiz de la Torre 2003; Olmo-Zamarbide 2005)",
    "DE_LA_VILLA_2021: Chapter 1, Pattern 15, pp. 143-149 (Doubled pawns in majorities)",
    "DE_LA_VILLA_2021: Chapter 16, Exercise 7, p. 777 & Solution, p. 832 (Laube-Herrera 2009)"
  ],
  "target_rating_band": {
    "user_prompt_scope": "1400-2100",
    "source_explicit_scope": "Junior/amateur to master practical endings (Pattern 3)"
  },
  "source_derived": {
    "endgame_material_domain": "Pawn endings",
    "geometric_triggers": [
      "Asymmetrical wing pawn majorities (e.g., 3 vs. 2, 2 vs. 1, 4 vs. 2) where kings must either support their own majority or restrain the opponent's majority."
    ],
    "calculation_rules": [
      "Classification Rule (p. 47-48): Evaluate every majority into one of four states: (1) Unstoppable (cannot be destroyed and promotes on its own), (2) Invulnerable-Active (cannot be destroyed by enemy pawns/king and forces the enemy king to stand watch to prevent an unstoppable passed pawn), (3) Invulnerable-Passive (cannot be destroyed, e.g., pawns on a4, b5, c5 vs. a7, b7, but cannot advance without self-destructing and does not tie down the enemy king), (4) Vulnerable (can be destroyed or crippled by an enemy pawn lever or king invasion), or (5) Useless/Devalued (crippled by doubled pawns or blockades so it cannot produce a passed pawn).",
      "Upgrade Rule (Abrisqueta-Labiano, p. 49, 51...g5!): Immediately advance the unopposed pawn of a 3-vs-2 majority (e.g., pawns f6, g6, g7 vs. g3, h2 -> play ...g5! and ...f5!) so that if the enemy king abandons the wing to queen a distant passed pawn, he cannot capture the rear pawn of the majority without allowing the front pair to create a fast passed pawn.",
      "Strike-Before-Consolidation Rule (Hernandez-Ruiz de la Torre, p. 51, 39.h3! & Olmo-Zamarbide, p. 54, 28.h4!): When facing a vulnerable enemy majority (e.g., Black pawns e5, g4, h5 vs. White e4, h2), strike immediately with the rook's pawn lever (h2-h3! or h2-h4!) to force an exchange before the opponent pushes ...h4! to make their majority invulnerable.",
      "Anti-Overextension Rule (Olmo-Zamarbide, p. 54, 30.a5?): In a 3-vs-2 majority (e.g., a4, b5, c5 vs. a7, b7), keep the structure on a4-b5-c5 (Invulnerable-Passive). Advancing a4-a5? when the c-pawn is on c4 or c5 makes the majority vulnerable to the undermining lever ...a6! or ...b6!, which destroys the majority and creates separated passed pawns for the defender."
    ],
    "quantitative_thresholds": "unknown"
  },
  "proposed_engineering_interpretation": {
    "comp_2_4_trigger_predicate": "wing_pawn_count(side, wing) > wing_pawn_count(opponent, wing)",
    "overextension_detector": "Flag move `a4-a5` (or `h4-h5`) when friendly pawns are on `(a4, b5, c4/c5)` and enemy pawns are on `(a6/a7, b7)` if opponent has legal response `...a6` or `...b6` that equalizes or wins."
  }
}
```

### 1.4 King Entry & The Useless Central Passed Pawn (Central Defile)
```json
{
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "DLV_PAT_04_05_KING_ENTRY_CENTRAL_DEFILE",
  "pattern_name": "King Entry Barriers and the Useless Central Passed Pawn",
  "target_components": ["Comp_2_Fault_Detector", "Comp_4_Pattern_Coach"],
  "source_citations": [
    "DE_LA_VILLA_2021: Chapter 1, Pattern 4, pp. 56-61 (Series Pos. 1-3; Alexander-Menchik 1937; Berbatov-Chatterjee 2010; Romero-Speelman 1986)",
    "DE_LA_VILLA_2021: Chapter 1, Pattern 5, pp. 62-68 (Series 'The central defile' Pos. 1-3; Adams-Carlsen 2012; Del Carmen-Pedchenko 2018)"
  ],
  "target_rating_band": {
    "user_prompt_scope": "1400-2100",
    "source_explicit_scope": "Junior/amateur to elite tournament practice (Patterns 4 & 5)"
  },
  "source_derived": {
    "endgame_material_domain": "Pawn endings (and Queen/Rook exchange transitions into pawn endings)",
    "geometric_triggers": [
      "Opposing pawn chains are mutually rammed on the 4th and 5th ranks (e.g., b4/b5, d4/d5, g4/g5), sealing 5 to 8 files against king penetration.",
      "Central Defile (Pattern 5): Both wings are locked by rammed pawns (e.g., b5/b6, c4/c5 and g4/g5), leaving only a narrow 1-file or 2-file passage in the centre (the d/e-files) where one side has an extra central passed pawn."
    ],
    "calculation_rules": [
      "Barrier Audit Before Simplifying (Alexander-Menchik, pp. 58-59; Del Carmen-Pedchenko, p. 67): Never exchange queens/rooks or recapture a pawn in a way that allows the defender to lock the last open wing file (e.g., 47.g4?! fxg4 48.hxg4? g5!= instead of 48.f5! guaranteeing king entry).",
      "Useless Central Passed Pawn Rule (Pattern 5, Schematic p. 64 & Del Carmen-Pedchenko p. 68): When wings are locked and only a central defile exists, an extra central passed pawn (e.g., White d4/d5) is useless for winning if the defending king can blockade the defile (e.g., answering Kd4 with ...Kd6!) and both sides have sufficient reserve tempi.",
      "Self-Obstruction & Timely Sacrifice Rule (Pattern 5, Series Pos. 2, p. 63 & Adams-Carlsen 2012, p. 65-67): A central passed pawn in the defile can obstruct its own king from penetrating. To win, the stronger side must sacrifice the central passed pawn (`53...e4! 54.Kf4 e3! 55.Kf3 Ke6!`) at the exact moment that forces the defending king backward or deflects it so the attacking king can penetrate toward a secondary target (such as `g4`). Waiting even one move (`53...Ke6? 54.Kf3 Kf6 55.Ke4 Ke6 56.Ke3=`) misses the win."
    ],
    "quantitative_thresholds": "5, 6, 7, or 8 files blocked by rammed pawns and theirdiagonal attack squares (Pattern 4, p. 57)."
  },
  "proposed_engineering_interpretation": {
    "comp_2_4_trigger_predicate": "count_blocked_files_across_4th_5th_rank(pos) >= 6",
    "central_defile_sacrifice_check": "If stronger_side has extra central passed pawn P_c on file d or e, and wings are locked, evaluate 1-ply push `P_c` (unprotected) to check if it forces enemy king retreat and opens king invasion path."
  }
}
```

### 1.5 The Bodycheck (Shouldering)
```json
{
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "DLV_PAT_06_BODYCHECK",
  "pattern_name": "The Bodycheck (Shouldering) and Multi-Route Selection",
  "target_components": ["Comp_2_Fault_Detector", "Comp_4_Pattern_Coach"],
  "source_citations": [
    "DE_LA_VILLA_2021: Chapter 1, Pattern 6, pp. 68-72 (Glek-Lerner 1986; Rogers-Shirov 1990)",
    "DE_LA_VILLA_2021: Chapter 1, Pattern 7, p. 77 (Ehlvest-Rausis note 36.Kc5!!)",
    "DE_LA_VILLA_2021: Chapter 16, Exercise 8, p. 833 (Asqui-Silva) & Exercise 56, p. 894 (Jansa-Watson)",
    "DE_LA_VILLA_2008: Introduction, p. 22 ('The king's multiple routes'); Ending 24, pp. 74-76; Ending 80, pp. 175-176; Ending 82, pp. 177-181"
  ],
  "target_rating_band": {
    "user_prompt_scope": "1400-2100",
    "source_explicit_scope": "Stage 1 & 2 (2008 Intro, Ending 24, 80, 82) and practical play up to GM level (Pattern 6)"
  },
  "source_derived": {
    "endgame_material_domain": "Pawn endings, Rook vs. Pawns, Bishop/Knight vs. Pawns",
    "geometric_triggers": [
      "Both kings are racing toward the same target square or wing, or one king is attempting to return from a corner/flank to stop a passed pawn.",
      "The active king has multiple shortest-path routes (diagonal vs. orthogonal) to its target, one of which passes adjacent to the enemy king's path."
    ],
    "calculation_rules": [
      "Distinction from Opposition (Pattern 6, Glek-Lerner, p. 69): Bodychecking and opposition are distinct concepts. Place the king on the square that physically blocks the enemy king's forward/lateral trajectory toward the target wing (e.g., `52...Ke6!` against `Kf8` blocks `Ke7/Kd7`, whereas direct vertical opposition `52...Kf6?` allows `53.Ke8 Ke6 54.Kd8=`).",
      "Dual-Purpose Diagonal Routing (2008 Intro, p. 22 & Ending 80, Pos. 12.8-12.9): When racing to capture a pawn or reach a key square, the attacking king must choose the diagonal route that intersects and shoulders the defending king, forcing the defender to waste a tempo detouring. Conversely, the defending king must select the extreme shortest route farthest from the enemy king (e.g., Pos. 12.8, `1.Kg3!` instead of `1.Kg4? Kc2! 2.Kf3 Kd3!-+`).",
      "Corner-Exit Bodycheck (Pattern 6, Rogers-Shirov, pp. 71-72): When an enemy king captures a promoted piece in the corner (`...Kxh1`), step immediately with your king onto the file/rank two squares away (`64.Kg3!` vs. `Kh1`) to bodycheck the corner king and gain the tempo needed to escort or capture the remaining f-pawn."
    ],
    "quantitative_thresholds": "King takes 7 moves to cross the board (up to 393 shortest routes from a4 to h4; 141 routes from h4 to b4 in Pos. 12.8, p. 175)."
  },
  "proposed_engineering_interpretation": {
    "comp_2_4_trigger_predicate": "shortest_king_paths(K_active, target_sq).count > 1 && distance(K_active, K_passive) <= 3",
    "route_selection_rule": "For attacker: select step s in shortest_king_paths(K_active, target_sq) that minimizes count(shortest_king_paths(K_passive, def_target_sq) disjoint from king_control_zone(s)). For defender: select step s that maximizes min_chebyshev_distance(s, K_active)."
  }
}
```

### 1.6 The Isolated Pawn in Pawn Endings
```json
{
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "DLV_PAT_07_ISOLATED_PAWN",
  "pattern_name": "The Isolated Pawn: Invasion Squares, Pawn Guards, and Simplifying Breaks",
  "target_components": ["Comp_2_Fault_Detector", "Comp_4_Pattern_Coach"],
  "source_citations": [
    "DE_LA_VILLA_2021: Chapter 1, Pattern 7, pp. 72-84 (Series Pos. 1-3; Perez-Noguera 2009; Ehlvest-Rausis 1995; Suba-Laiz 2015; Franco-Illescas 1990)"
  ],
  "target_rating_band": {
    "user_prompt_scope": "1400-2100",
    "source_explicit_scope": "1900-2600+ tournament practice (Pattern 7)"
  },
  "source_derived": {
    "endgame_material_domain": "Pawn endings",
    "geometric_triggers": [
      "One side has an isolated central pawn (typically `d5` or `d4`), and the attacker's king can occupy the blockade square directly in front of it (`d4` or `d5`)."
    ],
    "calculation_rules": [
      "Two Structural Threats Against the Defender (Conclusions, p. 84): Once the attacker's king occupies the square in front of the isolani, the defender faces (a) the creation of a lateral passed pawn on the wing, and (b) king invasion on one of the two squares laterally adjacent to the isolani (e.g., `c5` and `e5` when the isolani is on `d5`).",
      "Defender's Primary Rule (Series Pos. 1-3, pp. 73-74; Franco-Illescas, pp. 83-84): The defender must guard at least one of the two lateral invasion squares (`c5` or `e5`) securely with a pawn (e.g., pawn on `b6` with `a5` preventing `a4-a5` undermining, and/or pawn on `f6` guarding `e5`), leaving the defending king free to oscillate between the two squares behind the isolani (`d6` and `e6`) without falling into zugzwang.",
      "Attacker's Undermining Rule (Ehlvest-Rausis, pp. 75-79; Suba-Laiz, pp. 79-83): If the defender guards `c5` with a pawn on `b6` and a pawn on `a6`, the attacker must prepare and execute the flank advance `a4-a5!` to force `...bxa5 bxa5`, eliminating the pawn guard of `c5` and forcing a race or zugzwang using reserve tempi (`f2-f3`, `g3-g4`).",
      "Simplifying Break to Dominant King (Suba-Laiz note 40.Kg3!, p. 81): If the defender's king steps away or weakens `e5`, the attacker can prepare a central pawn break (`e3-e4! dxe4 Kxe4`) to liquidate the isolani and reach a symmetrical pawn ending with a dominant king."
    ],
    "quantitative_thresholds": "unknown"
  },
  "proposed_engineering_interpretation": {
    "comp_2_4_trigger_predicate": "has_isolated_pawn(defender, d5) && can_occupy(attacker_king, d4)",
    "invasion_square_audit": "Check pawn_control(defender, c5) and pawn_control(defender, e5). If both are false -> decisive advantage for attacker (Series Pos. 1). If c5 is guarded by b6 but a4-a5 lever is available -> flag `a4-a5!` as primary candidate plan."
  }
}
```

### 1.7 Pawn Breakthroughs & The `g3-g4` Counter-Break
```json
{
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "DLV_PAT_08_BREAKTHROUGH",
  "pattern_name": "Pawn Breakthroughs and the Poisonous g3-g4 Counter-Break",
  "target_components": ["Comp_2_Fault_Detector", "Comp_4_Pattern_Coach"],
  "source_citations": [
    "DE_LA_VILLA_2021: Chapter 1, Pattern 8, pp. 85-97 (Capablanca-Ed. Lasker 1913; Halumbirek 1962; Cuadras-Pomar 1974; Grachev-Potkin 2009; Kharlov-Ernst 1992; Simic-Nikolic 1981)",
    "DE_LA_VILLA_2021: Chapter 1, Pattern 15, pp. 145-146 (Kuznetsov-Zelenskikh 1971)",
    "DE_LA_VILLA_2021: Chapter 16, Exercise 18, p. 782 & Solution, p. 846 (Yaben-Arrese Igor 2012)",
    "DE_LA_VILLA_2008: Chapter 12, Ending 92, pp. 202-203 (Pos. 12.41-12.42)"
  ],
  "target_rating_band": {
    "user_prompt_scope": "1400-2100",
    "source_explicit_scope": "Stage 1 foundational (Ending 92, up to 2000 FIDE) through 2600+ GM practice (Pattern 8)"
  },
  "source_derived": {
    "endgame_material_domain": "Pawn endings",
    "geometric_triggers": [
      "Mobile pawn chains or majorities facing each other on the 4th/5th/6th ranks while the enemy king is outside the promotion square of at least one candidate pawn.",
      "Doubled pawns in the defender's structure (e.g., `g2, g3` or `b2, b3`), which reduce pawn-capture flexibility and facilitate breakthroughs (Pattern 8, p. 89; Pattern 15, p. 145).",
      "Counter-break trigger: Defender has pawns on `g3` and `h4` (plus another pawn on the queenside/centre) facing attacker's pawns on `f6, g6, h5`."
    ],
    "calculation_rules": [
      "Rule 1 (3-vs-3 Triad Breakthrough, Ending 92, Pos. 12.41): With `a5, b5, c5` vs. `a7, b7, c7`, play `1.b6!`: if `1...axb6 2.c6! bxc6 3.a6+-`; if `1...cxb6 2.a6! bxa6 3.c6+-`. Defender prevents this with `1...b6!`.",
      "Rule 2 (Advance Opposed Pawn First / Backward Candidate, Ending 92 Pos. 12.42; Capablanca-Lasker; Grachev-Potkin): When `g5, h5` face `g6, h7`, play `1.h6!` first (fixing `h7`) and then `2.g6!`. In multi-file breakthroughs (Grachev-Potkin `36...c4!`, Yaben-Arrese `43...c3!`), advance the pawn that temporarily leaves the main candidate backward in order to block the enemy king's approach square (`d3` or `e3`) and clear the file for the outside pawn.",
      "Rule 3 (The Poisonous g3-g4 Counter-Break, Pattern 8, pp. 92-97): When an attacker with `f6, g6, h5` against `g3, h4` carelessly plays `...g5?`, the defender must reply `g4!`. After `...hxg4` (or `...gxh4 gxh5`), `h5-h6-h7` creates a fast outside passed h-pawn while the defender's king easily halts the attacker's central/f-pawns, or wins the resulting queening race with check (Simic-Nikolic, `55.e8Q+`)."
    ],
    "quantitative_thresholds": "unknown"
  },
  "proposed_engineering_interpretation": {
    "comp_2_4_trigger_predicate": "exists_pawn_sacrifice_sequence(side, depth <= 5) -> creates_unstoppable_passed_pawn(side)",
    "g3_g4_counterbreak_detector": "If defender has pawns on (g3, h4) [or (g6, h5) for Black] and attacker plays `...g5` [or `g4`] from (f6, g6, h5), trigger tactical alert for `g4!` [or `...g5!`]."
  }
}
```

### 1.8 Separated Passed Pawns vs. Connected Passed Pawns & The Floating Square
```json
{
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "DLV_PAT_09_SEPARATED_VS_CONNECTED_PAWNS",
  "pattern_name": "Separated Passed Pawns vs. Connected Passed Pawns and the Floating Square",
  "target_components": ["Comp_2_Fault_Detector", "Comp_4_Pattern_Coach"],
  "source_citations": [
    "DE_LA_VILLA_2021: Chapter 1, Pattern 9, pp. 97-101 (McShane-Carlsen 2011 variation; Taimanov-Botvinnik 1952; Galvan-Esparza 2012)",
    "DE_LA_VILLA_2021: Chapter 16, Exercise 19, p. 847 (De la Villa-Genro 2018) & Exercise 99, p. 954 (Carlsson-Shevchenko 2019)",
    "DE_LA_VILLA_2008: Chapter 12, Ending 78, pp. 170-172 & Ending 88, pp. 196-198 (Pos. 12.32-12.34)"
  ],
  "target_rating_band": {
    "user_prompt_scope": "1400-2100",
    "source_explicit_scope": "Stage 2 (Ending 78, 88) and practical play (Pattern 9)"
  },
  "source_derived": {
    "endgame_material_domain": "Pawn endings",
    "geometric_triggers": [
      "One side has (or can create via an immediate pawn break) two separated passed pawns, while the opponent has two (or three) connected passed pawns.",
      "One king must deal with separated passed pawns while the other king deals with connected passed pawns."
    ],
    "calculation_rules": [
      "Core Principle (Pattern 9, p. 97): Because the king is a short-range piece, it can easily blockade or contain a cluster of two or three connected passed pawns from squares directly in front of them, whereas a king cannot simultaneously stop two widely separated passed pawns.",
      "Rule of the Floating Square (Ending 88, p. 196; Exercise 19, p. 847; Exercise 99, p. 954): For two separated passed pawns on the same rank, construct a square whose side length equals the file distance between the two pawns (with the two pawns at two vertices). If this 'floating square' reaches the 8th (promotion) rank, the two pawns promote on their own against a lone king without king support. If it does not reach the 8th rank: (a) separated by 2 files -> the defending king captures both; (b) separated by 3 files -> the defending king holds both on the 3 central control squares (e.g., c3, c4, c5 against a4/e4) provided the other side has spare moves, but cannot capture them unless they advance; (c) separated by 1 file -> the pawns defend each other and win if they can put the defending king in zugzwang (Pos. 12.34).",
      "Containment Rule Against Connected Trio (Pattern 9, Galvan-Esparza, p. 101): When a single king contains three connected enemy passed pawns (e.g., e4, f4, g4) while its own separated passed pawns advance, on any advance of one of the three connected pawns to the 6th rank (e.g., ...g3+ or ...e3), the defending king must step to the square directly in front of the pawn on the 6th rank (41.Kg2 e3 42.Kf3!+-).",
      "Tempo Urgency Rule (McShane-Carlsen variation, p. 97; Galvan-Esparza, p. 100): Create the second separated passed pawn immediately by pawn break (`74.g4!!` or `35.e4!!`) rather than wasting a tempo capturing a harmless enemy pawn (`74.Kxe2??`) or moving the king."
    ],
    "quantitative_thresholds": "Floating square side length = |file(P1) - file(P2)| + 1 squares; reaches rank 8 (White) or rank 1 (Black)."
  },
  "proposed_engineering_interpretation": {
    "comp_2_4_trigger_predicate": "count_passed_pawns(side) >= 2 && file_distance(P1, P2) >= 2",
    "floating_square_check": "Let d = abs(file(P1) - file(P2)). When rank(P1) == rank(P2) == r (for White), pawns are self-sustaining against a lone king iff (r + d >= 8)."
  }
}
```

### 1.9 The Dominant King
```json
{
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "DLV_PAT_10_DOMINANT_KING",
  "pattern_name": "The Dominant King in Symmetrical and Quasi-Symmetrical Structures",
  "target_components": ["Comp_2_Fault_Detector", "Comp_4_Pattern_Coach"],
  "source_citations": [
    "DE_LA_VILLA_2021: Chapter 1, Pattern 10, pp. 101-108 (Series Pos. 1-3; Atipov-Alfaro 2016; Kasparov-Karpov 1986 variation)"
  ],
  "target_rating_band": {
    "user_prompt_scope": "1400-2100",
    "source_explicit_scope": "Junior/amateur (Atipov-Alfaro) to World Championship level (Kasparov-Karpov)"
  },
  "source_derived": {
    "endgame_material_domain": "Pawn endings",
    "geometric_triggers": [
      "Symmetrical or nearly symmetrical pawn structures (e.g., blocked central d4/d5 pawns with open c- and b-files) where one king can step onto a more advanced rank (4th or 5th rank) closer to the base of the opponent's pawn islands."
    ],
    "calculation_rules": [
      "First-Mover Advantage in Symmetrical Open-Flank Structures (Series Pos. 1-3, pp. 102-103): Even in a completely symmetrical position (e.g., White Kd3, pawns b3, d4, f3, g2, h2 vs. Black Kd6, pawns b6, d5, f6, g7, h7), the side to move first wins by force by seizing the flank invasion square (`30...Kc6! 31.Kc3 Kb5!`), establishing a dominant king.",
      "Outflanking + Reserve Tempi Execution (Atipov-Alfaro, pp. 104-106): Once the king occupies the dominant square (`Kb5` or `Kb4`), alternate between threatening further outflanking (`...Ka4-b3`) and exchanging reserve pawn tempi on the kingside (`...g5`, `...h6`, `...b5`) until the defender exhausts all safe pawn moves and must yield ground with the king.",
      "Creating a Secondary Weakness on the Other Wing (Kasparov-Karpov 1986 variation, pp. 106-108): When the dominant king penetrates to `a6` against `Kb8` and pawns `a7, b6`, do not liquidiate the queenside prematurely if the resulting king cannot enter the kingside; first advance the kingside pawns (`38.f5 h5 39.h4!`) to weaken the 3rd/6th rank (`e6` or `f6`) before executing the queenside break `a4-a5`."
    ],
    "quantitative_thresholds": "unknown"
  },
  "proposed_engineering_interpretation": {
    "comp_2_4_trigger_predicate": "is_symmetrical_pawn_structure(pos) && exists_open_flank_corridor(pos) && rank_advance(K_attacker) > rank_advance(K_defender)",
    "coaching_directive": "Prioritize immediate king invasion to the 4th/5th rank on the open flank before spending any reserve pawn tempi on the closed wing."
  }
}
```

### 1.10 Reserve Tempi, Steinitz's Rule, and Bird's Rule
```json
{
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "DLV_PAT_11_RESERVE_TEMPI",
  "pattern_name": "Reserve Tempi, Steinitz's Rule, and Bird's Colour Rule",
  "target_components": ["Comp_2_Fault_Detector", "Comp_4_Pattern_Coach"],
  "source_citations": [
    "DE_LA_VILLA_2021: Chapter 1, Pattern 11, pp. 108-115 (Series Pos. 1-3; Lundvik-Mohammadi 2004; Zamarbide-Benitez 2005)",
    "DE_LA_VILLA_2021: Chapter 1, Pattern 14.5, pp. 141-142 (Sokolov-Hellsten 1997)",
    "DE_LA_VILLA_2021: Chapter 16, Exercise 65, p. 805 & Solution, p. 904 (Yrjola-Kosonen 1990)",
    "DE_LA_VILLA_2008: Chapter 1, Ending 3, pp. 36-37 & Chapter 12, Ending 87, pp. 190-195 (Steinitz's Rule & Bird's Rule)"
  ],
  "target_rating_band": {
    "user_prompt_scope": "1400-2100",
    "source_explicit_scope": "Stage 1 foundational (Ending 87) to tournament practice (Pattern 11)"
  },
  "source_derived": {
    "endgame_material_domain": "Pawn endings",
    "geometric_triggers": [
      "Kings face each other across a line of blocked pawns or contested invasion squares where direct progress is impossible without forcing the opponent's king to move first (reciprocal or unilateral zugzwang).",
      "One or both sides possess unblocked non-passed pawns that can safely advance 1 or 2 squares without being captured."
    ],
    "calculation_rules": [
      "Steinitz's Rule (Pattern 11, p. 108; Ending 87, p. 191): Keep unmoved pawns on their initial 2nd rank as long as possible so they retain the option to advance either one or two squares, allowing control over the parity of reserve tempi.",
      "Do Not Spend Reserve Tempi Before the Standoff (Zamarbide-Benitez, pp. 111-115): Never advance a reserve pawn (e.g., `35.g4?`) before the kings have reached their maximum confrontation squares (`Kf4` vs. `Ke6`). First manoeuvre with the king; if both sides hold a reserve tempo, use king triangulation (`37.Ke2! Ke5 38.Ke3 Kd6 39.Kd2!`) to threaten a pawn and force the opponent to spend his reserve tempo first.",
      "Single-Step Conservation in Corner Traps (Sokolov-Hellsten, pp. 141-142): When trapping an enemy king on `a5/a6/a7` in front of its own `a4`-pawn, advance your reserve pawn one square at a time (`46...h6!`, `48...h5!`, `50...h4!`) rather than two squares (`46...h5?`), matching each step of the trapped king.",
      "Bird's Colour Rule (Ending 87, pp. 193-194; Final Test 14.06, p. 235): In `K + g + h` vs. `K + h` endings once the attacking king reaches `h6` (or when the defending king on `g7` prepares for `Kh6`), 'when the kings occupy same-coloured squares, the pawns should occupy same-coloured squares, and when the kings occupy opposite-coloured squares, the pawns should occupy opposite-coloured squares' so that the `g5-g6` break arrives when the defending king is on `h8`."
    ],
    "quantitative_thresholds": "1-square vs. 2-square pawn advances from the 2nd/7th rank."
  },
  "proposed_engineering_interpretation": {
    "comp_2_4_trigger_predicate": "is_pawn_endgame(pos) && count_safe_pawn_moves(side) >= 1",
    "premature_tempo_burn_detector": "Flag any safe non-passed pawn push when the player's king has not yet reached its maximum non-zugzwang confrontation square and a neutral king move preserves the evaluation."
  }
}
```

### 1.11 The Opposition and Its Variants (Direct, Distant, Diagonal)
```json
{
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "DLV_PAT_12_OPPOSITION_VARIANTS",
  "pattern_name": "Direct, Distant, and Diagonal Opposition Rules",
  "target_components": ["Comp_2_Fault_Detector", "Comp_4_Pattern_Coach"],
  "source_citations": [
    "DE_LA_VILLA_2021: Chapter 1, Pattern 12, pp. 115-125 (Montoya-Lopez 2020; Strikovic-Georgiev 2004; Nikologorsky-Cherenkov 2008; Ramesh-Bakre 1999; Inarkiev-Karjakin 2019; Firouzja-Carlsen 2020; Carlsen-Kasparov 2020; Staunton-Williams 1851)",
    "DE_LA_VILLA_2021: Chapter 16, Exercise 42, p. 794 & Solution, p. 876 (Adams-Lautier 2016)",
    "DE_LA_VILLA_2008: Chapter 1, Endings 2 & 3, pp. 29-36"
  ],
  "target_rating_band": {
    "user_prompt_scope": "1400-2100",
    "source_explicit_scope": "Stage 1 foundational (Endings 2 & 3) through elite GM practice (Pattern 12)"
  },
  "source_derived": {
    "endgame_material_domain": "Pawn endings (and Rook-to-Pawn endgame transitions)",
    "geometric_triggers": [
      "Direct Opposition: Kings on the same file or rank separated by 1 square.",
      "Distant Opposition: Kings on the same file or rank separated by an odd number of squares > 1 (3 or 5 squares).",
      "Diagonal Opposition: Kings separated diagonally by 1 square (e.g., `Kd4` and `Kf6`, or `Kd4` and `Kc6`)."
    ],
    "calculation_rules": [
      "Rule 1 (Losing Opposition via Unavailable Squares, 2008 Ending 2 Pos. 1.7 & Ending 3 Pos. 1.12): Direct or distant opposition is immediately lost if one of the squares required to maintain it on the next move is occupied by a friendly pawn, controlled by an enemy pawn, or off the board.",
      "Rule 2 (When Distant Opposition is Mandatory, Pattern 12, pp. 118-124): Use distant opposition (3 squares apart) instead of stepping forward into direct opposition when: (a) terrain obstacles (pawns) block the direct-opposition squares (Ramesh-Bakre `5.Kh2!=` vs. `Kd2`), or (b) stepping forward into direct opposition allows the attacking king to step laterally toward an open outflanking wing where direct opposition cannot be maintained (Strikovic-Georgiev `53...Kd7!? 54.Kd3!` instead of `54.Kd5? Kc7!`; Firouzja-Carlsen `68...Kd6 69.Kd2!` instead of `69.Kc3?? Kc5-+`).",
      "Rule 3 (Diagonal Opposition as a Transition Bridge, Carlsen-Kasparov 2020, p. 124; Staunton-Williams 1851, p. 125): Diagonal opposition does not physically block the enemy king by itself; it is valid ONLY as a 1-move bridge to seize direct vertical or horizontal opposition on the next move after the attacker steps laterally (`5...Kf6 6.Kd4! Kf5 7.Kd5!` or `55...Kc6 56.Ke4!=`).",
      "Rule 4 (TheBlocked-Transition Trap in Diagonal Opposition, Montoya-Lopez 2020, p. 117): Never take diagonal opposition (`49.Kf2?` vs. `Kd4`) if your own pawn (`f3`) occupies the square needed to step into direct opposition when the enemy king outflanks (`49...Kd3!`)."
    ],
    "quantitative_thresholds": "1, 3, or 5 squares between kings on the same rank, file, or diagonal."
  },
  "proposed_engineering_interpretation": {
    "comp_2_4_trigger_predicate": "is_pawn_endgame(pos) && material_difference(pos) <= 1",
    "opposition_transition_validator": "For candidate king move K_def -> sq_d: verify that for every legal outflanking step K_att -> sq_a, there exists a legal, unattacked, unoccupied square sq_d2 in king_moves(sq_d) that establishes direct opposition to sq_a."
  }
}
```

### 1.12 Triangulation and Corresponding Squares
```json
{
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "DLV_PAT_13_TRIANGULATION_CORRESPONDING_SQUARES",
  "pattern_name": "Triangulation and the Adjacency Asymmetry Rule of Corresponding Squares",
  "target_components": ["Comp_2_Fault_Detector", "Comp_4_Pattern_Coach"],
  "source_citations": [
    "DE_LA_VILLA_2021: Chapter 1, Pattern 13, pp. 125-131 (Camacho-Ibarra 2011; Ibarra-Gomez 2001; Comparison Diagram p. 130)",
    "DE_LA_VILLA_2021: Chapter 1, Pattern 1, p. 38 (Larsen-Gligoric 1956, moves 39-42)",
    "DE_LA_VILLA_2008: Chapter 12, Ending 86, pp. 188-190 (Pos. 12.24)"
  ],
  "target_rating_band": {
    "user_prompt_scope": "1400-2100",
    "source_explicit_scope": "Stage 1/2 (Ending 86, up to 2000 FIDE) and practical tournament play (Pattern 13)"
  },
  "source_derived": {
    "endgame_material_domain": "Pawn endings",
    "geometric_triggers": [
      "Two or three primary invasion threat squares exist where the attacking king threatens to penetrate, and for each threat square there is a unique corresponding defensive square the defending king must occupy (e.g., `(d5, d3)` and `(e5, e3)` in Camacho-Ibarra; `(c4, e5)`, `(c3, d5)`, and `(b3, c5)` in Ibarra-Gomez; `(d6, d8)`, `(c5, c7)`, and `(d5, c8)` in Ending 86).",
      "Adjacency Asymmetry: The attacker has two neighbouring (mutually adjacent) reserve squares that both touch the primary corresponding squares, whereas the defender has only one reserve square touching his corresponding squares (or two reserve squares that are not mutually adjacent)."
    ],
    "calculation_rules": [
      "Step 1 (Map the Primary Corresponding Pairs): Identify the 2 or 3 critical squares where the attacker threatens to invade and pair each with the exact square the defender must occupy to parry that threat.",
      "Step 2 (Audit Reserve Access Squares - De la Villa's Rule, pp. 129, 131): Check the squares immediately behind the primary corresponding squares (within the defender's required zone, e.g., inside the square of a passed pawn). If the attacker has two neighbouring squares touching the corresponding squares (e.g., `b2` and `c2` touching `b3, c3, c4` in Ibarra-Gomez) while the defender has only one such square (`d6` touching `c5, d5, e5` while staying in the square of `f5`), the attacker can win the correspondence.",
      "Step 3 (Execute 3-Move Triangulation): Manoeuvre the king around the 3-square triangle formed by the two neighbouring reserve squares and a primary square (returning to the starting square in 3 moves instead of 2) so the defender runs out of waiting moves on his single reserve square and must step onto a primary corresponding square first.",
      "Step 4 (Repeat Against Reserve Pawn Tempi, pp. 129-130): If the defender possesses $N$ reserve pawn moves on another wing, repeat the triangulation cycle $N+1$ times until all reserve pawn moves are exhausted."
    ],
    "quantitative_thresholds": "3 tempi for king triangulation vs. 2 tempi for direct oscillation; minimum 2 connected reserve squares touching the corresponding set vs. <= 1 connected reserve square for the defender."
  },
  "proposed_engineering_interpretation": {
    "comp_2_4_trigger_predicate": "exists_corresponding_square_map(pos, pairs_count in [2, 3]) && count_connected_reserve_squares(attacker) >= 2 && count_connected_reserve_squares(defender) <= 1",
    "triangulation_path_generator": "Find 3-cycle (s1 -> s2 -> s3 -> s1) in attacker_king_graph where s1, s2, s3 maintain threats against primary invasion squares while defender_king_graph on valid defensive squares is bipartite (no odd cycle)."
  }
}
```

---

## 2. Common Amateur Endgame Blunders (`Comp 2` Fault Detector)

The following 12 `EndgameBlunderFaultSpec` JSON objects formalize the exact **1-ply mistake patterns** (`?` and `??` moves) explicitly identified by GM Jesús de la Villa that turn wins into draws or draws into losses.

### 2.1 Fault Spec 01: Abandoning Frontal Opposition for Blocked Diagonal Opposition
```json
{
  "spec_type": "EndgameBlunderFaultSpec",
  "fault_id": "COMP2_FAULT_01_BLOCKED_DIAGONAL_OPPOSITION",
  "fault_name": "Abandoning Direct Opposition for Diagonal Opposition with Blocked Transition Square",
  "severity": "DRAW_TO_LOSS",
  "source_citation": "DE_LA_VILLA_2021: Chapter 1, Pattern 12, pp. 116-117 (Montoya-Lopez, Spanish Championship U14 2020, move 49.Kf2?)",
  "source_derived": {
    "game_context": "White: Kh3, Ke2, pawns f3, f4; Black: Kd4, pawns f5, g6, h6 (after 48...Kd4). White to move.",
    "one_ply_blunder_move": "49.Kf2?",
    "correct_move": "49.Kd2! (maintaining direct horizontal opposition; if 49...g5 50.fxg5 hxg5 51.f4!=)",
    "geometric_fault_mechanism": "White steps to f2 taking diagonal opposition against Kd4, overlooking that when Black outflanks with 49...Kd3!, White cannot step to f3 to take direct vertical opposition because White's own pawn occupies f3.",
    "refutation_sequence": "49...Kd3! 50.Kg3 Ke3 51.Kh4 h5 52.Kg3 Ke2 53.h4 Ke3 (or 53...Kf1!-+)"
  },
  "proposed_engineering_interpretation": {
    "one_ply_fault_detector_rule": "is_pawn_endgame(pos) && eval_before == DRAW && eval_after == LOSS && is_diagonal_opposition(K_mover_dest, K_enemy) && exists_outflank_step(K_enemy -> sq_e) && is_occupied_by_friendly_pawn(direct_opposition_response_sq(sq_e))",
    "coaching_feedback_template": "You took diagonal opposition with {move}, but diagonal opposition only works if you can switch back to direct opposition on the next move. Because your own pawn on {blocked_sq} blocks your king, your opponent can outflank you with {refutation_move}."
  }
}
```

### 2.2 Fault Spec 02: Taking Direct Opposition Instead of Distant Opposition Against Lateral Outflanking
```json
{
  "spec_type": "EndgameBlunderFaultSpec",
  "fault_id": "COMP2_FAULT_02_DIRECT_INSTEAD_OF_DISTANT_OPPOSITION",
  "fault_name": "Stepping into Direct Opposition Instead of Distant Opposition in 2-vs-1 Pawn Endings",
  "severity": "DRAW_TO_LOSS",
  "source_citation": "DE_LA_VILLA_2021: Chapter 1, Pattern 12, pp. 118-122 (Strikovic-Georgiev 2004 / Nikologorsky-Cherenkov 2008, move 54.Kd5?; Firouzja-Carlsen, Stavanger 2020, move 69.Kc3??)",
  "source_derived": {
    "game_context": "2-vs-1 pawn ending where the defending king is holding the line against the attacker's king and extra pawn (e.g., Firouzja-Carlsen: White Kd3, pawn e4; Black Kd6, pawns e5, f6. White to move after 68...Kd6).",
    "one_ply_blunder_move": "69.Kc3?? (in Firouzja-Carlsen) or 54.Kd5? (in Nikologorsky-Cherenkov after 53...Kd7)",
    "correct_move": "69.Kd2! (in Firouzja-Carlsen, seizing distant vertical opposition; if 69...Kc6 70.Kc2! Kb6 71.Kb2!=) and 54.Kd3! (in Strikovic-Georgiev)",
    "geometric_fault_mechanism": "When the attacker's king retreats or steps toward the open wing, stepping laterally (`69.Kc3??`) or forward into direct opposition (`54.Kd5?`) allows the attacker's king to seize direct opposition on the adjacent file (`69...Kc5-+` or `54...Kc7!`) where the defender's own pawn or board geometry prevents maintaining opposition.",
    "refutation_sequence": "69...Kc5 0-1 (in Firouzja-Carlsen); 54...Kc7! 55.Kd4 Kd6 56.Kc4 Ke5-+ (in Nikologorsky-Cherenkov)"
  },
  "proposed_engineering_interpretation": {
    "one_ply_fault_detector_rule": "is_pawn_endgame(pos) && eval_before == DRAW && eval_after == LOSS && exists_legal_move(m_dist) where is_distant_opposition(m_dist.dest, K_enemy, distance == 3) && played_move != m_dist",
    "coaching_feedback_template": "In this 2-vs-1 pawn ending, stepping to {move} allows the enemy king to seize opposition on the open flank with {refutation_move}. You needed to maintain distant opposition (3 squares apart) with {best_move} so you could match whichever file the enemy king chose."
  }
}
```

### 2.3 Fault Spec 03: Missing Diagonal Opposition on the Wing
```json
{
  "spec_type": "EndgameBlunderFaultSpec",
  "fault_id": "COMP2_FAULT_03_MISSED_WING_DIAGONAL_OPPOSITION",
  "fault_name": "Failing to Seize Diagonal Opposition Against a Wing Outflank",
  "severity": "DRAW_TO_LOSS",
  "source_citation": "DE_LA_VILLA_2021: Chapter 1, Pattern 12, pp. 124-125 (Staunton-Williams, London 1851, move 56.Ke5??; Carlsen-Kasparov 2020 variation, move 9.Kd4?)",
  "source_derived": {
    "game_context": "Staunton-Williams: White Kd4, pawn g5; Black Kc6, pawns g6, h5 (after 55...Kc6). White to move.",
    "one_ply_blunder_move": "56.Ke5??",
    "correct_move": "56.Ke4!= (seizing diagonal opposition so that 56...Kd6 is met by 57.Kd4 and 56...Kc5 is met by 57.Ke5)",
    "geometric_fault_mechanism": "When the attacking king steps to `c6` threatening to outflank via `c5-d4`, advancing to `e5` abandons control of `d5/e4` and allows `56...Kc5` where Black outflanks and queens the h-pawn. Diagonal opposition (`56.Ke4!`) is the unique bridge that covers both `d6` and `c5`.",
    "refutation_sequence": "56...Kc5 57.Kf6 h4 58.Kxg6 h3 59.Kf7 h2 60.g6 h1Q-+"
  },
  "proposed_engineering_interpretation": {
    "one_ply_fault_detector_rule": "is_pawn_endgame(pos) && eval_before == DRAW && eval_after == LOSS && exists_unique_saving_move(m_diag) where is_diagonal_opposition(m_diag.dest, K_enemy)",
    "coaching_feedback_template": "With {move}, you allowed the enemy king to outflank you via {refutation_move}. The only saving move was {best_move}, taking diagonal opposition so you can answer a step forward or a lateral step with direct opposition."
  }
}
```

### 2.4 Fault Spec 04: Taking Direct Opposition Instead of Delivering a Bodycheck
```json
{
  "spec_type": "EndgameBlunderFaultSpec",
  "fault_id": "COMP2_FAULT_04_OPPOSITION_INSTEAD_OF_BODYCHECK",
  "fault_name": "Confusing Direct Opposition with a Path-Obstructing Bodycheck",
  "severity": "WIN_TO_DRAW_OR_DRAW_TO_LOSS",
  "source_citation": "DE_LA_VILLA_2021: Chapter 1, Pattern 6, pp. 69-70 (Glek-Lerner, Tallinn 1986, analysis of 52...Kf6? and 52...Ke4?) & Exercise 56, p. 894 (Jansa-Watson 1991, move 60.g4?)",
  "source_derived": {
    "game_context": "Glek-Lerner: White Kf8, pawn a2; Black Kf5, pawns b7, b4. Black to move. Also Jansa-Watson: White Kd4, pawns a5, g2; Black Kb5, pawns a6, b7, e6. White to move.",
    "one_ply_blunder_move": "52...Kf6? or 52...Ke4? (in Glek-Lerner); 60.g4? (in Jansa-Watson)",
    "correct_move": "52...Ke6! (in Glek-Lerner, bodychecking the white king along the e-file); 60.Ke4! Kc5 61.Ke5! (in Jansa-Watson, bodychecking the black king)",
    "geometric_fault_mechanism": "Players either race directly toward the pawns (`52...Ke4?` or `60.g4?`) or take routine frontal opposition (`52...Kf6?`), failing to place their king on the file/rank that physically obstructs the enemy king's approach path (`52...Ke6!`).",
    "refutation_sequence": "In Glek-Lerner after 52...Kf6?: 53.Ke8 Ke6 54.Kd8 Kd6 55.Kc8 Kc6 56.Kb8 Kb6 57.Ka8= (draw instead of win)."
  },
  "proposed_engineering_interpretation": {
    "one_ply_fault_detector_rule": "is_pawn_endgame(pos) && eval_drop_ flips_outcome(move) && is_king_move(best_move) && obstructs_enemy_king_shortest_path(best_move.dest, K_enemy, target_wing)",
    "coaching_feedback_template": "Instead of {move}, your king needed to deliver a bodycheck with {best_move}, physically standing in the path of the enemy king and forcing it to take a longer detour."
  }
}
```

### 2.5 Fault Spec 05: Burning a Reserve Tempo Prematurely
```json
{
  "spec_type": "EndgameBlunderFaultSpec",
  "fault_id": "COMP2_FAULT_05_PREMATURE_RESERVE_TEMPO_BURN",
  "fault_name": "Spending a Reserve Pawn Tempo Before Reaching the Critical King Standoff",
  "severity": "WIN_TO_DRAW",
  "source_citation": "DE_LA_VILLA_2021: Chapter 1, Pattern 11, pp. 111-114 (Zamarbide-Benitez, La Roda 2005, move 35.g4? and analysis move 38.g4?) & Pattern 8, p. 86 (Capablanca-Ed. Lasker 1913, move 39.f5?)",
  "source_derived": {
    "game_context": "Zamarbide-Benitez: White Kf3, pawns a3, b2, c3, e4, g3; Black Ke5, pawns a4, b4, c4, c5, f7. White to move.",
    "one_ply_blunder_move": "35.g4?",
    "correct_move": "35.Ke3! (preserving the g3-g4 reserve tempo until Black is forced by king triangulation to spend ...b4-b3 first)",
    "geometric_fault_mechanism": "White advances `35.g4?` prematurely before the kings reach the critical `Kf4` vs. `Ke6` standoff. Black replies `35...f6!`, holding back `...b3`, and when White plays `36.Ke3 Kd6 37.Kf4 Ke6`, White has no reserve tempo left to pass the move to Black and cannot reach the dominant `f5` square.",
    "refutation_sequence": "35...f6! 36.Ke3 Kd6 37.Kf4 Ke6="
  },
  "proposed_engineering_interpretation": {
    "one_ply_fault_detector_rule": "is_pawn_endgame(pos) && eval_before == WIN && eval_after == DRAW && is_non_passed_pawn_advance(move) && is_king_move(best_move)",
    "coaching_feedback_template": "Pushing {move} spent your vital reserve tempo too early! In pawn endings, hold spare pawn moves in reserve and manoeuvre with your king first ({best_move}) so you can use the pawn tempo at the exact moment the kings reach a mutual zugzwang standoff."
  }
}
```

### 2.6 Fault Spec 06: Triggering the Opponent's `g3-g4` Counter-Breakthrough
```json
{
  "spec_type": "EndgameBlunderFaultSpec",
  "fault_id": "COMP2_FAULT_06_ALLOWING_G4_COUNTERBREAK",
  "fault_name": "Careless ...g5? Advance Triggering the Opponent's g3-g4! Counter-Breakthrough",
  "severity": "DRAW_TO_LOSS",
  "source_citation": "DE_LA_VILLA_2021: Chapter 1, Pattern 8, pp. 93-96 (Kharlov-Ernst, Haninge 1992, move 47...g5?; Simic-Nikolic, Vrsac 1981, move 44...g5?) & Pattern 7, p. 83 (Suba-Laiz 2015, move 43.Kb6?? missing 43.g4!)",
  "source_derived": {
    "game_context": "Kharlov-Ernst: White Ke3, pawns c4, g3, h4; Black Ke5, pawns f6, g6, h5. Black to move.",
    "one_ply_blunder_move": "47...g5?",
    "correct_move": "47...Kd6! (or 47...Ke6= / 47...Kf5=)",
    "geometric_fault_mechanism": "Black pushes `47...g5?` to mobilize his kingside majority or fix White's kingside, overlooking that White's `g3` and `h4` pawns can immediately execute the `48.g4!` counter-breakthrough, creating an unstoppable outside passed h-pawn that works in tandem with White's c-pawn.",
    "refutation_sequence": "48.g4! hxg4 (or 48...gxh4 49.gxh5+-) 49.h5 f5 50.h6 f4+ 51.Kf2 g3+ 52.Kg2 Ke4 53.h7 1-0"
  },
  "proposed_engineering_interpretation": {
    "one_ply_fault_detector_rule": "is_pawn_endgame(pos) && move == 'g6-g5' [or 'g3-g4' for White] && opponent_has_pawns_on(g3, h4) [or (g6, h5)] && best_response(opponent) == 'g3-g4' [or 'g6-g5'] && eval_after == LOSS",
    "coaching_feedback_template": "Advancing {move} walked straight into the classic {refutation_move} counter-breakthrough! Whenever your opponent has pawns on g3 and h4 (or b3 and a4), pushing ...g5 allows g4! hxg4 h5, creating a lethal outside passed rook's pawn."
  }
}
```

### 2.7 Fault Spec 07: Overextending a Pawn Majority into a 1-Pawn Underminer (`a4-a5?` met by `...a6!`)
```json
{
  "spec_type": "EndgameBlunderFaultSpec",
  "fault_id": "COMP2_FAULT_07_MAJORITY_OVEREXTENSION",
  "fault_name": "Overextending a 3-vs-2 Majority and Allowing a Pawn Underminer",
  "severity": "WIN_OR_DRAW_TO_LOSS",
  "source_citation": "DE_LA_VILLA_2021: Chapter 1, Pattern 3, pp. 54-56 (Olmo-Zamarbide, Eibar 2005, move 30.a5? and analysis diagram p. 54 move 32.a5?)",
  "source_derived": {
    "game_context": "Olmo-Zamarbide: White Kd4, pawns a4, b5, c4, e5, g2, h2; Black Kc7, pawns a6, b7, e6, f5, g5, h5. White to move (move 30). Also analysis diagram p. 54: White pawns a4, b5, c5 vs. Black pawns a7, b7.",
    "one_ply_blunder_move": "30.a5? (or 32.a5? in analysis diagram p. 54)",
    "correct_move": "30.h4! (attacking the enemy majority while keeping the queenside majority on a4-b5-c5)",
    "geometric_fault_mechanism": "By advancing `a4-a5?`, White deprives the `b5`-pawn of its pawn protection and allows Black to undermine the structure with `...b6!` (when Black's pawns are on `a6, b7` and White's on `a5, b5, c4`) or `...a6!` (when Black's pawns are on `a7, b7` and White's on `a5, b5, c5`), destroying White's majority and creating a passed a-pawn for Black.",
    "refutation_sequence": "30...h4! 31.h3 Kb8!! 32.Kd3 b6! 33.axb6 a5 34.c5 g4 35.c6 gxh3 36.gxh3 a4-+"
  },
  "proposed_engineering_interpretation": {
    "one_ply_fault_detector_rule": "is_pawn_endgame(pos) && is_flank_pawn_push(move) && leaves_adjacent_majority_pawn_undefended(move) && enables_enemy_pawn_break(pos_after, ['a6', 'b6', 'h6', 'g6'])",
    "coaching_feedback_template": "Pushing {move} overextended your pawn majority and left your {undefended_pawn} vulnerable to the undermining break {refutation_move}, which shatters your structure."
  }
}
```

### 2.8 Fault Spec 08: Materialistic Capture Instead of Creating a Protected Passed Pawn or Entering the Square
```json
{
  "spec_type": "EndgameBlunderFaultSpec",
  "fault_id": "COMP2_FAULT_08_MATERIALISTIC_CAPTURE_IN_PAWN_ENDING",
  "fault_name": "Materialistic Pawn Capture Allowing an Unstoppable Enemy Passed Pawn",
  "severity": "DRAW_TO_LOSS",
  "source_citation": "DE_LA_VILLA_2021: Chapter 1, Pattern 2, pp. 45-47 (Andres-De la Villa, Mondariz 1999, move 52.fxg5?; Grochowalski-Chapman, London 2010, move 43.gxf4?)",
  "source_derived": {
    "game_context": "(1) Andres-De la Villa: White Kb5, pawns c4, f4, f6; Black Kd6, pawns c5, f5, g5, g6 (after 51...g5). (2) Grochowalski-Chapman: White Kc1, pawns a4, b3, e3, f3, g3, h4; Black Kd5, pawns a6, b4, c3, e5, f4, h5.",
    "one_ply_blunder_move": "52.fxg5? (in Andres-De la Villa); 43.gxf4? (in Grochowalski-Chapman)",
    "correct_move": "52.f7! Ke7 53.Kxc5 g4 54.Kd4!= (in Andres-De la Villa); 43.e4+! Kc5 44.gxf4 exf4 45.Kc2= (in Grochowalski-Chapman)",
    "geometric_fault_mechanism": "In both games, White captures a pawn (`52.fxg5?` or `43.gxf4?`) instead of advancing his own pawn (`52.f7!` to deflect Black's king and return to the square of `g4`, or `43.e4+!` to create a counter-protected passed pawn). The capture clears the path for Black's pawn to advance (`52...f4-+` or `43...e4!-+`).",
    "refutation_sequence": "In Andres-De la Villa: 52...f4 53.g6 Ke6 54.g7 Kf7 55.Kxc5 f3 0-1. In Grochowalski-Chapman: 43...e4! 44.fxe4+ Kxe4 45.Kc2 Kf5 46.Kd3 Kg4 47.Kc2 Kxh4 0-1."
  },
  "proposed_engineering_interpretation": {
    "one_ply_fault_detector_rule": "is_pawn_endgame(pos) && is_pawn_capture(move) && eval_before == DRAW && eval_after == LOSS && is_pawn_push(best_move)",
    "coaching_feedback_template": "Capturing with {move} was a materialistic trap that cleared the path for your opponent's pawn push {refutation_move}. Instead, advancing {best_move} first was essential to secure your counterplay and keep your king in the defensive zone."
  }
}
```

### 2.9 Fault Spec 09: Premature Queen/Rook Simplification into a Blocked "No King Entry" Ending
```json
{
  "spec_type": "EndgameBlunderFaultSpec",
  "fault_id": "COMP2_FAULT_09_PREMATURE_SIMPLIFICATION_NO_KING_ENTRY",
  "fault_name": "Exchanging Pieces or Recapturing into a Sealed Board Without King Entry",
  "severity": "WIN_TO_DRAW",
  "source_citation": "DE_LA_VILLA_2021: Chapter 1, Pattern 4, pp. 58-59 (Alexander-Menchik, Margate 1937, move 48.hxg4?) & Pattern 5, pp. 67-68 (Del Carmen-Pedchenko, Pamplona 2018, move 33.Qf4?)",
  "source_derived": {
    "game_context": "(1) Alexander-Menchik: White Kh2, pawns b4, d4, e5, f4, g2, h3; Black Kd7, pawns b6, b5, d5, g7, h6 (after 47.g4?! fxg4). (2) Del Carmen-Pedchenko: White Kh1, Qg3, pawns b2, c3, d4, e3, h2; Black Kf7, Qf6, pawns a7, b6, c5, d5, h7.",
    "one_ply_blunder_move": "48.hxg4? (in Alexander-Menchik); 33.Qf4? (in Del Carmen-Pedchenko)",
    "correct_move": "48.f5! gxh3 49.Kxh3+- (in Alexander-Menchik, returning the extra pawn to guarantee king entry); 33.Qg2!+- (in Del Carmen-Pedchenko)",
    "geometric_fault_mechanism": "The stronger side (a pawn up) recaptures automatically (`48.hxg4?`) or trades queens (`33.Qf4? Qxf4 34.exf4`), allowing the defender to seal the remaining open files (`48...g5!=` or `34...cxd4 35.cxd4 Kf5=`) so that the extra central pawn is completely useless and the attacking king has zero entry points across all 8 files.",
    "refutation_sequence": "In Alexander-Menchik: 48...g5! 49.f5 Ke7 50.Kg2 Kf7 1/2-1/2."
  },
  "proposed_engineering_interpretation": {
    "one_ply_fault_detector_rule": "eval_before == WIN && eval_after == DRAW && (is_queen_trade(move) || is_pawn_recapture(move)) && count_open_king_entry_paths(pos_after, mover) == 0",
    "coaching_feedback_template": "Although you are a pawn ahead, playing {move} allowed your opponent to seal the board with {refutation_move}, leaving your king with no entry points into the enemy camp. You needed {best_move} to keep an invasion route open."
  }
}
```

### 2.10 Fault Spec 10: Defending a Pawn on the 3rd/2nd Rank Instead of Forcing a Non-Key-Square Capture
```json
{
  "spec_type": "EndgameBlunderFaultSpec",
  "fault_id": "COMP2_FAULT_10_ALLOWING_KEY_SQUARE_PAWN_CAPTURE",
  "fault_name": "Failing to Advance a Doomed Pawn to Deny the Attacker a 5th-Rank Key Square",
  "severity": "DRAW_TO_LOSS",
  "source_citation": "DE_LA_VILLA_2008: Chapter 12, Ending 80, pp. 174-175 (Position 12.7, analysis of 1.Kf2??) & Ending 81, p. 177 (Position 12.10, analysis of 1.Kg2?)",
  "source_derived": {
    "game_context": "(1) Pos. 12.7: White Ke2, pawn f3; Black Kd4, pawn f5. White to move. (2) Pos. 12.10: White Kg1, pawn e4; Black Kg5, pawn f6. White to move.",
    "one_ply_blunder_move": "1.Kf2?? (in Pos. 12.7); 1.Kg2? (in Pos. 12.10)",
    "correct_move": "1.f4! Ke4 2.Kg2! Kxf4 3.Kf2= (in Pos. 12.7); 1.e5! fxe5 2.Kg2 Kf4 3.Kf2= (in Pos. 12.10)",
    "geometric_fault_mechanism": "When a defending pawn is doomed to be captured by a dominant enemy king, retreating the king to defend it (`1.Kf2??`) allows the attacker to advance his pawn to the 5th rank (`1...f4!`) so that when the attacker's king captures the white pawn on `f3`, he lands directly on a key square for his 5th-rank pawn. Advancing or sacrificing the doomed pawn (`1.f4!` or `1.e5!`) keeps the enemy pawn on the 4th/5th rank where its key squares are one rank further forward, allowing the defending king to take frontal opposition and draw.",
    "refutation_sequence": "In Pos. 12.7: 1...f4! 2.Ke2 Kc3 3.Kf2 Kd3 4.Kg2 Ke3 5.Kg1 Kxf3 6.Kf1 Ke3-+"
  },
  "proposed_engineering_interpretation": {
    "one_ply_fault_detector_rule": "is_pawn_endgame(pos) && total_pawns(pos) == 2 && eval_before == DRAW && eval_after == LOSS && is_king_move(move) && is_pawn_push(best_move)",
    "coaching_feedback_template": "Trying to hold onto your pawn with {move} allowed your opponent to play {refutation_move}, so that when their king captures your pawn, it lands directly on a winning key square. By advancing your pawn first with {best_move}, you force the capture to happen on a non-key square and secure the opposition."
  }
}
```

### 2.11 Fault Spec 11: Failing to Execute the Check-Evasion Step in a Queening Race
```json
{
  "spec_type": "EndgameBlunderFaultSpec",
  "fault_id": "COMP2_FAULT_11_QUEENING_WITH_CHECK_BLINDNESS",
  "fault_name": "Stepping onto a Promotion-Check Line or Failing to Prevent Enemy Promotion with Check",
  "severity": "DRAW_TO_LOSS",
  "source_citation": "DE_LA_VILLA_2021: Chapter 1, Pattern 14.3 & 14.4, pp. 135-140 (Ivanchuk-Giri, Wijk aan Zee 2012, note 52.e6?; Montecatine-De la Villa, Dos Hermanas 1992, move 53.Kd6?)",
  "source_derived": {
    "game_context": "Montecatine-De la Villa: White Kd7, pawns c3, g6; Black Kb6, pawns a5, g7. White to move.",
    "one_ply_blunder_move": "53.Kd6?",
    "correct_move": "53.c4! a4 54.Kd6 Kb7 55.Kd7 Kb6 56.Kd6= (forcing Black to repeat moves because ...Kb5 is prevented)",
    "geometric_fault_mechanism": "White plays `53.Kd6?` expecting a simple king repetition, overlooking that Black can step forward (`53...Kb5 54.Kd5 a4!`) and answer `55.c4+` by stepping onto the rook's file (`55...Ka6!`), evading the check and queening the a-pawn on `a1` while White's king on `f7` shields Black's king from checks.",
    "refutation_sequence": "53...Kb5 54.Kd5 a4! 55.c4+ Ka6! 56.Ke6 a3 57.Kf7 a2 58.Kxg7 a1Q-+"
  },
  "proposed_engineering_interpretation": {
    "one_ply_fault_detector_rule": "is_pawn_endgame(pos) && eval_before == DRAW && eval_after == LOSS && involves_promotion_race(pos_after)",
    "coaching_feedback_template": "In pawn races, counting raw moves to the 8th rank is not enough—you must check whether one side promotes with check or can evade a check! Playing {move} allowed {refutation_move}, whereas {best_move} prevented the enemy king from stepping around your pawn."
  }
}
```

### 2.12 Fault Spec 12: Stalemate / "Crazy Rook" Blindness When Capturing the Last Pawn
```json
{
  "spec_type": "EndgameBlunderFaultSpec",
  "fault_id": "COMP2_FAULT_12_STALEMATE_CRAZY_ROOK_BLINDNESS",
  "fault_name": "Capturing the Final Pawn or Advancing a 7th-Rank Pawn When the Defending King Has Zero Legal Moves",
  "severity": "WIN_TO_DRAW",
  "source_citation": "DE_LA_VILLA_2021: Introduction, p. 20 (Garcia Lafuente-De la Villa, Barcelona 1975, move 64...Kxh2??) & Chapter 10, Pattern 67, pp. 501-508 (Garay-Redolfi 1968; Dizdar-Avshalumov 1988; Bernstein-Smyslov 1946; Henley-Bonin 1983; Ondok-Mihut 1997)",
  "source_derived": {
    "game_context": "Garcia Lafuente-De la Villa: White Kf1, Ra1, pawn h2; Black Kg3, Ra3, pawns a2, f3, f4 (after 64.Kf1). Black to move.",
    "one_ply_blunder_move": "64...Kxh2??",
    "correct_move": "Any king march toward the queenside leaving the h2-pawn alive (or freeing a square for the white king)",
    "geometric_fault_mechanism": "The stronger side impatiently captures the defender's last mobile pawn (`64...Kxh2??`) or pushes a pawn to the 7th rank (`59...b2??` in Bernstein-Smyslov) when the defending king has zero legal moves, enabling the defender to sacrifice his rook for the queening pawn (`65.Rxa2!=`) or launch a 'crazy rook' perpetual check (`44...Rf3+!!` in Henley-Bonin) because capturing the rook results in stalemate.",
    "refutation_sequence": "65.Rxa2! Rxa2 (stalemate) or 65...f3 66.Ra8= (draw)"
  },
  "proposed_engineering_interpretation": {
    "one_ply_fault_detector_rule": "eval_before == WIN && eval_after == DRAW && legal_king_moves(pos_after, defender).count == 0 && (exists_stalemate_sacrifice(pos_after, defender) || exists_perpetual_crazy_piece_check(pos_after, defender))",
    "coaching_feedback_template": "Watch out for the stalemate warning sign! Your opponent's king had no legal moves, so playing {move} allowed the stalemate/crazy-rook sacrifice {refutation_move}."
  }
}
```