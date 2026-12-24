# Analysis & Structured `PedagogicalRuleSpec` Extraction: Mikhail Shereshevsky's *Endgame Strategy* (2022 Edition)

---

## Part 1: Source-Grounded Analytical Overview & Epistemic Audit

### 1.1 Architectural Framework of the Source Text
In the 2022 revised and expanded edition of *Endgame Strategy*, Mikhail Shereshevsky organizes complex practical endgame play around four foundational principles (p. 16, 106):
1. **Centralization of the King** (Chapter 1)
2. **The Principle of Two Weaknesses** (Chapter 2)
3. **Thinking in Schemes** (Chapter 3) — defined as planning in short constituent setups and piece regroupings, verified by concrete calculation (Chapters 4–5).
4. **The Principle of "Do Not Hurry"** (Chapter 12) — closely integrated with **The Problem of Exchanges** (Chapter 14) and **Squeezing Blood from a Stone** (Chapter 15).

A defining feature of this 2022 edition is its focus on **modern tournament conditions** (single-session games without adjournments, rapid/increment time controls, and accumulated fatigue in the 5th–6th hour of play, particularly around moves $33\text{--}38$ just before the move-$40$ time control). Consequently, Shereshevsky frames strategic principles not as rigid dogmas, but as practical decision-making tools designed to **minimize the number of difficult decisions** for the advantaged side while forcing the defender to **choose between greater and lesser troubles** under time pressure.

---

