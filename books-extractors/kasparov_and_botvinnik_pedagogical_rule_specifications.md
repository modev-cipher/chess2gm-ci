# Pedagogical Rule Specifications: Kasparov’s Time-Material-Quality Calculus & Botvinnik’s Tabiya Dual-Plan Architecture

## 1. Epistemic Framework & Source Traceability Constraints

This document extracts structured `PedagogicalRuleSpec` JSON specifications from Garry Kasparov’s *On My Great Predecessors* (Volumes I–IV), incorporating embedded analytical writings by Mikhail Botvinnik, Emanuel Lasker, Max Euwe, Vasily Smyslov, Mikhail Tal, Tigran Petrosian, Boris Spassky, David Bronstein, Paul Keres, Efim Geller, and Lev Polugayevsky.

To maintain strict adherence to source evidence:
1. **No Verbatim Copying:** All conceptual rules, positional criteria, and game annotations are synthesized into structured analytical specifications.
2. **Source vs. Engineering Separation:** Every `PedagogicalRuleSpec` object explicitly separates:
   - `source_derived_specification`: Rules, qualitative relationships, move sequences, and positional criteria explicitly attested in the text.
   - `unsupported_or_unknown_fields`: Quantitative thresholds, algorithmic weights, or formal search parameters not explicitly stated in the text (marked as `"unknown"`).
   - `proposed_engineering_interpretation`: Optional mathematical and algorithmic translations designed for chess engine or pedagogical system implementation, clearly isolated from historical source claims.

---

## 2. Kasparov’s Time-Material-Quality Calculus & Critical Moment Decay (`Comp 2` & `Comp 4`)

### 2.1 Analytical Synthesis of Source Principles

#### A. The Chess Triad: Material, Time, and Quality of Position (`Comp 2`)
In Volume II (Game 58, *Bronstein–Keres, Gothenburg Interzonal 1955*, pp. 180–184), Kasparov traces the historical evolution of dynamic compensation from Adolf Anderssen and Mikhail Chigorin to Alexander Alekhine, David Bronstein, and Mikhail Tal. He notes that Alekhine was the first to demonstrate that material superiority is merely one form of advantage and to systematically link the three foundational variables of chess: **Material**, **Time** (development and initiative), and **Quality of Position** (piece activity, structural integrity, and king safety).

Across Volumes I–IV, the text establishes two distinct regimes for sacrificing material:
1. **Dynamic / Time-Driven Sacrifices (Morphy, Alekhine, Bronstein, Tal, Spassky, Kasparov):**
   - **Pawn Sacrifice for Offensive Coordination:** In Volume II (Game 28, *Geller–Euwe, Zurich Candidates 1953*, pp. 96–100), White sacrifices the $c4$-pawn in the Sämisch Nimzo-Indian to build a kingside attack, reaching a position where White requires only **two tempi** ($\text{Rf4-h4}$ and $\text{Qh5}$) to create an unstoppable mating net, forcing Black to find an extraordinary central counter-blow ($16\dots\text{b5!!}$). In Volume II (Game 58, *Bronstein–Keres 1955*, p. 181), Kasparov explicitly states his personal valuation rule: an active knight established on $f5$ against an enemy king castled on $g8$ normally provides sufficient compensation for **one sacrificed pawn**; when combined with a kingside pawn weakening ($...h7\text{-}h6$) and two bishops aimed at the king, it justifies a subsequent piece sacrifice ($14.\text{Bxh6!!}$). Similarly, in Volume III (Game 46, *Kasparov–Petrosian, Tilburg 1981*, pp. 175–178), Kasparov sacrifices a queenside pawn ($18.\text{b4!?}$) specifically to gain several tempi to double heavy pieces on the open $b$- and $c$-files.
   - **Defender's Counter-Sacrifice for Time and Consolidation:** In Volume II (Game 73, *Tal–Botvinnik, World Championship Match 1960, Game 9*, pp. 227–231), after Tal sacrifices a knight for two pawns ($11.\text{Nxe6!?}$) to keep Black's king in the center, Botvinnik returns a third pawn ($16\dots\text{g6!?}$) "in the style of Capablanca" to buy the time needed to complete development, coordinate his knights, and force rook exchanges ($19\dots\text{Re7!}$).
2. **Positional / Quality-Driven Exchange Sacrifices (Petrosian, Botvinnik, Euwe):**
   - In Volume III (Game 2, *Reshevsky–Petrosian, Zurich Candidates 1953*, pp. 12–16; Game 3, *Tal–Petrosian, Riga 1958*, pp. 17–21; Game 4, *Petrosian–Gligoric, Varna Olympiad 1962*, pp. 21–22; Game 5, *Portisch–Petrosian, San Antonio 1972*, p. 22), Kasparov contrasts Alekhine’s and Tal’s sacrifices—where the **time factor** is paramount—with Petrosian’s positional exchange sacrifices ($25\dots\text{Re6!!}$, $31\dots\text{Rf4!!}$, $24\dots\text{Re5!!}$, and $19\dots\text{Rxe3!?}$ in Game 47, p. 180). Here, the exchange (worth roughly $1.5\text{–}2$ pawns in static material) is surrendered for **Quality of Position** where the time factor plays almost no role:
     - Elimination of the opponent's central pawn breakthrough ($e5\text{-}e6$).
     - Permanent occupation of an unassailable central knight outpost ($d5$, $e5$, or $c5$).
     - Unopposed bishop domination of a single color complex (light or dark squares).
     - Absence of open files for the opponent’s rooks, rendering the extra rook passive.

