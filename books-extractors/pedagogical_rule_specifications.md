# Pedagogical Rule Specifications: Mikhail Tal & David Bronstein

## 1. Epistemological & Methodological Framework

To adhere strictly to source-grounded extraction without inventing rules or copying verbatim prose, each `PedagogicalRuleSpec` JSON object below is partitioned into four explicit layers:

1. **`source_evidence`**: Paraphrased analytical evidence anchored to specific games, move numbers, and PDF page numbers from Mikhail Tal’s *The Life and Games of Mikhail Tal* (1997 Everyman Chess edition) and David Bronstein’s *Zurich International Chess Tournament, 1953* (1979 Dover edition).
2. **`source_derived_rule`**: Only the qualitative logic, positional preconditions, and psychological/practical principles explicitly supported by the authors' annotations.
3. **`unsupported_or_unknown_in_source`**: Explicit identification of formal algorithmic parameters, numeric thresholds (such as an exact $2$-tempo arrival window or numerical piece-value coefficients), or deterministic formulas that are **not** stated in the primary texts (marked as `"unknown"`).
4. **`proposed_engineering_interpretation`**: The downstream computational formalization (`Comp 2`, `Comp 3`, `Comp 4`) that translates the grandmasters' qualitative heuristics into programmatic evaluation features and search constraints.

---

## 2. Tal’s Sacrificial Heuristics (`Comp 2` & `Comp 4`)

### 2.1 Local Force-Density Count (`TAL-HEUR-001`)

```json
{
  "spec_id": "TAL-HEUR-001",
  "title": "Local Force-Density Count and Sectoral Cut-Off",
  "target_components": ["Comp 2", "Comp 4"],
  "author_attribution": ["Mikhail Tal", "David Bronstein"],
  "source_evidence": [
    {
      "work": "The Life and Games of Mikhail Tal",
      "game_reference": "Game 67: Tal - Larsen, Candidates Match (Game 10), Bled 1965",
      "pdf_pages": [413, 414],
      "moves": "16. Nd5! exd5 17. exd5",
      "paraphrased_support": "Tal characterizes the knight sacrifice on d5 as positional because Black's nominal material extra is neutralized by sectoral congestion: Black's queen (b8), rook (a8), and bishop (c8) are clustered on the queenside and blocked from assisting the kingside by the open e-file barrier, while both of White's bishops bear down directly on the enemy king sector."
    },
    {
      "work": "The Life and Games of Mikhail Tal",
      "game_reference": "Game 32: Tal - Johannessen, Riga 1959",
      "pdf_pages": [199, 201],
      "moves": "12. Bxf7+ Rxf7 13. Nxf7 Kxf7 14. Qb3+ Kf8 15. Rac1",
      "paraphrased_support": "Tal notes that giving up two minor pieces for a rook and pawn requires no deep calculation when White's remaining pieces occupy ideal attacking posts and Black's queenside rook (a8) and bishop (c8) are completely dormant; Black resigns on move 27 without having moved either queenside piece once."
    },
    {
      "work": "The Life and Games of Mikhail Tal",
      "game_reference": "Game 18: Tal - Geller, USSR Championship, Riga 1958",
      "pdf_pages": [117, 118],
      "moves": "21. Bg5!? Re2! 22. Rc7",
      "paraphrased_support": "Analyzing 21...Qxb7 22. Bxf6 gxf6 23. Qh4 f5, Tal notes that White's queen enters with check followed immediately by the knight via g5 and the bishop; conversely, if White trades off the f3-knight via 22. Nxe1, the attack stalls because it lacks cavalry support."
    },
    {
      "work": "The Life and Games of Mikhail Tal",
      "game_reference": "Game 26 (embedded): Tal - Koblents, Training Game, Riga 1957",
      "pdf_pages": [172, 173],
      "moves": "27. Nd4 Ng4!! 28. fxg4 Be5 29. Nc6!",
      "paraphrased_support": "Tal observes that if Black consolidates g7 and counterattacks, White's heavy pieces on the h-file are too far away to defend their own king; White therefore brings one more unit (Nd4) into the attacking zone and sacrifices it (29. Nc6!) to eliminate Black's primary defensive unit, the e5-bishop."
    },
    {
      "work": "Zurich International Chess Tournament, 1953",
      "game_reference": "Game 9: Geller - Euwe, Round 2 & Game 28: Taimanov - Najdorf, Round 4 & Game 96: Averbakh - Kotov, Round 14",
      "pdf_pages": [34, 60, 61, 177, 178],
      "moves": "Game 9: 16. Rf4 b5!; Game 28: 33... Bh3; Game 96: 30... Qxh3+",
      "paraphrased_support": "In Game 9, Bronstein notes that White is two moves away from transferring rook and queen to the h-file to mass queen, rooks, and three minor pieces against the king, prompting Euwe to decoy White's forces away from their own king. In Game 28, Bronstein highlights seven black pieces assaulting the white king (attacking g2 four times) while White's queenside pieces are deserted. In Game 96, Kotov's queen sacrifice draws White's king to f5 against four black pieces while five white pieces are cut off behind pawn barricades."
    }
  ],
  "source_derived_rule": {
    "preconditions": [
      "A central open file (e.g., e-file or d-file) or fixed pawn chain acts as a physical or tactical barrier bisecting the board.",
      "Defender's high-value units (rooks, queen, or undeveloped minor pieces) are congested on the opposite flank (typically a8, b8, c8) or trapped on the back rank.",
      "Attacker's active pieces (especially bishop pairs, knights with entry squares, and heavy pieces on open/semi-open files) are already aimed at or immediately transferable to the enemy king's sector."
    ],
    "qualitative_logic": "Global material equality or a nominal material deficit (e.g., a sacrificed minor piece, exchange, or two minor pieces for a rook) is subordinate to local force concentration around the enemy king. A sacrifice is positionally justified without exhaustive mate calculation if it erects a line/pawn barrier that prevents the defender's queenside reserves from joining the defense while opening lines for the attacker's remaining units, or if it eliminates the defender's key coordinating piece.",
    "explicit_tempo_threshold": "unknown",
    "explicit_density_ratio_threshold": "unknown",
    "notes_on_unknowns": "While Bronstein occasionally remarks descriptively that an attacker needs 'only two moves' (Game 9, p. 34) or 'two or three moves' (Game 13, p. 39) to complete a concentration of force, neither Tal nor Bronstein defines a universal algorithmic rule or fixed numerical horizon of '2 tempi' for local force-density counting."
  },
  "proposed_engineering_interpretation": {
    "component_mapping": "Comp 2 (Tactical/Sacrificial Trigger) & Comp 4 (Search Pruning / Heuristic Evaluation)",
    "formalized_metric_name": "TwoTempoKingSectorForceDensity",
    "algorithmic_specification": {
      "king_sector_definition": "The 3x3 or 4x4 square zone surrounding the defending king plus directly adjacent open files/diagonals.",
      "attacker_effective_force": "Sum of attacking units currently attacking the king sector OR able to legally reach a square attacking the king sector within <= 2 plies (tempi) assuming null-move or non-interfering replies.",
      "defender_effective_force": "Sum of defending units currently protecting the king sector OR able to legally reach a defensive square in the king sector within <= 2 plies, minus units blocked by open-file enemy rook/bishop rayos or locked pawn chains.",
      "trigger_condition": "If (Attacker_Effective_Force - Defender_Effective_Force) >= Threshold_Delta, flag sacrifice candidates as 'Positionally/Intuitively Viable' even if static material balance drops by 1 to 3 pawn-units."
    }
  }
}
```

