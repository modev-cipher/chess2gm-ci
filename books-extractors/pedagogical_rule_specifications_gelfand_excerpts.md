# Structured `PedagogicalRuleSpec` Extractions
**Source Corpus:**
1. *Positional Decision Making in Chess* (Boris Gelfand, with Jacob Aagaard, Quality Chess, 2015) — `[PDM]`
2. *Dynamic Decision Making in Chess* (Boris Gelfand, with Jacob Aagaard, Quality Chess, 2016) — `[DDM]`

---

## Epistemic & Methodological Audit

Before presenting the JSON objects, the following boundaries are established in compliance with strict source-verification constraints:

* **Unsupported Numerical Thresholds (`unknown` in source):** The user prompt references a `$100\%$` controlled positional win versus a `$15\%$` counter-attacking chance (and a `$1\%$` human discovery odds reference appears only once in `[PDM, p. 163]` regarding a complex computer line in *Gelfand–Grischuk*, and `$50\text{--}50$` practical conversion/draw odds appear in `[DDM, p. 67, 87]`). Gelfand never formulates a `$100\%$` vs. `$15\%$` numerical threshold. He explicitly contrasts computer centipawn evaluations (e.g., dropping from `$+5.00$` or `$+3.50$` down to `$+2.11$` in *Gelfand–Wang Yue* `[PDM, p. 127-128]`, or `$0.00$` fortress evaluations) with human certainty of conversion.
* **Component Labels (`unknown` in source):** Labels such as `Comp 2`, `Comp 3`, `Comp 4`, and `Comp 5` do not appear in the source texts and are marked as `"unknown"` under source-derived fields, while being preserved in the `user_architecture_mapping` and `proposed_engineering_interpretation` blocks.

---

## 1. The Zero-Counterplay Maxim (`Comp 2` & `Comp 4`)