#### B. Critical Moment Decay (`Comp 4`)
Throughout Volumes I–IV, Kasparov and the annotated world champions repeatedly demonstrate that dynamic initiative is a perishable resource that peaks at a **critical moment** (or "decisive moment," as formulated by Gligoric in Volume III, p. 49). At the peak of an initiative or when holding a temporary dynamic spearhead:
- **Mandatory Forcing Calculation:** The attacker must calculate concrete, forcing continuations (line-opening pawn breaks, direct piece invasions, or tactical sacrifices) to breach the defender's coordination before the defender consolidates.
- **Mechanism of Decay:** Playing a routine, slow, or "general" prophylactic/preparatory move at the peak of the initiative—or prematurely hurrying to recover sacrificed material—wastes $1\text{–}2$ critical tempi. Because the attacker has usually incurred structural or material liabilities (e.g., a sacrificed pawn/piece, an exposed king, or overextended pawns) to build the initiative, a single slow move allows the defender to execute a consolidating resource (centralizing the queen, exchanging the key attacking piece, or erecting a blockade), causing the evaluation to decay abruptly from winning/advantageous to unclear or lost.
- **Canonical Source Examples of Critical Moment Decay:**
  - *Volume I, Game 6 (Paulsen–Morphy, 1857, pp. 34–35):* Paulsen delays $16.\text{Qa6!}$ by one tempo with the slow $16.\text{Ra2?}$, allowing Morphy's $16\dots\text{Rae8}$ and $17\dots\text{Qxf3!!}$.
  - *Volume II, Game 8 (Euwe–Alekhine, Zurich 1934, pp. 30–31):* At move 12, Euwe misses the tactical strike $12.\text{e4!}$ by playing the slow positional move $12.\text{b4?}$; at move 28, Euwe correctly rejects the slow $28.\text{Qc2}$ (which would allow $28\dots\text{Nd6!}$) in favor of the line-opening $28.\text{e4!}$, noting that the side with greater mobility must open new lines to prevent the advantage from evaporating.
  - *Volume II, Game 17 (Alekhine–Euwe, World Championship Match 1935, Game 25, p. 54):* After sacrificing two pawns for a lead in development, Alekhine plays the slow $15.\text{Bc2?}$ instead of the active $15.\text{Ne5}$ or $15.\text{Rfc1}$, losing a vital tempo and his compensation.
  - *Volume II, Game 29 (Euwe–Najdorf, Zurich 1953, pp. 101–104):* After establishing a spearhead pawn at $d6$ ($9.\text{d6!}$), White must launch an immediate kingside assault ($11.\text{Bd5!}$, $13.\text{h4!}$, $15.\text{g4!}$) while the $d6$-pawn still severs Black's flank communications; any slow backtracking leaves the $d6$-pawn doomed and Black's bishop pair dominant.
  - *Volume II, Game 126 (Fischer–Tal, Yugoslavia Candidates 1959, pp. 413–414):* With a crushing lead in development, Fischer hurries to regain his sacrificed pawn with $14.\text{Bxe4?!}$ (instead of $14.\text{Be3! Nc5 15.Qh5!}$), allowing Tal to consolidate and counterattack.
  - *Volume III, Game 45 (Kasparov–Petrosian, Moscow 1981, pp. 172–174):* At the peak of his attack, Kasparov plays the committal $32.\text{f5?!}$ (instead of $32.\text{fxe5!}$) and then the routine check $35.\text{Qf6+??}$ (instead of the pawn ram $35.\text{f6!}$), allowing Petrosian's consolidating $36\dots\text{Qe7!!}$ while White's rooks remain stranded on the queenside.
  - *Volume III, Game 46 (Kasparov–Petrosian, Tilburg 1981, pp. 175–178):* After sacrificing a pawn ($18.\text{b4!?}$) to gain several tempi for heavy-piece pressure, Kasparov reaches a peak attacking position at move 33 but plays the general move $33.\text{Bb4?}$ ("circumventing" rather than directly attacking Black's fortifications at $a6$, $b5$, and $d5$ via $33.\text{Na3! Bb6 34.Nc2! Ra8 35.Nb4 Qd6 36.Rb1!}$), allowing Petrosian to defend with $33\dots\text{Qe8!}$ and $35\dots\text{Kc6!!}$.
  - *Volume III, Game 85 (Kasparov–Spassky, Niksic 1983, pp. 319–321):* After Spassky's practical piece sacrifice ($11\dots\text{Bxg4!?}$), Kasparov repels Black's counterplay by move 18, but at move 19 plays the general move $19.\text{e5?}$ without calculating the forcing mating sequence $19.\text{Rdh2! e5 20.Rh7! exd4 21.Rxg7+!}$, allowing Spassky to counterattack with $19\dots\text{Ne7!}$ and $20\dots\text{c5!}$.

---

### 2.2 Structured JSON Specification: `Comp 2` & `Comp 4`

```json
[
  {
    "spec_id": "COMP_2_TIME_MATERIAL_QUALITY_CALCULUS",
    "title": "Kasparov's Time-Material-Quality Triad & Exchange-Rate Calculus",
    "primary_authors_referenced": [
      "Garry Kasparov",
      "Alexander Alekhine",
      "David Bronstein",
      "Mikhail Tal",
      "Tigran Petrosian",
      "Mikhail Botvinnik",
      "Max Euwe",
      "Boris Spassky",
      "Robert James Fischer"
    ],
    "source_citations": [
      "Vol. I, p. 34-36 (Game 6 Paulsen-Morphy; Game 7 Schulten-Morphy)",
      "Vol. I, p. 43-44 (Morphy's 3 Opening Principles & Lasker's Energy Rule)",
      "Vol. II, p. 96-100 (Game 28 Geller-Euwe, Zurich 1953)",
      "Vol. II, p. 101-106 (Game 29 Euwe-Najdorf, Zurich 1953)",
      "Vol. II, p. 180-184 (Game 58 Bronstein-Keres, Gothenburg 1955 - Explicit Triad Formulation)",
      "Vol. II, p. 227-231 (Game 73 Tal-Botvinnik, Moscow 1960, Game 9)",
      "Vol. III, p. 12-22 (Games 2-5 Petrosian's Positional Exchange Sacrifice)",
      "Vol. III, p. 175-178 (Game 46 Kasparov-Petrosian, Tilburg 1981)",
      "Vol. III, p. 178-180 (Game 47 Polugayevsky-Petrosian, Moscow 1983)",
      "Vol. IV, p. 213-216 (Game 46 D. Byrne-Fischer, New York 1956)",
      "Vol. IV, p. 418-421 (Game 102 Fischer-Petrosian, Buenos Aires 1971, Game 7)"
    ],
    "source_derived_specification": {
      "core_triad_definition": "Material advantage is only one component of evaluation; a player must continuously balance Material, Time (lead in development, tempo, initiative), and Quality of Position (piece mobility, outpost control, pawn structure, king safety).",
      "sacrifice_regimes": {
        "regime_1_dynamic_time_sacrifice": {
          "material_invested": "1 to 2 pawns, or the exchange / minor piece in open/semi-open positions",
          "required_compensation_conditions": [
            "Gaining direct offensive tempi to bring heavy pieces to open files (e-, f-, g-, h-, or b/c-files) or seizing key diagonals before the defender completes development.",
            "Keeping the enemy king uncastled in the center or stripping the castled king's pawn shelter (e.g., after ...h7-h6 or ...g7-g6).",
            "Severing communications between the defender's queenside and kingside armies (e.g., via a wedge pawn on d6 or e5).",
            "Explicit Kasparov 1-Pawn Benchmark (Vol. II, p. 181): An active knight established on f5 against a king castled on g8 normally compensates for 1 pawn; when combined with a weakened kingside (...h6) and two attacking bishops, a further piece sacrifice on h6 is justified."
          ],
          "defender_counter_sacrifice_rule": "When subjected to a dangerous attack for sacrificed material, the defender should return 1 pawn (or the exchange) to gain 1-2 consolidating tempi, complete development, coordinate minor pieces, and force the exchange of attacking rooks or queens (Vol. II, p. 229, Botvinnik's 16...g6!? and 19...Re7!)."
        },
        "regime_2_positional_quality_sacrifice": {
          "material_invested": "The Exchange (Rook for Knight or Bishop), occasionally accompanied by 0 to 1 pawn",
          "time_factor_dependency": "Low / negligible (compensation is long-term and structural rather than tempo-dependent).",
          "required_compensation_conditions": [
            "Elimination or permanent blockade of the opponent's central pawn breakthrough (e.g., stopping e5-e6).",
            "Establishment of an unassailable ('eternal') minor-piece outpost on a central square (d5, e5, c5, or d6) supported by pawns.",
            "Unopposed domination of a single color complex (light or dark squares) by the remaining bishop and knight.",
            "Closed or semi-closed file structure that deprives the opponent's rooks of open invasion files and targets.",
            "Creation of structural targets or king-shelter weaknesses in the opponent's camp if the opponent attempts to break the blockade."
          ]
        }
      }
    },
    "unsupported_or_unknown_fields": {
      "exact_numeric_tempo_to_centipawn_ratio": "unknown (the text notes qualitative benchmarks such as 'two moves to switch queen and rook to the h-file' or 'several precious tempi', but does not define a fixed numeric centipawn formula per tempo)",
      "algorithmic_search_pruning_threshold": "unknown",
      "exact_decay_half_life_in_plies": "unknown"
    },
    "proposed_engineering_interpretation": {
      "note": "Engineering formalization for heuristic evaluation functions; not explicitly stated as mathematical formulas in the source text.",
      "dynamic_calculus_formula": "Delta_Eval = Delta_Material + (w_time * Delta_Offensive_Tempi * Open_Line_Multiplier) + (w_quality * Outpost_And_Complex_Control)",
      "pawn_sacrifice_trigger": "Approve 1-pawn sacrifice (Delta_Material = -1.0) if Attacker gains >= 2.0 effective offensive tempi (e.g., Knight on f5 + Bishop battery + open file) AND Defender_King_Safety_Index < threshold.",
      "petrosian_exchange_sacrifice_trigger": "Approve Exchange sacrifice (Delta_Material = -1.75) if Open_Files_For_Opponent_Rooks == 0 AND Central_Outpost_Permanence (d5/e5/c5) == True AND Color_Complex_Control_Ratio >= 0.70."
    }
  },
  {
    "spec_id": "COMP_4_CRITICAL_MOMENT_DECAY",
    "title": "Critical Moment Decay & Mandatory Forcing Calculation Rule",
    "primary_authors_referenced": [
      "Garry Kasparov",
      "Svetozar Gligoric",
      "Mikhail Botvinnik",
      "Max Euwe",
      "Mikhail Tal",
      "Boris Spassky"
    ],
    "source_citations": [
      "Vol. I, p. 34-35 (Game 6 Paulsen-Morphy, New York 1857)",
      "Vol. II, p. 30-31 (Game 8 Euwe-Alekhine, Zurich 1934)",
      "Vol. II, p. 53-54 (Game 17 Alekhine-Euwe, World Championship 1935, Game 25)",
      "Vol. II, p. 188-191 (Game 60 Bronstein-Ljubojevic, Petropolis 1973)",
      "Vol. II, p. 412-415 (Game 126 Fischer-Tal, Yugoslavia Candidates 1959)",
      "Vol. II, p. 426-431 (Game 129 Tal-Botvinnik, Moscow 1960, Game 11)",
      "Vol. III, p. 48-49 (Gligoric's Principle of the Decisive Moment)",
      "Vol. III, p. 170-174 (Game 45 Kasparov-Petrosian, Moscow 1981)",
      "Vol. III, p. 175-178 (Game 46 Kasparov-Petrosian, Tilburg 1981)",
      "Vol. III, p. 318-321 (Game 85 Kasparov-Spassky, Niksic 1983)"
    ],
    "source_derived_specification": {
      "preconditions_identifying_peak_initiative": [
        "Attacker possesses maximum piece concentration and mobility directed at the enemy king or critical central/flank weak points.",
        "Attacker has previously invested material (1-2 pawns or a piece) or accepted structural compromises (weakened queenside pawns, advanced king shelter, or a cut-off spearhead pawn like d6) to generate the initiative.",
        "Defender's pieces are temporarily uncoordinated, pinned, or cut off from the main theater of action."
      ],
      "mandatory_action_rule": "At the peak of the initiative (the critical moment), the attacker MUST abandon play 'on general grounds' and calculate concrete, forcing continuations (direct pawn rams such as e4!/f6!, line-opening sacrifices, or direct attacks on the defender's key blockading pieces) to break the defense before the defender regroups.",
      "failure_mode_slow_move_decay": {
        "trigger": "Attacker plays a slow, routine, prophylactic, or 'circumventing' move (e.g., 16.Ra2?, 15.Bc2?, 19.Ke2?, 32.f5?!/35.Qf6+??, 33.Bb4?, 19.e5?) or prematurely cashes in to recover a sacrificed pawn (14.Bxe4?!).",
        "consequence": "The defender gains 1-2 consolidating tempi to execute a single stabilizing move (e.g., centralizing the queen with 36...Qe7!! or 19...Qc5!, advancing the king with 35...Kc6!!, or counter-striking in the center with ...c5! / ...d5!), which neutralizes the attacking battery and exposes the attacker's underlying material or structural liabilities."
      }
    },
    "unsupported_or_unknown_fields": {
      "exact_ply_window_before_decay": "unknown (case-dependent in the text, typically 1 to 2 moves/tempi in the cited games)",
      "numeric_evaluation_drop_threshold": "unknown"
    },
    "proposed_engineering_interpretation": {
      "note": "Algorithmic search directive derived from Kasparov's qualitative diagnosis.",
      "critical_moment_detector": "Trigger Critical_Moment_State when Initiative_Score >= Peak_Threshold AND (Material_Balance < 0 OR Structural_Liability_Count > 0).",
      "search_policy_override": "When Critical_Moment_State == True, penalize non-forcing / quiet 'general' moves that do not create an immediate tactical threat or demolish a key defensive outpost; extend forcing calculation depth for pawn breaks, piece sacrifices, and direct anti-blockade maneuvers."
    }
  }
]
```

---

## 3. Botvinnik’s Tabiya Dual-Plan Architecture ("Coiled Spring" vs. "Swift Strike") (`Comp 3` & `Comp 5`)

### 3.1 Analytical Synthesis of Source Principles

In Volume II (Introduction, pp. 7–8, and Chapter 2, *Mikhail Moiseevich the Sixth*, pp. 111–262), Kasparov explains that Botvinnik accomplished the second major revolution in chess history (after Steinitz and before Fischer) by linking opening *tabiyas* (standard starting middlegame positions defined by a specific pawn skeleton) directly to contrasting middlegame execution plans.

Across the four volumes, the choice between a **"Coiled Spring" plan** (slow prophylactic restriction, maneuvering, outpost occupation, and endgame squeeze) and a **"Swift Strike" plan** (abrupt flank pawn storm, central breakthrough, or piece sacrifice against the king) is governed by explicit structural and dynamic criteria across five canonical middlegame pawn skeletons:

#### 1. The Carlsbad Pawn Skeleton (QGD Exchange: White pawns `d4, e3` vs. Black pawns `c6, d5`; open `c`-file)
- **Plan A — "Coiled Spring" (Queenside Minority Attack & Central Restriction):**
  - *Structural Criteria:* Black has castled kingside and solidly defended the kingside dark squares (`...Nf6`, `...Be7`, `...Nbd7-f8`) without wasting tempi on the flanks.
  - *Execution:* White castles kingside (`0-0`), places rooks on `c1`/`b1` and `d1`/`e1`, and advances `b2-b4`, `a2-a4`, `b4-b5` to create a chronic weakness at `c6` or `d5` (or induce `...c6-c5`, isolating the $d5$-pawn). Alternatively, in the `Bf4` / `Bg5` systems, White restricts Black's pieces (`Kf1-g2`, `f2-f3`, `Be5`) and transitions into a superior endgame (*Botvinnik–Petrosian, 1963, Game 14*, Vol. II, pp. 222–224; *Reshevsky–Capablanca, Margate 1935*, Vol. IV, pp. 16–20).
- **Plan B — "Swift Strike" (Direct Kingside / Central Assault):**
  - *Structural Criteria:*
    1. Black wastes a tempo on the queenside (e.g., `6...a6` in *Botvinnik–Alatortsev, Leningrad 1934*, Vol. II, pp. 219–220) or prematurely moves the bishop to `f5`/`d6` (`6...Bf5` in *Botvinnik–Petrosian 1963*, Vol. II, p. 222; `11...Bd6?` in *Botvinnik–Keres, Moscow 1952*, Vol. II, pp. 141–143).
    2. Black surrenders control of the `e4` and `f5` squares (e.g., by exchanging on $f5$: `18...Bxf5?! 19.Bxf5` in *Botvinnik–Keres 1952*).
    3. White employs the `Nge2` setup or `h2-h3` + `Bf4-h2` + `0-0-0` (*Portisch–Larsen, Rotterdam 1977*, Vol. III, pp. 160–165).
  - *Execution:* White abandons the minority attack and either strikes immediately on the flank with `g2-g4!` (driving away the `f6`-knight and attacking along the $g$- and $h$-files after `0-0-0`), or executes a central-kingside breakthrough with `f2-f3!`, `Ng3-f5!`, and `e3-e4-e5!`, opening diagonals and files against the black king.
  - *Reversed Carlsbad Counter-Plan for Black (Petrosian/Kasparov):* If Black exchanges light-squared bishops (`...Bf5xd3`), establishes a sentry knight on `d6` (`...Ne4-d6`), and plays `...a7-a6` to freeze White's `b2-b4-b5` minority attack, Black initiates a kingside pawn-and-piece assault (`...Qg5`, `...h5`, `...Re7-g7`, `...f6`, `...g5-g4!`) (*Bobotsov–Petrosian, 1968* and *Portisch–Kasparov, 1989*, Vol. III, pp. 166–170).

#### 2. The Isolated Queen's Pawn (IQP) Skeleton (White `d4`-isolani vs. Black `e6, b6/a6`)
- **Plan A — "Coiled Spring" (Positional Outpost Siege & Endgame Transition):**
  - *Structural Criteria:* Black's kingside is securely defended (e.g., knight on `f6`, bishop on `e7`/`f6`), or Black has allowed early piece exchanges (`...Nxd5! exd5`) that fix the pawn structure symmetrically on the $d$-file while leaving Black with a passive light-squared bishop and vulnerable $c$-file.
  - *Execution:* White uses the $d4$-pawn to control `c5` and `e5`, exchanges off Black's active defenders (`Bb5-f4xd6`), seizes the $c$-file (`Rac1-c7`), and fixes Black's kingside pawns (`h2-h4!`) to win the endgame (*Botvinnik–Alekhine, AVRO 1938*, Vol. II, pp. 122–125). Alternatively, if Black delays `...cxd4` and plays `...a6?!`, White omits `Rc1` and launches a queenside space clamp with `c4-c5!` and `b2-b4` (*Botvinnik–Yurev, 1927/28*, cited in Vol. II, p. 119).
- **Plan B — "Swift Strike" (Kingside Battering-Ram `f4-f5!` or Central `d4-d5!` Explosion):**
  - *Structural Criteria:*
    1. Black fails to simplify minor pieces via `...Nfd5` and instead congests pieces on the queenside (`...Nb6-d5-b4` in *Botvinnik–Vidmar, Nottingham 1936*, Vol. II, pp. 119–120).
    2. Black leaves the `e6`-pawn or $c8$-rook undefended (e.g., playing `...Rc8` before `...g6` in *Smyslov–Karpov 1971*, Vol. II, p. 371, and *Portisch–Karpov 1975*, Vol. III, p. 151; or leaving the bishop on `b4` in *Keres–Geller 1962*, Vol. II, p. 152).
  - *Execution:* White leaps with the knight to `e5`, transfers the queen to the kingside (`Qd3-h3`), and rams with `f2-f4-f5!` (sacrificing on `f7`), or liquidates the isolani with the explosive `d4-d5!` breakthrough to open the $d$- and $e$-files and diagonals (`Bb2`, `Bd3`/`Bc4`) directly against Black's king.

#### 3. The Nimzo-Indian Doubled $c$-Pawn Skeleton (Botvinnik / Sämisch System: White `c3, c4, d4, e3, f3` vs. Black `c5, d5/d6, e6`)
- **Plan A — "Coiled Spring" (Central-Kingside Expansion under Queenside Blockade):**
  - *Structural Criteria:* Black blocks the center and queenside (`...d5`, `...c5-c4`) and maneuvers `...Na5-b3` to capture White's $a4$-pawn, assuming White's center is immobilized.
  - *Execution:* White ignores the loss of the $a4$-pawn, coils his pieces behind the center (`Qc2`, `Rae1`, `Ng3`, `f2-f3`), and uncoils with `e3-e4-e5!` and `f4-f5!`, transforming the central pawn roller and dark-squared bishop into a mating attack (*Botvinnik–Capablanca, AVRO 1938*, Vol. II, pp. 125–129; *Euwe–Denker, Groningen 1946*, Vol. II, pp. 91–93).
- **Plan B — "Swift Strike" (Immediate Pawn-Sacrifice Assault or Flank `g2-g4!`):**
  - *Structural Criteria:* Black delays castling or weakens the kingside (`...Ba6`, `...Bxf1 Kxf1`), or captures the $c4$-pawn while White's center is still fluid.
  - *Execution:* White strikes immediately on the flank with `g2-g4-g5!` and `h2-h4-h5!` to dislodge the `f6`-knight before Black castles (*Botvinnik–Smyslov, 1954, Game 2*, Vol. II, pp. 220–221; *Botvinnik–Tal, 1961, Game 7*, Vol. II, pp. 232–235), or sacrifices the $c4$-pawn for an immediate `e3-e4`, `f4-f5`, `Rf4-h4` piece assault (*Geller–Euwe, Zurich 1953*, Vol. II, pp. 96–100; *Bronstein–Keres, Gothenburg 1955*, Vol. II, pp. 180–184).
  - *Black's Prophylactic Counter-Architecture (Capablanca/Smyslov/Euwe):* Black retreats `...Ne8!`, answers `f2-f4` with the blockading `...f7-f5!`, keeping the kingside closed to blunt White's two bishops while besieging the $c4$-pawn (`...Nc6-a5`, `...Ba6`, `...Rc8`), or strikes at the base of White's center with `...b6-b5!!` and `...Qb6` (*Geller–Smyslov, Zurich 1953 & Amsterdam 1956*, Vol. II, pp. 289–295).

#### 4. The Closed Sicilian / Botvinnik English Skeleton (`c4-d3-e4` vs. `c5-d6-e5`)
- **Plan A — "Coiled Spring" (Prophylactic Central Clamp & Queenside Expansion):**
  - *Structural Criteria:* The center remains open to piece occupation (`d4`/`d5`), and neither side has overextended their kingside pawns.
  - *Execution:* Preparing `a2-a3`, `Rb1`, `b2-b4` (or `Nd5 Nxd5 exd5` followed by `f2-f4` / `...f7-f5`) to gain space on the queenside while maintaining tight control over the central `d4`/`d5` squares (*Botvinnik–Smyslov, 1957, Game 1*, Vol. II, pp. 349–351; *Smyslov–Liberzon, 1968*, Vol. II, pp. 366–368).
- **Plan B — "Swift Strike" (Botvinnik's Systematic Kingside Demolition):**
  - *Structural Criteria:* The opponent plays passively in the center (e.g., `Nge2` and `c3` allowing `...Nxd5 exd5 Ne7` in *Smyslov–Botvinnik, 1954, Game 15*, Vol. II, pp. 346–348) or allows the light-squared bishops to be traded (`Nc3-d5`, `Be3` vs `...Be6`, `...Qd7`, `...Rf7`, `...Raf8` in *Benko–Botvinnik, Monte Carlo 1968*, Vol. II, pp. 248–251).
  - *Execution (Botvinnik's 4-Step Algorithm, Vol. II, p. 249):*
    1. Double rooks on the $f$-file (`...Rf7`, `...Raf8`) and exchange pawns on $e4$ (`...fxe4 dxe4`) after retreating `...Nc8!` so `...Nf5` is threatened.
    2. Exchange light-squared bishops via `...Bh3xh2` to weaken the $e4$-pawn and expose the enemy king.
    3. Exchange pawns on $f4$ (`...exf4 gxf4`), forcing the opponent to recapture with the $g$-pawn and expose the king.
    4. Place a rook on the $e$-file (`...Re8!`) to tie down the defender's knight (`Ng3`), and launch the `...h7-h5-h4!` battering-ram to shatter the king's shelter.

#### 5. The King's Indian Skeleton (`d4-c4-e4` vs. `d6-e5`)
- **Plan A — "Coiled Spring" (Prophylactic Restriction & Dark-Square Blockade):**
  - *For Black (Bronstein's Fianchetto KID):* When White fianchettoes (`g3`, `Bg2`, `b3`, `Bb2`), Black avoids premature central concessions, establishes a knight at `c5`, advances `...a5-a4` to create a target at `b3`, places rooks at `e8` and `a8`, and maneuvers `...Nfd7-f8-e6`, creating a "coiled spring" where any pawn advance by White creates fatal weaknesses (*Pachman–Bronstein 1946*, Vol. II, pp. 165–167).
  - *For White (Petrosian's `Bg5` System & Gligoric/Stein `...a5!` System):* White locks the center with `d4-d5` and pins `f6` with `Bg5` to delay `...f7-f5`. When Black eventually forces `...f7-f5` at the cost of structural weaknesses (`...h6`, `...g5`), White extinguishes Black's dynamic piece activity (exchanging the `e5`-knight and dark-squared bishops) and exploits the residual holes at `e4`, `f5`, and `c5` (*Petrosian–Suetin 1954*, *Petrosian–Pilnik 1956*, *Petrosian–Yukhtman 1959*, Vol. III, pp. 23–33).
- **Plan B — "Swift Strike" (Mutual Flank Storms & Piece Sacrifices):**
  - *Structural Criteria:* Closed center (`d5` vs `d6-e5`) with opposite-side or committed kings (Sämisch `f3`, `Be3`, `Qd2`, `g4` or Classical Mar del Plata `Ne1-d3`, `f3`, `c4-c5`).
  - *Execution:* Immediate pawn-and-piece storms (`g2-g4`, `h2-h4-h5` vs `...f7-f5-f4`, `...g6-g5-g4`, `...Nh5-g3+` or Gligoric's `11...h5!` and `12...b5!`), or Euwe's central wedge sacrifice `d5-d6!` + `Bd5!` to sever flank communications and mate the king before the $d6$-pawn falls (*Euwe–Najdorf, Zurich 1953*, Vol. II, pp. 101–106; *Krogius–Stein 1960*, Vol. III, pp. 219–222; *Ivanchuk–Kasparov 1996*, Vol. III, pp. 39–41).

---

### 3.2 Structured JSON Specification: `Comp 3` & `Comp 5`

```json
[
  {
    "spec_id": "COMP_3_TABIYA_STRUCTURAL_CRITERIA",
    "title": "Botvinnik's Tabiya Structural Classification & Plan-Selection Criteria",
    "primary_authors_referenced": [
      "Mikhail Botvinnik",
      "Garry Kasparov",
      "Vasily Smyslov",
      "Tigran Petrosian",
      "David Bronstein",
      "Efim Geller",
      "Svetozar Gligoric",
      "Leonid Stein"
    ],
    "source_citations": [
      "Vol. II, p. 7-8 (Introduction: Botvinnik's Opening-to-Middlegame Tabiya Revolution)",
      "Vol. II, p. 119-125 (Games 35-36 Botvinnik-Vidmar & Botvinnik-Alekhine: IQP Dual Plans)",
      "Vol. II, p. 125-129 (Game 37 Botvinnik-Capablanca: Nimzo-Indian Central Expansion)",
      "Vol. II, p. 141-143 (Game 43 Botvinnik-Keres: Carlsbad Hybrid & Plan Switch)",
      "Vol. II, p. 165-168 (Games 51-52 Pachman-Bronstein & Zita-Bronstein: KID 'Coiled Spring')",
      "Vol. II, p. 219-224 (Games 69-71 Botvinnik's g2-g4! in Closed Games)",
      "Vol. II, p. 248-251 (Game 79 Benko-Botvinnik: Closed Sicilian/English 4-Step Algorithm)",
      "Vol. II, p. 346-348 (Game 108 Smyslov-Botvinnik: Closed Sicilian Restriction & Strike)",
      "Vol. III, p. 23-33 (Games 6-9 Petrosian's Prophylactic Systems)",
      "Vol. III, p. 39-41 (Game 11 Ivanchuk-Kasparov: Gligoric's ...h5! & ...b5! in Sämisch KID)",
      "Vol. III, p. 166-170 (Games 43-44 Bobotsov-Petrosian & Portisch-Kasparov: Reversed Carlsbad)",
      "Vol. IV, p. 16-20 (Game 2 Reshevsky-Capablanca, Margate 1935)"
    ],
    "source_derived_specification": {
      "core_architectural_principle": "Opening preparation and middlegame planning must be linked through canonical tabiyas defined by their pawn skeletons. Each pawn skeleton supports two contrasting dynamic execution plans—slow prophylactic restriction ('Coiled Spring') vs. abrupt flank or central assault ('Swift Strike')—selected according to specific structural and tempo triggers.",
      "tabiya_catalog": [
        {
          "tabiya_name": "Carlsbad Pawn Skeleton (QGD Exchange)",
          "pawn_structure": "White pawns on d4, e3 (f2/f3); Black pawns on c6, d5 (f7); semi-open c-file for White, semi-open e-file for Black.",
          "coiled_spring_triggers": [
            "Black defends the kingside solidly (...Be7, ...Nf6, ...Nbd7-f8) without losing tempi on non-essential flank moves.",
            "Black maintains control over the e4- and f5-squares."
          ],
          "swift_strike_triggers": [
            "Black wastes a tempo on the queenside (e.g., an early ...a7-a6 before castling or before White commits to the minority attack) or misplaces the bishop on d6/f5.",
            "Black exchanges on f5 (...Bxf5 exf5), surrendering control of the e4-outpost and opening the e-file.",
            "White adopts the Nge2 + 0-0 hybrid setup or delays castling to launch g2-g4!"
          ]
        },
        {
          "tabiya_name": "Isolated Queen's Pawn (IQP) Skeleton",
          "pawn_structure": "White isolated pawn on d4; Black pawns on e6 and b6/a6; open c- and e-files.",
          "coiled_spring_triggers": [
            "Pieces are partially simplified (e.g., knights or queens exchanged), reducing direct mating potential against the black king.",
            "Black's light-squared bishop is hemmed in on c8/d7/b7 and the c-file is open for White's rooks (Rc1-c7).",
            "Black delays ...cxd4 and plays ...a6?!, allowing White to play c4-c5! and b2-b4-b5."
          ],
          "swift_strike_triggers": [
            "Black fails to simplify minor pieces via ...Nfd5, allowing White to establish a knight on e5 and transfer the queen to h3.",
            "Black leaves the e6-pawn or c8-rook vulnerable to the central d4-d5! sacrifice/breakthrough.",
            "Black's king shelter is weakened or Black's minor pieces are deflected to the queenside (e.g., ...Na5 or ...Bb4)."
          ]
        },
        {
          "tabiya_name": "Nimzo-Indian Doubled c-Pawn Skeleton (Botvinnik / Sämisch System)",
          "pawn_structure": "White pawns on c3, c4, d4, e3, f3; Black pawns on c5, d5 (or d6), e6.",
          "coiled_spring_triggers": [
            "For White: Black closes the queenside with ...c5-c4 and maneuvers ...Na5-b3 to win the a4-pawn, leaving the center closed; White coils pieces (Qc2, Rae1, Ng3, f3) to prepare the central e3-e4-e5 and f4-f5 roller.",
            "For Black: Black retreats ...Ne8! and meets f2-f4 with ...f7-f5!, keeping the kingside closed to blunt White's bishop pair while methodically besieging the weak c4-pawn (...Ba6, ...Nc6-a5, ...Rc8)."
          ],
          "swift_strike_triggers": [
            "For White: Black delays castling, exchanges dark-squared bishops (...Bxf1 Kxf1), or captures on c4 while the center is open, triggering immediate g2-g4!, Bg5!, or a piece sacrifice on h6.",
            "For Black: White overextends on the kingside (Rf4-h4) while leaving the d4-pawn and g1-a7 diagonal vulnerable to ...b6-b5!! and ...Qb6."
          ]
        },
        {
          "tabiya_name": "Closed Sicilian / Botvinnik English Skeleton",
          "pawn_structure": "Symmetrical or semi-closed central pawn wedges: White c4-d3-e4 (or e4-d3-f4) vs. Black c5-d6-e5 (or c5-d6-e6).",
          "coiled_spring_triggers": [
            "Central d4/d5 squares remain contested by pieces; White prepares a2-a3, Rb1, b2-b4-b5 (or Black prepares ...Ne8-c7, ...Rb8, ...b5) for a slow flank squeeze."
          ],
          "swift_strike_triggers": [
            "One side exchanges knights on d5/d4, locking the center, and trades off the defender's fianchettoed bishop (...Bh3xh2 or Bh6xg7).",
            "Heavy pieces are doubled on the f-file, enabling the systematic exchange of e- and f-pawns followed by ...h5-h4! (or f4-f5 and g4-g5)."
          ]
        },
        {
          "tabiya_name": "King's Indian Defense Skeleton (Fianchetto, Petrosian, & Sämisch)",
          "pawn_structure": "White pawns on c4, d5, e4; Black pawns on c6/c5, d6, e5, g6.",
          "coiled_spring_triggers": [
            "In the Fianchetto KID (g3/Bg2): Black establishes ...Nc5, ...a5-a4, ...Re8, ...Qb6, and ...Nfd7-f8, waiting for White to weaken squares before striking tactically at a1/b3/f2.",
            "In the Petrosian Variation (Bg5): White pins f6 to provoke ...h6 and ...g5, then exchanges Black's active e5-knight to leave Black with immobilized hanging/isolated pawns and weak light squares (e4, f5)."
          ],
          "swift_strike_triggers": [
            "In the Sämisch (f3, Be3, Qd2, g4): White launches a direct h2-h4-h5 and g4-g5 mating attack (or d5-d6! spearhead sacrifice), while Black counters with Gligoric's ...h7-h5! and ...b7-b5! or Stein's ...c7-c6! and ...b7-b5! counterattack across the whole board."
          ]
        }
      ]
    },
    "unsupported_or_unknown_fields": {
      "automated_pawn_skeleton_hash_table": "unknown",
      "quantitative_space_advantage_threshold": "unknown"
    },
    "proposed_engineering_interpretation": {
      "note": "State-machine mapping for engine/coaching plan selection.",
      "skeleton_classifier": "Classify board state by central pawn bitboard signature (Carlsbad, IQP, Nimzo_Doubled_C, Closed_Sicilian_Wedge, KID_Locked_Center).",
      "plan_selector_policy": "Evaluate opponent's tempo expenditure and king shelter integrity: if Opponent_Flank_Tempo_Loss >= 1 OR Key_Defensive_Square_Control (e4/f5/e6) == Lost, switch active plan from Coiled_Spring_Restriction to Swift_Strike_Assault."
    }
  },
  {
    "spec_id": "COMP_5_DUAL_PLAN_EXECUTION_MECHANICS",
    "title": "Execution Mechanics of 'Coiled Spring' vs. 'Swift Strike'",
    "primary_authors_referenced": [
      "Mikhail Botvinnik",
      "Garry Kasparov",
      "Tigran Petrosian",
      "David Bronstein",
      "Vasily Smyslov",
      "Boris Spassky"
    ],
    "source_citations": [
      "Vol. II, p. 11 (Game 1 Euwe-Réti, 1920 - 'compressed spring' center break)",
      "Vol. II, p. 101-102 (Game 29 Euwe-Najdorf, 1953 - 'swift attack' while d6-pawn lives)",
      "Vol. II, p. 141-143 (Game 43 Botvinnik-Keres, 1952)",
      "Vol. II, p. 165-167 (Game 51 Pachman-Bronstein, 1946 - 'coiled spring' formulation)",
      "Vol. II, p. 219-224 (Games 69-71 Botvinnik's g2-g4! attacks)",
      "Vol. II, p. 248-251 (Game 79 Benko-Botvinnik, 1968)",
      "Vol. II, p. 419 (Game 127 Tal-Botvinnik, 1960 - 'white pieces uncoil like a compressed spring')",
      "Vol. III, p. 23-30 (Games 6-7 Petrosian-Suetin & Petrosian-Pilnik)",
      "Vol. III, p. 55-64 (Games 15-16 Petrosian-Botvinnik, 1963, Games 5 & 15)"
    ],
    "source_derived_specification": {
      "coiled_spring_execution_protocol": {
        "definition": "A multi-stage prophylactic and maneuvering strategy that restricts the opponent's active counterplay, accumulates small long-term advantages, and prepares a decisive central or flank release once maximal piece coordination is achieved.",
        "operational_steps": [
          "Step 1 (Prophylactic Suppression): Identify and neutralize the opponent's primary dynamic counter-idea (e.g., pinning f6 with Bg5 against ...f7-f5; playing a2-a4/a5 to halt ...b7-b5; or retreating Re1!! in Petrosian-Pilnik, Vol. III, p. 29, to overprotect e4 and f2 before advancing on the queenside).",
          "Step 2 (Piece Optimization & Latent Energy Accumulation): Place rooks and bishops on concealed X-ray lines (even on their original squares, such as Ra8 and Bc8 in Pachman-Bronstein, Vol. II, p. 167, or Rab1 in Botvinnik-Keres, Vol. II, p. 141) while maneuvering knights to optimal blockading outposts (d4, d5, c5, e5, or d6).",
          "Step 3 (Creation of a Second Weakness): Once the opponent is tied down defending the primary structural target (e.g., the isolated e6-pawn in Petrosian-Botvinnik, Vol. III, p. 55-63), open a second front on the opposite wing (e.g., b3-b4-b5 or a4-a5) to overload the defender's piece coordination.",
          "Step 4 (The Uncoiling Release): Execute a sudden central pawn break (d3-d4!, e3-e4!, f4-f5!) or tactical exchange sacrifice (Rxa1!, Re6!!) when the opponent's pieces are maximally constricted."
        ]
      },
      "swift_strike_execution_protocol": {
        "definition": "An abrupt, forcing offensive launched on the flank or in the center to exploit a temporary lead in development, an uncastled enemy king, or a tactical coordination flaw before the opponent can consolidate.",
        "operational_steps": [
          "Step 1 (Immediate Target Fixation): Strike at the defender's key coordinating piece or king shelter without preparatory castling if time is of the essence (e.g., Botvinnik's g2-g4! against Nf6/Bf5 in Vol. II, p. 220-222; Euwe's d5-d6! and Bd5! in Vol. II, p. 101-102).",
          "Step 2 (Line-Clearance Sacrifices): Offer 1-2 pawns (or an exchange/piece) to rip open files and diagonals leading to the enemy king (e.g., e3-e4-e5 and f4-f5!; d4-d5!; or lateral rook lifts Rh1-h3-e3 / Rf1-f3-g3).",
          "Step 3 (Cutoff of Defensive Reserves): Use advanced central pawns (on d6, e5, or e6) or bishop pins to sever communications between the defender's queenside pieces and the besieged kingside.",
          "Step 4 (Forcing Calculation to Completion): Maintain maximum move-by-move threat density (checks, captures, mating threats) to prevent any consolidating defensive interposition."
        ]
      }
    },
    "unsupported_or_unknown_fields": {
      "exact_move_number_cutoff_for_swift_strike": "unknown (in the source games, Swift Strikes occur anywhere from move 7 to move 32 depending on when the structural trigger arises)",
      "formal_mathematical_formula_for_prophylaxis": "unknown"
    },
    "proposed_engineering_interpretation": {
      "note": "Algorithmic execution templates for an automated coaching or game-playing system.",
      "coiled_spring_controller": "Maintain low-risk positional improvement loop: maximize (Own_Piece_Mobility - Opponent_Piece_Mobility) + Outpost_Control; trigger central/flank pawn break only when Opponent_Counterplay_Paths == 0 and Secondary_Weakness_Created == True.",
      "swift_strike_controller": "Maximize immediate king-safety pressure and line-opening rate: prioritize forcing pawn breaks (g4, f5, d5, e5) and clearance sacrifices over king castling or material retention whenever Defender_Coordination_Broken == True."
    }
  }
]
```

---

## 4. Comprehensive Source-Traceability Matrix (Volumes I–IV)

| Volume & Game Reference | Opening / Tabiya | Core Pedagogical Concept Illustrated | Source-Derived Rule / Mechanism |
| :--- | :--- | :--- | :--- |
| **Vol. I, Game 6**<br>Paulsen–Morphy, New York 1857 (pp. 34–35) | Four Knights Game ($C48$) | `Comp 4`: Critical Moment Decay | Delaying the active queen sortie ($16.\text{Qa6!}$) by one tempo with $16.\text{Ra2?}$ forfeits the initiative and allows $16\dots\text{Rae8}$ and $17\dots\text{Qxf3!!}$. |
| **Vol. I, Game 18**<br>Zukertort–Steinitz, World Championship 1886, Game 9 (pp. 67–72) | Queen's Gambit Accepted / IQP ($D26$) | `Comp 3` & `Comp 5`: IQP Blockade vs. Dynamic Advance | Steinitz demonstrates the classic anti-IQP blockade ($...Nb6\text{-}d5$, $...Be8$, piece exchanges); Kasparov contrasts this with Botvinnik's later dynamic reassessment of the $d4$-isolani. |
| **Vol. II, Game 8**<br>Euwe–Alekhine, Zurich 1934 (pp. 29–33) | QGD Janowski Variation ($D31$) | `Comp 4`: Line Opening at Peak Mobility | The side with greater freedom of action must open lines ($12.\text{e4!}$ and $28.\text{e4!}$) rather than playing slow positional moves ($12.\text{b4?}$, $28.\text{Qc2}$). |
| **Vol. II, Game 28**<br>Geller–Euwe, Zurich Candidates 1953 (pp. 96–100) | Nimzo-Indian Sämisch ($E28$) | `Comp 2` & `Comp 5`: Pawn Sacrifice for 2-Tempo Attack vs. Central Counter | White sacrifices the $c4$-pawn to gain a 2-move mating attack ($\text{Rf4-h4}$, $\text{Qh5}$); Black refutes it with the central distraction $16\dots\text{b5!!}$ and $17\dots\text{Qb6!}$ plus $22\dots\text{Rh8?!!}$. |
| **Vol. II, Game 29**<br>Euwe–Najdorf, Zurich Candidates 1953 (pp. 101–106) | King's Indian Fianchetto ($E61$) | `Comp 2`, `Comp 4` & `Comp 5`: Spearhead Sacrifice & Swift Strike | Advancing $9.\text{d6!}$ and $11.\text{Bd5!}$ severs Black's flanks; White must execute a swift kingside assault ($15.\text{g4!}$, sacrificing the exchange on $a1$) before the $d6$-pawn falls. |
| **Vol. II, Game 35**<br>Botvinnik–Vidmar, Nottingham 1936 (pp. 119–120) | QGD Orthodoxy / IQP ($D60$) | `Comp 3` & `Comp 5`: IQP Dual-Plan Architecture | Contrasts the queenside pawn offensive ($c4\text{-}c5!$, $b2\text{-}b4$ with rook on $a1$) against the kingside Swift Strike ($13.\text{Ne5}$, $15.\text{Qh3}$, $17.\text{f4!}$, $18.\text{f5!}$) when Black fails to exchange knights on $d5$. |
| **Vol. II, Game 36**<br>Botvinnik–Alekhine, AVRO 1938 (pp. 122–125) | QGD Tarrasch Deferred ($D41$) | `Comp 3` & `Comp 5`: IQP Positional Squeeze vs. Flank Attack | After $10\dots\text{b6?! 11.Nxd5! exd5 12.Bb5}$, Botvinnik executes the Coiled Spring restriction plan ($c$-file domination $\text{Rc7}$ + prophylactic $27.\text{h4!!}$), whereas $10\dots\text{Nxc3 11.bxc3 b6}$ triggers the Swift Strike $12.\text{Bd3 Bb7 13.h4!}$. |
| **Vol. II, Game 37**<br>Botvinnik–Capablanca, AVRO 1938 (pp. 125–129) | Nimzo-Indian Rubinstein ($E49$) | `Comp 3` & `Comp 5`: Nimzo-Indian Coiled Spring Release | When Black blocks the queenside ($14\dots\text{c4?!}$) to win the $a4$-pawn, White coils pieces behind the center ($\text{Rae1}$, $\text{Ng3}$, $f3$) and uncoils with $19.\text{e4}$, $20.\text{e5}$, $24.\text{f5!}$, and $30.\text{Ba3!!}$. |
| **Vol. II, Game 43**<br>Botvinnik–Keres, 20th USSR Ch, Moscow 1952 (pp. 141–143) | QGD Carlsbad ($D36$) | `Comp 3` & `Comp 5`: Carlsbad Hybrid & Plan Switch | Botvinnik combines $\text{Nge2}$ with $0\text{-}0$ and $11.\text{Rab1}$; after $11\dots\text{Bd6?}$, he abandons the minority attack and switches to the central-kingside strike $13.\text{f3!}$, $18.\text{Nf5!}$, and $20.\text{e4!}$. |
| **Vol. II, Games 51–52**<br>Pachman–Bronstein & Zita–Bronstein, 1946 (pp. 165–168) | King's Indian Fianchetto ($E68$) | `Comp 3` & `Comp 5`: Explicit "Coiled Spring" Architecture | Black sets up a coiled spring ($...Nc5$, $...a5\text{-}a4$, $...Qb6$, $...Nfd7\text{-}f8$, $...h5\text{-}h4$) while leaving $\text{Ra8}$ and $\text{Bc8}$ on their starting squares, then explodes with $20\dots\text{Rxa1!}$ and $...\text{Nxf2!!}$. |
| **Vol. II, Game 58**<br>Bronstein–Keres, Gothenburg Interzonal 1955 (pp. 180–184) | Nimzo-Indian ($E41$) | `Comp 2`: Explicit Time-Material-Quality Triad | Formulates the triad (*material, time, quality of position*) and Kasparov's 1-pawn compensation rule (a knight on $f5$ vs. a king on $g8$ compensates for a pawn; with $...h6$ and two bishops, $14.\text{Bxh6!!}$ is justified). |
| **Vol. II, Game 68–71**<br>Botvinnik's Opening Laboratory (pp. 217–224) | Semi-Slav ($D44$), QGD ($D55, D31$), Nimzo-Indian ($E45$) | `Comp 3` & `Comp 5`: Dynamic Counter-Attacks & $g2\text{-}g4!$ Assaults | Demonstrates Botvinnik's sharp counter-systems with Black and his patent $g2\text{-}g4!$ flank strike in closed openings when Black wastes a tempo ($6\dots\text{a6}$ or $6\dots\text{Bf5}$) or loses castling rights. |
| **Vol. II, Game 73**<br>Tal–Botvinnik, World Championship 1960, Game 9 (pp. 227–231) | Caro-Kann Classical ($B18$) | `Comp 2` & `Comp 4`: Piece Sacrifice vs. Defensive Counter-Sacrifice | Tal sacrifices a knight ($11.\text{Nxe6!?}$) for two pawns and open lines, but misses the flank jab $13.\text{Nh5!}$; Botvinnik returns a third pawn ($16\dots\text{g6!?}$) to gain time for piece coordination and rook exchanges ($19\dots\text{Re7!}$). |
| **Vol. II, Game 79**<br>Benko–Botvinnik, Monte Carlo 1968 (pp. 248–251) | English / Reversed Closed Sicilian ($A26$) | `Comp 3` & `Comp 5`: 4-Step Kingside Demolition Algorithm | Botvinnik details the exact sequence: double rooks on the $f$-file, exchange on $e4$ ($13\dots\text{fxe4! 14.dxe4 Nc8!}$), trade light-squared bishops ($15\dots\text{Bh3}$), exchange on $f4$, place a rook on $e8$, and advance $19\dots\text{h5!}$. |
| **Vol. II, Game 108**<br>Smyslov–Botvinnik, World Championship 1954, Game 15 (pp. 346–348) | Closed Sicilian ($B25$) | `Comp 3` & `Comp 5`: Restriction to Swift Strike Transition | After $6.\text{Nge2?! e5! 7.Nd5 Nge7 8.c3?! Nxd5 9.exd5 Ne7}$, Black pins down White's pieces with $14\dots\text{Nf5}$ and $15\dots\text{h5!}$, then strikes along the $c1\text{-}h6$ diagonal with $16\dots\text{Qd8! 17.Kh2 Bh6! 18.h4 Qf6!}$. |
| **Vol. II, Game 126**<br>Fischer–Tal, Yugoslavia Candidates 1959 (pp. 412–416) | Sicilian Sozin/Najdorf ($B87$) | `Comp 4`: Premature Material Recovery Decay | At the peak of his attack, Fischer hurries to regain his sacrificed pawn with $14.\text{Bxe4?!}$ (instead of $14.\text{Be3! Nc5 15.Qh5!}$), losing his attacking momentum. |
| **Vol. III, Games 2–5**<br>Petrosian's Exchange Sacrifices (pp. 12–22) | Nimzo-Indian ($E58$), Ruy Lopez ($C97$), KID, English | `Comp 2`: Quality-Driven vs. Time-Driven Sacrifices | Contrasts Alekhine/Tal's time-driven sacrifices with Petrosian's positional exchange sacrifices ($25\dots\text{Re6!!}$, $31\dots\text{Rf4!!}$, $24\dots\text{Re5!!}$) for permanent outposts and color-complex blockades. |
| **Vol. III, Games 43–44**<br>Bobotsov–Petrosian (1968) & Portisch–Kasparov (1989) (pp. 166–170) | QGD Carlsbad ($D36$) | `Comp 3` & `Comp 5`: Reversed Carlsbad Dual Plan | By trading light-squared bishops and placing a sentry knight at $d6$ ($...\text{Ne4-d6}$, $...\text{a6}$), Black halts White's minority attack and launches a winning kingside pawn-and-piece storm ($...\text{Qg5}$, $...\text{h5}$, $...\text{g5-g4!}$). |
| **Vol. III, Games 45–46 & 85**<br>Kasparov–Petrosian (1981) & Kasparov–Spassky (1983) (pp. 170–178, 318–321) | Queen's Indian ($E12$), QGA ($D22$), KID Sämisch ($E84$) | `Comp 2` & `Comp 4`: Pawn Sacrifice for Tempi & Critical Moment Decay | Kasparov diagnoses his own errors at the peak of the initiative: playing general moves ($32.\text{f5?!}$ / $35.\text{Qf6+??}$, $33.\text{Bb4?}$, $19.\text{e5?}$) instead of forcing concrete lines ($32.\text{fxe5!}$ / $35.\text{f6!}$, $33.\text{Na3!}$, $19.\text{Rdh2! e5 20.Rh7!}$). |
| **Vol. IV, Game 2**<br>Reshevsky–Capablanca, Margate 1935 (pp. 16–20) | QGD Exchange / Carlsbad ($D35$) | `Comp 3` & `Comp 5`: Structural Siege of the $d5$-Pawn | After $8\dots\text{c5 9.Nf3 c4}$, Black's routine Carlsbad maneuver $12\dots\text{Nf8?}$ fails against White's $13.\text{Bxc8 Rxc8 14.Bxf6! Bxf6 15.b3!}$ and $18.\text{b5!}$, opening the $b$-file and besieging $d5$. |
| **Vol. IV, Game 46**<br>D. Byrne–Fischer, New York 1956 (pp. 213–216) | Grünfeld / King's Indian ($D92$) | `Comp 2` & `Comp 4`: Punishing Tempo Loss with Piece/Queen Sacrifices | White's violation of development principles ($11.\text{Bg5?!}$) is punished by $11\dots\text{Na4!!}$ and $17\dots\text{Be6!!}$, trading the queen for overwhelming piece coordination and mating nets. |
| **Vol. IV, Game 106**<br>Fischer–Spassky, World Championship 1972, Game 6 (pp. 442–446) | QGD Tartakower ($D59$) | `Comp 3` & `Comp 5`: Hanging Pawns to IQP / Flank Assault | White induces hanging pawns ($14.\text{Bb5 a6 15.dxc5 bxc5}$), prevents $...\text{c5-c4}$, and abruptly switches from central blockade ($18.\text{Nd4!}$) to a direct kingside attack ($20.\text{e4!}$, $22.\text{f4}$, $26.\text{Rf3}$). |