---

### 2.2 Emergency Exit Floor (`TAL-HEUR-002`)

```json
{
  "spec_id": "TAL-HEUR-002",
  "title": "Emergency Exit Floor (Perpetual Check / Reserve Variation Bailout)",
  "target_components": ["Comp 2", "Comp 4"],
  "author_attribution": ["Mikhail Tal"],
  "source_evidence": [
    {
      "work": "The Life and Games of Mikhail Tal",
      "game_reference": "Game 34: Botvinnik - Tal, World Championship Match (Game 6), Moscow 1960",
      "pdf_pages": [237, 238, 239, 240],
      "moves": "21... Nf4 22. gxf4 exf4 23. Bd2 Qxb2 24. Rab1 f3",
      "paraphrased_support": "Tal explains that 21...Nf4 was an intuitive positional sacrifice where he did not calculate variations to mate. In the critical branch 23. a3 Qb3 24. Bxa7 Be5 25. f3 b6 26. Qd1 Qxb2, Black's queen sacrifice forces a 2nd-rank invasion where White has nothing better than perpetual check. In the game continuation (23. Bd2 Qxb2 24. Rab1 f3), Tal explicitly states that he entered the line reckoning that the natural outcome was a draw by repetition (25. Bxf3 Bxb1 26. Rxb1 Qc2 27. Rc1 Qb2)."
    },
    {
      "work": "The Life and Games of Mikhail Tal",
      "game_reference": "Game 36: Fischer - Tal, Leipzig Olympiad 1960",
      "pdf_pages": [251, 252],
      "moves": "14... Nxe5! 15. Nxe5! Bxb5! 16. Nxf7 Bxf1 17. Nxd8 Rxg5 18. Nxe6 Rxg2+ 19. Kh1! Qe5",
      "paraphrased_support": "Tal notes that when initiating the sacrificial combination with 14...Nxe5, he knew he had 19...Qe5 in hand, which guaranteed a draw by perpetual check (20. Rxf1 Qxe6 21. Kxg2 Qg4+). He also hoped to play the sharper 19...Qc4 for a win, but upon reaching move 19 and seeing that 19...Qc4 20. Qxe7 Rg8 was refuted by 21. Nf4!, he safely took the pre-verified perpetual check exit."
    },
    {
      "work": "The Life and Games of Mikhail Tal",
      "game_reference": "Game 68: Tal - Bolbochan, Havana Olympiad 1966",
      "pdf_pages": [439],
      "moves": "18. h5! Nxh3 19. axb3",
      "paraphrased_support": "Evaluating the rook sacrifice 18...Nxd3, Tal explains that he kept the simple recapture 19. cxd3 'in reserve' while exploring the complex 19. hxg6! Nf4. Within that sharp line, he explicitly notes keeping a 'reserve variation' (21. Qg4 Qxg5 22. Qd1, winning the queen for two rooks) in case his primary mating line (20. gxf7+ Kxf7 21. Bxe6+!!) ran into 21...Kf8 where a clear win was not visible."
    },
    {
      "work": "The Life and Games of Mikhail Tal",
      "game_reference": "Game 63: Tal - Portisch, Candidates Match (Game 2), Bled 1965",
      "pdf_pages": [393, 394],
      "moves": "15. c4!? Nb4 16. Rxe6+ fxe6 17. Qxe6+",
      "paraphrased_support": "Tal launches a rook sacrifice knowing that if Black retreats 17...Kd8, White has an immediate repetition floor via 18. Qd6+ Ke8 19. Qe6+, and even after 17...Kf8 18. Bf4 Rd8 19. c5 Nxd3!, Tal notes he had the forced draw bailout 20. Bh6 Qxb2! available before deciding at the board to play on with 20. cxb6."
    },
    {
      "work": "The Life and Games of Mikhail Tal",
      "game_reference": "Game 48: Novopashin - Tal, USSR Championship, Erevan 1962",
      "pdf_pages": [316],
      "moves": "22. Qe3 Re7!",
      "paraphrased_support": "Analyzing the risky exchange sacrifice 22...Bb5 23. Ng5 Bxf1 24. Nxf7 Kf8, Tal evaluates White's sharp counter-line 25. Ng5 Qxf5 26. Qc5+ Re7 27. Qd5! by noting that it secures 'a draw at least' before rejecting 22...Bb5 in favor of 22...Re7!."
    }
  ],
  "source_derived_rule": {
    "preconditions": [
      "The player is contemplating a non-trivial material sacrifice (pawn, exchange, minor piece, or rook) leading to an incalculable or highly branching tree of variations.",
      "The defending king's pawn shield is compromised or the king is exposed to checks along open files, ranks, or diagonals."
    ],
    "qualitative_logic": "Before committing to an incalculable or speculative sacrifice, the attacker verifies a 'reserve variation' or 'draw floor' (typically a forced perpetual check, three-fold repetition, or forced material recovery into a tenable endgame). Having verified that the worst-case outcome along the main forcing line is a draw, the attacker can enter the complications with impunity, deferring the choice between the bailout draw and an ambitious winning try until the critical branching point is actually reached on the board.",
    "mandatory_in_all_sacrifices": false,
    "notes_on_exceptions": "Tal explicitly admits to exceptions where he launched sacrifices without a verified draw floor—either out of pure intuition (e.g., Game 27 vs. Kupper, p. 179; Game 61 vs. Vasiukov, pp. 75-76) or when rejecting a draw floor out of optimism/emotion (e.g., Game 3 vs. Pasman, p. 48, where he admits he didn't even consider perpetual check during the game; or vs. Polugaevsky 1973, p. 587, where he sacrificed after 50 minutes despite concluding it didn't work). Thus, the rule is a recurring practical heuristic in Tal's annotations rather than an invariant law."
  },
  "proposed_engineering_interpretation": {
    "component_mapping": "Comp 2 (Sacrificial Candidate Validator) & Comp 4 (Risk-Bounded Search Floor)",
    "formalized_metric_name": "LowerBoundPerpetualFloorCheck",
    "algorithmic_specification": {
      "floor_verification_step": "For any candidate sacrifice move M_sac where static material delta < -1.0, run a targeted tactical search to check if Attacker can force a repetition of position, perpetual check, or material-restoring liquidation (Eval >= 0.0) against Defender's top engine responses.",
      "branch_deferral_policy": "If a forced draw floor (Eval == 0.0) exists at depth d_floor, approve M_sac for execution even if the ambitious winning sub-branches (M_win at ply d_floor - 1) remain unresolved or horizon-limited at the root.",
      "runtime_re_evaluation": "Upon reaching ply d_floor - 1 on the board, re-search M_win with full remaining clock allocation; if M_win is refuted (as in Fischer-Tal 1960, move 19...Qc4), execute the pre-verified bailout move (19...Qe5)."
    }
  }
}
```

