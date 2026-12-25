# Pedagogical Rule Specifications: GM Sam Shankland's *Small Steps to Giant Improvement*

## 0. Epistemic & Architectural Contract

To maintain strict fidelity to the source text while providing actionable specifications for downstream engineering components (`Comp 2` Board-State Detection, `Comp 3` Socratic Prompting, and `Comp 4` PGN Corpus Mining), every `PedagogicalRuleSpec` object in this document enforces a strict two-layer separation:

1. **`source_derived_specification`**: Contains **only** rules, guidelines, exceptions, board conditions, and game anchors explicitly stated or demonstrated by GM Sam Shankland in *Small Steps to Giant Improvement* (2018). All descriptions are paraphrased syntheses (zero verbatim copying). Any algorithmic parameter, centipawn threshold, or search-depth bound not explicitly stated by Shankland is marked as `"unknown"`.
2. **`proposed_engineering_interpretation`**: Translates the source-derived qualitative principles into formal state-delta predicates (`Comp 2`), multi-turn Socratic coaching trees (`Comp 3`), and PGN search/mining filters (`Comp 4`). All numeric thresholds or heuristic weights required for implementation are explicitly flagged as `"unknown (requires empirical calibration)"`.

---

## 1. The 5 Pre-Commit Irreversible Pawn Checks (`Comp 2` & `Comp 3`)

In Part I (*Pawns Can't Move Backwards*, Chapters 1–5, pp. 8–106) and Part II (*Compelling Enemy Pawns Forward*, Chapters 6–10, pp. 108–207), Shankland establishes that piece mistakes are reversible at the cost of tempos (illustrated by Kasparov's `36...Nf8?! 37...Nd7` in *Polgar–Kasparov, Linares 1994*), whereas pawn advances permanently alter the board state. Before committing to a pawn push—or when deciding whether to provoke an enemy pawn push—a player must evaluate five structural checks.

### 1.1 Check (a): Pawn Vulnerability & Artificial Isolation (Chapters 1 & 6)

```json
{
  "pedagogical_rule_spec": {
    "rule_id": "PRS-SHANKLAND-01A",
    "rule_name": "Pre-Commit Check (a): Advanced Pawn Vulnerability and Artificial Isolation",
    "category": "Irreversible Pawn Advance / Targetability Calculus",
    "target_components": ["Comp_2_BoardStateDetector", "Comp_3_SocraticCoach"],
    "source_citations": {
      "part_1_self_restraint": "Part I, Introduction (p. 14) & Chapter 1: Protecting Your Children (pp. 15–25)",
      "part_2_opponent_compulsion": "Part II, Chapter 6: Taking Out Lone Soldiers (pp. 111–128)"
    },
    "source_derived_specification": {
      "core_principle_paraphrased": "Advancing a pawn far up the board (specifically past the fourth rank) separates it from its supporting unit, risking immediate capture or long-term encirclement if friendly pawns and pieces cannot match the opponent's attacking potential against the new square.",
      "sub_guidelines_paraphrased": [
        {
          "guideline_id": "CH1-G1",
          "direction": "self_restraint",
          "page_ref": "p. 16",
          "rule_logic": "Before pushing a pawn past the 4th rank, evaluate its safety on the destination square by first checking whether any adjacent friendly pawns can currently or imminently defend it, or whether it becomes artificially isolated."
        },
        {
          "guideline_id": "CH1-G2",
          "direction": "self_restraint",
          "page_ref": "p. 18",
          "rule_logic": "Count and evaluate how many enemy pieces are positioned (or can rapidly redeploy) to attack the advanced pawn versus how many friendly pieces can defend it."
        },
        {
          "guideline_id": "CH1-G3",
          "direction": "self_restraint",
          "page_ref": "p. 18",
          "rule_logic": "Assess the specific piece assortment on the board (such as minor-piece color complexes in endgames or heavy-piece file stacking) to determine if the advanced pawn will become a chronic long-term target even when tactically safe in the short term."
        },
        {
          "guideline_id": "CH6-G1",
          "direction": "opponent_compulsion",
          "page_ref": "p. 115",
          "rule_logic": "When considering provoking or forcing an enemy pawn to advance, first verify whether adjacent enemy pawns will be able to protect it on its new square (or if a supporting pawn chain can be broken via a lever)."
        },
        {
          "guideline_id": "CH6-G2",
          "direction": "opponent_compulsion",
          "page_ref": "p. 115",
          "rule_logic": "If no enemy pawns can protect the provoked advanced pawn, verify that your own pieces have open lines and accessible squares to surround and capture it while preventing enemy defenders from arriving."
        }
      ],
      "override_exceptions_paraphrased": [
        "An artificially isolated pawn advance beyond the 4th rank is justified if the push itself drives key enemy attackers onto passive squares from which they can no longer target the pawn (e.g., e4-e5 kicking an f6-knight to e8 when g4 is covered by h3 and d7 is occupied by a bishop).",
        "In minor-piece endgames, advancing a pawn to the 5th rank is justified if it fixes enemy pawns on the color of the opponent's bishop, creating a 'good knight vs. bad bishop' dynamic where the enemy bishop cannot attack the pawn."
      ],
      "explicit_board_conditions": {
        "rank_threshold": "Advancing beyond the 4th rank (to the 5th, 6th, or 7th rank for White; 4th, 3rd, or 2nd rank for Black).",
        "structural_state": "Artificially isolated pawn (adjacent files lack friendly pawns capable of advancing to support the target square, or supporting pawns can be forcibly undermined/blocked).",
        "piece_assortment_factors": "Presence of enemy minor pieces/rooks capable of targeting the square from the side or front; bishop color complex relative to the advanced pawn's destination square.",
        "numeric_evaluation_threshold": "unknown",
        "search_horizon_ply": "unknown"
      },
      "canonical_game_anchors": [
        {
          "game": "Sam Shankland - Georg Meier, Biel 2012",
          "page_ref": "pp. 11–13",
          "move_context": "57.f5? (instead of 57.Qd4=)",
          "outcome_type": "negative_self_push",
          "paraphrased_lesson": "In a queen endgame down a pawn with a solid fortress on f4 and g3, pushing 57.f5? exposed the pawn to geometric queen checks (...Qg1-f1+), shrinking the defensive margin and leading to the loss of the pawn."
        },
        {
          "game": "Hrant Melkumyan - Burak Firat, Golden Sands 2012",
          "page_ref": "pp. 19–21",
          "move_context": "10.d6? Re8!",
          "outcome_type": "negative_self_push",
          "paraphrased_lesson": "Pushing d5-d6 in the King's Indian Classical created an artificially isolated d6-pawn that no friendly pawn could support, while Black easily surrounded it with ...Re8-e6, ...Bf8, ...Rad8, and ...c5/...Nc6-d4."
        },
        {
          "game": "Julio Granda Zuniga - Eduardo Iturrizaga, Mexico City 2016",
          "page_ref": "pp. 21–22",
          "move_context": "9.d6! Ba6 10.c5!",
          "outcome_type": "positive_self_push",
          "paraphrased_lesson": "The identical d5-d6 push succeeded because White could immediately support it with c4-c5, while Black's cramped pieces (knights on f6/g6, bishop locked on f8) had no avenues to attack d6."
        },
        {
          "game": "Nguyen Ngoc Truong Son - Baskaran Adhiban, Tbilisi 2017",
          "page_ref": "pp. 24–25",
          "move_context": "12.c5? Bf8! (and 13...b5! 14...a5!)",
          "outcome_type": "negative_self_push",
          "paraphrased_lesson": "Pushing 12.c5? to gain space failed because Black prevented b3-b4 pawn support via ...b5 and ...a5, artificially isolating c5 and rounding it up with ...Bf8, ...Nd7, and ...b4."
        },
        {
          "game": "Jan Timman - Garry Kasparov, Amsterdam 1994",
          "page_ref": "pp. 117–120",
          "move_context": "11...Nc7! 12.d6 Ne8 ... 15...Qb8! 16.e5 f6!",
          "outcome_type": "positive_opponent_compulsion",
          "paraphrased_lesson": "With White's f-pawn on f2 (rather than f4), Kasparov provoked 12.d6 via 11...Nc7!, knowing White's e4-e5 support chain could be undermined by ...f6!, leaving d6 undefendable against ...Ne8 and ...Qb8."
        },
        {
          "game": "Jon Ludvig Hammer - Wouter Spoelman, Wijk aan Zee 2011",
          "page_ref": "pp. 120–123",
          "move_context": "16.b3! Bd5! 17.Qb2! Ne4 18.Ba5 Rfc8 19.Ne1!! c3!? 20.Qc1!",
          "outcome_type": "positive_opponent_compulsion",
          "paraphrased_lesson": "White lured Black's c4-pawn to c3 while simultaneously preparing f2-f3 and e3-e4 to expel Black's defending pieces (Ne4, Bd5) and prevent ...b5-b4 pawn support, ultimately winning the stranded c3-pawn."
        }
      ]
    },
    "proposed_engineering_interpretation": {
      "comp_2_board_state_detection_logic": {
        "trigger_event": "Candidate move is a non-capturing pawn advance p_from -> p_to where rank(p_to) >= 5 (for White) or <= 4 (for Black), OR a piece move that threatens an enemy pawn on rank 4/5 to compel its advance.",
        "state_predicates": [
          "ADJACENT_PAWN_SUPPORT(p_to): Check if friendly pawns exist on files (file(p_to) - 1) or (file(p_to) + 1) at ranks <= rank(p_to) - 1 that can legally and safely advance to rank(p_to) - 1 without being blocked or captured by enemy levers (e.g., enemy ...b5/a5 clamp stopping b3-b4).",
          "LEVER_UNDERMINING_RISK(p_to): If p_to is supported by a friendly pawn on s_sup, check if the opponent has an unblocked pawn break against s_sup (e.g., ...f7-f6 against e5 when White lacks f4).",
          "ATTACKER_DEFENDER_BALANCE(p_to): Compare count of enemy pieces with 1-to-2 ply attack paths to p_to (especially after the displaced enemy piece retreats, e.g., Nf6->g4 vs Nf6->e8) against friendly pieces with line-of-sight defense to p_to (accounting for frontal rook/queen blockades on file(p_to)).",
          "ENDGAME_COLOR_COMPLEX(p_to): In minor-piece endgames, check if opponent has a bishop of the same square color as p_to capable of targeting its base or the pawn itself."
        ],
        "thresholds_and_weights": "unknown (not specified in source)"
      },
      "comp_3_socratic_prompts": {
        "level_1_primary_check": "You are considering pushing this pawn deep into enemy territory past the fourth rank. Once it lands on that square, can any of your other pawns step up to protect it, or will it be cut off on its own?",
        "level_2_piece_targeting_probe": "Since another pawn cannot easily guard that square, look at your opponent's pieces: how many of them can quickly aim at your advanced pawn, and where will the piece you are attacking jump to?",
        "level_3_long_term_endgame_probe": "Even if the pawn cannot be captured on the very next move, look at the remaining pieces on the board—can your opponent pile up rooks or use a same-colored bishop to make that pawn a permanent target later?",
        "reciprocal_compulsion_prompt": "Your opponent's pawn looks strong right now, but what happens if you force it one step further forward? Can their other pawns follow to support it, or will you be able to surround and pick it off?"
      }
    }
  }
}
```

---

### 1.2 Check (b): Surrendering Critical Squares & Outposts (Chapters 2 & 7)