```json
{
  "schema_version": "1.0.0",
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "GELFAND_RULE_001_ZERO_COUNTERPLAY_MAXIM",
  "rule_name": "The Zero-Counterplay Maxim & Unhurried Conversion ('Do Not Hurry')",
  "user_architecture_mapping": {
    "target_components": ["Comp 2", "Comp 4"],
    "source_support_for_component_labels": "unknown",
    "prompt_probability_thresholds": {
      "controlled_win_probability": "unknown (prompt specifies 100%, not present in source)",
      "opponent_counterattack_probability_cutoff": "unknown (prompt specifies 15%, not present in source)"
    }
  },
  "source_derived_specification": {
    "core_principle": "When holding a clear, long-term, or decisive advantage, the primary objective is the certainty of victory rather than the speed of execution. A player should systematically reject faster or higher-centipawn lines that require complex calculation or grant the opponent active counter-chances in favor of slower, controlled continuations that eliminate opponent activity and minimize the number of difficult future decisions.",
    "explicit_source_metrics_and_evaluations": {
      "move_count_sensitivity": "Irrelevant whether conversion takes 10 moves or 30 moves [PDM, p. 65, 89, 128, 205].",
      "engine_centipawn_tradeoff": "Explicitly documented in Gelfand-Wang Yue [PDM, p. 127-128]: Gelfand accepts a drop in engine evaluation from +5.00 (or +3.50) down to +2.11 because the lower-scoring line breaks down all defensive resistance and transitions into an endgame with zero opponent counterplay.",
      "informant_symbol_mapping": "Slight advantage (+/=) means one side is pressing; large advantage (+/-) means nothing conclusive is immediate, but the opponent is in a dire situation [PDM, p. 104]."
    },
    "preconditions_and_board_signals": [
      "The active player possesses a stable static advantage (e.g., extra material, superior pawn structure, permanent space advantage, or total piece domination).",
      "The opponent currently lacks active counterplay or open lines for heavy-piece infiltration.",
      "A candidate continuation exists that wins faster or wins additional material immediately, but either (a) requires deep, error-prone tactical calculation, (b) opens lines/diagonals for the opponent's dormant pieces, or (c) transitions into a high-variance endgame (such as a queen endgame with perpetual check risks)."
    ],
    "decision_rules": [
      {
        "rule_code": "ZCM_DR_01",
        "name": "Decision-Count Minimization over Move-Count Minimization",
        "condition": "Choosing between a direct tactical/forcing win requiring deep calculation and a slower positional clamp.",
        "action": "Select the slower positional clamp if it keeps all opponent pieces dominated and minimizes the number of difficult decisions required during conversion, because human calculation always carries a risk of miscalculation [PDM, p. 48, 65]."
      },
      {
        "rule_code": "ZCM_DR_02",
        "name": "Heavy-Piece Liquidation under Space Domination",
        "condition": "The player has squeezed the opponent into two or three ranks with a far-advanced pawn chain, and an open file exists.",
        "action": "Exchange rooks and especially queens while retaining minor pieces. Heavy pieces (particularly queens) can infiltrate behind an advanced pawn chain to generate counterplay or perpetual checks, whereas minor pieces cannot exploit the void behind the pawns and remain trapped in cramped quarters [PDM, p. 42, 99, 109, 116, 128]."
      },
      {
        "rule_code": "ZCM_DR_03",
        "name": "Pre-Break Maximal Piece Improvement ('Do Not Hurry')",
        "condition": "The opponent is passive and lacks any constructive plan to improve their defence.",
        "action": "Improve king position, piece placement, and secondary flank pawn structures to their absolute maximum before executing the decisive pawn break or material capture [PDM, p. 41, 54, 80, 105, 119, 126]."
      },
      {
        "rule_code": "ZCM_DR_04",
        "name": "Prophylactic Denial of Desperation Traps",
        "condition": "Transitioning into a winning endgame or converting a material/positional advantage.",
        "action": "Prioritize moves that prevent the opponent's pieces from escaping passivity or attacking a single pawn target, even at the cost of delaying pawn captures or promotions [PDM, p. 23, 43-44, 54, 236]."
      }
    ],
    "exceptions_and_anti_patterns": [
      {
        "exception_code": "ZCM_EX_01",
        "name": "Artificial Calculation Avoidance",
        "description": "A player must not play overly artificial moves solely to avoid calculation if doing so merely postpones the critical decision without guaranteeing that the future decision will be easier [PDM, p. 65-66]."
      },
      {
        "exception_code": "ZCM_EX_02",
        "name": "Over-Simplification into a Fortress orInsufficient Material",
        "description": "Before forcing simplifications into a pure minor-piece or pawn endgame to eliminate counterplay, the player must calculate concretely to verify that the resulting position is not a fortress or drawn due to insufficient winning potential [PDM, p. 22, 116, 120]."
      },
      {
        "exception_code": "ZCM_EX_03",
        "name": "Missing an Immediate Forced Win due to Routine Consolidation",
        "description": "In positions that are not yet 100% locked down, choosing a routine 'improving' or 'controlling' move instead of a concrete tactical knockout can allow the opponent back into the game (e.g., Gelfand-Bacrot [DDM, p. 91], where 19.f3? was chosen over the winning 19.Bxg7, or Gelfand-Leko [DDM, p. 85])."
      }
    ],
    "canonical_source_examples": [
      {
        "game": "Gelfand - Ivanchuk, Dagomys 2009 [PDM, p. 23]",
        "move_chosen": "26.Kf3!",
        "move_rejected": "26.a4?",
        "rationale": "In a winning knight endgame, 26.a4? allows 26...b5 27.Nc3 b4 28.axb4 axb4 29.Na2 Nc6 30.Kf3 b3! 31.Nc1 Nb4, where Black's knight reaches c4 and generates counterplay against the kingside pawns via ...Nd2-f1. Playing 26.Kf3! first prepares Ke4 to block the knight from reaching c4, securing a completely controlled win."
      },
      {
        "game": "Janowski - Rubinstein, Karlsbad 1907 [PDM, p. 65]",
        "move_chosen": "57...Rf3",
        "move_rejected": "57...g5! (engine recommendation)",
        "rationale": "While 57...g5! wins faster according to engines because White's counterplay against c7 is too slow against Black's h2 capture and pawn promotion, verifying this over the board requires concrete calculation and carries miscalculation risk. 57...Rf3 keeps everything under control and minimizes difficult future decisions."
      },
      {
        "game": "Gelfand - Wang Yue, Medias 2010 [PDM, p. 127-128]",
        "move_chosen": "48.Rh8!! and 52.Rh3 (leading to 56.Qxg8+)",
        "move_rejected": "Keeping queens on the board to maintain a +3.50/+5.00 engine evaluation",
        "rationale": "After winning a pawn, White forces a queen trade to eliminate all counter-chances and broaden the struggle to the queenside, even though the engine evaluation drops to +2.11."
      },
      {
        "game": "Gelfand - Malakhov, Sochi 2005 [PDM, p. 42-44]",
        "move_chosen": "32.Qxc8+ (and 41.Ne5, 46.Ng5)",
        "move_rejected": "32.Qa3!? (transposing to a winning queen endgame via 34.Ne5!)",
        "rationale": "Queen endings carry practical risks of perpetual check or stalemate traps. White instead enters a minor-piece endgame where Black's bishop on h8 is entombed, and plays 41.Ne5 and 46.Ng5 to prevent the bishop from ever breaking free to attack e3."
      },
      {
        "game": "Gelfand - Morozevich, Astana 2001 [PDM, p. 54]",
        "move_chosen": "18.Bf3!",
        "move_rejected": "18.Nxb7 Rxb7 19.Qxa6 Rb8 20.Qe2",
        "rationale": "Capturing on b7 immediately allows Black to alter the game's trajectory with the exchange sacrifice 20...Rxb6! 21.Bxb6 Qxb6, gaining practical compensation. 18.Bf3! improves White's position to the maximum while keeping Black's rook passive on b8."
      },
      {
        "game": "Gelfand - Damljanovic, Istanbul (ol) 2000 [PDM, p. 236]",
        "move_chosen": "40.Qe3!",
        "move_rejected": "40.f5?!",
        "rationale": "40.f5?! allows 40...e3! activating Black's rooks and queen on the e-file. 40.Qe3! blockades the e-pawn first, denying Black any counterplay before expanding with 42.g4!."
      }
    ]
  },
  "proposed_engineering_interpretation": {
    "note": "The following formalization is an engineering interpretation for a pedagogical or decision-making system and is not explicitly stated in Gelfand's text.",
    "utility_function_formulation": "When StaticEval(S) > WinThreshold, switch objective function from Max(Centipawns) to Min(OpponentCounterplayVariance). A candidate move M_slow with Eval = +2.10 and CounterplayRisk = 0.0 is ranked strictly above M_fast with Eval = +3.50 and CounterplayRisk > Cutoff.",
    "proxy_features_for_counterplay_risk": [
      "Opponent queen mobility and check availability in simplified structures.",
      "Number of opponent forcing moves (checks, captures, pawn breaks) generated in the 3-ply horizon.",
      "Presence of unexchanged opponent heavy pieces when the friendly pawn chain is advanced beyond the 4th/5th rank.",
      "Branching factor of required only-moves for the winning side."
    ]
  }
}
```