---

### 2.3 Defender Cognitive Tax (`TAL-HEUR-003`)

```json
{
  "spec_id": "TAL-HEUR-003",
  "title": "Defender Cognitive Tax and Asymmetric Problem Difficulty Under Clock Pressure",
  "target_components": ["Comp 2", "Comp 4"],
  "author_attribution": ["Mikhail Tal", "David Bronstein"],
  "source_evidence": [
    {
      "work": "The Life and Games of Mikhail Tal",
      "game_reference": "Game 37: Tal - Ståhlberg, Television Game, Stockholm 1961",
      "pdf_pages": [254, 255],
      "moves": "25... Bd7 26. Rc7",
      "paraphrased_support": "Tal explicitly states that with both players down to 5-6 minutes remaining on their clocks, he deliberately chose to complicate the position further with 26. Rc7 so as to force Black to solve more complex problems."
    },
    {
      "work": "The Life and Games of Mikhail Tal",
      "game_reference": "World Championship Match (Game 17), Tal - Botvinnik, Moscow 1960",
      "pdf_pages": [206],
      "moves": "12. f4?!",
      "paraphrased_support": "Tal explains why he played the positionally flawed 12. f4?! after 8 minutes of thought: its virtues were psychological rather than purely chessic. Because the move visibly violates positional rules, it 'demands a refutation' and drags Botvinnik into a double-edged tactical struggle that goes against his preferred match strategy."
    },
    {
      "work": "The Life and Games of Mikhail Tal",
      "game_reference": "Portorož Interzonal 1958 (Round 21 vs. Olafsson & Round 7 vs. Filip) and Candidates 1965 (Game 2 vs. Portisch)",
      "pdf_pages": [79, 133, 134, 297, 393],
      "moves": "Game 17 vs. Averbakh (12...Nxe4!?); Portorož vs. Olafsson (adjourned rook endgame); Game 63 vs. Portisch (15. c4!?)",
      "paraphrased_support": "Against Olafsson in a lost adjourned rook ending (p. 134), Tal rejects the standard defense where White wins by elementary technique and instead walks his king away from the passed pawn—a line that loses faster objectively but creates ways for the opponent to err under time pressure (Olafsson errs on move 3 after resumption and draws). Against Averbakh (p. 79) and Portisch (p. 393), Tal tailors sacrifices to the opponent's psychological profile: Averbakh dislikes unclear positions and returns the piece to clarify matters; Portisch excels at strategic nuances but falters against sudden tactical turns."
    },
    {
      "work": "The Life and Games of Mikhail Tal",
      "game_reference": "Game 2: Tal - Klasup, Riga Championship 1952 & Game 3: Tal - Pasman, Latvian Championship 1953",
      "pdf_pages": [43, 44, 49],
      "moves": "Game 2: 38. Rf5! Rh6 39. Rxh5+! Rxh5 40. Rxg7; Game 3: 31. Kh2!",
      "paraphrased_support": "In Game 2, Tal notes that 38. Rf5! is unpleasant to face in time-trouble, and that Black's only saving defense at move 40 (40...Qg8!!) would be exceedingly hard to find with seconds left on the clock. In Game 3, after the quiet 31. Kh2!, Tal notes Black has only one difficult defense (31...Qa8!) while in severe time-trouble, and fails to find it."
    },
    {
      "work": "Zurich International Chess Tournament, 1953",
      "game_reference": "Preface to the Second Edition & Game 9: Geller - Euwe, Round 2",
      "pdf_pages": [11, 35],
      "moves": "Preface [xi]; Game 9: 22... Rh8 23. Qxh8 Rc2",
      "paraphrased_support": "In his Preface (p. 11), Bronstein describes the dynamic style of Tal and Spassky as intentionally steering the game out of logical channels into positions impossible to evaluate by general landmarks, where the defender could theoretically hold only by finding a series of saving moves, forcing 'move by move' calculation. In Game 9 (p. 35), after Euwe's 22...Rh8, Bronstein notes that post-game analysis taking over a week found White could survive only by finding a sequence of three consecutive 'only' moves (24. d5!, 25. Rd1!, 27. Qxh6!), concluding that Geller had no practical chance of finding them over the board."
    }
  ],
  "source_derived_rule": {
    "preconditions": [
      "The opponent is in time-trouble, or has a known psychological aversion to irrational/tactical positions (e.g., Averbakh, Portisch, Fischer in 1959-62, Botvinnik in 1960), OR the player's own position is objectively passive/lost under normal technical play.",
      "A candidate continuation exists that destroys standard positional landmarks and creates multiple simultaneous tactical threats."
    ],
    "qualitative_logic": "Select the move that maximizes the practical difficulty of the problems the opponent must solve at the board. An objectively dubious or 'anti-positional' move is preferable to a routine or technically inferior continuation if it: (1) forces the defender to find a sequence of unique ('only') moves where a single slip is fatal, while the attacker's moves remain natural and easy to find; (2) exploits the opponent's clock deficit; or (3) induces psychological discomfort by invalidating the opponent's prepared strategic framework.",
    "explicit_mathematical_formula": "unknown",
    "notes_on_unknowns": "Neither Tal nor Bronstein provides a quantitative formula for measuring cognitive load or clock-pressure ratios; they describe the phenomenon qualitatively in terms of 'only moves', 'time-trouble', 'unfamiliar/irrational positions', and opponent 'chess character'."
  },
  "proposed_engineering_interpretation": {
    "component_mapping": "Comp 4 (Practical / Psychological Move Selection & Opponent Modeling)",
    "formalized_metric_name": "DefenderCognitiveTaxScore",
    "algorithmic_specification": {
      "uniqueness_ratio": "For each candidate move M_i, compute the ratio of acceptable replies (within 0.30 pawns of best reply) to total legal replies for the Defender across the next k plies. Lower ratio = higher uniqueness ('only-move' density).",
      "asymmetry_of_ease": "Compare Attacker's branching factor of natural/forcing continuations against Defender's narrow survival path (as in Botvinnik-Tal Game 6, p. 238, and Geller-Euwe Game 9, p. 35).",
      "clock_pressure_multiplier": "Scale the weight of Uniqueness_Ratio inversely with Defender_Remaining_Time_Per_Move_To_Control.",
      "desperation_override": "If Root_Eval < -1.50 (lost position, as in Tal-Olafsson 1958, p. 134), rank candidates by Defender_Blunder_Probability (number of plausible-looking losing traps) rather than minimax objective evaluation."
    }
  }
}
```

