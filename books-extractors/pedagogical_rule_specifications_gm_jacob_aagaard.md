### Epistemic & Source-Boundary Note

* **Source Coverage:** The provided context contains two works by GM Jacob Aagaard: *Grandmaster Preparation: Calculation* (2012, truncated at page 150 inside Chapter 6) and *Excelling at Chess Calculation* (2004, truncated at page 99 inside Chapter 6). Chapters 7 (*Imagination*) and 8 (*Traps*) of *Grandmaster Preparation: Calculation* begin on pages 163 and 199 respectively and are cut off before their main essays, so their source-derived rules are extracted from the book's introductory overviews, cross-references in Chapters 1–6, and the corresponding theoretical chapters in *Excelling at Chess Calculation*.


* **Grounding & Anti-Hallucination Separation:** Aagaard explicitly rejects formal multi-step thinking algorithms and mechanical trees of analysis, defining his techniques as simple guiding principles rather than rigid computational rules. Terms such as `PedagogicalRuleSpec`, `Comp 1`–`Comp 4`, formal symbolic board predicates, and PGN database mining filters do not appear in the source text. Accordingly, each JSON specification strictly separates **`source_derived_spec`** (containing only rules, heuristics, and examples explicitly stated in the text, with absent formalisms marked `"unknown"`) from **`proposed_engineering_interpretation`** (translating Aagaard's heuristics into symbolic rules and PGN filters).



---

### 1. Candidate Moves, Cross-Branch Idea Transfer, Combinational Vision & Prophylaxis (`Comp 1` & `Comp 2`)

#### Source-Derived Rules (Techniques 1, 2, and 3)

* **Expanding Beyond the 3-Second Intuitive Window:** Players naturally notice two or three ideas within the first three seconds of looking at a position, but there is no guarantee that the best move is among them. Intuitive pattern recognition and emotional attachment to one's first idea cause players to overlook stronger options or waste time trying to prove their initial impulse right.


* **"Seeing Before You Think" (`Look, Don't Think`):** Before calculating deep variations, players must make a conscious habit of scanning the position to generate a list of candidate moves and "candidate ideas" (short multi-move sequences or pockets of meaning rather than isolated plies).


* **Suppressing Automatic Moves:** Players must actively question automatic recaptures, routine exchanges, and flashy checks/forks (such as playing a queen-trapping quiet move instead of an automatic rook capture, or playing a centralizing queen capture instead of an automatic royal knight fork).


* **Exhaustive Legal-Move Scan (Last-Resort Slowdown):** When all obvious candidates fail or lead to a lost position, Aagaard uses a last-resort technique to slow down calculation and break mental blind spots: systematically scanning and eliminating every legal move by piece type until only overlooked defensive or stalemate resources remain.


* **Cross-Branch Idea Transfer & Ordering:** After compiling candidate ideas, the player performs a quick preliminary check of each candidate. This establishes a sensible calculation order—prioritizing forcing moves first because they are easier to calculate and reveal the mechanics of the position. Crucially, tactical motifs or defensive obstacles discovered in one branch are highly likely to apply to other branches, prompting the player to recheck earlier analysis or return to the root node ("Taking a Fresh Look") to test a modified move order or preparatory deflection.



```json
[
  {
    "spec_type": "PedagogicalRuleSpec",
    "technique_number": 1,
    "technique_name": "Candidate Moves & Cross-Branch Idea Transfer",
    "target_components": ["Comp 1", "Comp 2"],
    "source_support_status": "Fully supported in Grandmaster Preparation: Calculation (pp. 11, 13-20)[cite: 12, 14, 15, 16, 17, 18, 19, 20] and Excelling at Chess Calculation (Ch. 1-2, pp. 8-29, 69, 96)[cite: 160, 162, 170, 180, 221, 248]. Component tags Comp 1/Comp 2 and numeric algorithmic thresholds beyond the '3-second' observation are unknown in source.",
    "source_derived_spec": {
      "intuitive_baseline_window": "First 3 seconds yield 2 to 3 intuitive ideas, which are not guaranteed to include the best move[cite: 12].",
      "candidate_unit_definition": "Candidates encompass both single moves and 'candidate ideas' (multi-move pockets of meaning where the initial move only makes sense coupled with its tactical follow-up)[cite: 170, 171, 173].",
      "expansion_rules": [
        "Consciously pause to look at the board ('see before you think') before calculating long variations[cite: 12, 17, 20, 173].",
        "Question automatic recaptures, exchanges, and superficial checks/forks[cite: 19, 20, 174].",
        "Calculate forcing moves first to learn about the position's mechanics and narrow down options[cite: 13, 160, 248].",
        "Last-resort slowdown: when stuck in a losing/critical position, systematically scan and eliminate all legal moves by piece type to uncover hidden resources[cite: 180, 181]."
      ],
      "cross_branch_transfer_rules": [
        "Perform a quick check of compiled candidates; ideas discovered in one line are highly likely to be useful in another line[cite: 12].",
        "Recheck analysis after calculating other lines in the interim to transfer newly discovered motifs across branches[cite: 15].",
        "Taking a Fresh Look (Root Retro-Transfer): When a natural attacking line (Branch A) fails to a specific tactical refutation (e.g., an undefended piece, back-rank mate, or enemy defender arriving in time), return to the root node to search for a preparatory move (Branch B) that eliminates that specific obstacle before executing the main idea[cite: 160, 161, 221, 248]."
      ],
      "source_paradigm_examples": [
        "Nakhapetiane-Zhigalko (2011): Rejecting the automatic rook capture 27...Bxd1 in favor of the queen-trapping candidate 27...Qa4!![cite: 19, 20].",
        "Nunn-Najer (1974): Looking past the automatic knight fork check 31.Nxe6+? to find the quiet 31.Qxe6! creating four simultaneous threats, or finding the candidate idea 29.Rda1! exploiting the back rank[cite: 173, 174].",
        "Alexander-Marshall (1928): Branch A (1.f4 exf4 2.gxf4) fails to 2...dxc3; Branch B (1.Nxd5 cxd5 2.f4) fails to 3...Qh8 defending f6; retro-transferring both insights to the root yields 1.Na4! bxa4 2.f4![cite: 221].",
        "Aagaard-Brynell (2004): Branch A (19.Nf6+ gxf6 20.Rg3+ Kh8 21.Qh4) fails to 21...Qxe1#; retro-transferring the motif to the root yields the preparatory deflection sacrifice 19.b4! Qxa2 20.Nf6+[cite: 248]."
      ],
      "formal_algorithmic_thresholds": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_1_candidate_generator": {
        "initial_policy_pruning_override": "Do not terminate root candidate generation at top-k (k=2..3) high-prior policy moves.",
        "idea_chunk_expansion": "Expand 2-to-3 ply forcing continuations (sacrifices, quiet line-openers, non-recaptures) before static pruning so moves whose value only materializes at ply 2-3 (candidate ideas) are retained.",
        "desperation_exhaustive_mode": "If all top-k candidates evaluate below a losing threshold, trigger a full legal-move sweep (including quiet pawn pushes and king/rook retreats) to check for stalemate or perpetual-check resources."
      },
      "comp_2_cross_branch_transfer": {
        "motif_cache_and_retro_test": "Maintain a shared transposition/motif cache across sibling branches. If a tactical refutation R (e.g., enemy piece on square X defending Y, or enemy counter-capture on Z) refutes Candidate A, query the root legal move list for any preparatory move P that vacates/defends Z or deflects the piece on X, and prepend P to Candidate A as a new root candidate."
      }
    }
  },
  {
    "spec_type": "PedagogicalRuleSpec",
    "technique_number": 2,
    "technique_name": "Combinational Vision",
    "target_components": ["Comp 1", "Comp 3"],
    "source_support_status": "Fully supported in Grandmaster Preparation: Calculation (pp. 11, 43-76)[cite: 12, 44, 45, 46, 48, 49, 51, 52] and Excelling at Chess Calculation (p. 15, Ch. 7)[cite: 155, 167]. Component tags are unknown in source.",
    "source_derived_spec": {
      "core_principle": "New combinations are rare; almost all combinations rely on well-known tactical patterns internalized by solving thousands of tactical puzzles[cite: 12, 45, 46, 167].",
      "pattern_triggers": [
        "Superficially winning position for the opponent with multiple attacking pieces hanging, where all lines lose except one forced combinational sequence[cite: 48].",
        "Dynamic potential of non-standard attackers: using the king and pawn breakthroughs (e.g., Kh4, g4, f5!) to assist mating attacks when the opponent is paralysed and has no counterplay[cite: 49, 50, 51].",
        "Maximum firepower inclusion: when holding a dynamic advantage, bring the remaining uninvolved pieces (e.g., a passive bishop or rook) into the attack against the weakest point (such as h7 or dark squares)[cite: 51, 52, 53].",
        "Named tactical motifs: discovered attack[cite: 45], 'reloader' / clearance sacrifice to seize a key square or line with tempo[cite: 59, 75], X-ray attack[cite: 59], decoy sacrifice to break a pin[cite: 75], and keeping the enemy king in the 'killing zone'[cite: 73]."
      ],
      "source_paradigm_examples": [
        "Gormally-Sutovsky (2005): Sacrificing a knight on g3 (33...Ng3+!! 34.fxg3 exf3!) to vacate f6 so Black's b2-bishop defends g7 while creating a double threat on the long diagonal and first rank, followed by 36...Bf4!![cite: 48, 49].",
        "Berkes-Saric (2011): Targeting h7 with 35.Rh6!! and bringing the remaining pieces into the attack via 37.Be1!! and 40.Rg6!![cite: 51, 52, 53]."
      ],
      "formal_algorithmic_thresholds": "unknown"
    },
    "proposed_engineering_interpretation": {
      "pattern_detector": "Index composite tactical motifs (clearance/reloader sacrifices, self-interference removal, king-march mating nets, pin-breaking decoys) and boost move priors when multiple friendly pieces align against a colour complex or exposed king zone."
    }
  },
  {
    "spec_type": "PedagogicalRuleSpec",
    "technique_number": 3,
    "technique_name": "Prophylaxis",
    "target_components": ["Comp 1", "Comp 2"],
    "source_support_status": "Fully supported in Grandmaster Preparation: Calculation (pp. 11, 77-102)[cite: 12, 78, 79, 80, 81, 82, 83, 84, 85] and Excelling at Chess Calculation (pp. 71-72)[cite: 223, 224]. Component tags are unknown in source.",
    "source_derived_spec": {
      "core_principle": "Consciously attend to the opponent's offensive and defensive intentions, counter-chances, and hidden resources during tactical calculation, rather than focusing solely on one's own plans[cite: 12, 79, 223, 224].",
      "operational_rules": [
        "Evaluate whether the opponent's threatened resource actually works; prophylaxis is meant to expand thinking scope, not act as a panic button[cite: 79, 91, 97].",
        "In winning or attacking positions, identify the opponent's single defensive resource (e.g., an intermediate check, counter-sacrifice, or perpetual check) and select a move order, transit square, or quiet king move (such as Kh2!! or Kb1!) that neutralizes it in advance[cite: 79, 80, 101, 102, 224].",
        "Avoid the 'Hammer Syndrome': do not enter a long, complex forcing line that allows hidden defensive counter-sacrifices when a simple, clear alternative wins without giving the opponent any branches[cite: 15, 81, 82, 83, 238].",
        "In chaotic defensive positions where brute-force calculation is intractable, identify the attacker's downstream intention and insert an early intermediate counter-sacrifice that enables a piece to return to defend key squares[cite: 84, 85, 86]."
      ],
      "source_paradigm_examples": [
        "Karim-Gupta (2012): Foreseeing Black's defensive trap 29...Bh7!? and 30...Re4! after 30.e8=Q, and neutralizing it via 28.Qd6! (so 30...Re4 is met by 31.Qg6#) or 30.Qc8![cite: 79, 80].",
        "Stefansson-Sareen (2011): Avoiding the complicated 18.Nxe5? (which allows 21...Rf6!! or 22...Rxf2+!!) in favor of the simple, branch-free 18.Bh6![cite: 80, 81, 82, 83].",
        "Ni Hua-Kamble (2011): Inserting the early counter-sacrifice 24...Nxc3!! to meet 25.Bg5 with 25...Ne4!, bringing the queenside knight to defend the kingside dark squares[cite: 83, 84, 85]."
      ],
      "formal_algorithmic_thresholds": "unknown"
    },
    "proposed_engineering_interpretation": {
      "opponent_intent_lookahead": "At any node where the active side is winning or launching an attack, run a null-move / opponent-resource search to identify the opponent's primary defensive refutation (e.g., check squares, blockade squares, counter-sacrifices) and prioritize root moves that pre-emptively cover those squares or minimize opponent branching factor."
    }
  }
]

```

---

### 2. Method of Comparison & Method of Elimination (`Comp 2`)

#### Source-Derived Rules (Techniques 4 and 5)

* **Method of Comparison (Isolating the Single Differential Factor):**
* When two candidate moves or transpositional move orders lead down similar forcing trajectories toward nearly identical positions, the player should not calculate both trees independently from scratch.


* Instead, visualize the target position in the mind's eye and isolate the **single differential factor** between Option A and Option B (such as a pawn promoting on `a1` vs. `b1`, a queen on `h1` vs. `g2`, a rook on `g3` vs. `h3`, which rook moves to an open file, or which pawn recaptures).


* Evaluate how that single difference alters tactical control at the critical downstream node (e.g., whether a newly promoted queen on `b1` defends `g6`, whether a queen on `h1` protects the `d1`-rook, or whether a capture leaves a key defensive pawn on `e4` or `g5`).




* **Method of Elimination (Sherlock Holmes Falsification):**
* Instead of searching for what is good about a candidate move, actively search for what is wrong with it by offering the move to the opponent in one's mind and trying to refute it.


* Test the most obvious/natural candidates first; if they are concretely refuted, move on to less obvious or paradoxical options (e.g., leaving a rook en prise, retreating the queen to the back rank, or playing a desperado pawn push).


* **Stopping Rule:** In a critical or defensive position, once all alternative moves are concretely refuted and only one candidate survives without an immediate refutation, play that move immediately without wasting time calculating deep future continuations. Never eliminate a candidate based on a vague assumption rather than concrete calculation.





```json
[
  {
    "spec_type": "PedagogicalRuleSpec",
    "technique_number": 4,
    "technique_name": "Method of Comparison",
    "target_components": ["Comp 2"],
    "source_support_status": "Fully supported in Grandmaster Preparation: Calculation (pp. 11, 13, 103-122)[cite: 12, 14, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 117, 118, 121, 122, 123] and Excelling at Chess Calculation (pp. 19-20, 35, 61-66, 97)[cite: 171, 172, 187, 213, 214, 215, 216, 217, 249]. Symbolic predicates and Comp 2 tags are unknown in source.",
    "source_derived_spec": {
      "core_principle": "When two similar candidate moves or move orders steer the game in the same direction, avoid independent brute-force calculation of both trees; instead, visualize the resulting target position and isolate the single differential factor between the two variations[cite: 12, 105, 106, 249].",
      "differential_archetypes": [
        "Promotion/Capture Square Differential: Comparing whether an enemy pawn promotes on a1 vs. b1 (Keres-Byrne: 30.bxa3! forces promotion on a1, whereas allowing ...axb2 and ...b1=Q+ defends g6 along the b1-h7 diagonal)[cite: 105, 106].",
        "Piece Transit/Destination Square Differential: Placing a piece on square X vs. square Y where it performs the same primary task but adds a secondary downstream function (Ottevaere-Falleyn: 30.Qh1!! vs. 30.Qg2?! both defend c6, but Qh1 also defends the d1-rook 3 moves later; Karpov-Kasparov: 29.Rh2! vs. 29.Rh1? allows 34.Qd2! defending the rook; Ponomariov-Al Modiahki: bishop on a7 vs. c5 enables 36...Bb8+!)[cite: 104, 106, 107, 109, 216, 217].",
        "Desperado Steering (Position A vs. Position B): Inserting a desperado sacrifice (Dominguez-Smerdon: 26...Ne1!? 27.Rxe1 Qxb5 vs. 26...Qxb5 27.Qxf3 Qe5) to compare White's attacking prospects with the queen on e3 and rook on e1 vs. queen on f3 and rook on h1[cite: 111, 112, 113].",
        "Rook/Pawn Selection Differential: Selecting which rook to move so the other rook is not left hanging or passive (Mekhitarian 20.Rdg1!, Karjakin 50.Rae1!, Idani 19...Rdg8!)[cite: 117, 118, 119], or selecting which pawn/piece captures to preserve kingside shelter, block enemy diagonals, or avoid opposite-coloured bishop draws (Andersen 28.cxd5!, Kosintseva 34.exf6!, Erdos-Sutovsky 29...fxg6!!)[cite: 117, 121, 122, 123].",
        "Move-Order / Transposition Comparison: Checking whether Move A then Move B differs from Move B then Move A due to an opponent tempo gain or perpetual-check shield (Polgar-Dominguez 27...Kg8! before ...Bxf6; Nisipeanu-Burg 22...fxe6! before ...Bxe3+)[cite: 14, 117, 118]."
      ],
      "formal_symbolic_conditions": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_2_differential_isolator": {
        "trigger_condition": "Given Candidate Moves M1 and M2 from root state S0 that lead via forcing sequences to states S1 and S2 sharing >= 90% board occupancy identity (differing by at most 1-2 piece coordinates or pawn files).",
        "evaluation_procedure": "Compute the symmetric board difference Delta(S1, S2) = (Pieces(S1) XOR Pieces(S2)). Project the principal continuation C from S1 onto S2, and test solely whether the squares/rays in Delta(S1, S2) intersect with: (a) undefended pieces (hanging/skewer check), (b) critical mating/promotion squares (e.g., g6, e3, b8), or (c) check-blocking interposition lines."
      }
    }
  },
  {
    "spec_type": "PedagogicalRuleSpec",
    "technique_number": 5,
    "technique_name": "Method of Elimination",
    "target_components": ["Comp 2"],
    "source_support_status": "Fully supported in Grandmaster Preparation: Calculation (pp. 12, 123-144)[cite: 13, 124, 125, 126, 127, 128, 129, 130, 131, 132, 135, 136, 140] and Excelling at Chess Calculation (pp. 28-29, 66-71)[cite: 180, 181, 218, 219, 220, 221, 222]. Symbolic conditions and Comp 2 tags are unknown in source.",
    "source_derived_spec": {
      "core_principle": "Evaluate candidate moves by actively looking for their faults (how the opponent refutes them) rather than their merits; whatever remains after eliminating the impossible must be played, however improbable[cite: 13, 124, 125, 130].",
      "operational_rules": [
        "Start by testing the most natural and intuitive moves first[cite: 127, 235].",
        "If natural moves are refuted by force, expand the search to paradoxical moves (e.g., leaving a rook en prise, retreating a queen to the back rank, or sacrificing a pawn to open one's own king shelter)[cite: 128, 136, 137, 140].",
        "Distinguish between total refutation (forced loss/mate) and partial elimination (an unpleasant endgame held in reserve if all other options lose outright)[cite: 126, 127].",
        "Never eliminate a candidate move based on a general assumption without concrete calculation[cite: 126].",
        "Early Stopping Rule: Once all alternative candidates are concretely refuted and the sole remaining move has no immediate tactical flaw, play it without calculating further into future turns[cite: 136, 137, 161, 221]."
      ],
      "source_paradigm_examples": [
        "Schut-Sadler (2012): Concrete refutation of 45...Kh4?, 45...Qa1+?, 45...Bxf3?, 45...h6?, and 45...Bc8? leaves 45...Rf7!! as the only surviving move[cite: 124, 130, 131, 132].",
        "Negi-Vaibhav (2011): Refuting 21...Kxg7 and 21...Re8? forces Black to leave the f8-rook en prise and play 21...Nxd3+! 22.Rxd3 Bf5[cite: 127, 128, 129].",
        "Mamedyarov-Mamedov (2010): Eliminating all normal rook retreats along the f-file and 8th rank (20...Rf7?, 20...Rfc8?, 20...Rf3?, 20...Rf4?, 20...Rf2?) leaves the sacrifice 20...Rf1+! as the only playable defence[cite: 140]."
      ],
      "formal_symbolic_conditions": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_2_elimination_filter": {
        "trigger_condition": "Defensive or critical root state S0 with legal/plausible candidate set C = {m_1, m_2, ..., m_k} where static evaluation of all m_i appears dubious or unclear.",
        "falsification_search": "Order C by descending intuitive prior. For each m_i, run an opponent refutation search (maximizing opponent forcing responses). If Value(m_i) <= RefutationThreshold (forced mate or decisive material loss) for all m_i except a single candidate m*, select m* immediately and terminate deeper rollout of m* once immediate 1-to-2 ply blunders are ruled out."
      }
    }
  }
]

```

---

### 3. Zwischenzug ("The Deadly Enemy of Assumptions") (`Comp 2` & `Comp 4`)

#### Source-Derived Rules (Technique 6)

* **Core Mechanism:** An intermediate move (*Zwischenzug*) inserts an unexpected move—a check, a direct threat, a rook lift, or a quiet multi-purpose pawn move—into what the opponent assumed was a forced sequence (most commonly an "automatic recapture"), altering the properties of the position before the main capture or plan is resumed.


* **Overlap with Move-Order Reversal:** Aagaard notes that intermediate moves and reversing the move order are so closely related that they are often indistinguishable: whether a move is viewed as an intermezzo inside a sequence or a reversal of two planned moves is purely a matter of conceptual framing.


* **Board-Geometry & Tactical Triggers in the Source:**
1. **Unpinning / Counter-Attacking Recapture Override:** A piece appears pinned to a high-value piece (e.g., a queen), or a piece has just been captured, prompting the opponent to assume a forced recapture. However, the "pinned" piece captures with tempo or another piece counter-attacks an undefended enemy piece/king, leaving the opponent with two hanging pieces at once (e.g., *Doroshkievich–Tukmakov*: `8.cxd7+ Nxd7!` ignoring the pin on the `d8`-queen because `g2` attacks `h1`/`f1` and the `g5`-bishop is hanging; *Tetenkina–Aagaard*: `25.Nf6+ Bxg7 26.Qxc6!` exchanging queens before recapturing on `g7` or `e8`; *Miezis–Manievich*: `15.Nd5! Bxd5 16.Rxf5!?` attacking the `f6`-bishop before recapturing on `d5`).


2. **Intermediate Check to Degrade King/Piece Coordination:** Inserting a check (`35.h6+! Kf7` in *Aagaard–Rowson*; `32.Nf6+! Kxg7` in *Aagaard–Hofmann*; `27...Qa7+! 28.Kf1` in *Wojtaszek–Pashikian*; `28.Re8+! Kg8` in *Hansen–Campora*; `53.Rf8+! Kd6` in *Leko–Kasparov*) while one's own piece is attacked or before executing the main threat, forcing the enemy king or bishop onto a square that blocks its own defences or removes a counter-check.


3. **Cross-Board Quiet Intermezzo:** After sacrificing a piece on one flank (`18.Nxh6+! gxh6` in *Lie–Hansen*), instead of immediately recapturing (`19.Qxf6`), inserting a quiet pawn attack on the opposite flank (`19.b3!!` attacking the `c4`-bishop) while the opponent's kingside remains shattered and hanging.




* **Note on `Comp 4` PGN Mining Filter:** The provided sources do not contain any PGN mining rules or database filter definitions; the PGN mining filter is marked `"unknown"` in `source_derived_spec` and formulated under `proposed_engineering_interpretation`.

```json
[
  {
    "spec_type": "PedagogicalRuleSpec",
    "technique_number": 6,
    "technique_name": "Intermediate Moves (Zwischenzug)",
    "target_components": ["Comp 2", "Comp 4"],
    "source_support_status": "Supported in Grandmaster Preparation: Calculation (pp. 12, 145-150; truncated after p. 150)[cite: 13, 146, 147, 148, 149, 150, 151] and Excelling at Chess Calculation (pp. 50-53, 61-63, 85)[cite: 202, 204, 205, 213, 214, 215, 237]. Exact formal board-geometry predicates and Comp 4 PGN mining filters are unknown in source.",
    "source_derived_spec": {
      "core_principle": "The deadly enemy of assumptions: instead of complying with an expected recapture or routine move in a forcing sequence, insert an intermediate move (or reverse the move order) to favorably alter the position's properties first[cite: 13, 147, 202, 205, 213].",
      "board_geometry_triggers": [
        "False Pin / Hanging Attacker Trigger: An opponent captures a piece assuming an automatic recapture or assuming a defender is pinned to the queen, but the defender captures anyway (or another piece counter-attacks) because the attacker's own pieces/back rank are simultaneously hanging (Doroshkievich-Tukmakov: 8.cxd7+ Nxd7!)[cite: 202].",
        "Intermediate Attack Before Recapture: After an exchange is initiated (e.g., 15.Nd5! Bxd5 or 25.Nf6+ Bxg7), delay the recapture to attack an enemy piece or exchange queens first (Miezis-Manievich: 16.Rxf5!?; Tetenkina-Aagaard: 26.Qxc6!; Timman-Unzicker: 22...Bc2!!)[cite: 205, 214, 215].",
        "Tempo Check to Worsen Enemy King/Piece Square: Before moving an attacked rook, recapturing a piece, or pushing a passed pawn, insert a check (pawn check, rook check, queen check, or knight check) that forces the enemy king onto an self-obstructing square or eliminates an enemy check resource (Aagaard-Rowson: 35.h6+! Kf7; Aagaard-Hofmann: 32.Nf6+!; Wojtaszek-Pashikian: 27...Qa7+!; Leko-Kasparov: 53.Rf8+!)[cite: 97, 149, 150, 215, 237].",
        "Rook Lift + Sacrifice Intermezzo: Inserting an aggressive rook swing (20.Rc4! Rxe3! 21.Bxh7+!! Kh8 22.fxe3 Qxe3+ 23.Qf2! in Gelashvili-Goldin) before executing a planned capture on d5[cite: 147, 148].",
        "Quiet Cross-Board Intermezzo: After a capture sacrifice on the kingside (18.Nxh6+! gxh6 in Lie-Hansen), inserting a quiet queenside pawn threat (19.b3!!) against an undefended bishop before recapturing on f6[cite: 151]."
      ],
      "comp_4_pgn_mining_filter": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_2_zwischenzug_detector": {
        "trigger_condition": "State S_t immediately follows a capture move m_{t-1} = Capture(A -> sq_X) or a direct threat to a high-value piece P_high, where the highest-prior policy response is the automatic recapture m_auto = Capture(B -> sq_X) or retreat of P_high.",
        "geometry_predicates": [
          "IntermediateCheck(m_z): m_z is a check (or mate threat) from a piece other than the recapturing piece, forcing King(Opponent) to a square sq_K' that blocks an opponent defensive ray or steps into a future fork/pin.",
          "CounterAttackOverride(m_z): m_z attacks an undefended opponent piece P_opp of value >= Value(CapturedPiece) or forces a queen trade (Qxc6!) that removes the opponent's tactical defender of sq_X.",
          "PseudoPinBreak(m_z): A piece P_pinned is nominally pinned along ray R to Queen/Rook, but moving P_pinned to capture with check or create a mate/promotion threat leaves the opponent unable to capture the exposed Queen/Rook without losing more material."
        ]
      },
      "comp_4_pgn_mining_filter_spec": {
        "pipeline_steps": [
          "1. Pre-condition: At ply t-1, Side A executes a capture on square X (or sacrifices a piece on X) leaving Side A's piece on X attacked by >= 1 Side B pieces.",
          "2. Candidate baseline: Side B has at least one legal recapture on square X at ply t.",
          "3. Filter condition: Side B plays a non-recapture move m_t != (*xX) at ply t (either a check, a capture on square Y != X, or a quiet threat to a piece on Y != X), AND at ply t+2 (or t+4) Side B completes the recapture on X or wins the piece on Y.",
          "4. Engine verification: Stockfish evaluation satisfies Eval(m_t) - Eval(best_immediate_recapture_on_X) >= +150 cp."
        ]
      }
    }
  }
]

```

---

### 4. Imagination & Traps ("Prophylaxis for Beggars") (`Comp 3` & `Comp 4`)

#### Source-Derived Rules (Techniques 7 and 8)

* **Imagination (Thinking Outside the Box / Unforcing Thinking):**
* Imagination is a trainable skill developed by solving endgame studies and analysing games with engines, moving the player to Avni's third stage of creativity where "the boundaries between the frames and their surroundings are not rigid".


* **Pattern Triggers in the Source:**
1. **Sacrifices on Guarded Empty Squares / Quiet Moves with No Immediate Threat:** Placing a piece on a square controlled by enemy pawns/pieces to undermine a defensive structure, clear a line/square for another piece, or paralyse enemy coordination (e.g., `13...Ba3!!` in *Krajina–Kozul* with no immediate threat; `19.Bh6!!` in *Nøhr–Nielsen*; `16.Bg6!!` in *Fressinet–Brunner*; `24.Bf5!!` in *Morozevich–Khismatullin*; `33...Ng3+!!` in *Gormally–Sutovsky* to vacate `f6` for the `b2`-bishop's diagonal).


2. **Underpromotions:** Promoting a pawn to a knight (`31...d1=N+!` after a queen sacrifice in *Danielsen–Aagaard*) or rook/bishop to deliver a royal fork or avoid stalemate.


3. **Desperados:** In positions where multiple pieces on both sides are hanging simultaneously, selling a doomed piece as dearly as possible (`14...Bxh2!!` and `13.Qxh6!!` in *Miles–Deep Thought*) or stepping out of the "slugfest" of mutual captures with an unexpected non-capturing move (`15.Nd5!!` in *Skovgaard–Haubro*; `26...Ne1!?` in *Dominguez–Smerdon*; `22.Nd6!!` in *Harikrishna–So*).


4. **Domination:** Restricting an enemy piece (such as a rook or knight) on an open board so all its legal squares are controlled or tactically mined, often using unforcing quiet moves or king chases (`35...Rb7!! 36.Nd6 Rb4!!` in *Leko–Bareev*; `30.Bh3!` in *Pavasovic–Bauer*; *Topko Study*).


5. **Stalemate / Zugzwang Self-Entombment:** Sacrificing all remaining mobile pieces or checking on guarded squares (`4.Bc6+!` in *Rinck Study*; `35...b6!!` in *Korchnoi–Vaganian*) to force stalemate.






* **Traps ("Prophylaxis for Beggars"):**
* When in an inferior or lost position where normal defensive moves fail, seek complex, non-obvious continuations rather than clear/simple ones.


* Read the opponent's mind to identify the move they naturally want to play (e.g., queening a passed pawn, capturing a hanging piece, or executing a natural attack), and play a move that appears to allow or provoke that natural continuation while concealing a tactical refutation one half-move deeper.


* **The Antidote to Traps:** Calculating "half a move longer"—pausing at the end of a natural variation to check the opponent's candidate moves—exposes concealed traps before stepping into them.





```json
[
  {
    "spec_type": "PedagogicalRuleSpec",
    "technique_number": 7,
    "technique_name": "Imagination",
    "target_components": ["Comp 3", "Comp 4"],
    "source_support_status": "Supported in Grandmaster Preparation: Calculation (pp. 8, 12, 22, 30, 38-39, 45, 47; Chapter 7 p. 163 is truncated in excerpt)[cite: 9, 13, 23, 31, 39, 40, 46, 48, 151] and Excelling at Chess Calculation (pp. 6-7, 12, 15-17, 23, 28-29, 52-61)[cite: 158, 159, 164, 167, 168, 169, 175, 180, 181, 204, 207, 209, 210, 211, 212, 213]. Component tags Comp 3/Comp 4 are unknown in source.",
    "source_derived_spec": {
      "core_principle": "Trainable ability to think outside rigid positional/tactical frames ('unforcing thinking'), recognizing that moves violating standard conventions (sacrificing on guarded empty squares, quiet moves during tactical melees, underpromotions, desperados, domination, and stalemate sacrifices) are valid candidates[cite: 9, 13, 167, 204].",
      "assumption_breaking_triggers": [
        "Guarded Empty-Square Sacrifice / Quiet Line-Opener: Moving a piece onto an empty square controlled by enemy pawns/pieces, or making a quiet move with no immediate threat, to undermine pawn chains, vacate a square/line for a friendly piece, or exploit tactical immunity via pins/back-rank mates (Krajina-Kozul: 13...Ba3!!; Nøhr-Nielsen: 19.Bh6!!; Morozevich-Khismatullin: 24.Bf5!!; Fressinet-Brunner: 16.Bg6!!; Gormally-Sutovsky: 33...Ng3+!!)[cite: 23, 39, 48, 158, 164].",
        "Underpromotion: Sacrificing material (such as a queen) to push a pawn to the 8th/1st rank and underpromote to a knight with check (Danielsen-Aagaard: 29...d2! and 31...d1=N+!) or to avoid stalemate[cite: 168, 175].",
        "Desperado & Stepping Out of the Capture Chain: When multiple pieces are simultaneously en prise, either sacrifice a doomed piece for maximum material/structural damage (Miles-Deep Thought: 14...Bxh2!! and 13.Qxh6!!; Liberzon-Dlugy: 35...Qxb4!!) or step out of the capture sequence altogether by moving a hanging piece to a square that creates a higher-priority threat (Skovgaard-Haubro: 15.Nd5!!; Harikrishna-So: 22.Nd6!!)[cite: 31, 112, 209, 210, 211].",
        "Domination: Using unforcing moves to control all escape squares of an enemy rook or knight on an open board, trapping it or forcing a draw by endless king pursuit (Leko-Bareev: 35...Rb7!! 36.Nd6 Rb4!!; Pavasovic-Bauer: 30.Bh3!; Topko Study)[cite: 40, 159, 211, 212, 213].",
        "Stalemate / Zugzwang Self-Sacrifice: In lost endgames or middlegames, sacrificing remaining mobile pieces or offering checks on guarded squares so the opponent's forced capture leaves zero legal moves (Rinck Study: 4.Bc6+!; Korchnoi-Vaganian: 35...b6!!)[cite: 168, 181, 207, 218]."
      ],
      "formal_algorithmic_thresholds": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_3_unforcing_move_generator": {
        "empty_square_sacrifice_trigger": "Generate moves that place a piece on an enemy-controlled empty square sq_E if: (a) capturing on sq_E opens a file/diagonal toward the enemy king or undefended queen/rook, or (b) vacating the origin square sq_O unblocks a friendly battery line.",
        "desperado_trigger": "When >= 2 friendly pieces and >= 1 enemy pieces are simultaneously en prise, evaluate all captures by the highest-value hanging friendly piece AND all jumps by that piece to squares creating a check or attack on an undefended enemy piece.",
        "domination_trigger": "Flag any enemy minor piece or rook whose legal mobility count after a quiet move drops to 0 safe squares (all destination squares have SEE < 0)."
      },
      "comp_4_pgn_pattern_miner": {
        "query_criteria": "Mine PGN games where the winning/drawing move m_t is: (1) a non-capturing move onto a square attacked by a lower-value enemy piece where SEE(m_t) < 0 at ply 1 but Eval(m_t) >= Eval(2nd_best) + 200 cp; (2) an underpromotion (=[NBR]); (3) a move played when >= 2 pieces per side are hanging; or (4) a sacrifice leading to a 0.00 stalemate evaluation from a <= -300 cp deficit."
      }
    }
  },
  {
    "spec_type": "PedagogicalRuleSpec",
    "technique_number": 8,
    "technique_name": "Traps ('Prophylaxis for Beggars')",
    "target_components": ["Comp 3", "Comp 4"],
    "source_support_status": "Supported in Grandmaster Preparation: Calculation (pp. 8, 12-14, 27, 79-80, 98, 134; Chapter 8 p. 199 is truncated in excerpt)[cite: 9, 13, 14, 15, 28, 80, 99, 135, 151] and Excelling at Chess Calculation (pp. 6-7, 50-51)[cite: 158, 159, 203]. Component tags Comp 3/Comp 4 are unknown in source.",
    "source_derived_spec": {
      "core_principle": "Prophylaxis for beggars: when in an inferior or lost position where normal defensive moves fail, seek complex positions, read the opponent's mind to anticipate their most natural/tempting continuation, and play a move that invites that continuation while concealing a refutation half a move deeper[cite: 13, 14, 15, 80].",
      "trap_construction_triggers": [
        "Inferior/Lost Position Pre-condition: Normal clear/simple continuations lose without a fight; the defender must maximize complexity and practical error probability[cite: 13, 15, 80].",
        "Baiting the Natural/Automatic Move: Play a move that leaves a tempting target (e.g., allowing an passed pawn to promote, leaving a pawn/piece seemingly capturable, or offering a natural-looking rook/queen trade) where the opponent normally stops calculating[cite: 15, 28, 80, 99, 135].",
        "Concealed Half-Move Refutation: Ensure that after the opponent's natural response, a hidden tactical blow (an intermediate check, a pin/interference sacrifice, or a sudden mating net) turns the tables or forces a draw[cite: 15, 28, 80, 99, 135].",
        "Antidote Rule: Calculate half a move longer by briefly checking the opponent's candidate moves at the end of any natural variation[cite: 15]."
      ],
      "source_paradigm_examples": [
        "Karim-Gupta (2012): In a lost position after 28.Qc7 Bxf3 29.e7, Black plays 29...Bh7!?, baiting the natural promotion 30.e8=Q?, which walks into 30...Re4! 31.Rxe4 fxe4 32.Qb5 e3! forcing a draw[cite: 80].",
        "Greet-Thompson (2011): 37...Rh8! saves the game and sets a trap for White's planned 38.Qxd3? Rh1 39.Kc2, which looks hopeless for Black until the concealed refutation 39...b3+! wins[cite: 28].",
        "Vachier-Lagrave-Wang Hao (2011): Facing mate on g5, Black plays 32...Nd3!!, baiting 33.Rxd3? which is refuted by the quiet 33...g5!! 34.Nxg5 Qxd3-+, as well as 33.Ng5? Nf4+ 34.Kg3 Rxb3+ 35.Kxf4 Bd2#[cite: 99].",
        "Kanak-Koitka (2011): After 42.hxg4!, Black plays the trap 42...hxg4!?, tempting White to avoid trading rooks with 43.Ra1? Qh4+ 44.Kg1 g3 45.Qb6, which is met by 45...Qh6!! and 46.Qa7? Re7!![cite: 135]."
      ],
      "formal_algorithmic_thresholds": "unknown"
    },
    "proposed_engineering_interpretation": {
      "comp_3_trap_move_selector": {
        "trigger_condition": "Root evaluation Eval(S0) <= LosingThreshold (e.g., -200 cp) and all candidate moves m_i have objective minimax evaluation <= LosingThreshold.",
        "deceptive_utility_function": "Select candidate move m_trap that maximizes: P_human(m_opp_natural | S0 + m_trap) * [Eval(S0 + m_trap + m_opp_natural + m_refutation) - Eval(S0)], where m_opp_natural is the opponent's highest-prior intuitive/greedy move (e.g., promotion, recapture, or material grab) that fails to a 1-ply deeper tactical refutation m_refutation (such as an intermezzo, pin, or mating net) while keeping objective loss bounded if the opponent finds the only correct bypass."
      },
      "comp_4_pgn_mining_filter_spec": {
        "pipeline_steps": [
          "1. Pre-condition: Side A is in an inferior/losing position (Eval <= -150 cp) at ply t.",
          "2. Move characteristics: Side A plays move m_t after which Side B has a high-prior intuitive/greedy move m_{t+1}^greedy (e.g., capturing a newly offered piece, recapturing, or promoting a pawn) and a non-obvious bypass move m_{t+1}^bypass.",
          "3. Refutation swing: Eval(m_{t+1}^bypass) remains Winning for Side B, but Eval(m_{t+1}^greedy) drops by >= 250 cp (to equality or Side A advantage) due to a unique tactical reply m_{t+2}^*."
        ]
      }
    }
  }
]

```