```json
{
  "pedagogical_rule_spec": {
    "rule_id": "PRS-SHANKLAND-01B",
    "rule_name": "Pre-Commit Check (b): Surrendering Control of Critical Squares and Outposts",
    "category": "Irreversible Pawn Advance / Square-Control & Outpost Calculus",
    "target_components": ["Comp_2_BoardStateDetector", "Comp_3_SocraticCoach"],
    "source_citations": {
      "part_1_self_restraint": "Part I, Introduction (p. 14) & Chapter 2: Avoiding Potholes (pp. 27–48)",
      "part_2_opponent_compulsion": "Part II, Chapter 7: Establishing Strongholds (pp. 129–144)"
    },
    "source_derived_specification": {
      "core_principle_paraphrased": "Every time a pawn advances, it permanently surrenders control over the diagonal squares alongside its previous rank. If those vacated squares are usable outposts, invasion points, or blockading squares for enemy pieces—and no other friendly pawn can guard them—the advance is positional self-sabotage unless friendly pieces dominate those squares.",
      "sub_guidelines_paraphrased": [
        {
          "guideline_id": "CH2-G1",
          "direction": "self_restraint",
          "page_ref": "p. 36",
          "rule_logic": "Before pushing a pawn, ask two sequential questions: (1) Can the opponent exploit the squares weakened by this advance? (2) Can another friendly pawn control those squares? If the answer to (1) is yes and (2) is no, refrain from pushing the pawn."
        },
        {
          "guideline_id": "CH2-G2",
          "direction": "self_restraint",
          "page_ref": "p. 36",
          "rule_logic": "Override Rule: Even when a pawn advance weakens a critical square that no other friendly pawn can guard, the advance is permissible if your pieces are better positioned to control/contest that square than the opponent's pieces, or if concrete follow-up play liquidates the tension or distracts the opponent's blockaders."
        },
        {
          "guideline_id": "CH7-G1",
          "direction": "opponent_compulsion",
          "page_ref": "p. 134",
          "rule_logic": "Audit your own piece placement: if one or more of your pieces are passive because an enemy pawn controls their ideal outpost or blocks their best diagonal, look for a pawn lever or threat that forces that enemy pawn to advance or trade."
        },
        {
          "guideline_id": "CH7-G2",
          "direction": "opponent_compulsion",
          "page_ref": "p. 136",
          "rule_logic": "Before investing time or making structural concessions to force an enemy pawn forward and weaken a square, verify that your pieces can actually reach and occupy the weakened square and that the opponent cannot expel your piece first."
        }
      ],
      "override_exceptions_paraphrased": [
        "Piece-control superiority over the vacated square (e.g., Shankland–Esserman 19.c4! b4 20.Qa4!, where White's knights and queen control c5 before Black can reroute ...Nd7-c5).",
        "Immediate central liquidation following the pawn push (e.g., Sutovsky–Kasparov 15...e5! 16.Nde2 d5!, where Black liquidates the center before White can establish a knight on d5).",
        "In opposite-colored bishop endgames, pushing a pawn onto the color of the friendly bishop (weakening dark/light blockading squares) is justified if a tactical promotion combination exists (Capablanca–Yates 44.e6+) or if an outside passed pawn will overload the enemy king-plus-bishop blockade (Kostic–Tartakower 50.c6!)."
      ],
      "explicit_board_conditions": {
        "vacated_squares": "Squares attacked by the pawn on its origin square (file +/- 1, rank + 1 for White; file +/- 1, rank - 1 for Black) that are no longer attacked after the push.",
        "pawn_replacement_availability": "Absence of an adjacent friendly pawn on (file +/- 2) at a rank capable of guarding the vacated square.",
        "piece_contest_balance": "Relative tempo distance and piece count of enemy knights/bishops/kings able to occupy the vacated square vs. friendly pieces guarding it.",
        "opposite_colored_bishop_rule": "In opposite-colored bishop endgames, advancing a pawn onto a square of the same color as one's own bishop surrenders control of adjacent squares of the enemy bishop's color, enabling an unbreakable blockade unless an outside passer or tactical overload exists.",
        "numeric_evaluation_threshold": "unknown",
        "search_horizon_ply": "unknown"
      },
      "canonical_game_anchors": [
        {
          "game": "Karl Gilg - Aron Nimzowitsch, Carlsbad 1929",
          "page_ref": "pp. 27–30",
          "move_context": "Black's knight entrenched on c4 with White's pawn already on b4 (vs. hypothetical pawn on b2 playing 39.b3!)",
          "outcome_type": "negative_self_push",
          "paraphrased_lesson": "Having pushed b2-b4 earlier deprived White of the ability to challenge Nimzowitsch's dominant c4-knight with b2-b3, whereas keeping the pawn on b2/b3 would have evicted the outpost and neutralized Black's attack."
        },
        {
          "game": "Deep Sengupta - Sam Shankland, Dresden 2013",
          "page_ref": "pp. 30–33",
          "move_context": "13...e5? 14.fxe5 dxe5 15.Qg3! Kh8 16.Bg5! Be6 17.Nf5!",
          "outcome_type": "negative_self_push",
          "paraphrased_lesson": "In the Scheveningen setup, pushing 13...e5? surrendered control of d5 and f5 while White's knights on d4 and c3 and bishop on c1 were primed to eliminate the f6-knight and dominate both outposts."
        },
        {
          "game": "Anatoly Karpov - Vladimir Tukmakov, Leningrad 1971",
          "page_ref": "pp. 33–36",
          "move_context": "17...e5? 18.Qe2! Rad8 19.b4! a5 20.b5 Bd7 21.f5!",
          "outcome_type": "negative_self_push",
          "paraphrased_lesson": "Tukmakov delayed ...e5 until move 17, assuming his c6-bishop and f6-knight guarded d5, but Karpov used 18.Qe2! and b4-b5 to drive away the c6-bishop and 21.f5! to lock in the light-squared bishop, conquering d5."
        },
        {
          "game": "Emil Sutovsky - Garry Kasparov, Tel Aviv 1998",
          "page_ref": "pp. 37–40",
          "move_context": "15...e5! 16.Nde2 d5!",
          "outcome_type": "positive_self_push",
          "paraphrased_lesson": "In the same Scheveningen structure, White had spent tempos on Bf3 and Qf2 while Black had played ...Re8 and ...Bf8; Kasparov's 15...e5! was justified because Black's pieces controlled d5/f5 better and immediately liquidated the center with 16...d5!."
        },
        {
          "game": "Boris Kostic - Saviely Tartakower, Bled 1931",
          "page_ref": "pp. 42–44",
          "move_context": "50.c6! Bf4 51.Kc5! Be7 52.Kb6! ... 65.Bf3!",
          "outcome_type": "positive_self_push",
          "paraphrased_lesson": "In an opposite-colored bishop endgame, 50.d6 Be5! would have allowed a dark-square fortress; 50.c6! surrendered dark squares (d6, c7) temporarily, but allowed White's king to capture the a6-pawn, creating an outside a-pawn that overloaded Black's two-piece blockade of d6."
        },
        {
          "game": "Stanislav Savchenko - Gabriel Battaglini, Le Touquet 2007",
          "page_ref": "pp. 129–132",
          "move_context": "10.a4! b4 11.Nbd2! (and 12.Bb5+! followed by Nc4)",
          "outcome_type": "positive_opponent_compulsion",
          "paraphrased_lesson": "Before developing his b1-knight to c3, White struck with 10.a4! against Black's b5/c5 Benoni duo, compelling 10...b4 and permanently surrendering the c4-outpost to White's knight and bishop."
        },
        {
          "game": "Irina Sudakova - Sergey Fedorchuk, Llucmajor 2014",
          "page_ref": "pp. 143–144",
          "move_context": "10.f5? b4! 11.Na4 e5 12.Nb3 Nbd7",
          "outcome_type": "negative_opponent_compulsion",
          "paraphrased_lesson": "White played 10.f5? to force ...e6-e5 and weaken d5, but overlooked the intermediate 10...b4! kicking the c3-knight to the rim on a4 first; once Black played 11...e5, neither white knight could ever reach d5."
        }
      ]
    },
    "proposed_engineering_interpretation": {
      "comp_2_board_state_detection_logic": {
        "trigger_event": "Candidate move is a pawn push p_from -> p_to (or a move compelling an enemy pawn push).",
        "state_predicates": [
          "VACATED_CRITICAL_SQUARES(p_from, p_to): Identify squares S_vac = {sq in attacks(p_from) | sq not in attacks(p_to)} located on ranks 4–6 (central/flank outposts) or directly in front of enemy passed pawns (blockading squares).",
          "ADJACENT_PAWN_GUARD(S_vac): For each sq in S_vac, check if another friendly pawn currently attacks sq or can safely advance in 1 ply to attack sq.",
          "OUTPOST_OCCUPABILITY(sq): Check if an enemy minor piece (especially a knight) or king (in endgames) has a legal path to sq within N plies, OR if enemy pieces can evict friendly piece guards of sq via pawn levers (e.g., b4-b5 evicting Bc6 in Karpov–Tukmakov; ...b4 evicting Nc3 in Sudakova–Fedorchuk).",
          "LIQUIDATION_OR_DISTRACTION_OVERRIDE(sq): Check if the moving side has a forced central break (e.g., ...d6-d5) within 1–2 plies that dissolves the outpost structure, or an outside passed pawn in an OCB endgame that forces one enemy blockader off sq."
        ],
        "thresholds_and_weights": "unknown (not specified in source)"
      },
      "comp_3_socratic_prompts": {
        "level_1_primary_check": "Look at the squares your pawn is currently guarding. If you push this pawn forward, which squares behind or beside it lose their pawn protection—and do you have any other pawn that can cover them?",
        "level_2_piece_control_probe": "Since no other pawn can guard that vacated square, compare the pieces: can your opponent land a knight or bishop on that pothole, or drive away your piece defenders with a pawn lever?",
        "level_3_endgame_blockade_probe": "In this endgame, if you push that pawn onto the color of your own bishop, will your opponent be able to set up an unbreakable blockade on the opposite color in front of your pawns?",
        "reciprocal_compulsion_prompt": "One of your pieces lacks a good outpost because an enemy pawn guards its ideal square. Can you attack that enemy pawn to force it forward—and if you do, are your knights actually in position to jump into the hole it leaves behind?"
      }
    }
  }
}
```

---

### 1.3 Check (c): Blocking Own Piece Mobility, King Path & Artillery (Chapters 3 & 8)