---

## 3. Bronstein’s Strategic Candidate Balancing (`Comp 3`)

### 3.1 Single Pawn Push Scope-Delta Balancing (`BRON-STRAT-001`)

```json
{
  "spec_id": "BRON-STRAT-001",
  "title": "Strategic Candidate Balancing via Single-Pawn-Push Scope Delta",
  "target_components": ["Comp 3"],
  "author_attribution": ["David Bronstein"],
  "source_evidence": [
    {
      "work": "Zurich International Chess Tournament, 1953",
      "game_reference": "Game 42: Najdorf - Petrosian, Round 6 & Game 193: Najdorf - Geller, Round 28",
      "pdf_pages": [86, 87, 340, 341],
      "moves": "Game 42: 12... c7-c5? vs. Game 193: 12... Rb4! and 14... Ne5!",
      "paraphrased_support": "Bronstein contrasts Petrosian's 12...c5? with Geller's 12...Rb4! in identical positions after 11. Bxb7 Rb8 12. Bg2. He demonstrates how the single pawn push 12...c5? ruins the long-term scope of Black's entire army: (1) Black's strategic plan requires pushing ...a5-a4 to attack b3; (2) having already traded off his light-square bishop, Black needs a knight on c5 to support a4; (3) putting a pawn on c5 takes the c5 square away from Black's own knights; (4) the d4-knight is driven back by e3, and White's unopposed Bg2 dominates the queenside light squares, reducing Black's knights to passive spectators on d8 and c6; (5) Black's e7-pawn cannot advance without fatally weakening d6. In Game 193, Geller withholds ...c5, plays 12...Rb4! and 14...Ne5! to induce f4 and b3, and then posts his knight on the vacant c5 square to support ...a5-a4-a3 and break through."
    },
    {
      "work": "Zurich International Chess Tournament, 1953",
      "game_reference": "Game 57: Szabo - Petrosian, Round 9",
      "pdf_pages": [106],
      "moves": "19. b2-b3? vs. 19. Nd4 / 19. Rc2",
      "paraphrased_support": "Bronstein analyzes how White's single pawn push 19. b3? (aimed at attacking Black's c4-pawn) degrades the long-term scope of White's pieces while enhancing Black's: (1) it weakens a cluster of dark squares; (2) it removes the pawn protection of White's c3-knight, turning both white knights into tactical targets along the c-file; and (3) it improves Black's e7-bishop by opening the b4 and a3 squares for its activation."
    },
    {
      "work": "Zurich International Chess Tournament, 1953",
      "game_reference": "Game 17: Averbakh - Reshevsky, Round 3",
      "pdf_pages": [43, 44],
      "moves": "20. e3-e4 & 25. f4-f5 (vs. 25. fxe5)",
      "paraphrased_support": "At move 20, Bronstein performs an 'audit' of the preceding 10 moves: White's e4 push closes the center, secures a protected passed d5-pawn for the endgame, and prepares a kingside storm, at the cost of temporarily burying his own Ba2 (which must reroute via b1 to d3). At move 25, Bronstein compares 25. fxe5 against 25. f5: taking on e5 allows 25...Rxe5, which opens the e5 square and allows Black's passive b7-knight to reach the powerful d6 outpost where it equals a rook; pushing 25. f5 instead entombs Black's d7-bishop behind its own pawns and keeps Black's knight restricted."
    },
    {
      "work": "Zurich International Chess Tournament, 1953",
      "game_reference": "Game 58: Euwe - Najdorf, Round 9",
      "pdf_pages": [107],
      "moves": "9. d5-d6",
      "paraphrased_support": "Bronstein evaluates the long-term ripple effects of the single pawn push 9. d6 across both armies: (1) it nails Black's d7-pawn in place, shutting the c8-h3 diagonal of Black's queen's bishop and forcing Black to spend three predictable moves (...Nc6, ...b6, ...Bb7); (2) it severs Black's lateral communications, forcing Black's queenside pieces to funnel solely through d8 to reach the kingside; (3) it vacates and secures d5 for White's bishop and knight; (4) its sole negative is that the d6-pawn is cut off from pawn support and may eventually fall, obligating White to launch an immediate kingside assault while Black's queenside remains bottled up."
    },
    {
      "work": "Zurich International Chess Tournament, 1953",
      "game_reference": "Game 3: Petrosian - Keres, Round 1",
      "pdf_pages": [22],
      "moves": "14. Nc2-e1-d3 (vs. 14... d4-d3)",
      "paraphrased_support": "Bronstein identifies d4 as the 'communications nexus' where the lines of force of Black's c5-bishop, a8-rook, and c6-knight intersect. Because Black fails to clear this nexus with the pawn sacrifice 14...d3, White's blockade of the d4-pawn with 15. Nd3 reduces the scope of both Black's c5-bishop and a8-rook to near zero."
    }
  ],
  "source_derived_rule": {
    "preconditions": [
      "A complex middlegame position with competing candidate plans (e.g., advancing a central/flank pawn vs. maintaining pawn tension or maneuvering pieces).",
      "Multiple minor and major pieces on both sides whose diagonals, files, and outpost squares depend on the current pawn configuration."
    ],
    "qualitative_logic": "Because 'pawns do not move backward' (Game 121, p. 219), a single pawn push permanently alters the geometry of the board. To compare candidate plans, the player must audit how the pawn push changes the long-term scope and role of every remaining piece: (1) Which friendly pieces lose an outpost square now occupied by their own pawn (e.g., 12...c5 stealing c5 from Black's knights in Game 42) or have their diagonals walled in (e.g., Ba2 in Game 17)? (2) Which friendly pieces lose pawn protection and become tactical targets (e.g., Nc3 after 19. b3 in Game 57)? (3) Which enemy pieces are entombed behind their own pawns (e.g., Bd7 after 25. f5 in Game 17) or severed from lateral communication across the board (e.g., 9. d6 in Game 58)? (4) Which enemy pieces gain new diagonals or outposts as a consequence of the squares left behind?",
    "explicit_numerical_weights": "unknown",
    "notes_on_unknowns": "In Game 129 (p. 234), Bronstein explicitly states that grandmasters perform this evaluation by matching up and balancing the positional motifs for both sides, noting that 'If coefficients could be found for that sort of evaluation, then machines could also play chess.' Hence, numerical weights are explicitly absent in the source."
  },
  "proposed_engineering_interpretation": {
    "component_mapping": "Comp 3 (Strategic Candidate Plan Balancer)",
    "formalized_metric_name": "PawnPushPieceScopeDeltaVector",
    "algorithmic_specification": {
      "per_piece_scope_audit": "For a candidate pawn move P_move (from sq_a to sq_b), compute for every remaining piece p_k on the board (Friendly and Enemy) the delta in: (a) legal and pseudo-legal mobility rays through sq_a and sq_b; (b) availability of outpost squares (squares on ranks 4-6 protected by a friendly pawn and unattackable by enemy pawns); (c) protection status of friendly minor pieces previously guarded by the pawn on sq_a.",
      "self_blocking_penalty": "Penalize P_move if sq_b is a primary outpost required by a friendly knight to support a secondary pawn break (e.g., c5 knight needed for ...a4 break in Najdorf-Petrosian, Game 42) or if sq_b locks a friendly bishop behind its own pawn chain without a viable rerouting path (e.g., Ba2-b1-d3).",
      "enemy_entombment_bonus": "Reward P_move if it fixes enemy pawns on squares of the same color as an enemy bishop (entombment) or bisects the board such that enemy queenside pieces must traverse a single bottleneck square (e.g., d8 in Euwe-Najdorf, Game 58) to reach the kingside."
    }
  }
}
```