---

## 2. Dual-Purpose Moves & Rubinstein Half-Tempi (`Comp 3`)

```json
{
  "schema_version": "1.0.0",
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "GELFAND_RULE_002_DUAL_PURPOSE_AND_HALF_TEMPI",
  "rule_name": "Dual-Purpose Moves, Prophylactic Restriction & Rubinstein Half-Tempi",
  "user_architecture_mapping": {
    "target_components": ["Comp 3"],
    "source_support_for_component_labels": "unknown"
  },
  "source_derived_specification": {
    "core_principle": "High-level positional play relies on moves that fulfill multiple functions simultaneously: improving the activity, coordination, or structural stability of one's own pieces while prophylactically restricting or invalidating the opponent's active plans. In symmetrical or quasi-symmetrical positions, accumulating 'half-tempi' through dual-purpose moves and favorable move inclusions shifts the initiative decisively.",
    "explicit_source_concepts": {
      "rubinstein_half_tempi": "In symmetrical positions, the value of a tempo increases sharply. By making useful, multi-purpose moves at every turn, a player gains half a tempo here and there until the colours are effectively reversed with an extra move [DDM, p. 14-15].",
      "favorable_move_inclusion": "Comparing two reciprocal moves (e.g., 10.a3! vs 10...a5) by evaluating whether one side's move accomplished constructive restriction + preparation while the opponent's reply merely defended against a conditional threat and created a long-term structural target [PDM, p. 16-17].",
      "romanovsky_useful_move_inclusion": "Always include useful prophylactic or improving moves (such as h2-h4 to eliminate back-rank mate motifs) when the position allows it without losing momentum [DDM, p. 63]."
    },
    "preconditions_and_board_signals": [
      "The position is in a manoeuvring, symmetrical, or contested strategic phase where neither side has an immediate forced tactical win.",
      "The opponent has an identifiable next constructive idea (e.g., a liberating pawn break like ...b5, ...f5, or ...f4; a piece outpost jump like ...Nb4 or ...Ng4; or a piece-exchange plan to relieve cramping).",
      "A piece or pawn move is available that intercepts the opponent's plan while simultaneously advancing the player's own piece deployment or structural plan."
    ],
    "decision_rules": [
      {
        "rule_code": "DPM_DR_01",
        "name": "Constructive Prophylaxis + Own Plan Advancement",
        "condition": "An opponent threatens a liberating break or piece intrusion (e.g., ...Nb4, ...Ng4, ...b4, ...f4).",
        "action": "Execute a move that prevents the opponent's tactical/positional idea while simultaneously preparing a central/flank expansion or improving piece coordination [PDM, p. 16, 25, 117-118, 121, 180]."
      },
      {
        "rule_code": "DPM_DR_02",
        "name": "Net-Positive Reciprocal Move Inclusion",
        "condition": "Evaluating a preparatory flank pawn push (such as a2-a3 or Rb1) that provokes a symmetrical or defensive reply (such as ...a7-a5 or ...a7-a6).",
        "action": "Play the move if your pawn advance permanently secures a key square (e.g., b4) and prepares an expansion, whereas the opponent's reply weakens the base of their pawn chain (e.g., leaving b6/b7 exposed) or defends against a non-mandatory threat [PDM, p. 14, 16-17]."
      },
      {
        "rule_code": "DPM_DR_03",
        "name": "Multi-Axis Piece Placement (Defense + Counter-Attack)",
        "condition": "A piece must be assigned to defend a structural weakness or vacate a square.",
        "action": "Place the piece on a square where it simultaneously defends the weakness AND exerts pressure along an open file, diagonal, or central break square [PDM, p. 21, 35, 72, 76, 104-105, 201-203]."
      },
      {
        "rule_code": "DPM_DR_04",
        "name": "Botvinnik's Hidden-Option Move Ordering",
        "condition": "A strategic plan requires a sequence of several moves to execute.",
        "action": "Begin the sequence with the moves that keep your ultimate intentions hidden and your options flexible, thereby denying the opponent early counter-preparation [PDM, p. 103]."
      }
    ],
    "exceptions_and_anti_patterns": [
      {
        "exception_code": "DPM_EX_01",
        "name": "Dogmatic Prophylaxis Self-Weakening",
        "description": "Preventing an opponent's pawn break (such as ...b5) with a move like a2-a4? is an error if the opponent's break would only have weakened their own position, and your prophylactic move allows ...a5! fixing permanent weaknesses and outposts in your camp (e.g., Rubinstein-Schlechter 1918, 17.a4? a5! [PDM, p. 216], or 10.a4 a5! in Gelfand-Campora [PDM, p. 110])."
      },
      {
        "exception_code": "DPM_EX_02",
        "name": "Premature Committal Moves in Fluid Tension",
        "description": "Making a single-purpose move that releases central tension or commits a piece to a passive square before the opponent has declared their setup wastes half-tempi and surrenders flexibility [PDM, p. 37, 159]."
      }
    ],
    "canonical_source_examples": [
      {
        "game": "Gelfand - Ivanchuk, Dagomys 2009 [PDM, p. 16-17]",
        "move_chosen": "10.a3! (followed by 10...a5 11.e4)",
        "dual_functions": [
          "Function 1 (Prophylaxis): Deprives Black's knights and bishop of the b4-square.",
          "Function 2 (Active Plan): Threatens b2-b4 and e2-e4 to push Black's pieces back and gain space, provoking 10...a5 which leaves Black's b6-pawn permanently exposed."
        ]
      },
      {
        "game": "Gelfand - Ivanchuk, Dagomys 2009 (variation) [PDM, p. 21]",
        "move_chosen": "15...Rb8!",
        "dual_functions": [
          "Function 1 (Defense): Protects the weak b6-pawn.",
          "Function 2 (Counterplay): Creates immediate counter-pressure against White's b2-pawn if White exchanges on c5."
        ]
      },
      {
        "game": "Gelfand - Anand, Moscow (7) 2012 [PDM, p. 201-203, 270]",
        "move_chosen": "21.Qe1! (and 18...Rc7 / 19...Qa7 for Black)",
        "dual_functions": [
          "Function 1 (Prophylaxis): Prevents Black's ...Qb4 counterplay and protects the c3-knight on the dark squares.",
          "Function 2 (Active Plan): Frees the c-file for White's rooks and prepares the Na4-c5 invasion."
        ]
      },
      {
        "game": "Rubinstein - Duras, Karlsbad 1911 [PDM, p. 100, 104-105]",
        "move_chosen": "9.b3!? and 27.Bd1!",
        "dual_functions": [
          "9.b3!? Function 1 (Active): Develops the bishop to b2 rapidly to pressure the centre.",
          "9.b3!? Function 2 (Prophylaxis): Avoids placing a pawn on b4 where it would give Black a target for counterplay.",
          "27.Bd1! Function 1 (Active/Prophylaxis): Maintains surveillance on the weak a6-pawn while preparing Be2 to exchange Black's key defensive queen on b5.",
          "27.Bd1! Function 2 (Regrouping): Vacates c2/e3 lines so the knight can reroute to d2 to defend b3 without allowing Black time for ...Rab8."
        ]
      },
      {
        "game": "Gelfand - Campora, Cesme 2004 [PDM, p. 114, 117-118]",
        "move_chosen": "15.Kh1!?, 32.b4!, and 33.Bh3!",
        "dual_functions": [
          "15.Kh1!? (Waiting/Prophylaxis): Prepares f2-f3 while sidestepping any counterplay on the a7-g1 diagonal.",
          "32.b4! (Restriction/Target Fixing): Denies Black's knight its only active square (b4) while fixing the b5-pawn as a target for a future piece sacrifice.",
          "33.Bh3! (Improvement/Prophylaxis): Places the bishop on its ideal c8-h3 diagonal while preventing Black's liberating 33...f5! break."
        ]
      },
      {
        "game": "Rotlewi - Rubinstein, Lodz 1907 [DDM, p. 14-16]",
        "move_chosen": "10...Qe7!?, 12...b5, 15...Ne5!",
        "dual_functions": [
          "Function 1 (Development/Activity): Mobilizes Black's queen, bishop, and knight onto optimal attacking squares.",
          "Function 2 (Half-Tempo Accumulation): Exploits White's slow 10.Qe2/11.Bd3/14.Qe2 to reverse colours with an extra tempo in a symmetrical structure, seizing the central initiative first."
        ]
      }
    ]
  },
  "proposed_engineering_interpretation": {
    "note": "The following formalization is an engineering interpretation for a pedagogical or decision-making system and is not explicitly stated in Gelfand's text.",
    "multi_objective_scoring_model": "Score(Move m) = w_self * Delta_Own_Mobility_And_Plan(m) + w_opp * Delta_Opponent_Plan_Suppression(m) - w_concession * Structural_Weakness_Created(m). A move qualifies as a 'Dual-Purpose / Half-Tempo Move' when both Delta_Own_Mobility_And_Plan(m) > 0 and Delta_Opponent_Plan_Suppression(m) > 0, with Structural_Weakness_Created(m) == 0.",
    "reciprocal_inclusion_test": "To evaluate a prophylactic/preparatory pair (m_white, m_black), compare Eval(Position + m_white + m_black) against Eval(Position) specifically checking if m_black created a new backward/exposed pawn or surrendered square control."
  }
}
```