```json
{
  "pedagogical_rule_spec": {
    "rule_id": "PRS-SHANKLAND-01C",
    "rule_name": "Pre-Commit Check (c): Blocking Friendly Piece Mobility, King Path, and Artillery",
    "category": "Irreversible Pawn Advance / Self-Interference & Line-Closure Calculus",
    "target_components": ["Comp_2_BoardStateDetector", "Comp_3_SocraticCoach"],
    "source_citations": {
      "part_1_self_restraint": "Part I, Introduction (p. 14) & Chapter 3: Driving on Open Roads (pp. 49–65)",
      "part_2_opponent_compulsion": "Part II, Chapter 8: Blocking Artillery (pp. 145–165)"
    },
    "source_derived_specification": {
      "core_principle_paraphrased": "Advancing a pawn occupies a new square and closes lines intersecting that square. In endgames, pushing a passed pawn prematurely can rob the friendly king of the critical square directly in front of the pawn needed for opposition, shelter from checks, or attacking enemy blockaders. In middlegames, pushing a pawn can clog a half-open file needed by heavy pieces or entomb a friendly bishop behind its own pawn chain.",
      "sub_guidelines_paraphrased": [
        {
          "guideline_id": "CH3-G1",
          "direction": "self_restraint_endgame",
          "page_ref": "p. 51",
          "rule_logic": "In endgames where promotion is the goal, avoid pushing the primary candidate passed pawn too far ahead of your king if the king needs to step onto the squares in front of the pawn to gain opposition, shield itself from rook checks, or clear a path to the 8th rank."
        },
        {
          "guideline_id": "CH3-G2",
          "direction": "self_restraint_endgame_override",
          "page_ref": "p. 53",
          "rule_logic": "Override Rule (Endgames): If calculation shows the passed pawn can promote without the king stepping in front of it (such as in a tempo-critical pawn race, or where the king can control key promotion/checking squares from behind or alongside the pawn), push the pawn immediately."
        },
        {
          "guideline_id": "CH3-G3",
          "direction": "self_restraint_middlegame",
          "page_ref": "p. 57",
          "rule_logic": "Before advancing a pawn in the middlegame, identify the optimal squares, files, and diagonals for all friendly pieces; do not close open/half-open lines or occupy squares required by your own artillery without a compelling justification."
        },
        {
          "guideline_id": "CH3-G4",
          "direction": "self_restraint_middlegame_override",
          "page_ref": "p. 60",
          "rule_logic": "Override Rule (Middlegames): A pawn push that temporarily blocks a friendly piece's line or square is permissible if: (1) the pawn can advance or trade again shortly to re-open the line, (2) it secures lines or squares for other, more important pieces, or (3) the restricted piece can be rerouted to an alternative active diagonal/square."
        },
        {
          "guideline_id": "CH8-G1",
          "direction": "opponent_compulsion_endgame",
          "page_ref": "p. 147",
          "rule_logic": "When defending an endgame, identify the enemy pawn intended for promotion and check if you can compel it to advance onto the square its king needs for shelter or opposition (e.g., Philidor 3rd-rank rook cutoff)."
        },
        {
          "guideline_id": "CH8-G2",
          "direction": "opponent_compulsion_endgame_override",
          "page_ref": "p. 147",
          "rule_logic": "Override Rule (Defensive Endgames): If the enemy passed pawn can promote without its king stepping in front of it (or the king has an adjacent pawn for shelter), abandon attempts to provoke the pawn forward and initiate immediate counterplay."
        },
        {
          "guideline_id": "CH8-G3",
          "direction": "opponent_compulsion_middlegame",
          "page_ref": "p. 157",
          "rule_logic": "Identify the opponent's most active pieces (such as a fianchettoed or long-diagonal bishop) and check whether compelling an enemy pawn forward will blunt their open line or occupy their key square."
        },
        {
          "guideline_id": "CH8-G4",
          "direction": "opponent_compulsion_middlegame_override",
          "page_ref": "p. 157",
          "rule_logic": "Only invest time in compelling an enemy pawn forward to block their piece if the threat genuinely forces the pawn push (no alternative piece defense exists) AND the opponent cannot immediately push the pawn a second time to re-open the diagonal."
        }
      ],
      "override_exceptions_paraphrased": [
        "Endgame pawn races or rear-king support configurations where stepping in front of the pawn wastes fatal tempos (De Guzman–Shankland 54.g5! 55.Kg4!; Shankland–Ganguly 34.d6!).",
        "Middlegame pawn pushes (such as ...f7-f6 in the Dragon) that unpin/free central knights and prepare ...e6/...Nd4 while the temporarily blunted g7-bishop can either re-open its diagonal via ...f6-f5 or reroute to an active post via ...gxf4 and ...Bh6! (Zelcic–Van Wely)."
      ],
      "explicit_board_conditions": {
        "endgame_king_path": "Square directly in front of the passed pawn (rank(p) + 1) needed by the friendly king to establish opposition, attack a corner base (e.g., h6-square against h7), or shield against vertical/horizontal rook checks (e.g., 6th-rank shelter in Lucena/Philidor).",
        "middlegame_line_closure": "Pawn push onto a square that either (a) allows the opponent to lock a file where friendly rooks/queen are doubled/poised to invade (e.g., ...a7-a5-a4 allowing b4 to close the a-file), or (b) sits on the primary diagonal of a friendly bishop (e.g., ...f7-f6 blocking Bg7, or ...b7-b5 trapping Ba4).",
        "numeric_evaluation_threshold": "unknown",
        "search_horizon_ply": "unknown"
      },
      "canonical_game_anchors": [
        {
          "game": "Viswanathan Anand - Boris Gelfand, Moscow WCh Playoff (Game 14) 2012",
          "page_ref": "pp. 52–53",
          "move_context": "75.Kb6! (instead of 75.b6? Ra3!)",
          "outcome_type": "positive_self_restraint",
          "paraphrased_lesson": "In a R+P vs R endgame, Anand played 75.Kb6! stepping in front of his b5-pawn to shield his king from checks and prepare Rg8+-b8 (Lucena setup), whereas 75.b6? would have robbed the king of shelter on b6 and allowed an immediate draw via ...Ra3-a1 checks."
        },
        {
          "game": "Ricardo De Guzman - Sam Shankland, San Francisco 2008",
          "page_ref": "pp. 53–54",
          "move_context": "54.g5! Ke6 55.Kg4! a5 56.g6!",
          "outcome_type": "positive_self_push_override",
          "paraphrased_lesson": "Putting the king in front via 54.Kg5? would have wasted tempos and allowed Black's ...Rb5-c5 counterplay; instead 54.g5! and 55.Kg4! supported the pawn from behind while keeping the black king out of f5."
        },
        {
          "game": "John Bryant - Sam Shankland, St Louis 2010",
          "page_ref": "pp. 55–57",
          "move_context": "26...a5? 27.f3? a4 28.b4! (instead of 26...Ra6!)",
          "outcome_type": "negative_self_push",
          "paraphrased_lesson": "In an opposite-side castling race where Black already had a half-open a-file for ...Ra6! and ...Qa5, pushing 26...a5? and 27...a4 allowed White to lock the queenside completely with 28.b4, blocking Black's own heavy artillery."
        },
        {
          "game": "Sergei Tiviakov - Orlen Ruiz Sanchez, Villahermosa 2016",
          "page_ref": "pp. 57–59 & 153–154",
          "move_context": "16.Bg5! f6? 17.Be3 (instead of 16...Kf8! or 16...Rc6)",
          "outcome_type": "negative_self_push_and_positive_compulsion",
          "paraphrased_lesson": "Tiviakov's 16.Bg5! provoked 16...f6?, which blunted Black's pride Dragon bishop on g7 and allowed White to dominate the a1-h8 diagonal with Bd4 without Black having any way to re-open the g7-bishop safely."
        },
        {
          "game": "Robert Zelcic - Loek van Wely, Elista Olympiad 1998",
          "page_ref": "pp. 60–62",
          "move_context": "16...f6! 17.Bh4 e6! 18.Bf2 Nd4! 19.Rd2 g5!? 20.Bg3 gxf4 21.Bxf4 e5! 22.Bg3 Bh6!",
          "outcome_type": "positive_self_push_override",
          "paraphrased_lesson": "Van Wely's 16...f6! was justified despite blocking the g7-bishop because it immediately freed ...e6! to kick the d5-knight and ...Nd4! to seize the initiative, while the g7-bishop was rerouted to a devastating new diagonal on h6."
        },
        {
          "game": "Boris Gelfand - Kiril Georgiev, France 2000",
          "page_ref": "pp. 154–156",
          "move_context": "22.Bd3! g6 ... 34.Nxf6 Bg8",
          "outcome_type": "positive_opponent_compulsion",
          "paraphrased_lesson": "With a white pawn on h6 and rook on g1, Gelfand played 22.Bd3! threatening Bxh7/Nxf5 to force 22...g6, permanently entombing Black's light-squared bishop on h7/g8 for the rest of the game."
        },
        {
          "game": "Tigran L. Petrosian - Boris Avrukh, Kemer 2007",
          "page_ref": "pp. 162–164",
          "move_context": "14.Bg5? f6! 15.Be3 b6 16.Ng1? f5!",
          "outcome_type": "negative_opponent_compulsion",
          "paraphrased_lesson": "White spent two tempos on 14.Bg5? and 15.Be3 to provoke 14...f6, violating Ch. 8 Guideline 2 because ...f6-f5 was already a desirable central break for Black that immediately re-opened the g7-bishop."
        }
      ]
    },
    "proposed_engineering_interpretation": {
      "comp_2_board_state_detection_logic": {
        "trigger_event": "Candidate move is a pawn push p_from -> p_to (or a piece threat aimed at compelling an enemy pawn push).",
        "state_predicates": [
          "ENDGAME_KING_PATH_OCCUPATION(p_to): In endgames, check if p_to is the primary passed pawn and if friendly King requires square p_to (or p_to + 1) to (a) gain opposition against enemy King, (b) shield against enemy Rook checks along files/ranks, or (c) attack a blocked enemy base pawn (e.g., h7).",
          "ENDGAME_RACE_OVERRIDE(p_to): Check if static/tactical race calculation shows p_to promotes or forces rook sacrifice without King occupying p_to.",
          "SELF_RAY_OCCLUSION(p_to): In middlegames, check if p_to intersects an active ray of a friendly Bishop (e.g., g7-b2 diagonal), traps a friendly Bishop ahead of the pawn chain (e.g., Ba4 cut off by ...b5), or allows the opponent to lock a half-open file where friendly Rooks/Queen have superior pressure.",
          "DYNAMIC_UNBLOCK_OR_REROUTE_OVERRIDE(p_to): If SELF_RAY_OCCLUSION is true for piece B, check if (a) p_to can legally and safely advance/capture on the next 1–3 plies (e.g., ...f6-f5), (b) piece B has an alternative open diagonal within 2–3 plies (e.g., Bg7-h6), or (c) the push unpins/activates higher-value central pieces (e.g., freeing ...e6 and ...Nd4)."
        ],
        "thresholds_and_weights": "unknown (not specified in source)"
      },
      "comp_3_socratic_prompts": {
        "level_1_primary_check_middlegame": "Before you push that pawn, check the roads your own pieces are using: does this pawn step into the diagonal of your bishop, cut off a piece's retreat, or help your opponent lock a file you want to keep open?",
        "level_1_primary_check_endgame": "You want to promote this passed pawn, which is natural—but if you push it right now, are you taking away the exact square your king needs to step onto to shield itself from checks or push the enemy king back?",
        "level_2_override_probe": "If this pawn move temporarily blocks your bishop, do you have a concrete way to push the pawn again soon (like ...f6-f5) or reroute that bishop to a new diagonal (like ...Bh6), or will it be buried alive?",
        "reciprocal_compulsion_prompt": "Look at your opponent's most dangerous bishop or passed pawn. Can you make a threat that forces one of their pawns to step forward and brick in their own bishop—and if they push it, are you sure they can't just push it a second time to break free?"
      }
    }
  }
}
```

---

### 1.4 Check (d): Compromising King Shelter & Zone Piece Ratio (Chapters 4 & 9)