---

### 3.2 Minor-Piece Trade Scope-Delta Balancing (`BRON-STRAT-002`)

```json
{
  "spec_id": "BRON-STRAT-002",
  "title": "Strategic Candidate Balancing via Minor-Piece Trade and Structural Re-Indexing",
  "target_components": ["Comp 3"],
  "author_attribution": ["David Bronstein"],
  "source_evidence": [
    {
      "work": "Zurich International Chess Tournament, 1953",
      "game_reference": "Game 7: Stahlberg - Boleslavsky, Round 1",
      "pdf_pages": [29, 30],
      "moves": "24. Ng1 Nfd7 25. Bd4 Nb6 26. Bxg7 Kxg7 27. Rxd6 Nxc4 28. Rd1 Be6",
      "paraphrased_support": "Bronstein explains why White's centralized knight on d4—which simultaneously observes b5, c6, e6, and f5 while neutralizing Black's g7-bishop—cannot simply vacate d4 to win the d6-pawn until White has neutralized Black's counter-threats (...a3, ...Be6, ...f5). Once White trades off the dark-square bishops (26. Bxg7 Kxg7) and the c4/d6 pawns are exchanged, Bronstein notes that both sides must fundamentally adjust their strategies: Black's light-square bishop moves to e6 to take over the a2-g8 diagonal and replace the f7-pawn as king cover after ...f6; meanwhile, White must urgently breach this new defensive line, because if the initiative passes to Black, all of White's previously latent weaknesses (b3, d3, c3, f3, and the passive Bg2) become active targets."
    },
    {
      "work": "Zurich International Chess Tournament, 1953",
      "game_reference": "Game 12: Reshevsky - Petrosian, Round 2",
      "pdf_pages": [36, 37],
      "moves": "13... Ne4 (vs. 13... Bxf3 14. gxf3 Nh5) and 25... Re6 26. a4 Ne7 27. Bxe6 fxe6",
      "paraphrased_support": "At move 13, Bronstein evaluates the candidate minor-piece trade 13...Bxf3 14. gxf3 Nh5: while one of White's two bishops (Bb2) remains blocked by its own pawns, White can systematically regroup his remaining pieces (f4, Rf3, Qf2, Rae1, Bc1, e4) while Black's knights lack maneuvering room against the pawn barrier. Later, at move 25, Petrosian sacrifices the exchange (25...Re6) to trade off White's active light-square bishop and vacate e7 for his knight to reach d5—a trade that simultaneously activates his own g6-bishop (now unopposed) and blockades White's central pawns."
    },
    {
      "work": "Zurich International Chess Tournament, 1953",
      "game_reference": "Game 129: Euwe - Keres, Round 19",
      "pdf_pages": [233, 234],
      "moves": "16. Bxf6 Bxf6 17. Nxf6+ Nxf6 and 22. a3 (vs. 22. Rxe6! fxe6)",
      "paraphrased_support": "At move 16, White trades off Black's dark-square fianchettoed bishop, leaving Black without the key piece needed to fight White's passed d6-pawn. At move 22, Bronstein balances the position's competing motifs and shows that White should have played the exchange sacrifice 22. Rxe6! fxe6 to eliminate Black's only remaining active minor piece (the e6-bishop), which would fling open the 7th rank to Black's king and convert Black's solid f7-g6-h6 pawn triangle into weak isolated pawns on e6 and g6."
    },
    {
      "work": "Zurich International Chess Tournament, 1953",
      "game_reference": "Game 105: Bronstein - Gligoric, Round 15",
      "pdf_pages": [199],
      "moves": "41. Bxc5 dxc5 (vs. 41. Nf1!)",
      "paraphrased_support": "Bronstein critiques his own sealed move 41. Bxc5. Although trading the bishop for the knight gives White a protected passed d5-pawn, saddles Black with a weak blockaded c5-pawn, and opens a path for White's king to b5, it surrenders a 'good' dark-square bishop that was keeping Black's king out of g5. By playing 41. Nf1! first to activate the dormant g3-knight (via f1-h2-g4) while keeping the bishop on e3, White could have prevented Black's king from counterattacking before executing the Bxc5 trade."
    },
    {
      "work": "Zurich International Chess Tournament, 1953",
      "game_reference": "Game 55: Najdorf - Szabo, Round 8 & Game 1: Szabo - Geller, Round 1",
      "pdf_pages": [18, 101, 102],
      "moves": "Game 55: 6... Nxc3 7. bxc3 & 14... Bf3 15. Bxf3; Game 1: 8. Qc6 ... 11. Bxe7 Qxe7",
      "paraphrased_support": "In Game 1,Bronstein explains that trading off the opponent's dark-square bishop when enemy pawns stand on light squares weakens not only the dark squares (which White's pieces occupy) but also the light-square enemy pawns and pieces (which White's dark-squared pieces attack). In Game 55, trading off White's fianchettoed Bg2 (14...Bf3 15. Bxf3) leaves White's light squares and second rank permanently vulnerable to invasion by Black's queen (17...Qa6!)."
    }
  ],
  "source_derived_rule": {
    "preconditions": [
      "A candidate move proposes trading a minor piece (bishop for knight, bishop for bishop, or knight for knight) or an exchange sacrifice to eliminate a key minor piece.",
      "The board features asymmetric pawn structures, color-complex weaknesses, or a struggle for control of a central outpost square."
    ],
    "qualitative_logic": "Never evaluate a minor-piece trade solely by the nominal value of the two pieces removed from the board. Instead, re-evaluate the entire remaining ensemble after the trade: (1) Color-Complex Inversion: Removing a fianchettoed or same-colored bishop leaves the squares of that color undefended AND renders the opponent's pawns/pieces on the *opposite* color vulnerable to attack from the newly controlled squares (Game 1, p. 18); (2) Unopposed Counterpart Amplification: Trading one pair of bishops or sacrificing the exchange for a bishop dramatically increases the power of the remaining unopposed bishop or knight outpost (Game 12, p. 37; Game 129, p. 234); (3) Defensive Duty Re-Assignment: Removing a key defensive bishop or central knight forces remaining pieces (such as the other bishop or rooks) to assume new defensive duties (Game 7, p. 30), or allows an enemy king/piece to invade squares previously taboo (Game 105, p. 199).",
    "explicit_numerical_weights": "unknown",
    "notes_on_unknowns": "Bronstein explicitly rejects mechanical or external rule-based evaluations (such as automatically valuing the two bishops or devaluing doubled pawns without concrete context; see Preface p. 9 and Game 12 p. 36), relying instead on concrete multi-piece scope and role comparisons."
  },
  "proposed_engineering_interpretation": {
    "component_mapping": "Comp 3 (Strategic Candidate Plan Balancer)",
    "formalized_metric_name": "MinorPieceTradeEnsembleReindexer",
    "algorithmic_specification": {
      "counterpart_unopposed_multiplier": "When evaluating a trade removing Defender's minor piece p_def, recompute the dominance score of Attacker's remaining minor pieces that operate on the same color complex or guard the same central nexus.",
      "color_complex_duality_score": "Following Bronstein's Game 1 rule (p. 18), when Defender loses their bishop of color C_1 while their pawns are fixed on color C_2, assign a dual bonus: (a) mobility/outpost bonus for Attacker's pieces on C_1 squares, AND (b) target-vulnerability penalty to Defender's pawns/pieces on C_2 squares attackable from C_1 squares.",
      "premature_simplification_gate": "Before executing a favorable structural trade (such as Bxc5 in Game 105, p. 199), check if the trading piece is currently restricting an enemy king or piece invasion (e.g., Kf6-g5) while a friendly passive piece (e.g., Ng3) remains unimproved; if so, prioritize improving the worst-placed friendly piece before executing the trade."
    }
  }
}
```