### 1.2 Epistemic & Source-Support Audit
Before extracting the `PedagogicalRuleSpec` JSON objects, every requested sub-topic is audited against the provided 679-page PDF to ensure zero hallucination or cross-contamination from external texts (such as Shereshevsky & Slutsky's *Mastering the Endgame / Endgame Contours* or older editions containing removed third-party quotes):

| Requested Concept | Component | Support Status in Provided PDF | Source Location & Audit Findings |
| :--- | :--- | :--- | :--- |
| **Premature Pawn Breaks & Forcing Trades Losing Advantage** | `Comp 2`, `Comp 3` | **Explicitly Supported** | Ch. 2 (Game 30, p. 82), Ch. 3 (Game 51, p. 143; Game 73, p. 211–212), Ch. 4 (Game 87, p. 248; Game 88, p. 250), Ch. 12 (Game 155, p. 405; Game 161, p. 425), Ch. 15 (p. 596, 626, 653). |
| **Principle of "Do Not Hurry" (Manoeuvring, Masking, Restricting Counterplay)** | `Comp 2`, `Comp 3` | **Explicitly Supported** | Ch. 2 (Game 26, p. 73), Ch. 11 (Game 151, p. 392), Ch. 12 (pp. 404–441), Ch. 13 (Game 174, p. 468–470; Game 176, p. 479–482), Ch. 15 (pp. 596–662). |
| **Principle of Two Weaknesses (Fixing First Weakness, Manoeuvring Axis, Second Front)** | `Comp 2`, `Comp 3` | **Explicitly Supported** | Ch. 2 (pp. 65–100), Ch. 3 (Game 51, p. 142–143; Game 56, p. 161–166), Ch. 11 (Game 151, p. 392), Ch. 12 (Game 163, p. 431–433), Ch. 13 (Game 174, p. 466), Ch. 14 (Game 186, p. 520). |
| **King (Rather than a Knight) to Blockade Isolated Pawns** | `Comp 3`, `Comp 4` | **Unsupported (`unknown`) in Provided Edition** | **Critical Audit Finding:** The provided 2022 edition does **not** contain a rule prescribing the King *rather than a Knight* to blockade isolated pawns. Instead, the text explicitly shows: (1) Knights occupying ideal blockading outposts in front of isolated/fixed pawns (Game 3, p. 23; Game 4, p. 27; Game 7, p. 32; Game 73, p. 214; Game 74, p. 215); (2) Larsen's maxim that an isolated pawn should be *attacked and won* rather than merely blocked (Game 194, p. 534); (3) Kings blockading passed pawns in Rook/Pawn/Bishop endings (Game 1, p. 20; Game 70, p. 202; Game 168, p. 447; Game 214, p. 583); and (4) Shereshevsky's explicit skepticism toward a general rule that the King belongs in front of enemy passed pawns when rooks and opposite-coloured bishops are present (Game 225, p. 644). |
| **Using Pawn Hooks, Levers, and Flank "Hugs"** | `Comp 3`, `Comp 4` | **Explicitly Supported** | Ch. 2 (Games 24, 25, 27, 30, 31, 33), Ch. 3 (Game 51, p. 139–149; Game 76, p. 223; Game 78, p. 229), Ch. 11 ("Hugs" with rook pawns, p. 385, 388, 392, 395), Ch. 14 (Game 186, "hooked" with `a5`, p. 519), Ch. 15 (Game 223, p. 628; Game 224, p. 635–638). |
| **Opening-to-Endgame Structural Mapping & Middlegame Exchange Evaluation by Pawn Contour** | `Comp 3`, `Comp 4` | **Explicitly Supported** | Ch. 2 (Game 31 French Exchange, p. 87), Ch. 3 (Game 73 Hedgehog, p. 209–211; Game 76 Lasker QGD + author's note on *Mastering the Endgame*, p. 222–225), Ch. 6 (`1.d4 d6 2.c4 e5` excursion, Games 103 & 104, p. 288–298), Ch. 12 (Game 163, p. 430–433), Ch. 14 (Games 186–192, 194, 196, 197, 210, 212, 215, pp. 515–591), Ch. 15 (Games 222 & 223, pp. 618–634). |
| **Quantitative Thresholds, Centipawn Cutoffs, & Search Algorithms** | All | **Unsupported (`unknown`)** | The source text is qualitative and pedagogical. While occasional engine evaluations are cited descriptively (e.g., $+0.20$, $+0.50$, $+2.00$, $+3.08$), no formal mathematical thresholds or algorithmic heuristics are defined by the author. |

---

## Part 2: Structured `PedagogicalRuleSpec` JSON Objects — `Comp 2` & `Comp 3`
### The Principle of "Do Not Hurry" & The Principle of Two Weaknesses

```json
[
  {
    "rule_id": "RULE-DNH-001",
    "component_tags": ["Comp 2", "Comp 3"],
    "title": "The Principle of 'Do Not Hurry': Patient Strengthening, Tacking, and Psychological Masking",
    "source_support_status": "explicitly_supported",
    "source_citations": [
      "Chapter 2, Game 26 (Benko-Parma, p. 73)",
      "Chapter 11, Game 151 (Tarrasch-Rubinstein, p. 392)",
      "Chapter 12, Introduction & Games 155-165 (pp. 404-441)",
      "Chapter 13, Game 174 (Goldin-Korzubov, pp. 466-470) & Game 176 (Karpov-Seirawan, pp. 479-482)",
      "Chapter 15, Introduction & Games 219-227 (pp. 596-657)"
    ],
    "source_derived_specification": {
      "positional_preconditions": [
        "The active side holds a small but persistent positional or static advantage (e.g., superior pawn structure, space advantage, bishop vs. knight in an open position, knight vs. bad bishop in a blocked position, or an outside/extra pawn).",
        "The defending side is deprived of active counterplay and cannot constructively improve their piece arrangement without making a structural concession."
      ],
      "prohibited_premature_actions": [
        "Executing an immediate pawn breakthrough before all friendly pieces and flank pawns have reached their optimal supporting squares (e.g., Réti-Romanovsky, Game 155, p. 405: advancing on the kingside before improving the queenside pawn with 31.a4!; Andersson-Sokolov, Game 73, p. 211: playing 28.f5?! before fixing the kingside with h4-h5).",
        "Prematurely cashing in or simplifying into a defined, theoretically drawn endgame (e.g., a pawn-up rook or opposite-coloured bishop ending where the defender has a clear drawing mechanism) when the opponent can instead be kept in an undefined position with multiple practical choices (Ch. 15, p. 596, 653).",
        "Executing a thematic bishop or piece transfer before the opponent's pieces have committed to a square where the transfer is maximally disruptive (e.g., Tarrasch-Rubinstein, Game 151, p. 392: delaying ...Bd4 until White's knight commits to g4 via 28...Re7!)."
      ],
      "prescribed_strategic_sequence": [
        "Step 1 (Micro-Strengthening): Improve the position of every piece and make prophylactic flank pawn advances (e.g., 31.a4! in Réti-Romanovsky; 42.b4! and 43.b5! in Benko-Parma) so that no tactical counter-resource exists when the position later opens.",
        "Step 2 (Tacking & Provoking Concessions): Execute non-committal rook checks or waiting moves (e.g., 47.Rh6+! and 51.Rh2! in Flohr-Bondarevsky, Game 156, pp. 407-408) that force the defender to slightly degrade piece coordination or block their own files.",
        "Step 3 (Masking the Plan & Lulling Vigilance): Manoeuvre pieces back and forth or feign preparation for a secondary break (e.g., Carlsen feigning e5-e6 in Carlsen-Karjakin, Game 161, pp. 424-426; Vaganian repeating discovered-check motifs in Vaganian-Shereshevsky, Game 159, pp. 418-419; Korzubov tacking with the queen in Goldin-Korzubov, Game 174, pp. 468-469) to create an illusion of safety and exhaust the defender.",
        "Step 4 (Maintaining Decision Pressure): Preserve positional tension so the defender must repeatedly choose between active/risky counterplay and passive waiting, especially approaching the time control (moves 33-38, Ch. 15, p. 596, 623).",
        "Step 5 (Abrupt Transition to Concrete Action): Once the defender loses vigilance, misplaces a piece, or enters time trouble, immediately abandon waiting tactics and execute the prepared pawn break or king invasion (e.g., 67.g4! hxg4 68.h5! in Carlsen-Karjakin; 41...g4!? in Saidy-Fischer; 44.b4! in Kramnik-Shirov, p. 626)."
      ],
      "exceptions_and_override_conditions": [
        "Active Counterplay Exception: Never apply 'Do Not Hurry' when the opponent possesses a concrete tactical counter-strike or freeing break (e.g., Shereshevsky-Veremeichik, Game 163, p. 433: repeating with 37.Rd4? allowed the tactical break 37...Bb5!; Capablanca-Ragozin, Game 164, p. 435: 45.Kd4? allowed 45...Bb5!).",
        "Temporary Weakness / Consolidation Exception: Do not make general strengthening moves ('by hand') if the opponent needs only one tempo to consolidate their defensive setup (e.g., Svidler-Mamedyarov, Game 162, p. 428: playing 27.Kg2? instead of the paralyzing 27.Bc7!! allowed 27...f6! and ...Bf7; Lasker-Capablanca, Game 165, p. 436: Capablanca had to 'hurry very hard' on moves 35-45 to attack White's b3 and d4 pawns before White's king could centralize, only switching to 'Do Not Hurry' after winning the b3 pawn)."
      ],
      "quantitative_thresholds_and_algorithms": {
        "evaluation_advantage_band": "unknown",
        "optimal_tacking_move_count": "unknown",
        "time_control_critical_window": "Moves 33-38 (explicitly noted on pp. 596, 623, 650 as the pre-time-control danger zone for defenders)"
      }
    },
    "proposed_engineering_interpretation": {
      "state_detector": "Classify position as DNH_ELIGIBLE when static_eval_advantage > +0.50 AND opponent_counterplay_mobility_score == LOW AND fifty_move_counter < 30.",
      "action_filter": "Penalize irreversible pawn breaks or piece-simplifying trades that reduce the opponent's legal defensive branching factor unless concrete calculation verifies a forced transition to a tablebase/clearly won endgame.",
      "move_selection_policy": "Prioritize reversible piece-improvement moves, king centralization, and prophylactic flank pawn advances that maintain multi-front tension while maximizing the opponent's decision entropy (number of non-trivial candidate replies with narrow evaluation margins)."
    }
  },
  {
    "rule_id": "RULE-2WK-001",
    "component_tags": ["Comp 2", "Comp 3"],
    "title": "The Principle of Two Weaknesses: Fixing the First Target, Securing the Manoeuvring Axis, and Opening a Second Front",
    "source_support_status": "explicitly_supported",
    "source_citations": [
      "Chapter 2, Introductory Pawn Endings & Games 23-34 (pp. 65-100)",
      "Chapter 3, Game 51 (Andersson-Hübner, pp. 138-153) & Game 56 (Pavlenko-Bagirov, pp. 160-167)",
      "Chapter 11, Game 151 (Tarrasch-Rubinstein, p. 392)",
      "Chapter 12, Game 163 (Shereshevsky-Veremeichik, pp. 431-433)",
      "Chapter 14, Game 186 (Gulko-Seirawan, p. 520)"
    ],
    "source_derived_specification": {
      "positional_preconditions": [
        "The attacker possesses a first weakness in the opponent's camp. Source definition of 'weakness' (p. 67): any positional disadvantage requiring defensive attention, including an isolated/backward pawn, an attacker's outside passed pawn (which acts as a weakness for the defender by tying down forces), an open file controlled by the attacker's heavy piece, a passive/bad minor piece, a cut-off king, or a weak central/flank square.",
        "The defender can adequately guard the single existing weakness because their pieces have sufficient time and space to hold one sector."
      ],
      "prohibited_premature_actions": [
        "Advancing or liquidating the first advantage (such as an outside passed pawn) prematurely before creating a second weakness on the opposite flank, which either exposes the attacker's king to counterplay/perpetual check (Alekhine-Sämisch, Game 24, p. 67-68) or allows the defender's centralized king to eliminate the passed pawn for free (Alekhine-Vidmar, Game 30, p. 82: hasty 35.f4?! before 35.Ra2!).",
        "Prematurely trading pawns on the second flank in a way that eliminates the attacker's own winning material or frees the defender's cramped pieces (e.g., Benko-Parma, Game 26, p. 72: formulaic 37.g5?! hxg5 38.hxg5 Ke7 allowing ...fxg5 and ...Ke6 instead of 37.h5! securing the e5 manoeuvring axis; Carlsen-Vachier-Lagrave, Game 88, p. 250: avoiding pawn breaks because every pawn exchange favours the cramped defender)."
      ],
      "prescribed_strategic_sequence": [
        "Step 1 (Fix and Tie Down the First Weakness): Prevent the defender from liquidating the first weakness (e.g., Fischer-Reshevsky, Game 27, p. 74: playing 22.g5! immediately to prevent 21...h5! and fix h7 as the first real weakness) and post a piece at a 'jumping-off point' (e.g., Faibisovich-Westerinen, Game 28, p. 77: 44.Rd5 and 45.Rg5 tying Black to g6) to bind the defender's pieces.",
        "Step 2 (Establish the Manoeuvring Axis & Lines of Communication): Centralize the king and secure a central 'manoeuvring axis' square (Nimzowitsch, p. 66: d4 in the introductory pawn ending; e5 in Benko-Parma, p. 72) and unobstructed horizontal/vertical 'lines of communication' (Petrosian/Nimzowitsch, p. 75: open 3rd/4th rank in Fischer-Reshevsky; Gulko, p. 520: open file + lateral access) so the attacker's pieces can switch flanks faster than the defender's.",
        "Step 3 (Seize Space & Create a Second Weakness on the Opposite Flank): Advance pawns on the second wing (e.g., g4 and h4-h5 in Alekhine-Sämisch, p. 68, and Alekhine-Vidmar, p. 82-84; 25.b4! in Fischer-Reshevsky, p. 74; provoking ...c5 in Kovalev-Azos, p. 69) to create a second structural target or restrict the defender's king into a cramped zone (Goldin-Korzubov, p. 466: ...f5-f4 locking White's kingside before advancing on the queenside).",
        "Step 4 (Alternating Combined Attack / Deflection Sacrifice): Alternately threaten both weaknesses along superior interior lines until the defender's forces are overloaded by the speed of regrouping (Fischer-Reshevsky, pp. 75-76; Faibisovich-Westerinen, pp. 77-79), or sacrifice/abandon the first weakness (the outside passed pawn) to invade and annihilate the second flank with the king (Introductory diagram, p. 65; Kovalev-Azos, pp. 69-70; Andersson-Hübner, pp. 141-143)."
      ],
      "exceptions_and_override_conditions": [
        "Blocked Manoeuvring Axis Exception: If the central squares are mutually blocked by fixed pawns (e.g., adding c4 vs. c5 in the second diagram on p. 65) such that the attacker's king has no manoeuvring axis to cross from one flank to the other, the two-weakness deflection plan fails and the position is drawn.",
        "Proximity of Weaknesses Exception: When two pawn weaknesses are located close to each other on the same flank or sector (e.g., e7, f5, and h5 in Shereshevsky-Veremeichik, p. 431; or b3 and d4 in Lasker-Capablanca, p. 436), the defender can guard both simultaneously unless the attacker either opens a new front on the opposite wing or exploits a severe tempo/king-distance deficit before the defender's king arrives."
      ],
      "quantitative_thresholds_and_algorithms": {
        "minimum_file_distance_between_weaknesses": "unknown (qualitatively described as 'different flanks' or 'opposite sides of the board', whereas adjacent/nearby weaknesses like b3/d4 or e7/f5/h5 are explicitly noted as too close to exploit without a second flank front or piece-activity disparity)",
        "regrouping_speed_differential_metric": "unknown"
      }
    },
    "proposed_engineering_interpretation": {
      "weakness_graph_model": "Identify distinct defensive obligations W_1 and W_2 separated by >= 3 files. Compute Defender_Tie_Down(W_1) as the number of defender units whose mobility is restricted to guarding W_1.",
      "communication_line_score": "Evaluate the shortest path (in plies) for the attacker's heavy/minor pieces and king to transfer attacks between W_1 and W_2 (via open ranks/files or central axis squares like d4/e5) minus the defender's transfer path.",
      "execution_trigger": "If Defender_Tie_Down(W_1) >= 1 and W_2 does not yet exist, generate candidate pawn advances on the opposite flank that force pawn contact or fix defender pawns on vulnerable squares."
    }
  }
]
```

---

## Part 3: Structured `PedagogicalRuleSpec` JSON Objects — `Comp 3` & `Comp 4`
### King as Blockader, Pawn Hooks, & Opening-to-Endgame Structural Mapping

```json
[
  {
    "rule_id": "RULE-BLK-001",
    "component_tags": ["Comp 3", "Comp 4"],
    "title": "Blockading Isolated and Passed Pawns: King, Knight, and Rook Roles (with Source Audit)",
    "source_support_status": "partially_supported",
    "source_citations": [
      "Chapter 1, Game 1 (Karjakin-Wang Yue, p. 20), Game 3 (Roizman-Mikhalevsky, p. 23), Game 4 (Kotkov-Dvoretsky, pp. 26-27), Game 7 (Kasparov-Karpov, pp. 31-32)",
      "Chapter 3, Overview (p. 110), Game 67 (Eljanov-Polgar, p. 194), Game 68 (Caruana-Carlsen, p. 196), Game 69 (Platov Study, pp. 198-200), Game 70 (Maryasin-Korzubov, p. 202), Game 73 (Andersson-Sokolov, p. 214), Game 74 (Andersson-Browne, p. 215)",
      "Chapter 12, Game 157 (Saidy-Fischer, p. 410) & Game 165 (Lasker-Capablanca, pp. 436-439)",
      "Chapter 13, Game 168 (Socko-Murdzia, p. 447)",
      "Chapter 14, Game 194 (Zhu Chen-Kortchnoi, pp. 533-534) & Game 214 (Andersson-Arakhamia, p. 583)",
      "Chapter 15, Game 225 (Carlsen-Matlakov, p. 644)"
    ],
    "source_derived_specification": {
      "audit_note_on_king_vs_knight_isolated_pawn_rule": {
        "king_rather_than_knight_to_blockade_isolated_pawns": "unknown (NOT supported in the provided 2022 edition text)",
        "what_the_source_explicitly_states_instead": [
          "1. Knight as Ideal Blockader/Outpost: In the provided text, the Knight—often paired with a centralized King—is repeatedly designated as the ideal blockader in front of isolated or passed pawns (e.g., Kotkov-Dvoretsky, p. 27: 62...Nd6 in front of d5/e6 is called 'The ideal square for the knight'; Kasparov-Karpov, p. 32: Nd7 + Ke6 in front of d6 are 'ideal defensive positions'; Andersson-Sokolov, p. 214, and Andersson-Browne, p. 215: dominating Nd5 in front of backward/isolated d6).",
          "2. Attacking vs. Blocking Isolated Pawns: In Zhu Chen-Kortchnoi (Game 194, p. 534), Shereshevsky endorses Bent Larsen's principle that 'an isolated pawn should not be blocked, but should be attacked and won,' showing Black withdrawing pieces from the blockading square c4 (23...Nc6, 25...Nd6) to attack White's isolated pawns directly.",
          "3. Rejection of Dogmatic King-in-Front-of-Pawns Rule in Multi-Piece Endings: In Carlsen-Matlakov (Game 225, p. 644), Shereshevsky explicitly rejects Ian Rogers' claim that 'the endgame principle that the king's place is in front of the pawns is operative' in rook + opposite-coloured bishop endings, stating: 'To be honest, I have not heard of such an endgame principle indicating that the king's place is in front of the opponent's passed pawns with opposite-coloured bishops and rooks. In some cases, this is possible and correct, in others the king may come under a mating attack.'"
        ]
      },
      "positional_preconditions": [
        "Case A (King Blockade in Pure Rook or Simplified Endings): Mating threats are absent (rooks or minor pieces are reduced), and the opponent possesses a passed or isolated pawn (e.g., e5 in Karjakin-Wang Yue, p. 20; a-pawn in Maryasin-Korzubov, p. 202; e5/f4 in Socko-Murdzia, p. 447; c5 in Andersson-Arakhamia, p. 583).",
        "Case B (Sharp Rook Endings with Mutual Passed Pawns on Opposite Flanks): Both sides have advancing passed pawns on different wings (Ch. 3, pp. 110, 169, 171, 177, 183, 193).",
        "Case C (Mutually Isolated Central Pawns in Bishop vs. Knight Endings): Pawns such as d4 and d5 are mutually isolated and fixed (Saidy-Fischer, Game 157, p. 410)."
      ],
      "prohibited_premature_actions": [
        "In Case B (Sharp Rook Endings with mutual flank passers): Using the King to chase or blockade the opponent's passed pawns while using the Rook to push one's own pawns (e.g., Geller-Smyslov, Game 63, pp. 182-183; Nesterov-Muradli, Game 66, pp. 192-193).",
        "In Rook Endings against a dangerous passed pawn: Allowing the enemy passed pawn (unsupported by its king) to advance to the 7th/2nd rank before stopping it with the rook, which minimizes the stronger rook's manoeuvring room (Eljanov-Polgar, Game 67, p. 194: 54.b6? allowing ...h3-h2).",
        "Centralizing the King into a blockading square when two pairs of rooks or active major/minor pieces create mating threats against the king (Tarrasch chapter note, p. 388; Carlsen-Matlakov, p. 644)."
      ],
      "prescribed_strategic_sequence": [
        "Rule A (King Blockade when Safe): When mating danger is absent in simplified rook or minor-piece endings, bring the King to the square directly in front of the opponent's passed/isolated pawn (e.g., 36...Kf5! in Karjakin-Wang Yue; 41...f5!! and ...Kf7-e6 in Kasparov-Karpov; 61.Ke3! in Socko-Murdzia) to halt the pawn and free the friendly rook for active operations.",
        "Rule B (Role Division in Sharp Rook Endings): When passed pawns advance on opposite flanks, the King must advance with and support its own passed pawns, while the Rook must fight against and stop the enemy's passed pawns (pp. 110, 169, 171, 177, 183, 193).",
        "Rule C (Early Rook Blockade Distance): Stop the opponent's dangerous passed pawn with the Rook at least two squares before promotion—i.e., at least on the 6th (3rd) rank, or 5th (4th) rank if possible (p. 110; Eljanov-Polgar, p. 194; Platov Study, p. 200: 6.Rb3!).",
        "Rule D (Exploiting Mutually Isolated Pawns): In Knight vs. Bishop endings with mutually isolated central pawns (e.g., d4 vs. d5 in Saidy-Fischer, p. 410), preserve those pawns because they form an insurmountable barrier for the enemy bishop without restricting the knight."
      ],
      "exceptions_and_override_conditions": [
        "Tactical King-Walk Away from Passed Pawn: In concrete rook endings, the defending king may have to step away from the centre/passed pawn (e.g., Timoschenko-Shereshevsky, Game 16, p. 53: 1...Kc5! instead of 1...Ke5?) so as not to obstruct the friendly rook's lateral attack or walk into a tactical crosscheck.",
        "Overcrowding the Blockade Square: If multiple friendly pieces compete for the same blockading outpost (e.g., c4 in Zhu Chen-Kortchnoi, p. 533), withdraw pieces from the blockading square and regroup to attack the isolated pawn directly."
      ],
      "quantitative_thresholds_and_algorithms": {
        "minimum_rook_stopping_rank": "6th rank for White passers / 3rd rank for Black passers (at least 2 squares before promotion, explicitly specified on pp. 110, 194, 200)",
        "king_vs_knight_blockade_preference_score": "unknown"
      }
    },
    "proposed_engineering_interpretation": {
      "blockader_assignment_logic": "1. If piece_count_major_minor >= 3 and king_safety_exposure > threshold, assign Knight (or Bishop/Rook) to blockade isolated/passed pawn; keep King sheltered until rooks are traded. 2. If in simplified endgame (<= 1 rook each) and mutual_flank_passers == FALSE, route King to the square directly in front of the opponent's isolated/passed pawn. 3. If mutual_flank_passers == TRUE in a rook ending, bind King to friendly passed pawns and assign Rook to halt enemy passed pawns at distance >= 2 squares from promotion."
    }
  },
  {
    "rule_id": "RULE-HKS-001",
    "component_tags": ["Comp 3", "Comp 4"],
    "title": "Pawn Hooks, Levers, and 'Hugs': Flank Contact, Rook-Pawn Embraces, and Tension Maintenance",
    "source_support_status": "explicitly_supported",
    "source_citations": [
      "Foreword by Tomashevsky (p. 11)",
      "Chapter 2, Game 24 (Alekhine-Sämisch, p. 68), Game 27 (Fischer-Reshevsky, p. 74), Game 29 (Averbakh-Kortchnoi, pp. 80-81), Game 30 (Alekhine-Vidmar, pp. 82-84), Game 31 (Gurevich-Short, pp. 87-89), Game 33 (Shereshevsky-Malaniuk, pp. 96-98)",
      "Chapter 3, Game 51 (Andersson-Hübner, pp. 139-149), Game 55 (Tukmakov-Shereshevsky, p. 159), Game 56 (Pavlenko-Bagirov, pp. 161-166), Game 76 (Matlakov-Howell, p. 223), Game 77 (Giri-Harikrishna, pp. 226-227), Game 78 (Tomashevsky-Sjugirov, p. 229)",
      "Chapter 11, Introduction & Games 149-153 (pp. 385-401)",
      "Chapter 14, Game 186 (Gulko-Seirawan, pp. 519-520) & Game 214 (Andersson-Arakhamia, pp. 584-585)",
      "Chapter 15, Game 223 (Carlsen-Anand, pp. 628-630) & Game 224 (Carlsen-Nakamura, pp. 635-638)"
    ],
    "source_derived_specification": {
      "positional_preconditions": [
        "Condition A ('Hugs' / Two-Bishop Flank Embrace): The attacker has the advantage of the two bishops (or a space/activity advantage against knights) and needs to squeeze the defender's position without creating central knight outposts (Ch. 11, p. 385).",
        "Condition B (Flank Hooking / Undermining): The defender has an advanced or fixed pawn on a flank (e.g., b6, a6, g6, h6) or a central pawn chain (e.g., d5-e4) that can be contacted by a friendly pawn lever.",
        "Condition C (Prophylactic Flank Squeeze): An impending rook or minor-piece endgame where kingside space determines whether the defender can generate counterplay (e.g., Averbakh-Kortchnoi, p. 80; Gurevich-Short, p. 88; Tukmakov-Shereshevsky, p. 159; Pavlenko-Bagirov, p. 161)."
      ],
      "prohibited_premature_actions": [
        "Advancing non-rook pawns on the flanks against knights when doing so unnecessarily weakens two squares at once, giving the enemy knight an outpost (Ch. 11, p. 385).",
        "Prematurely resolving pawn tension after creating a hook (e.g., Andersson-Hübner, Game 51, p. 143: pushing 53.h5? prematurely against g5/h6, which fixes h6 too early and allows Black to defend passively, instead of maintaining the pawn on h4 so Black must defend against both h4xg5 and h4-h5).",
        "Moving the king to the centre or queenside 'by hand' before monitoring and preventing the opponent's flank pawn squeeze (...g5/...h5-h4 or g4/h4-h5) on the opposite wing (Averbakh-Kortchnoi, p. 80: 33.Kf1?! instead of 33.h4!; Gurevich-Short, p. 88: 26.Ke2?! instead of 26.Kf2/Kh2 to meet 26...h5 with 27.g4!)."
      ],
      "prescribed_strategic_sequence": [
        "Mechanism 1 ('Hugs' with Extreme Rook Pawns): Advance the extreme rook pawns (a-pawn and h-pawn) from both sides to 'embrace' the opponent's position (p. 385; Carlsen-Grischuk, Game 152, p. 395: a4-a5 and 26.h4!-h5; Carlsen-Anand, Game 223, p. 628: 23.a4!-a5 and 25.h4-h5). Because a rook pawn controls only one adjacent file, advancing it weakens only one square rather than two, while fixing enemy targets (e.g., a6) and conquering key squares (e.g., g6 for a bishop).",
        "Mechanism 2 (Flank Hooking to Open Files or Fix Targets): Push a pawn to contact ('hook') the opponent's pawn structure (e.g., Gulko-Seirawan, Game 186, p. 519: 20.a5 hooking Black's b6 pawn to open the a-file; Alekhine-Vidmar, Game 30, p. 84: 41.h4! and 44.g5! hooking h6 to create a fixed weakness on g7/g6; Averbakh-Kortchnoi, p. 81: 36...g4! short-tactical hook against g3/h3).",
        "Mechanism 3 (Undermining Outpost Supports): In blocked positions where enemy knights occupy strong central outposts (e.g., f6 and c6 in Carlsen-Nakamura, Game 224, pp. 635-638), use a preliminary sacrifice/lever (41.f5! gxf5 42.gxf5) to clear a path for the rook pawn (h4-h5-h6!) to hook g7 and knock out the pawn support under the outpost knight on f6.",
        "Mechanism 4 (Maintaining Dual-Threat Pawn Tension): When a hook pawn reaches contact (e.g., h4 against g5/h6 in Andersson-Hübner, pp. 142-143), hold the tension while manoeuvring the rook/king until either the capture (hxg5) or the advance (h5) forces a decisive concession—or play the hook move (48.h4!! in Grachev's analysis, p. 148) specifically to pre-empt the defender's counter-lever (...h6-h5)."
      ],
      "exceptions_and_override_conditions": [
        "King Safety / Counter-Tactic Exception: Do not execute a flank pawn hook (such as g3-g4) if it exposes the king or walks into an immediate tactical refutation (e.g., Miroshnichenko-Korobov, Game 32, p. 92: 32.g4? fails to 32...Qd7!; Spassky-Gheorghiu, Game 103, p. 196: 19.g4 with the king on g1 is bad if Black can play ...Nh6 and ...h5)."
      ],
      "quantitative_thresholds_and_algorithms": {
        "squares_weakened_by_rook_pawn_advance": 1,
        "squares_weakened_by_non_rook_pawn_advance": 2,
        "tension_maintenance_duration": "unknown"
      }
    },
    "proposed_engineering_interpretation": {
      "pawn_lever_Classification": "Classify candidate pawn advances into: (a) ROOK_PAWN_HUG (a/h file advance weakening <= 1 square, high priority in 2-bishop vs. B+N or 2N endgames), (b) FILE_OPENING_HOOK (contacting an enemy pawn on b6/g6 to open a rook file), (c) OUTPOST_UNDERMINER (targeting the base pawn defending an enemy central knight outpost), and (d) TENSION_MAINTAINER (contact move where neither capture nor push is immediately forced).",
      "prophylactic_check": "Before executing a routine king centralization move in a balanced/slightly inferior endgame, check if the opponent has a space-squeezing flank advance (...h5-h4 or ...g5-g4) and prioritize prophylactic prevention (h4 or Kg2/Kf2 preparing g4)."
    }
  },
  {
    "rule_id": "RULE-OEM-001",
    "component_tags": ["Comp 3", "Comp 4"],
    "title": "Opening-to-Endgame Structural Mapping & Middlegame Piece Exchanges by Resulting Pawn Contour",
    "source_support_status": "explicitly_supported",
    "source_citations": [
      "Chapter 2, Game 31 (Gurevich-Short, pp. 87-88)",
      "Chapter 3, Game 73 (Andersson-Sokolov, pp. 209-214) & Game 76 (Matlakov-Howell, pp. 222-225)",
      "Chapter 6, Opening Excursion on 1.d4 d6 2.c4 e5, Game 103 (Spassky-Gheorghiu, pp. 288-293) & Game 104 (Radjabov-Svidler, pp. 293-298)",
      "Chapter 12, Game 163 (Shereshevsky-Veremeichik, pp. 430-433)",
      "Chapter 14, Introduction & Games 186-194, 196, 197, 210, 212, 215 (pp. 515-591)",
      "Chapter 15, Game 222 (Kramnik-Shirov, pp. 618-626) & Game 223 (Carlsen-Anand, pp. 626-634)"
    ],
    "source_derived_specification": {
      "author_meta_note_on_opening_to_endgame_mapping": "Shereshevsky explicitly notes (Game 76, p. 222) that his pre-computer work Mastering the Endgame (co-authored with L. Slutsky), which mapped specific opening variations to endgames, is outdated in its old form because modern chess frequently transitions directly from the opening into the endgame ('Many endgame positions have become opening positions!'). In this 2022 edition, opening-to-endgame mapping is governed by concrete structural contours and piece-exchange transformations.",
      "positional_preconditions": [
        "A middlegame or early opening-to-endgame transition where a player must evaluate queen or minor/major piece exchanges based on the resulting pawn contour, space distribution, and open lines.",
        "Core Axiom (Gulko, p. 520): 'There are no equal exchanges in chess. Each of them improves or worsens the position.'"
      ],
      "prohibited_premature_actions": [
        "Entering the queenless contour 1.d4 d6 2.c4 e5 3.dxe5?! dxe5 4.Qxd8+ Kxd8 as White without Nf3 already on the board, which leaves White's c1/f1 bishop hemmed in by c4 and makes e2-e4 weaken d4 (p. 288-289).",
        "Trading off the opponent's bad bishop or allowing the opponent to trade their bad bishop (e.g., Radjabov-Svidler, Game 104, p. 294: 11.Bc4 allowing 11...Bh6! to trade Black's bad f8-bishop; Campora-Gelfand quote, p. 364: 'Exchanging a good bishop does little to ease the pressure').",
        "Trading a dominant minor piece for an opponent's piece in a way that straightens out the opponent's isolated/doubled pawns purely for temporary piece coordination (critiqued in Zhu Chen-Kortchnoi, Game 194, p. 534: 26...Nxd4?! 27.cxd4 un-isolating White's pawns instead of 26...Bc4! trading White's light-square defender).",
        "Trading bishops to enter a Knight endgame when suffering from a space disadvantage and a less active king (Botvinnik-Kholmov, Game 196, p. 541: 34...Bxc5?; Mikhalevsky-Akopov, Game 197, p. 543: 1...Bf6?)."
      ],
      "prescribed_strategic_sequence": [
        "Contour Mapping 1 (Old King's Indian / 1.d4 Nf6 2.c4 d6 3.Nc3 e5 4.dxe5 dxe5 5.Qxd8+ Kxd8 6.Nf3 Nfd7, pp. 289-295): Because Black's knight had to retreat from f6 to d7 to play ...f6, White must immediately play 7.g4!-g5 and Bh3 (Spassky-Gheorghiu) to trade off White's bad light-squared bishop (hemmed in by c4) and prevent Black from trading off Black's bad dark-squared bishop via ...Bh6 (Radjabov-Svidler).",
        "Contour Mapping 2 (Lasker QGD Flank-to-Endgame Transition, Matlakov-Howell, Game 76, pp. 222-225): Use 10.g4!? and h4-g5 in the Lasker Defence not for a mating attack, but to force a queen trade on g5 (17.Qxg5 Qxg5 18.hxg5) into an endgame contour where Black's minor pieces are tangled behind d5/e4, White controls the open h- and c-files, and 19.f3! undermines Black's e4 outpost. When rooks are traded on c3, recapture with the pawn (25.bxc3!) to strengthen the central pawn mass and prepare e3-e4 and c3-c4.",
        "Contour Mapping 3 (Locked Centre / Sämisch Nimzo-Indian 'Fallen Leaves' Transformation, Gulko-Seirawan, Game 186, pp. 515-520 & Kramnik-Serper, Game 189, pp. 521-522): While a space advantage normally dictates keeping minor pieces for a slow kingside attack (Games 187-188), if the locked central pawn contour (c4-d5-e4) obstructs one's own bishops and an enemy knight is stranded on the kingside (Ng6), trade off both bishops ('fallen leaves' via 16.Bh3! and 18.Bg5! Bxf6) and hook the queenside contour with 20.a5 (against b6) to dominate the open a-file with heavy pieces; OR trade both bishops for knights (16.Bxe6! fxe6 17.Bxf6! Bxf6 18.f4! in Kramnik-Serper) to lock the centre and launch a kingside pawn storm.",
        "Contour Mapping 4 (Hedgehog & French Exchange Asymmetrical Queenside Contours): In the Hedgehog endgame transition (Andersson-Sokolov, Game 73, pp. 209-211), trade the light-squared bishop for the c5-knight (23.Ba3!? Be7? 24.Bxc5! bxc5) to fix Black's backward d6-pawn and secure the d5 outpost for the knight. In the French Exchange contour with ...b6 (Gurevich-Short, Game 31, pp. 87-88), White must play 18.a4! to prevent ...b6-b5 and neutralize Black's queenside space.",
        "Contour Mapping 5 (Space Advantage & Minor-Piece Endgame Selection, pp. 541, 543, 574, 619): (a) With a space advantage and active king, trade bishops to enter a Knight endgame (Botvinnik-Kholmov, p. 541; Mikhalevsky-Akopov, p. 543) or trade fianchettoed bishops into a 4-Knight endgame when the opponent's flank pawns become vulnerable (Kramnik-Shirov, Game 222, p. 619: 25.Nb4!?). (b) In B+N vs. B+N endgames, the advantaged side should generally trade like pieces (N for N or B for B) because trading opposite pieces (B for N) increases the defender's colour-complex drawing chances (Anand's rule, Game 212, p. 574)—UNLESS trading a strong knight for a 'bad' defensive bishop (Fischer-Petrosian, Game 192, p. 528: 22.Nxd7+!; Carlsen-Anand, Game 223, p. 627: 18.Nc7!?) seizes an open file or removes the key defender of the opponent's weak squares.",
        "Contour Mapping 6 (Degrading the Defender's Pawn Islands via Exchange Order, Dolmatov-Ftacnik, Game 210, p. 566 & Gelfand-Fressinet, Game 215, p. 588): Choose the tactical capture sequence (28.Rxa4! Nxb2 29.Ra2!! Nc4 30.Rxf6) that leaves the defender with fragmented/isolated pawns (isolated a-pawn + 2 kingside pawns) rather than a compact 3-pawn kingside cluster. Conversely, if the defender has doubled static pawns (e.g., f7/f6 in Gelfand-Fressinet, p. 588), those doubled pawns act as a strong defensive barrier ('the lameness of a sedentary person') if the defender can liquidate all pawns on the other wing."
      ],
      "exceptions_and_override_conditions": [
        "Defensive Pawn Sacrifice into Opposite-Coloured Bishops: When suffering from an inferior pawn structure and facing the opponent's two bishops in the middlegame (Shirov-Anand, Game 190, pp. 522-523), sacrifice a pawn with a central/flank break (20...Bd6! 21.g3 c5!! 22.Bxf6 gxf6) to force an opposite-coloured bishop contour where the opponent's extra pawn is devalued.",
        "Keeping All Four Rooks When Passive: When the defender's position is cramped in a symmetrical or near-symmetrical structure (Shirov-Anand, Game 191, pp. 524-526), trading one pair of rooks fails to relieve pressure if the remaining rook invades; instead, keep all four rooks on the board (23...Rfb8!), shelter the king on the flank (25...Kh7!), defend the 7th rank laterally (27...Ra7!), and create a queenside counter-lever (...a5-a4)."
      ],
      "quantitative_thresholds_and_algorithms": {
        "pawn_island_degradation_weight": "unknown",
        "space_advantage_knight_endgame_multiplier": "unknown",
        "bad_bishop_obstruction_threshold": "unknown"
      }
    },
    "proposed_engineering_interpretation": {
      "exchange_evaluator": "Before executing any piece exchange (Q, R, B, or N), evaluate the post-exchange pawn contour delta across five features: (1) Bad_Bishop_Liberation (does the trade remove a friendly bishop obstructed by friendly central pawns, or prevent the opponent from trading theirs?), (2) Open_File_Ownership (does trading a knight for a bishop secure undisputed control of an open file after a flank hook like a4-a5?), (3) Space_x_Minor_Piece_Synergy (if Space_Advantage == HIGH, bonus for B-for-B trades leading to Knight endgames; penalty for N-for-N trades), (4) Defender_Pawn_Island_Fragmentation (prefer capture orders that increase the opponent's pawn island count or isolate a flank pawn), and (5) Doubled_Pawn_Static_Shield (if defending a rook ending, evaluate doubled f-pawns positively if queenside pawns can be liquidated)."
    }
  }
]
```