```json
{
  "pedagogical_rule_spec": {
    "rule_id": "PRS-SHANKLAND-01D",
    "rule_name": "Pre-Commit Check (d): Compromising King Shelter and King-Zone Piece Ratio",
    "category": "Irreversible Pawn Advance / King Safety & Shelter Calculus",
    "target_components": ["Comp_2_BoardStateDetector", "Comp_3_SocraticCoach"],
    "source_citations": {
      "part_1_self_restraint": "Part I, Introduction (p. 14) & Chapter 4: Safe Houses should not be Compromised (pp. 67–86)",
      "part_2_opponent_compulsion": "Part II, Chapter 9: Invading the Castle (pp. 167–189)"
    },
    "source_derived_specification": {
      "core_principle_paraphrased": "Once a king's location is fixed (typically after castling), the pawns in front of it serve as its primary structural shield. In open or semi-open positions, advancing shelter pawns past the third rank creates permanent holes and open diagonals/files toward the monarch unless the center is locked, queens/attacking forces are absent, or the pushing side heavily outnumbers the opponent in the king zone.",
      "sub_guidelines_paraphrased": [
        {
          "guideline_id": "CH4-G1",
          "direction": "self_restraint",
          "page_ref": "p. 72",
          "rule_logic": "In an open or semi-open position where the king's residence is fixed, exercise extreme caution before advancing the pawns in front of your king beyond the third rank."
        },
        {
          "guideline_id": "CH4-G2",
          "direction": "self_restraint_override",
          "page_ref": "p. 74",
          "rule_logic": "Override Rule 1: Advancing a pawn in front of your king in an open or semi-open position is permissible if it achieves a concrete, high-value objective (such as winning a central pawn, securing a dominant knight outpost, or preventing an enemy endgame fortress) AND you are certain the opponent cannot generate meaningful threats against your king."
        },
        {
          "guideline_id": "CH4-G3",
          "direction": "self_restraint_piece_ratio",
          "page_ref": "p. 78",
          "rule_logic": "Override Rule 2 (King-Zone Force Count): When evaluating a pawn advance in front of your king, count how many enemy pieces can feasibly join an attack against your king versus how many friendly pieces can defend (or attack the enemy king in same-side castling)."
        },
        {
          "guideline_id": "CH9-G1",
          "direction": "opponent_compulsion",
          "page_ref": "p. 173",
          "rule_logic": "In an open position where your pieces are aimed toward the enemy king, look for threats (such as pins or mating batteries) that compel the opponent's king-shelter pawns to advance and weaken their shield."
        },
        {
          "guideline_id": "CH9-G2",
          "direction": "opponent_compulsion_positional",
          "page_ref": "p. 177",
          "rule_logic": "Even when you cannot launch an immediate mating attack, provoking an enemy king-shelter pawn forward in an open position is worthwhile if it costs minimal effort, because a loosened king shelter is a long-term positional liability that restricts enemy piece coordination."
        },
        {
          "guideline_id": "CH9-G3",
          "direction": "opponent_compulsion_restraint",
          "page_ref": "p. 179",
          "rule_logic": "Be wary of provoking the opponent's king-shelter pawns forward if doing so requires making strategic concessions of your own (such as surrendering central squares or allowing enemy counter-levers) and you lack a clear path for your pieces to reach the enemy king."
        },
        {
          "guideline_id": "CH9-G4",
          "direction": "opponent_compulsion_calculation",
          "page_ref": "p. 184",
          "rule_logic": "If loosening the opponent's king shelter requires making strategically dubious pawn pushes of your own, calculate concrete, immediate attacking variations first; if no clear tactical justification emerges, leave the pawns as they stand."
        }
      ],
      "override_exceptions_paraphrased": [
        "Pre-castling opening moves (e.g., 1.e4, 1.d4) where the king will evacuate the center to g1 or c1 (p. 67).",
        "Closed center positions (such as the Classical King's Indian in Korchnoi–Kasparov 1991, 12...g5! and 15...h5!) where zero enemy pieces have open lines or access to the kingside.",
        "Endgames where queens and major attacking forces have been traded off, reducing the opponent's mating probability to zero (e.g., Yu Yangyi–Sengupta 32.g4! 33.h4!).",
        "Same-side castled positions where the pushing player holds a decisive piece-count advantage in the kingside sector (e.g., Karpov–Taimanov 26.h4! 27.g4! with a 2-to-0 piece ratio on the kingside; Lovkov–Zhou Weiqi 14...g5!)."
      ],
      "explicit_board_conditions": {
        "king_location_permanence": "King is castled or permanently fixed on its flank (no legal/safe castling evacuation available).",
        "rank_threshold": "Advancing shelter pawns beyond the 3rd rank (to the 4th rank or further for White; 5th rank or further for Black), or provoking any shelter pawn advance (such as ...g7-g6 or ...g7-g5) that opens a diagonal/file.",
        "center_openness": "Open or semi-open central files/diagonals (specifically long diagonals like a8-h1 / a1-h8) vs. locked pawn chains.",
        "sector_piece_count": "Number of attacking pieces vs. defending pieces in the 4x4 quadrant surrounding the king (Shankland explicitly counts 6-to-0 in Korchnoi–Kasparov p. 72, and 2-to-0 in Karpov–Taimanov p. 79).",
        "numeric_evaluation_threshold": "unknown",
        "search_horizon_ply": "unknown"
      },
      "canonical_game_anchors": [
        {
          "game": "Garry Kasparov - Boris Spassky, Tilburg 1981",
          "page_ref": "pp. 68–71",
          "move_context": "33.g4?! f4! 34.h4?! Kg7 35.Bc3? e3!",
          "outcome_type": "negative_self_push",
          "paraphrased_lesson": "In an easily winning position, Kasparov pushed 33.g4?! and 34.h4?! in front of his king while Spassky's queen and bishop were lined up on the a8-h1 long diagonal; after 33...f4! cut off White's queen from returning to defend, 35...e3! blew open the long diagonal and cost Kasparov the game in time trouble."
        },
        {
          "game": "Viktor Korchnoi - Garry Kasparov, Amsterdam 1991",
          "page_ref": "pp. 72–74",
          "move_context": "12...g5! ... 15...h5! 16.h3 Rf7! ... 21...g4!",
          "outcome_type": "positive_self_push_override",
          "paraphrased_lesson": "With the center locked and a 6-to-0 non-royal piece count in Black's favor on the kingside quadrant, Kasparov pushed ...g5 and ...h5 without any risk to his king, generating a winning mating attack."
        },
        {
          "game": "Dmitry Svetushkin - Andrey Zhigalko, Eilat 2012",
          "page_ref": "pp. 75–78",
          "move_context": "15...g5! 16.Bc1 g4 17.Ne1 dxe5 (contrasted with altered diagram on p. 77 including h4 and ...h6)",
          "outcome_type": "positive_self_push_override",
          "paraphrased_lesson": "In an open position with queens on the board, 15...g5! was justified because it won the central e5-pawn while Black's f6-bishop and g6-knight repelled White's lone h6-bishop; however, in the altered position with h4 and ...h6 included, 1...g5?! failed because 2.hxg5 hxg5 opened the h-file and allowed White's knight to jump to g4."
        },
        {
          "game": "Anatoly Karpov - Mark Taimanov, Moscow 1972",
          "page_ref": "pp. 78–81",
          "move_context": "26.h4! h6 27.g4! Rb7 28.h5 (or 28.g5!)",
          "outcome_type": "positive_self_push_override",
          "paraphrased_lesson": "With both kings castled on the kingside, Karpov held a 2-to-0 piece advantage (Queen and Knight vs. zero Black pieces) on the kingside sector, justifying advancing h4 and g4 in front of his own king to spearhead a decisive attack."
        },
        {
          "game": "Sam Shankland - Jonny Hector, Helsingor 2015",
          "page_ref": "pp. 167–170",
          "move_context": "15.Bh4! g5 16.Bg3 ... 20.f4!",
          "outcome_type": "positive_opponent_compulsion",
          "paraphrased_lesson": "By pinning the f6-knight with 15.Bh4! (threatening Ng4 and e5), White forced 15...g5, permanently stripping the black king's pawn cover and enabling a decisive 20.f4! breakthrough five moves later."
        },
        {
          "game": "Konstantin Sakaev - Maxim Sorokin, Sochi 2006",
          "page_ref": "pp. 171–173",
          "move_context": "18.Qd3! g6 19.Qe4! Be8? 20.Qf4!",
          "outcome_type": "positive_opponent_compulsion",
          "paraphrased_lesson": "In a symmetrical IQP-liquidated structure, 18.Qd3! threatened Qxh7# to force 18...g6, weakening the dark squares and the a1-h8 diagonal where White's c3-bishop stood, immediately followed by 19.Qe4-f4-h6."
        },
        {
          "game": "Vitaly Kunin - Manuel Bosboom, Amsterdam 2016",
          "page_ref": "pp. 177–179",
          "move_context": "15...a3? 16.b4! Na4 17.Nce4 (instead of 15...Qxf5!)",
          "outcome_type": "negative_opponent_compulsion",
          "paraphrased_lesson": "Black pushed 15...a3? to loosen White's queenside castled king shelter, violating Ch. 9 Guideline 3 because it surrendered control of b4, allowing 16.b4! to evict Black's c5-knight to the rim on a4 while Black had no open lines to reach White's king."
        }
      ]
    },
    "proposed_engineering_interpretation": {
      "comp_2_board_state_detection_logic": {
        "trigger_event": "Candidate move advances a friendly pawn in the king's castled sector past rank 3 (or rank 6 for Black), OR threatens the enemy king zone to force an enemy shelter pawn advance.",
        "state_predicates": [
          "KING_RESIDENCE_FIXED(side): King has castled or lost castling rights and resides on files {f, g, h} or {a, b, c}.",
          "CENTER_LOCKED_STATUS(): Check if central files {c, d, e} are blocked by interlocking pawn chains with no legal pawn lever available within 2 plies.",
          "MATING_MATERIAL_PRESENT(opponent): Check if opponent retains Queen or >= 2 heavy/minor pieces capable of targeting the king zone.",
          "KING_ZONE_PIECE_RATIO(side): Compute (Friendly_Pieces_In_Or_Attacking_King_Quadrant) vs (Enemy_Pieces_In_Or_Attacking_King_Quadrant).",
          "SHELTER_DEPLETION_COUNT(move): Check if the pawn advance also triggers an immediate pawn trade (e.g., ...g5 met by hxg5) that removes two shelter pawns and opens a rook file."
        ],
        "thresholds_and_weights": "Source explicitly cites 6-to-0 (p. 72) and 2-to-0 (p. 79) sector piece counts as decisive; general cutoff threshold is unknown."
      },
      "comp_3_socratic_prompts": {
        "level_1_primary_check": "You are pushing a pawn in front of your castled king past the third rank. Is the center locked shut, or are there open files and diagonals (like the long diagonal) that your opponent's pieces could use to reach your king?",
        "level_2_piece_ratio_probe": "Count the pieces in that corner of the board: how many of your opponent's pieces can join an attack against your king, and how many of your own pieces are there to defend (or attack their king)?",
        "level_3_concrete_goal_probe": "Since the position is open and queens are still on the board, what concrete, high-value prize (like winning a central pawn or cementing an unbreakable outpost) does this push achieve right now—and will it allow your opponent to trade off a second shelter pawn?",
        "reciprocal_compulsion_prompt": "Can you make a direct threat (like a pin or a mate threat on h7) that forces your opponent to push a pawn in front of their king—without giving up key central squares of your own?"
      }
    }
  }
}
```

---

### 1.5 Check (e): Creating Opponent Hooks & Flank Lever Exposure (Chapters 5 & 10)