---

## 4. Summary Verification Table: Source vs. Engineering Boundary

| Heuristic Dimension | Explicitly Supported in Source Texts (Tal / Bronstein) | Marked as `"unknown"` in Source | Proposed Engineering Interpretation (`Comp 2`–`Comp 4`) |
| :--- | :--- | :--- | :--- |
| **Local Force-Density (`Comp 2`, `Comp 4`)** | Sacrifices are justified when central open files/pawns cut off enemy queenside pieces (`Ra8`, `Bc8`, `Qb8`) while attacker's pieces converge on the king sector (Tal Game 32, Game 67; Bronstein Game 9, Game 28, Game 96). | Universal $2$-tempo cutoff rule or numeric force-density ratio threshold. | `TwoTempoKingSectorForceDensity`: Count attacking vs. defending units able to reach the king zone within $\le 2$ plies, discounting units blocked by line/pawn barriers. |
| **Emergency Exit Floor (`Comp 2`, `Comp 4`)** | Verifying a forced perpetual check, repetition, or material-regaining "reserve variation" before entering an incalculable sacrifice, and deferring risky sub-variations until the board position is reached (Tal Game 34, Game 36, Game 63, Game 68). | Invariant application (Tal notes occasions where he launched sacrifices purely intuitively or emotionally without a draw floor). | `LowerBoundPerpetualFloorCheck`: Approve speculative sacrifices ($\Delta \text{Mat} < -1.0$) if a forced $\text{Eval} = 0.0$ perpetual/repetition branch exists at depth $d_{\text{floor}}$. |
| **Defender Cognitive Tax (`Comp 4`)** | Choosing moves that force the opponent to find a series of unique ("only") defensive moves, exploiting clock pressure, avoiding standard positional landmarks, and targeting the opponent's psychological profile (Tal Game 2, Game 34, Game 37, Game 63; Bronstein Preface, Game 9). | Mathematical formula for cognitive load or time-pressure scaling coefficients. | `DefenderCognitiveTaxScore`: Rank candidates by the inverse of the defender's acceptable-reply ratio ("only-move" density) weighted by remaining clock time per move. |
| **Strategic Candidate Balancing (`Comp 3`)** | Auditing how a single pawn push (`12...c5?`, `19. b3?`, `25. f5`, `9. d6`) or minor-piece trade (`26. Bxg7`, `13...Bxf3`, `41. Bxc5`) alters the outposts, diagonals, defensive duties, and targets of every remaining piece on the board (Bronstein Game 1, Game 7, Game 12, Game 17, Game 42, Game 57, Game 105, Game 129). | Numerical evaluation coefficients (Bronstein explicitly notes in Game 129, p. 234 that numerical coefficients for such balancing do not exist in human practice). | `PawnPushPieceScopeDeltaVector` & `MinorPieceTradeEnsembleReindexer`: Compute per-piece mobility, outpost availability, and color-complex target vulnerability deltas across the entire remaining piece ensemble. |