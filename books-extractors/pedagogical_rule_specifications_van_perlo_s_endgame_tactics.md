# Pedagogical Rule Specifications: *Van Perlo's Endgame Tactics*

## 1. Epistemic & Methodological Boundaries

To comply with strict source-fidelity and copyright constraints:
1. **No Verbatim Text or Copyrighted Positions:** No FEN strings, board reproductions, or verbatim prose passages are copied from the source text. All examples are referenced by diagram number, player names, and abstract geometric relationships.
2. **Source-Derived vs. Engineering Interpretation:** Every specification explicitly separates `"source_derived"` observations (principles, move sequences, and qualitative explanations stated by G.C. van Perlo or the New In Chess editors) from `"proposed_engineering_interpretation"` (formalized state predicates, coordinate geometry, and component-level trigger logic for `Comp 2` and `Comp 4`).
3. **Unsupported Fields Marked as `"unknown"`:** The source text is a qualitative, example-driven tactical treatise and does not define numerical evaluation thresholds, centipawn tolerances, search-depth bounds, or software component architectures (`Comp 2`, `Comp 4`). All such unstated quantitative or algorithmic parameters are explicitly set to `"unknown"`.

---

## 2. Source-Derived Theoretical Framework

### 2.1 The 3 Cardinal Rook Endgame Rules (Part III, Chapter 1, pp. 211–212; Part V, Chapter 1, pp. 752–753)
Van Perlo states that rook endgames lend themselves to technical-scientific treatment via three predominant rules, while practical play frequently hinges on tactical divergences ("venomous snakes in the grass") that override routine schematic play:
* **Cardinal Rule A (Passed Pawn Support & Tarrasch's Rule):** Passed pawns must be supported by the rook, and the defending side must attempt to prevent this. Tarrasch's rule states that the rook must be placed behind the passed pawn, whether it is one's own pawn or the enemy's.
* **Cardinal Rule B (Connected vs. Isolated Passed Pawns):** Connected passed pawns are nearly always stronger than isolated passed pawns in rook endgames.
* **Cardinal Rule C (Piece & King Activity):** Both the rook and the king must be active at all times. Passivity is punished more severely in rook endgames than in any other phase, and activity is often more important than material.

### 2.2 Taxonomy of Practical Divergence Traps & Exceptions
Across Parts I–V (with primary focus on Part III, Chapters 1–2, pp. 211–226, Chapter 8, pp. 547–556, and Part V, Chapters 1–3, pp. 752–825), the text documents specific geometric conditions where routine schematic play fails:
1. **Stalemate Divergence Traps:**
   * *Desperado / Rampant Rook Stalemate:* The defending king is self-incarcerated (no legal moves, no legal pawn moves), enabling the defending rook to give continuous checks on ranks/files or sacrifice itself directly on the promotion/checking line.
   * *Pseudo-Stalemate Blunder (King Luft):* The defender sacrifices a rook assuming a pawn advance stalemates the king, overlooking a quiet king step that vacates a square for the enemy king (Diagram 290, p. 217).
2. **Underpromotion Divergences (`f1R!`, `b1R!`, `gxf1B!`, `axb8B!`, `N+`):**
   * *Rook Underpromotion (`f1R!`, `b1R!`, `hxg1R`, `c8R!!`):* Chosen when promoting to a queen either (a) allows the defender's rook to sacrifice itself on a square guarded by the newly promoted queen's diagonal ray to force stalemate (Diagrams 231, 291, 1116, 1122, 1273), or (b) fails to stop perpetual check unless the promoting side avoids stalemate while controlling the file/rank.
   * *Bishop Underpromotion (`gxf1B!`, `h1B!!`, `a8B!`, `axb8B!`):* Chosen when capturing or promoting on the $8\text{th}$/$1\text{st}$ rank to a queen or rook would control an adjacent orthogonal square required as the sole legal flight square for a cornered enemy king (Diagrams 51, 102, 292, 308, 652, 823, 1121).
   * *Knight Underpromotion (`e8N+!`, `f8N+!!`, `c1N+`):* Chosen when promotion with check (forking king and rook/queen or delivering mate) is required to preempt an enemy queen promotion or perpetual check (Diagrams 392, 845, 1136, 1162, 1171).
3. **Ladder-Ascent & Ladder-Descent King Walks:**
   * *Ladder Ascent (Diagram 291, p. 218):* Against vertical rear checks by a lone rook, the attacking king zigzags forward across two adjacent files toward the checking rook until checks run out, forcing the defending rook to switch files or set a promotion-rank stalemate trap.
   * *Ladder Descent ("Lasker's Ladder", Diagram 337, p. 242; Saavedra, Diagram 231, p. 174):* In $R+P$ vs. $R+P$ (or $R$ vs. $P$), the attacking side uses alternating rook checks and king shelters on the rook's file to drive the enemy king down the ranks to create a cross-pin/skewer or promotion tactic.
4. **1-Tempo Checking-Distance & Rule-Override Exceptions:**
   * *Lucena/Salvio Premature Check Exception (Diagram 284, pp. 213–214):* When the defending king is on the short side (`h7` against an `f7` pawn), giving vertical rear checks (`Re1+?`, `Rd1+`) drives the attacking king into the shelter square in front of the pawn (`Kf8`), losing the 1 tempo required to switch the rook to the long side (`Rc8!` $\rightarrow$ `Ra8!`) and establish frontal blockade (`Rf8`).
   * *6th-Rank vs. 5th-Rank Interposition Exception (Diagram 285, p. 214):* With the defender's rook on the long side (`a`-file) and the pawn on `f6`, a lateral check on the $7\text{th}$ rank (`Ra7+`) blunders if the attacking rook sits on the $6\text{th}$ rank (`e6`), because the king steps to `f8`. If the attacking rook sits on the $5\text{th}$ rank (`e5`), `Ra7+!` succeeds because the rook can interpose on `e7`, blocking the $7\text{th}$ rank and allowing `Ra8`.
   * *Dogmatic Tarrasch's Rule Failure (Diagram 1133, p. 781):* Placing the rook behind the enemy passed pawn (`Ra3?`) before the pawn reaches the $7\text{th}$ rank deprives the rook of lateral checking distance along the $3\text{rd}$ rank and exposes the defending king to a mating net (`Kg6!`).
   * *Check-First vs. King-First Tempo Exception (Diagrams 798–800, 803–805, pp. 547–552):* In $R$ vs. $P$, marching the king before giving a cutoff/driving check loses $1$ tempo to "shouldering" or allows the enemy king to reach the stalemate corner.

---

## 3. Structured `PedagogicalRuleSpec` JSON Specifications

### 3.1 `Comp 2` Specification: Tactical Divergence & Exception Detector
In this specification, `Comp 2` is modeled as the tactical divergence and rule-override detection specification. All fields not explicitly grounded in the source text are marked `"unknown"`.

```json
{
  "schema_version": "PedagogicalRuleSpec_v1",
  "target_component": "Comp 2",
  "component_role_in_source": "unknown",
  "proposed_component_role": "Tactical Divergence, Stalemate/Underpromotion Trap, and Cardinal Rule Exception Detector",
  "numeric_thresholds_and_weights": "unknown",
  "search_depth_parameters": "unknown",
  "rules": [
    {
      "rule_id": "COMP2_TRAP_01_ROOK_UNDERPROMOTION_STALEMATE_AVOIDANCE",
      "category": "Endgame Divergence Traps (Venomous Snakes in the Grass)",
      "subcategory": "Ladder-Ascent King Walk & Rook Underpromotion",
      "source_citations": [
        "Part I, Ch. 1, Diagram 1 (Sajtar-Benko, 1954), pp. 19-20",
        "Part II, Ch. 4, Diagram 231 (Barbier/Saavedra, 1895), p. 174",
        "Part III, Ch. 2, Diagram 291 (Badestein-Otto, 1952), p. 218",
        "Part V, Ch. 2, Diagram 1116 (Nedela-Schmalz, 1992), p. 764",
        "Part V, Ch. 2, Diagram 1122 (Vasiukov-Tukmakov, 1976), p. 770",
        "Part V, Ch. 5, Diagram 1273 (Flores Alvarez-Letelier Martner, 1959), p. 920"
      ],
      "source_derived": {
        "phenomenon": "After a king walk up the board ('the ascent of the ladder') to evade vertical rook checks, or when a rook vacates the promotion square to prepare a desperado check/sacrifice, promoting to a queen blunders into stalemate or perpetual check.",
        "tactical_mechanism": "When the defending king has zero legal moves on the edge or corner and the defending rook can sacrifice itself on a square guarded by the diagonal ray of a newly promoted queen (e.g., Rb6+ or Rc4+ or Rf1+), queen promotion allows a forced draw. Underpromoting to a rook (e.g., f1R!, b1R!, c8R!!) eliminates the diagonal control over the stalemate/sacrifice square while maintaining orthogonal mating or winning threats.",
        "explicit_moves_cited": [
          "3.g8R! (Diagram 1)",
          "6.c8R!! (Diagram 231)",
          "6...f1R! after 1...Ke2 2.Re8+ Kd3 3.Rd8+ Ke4 4.Re8+ Kd5 5.Rd8+ Ke6 6.Rf8 (Diagram 291)",
          "1...b1R! after 1.Rh6 (Diagram 1116)",
          "1...hxg1R after 1.Rg1+ (Diagram 1122)",
          "1.f8R! avoiding 1.f8Q? Rf1+ 2.Bf4 Rxf4+! (Diagram 1273)"
        ]
      },
      "proposed_engineering_interpretation": {
        "geometric_preconditions": [
          "Promoting pawn is on rank 7 (for White) or rank 2 (for Black).",
          "Defending king has 0 legal moves, or will have 0 legal moves if thediagonal ray of a promoted queen covers its last flight square or forces a rook capture on a square attacked by the queen.",
          "Defending rook is positioned to either (a) sacrifice itself with check on a square attacked by the diagonal of the promotion square, or (b) deliver perpetual checks if the king cannot approach due to stalemate."
        ],
        "divergence_trigger": "Candidate move is standard queen promotion (P=Q) chosen by schematic material maximization.",
        "corrective_action": "Evaluate rook underpromotion (P=R) whenever P=Q induces a 0-legal-move state for the opponent king after a 1-ply or 2-ply desperado rook check.",
        "quantitative_cutoff": "unknown"
      }
    },
    {
      "rule_id": "COMP2_TRAP_02_MINOR_PIECE_UNDERPROMOTION",
      "category": "Endgame Divergence Traps (Venomous Snakes in the Grass)",
      "subcategory": "Bishop and Knight Underpromotions",
      "source_citations": [
        "Part I, Ch. 3, Diagram 51 (Wagner-Dührssen, 1927), p. 57",
        "Part II, Ch. 1, Diagram 102 (Reshko-Kaminsky, 1972), p. 91",
        "Part III, Ch. 2, Diagram 292 (Gufeld-Gulko, 1984), p. 219",
        "Part III, Ch. 2, Diagram 308 (Kholmov-Ehlvest, 1983), p. 229",
        "Part III, Ch. 3, Diagram 392 (Teschner-Richter, 1951), p. 284",
        "Part III, Ch. 6, Diagram 652 (Chan-Depasquale, 1985), pp. 451-452",
        "Part III, Ch. 8, Diagram 823 (Grischuk-Hua Lefong, 1994), pp. 562-563",
        "Part III, Ch. 8, Diagram 845 (Babushkin-Postnikov, 1969/70), pp. 576-577",
        "Part V, Ch. 2, Diagram 1121 (Pinzon-Del Pozo, 1959), p. 769",
        "Part V, Ch. 2, Diagram 1136 (Gutman-Feustel, 1982), p. 784",
        "Part V, Ch. 3, Diagram 1162 (Kacir-Smetana, 1960), p. 811",
        "Part V, Ch. 3, Diagram 1171 (Pedrag-Mlimoric, 1970), p. 821"
      ],
      "source_derived": {
        "phenomenon": "Routine promotion to a queen (or rook) either stalemates the enemy king by controlling an orthogonal flight square along the edge/file, or fails to deliver an immediate check/fork needed to stop enemy counter-promotion or perpetual check.",
        "tactical_mechanism": "1. Bishop Underpromotion (gxf1B!, h1B!!, a8B!, axb8B!, g1B!): Used when an orthogonal ray from the promotion square covers the enemy king's only remaining flight square (e.g., h3 when the king is on h2 and f3 is occupied by the attacking king, or a7/b8 when the king is in the corner), or when a long-diagonal X-ray defense fails against a bishop. 2. Knight Underpromotion (c1N+, e8N+!, f8N+!!): Used when an immediate L-shaped check or fork is required to win tempos, fork king and rook/queen, or deliver checkmate.",
        "explicit_moves_cited": [
          "4...gxf1B (or knight) after 1...Kf4 2.Kh3 g2 3.Kh2 Kf3! 4.Rf1+ (Diagram 292)",
          "2...h1B!! avoiding 2...h1Q 3.Ra8+! Qxa8 stalemate (Diagram 308)",
          "3.axb8B! after 1...Rf8! 2.Rb8! Rxb8 (Diagrams 823, 1121)",
          "2...g1B! after 1...g2! 2.Rxd3! (Diagram 652)",
          "2...c1N+ 3.Rxc1 bxc1N+ (Diagram 392)",
          "3.f8N+!! (Diagram 1136), 3.e8N+! (Diagram 1162), 4.e8N+!! (Diagram 1171)"
        ]
      },
      "proposed_engineering_interpretation": {
        "geometric_preconditions": [
          "Case A (Bishop Underpromotion): Enemy king is on an edge/corner file or rank at distance 1 or along the same file/rank as the promotion square; orthogonal ray from promotion square intersects the enemy king's sole legal flight square, OR enemy piece sacrifices on the opposite corner of the rank/diagonal.",
          "Case B (Knight Underpromotion): Enemy king is at knight-move distance ($|\\Delta x|, |\\Delta y| \\in \\{1, 2\\}, |\\Delta x| + |\\Delta y| = 3$) from the promotion square, and non-checking promotion allows enemy queen promotion with check, mate, or perpetual check."
        ],
        "divergence_trigger": "Standard promotion (P=Q) results in immediate stalemate, desperado rook sacrifice draw, or loss of initiative to enemy check.",
        "corrective_action": "Branch explicitly on P=B when orthogonal rays cause stalemate, and P=N when promotion with check is required.",
        "quantitative_cutoff": "unknown"
      }
    },
    {
      "rule_id": "COMP2_TRAP_03_RAMPANT_ROOK_AND_PSEUDO_STALEMATE",
      "category": "Endgame Divergence Traps (Venomous Snakes in the Grass)",
      "subcategory": "Stalemate Tricks & Pseudo-Stalemate Blunders",
      "source_citations": [
        "Part III, Ch. 2, Diagram 290 (Drimer-Ciocaltea, 1955), pp. 217-218",
        "Part III, Ch. 2, Diagram 293 (Heilman-Bernstein, 1901), p. 219",
        "Part III, Ch. 2, Diagram 298 (Khiut-Alalin, 1952), p. 222",
        "Part III, Ch. 2, Diagram 299 (Bernstein-Smyslov, 1946), p. 223",
        "Part III, Ch. 2, Diagram 303 (Plachetka-Farago, 1984), p. 226",
        "Part III, Ch. 7, Diagram 755 (Post-Nimzowitsch, 1905), pp. 518-519",
        "Part V, Ch. 2, Diagram 1117 (Yurtaev-Legky, 1981), p. 765"
      ],
      "source_derived": {
        "phenomenon": "1. True Rampant Rook: A side with a material advantage locks the enemy king in a corner or edge without legal moves (or allows the enemy to self-blockade), enabling the enemy rook to check infinitely along a file/rank or sacrifice itself on an adjacent square. 2. Pseudo-Stalemate Blunder: A player sacrifices a rook (e.g., 1...Rg8??) assuming the opponent must stalemate them after pawn advance, overlooking that the opponent's king can step away to open a flight square (3.Kg3!) before delivering a decisive check.",
        "tactical_mechanism": "In 4-rook and 2-rook endgames, the hunted king can only escape a rampant rook if it can reach the intersection of the rook lines (e.g., d7 in Diagram 755) without allowing a winning capture or back-rank mate. Conversely, in Diagram 299 (Bernstein-Smyslov), pushing a passed pawn to the 7th rank (2...b2??) while one's own king is stalemated on the edge (h3) allows the defender to sacrifice the rook for the pawn (3.Rxb2!) because 3...Rh2+ 4.Kf3 Rxb2 is stalemate.",
        "explicit_moves_cited": [
          "1...Rg8?? 2.Rxg8 h2 3.Kg3! Kg1 4.Kh3+ Kh1 5.Ra8 (Diagram 290)",
          "1...b3 2.Rb8 b2?? 3.Rxb2! Kg4 4.Kf1 (Diagram 299)",
          "1...Re4! 2.Rc2! (avoiding 2.fxe4 stalemate) (Diagram 303)"
        ]
      },
      "proposed_engineering_interpretation": {
        "geometric_preconditions": [
          "One side's king has 0 legal moves (or 0 safe moves after a pawn capture/advance) and all remaining friendly pawns are blocked.",
          "Active rook has an open checking line to the enemy king or can sacrifice itself for the advancing passed pawn."
        ],
        "divergence_trigger": "Advancing a passed pawn (e.g., b2??) or capturing a pawn/rook without verifying whether the opponent's king has 0 legal moves, OR resigning/accepting a draw without checking if the king can vacate a square (luft) while the enemy pawn is still 1 move from promotion.",
        "corrective_action": "Insert a king-move (e.g., 2...Ke5! in Diagram 299, or 3.Kg3! in Diagram 290) or an active rook interception move (2.Rc2! in Diagram 303) to break the 0-mobility constraint.",
        "quantitative_cutoff": "unknown"
      }
    },
    {
      "rule_id": "COMP2_EXCEPTION_01_LUCENA_SALVIO_CHECKING_DISTANCE",
      "category": "The 3 Cardinal Rook Endgame Rules vs. Tactical Exceptions",
      "subcategory": "1-Tempo Checking-Distance Error in R+P vs. R",
      "source_citations": [
        "Part III, Ch. 2, Diagram 284 (Sax-Tseshkovsky, 1975; Lucena/Salvio analysis), pp. 213-214",
        "Part III, Ch. 2, Diagram 285 (Miles-Benko, 1977; Steinitz-Blackburne, 1898), p. 214",
        "Part V, Ch. 3, Diagram 1153 (Csom-Hazai, 1986), pp. 800-801"
      ],
      "source_derived": {
        "cardinal_rule_referenced": "Cardinal Rule A (Tarrasch's Rule: rook behind the passed pawn) & Cardinal Rule C (Active Rook).",
        "tactical_exception": "1. In R+f-pawn vs. R with the defending king on the short side (h7), keeping the defending rook behind the passed pawn and giving vertical rear checks (2...Re1+? 3.Kd7 Rd1+ 4.Ke7 Re1+) is a fatal error ('venomous little snake in the grass'): the attacking king walks to f8, shielding itself from checks and threatening mate/promotion via Rg7+-Rg8+-Ke7. Instead, the defender must immediately abandon the rear file after 2.f7 and move the rook to the farthest file (2...Rc8! 3.Kd7 Ra8! 4.Kc6 Rf8) to maximize lateral checking distance. 2. When the defending rook is on the a-file (a2) and the pawn reaches f6 (with defending king on h7), a premature lateral check 4...Ra7+? blunders to 5.Kf8! if the attacking rook is on e6, whereas if the attacking rook is on e5 (Steinitz-Blackburne), 4...Ra7+! draws because 5.Re7 blocks the 7th rank. 3. In Csom-Hazai (Diagram 1153), an own pawn on a5 blocks the defending rook from reaching the a-file, restricting it to the b-file where the horizontal checking distance is 1 file too short (15...Rb8+ 16.Kd7 Rb7+ 17.Kc6!).",
        "explicit_moves_cited": [
          "1...Kh7! 2.f7 Rc8! (not 2...Re1+? 3.Kd7 Rd1+ 4.Ke7 Re1+ 5.Kf8) 3.Kd7 Ra8! 4.Kc6 Rf8 (Diagram 284)",
          "1.Re1 Rh2 2.Kf7 Ra2! 3.Re6+ Kh7! 4.f6 Ra8! (not 4...Ra7+? 5.Kf8!; contrast with rook on e5 where 4...Ra7+! 5.Re7 Ra8 draws) (Diagram 285)",
          "15.Rd2! (exploiting that Black's rook is restricted to the b-file, where checking distance is too short) (Diagram 1153)"
        ]
      },
      "proposed_engineering_interpretation": {
        "geometric_preconditions": [
          "Endgame is R+P vs. R (or reducible to it) with pawn on rank 6 or 7.",
          "Defending king is on the short side (e.g., h7/g7 against f-pawn or e-pawn).",
          "Distance between pawn file $f_p$ and defending rook file $f_r$ determines whether lateral checks hold: requires $|f_p - f_r| \\ge 3$ files (e.g., a-file vs. e/f-pawn; b-file vs. e-pawn is 1 file too short in Diagram 1153)."
        ],
        "divergence_trigger": "Defender plays a vertical check from behind (Re1+?) or a premature 7th-rank lateral check (Ra7+?) when the attacking rook does not have to self-block the 7th rank, allowing the attacking king to occupy the promotion square.",
        "corrective_action": "Suppress rear/lateral checks when the attacking king can step onto the promotion square (or approach the rook on a short-distance file); prioritize quiet rook relocation to the maximum-distance file (a-file) and frontal pin/blockade (Rf8/Ra8) whenever the attacking king leaves the pawn's file.",
        "quantitative_cutoff": "unknown"
      }
    },
    {
      "rule_id": "COMP2_EXCEPTION_02_DOGMATIC_TARRASCH_RULE_FAILURE",
      "category": "The 3 Cardinal Rook Endgame Rules vs. Tactical Exceptions",
      "subcategory": "Tarrasch's Rule Overridden by Mating Net or Checking Distance",
      "source_citations": [
        "Part III, Ch. 1, pp. 211-212",
        "Part III, Ch. 3, Diagram 399 (Frederiks-Armstrong, 1994/96), pp. 289-290",
        "Part V, Ch. 2, Diagram 1133 (Khodos-Polugaevsky, 1967), p. 781",
        "Part V, Ch. 2, Diagram 1130 (Eisinger-Haag, 1961), p. 779"
      ],
      "source_derived": {
        "cardinal_rule_referenced": "Cardinal Rule A (Tarrasch's Rule: rook must always be placed behind the passed pawn, whether own or enemy's).",
        "tactical_exception": "In Khodos-Polugaevsky (Diagram 1133),Van Perlo explicitly notes that slavishly following the rule 'Rook behind the passed pawn' by playing 1...Ra3? before White's pawn has advanced from a6 to a7 is a losing error: it deprives the black rook of lateral checking distance along the 3rd rank and allows White's king to weave a mating net (2.Kxg5 h3 3.Ra7+ Kg8 4.Kg6!). Black should instead wait on the 3rd rank (1...Rb3 or 1...Rc3) until after a6-a7. Conversely, in Frederiks-Armstrong (Diagram 399), abandoning the position behind the passed pawn to grab a pawn (1...Rf3? 2.a5 Rxf2 3.Ra4) hands the behind-the-pawn placement to the opponent and loses.",
        "explicit_moves_cited": [
          "1...Ra3? (instead of 1...Rb3 or 1...Rc3) 2.Kxg5 h3 3.Ra7+ Kg8 4.Kg6! (Diagram 1133)",
          "1.Kh3!? Rf3? 2.a5 Rxf2 3.Ra4 (Diagram 399)"
        ]
      },
      "proposed_engineering_interpretation": {
        "geometric_preconditions": [
          "Both sides have passed pawns (e.g., R+2P vs. R+2P or R+3P vs. R+2P).",
          "Defending king is near the edge (g8/h8) and vulnerable to a 7th/8th-rank rook + king mating net (Kg6 + Ra7/Ra8)."
        ],
        "divergence_trigger": "Placing the rook directly behind the enemy passed pawn on the 3rd/6th rank when doing so blocks the rook's own lateral checking rank and the enemy pawn has not yet advanced to the 7th rank.",
        "corrective_action": "Maintain lateral checking distance on an adjacent file along the rank (Rb3/Rc3) until the enemy pawn commits to the 7th rank, or prioritize king safety/intermediate check over static Tarrasch placement.",
        "quantitative_cutoff": "unknown"
      }
    }
  ]
}
```

---

### 3.2 `Comp 4` Specification: Pedagogical Coaching, Synthesis & Explanation Generator
In this specification, `Comp 4` is modeled as the pedagogical synthesis, diagnostic explanation, and coaching component that translates the tactical divergences and rule exceptions from *Van Perlo's Endgame Tactics* into structured instructional feedback. All unstated quantitative or architectural parameters are marked `"unknown"`.

```json
{
  "schema_version": "PedagogicalRuleSpec_v1",
  "target_component": "Comp 4",
  "component_role_in_source": "unknown",
  "proposed_component_role": "Pedagogical Coaching, Rule-vs-Exception Synthesis, and Cognitive Trap Diagnostic Specification",
  "numeric_thresholds_and_weights": "unknown",
  "scoring_rubric_parameters": "unknown",
  "rules": [
    {
      "rule_id": "COMP4_PED_01_SCHEMATIC_PLAY_VS_CONCRETE_DIVERGENCE",
      "category": "Endgame Divergence Traps (Venomous Snakes in the Grass)",
      "subcategory": "Cognitive & Psychological Trap Diagnosis",
      "source_citations": [
        "Foreword by G.C. van Perlo, p. 6",
        "Part III, Ch. 1 (Introduction), pp. 211-212",
        "Part V, Ch. 1 (Introduction), pp. 752-753",
        "Part V, Ch. 2 (Mieses-Paulsen, 1888; Van Perlo-Oim), p. 754"
      ],
      "source_derived": {
        "pedagogical_principle": "In the endgame, after hours of play, fatigue, time-trouble, and nerves cause players to play mechanically ('a tempo') or become hypnotized by a single schematic motif (such as cutting off the king or queening a pawn) while ignoring the opponent's concrete counter-threat.",
        "trainer_directive_from_source": "Always, under any circumstances and even in time trouble, check—even if only in a flash—whether the opponent's last move intends or threatens a concrete tactical trick (mate, stalemate, underpromotion, or intermediate check).",
        "explicit_examples_cited": [
          "Mieses-Paulsen (Diagram 1106, p. 754): Black mechanically cuts off the white king with 1...Rf2??, overlooking 2.Rd8 mate.",
          "Badestein-Otto (Diagram 291, p. 218) & Nedela-Schmalz (Diagram 1116, p. 764): Avoiding mechanical queen promotion in favor of 6...f1R! / 1...b1R! when the opponent's rook sets up a desperado stalemate check.",
          "Gufeld-Gulko (Diagram 292, p. 219): Answering the desperado 4.Rf1+ with 4...gxf1B! to avoid stalemating the king on h2."
        ]
      },
      "proposed_engineering_interpretation": {
        "diagnostic_classification": [
          "Schematic Tunnel Vision (playing a thematic rule move like cutting off the king or placing the rook behind the pawn without checking 1-ply/2-ply tactical refutations).",
          "Automatic Queen-Promotion Bias (failing to test whether P=Q induces stalemate or allows a rampant rook sacrifice on a queen-controlled diagonal square).",
          "Premature Resignation / Illusion of Inevitability ('Trompe l'oeil' — resigning or accepting a draw before verifying if a hidden stalemate, underpromotion, or king-luft move exists)."
        ],
        "coaching_feedback_template": "Identify the general principle the player attempted to follow, contrast it with the concrete geometric exception ('venomous snake in the grass') present on the board, and prompt the player to check for (1) opponent king legal-move count ($0$ moves = stalemate alert), (2) promotion-rank underpromotions ($R$, $B$, $N$), and (3) intermediate checks (*Zwischenschach*).",
        "quantitative_cutoff": "unknown"
      }
    },
    {
      "rule_id": "COMP4_PED_02_CARDINAL_ROOK_RULES_AND_TEMPO_EXCEPTIONS",
      "category": "The 3 Cardinal Rook Endgame Rules vs. Tactical Exceptions",
      "subcategory": "Check-First vs. King-First & Checking-Distance Pedagogy",
      "source_citations": [
        "Part III, Ch. 1, pp. 211-212",
        "Part III, Ch. 2, Diagrams 284-286, pp. 213-215",
        "Part III, Ch. 8, Diagrams 798-800 & 803-805 (Marshall-Duras, Fries Nielsen-Plachetka, Benko-Barcza, Byvshev-Simagin, Lerner-Dorfman, Diaz-Dominguez), pp. 547-552",
        "Part V, Ch. 3, Diagrams 1152-1153 (Olafsson-Tal, Csom-Hazai), pp. 800-801"
      ],
      "source_derived": {
        "pedagogical_principle": "While the 3 Cardinal Rules (Tarrasch's rule, connected passed pawns, and rook/king activity) govern rook endgames generally, concrete 1-tempo calculations override schematic rule application in critical positions.",
        "sub_rules_derived_from_source": [
          "Sub-Rule 1 (Long-Side Transition over Rear Checks): In R+P vs. R with the defending king on the short side, do not give vertical rear checks that drive the attacking king onto the promotion square; immediately move the rook to the farthest file (a-file) to establish lateral checking distance or frontal blockade (Diagrams 284, 285).",
          "Sub-Rule 2 (First Give Check / Cut Off the King, Then Bring the King): In R vs. P endgames, approaching with the king on move 1 (e.g., 1.Kd2?? in Diagram 798, 1.Kc6? in Diagram 799, 1...Kc2? in Diagram 803, 1.Kb7? in Diagram 804, 2.Kd6? in Diagram 805) loses 1 tempo to enemy king 'shouldering' or allows the enemy king to enter the stalemate corner. The rook side must first give a check or cut off the enemy king along a rank/file, and only then march the king.",
          "Sub-Rule 3 (Activity Over Material): In pure rook endgames, capturing a pawn at the cost of allowing the opponent's rook or king to become active (e.g., 1.Rxa4? in Diagram 1152 instead of 1.d7!; 1...Rxh4? in Diagram 367 instead of 1...Kg3) turns a win into a draw or a draw into a loss."
        ]
      },
      "proposed_engineering_interpretation": {
        "pedagogical_rule_hierarchy": [
          "Priority 1: Concrete 1-tempo calculation (mate, stalemate, promotion with check, king shelter on promotion square, cutoff/shouldering tempo).",
          "Priority 2: Cardinal Rule C (Rook and King Activity / Initiative — sacrificing or ignoring a pawn to cross the 5th rank or cut off the enemy king).",
          "Priority 3: Cardinal Rule A & B (Static Tarrasch placement behind passed pawns and connected passed pawn structure)."
        ],
        "diagnostic_trigger": "Player selects a move that satisfies Priority 3 (e.g., placing rook behind pawn or marching king toward pawn) or captures a pawn, but violates Priority 1 or Priority 2 by 1 tempo.",
        "coaching_intervention": "Demonstrate the exact 1-tempo refutation line (e.g., how the enemy king reaches the promotion shelter square f8 after premature checks, or how 'shouldering' delays the king if the rook cutoff is omitted on move 1).",
        "quantitative_cutoff": "unknown"
      }
    }
  ]
}
```

---

## 4. Summary Matrix of Source-Derived Cases vs. Formalized Conditions

| Theme / Rule Category | Source Reference (Diagram & Pages) | Source-Derived Rule / Exception | Formalized Geometric Condition (Engineering Interpretation) |
| :--- | :--- | :--- | :--- |
| **Lucena / Salvio Premature Check Trap** | Diag. 284 (Sax–Tseshkovsky), pp. 213–214 | After $1\dots\text{Kh7!}~2.\text{f7}$, $2\dots\text{Rc8!}$ (followed by $\text{Ra8!}$ and $\text{Rf8}$) draws; $2\dots\text{Re1+?}$ loses because White's king walks to $\text{f8}$. | Defending king on short side ($\text{h7}$); pawn on $7\text{th}$ rank ($\text{f7}$). Rear checks ($\Delta y$ checks on $e$-file) reduce king distance to promotion square to $0$ ($\text{Kf8}$) with no further checks available. |
| **Lateral Check $6\text{th}$- vs. $5\text{th}$-Rank Exception** | Diag. 285 (Miles–Benko / Steinitz–Blackburne), p. 214 | With pawn on $\text{f6}$ and king on $\text{f7}$, $4\dots\text{Ra7+?}$ loses if White's rook is on $\text{e6}$ ($5.\text{Kf8!}$), but draws if White's rook is on $\text{e5}$ ($5.\text{Re7 Ra8}$). | Checking distance on $a$-file ($\Delta x \ge 4$). If attacking rook is on rank $6$, it cannot interpose on rank $7$ without vacating rank $6$, so king steps to rank $8$. If on rank $5$, $\text{Re7}$ self-blocks rank $7$. |
| **Ladder-Ascent & Rook Underpromotion** | Diag. 291 (Badestein–Otto), p. 218; Diag. 1116, p. 764 | King zigzags up $d/e$-files ($\text{Ke2-d3-e4-d5-e6}$) against rear checks; when rook plays $6.\text{Rf8}$, Black plays $6\dots\text{f1R!}$ to avoid stalemate/perpetual. | Attacking king ascends $\Delta y = +1$ per check across files $f, f\pm 1$ until $|y_K - y_R| = 1$. When defender's rook aligns with promotion square or cornered king has $0$ legal moves, $\text{P=Q}$ induces diagonal stalemate trap; $\text{P=R}$ wins. |
| **Desperado Check & Bishop Underpromotion** | Diag. 292 (Gufeld–Gulko), p. 219; Diag. 308, p. 229 | After $1\dots\text{Kf4}~2.\text{Kh3 g2}~3.\text{Kh2 Kf3!}~4.\text{Rf1+}$, Black plays $4\dots\text{gxf1B!}$ (or $\text{N}$) so White's king is not stalemated on $\text{h2}$. | Defending king on $\text{h2}$, attacking king on $\text{f3}$ (controlling $\text{g2, g3, g4}$), pawn on $\text{h4}$ blocked. Orthogonal ray from $\text{f1}$ controls $\text{h1}$, and queen diagonal from $\text{f1}$ controls $\text{h3}$ (stalemate). $\text{P=B}$ leaves $\text{h1}$ or non-diagonal squares unattacked. |
| **Dogmatic Tarrasch Rule Failure** | Diag. 1133 (Khodos–Polugaevsky), p. 781 | Playing $1\dots\text{Ra3?}$ ("rook behind passed pawn") before White plays $\text{a6-a7}$ loses lateral checking distance and allows $4.\text{Kg6!}$ mating net. | Enemy passed pawn on $\text{a6}$ (not yet $\text{a7}$); defending king on edge ($\text{g8/h8}$). Occupying $\text{a3}$ removes lateral checking distance $|\Delta x|$ along rank $3$, allowing enemy king + rook mating net. |
| **"First Give Check, Then Bring the King"** | Diags. 798–800, 803–805, pp. 547–552 | In $R$ vs. $P$, moving the king first loses $1$ tempo to "shouldering" or stalemate corner entry; rook must check/cut off the enemy king first. | $R$ vs. $P$ race where $|t_{\text{king}} - t_{\text{pawn}}| \le 1$ tempo. Immediate king approach allows enemy king to occupy the opposition/shouldering square or $\text{h1/a1}$ corner; prior rook check/cutoff forces enemy king back $1$ file/rank. |