```json
{
  "pedagogical_rule_spec": {
    "rule_id": "PRS-SHANKLAND-01E",
    "rule_name": "Pre-Commit Check (e): Creating Opponent Hooks and Flank Lever Exposure",
    "category": "Irreversible Pawn Advance / Hook & Line-Opening Lever Calculus",
    "target_components": ["Comp_2_BoardStateDetector", "Comp_3_SocraticCoach"],
    "source_citations": {
      "part_1_self_restraint": "Part I, Introduction (p. 14) & Chapter 5: Keeping Your Door Locked (pp. 87–105)",
      "part_2_opponent_compulsion": "Part II, Chapter 10: Breaking a Dam (pp. 191–206)"
    },
    "source_derived_specification": {
      "core_principle_paraphrased": "A 'hook' is an advanced pawn that the opponent can challenge with a pawn break (lever) to forcibly open files and diagonals—especially when the hook pawn is fixed in place (unable to safely advance past the challenging pawn). Creating a hook in front of one's king in opposite-side castling, or on the flank where one is weaker in a closed position, hands the opponent a guaranteed line-opening mechanism.",
      "sub_guidelines_paraphrased": [
        {
          "guideline_id": "CH5-DEF",
          "direction": "definition",
          "page_ref": "p. 87",
          "rule_logic": "Definition of a Hook: An advanced pawn that an opponent can target with a pawn break to open lines, where every response (capturing, allowing a capture, or pushing) is unfavourable, and where pushing past the lever is typically illegal or tactically losing."
        },
        {
          "guideline_id": "CH5-G1",
          "direction": "self_restraint_opposite_castling",
          "page_ref": "p. 93",
          "rule_logic": "In open or semi-open positions with opposite-side castling, do not carelessly advance pawns in front of your king—especially if the advanced pawn cannot safely push again when challenged by an enemy pawn lever."
        },
        {
          "guideline_id": "CH5-G2",
          "direction": "self_restraint_opposite_castling_override",
          "page_ref": "p. 93",
          "rule_logic": "Override Rule: Creating a fixed pawn hook in front of your king in an open position with opposite-side castling is acceptable if the opponent is physically unable to execute the challenging pawn break (e.g., the lever square is blockaded by a piece) or lacks the firepower to mount an attack if the line opens."
        },
        {
          "guideline_id": "CH5-G3",
          "direction": "self_restraint_flank_asymmetry",
          "page_ref": "p. 101",
          "rule_logic": "When you hold the advantage on one side of the board (e.g., dictated by central pawn-chain direction), do not advance pawns in a way that creates hooks for your opponent to open lines on the other side where you are weaker."
        },
        {
          "guideline_id": "CH10-G1",
          "direction": "opponent_compulsion_closed_flank",
          "page_ref": "p. 196",
          "rule_logic": "In a closed or semi-closed position where you are stronger on one flank and weaker on the other, provoke your opponent into advancing a pawn to create a hook on your stronger side."
        },
        {
          "guideline_id": "CH10-G2",
          "direction": "opponent_compulsion_prophylactic_timing",
          "page_ref": "p. 197",
          "rule_logic": "Prophylactic Timing Rule: Before executing your own multi-move hook-and-break plan in a closed or semi-closed position, assess the opponent's attacking readiness on the opposite flank; if they are poised to break through your defenses first, neutralize their counterplay before resuming your attack."
        },
        {
          "guideline_id": "CH10-G3",
          "direction": "opponent_compulsion_development_lead",
          "page_ref": "p. 203",
          "rule_logic": "If you hold a lead in development in a fluid position but lack open lines to generate concrete threats, provoke an enemy pawn advance to create a hook and forcibly pry open files."
        }
      ],
      "override_exceptions_paraphrased": [
        "Blockading the lever square: Advancing ...h7-h5 creates a theoretical hook on h5, but if it anchors a knight on g4 (Kogan–Tukmakov 13...h5!; Campora–Epishin 18...h5!), White can never play the g2-g4 lever.",
        "Clamping the lever square on the weaker flank: Advancing 13.a4! in Sambuev–Xiong creates a theoretical hook on a4, but because White has two knights and a pawn clamping down on b5, Black can never play ...b7-b5.",
        "Absence of queens/attacking material: In Motylev–Makhmutov (25...h5!?), creating a hook on h5 in an endgame without queens is harmless because opening the g-file with g3-g4 cannot threaten mate and loses material tactically."
      ],
      "explicit_board_conditions": {
        "hook_geometry": "A pawn advanced to rank 3/4 (or 6/5 for Black) where an enemy pawn on an adjacent file can advance to rank(hook) - 1 to challenge it.",
        "bypass_availability": "Whether the challenged pawn can safely push past the lever when attacked (e.g., Najdorf pawn on g7 meeting h5-h6 with ...g7-g6! to keep the h-file closed, vs. Dragon pawn already on g6 unable to play ...g6-g5 against h4-h5).",
        "lever_square_control": "Whether the square required by the opponent's challenging pawn break (e.g., g4 against h5, or b5 against a4) is occupied or heavily over-controlled by friendly pieces.",
        "mutual_flank_race_tempo": "In closed positions with opposite-flank play, the number of tempos required to provoke and open the hook vs. the opponent's readiness to execute a breakthrough (e.g., ...h5 + ...Bxh3+) on the other wing.",
        "numeric_evaluation_threshold": "unknown",
        "search_horizon_ply": "unknown"
      },
      "canonical_game_anchors": [
        {
          "game": "Sicilian Dragon vs. Najdorf English Attack Comparison",
          "page_ref": "pp. 87–93",
          "move_context": "Dragon 14.h4! (targeting g6 hook) vs. Najdorf 11.h4?! ... 14.h6 g6! (and altered Najdorf with ...h6 included)",
          "outcome_type": "canonical_contrast",
          "paraphrased_lesson": "In the Dragon, the g6-pawn is a fixed hook because after h4-h5 it cannot push to g5, guaranteeing an open h- or g-file; in the Najdorf with pawns on f7/g7/h7, 11.h4-h5-h6 fails because Black plays 14...g6! bypassing the lever and keeping the h-file locked—unless Black carelessly played ...h6 earlier, turning h6 and g6 into fatal hooks."
        },
        {
          "game": "Artur Kogan - Vladimir Tukmakov, Ljubljana 1997",
          "page_ref": "pp. 94–96",
          "move_context": "13...h5! (instead of 13...hxg5 14.hxg5!)",
          "outcome_type": "positive_self_push_override",
          "paraphrased_lesson": "In an opposite-side castled position, 13...h5! created a fixed hook on h5, but because it anchored Black's knight on g4, White was physically unable to play the g2-g4 break for several tempos while Black's central/queenside attack crashed through."
        },
        {
          "game": "Sam Shankland - Timur Gareyev, Las Vegas 2012",
          "page_ref": "pp. 101–102",
          "move_context": "13...b4? 14.Nxg6! hxg6 15.Na4 Na6 16.a3!",
          "outcome_type": "negative_self_push",
          "paraphrased_lesson": "With pawns on a5 and b5 facing White's c5-d4 chain, Black's queenside was unbreakable (since a2-a4 would be met by ...b4 and b2-b4 by ...a4); by voluntarily pushing 13...b4?, Black created a fixed hook on b4 that gave White an immediate 16.a3! break."
        },
        {
          "game": "Bator Sambuev - Jerry Xiong, Ottawa 2009",
          "page_ref": "pp. 104–105",
          "move_context": "13.a4! Nc4 14.Bxc4 Rxc4 15.b3 Rc8 16.Ndb5 (instead of 13.h4? b5!)",
          "outcome_type": "positive_self_push_override",
          "paraphrased_lesson": "After 12...a5, White played 13.a4!, creating a theoretical hook on a4; this was justified because White's two knights (c3, d4) and a4-pawn clamped down on b5, preventing Black from ever playing ...b5 while securing the b5 outpost."
        },
        {
          "game": "French Winawer Sideline (6...Qc7?! 7.Qg4 f5 8.Qh5+! g6 9.Qd1!)",
          "page_ref": "pp. 191–193",
          "move_context": "7.Qg4 f5 8.Qh5+! g6 9.Qd1!",
          "outcome_type": "positive_opponent_compulsion",
          "paraphrased_lesson": "White spent three queen moves (Qd1-g4-h5-d1) to return to the starting position while forcing Black to play ...f5 and ...g6, creating two permanent hooks on the kingside where White's e5-d4 chain points."
        },
        {
          "game": "Magnus Carlsen - Oluwafemi Balogun, Tbilisi World Cup 2017 (contrasted with Leuba - Miles, Lugano 1989)",
          "page_ref": "pp. 196–200",
          "move_context": "28.Rh1! Ng6 29.Kf1! Rh8 30.Ke2 Bg3 31.a5! b5 32.Na3 Ne7 33.c4!",
          "outcome_type": "positive_prophylactic_hook_compulsion",
          "paraphrased_lesson": "Unlike Leuba (who rushed with 25.a5? b5! 26.Na3 and got mated by Miles's 28...h5! 29...Bxh3+!), Carlsen first spent three prophylactic moves (28.Rh1!, 29.Kf1!, 30.Ke2) to neutralize Black's kingside threats (...Nh4+ and rook invasion) before executing 31.a5! b5 32.Na3 and 33.c4! to crack the queenside hook."
        },
        {
          "game": "Ilya Smirin - Tomasz Markowski, Plovdiv 2003",
          "page_ref": "pp. 200–202",
          "move_context": "9.a4! b4 10.Na2 d5 11.e5 Ne4 12.c3!",
          "outcome_type": "positive_opponent_compulsion",
          "paraphrased_lesson": "With a lead in development in a fluid Scheveningen, Smirin played 9.a4! to force 9...b4, creating a hook that he immediately attacked with 12.c3! to open queenside files before Black could castle."
        }
      ]
    },
    "proposed_engineering_interpretation": {
      "comp_2_board_state_detection_logic": {
        "trigger_event": "Candidate move advances a pawn on a flank where the opponent has attacking prospects or pawn-lever capability, OR threatens an enemy pawn/square to compel a flank pawn advance.",
        "state_predicates": [
          "IS_FIXED_HOOK(p_to): Check if an enemy pawn on an adjacent file can advance to challenge p_to at square s_lever, AND when p_to is at rank(p_to), advancing p_to -> rank(p_to)+1 to bypass s_lever is either illegal (blocked) or loses material.",
          "BYPASS_LOCK_LOSS(p_from, p_to): Check if keeping the pawn on p_from would allow a two-pawn flexible formation (e.g., g7/h7 or a5/b5) capable of meeting either adjacent enemy lever by pushing past it, whereas advancing to p_to destroys that flexibility (as in Shankland–Gareyev 13...b4? or Dragon ...g6).",
          "LEVER_SQUARE_BLOCKADE_OVERRIDE(s_lever): Check if s_lever is occupied by a friendly piece (e.g., Ng4 blocking g2-g4) or controlled by >= 2 more friendly units than enemy units (e.g., Sambuev–Xiong clamping b5).",
          "OPPOSITE_FLANK_COUNTERPLAY_URGENCY(): In closed/semi-closed positions, check if the opponent has an active pawn break or sacrifice on the opposite wing within 2–3 plies before the hook plan can open files."
        ],
        "thresholds_and_weights": "Source notes a 4–5 tempo lag in Kogan–Tukmakov (p. 95) as decisive in an open position; general numeric cutoffs are unknown."
      },
      "comp_3_socratic_prompts": {
        "level_1_primary_check": "If you push this pawn, will it become a fixed 'hook' that your opponent can target with a pawn break to pry open a file—especially because your pawn won't be able to safely push past their lever?",
        "level_2_flexibility_probe": "Right now your two flank pawns stand side by side, ready to push past whichever pawn your opponent advances. If you push one of them now, are you giving your opponent the exact target they need to open lines on their strong side?",
        "level_3_blockade_override_probe": "Even though this pawn push creates a theoretical hook, can your opponent actually play the pawn break to challenge it, or do your pieces have the lever square completely locked down?",
        "reciprocal_compulsion_and_timing_prompt": "You can force your opponent to create a hook on your strong side—but before you spend several moves setting up that pawn break, check the other side of the board: is your opponent ready to break through against your king first, and should you play a prophylactic move to shut down their counterplay before starting your attack?"
      }
    }
  }
}
```

---

## 2. Doubled Pawn Calculus & Intermediate Attacker Elimination (`Comp 2` & `Comp 4`)

In Part III (*Pawns Seldom Move Sideways*, Chapters 11–13, pp. 208–263) and Part IV (*Compelling Enemy Pawns Sideways*, Chapters 14–16, pp. 264–325), Shankland analyzes the three structural dimensions of doubled pawns:
1. **Inability to create a passed pawn** on a majority flank (Chapters 11 & 14).
2. **Vulnerability to attack / artificial isolation** when the front pawn lacks adjacent pawn support and the rear pawn blocks rook defense along the file (Chapters 12 & 15).
3. **Failure to control critical squares or close key lines / entombing friendly pieces**, and the **Intermediate Attacker Elimination** defense that neutralizes open-file attacks arising from doubled pawns (Chapters 13 & 16).

Below are the structured `PedagogicalRuleSpec` JSON objects for the Doubled Pawn Calculus, beginning with the primary specification for **Open-File King Exposure, Outpost Surrender & Intermediate Attacker Elimination (`PRS-SHANKLAND-02A`)** and its **`Comp 4` PGN Mining Filter**, followed by the specifications for Majority/Endgame Calculus (`PRS-SHANKLAND-02B`) and Frontal Targetability Calculus (`PRS-SHANKLAND-02C`).

### 2.1 Primary Spec: Open-File King Exposure, Outpost Surrender & Intermediate Attacker Elimination (Chapters 13 & 16)