---

## 3. Static-to-Dynamic Inflection Triggers (`Comp 4` & `Comp 5`)

```json
{
  "schema_version": "1.0.0",
  "spec_type": "PedagogicalRuleSpec",
  "rule_id": "GELFAND_RULE_003_STATIC_TO_DYNAMIC_INFLECTION",
  "rule_name": "Static-to-Dynamic Inflection Triggers & Initiative Decay Prevention",
  "user_architecture_mapping": {
    "target_components": ["Comp 4", "Comp 5"],
    "source_support_for_component_labels": "unknown"
  },
  "source_derived_specification": {
    "core_principle": "Static advantages (pawn structure, space, bishop pair) are enduring, whereas dynamic advantages (lead in development, piece coordination, king attack, initiative) are time-dependent and unstable. A player must abandon slow, move-by-move positional manoeuvring and switch to immediate concrete calculation when specific board signals indicate either (a) own positional improvement has reached saturation, (b) a dynamic initiative or opponent coordination flaw is about to decay, or (c) when defending a cramped position, passive resistance is about to cross the threshold into terminal paralysis.",
    "explicit_source_concepts": {
      "steinitzs_maxim_of_initiative_decay": "Dynamic advantages are unstable; a lead in development or initiative will either grow or evaporate. If the player does not act energetically to convert it into checkmate or a static advantage before the opponent finishes development/consolidation, the advantage disappears [PDM, p. 210; DDM, p. 8, 44, 72, 76].",
      "positional_saturation_trigger": "Once all friendly pieces have been improved to their maximum optimal squares and no further quiet improvements exist, the waiting/manoeuvring phase is over and the player must calculate concrete forcing lines (breaks, sacrifices, or endgame transitions) [PDM, p. 38-39, 41, 86, 125-126, 211-213].",
      "defensive_boiling_frog_inflection": "A player defending a slightly worse or squeezed position must identify the exact moment to switch from passive waiting to active/dynamic counterplay (even at the cost of a pawn). Switching too early wastes time without targets; switching too late allows the opponent to complete their bind [PDM, p. 26, 39, 46-47, 77-78, 92, 101]."
    },
    "inflection_triggers": [
      {
        "trigger_id": "STD_TR_01",
        "trigger_name": "Positional Saturation & Opponent Consolidation Horizon",
        "actor_role": "Attacker / Pressing Side",
        "board_signals": [
          "All friendly pieces have reached their optimal squares ('dream positions') and the centre/king is stable [PDM, p. 38, 41, 86, 126].",
          "No further quiet moves can meaningfully improve friendly piece placement [PDM, p. 126].",
          "The opponent is threatening a consolidating move or defensive regrouping (e.g., exchanging rooks in Gelfand-Kasparov [PDM, p. 86], or ...Re4-e8-h8 in Rubinstein-Takacs [PDM, p. 47-48], or ...Bg7 forcing action in Gelfand-Wang Yue [PDM, p. 126])."
        ],
        "required_shift": "Abandon move-by-move positional improvement and switch to deep concrete calculation of pawn breaks, exchange sacrifices, or forced simplifications into winning endgames."
      },
      {
        "trigger_id": "STD_TR_02",
        "trigger_name": "Transient Lead in Development / Uncastled King / Provocation",
        "actor_role": "Holder of Dynamic Initiative",
        "board_signals": [
          "The opponent has made a provocative, time-consuming, or decentralizing move in the opening/early middlegame (e.g., 6...Ra7 in Gelfand-Morozevich [PDM, p. 50], or 14...b6? in Gelfand-Raisky [DDM, p. 26-27], or 12.Bd6?! leaving the king uncastled in Carlsen-Gelfand [DDM, p. 72-74]).",
          "The opponent is only 1-2 tempi away from completing development, castling, or coordinating their pieces (e.g., needing only ...e6/...Nbd7 or 0-0) [PDM, p. 50; DDM, p. 72, 76].",
          "The opponent's pieces are temporarily uncoordinated or pinned [PDM, p. 235; DDM, p. 65]."
        ],
        "required_shift": "Strike immediately with concrete, forcing moves (pawn thrusts, tactical sacrifices, or piece-trapping sequences) to convert the temporary dynamic lead into material or permanent structural damage before the opponent consolidates."
      },
      {
        "trigger_id": "STD_TR_03",
        "trigger_name": "Transformation of Advantage upon Opponent Counter-Activity",
        "actor_role": "Advantaged Side Facing Counterplay",
        "board_signals": [
          "The opponent generates active counter-pressure against a piece or file that threatens to neutralize the current advantage (e.g., 23...Ra4 harassing White's bishop in Gelfand-Tseitlin [PDM, p. 242-243], or White's heavy-piece build-up on the b-file in Kasparov-Petrosian [DDM, p. 43-44])."
        ],
        "required_shift": "Immediately calculate a concrete transformation of the advantage (e.g., giving up the material/positional asset to launch a direct tactical strike or king walk like 24.Bb3! Rxe4 25.Qxb7 or Petrosian's 35...Kc6!!)."
      },
      {
        "trigger_id": "STD_TR_04",
        "trigger_name": "Defensive Anti-Squeeze Counterplay Trigger",
        "actor_role": "Defender in Cramped / Inferior Position",
        "board_signals": [
          "The opponent is preparing the final phase of a bind (e.g., king march to d5 to free the rook in Canal-Rubinstein [PDM, p. 26], or tripling on the g-file / preparing f2-f4 in Gelfand-Van Wely [PDM, p. 76-80], or locking down a space advantage in Rubinstein-Duras [PDM, p. 101]).",
          "The opponent temporarily vacates a key defensive file or square during their regrouping (e.g., White moving the rook from b1 to g1 in Gelfand-Van Wely [PDM, p. 76])."
        ],
        "required_shift": "Abandon passive waiting and execute an immediate dynamic break or positional pawn sacrifice (e.g., 51.f5! in Canal-Rubinstein, 33...b5! in Gelfand-Van Wely, 15...Nd4! in Rubinstein-Duras, or 37...d5!! in Gelfand-Damljanovic) to alter the character of the game."
      }
    ],
    "exceptions_and_anti_patterns": [
      {
        "exception_code": "STD_EX_01",
        "name": "Premature Dynamic Lashing Out",
        "description": "Switching from passive defence to active counterplay before targets exist or when pieces are permanently inferior (e.g., Kasparov's 15...Bg4? in Gelfand-Kasparov [PDM, p. 84-85, 92]) merely wastes tempi and accelerates the positional squeeze."
      },
      {
        "exception_code": "STD_EX_02",
        "name": "Premature Pawn Break Before Piece Mobilization",
        "description": "Executing a committal pawn break (such as 37.h4!? in Rubinstein-Takacs [PDM, p. 47]) when there is no urgency and friendly pieces have not yet reached their optimal positions."
      }
    ],
    "canonical_source_examples": [
      {
        "game": "Gelfand - Wang Yue, Medias 2010 [PDM, p. 125-126]",
        "inflection_moment": "Moves 43-45 (43.Nb4 Bg7 44.Rxh7! Kxh7 45.Rh1+ Kg8)",
        "board_signals": "White had manoeuvred for 25+ moves, forcing ...e6 and ...a4 and tripling on the h-file. Once Black played 43...Bg7, no further quiet improvements were possible and White's king was safe on f1.",
        "action_taken": "Switched from move-by-move positional improvement to concrete calculation of the exchange sacrifice 44.Rxh7! and the subsequent 48.Rh8!! breakthrough."
      },
      {
        "game": "Gelfand - Malakhov, Sochi 2005 [PDM, p. 38-42]",
        "inflection_moment": "Move 16 (16.Ba2!), Move 25 (25.Rdd2!), and Move 30 (30.g5!)",
        "board_signals": "At move 16, all White pieces had reached their intended squares. At move 25, kingside expansion had reached its maximum. At move 30, Black's knight was forced to b8 and king to d7, while Black's bishop on f6 could not retreat to e7.",
        "action_taken": "Initiated concrete c-file exchanges at moves 16/19, doubled on the c-file at move 25, and calculated the forcing 30.g5! transition into a winning minor-piece endgame."
      },
      {
        "game": "Carlsen - Gelfand, Monaco (blindfold) 2011 [DDM, p. 72-76]",
        "inflection_moment": "Move 14 (14...Re4!!) and Move 21 (21...dxc6)",
        "board_signals": "White was only one move (castling) away from consolidating an extra pawn, but his king was stuck on f1 and pieces were uncoordinated.",
        "action_taken": "Black played the concrete tactical strike 14...Re4!! to exploit White's uncastled king and uncoordinated pieces, and later played energetically to convert the lead in development before White could consolidate."
      },
      {
        "game": "Kasparov - Petrosian, Tilburg 1981 [DDM, p. 42-44]",
        "inflection_moment": "Moves 30-35 (30...b5!, 32...Kb7!, 35...Kc6!!)",
        "board_signals": "White had long-term pressure on the open a- and b-files, but overextended by playing 33.Bb4 and 34.Bd6 without patience (missing 33.Qb1! / 34.Nb2!).",
        "action_taken": "Petrosian abandoned passive defence and stepped out with 35...Kc6!!, unpinning the b5-pawn and creating a decisive double attack on White's d6-bishop and c4-knight."
      },
      {
        "game": "Canal - Rubinstein, Karlsbad 1929 [PDM, p. 25-27]",
        "inflection_moment": "Move 48 (48...f4!?) for Black; Move 51 (51.f5!) and Move 59 (59.f5+!) missed by White",
        "board_signals": "White had defended passively for 48 moves, so Rubinstein altered the pawn structure with 48...f4!?. As Black's king marched toward d5 (58...Ke6) to free the d7-rook for the c-file, White's passive defence reached terminal danger.",
        "action_taken": "White was required to abandon passive defence for immediate active counterplay via 51.f5! or 59.f5+!; failing to do so (51.Rd3?!, 59.Rf3?) allowed 59...Rc7 and 60...Kd5! with a decisive bind."
      }
    ]
  },
  "proposed_engineering_interpretation": {
    "note": "The following formalization is an engineering interpretation for a pedagogical or decision-making system and is not explicitly stated in Gelfand's text.",
    "state_machine_transition_conditions": {
      "trigger_1_saturation": "IF (Delta_Quiet_Mobility_Max == 0) AND (King_Safety_Self == Secure) THEN Transition(Mode: STATIC_IMPROVEMENT -> Mode: CONCRETE_CALCULATION).",
      "trigger_2_initiative_decay": "IF (Development_Lead_Self > 0) AND (Opponent_Moves_To_Consolidate <= 2) THEN Enforce(Candidate_Filter: FORCING_MOVES_ONLY).",
      "trigger_3_defensive_bailout": "IF (Eval_Trend_Last_5_Moves < 0) AND (Opponent_Bind_Completion_Horizon <= 2) AND (Exists(Pawn_Break_Or_Sacrifice_Opening_Lines)) THEN Boost_Priority(Dynamic_Counterplay_Candidates)."
    }
  }
}
```