```json
{
  "pedagogical_rule_spec": {
    "rule_id": "PRS-SHANKLAND-02A",
    "rule_name": "Doubled Pawn Calculus: Open-File Exposure, Outpost Surrender, Piece Entombment, and Intermediate Attacker Elimination",
    "category": "Doubled Pawn Calculus / Intermediate Prophylaxis & PGN Mining",
    "target_components": ["Comp_2_BoardStateDetector", "Comp_3_SocraticCoach", "Comp_4_PGNMiningFilter"],
    "source_citations": {
      "part_3_self_restraint": "Part III, Introduction (p. 209) & Chapter 13: Avoiding Redundant Workers (pp. 245–262)",
      "part_4_opponent_compulsion": "Part IV, Introduction (p. 265) & Chapter 16: Hiding in Plain Sight (pp. 307–324)"
    },
    "source_derived_specification": {
      "core_principle_paraphrased": "When a pawn captures sideways to become doubled, it vacates its original file and sits behind or in front of a colleague. This is fatal when: (1) vacating the original file opens a line toward the king AND deprives the defender of the pawn push needed to kick an enemy attacking outpost or clog the file, (2) the square directly in front of the forward doubled pawn becomes an uncontestable enemy outpost, or (3) immobile doubled pawns permanently entomb a friendly bishop or rim knight. Conversely, such doubled pawns become harmless if the defender executes an intermediate move that trades off or evicts the opponent's key attacking minor-piece outpost before the open-file battery can strike, or if doubling achieves a higher-priority dynamic goal.",
      "sub_guidelines_paraphrased": [
        {
          "guideline_id": "CH13-G1",
          "direction": "self_restraint_outpost_and_line",
          "page_ref": "p. 249",
          "rule_logic": "Be cautious about allowing your pawns to be doubled if the square directly in front of the newly doubled pawn can be exploited as an outpost by your opponent, or if the capturing pawn vacates a square/file where it was needed to block a key line or kick an enemy attacker."
        },
        {
          "guideline_id": "CH13-G2",
          "direction": "intermediate_attacker_elimination_override",
          "page_ref": "p. 251",
          "rule_logic": "Override Rule 1 (Piece Compensation & Intermediate Attacker Elimination): You may allow your pawns to be doubled in a way that opens a line or weakens the square in front of them, provided your pieces can compensate and prevent the opponent from exploiting the defect—specifically by challenging or trading off the opponent's key attacking minor piece outpost via an intermediate defensive move."
        },
        {
          "guideline_id": "CH13-G3",
          "direction": "higher_priority_dynamic_override",
          "page_ref": "p. 251",
          "rule_logic": "Override Rule 2 (Higher-Priority Dynamic Goal): You may allow your pawns to be doubled in a way that grants the opponent an outpost or open line if doing so accomplishes a higher-priority strategic or dynamic objective (such as paralyzing the opponent's queenside development along a long diagonal)."
        },
        {
          "guideline_id": "CH13-G4",
          "direction": "self_restraint_piece_entombment",
          "page_ref": "p. 258",
          "rule_logic": "Avoid doubling your pawns if they will occupy a square or permanently block a diagonal required by one of your own pieces (especially a bishop), because doubled pawns are far less mobile than single pawns and often cannot advance to free the entombed piece."
        },
        {
          "guideline_id": "CH16-G1",
          "direction": "opponent_compulsion_outpost_creation",
          "page_ref": "p. 312",
          "rule_logic": "If doubling your opponent's pawns weakens a critical square directly in front of the more advanced doubled pawn, making that exchange is generally strong because no pawn on that file can ever evict your piece from the outpost."
        },
        {
          "guideline_id": "CH16-G2",
          "direction": "opponent_compulsion_bishop_entombment",
          "page_ref": "p. 317",
          "rule_logic": "Forcing or enticing your opponent to double their pawns in a way that locks their bishop behind the rear doubled pawn is almost always advantageous, effectively reducing them to playing a piece down."
        },
        {
          "guideline_id": "CH16-G3",
          "direction": "opponent_compulsion_bishop_escape_override",
          "page_ref": "p. 318",
          "rule_logic": "Override Rule: If the opponent can avoid the pawn-doubling capture (e.g., by attacking your advanced pawn with a piece first) or if their bishop can eventually break out, do not sacrifice material or time trying to entomb it."
        },
        {
          "guideline_id": "CH16-G4",
          "direction": "opponent_compulsion_rim_knight_restriction",
          "page_ref": "p. 321",
          "rule_logic": "When an opponent's knight is on the edge of the board, consider doubling an adjacent enemy pawn so that the newly doubled pawn occupies the retreat square needed to bring the knight back into play."
        }
      ],
      "fatal_vs_harmless_calculus_summary": {
        "when_fatal": [
          "Case 1 (Uncontested Minor-Piece Outpost + Open-File Heavy Battery): A capture (e.g., Bxg6 hxg6) drags the h7-pawn to g6, opening the h-file and eliminating the ...h7-h6 resource that would evict an enemy knight on g5. With the g5-knight uncontested (controlling h7/f7) and the enemy queen/rooks entering the h-file (Qh4), the attack is fatal (Dreev–Jakovenko 20...b4? 21.Bxg6! hxg6 22.Qh4!).",
          "Case 2 (Exchange Sacrifice Inducing Outpost + Open File): Allowing Rxf6 gxf6 drags the g7-pawn to f6, opening the g-file toward the king and surrendering the f5-outpost to an enemy knight because no g7-pawn remains to play ...g6, while no defending piece can challenge f5 (Djukic–Mogilarov 19...Bxa3? 20.Rxf6! gxf6 21.Nf5).",
          "Case 3 (Frontal Outpost Domination): Doubling pawns via pawn sacrifice or minor-piece trade (e.g., 19.b6! axb6 20.Nb5! in Hammer–Blomqvist; 10.Nxg6 hxg6 followed by g3, h4, Ng5! in Carlsen–Wang Hao; 14...Bxg3! 15.hxg3 followed by ...Ng4! in Ikonnikov–Sasikiran) creates a permanent knight outpost directly in front of the doubled pawns.",
          "Case 4 (Piece Entombment Behind Immobile Doubled Pawns): Doubling/tripling pawns locks a bishop or rim knight out of the game permanently (Sutovsky–Ju Wenjun 20...Qe6? 21.Qxe6 fxe6; Short–Kramnik 19...d5! locking Bb3 behind c2/c3; Harsha–Vidit 8...Bxc3+! 9.bxc3?!; MVL–Ding Liren 7.e6! ... 15...fxe6; Hou Yifan–Nakamura 15...Nxb3! 16.axb3 a5! locking Na4)."
        ],
        "when_harmless_or_neutralized": [
          "Case A (Intermediate Attacker Elimination — Dreev–Jakovenko 20...Bf4!): Before allowing the open-file battery (Bxg6 hxg6 and Qh4) to become lethal, the defender plays an intermediate move (20...Bf4!) that directly challenges the key attacking minor-piece outpost (Ng5). If the attacker still plays 21.Bxg6 hxg6 22.Qh4?!, the defender captures the outpost knight (22...Bxg5! 23.Qxg5 b4!), completely neutralizing the h-file mating net and leaving the doubled g-pawns harmless.",
          "Case B (Prophylactic Overprotection of the Sacrifice Target — Djukic–Mogilarov 19...Re6! or Ikonnikov–Sasikiran 20.Bxg6!): The defender plays 19...Re6! to overprotect f6 and prevent the Rxf6 exchange sacrifice entirely, or in Ikonnikov–Sasikiran plays 20.Bxg6! fxg6 to keep the queen guarding g4 and prevent the enemy knight from landing on the g4 outpost.",
          "Case C (Higher-Priority Dynamic Paralysis — Navara–Ponomariov 11.c4!):",
          "White allows Black to double White's b-pawns (11...Nxb3 12.Qxb3 Qxb3 13.axb3 Nb4) and occupy the b4-outpost because c4 + Be3-b6 + Ne5 + Rfd1 completely paralyzes the rest of Black's queenside, proving that one good outpost piece cannot compensate for multiple entombed pieces."
        ]
      },
      "explicit_board_conditions": {
        "structural_capture": "A piece capture on g6/f6/g3/b6/c3 that forces a pawn from an adjacent file (e.g., h7->g6, g7->f6, h2->g3, a7->b6, a2->b3, b2->c3) to recapture.",
        "vacated_file_and_pawn_lever_loss": "The recapturing pawn leaves its home file (opening that file for heavy pieces) and can no longer advance on its original file (e.g., ...h7-h6 is no longer possible to evict a knight on g5).",
        "key_attacking_minor_piece_outpost": "An enemy minor piece (typically a knight on g5, f5, g4, or b5) that coordinates with a heavy piece (Queen/Rook) on the newly opened file to threaten mate (e.g., Ng5 + Qh4 targeting h7).",
        "intermediate_defensive_move_condition": "A 1-ply intermediate move by the defender (e.g., 20...Bf4!) that brings a friendly piece to attack/trade off the opponent's key attacking minor piece (Ng5) at the exact moment the opponent prepares or executes the pawn-doubling capture (21.Bxg6 hxg6).",
        "numeric_evaluation_threshold": "unknown",
        "search_horizon_ply": "unknown"
      },
      "canonical_game_anchors": [
        {
          "game": "Alexey Dreev - Dmitry Jakovenko, Togliatti 2003",
          "page_ref": "pp. 245–247 & 249–251",
          "move_context": "Game: 20...b4? 21.Bxg6! hxg6 22.Qh4! bxc3 23.Rhe1! Be5 24.Qh7+ (1-0) vs. Shankland's Refutation: 20...Bf4! 21.Bxg6 hxg6 22.Qh4?! Bxg5! 23.Qxg5 b4!",
          "outcome_type": "canonical_contrast_intermediate_attacker_elimination",
          "paraphrased_lesson": "In the game, 20...b4? ignored White's threat of 21.Bxg6! hxg6 22.Qh4!, which was fatal because dragging the h7-pawn to g6 opened the h-file and removed Black's ability to play ...h7-h6 to kick the g5-knight. However, retreating 20...Nf8? also lost to 21.Bxh7+!. The correct solution was the intermediate defensive move 20...Bf4!, targeting the g5-knight so that 21.Bxg6 hxg6 22.Qh4?! is met by 22...Bxg5! 23.Qxg5 b4!, eliminating the key attacking knight and rendering the doubled g-pawns harmless."
        },
        {
          "game": "Nikola Djukic - Dimitar Mogilarov, Plovdiv 2012",
          "page_ref": "pp. 247–249",
          "move_context": "19...Bxa3? 20.Rxf6! gxf6 21.Nf5 Bf8 22.Bxc4! (instead of 19...Re6!)",
          "outcome_type": "negative_self_allow_doubled_pawns",
          "paraphrased_lesson": "Grabbing a pawn with 19...Bxa3? allowed 20.Rxf6! gxf6, dragging the g7-pawn to f6, opening the g-file, and surrendering the f5-outpost to White's knight with no piece able to challenge f5; Black should have played 19...Re6! to prevent the sacrifice."
        },
        {
          "game": "David Navara - Ruslan Ponomariov, Wijk aan Zee 2007",
          "page_ref": "pp. 251–253",
          "move_context": "11.c4! Nxd3 12.Qxb3 Qxb3 13.axb3 Nb4 14.Be3! a6 15.Bb6 Bd7 16.Ne5!",
          "outcome_type": "positive_self_allow_doubled_pawns_override",
          "paraphrased_lesson": "Navara voluntarily accepted doubled b-pawns that gifted Ponomariov a knight outpost on b4 because 11.c4! and 14.Be3-b6 locked Black's c8-bishop and a8-rook out of the game, proving a higher-priority dynamic goal overrides a single enemy outpost."
        },
        {
          "game": "Nigel Short - Vladimir Kramnik, London 2011 (contrasted with Kramnik - Short, Moscow 1996)",
          "page_ref": "pp. 255–258",
          "move_context": "19...d5! (entombing White's b3-bishop behind c2/c3 doubled pawns)",
          "outcome_type": "positive_opponent_entombment",
          "paraphrased_lesson": "Kramnik played 19...d5! to fix White's doubled c2/c3 pawns, permanently entombing the b3-bishop and trading off all other pieces to win a de facto piece-up endgame; by contrast, in Kramnik–Short 1996, 24.f5? failed to entomb Black's h7-bishop because Black's pawns were not doubled and ...Bg8 plus ...f6 freed the bishop."
        },
        {
          "game": "Hou Yifan - Hikaru Nakamura, Wijk aan Zee 2013",
          "page_ref": "pp. 319–321",
          "move_context": "15...Nxb3! 16.axb3 a5!",
          "outcome_type": "positive_opponent_compulsion",
          "paraphrased_lesson": "With White's knight on the rim at a4, Nakamura traded 15...Nxb3! 16.axb3 and played 16...a5!, using White's newly doubled b3-pawn to occupy the b2-retreat path and leave the a4-knight stranded out of play."
        }
      ]
    },
    "proposed_engineering_interpretation": {
      "comp_2_board_state_detection_logic": {
        "trigger_event": "Position contains a candidate capture (or threat of capture) `C_double` (e.g., `Bxg6`, `Rxf6`, `Bxg3`, `Nxb3`) that forces a pawn recapture `p_adj -> sq_cap`, creating doubled pawns on `file(sq_cap)` and vacating `file(p_adj)`.",
        "state_predicates": [
          "OPEN_FILE_AND_LEVER_LOSS(p_adj, sq_cap): Check if `p_adj -> sq_cap` opens `file(p_adj)` (e.g., h-file or g-file) toward the defender's King AND eliminates the defender's pawn-push lever (e.g., `...h7-h6` or `...g7-g6`) that would otherwise attack `sq_outpost` (e.g., `g5` or `f5`).",
          "OUTPOST_BATTERY_SYNERGY(sq_outpost, file_open): Check if the attacker has (or can place within 1 ply) a minor piece on `sq_outpost` (e.g., `Ng5`, `Nf5`, `Ng4`, `Nb5`) AND a heavy piece (Queen/Rook) able to enter `file_open` (e.g., `Qh4`, `Rg3`) targeting squares adjacent to the defender's King (`h7`, `g7`).",
          "INTERMEDIATE_ATTACKER_ELIMINATION_AVAILABLE(sq_outpost): Check if the defender has a legal 1-ply intermediate move `M_inter` (e.g., `20...Bf4!`) BEFORE `C_double` (or before the heavy piece enters `file_open`) that attacks `sq_outpost` with a piece of equal or lesser value, such that after `C_double` (`21.Bxg6 hxg6`) and heavy-piece entry (`22.Qh4`), the defender can execute `Capture(sq_outpost)` (`22...Bxg5!`) or force the minor piece to retreat, extinguishing the mating threat.",
          "PIECE_ENTOMBMENT_CHECK(sq_cap): Check if the doubled pawn stack on `file(sq_cap)` (plus fixed enemy pawns ahead of it, e.g., `d5` ahead of `c3/c2` or `a5` ahead of `b3/b2`) reduces the legal mobility of a friendly Bishop or rim Knight to <= 1 non-active square with no pawn lever available to free it."
        ],
        "thresholds_and_weights": "unknown (not specified in source)"
      },
      "comp_3_socratic_prompts": {
        "level_1_primary_check": "Your opponent is threatening to capture a piece and drag your pawn sideways into a doubled pawn structure. If your pawn leaves its file to recapture, which file opens up toward your king, and which kicking move (like ...h7-h6 or ...g7-g6) do you permanently lose?",
        "level_2_intermediate_defense_probe": "You can't stop your opponent from doubling your pawns and opening that file—but look at their attacking pieces: your opponent needs both their heavy piece on the open file AND their minor piece on its outpost to mate you. Can you play an intermediate move right now (like ...Bf4!) to challenge or trade off that key attacking knight before their queen gets to the open file?",
        "level_3_entombment_probe": "If those pawns become doubled and fixed in place, look at the bishop or knight sitting behind them: will that piece ever have a legal way to get back into the game, or will you effectively be playing a piece down?",
        "reciprocal_compulsion_prompt": "Can you capture a piece or push a pawn to drag your opponent's pawn sideways—either to plant your knight directly in front of the new doubled pawn where no pawn can ever kick it, or to wall in their bishop behind their own pawns?"
      },
      "comp_4_pgn_mining_filter": {
        "filter_id": "COMP4-FILTER-DOUBLED-PAWN-INTERMEDIATE-DEFENSE",
        "filter_objective": "Mine PGN databases for tactical/positional battlegrounds matching Shankland's Chapter 13 paradigm: positions where an impending pawn-doubling capture near the king (or flank) threatens a lethal open-file + minor-piece-outpost attack, distinguishing games where the defender blundered by ignoring it vs. games/variations where an intermediate attacker-elimination move neutralized the doubled-pawn defect.",
        "source_derived_anchor_criteria": {
          "primary_game_model": "Dreev–Jakovenko, Togliatti 2003 (move 20: 20...b4? vs. 20...Bf4!)",
          "secondary_game_models": [
            "Djukic–Mogilarov, Plovdiv 2012 (move 19: 19...Bxa3? 20.Rxf6! gxf6 21.Nf5 vs. 19...Re6!)",
            "Ikonnikov–Sasikiran, Vlissingen 2016 (move 20: 20.axb5? Bxd3! 21.Qxd3 Ng4! vs. 20.Bxg6!)"
          ],
          "structural_signature_in_text": "Attacker has a minor piece on an attacking outpost (e.g., Ng5) and a bishop/rook poised to capture a defender on g6/f6, forcing hxg6/gxf6; Defender has a candidate intermediate move (...Bf4!) that attacks the outpost piece (Ng5) prior to the heavy-piece battery (Qh4) completing."
        },
        "proposed_engineering_pgn_pipeline": {
          "stage_1_pre_condition_board_filter": [
            "1. King Castled State: Defender's King is castled (e.g., on g8/h8 or b8/c8) with an intact f7-g7-h7 (or a7-b7-c7) pawn shield, OR already has doubled pawns on g6/g7 (or f6/f7) with an open h/g-file.",
            "2. Impending Pawn-Doubling Capture (`M_cap`): Attacker has a legal capture `Bxg6`, `Nxg6`, or `Rxf6` (or symmetrical equivalents for White/Queenside) where the Defender's forced recapture is a pawn move `h7xg6` or `g7xf6` that doubles pawns and opens the `h`-file or `g`-file.",
            "3. Supporting Minor-Piece Outpost (`P_outpost`): Attacker has a minor piece (typically a Knight on `g5` or `f5`, or ready to jump to `f5`/`g4` in 1 ply) that attacks squares in the Defender's king zone (`h7`, `f7`, `g7`) AND would normally be evictable by the pawn that gets dragged sideways (`...h7-h6` or `...g7-g6`).",
            "4. Heavy-Piece Battery Readiness (`P_heavy`): Attacker has a Queen or Rook within 1 ply of entering the newly opened file (e.g., `Qg4->h4` or `Rf1-f3-g3`)."
          ],
          "stage_2_branch_classification_filter": {
            "branch_type_A_fatal_blunder_pattern": {
              "description": "Defender ignores the threat and plays a non-interfering counterattacking move (e.g., `20...b4?` or `19...Bxa3?`).",
              "move_sequence_regex_ast": [
                "Ply 1 (Defender): Plays move `M_naive` that neither prevents `M_cap` nor attacks `P_outpost`.",
                "Ply 2 (Attacker): Executes `M_cap` (e.g., `Bxg6` or `Rxf6`).",
                "Ply 3 (Defender): Recaptures with pawn `hxg6` or `gxf6` (creating doubled pawns and opening file).",
                "Ply 4 (Attacker): Moves `P_heavy` onto the opened file (e.g., `Qh4`) or jumps `P_outpost` into the vacated square (`Nf5`).",
                "Outcome Verification: Attacker achieves a decisive advantage because `P_outpost` cannot be kicked by a pawn and `P_heavy` + `P_outpost` force mate or heavy material gain."
              ]
            },
            "branch_type_B_intermediate_attacker_elimination_pattern": {
              "description": "Defender plays an intermediate piece move (`M_inter`, e.g., `20...Bf4!`) that attacks/challenges `P_outpost` (`Ng5`) before the battery is established.",
              "move_sequence_regex_ast": [
                "Ply 1 (Defender): Plays `M_inter` (piece move that brings an attacker to bear on `P_outpost`, e.g., `...Bf4!`).",
                "Ply 2–4 (Sub-variation / Game continuation): If Attacker still executes `M_cap` (`21.Bxg6 hxg6`) and `P_heavy` entry (`22.Qh4`), Defender executes `Capture(P_outpost)` (`22...Bxg5!`), neutralizing the open-file attack despite having doubled pawns."
              ]
            }
          },
          "stage_3_engine_verification_parameters": {
            "eval_swing_threshold_cp": "unknown (not specified in source; engineering implementation requires empirical calibration)",
            "lookahead_depth_plies": "Source demonstrates a 4-to-6 ply concrete verification window (e.g., 20...Bf4! 21.Bxg6 hxg6 22.Qh4 Bxg5 23.Qxg5 b4!); general engine depth is unknown."
          }
        }
      }
    }
  }
}
```

---

### 2.2 Secondary Spec: Endgame Majority Paralysis vs. Dynamic Middlegame Compensation & Undoubling Breaks (Chapters 11 & 14)

```json
{
  "pedagogical_rule_spec": {
    "rule_id": "PRS-SHANKLAND-02B",
    "rule_name": "Doubled Pawn Calculus: Endgame Majority Paralysis vs. Middlegame Dynamics and Undoubling Levers",
    "category": "Doubled Pawn Calculus / Majority & Endgame Transition",
    "target_components": ["Comp_2_BoardStateDetector", "Comp_3_SocraticCoach"],
    "source_citations": {
      "part_3_self_restraint": "Part III, Chapter 11: Single-File Lines are Easily Blocked (pp. 211–226)",
      "part_4_opponent_compulsion": "Part IV, Chapter 14: Winning 1 vs 2 Combat (pp. 267–288)"
    },
    "source_derived_specification": {
      "core_principle_paraphrased": "A pawn majority containing doubled pawns acts like a single-file line that can be held back by one fewer enemy pawn, rendering it incapable of producing a passed pawn in a pure pawn endgame. However, this defect only matters when the doubled pawns are on the majority side and the game is close to (or can be forcibly simplified into) an endgame; in the opening or middlegame, dynamic factors (bishop pair, open files, king attacks, space) take precedence, and in endgames, exchanging off one of the doubled pawns restores the majority's health.",
      "sub_guidelines_paraphrased": [
        {
          "guideline_id": "CH11-G1",
          "direction": "self_restraint_majority_check",
          "page_ref": "p. 217",
          "rule_logic": "When deciding whether to accept doubled pawns, check if they lie on the flank where you have a pawn majority and hope to create a passed pawn; if they are on the minority flank or in a symmetrical structure with no majorities, their inability to create a passer is irrelevant."
        },
        {
          "guideline_id": "CH11-G2",
          "direction": "self_restraint_game_phase_override",
          "page_ref": "p. 218",
          "rule_logic": "Override Rule 1 (Game Phase Distance): The earlier the game phase (opening and early middlegame), the less a crippled pawn majority matters; do not reject dynamic middlegame advantages (like the bishop pair or a mating attack) out of fear of a distant pawn endgame."
        },
        {
          "guideline_id": "CH11-G3",
          "direction": "self_restraint_endgame_space_override",
          "page_ref": "p. 222",
          "rule_logic": "Override Rule 2 (Endgame Space & Tempo): Even in an endgame, doubling your own majority pawns is justified if it gains critical tempos, fixes enemy weaknesses, and allows your pawn mass to surge forward to cramp the opponent's pieces."
        },
        {
          "guideline_id": "CH14-G1",
          "direction": "opponent_compulsion_phase_scaling",
          "page_ref": "p. 273",
          "rule_logic": "The closer the position is to a king-and-pawn endgame (or the easier it is to force mass piece trades down open files), the higher you should prioritize doubling the opponent's pawn majority—either to win via your own healthy majority or to save a pawn-down endgame defensively."
        },
        {
          "guideline_id": "CH14-G2",
          "direction": "self_repair_undoubling_lever",
          "page_ref": "p. 275",
          "rule_logic": "If you have an ineffective pawn majority due to doubled pawns, look for pawn breaks that force an exchange of one of your doubled pawns to restore a healthy, mobile majority."
        },
        {
          "guideline_id": "CH14-G3",
          "direction": "opponent_suppression_block_undoubling",
          "page_ref": "p. 280",
          "rule_logic": "When your opponent has a crippled majority due to doubled pawns, prioritize clamping down on the square in front of their doubled pawn so they can never advance and trade it off."
        }
      ],
      "explicit_board_conditions": {
        "majority_flank_check": "Flank where Friendly_Pawns > Enemy_Pawns (e.g., 4v3 queenside or 4v3/3v2 kingside).",
        "simplification_distance": "Number of piece pairs remaining on the board and presence of open files (e.g., open d-file) allowing forced rook/queen exchanges.",
        "undoubling_lever_square": "The square directly in front of the doubled pawn stack where advancing the pawn creates a contact trade with an enemy pawn.",
        "numeric_evaluation_threshold": "unknown",
        "search_horizon_ply": "unknown"
      },
      "canonical_game_anchors": [
        {
          "game": "Ray Robson - Alexander Ivanov, St Louis 2011 & Sam Shankland - Oliver Barbosa, New York 2009",
          "page_ref": "pp. 213–217",
          "move_context": "Robson 24.Nxg6! ... 25.Qd3!; Shankland 24.Bxe4! Rxe4 25.Re1!",
          "outcome_type": "positive_simplification_into_pawn_endgame",
          "paraphrased_lesson": "Both players recognized that Black's doubled pawn majority could never produce a passed pawn in a pure king-and-pawn endgame, and immediately forced off the remaining pieces to convert their own healthy majorities."
        },
        {
          "game": "Wang Hao - Oliver Dimakiling, Abu Dhabi 2014 & Giorgi Kacheishvili - Michael Roiz, Las Vegas 2013",
          "page_ref": "pp. 219–222",
          "move_context": "Wang Hao 23.Bg5! Bxg5 24.fxg5; Kacheishvili 22.exf4! Rdc7 23.f5! Bd7 24.g4!",
          "outcome_type": "positive_self_doubling_override",
          "paraphrased_lesson": "Wang Hao doubled his kingside majority pawns to pry open the f-file for a lethal mating attack; Kacheishvili recaptured 22.exf4! in a rook-and-minor-piece endgame to gain tempo with 23.f5! and 24.g4!, cramping Black's entire army."
        },
        {
          "game": "Parimarjan Negi - Daniel Naroditsky, San Francisco (Rapid) 2017",
          "page_ref": "pp. 270–272",
          "move_context": "34...f4! 35.gxf4 Nf5! 36.c3 Nxh4",
          "outcome_type": "positive_defensive_opponent_doubling",
          "paraphrased_lesson": "Down a pawn in a knight endgame, Naroditsky pitched a second pawn with 34...f4! 35.gxf4 Nf5! to win the h4-pawn and leave White with doubled f-pawns on a 2-vs-1 kingside majority that could not produce a second passed pawn."
        },
        {
          "game": "Ian Nepomniachtchi - Daniel Fridman, Aix-les-Bains 2011",
          "page_ref": "pp. 281–284",
          "move_context": "33...Rc5? 34.Rxe4! Rxf5 35.Ke2! h5 36.c4! (instead of 33...Nd2+! 34.Ke2 Nc4!)",
          "outcome_type": "negative_failure_to_block_undoubling",
          "paraphrased_lesson": "White's extra pawn was a doubled c-pawn on a 3-vs-2 queenside. By trading knights with 33...Rc5?, Fridman allowed White to play 35.Ke2! and 36.c4! to undouble/pass the c-pawn, whereas 33...Nd2+! 34.Ke2 Nc4! would have blockaded c4 permanently and drawn easily."
        }
      ]
    },
    "proposed_engineering_interpretation": {
      "comp_2_board_state_detection_logic": {
        "trigger_event": "Move creates doubled pawns on a flank OR changes piece-control over the square directly in front of an existing doubled-pawn majority.",
        "state_predicates": [
          "IS_MAJORITY_FLANK(side, flank): Count(Friendly_Pawns, flank) > Count(Enemy_Pawns, flank).",
          "ENDGAME_PROXIMITY_SCORE(): Check if remaining non-pawn material is <= 1 minor/rook pair per side OR forced trades exist on open files.",
          "UNDOUBLING_LEVER_AVAILABLE(doubled_file): Check if the side with doubled pawns can legally advance the front (or rear) doubled pawn to force a pawn capture against an adjacent enemy pawn, or if the defender has a piece/pawn clamp on that advance square."
        ],
        "thresholds_and_weights": "unknown (not specified in source)"
      },
      "comp_3_socratic_prompts": {
        "level_1_primary_check": "Are these doubled pawns on the side of the board where that player has a pawn majority and needs to create a passed pawn, or are they on the minority side where they only need to defend?",
        "level_2_phase_and_trade_probe": "How many pieces are left on the board? Can you force exchanges down the open files to reach a pure pawn endgame where their doubled majority is paralyzed, or are there too many middlegame pieces and attacking chances for that to matter yet?",
        "level_3_undoubling_clamp_probe": "Your opponent's extra pawn is doubled and useless right now—unless they manage to push it and trade it off! How can you blockade the square directly in front of their doubled pawn so they can never straighten out their structure?"
      }
    }
  }
}
```

---

### 2.3 Tertiary Spec: Artificial Isolation & Frontal Targetability vs. Unassailable Chains (Chapters 12 & 15)

```json
{
  "pedagogical_rule_spec": {
    "rule_id": "PRS-SHANKLAND-02C",
    "rule_name": "Doubled Pawn Calculus: Frontal Targetability vs. Defended Chains and Inaccessible Targets",
    "category": "Doubled Pawn Calculus / Targetability & File-Blockade",
    "target_components": ["Comp_2_BoardStateDetector", "Comp_3_SocraticCoach"],
    "source_citations": {
      "part_3_self_restraint": "Part III, Chapter 12: Footsoldiers Must Coordinate (pp. 227–244)",
      "part_4_opponent_compulsion": "Part IV, Chapter 15: Bumping Enemies into Each Other (pp. 289–306)"
    },
    "source_derived_specification": {
      "core_principle_paraphrased": "Doubled pawns cannot defend each other, and the rear pawn blocks friendly rooks from defending the front pawn from behind along the file. Consequently, if the front doubled pawn cannot be defended by an adjacent friendly pawn, it becomes artificially isolated and vulnerable to attack. However, this vulnerability disappears if an adjacent pawn guards the front pawn, if the opponent's pieces have no open lines or routes to attack it, or if doubling yields immediate open-file initiative or liquidates the front pawn.",
      "sub_guidelines_paraphrased": [
        {
          "guideline_id": "CH12-G1",
          "direction": "self_restraint",
          "page_ref": "p. 231",
          "rule_logic": "Be wary of doubling your pawns if the resulting structure leaves the more advanced doubled pawn unable to be defended by an adjacent friendly pawn."
        },
        {
          "guideline_id": "CH12-G2",
          "direction": "self_restraint_override",
          "page_ref": "p. 234",
          "rule_logic": "Override Rule: You may double your pawns even when the front pawn lacks pawn support if: (1) it achieves a higher-priority dynamic goal (such as opening a file for your rooks or winning critical tempos), (2) you can quickly advance and trade off the front doubled pawn, or (3) the opponent's pieces have no feasible way to attack the doubled pawns."
        },
        {
          "guideline_id": "CH15-G1",
          "direction": "opponent_compulsion",
          "page_ref": "p. 292",
          "rule_logic": "When deciding whether to double your opponent's pawns to make them targets, check whether their front doubled pawn can be defended by an adjacent enemy pawn; if it can, it will form a sturdy chain rather than a weakness."
        },
        {
          "guideline_id": "CH15-G2",
          "direction": "opponent_compulsion_override",
          "page_ref": "p. 298",
          "rule_logic": "Override Rule: Even if the opponent's forward doubled pawn cannot be defended by another pawn, do not invest material or time to create it if your pieces have no short- or long-term avenues to attack it (e.g., when the opponent can plug the open file with a minor piece outpost)."
        }
      ],
      "explicit_board_conditions": {
        "frontal_pawn_isolation": "Front doubled pawn on (file f, rank r) has no friendly pawn on (f-1) or (f+1) at ranks <= r-1 capable of advancing to r-1 (e.g., prevented by an enemy pawn clamp like ...a5 stopping b3-b4).",
        "rear_rook_self_blockade": "Rear doubled pawn on (file f, rank < r) prevents friendly Rooks/Queen from defending the front pawn along file f from behind.",
        "attacker_access_vs_file_plug": "Whether the attacking side has open diagonals/files or knight maneuvers to target (f, r), OR whether the defending side can permanently plug file f with a protected minor piece (e.g., ...Ng4 and ...Bf6 in Jobava–Nakamura) or lock the flank (e.g., ...a4 and ...Rc4 in Shankland–Sasikiran).",
        "numeric_evaluation_threshold": "unknown",
        "search_horizon_ply": "unknown"
      },
      "canonical_game_anchors": [
        {
          "game": "Magnus Carlsen - Levon Aronian, St Louis 2017",
          "page_ref": "pp. 227–229",
          "move_context": "19.Bxc5! Bxc5 20.Qa4! Rb2 21.Rf1!",
          "outcome_type": "negative_vulnerable_doubled_pawn",
          "paraphrased_lesson": "After Aronian advanced ...d6-d5 earlier, his front doubled e5-pawn lost its d6-pawn support while the rear e6-pawn blocked his rooks from defending e5 from behind; Carlsen traded off Black's d7-knight defender and won the e5-pawn with Qa4 and Nxe5."
        },
        {
          "game": "Tatev Abrahamyan - Sergey Erenburg, Berkeley 2011 (contrasted with Kotronias - Kamsky, Moscow 2011)",
          "page_ref": "pp. 230–234",
          "move_context": "Abrahamyan 11.axb3? d5! (with Black pawn already on a5) vs. Kamsky 8...f5! 9.Bxb6 axb6",
          "outcome_type": "canonical_contrast_pawn_support",
          "paraphrased_lesson": "In Kotronias–Kamsky, 9...axb6 was harmless because the b6-pawn was defended by c7 and could advance to b5; in Abrahamyan–Erenburg, 11.axb3? was a serious error because Black's pawn on a5 prevented b3-b4, leaving b3 permanently deprived of pawn support."
        },
        {
          "game": "Sam Shankland - Dmitry Zilberstein, Berkeley 2011",
          "page_ref": "pp. 234–236",
          "move_context": "25.bxa5! Rc7? 26.Rab1! Be6 27.Rb4! ... 39.a6!",
          "outcome_type": "positive_self_doubling_override",
          "paraphrased_lesson": "Recapturing 25.bxa5! created doubled isolated a-pawns, but it was strong because it threatened Nb6, opened the b-file for 26.Rab1-b4 to win Black's weak a4-pawn first, and later allowed White to trade off the front a5-pawn via 39.a6!."
        },
        {
          "game": "Sam Shankland - Krishnan Sasikiran, Matanzas 2017",
          "page_ref": "pp. 239–240",
          "move_context": "23...Ned5! 24.Nxd5 cxd5! 25.Bd2 Ne4",
          "outcome_type": "positive_inaccessible_doubled_pawns",
          "paraphrased_lesson": "Sasikiran voluntarily doubled his d-pawns (d5 and d3) where neither could be defended by another pawn, recognizing that after ...Ne4, ...a4, and ...Rc4, no white piece could ever attack d3."
        },
        {
          "game": "Maxime Vachier-Lagrave - Zoran Stojcevski, Plovdiv 2010",
          "page_ref": "pp. 293–294",
          "move_context": "10.a4! a6 11.Nxb6! cxb6 12.Be2 ... 15.Be3 ... 16.Bxb6",
          "outcome_type": "positive_opponent_compulsion",
          "paraphrased_lesson": "Instead of taking on b6 immediately (when ...axb6 would leave b6 defended by c7), MVL first inserted 10.a4! a6 so that 11.Nxb6! forced 11...cxb6, leaving the b6-pawn without pawn support and winning it four moves later."
        },
        {
          "game": "Baadur Jobava - Hikaru Nakamura, Khanty-Mansiysk 2015",
          "page_ref": "pp. 298–300",
          "move_context": "11.g6? fxg6 12.Bg5 Be7 13.f4 Nf6! 14.Qb3 Qd7 15.Nf3 Ng4 16.Ke2 Bf6!",
          "outcome_type": "negative_opponent_compulsion",
          "paraphrased_lesson": "Jobava sacrificed a pawn with 11.g6? fxg6 to saddle Black with doubled g-pawns, violating Ch. 15 Guideline 2 because Black's ...Nf6-g4 and ...Bf6 plugged the g-file and guarded g6 permanently, leaving White a pawn down for nothing."
        }
      ]
    },
    "proposed_engineering_interpretation": {
      "comp_2_board_state_detection_logic": {
        "trigger_event": "Candidate move creates doubled pawns on `file(f)` (for self or opponent) or advances an adjacent supporting pawn away from the front doubled pawn.",
        "state_predicates": [
          "FRONT_DOUBLED_PAWN_SUPPORTED(f, r_front): Check if a friendly pawn on `f-1` or `f+1` currently guards `(f, r_front)` or can legally advance to guard it without being blocked by an enemy pawn clamp (e.g., `...a5` blocking `b3-b4`).",
          "FRONT_PAWN_LIQUIDATABLE(f, r_front): Check if the front doubled pawn can advance 1 square (`r_front + 1`) to force a pawn trade (e.g., `a5-a6` against `b7`).",
          "TARGET_ACCESSIBILITY(f, r_front): Count attacking paths of opponent's minor/heavy pieces to `(f, r_front)` vs. defending side's ability to plug `file(f)` or block diagonals leading to `(f, r_front)`."
        ],
        "thresholds_and_weights": "unknown (not specified in source)"
      },
      "comp_3_socratic_prompts": {
        "level_1_primary_check": "Look at the front pawn of that doubled pair: since the rear pawn blocks rooks from defending it from behind along the file, can an adjacent pawn step up to protect the front pawn, or is it artificially isolated?",
        "level_2_accessibility_probe": "Even though the front doubled pawn cannot be defended by another pawn, how will the attacking side actually reach it? Can the defender plug the file with an outpost knight or bishop so the pawn is completely untouchable?",
        "reciprocal_compulsion_prompt": "If you trade pieces right now to double your opponent's pawns, they can recapture toward the center and protect the front pawn with another pawn. Can you first provoke their adjacent pawn forward (like 10.a4! a6) so they are forced to recapture the other way and leave the front pawn undefended?"
      }
    }
  }
}
```