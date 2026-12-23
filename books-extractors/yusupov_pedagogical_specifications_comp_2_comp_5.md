# Pedagogical & Algorithmic Specifications: GM Artur Yusupov Training Series (`Comp 2` & `Comp 5`)

## Scope & Source Corpus
This specification is extracted from the provided volumes of GM Artur Yusupov's training series published by Quality Chess:
* **Tier 1 — *The Fundamentals*** (German edition: *Tigersprung auf DWZ 1500*): *Build Up Your Chess 1*, *Boost Your Chess 1*, *Chess Evolution 1*, and *Revision & Exam 1*.
* **Tier 2 — *Beyond the Basics*** (German edition: *Tigersprung auf DWZ 1800*): *Build Up Your Chess 2*, *Boost Your Chess 2*, and *Chess Evolution 2*.
* **Tier 3 — *Mastery*** (German edition: *Tigersprung auf DWZ 2100*): *Build Up Your Chess 3*.

In accordance with strict extraction constraints, every section below separates **Source-Derived Rules** (explicitly stated or directly observable in Yusupov's scoring rubrics) from **Proposed Engineering Interpretations** (formalizations required to implement the rules in a software engine), and marks any unstated algorithmic parameters as **`unknown` (not specified in source)**.

---

## 1. Multi-Point DAG Grading Rubric (`Comp 2`)

### 1.1 Source-Derived Global Parameters
1. **Exercise Difficulty & Point Ceiling**:
   * Every test consists of $12$ positions (or $6$ positions per chapter test in *Revision & Exam 1*, and $24$ positions in each book's *Final Test*).
   * Each position is assigned $1$ to $4$ stars ($\star$ to $\star\star\star\star$).
   * **Explicit Rule** (*Introduction*, p. 7 in all volumes): *"The stars near the number of each exercise indicate the level of difficulty and, at the same time, the maximum number of points which you can earn for the correct solution with all necessary variations ($\star = 1\text{ point}$)."*
2. **Two-Attempt Solving Protocol**:
   * **Attempt 1 (Visualization Only)**: The student must attempt to solve the position without moving the pieces on the board.
   * **Attempt 2 (Board Manipulation Allowed)**: If the student cannot find the solution after $5\text{ to }10\text{ minutes}$ (*Revision & Exam 1*, p. 7), they must try for a second time for approximately $10\text{ minutes}$, during which moving the pieces is permitted to search for new ideas.
   * **Written Solution Tree Requirement**: The student must write down all necessary variations before comparing their solution tree against the book's solution rubric.
   * **Point Deduction for Attempt 2**: **`unknown` (not specified in source)**. The source text prescribes the two-attempt protocol but does not specify a point penalty for solving a position on the second attempt while moving pieces.

---

### 1.2 Rule (a): When the Root Move Deserves $0\text{ Points}$ vs. $1+\text{ Points}$

#### A. Source-Derived Rules
Across the solution rubrics, Yusupov distributes the $1$, $2$, $3$, or $4$ points across nodes of the solution Directed Acyclic Graph (DAG) according to four distinct structural patterns:

1. **Root Move $= 0\text{ Points}$ (Deferred / Continuation-Dependent Scoring)**:
   * **Pattern A1 — Sacrificial or Forcing Root Moves Requiring Justification**: When the root move (ply $1$) is a piece sacrifice, an obvious check, or a natural capture whose validity depends entirely on seeing a subsequent tactical punchline at ply $3$–$7$, Yusupov assigns **$0\text{ points}$** to the root move itself and places the point marker(s) on the decisive follow-up move(s) or terminal mate.
     * *Source Citations*:
       * *Build Up 1*, Ch. 1, Ex. 1-10 ($\star\star\star$): Ply 1 (`1...Ng3!!`) and Ply 3 (`2...Ne2+`) carry $0\text{ points}$; Ply 5 (`3...Qxh2+!!`) carries $2\text{ points}$, and Ply 7 (`4...Rh8+`) carries $1\text{ point}$.
       * *Build Up 1*, Ch. 1, Ex. 1-12 ($\star\star$): Ply 1 (`1.Qxc6+!!`) carries $0\text{ points}$; Ply 3 (`2.Ba6#`) carries $2\text{ points}$.
       * *Build Up 1*, Ch. 5, Ex. 5-4 ($\star\star$): Ply 1 (`1.Qxe5+!!`) carries $0\text{ points}$; Ply 3 (`2.Bf6+!`) carries $1\text{ point}$, and Ply 5 (`3.Bg7+!!`) carries $1\text{ point}$.
       * *Build Up 3*, Ch. 4, Ex. 4-11 ($\star\star\star$): Plies 1–6 (the preparatory king march `1.Kf4 b2 2.Ke3 Kb3 3.Kd2 Ka2`) carry $0\text{ points}$; Ply 7 (`4.Rc4!`) carries $1\text{ point}$, Ply 9 (`5.g4`) carries $1\text{ point}$, and the final variation (`5...Kxa1 6.Ke3! ... 8.Rb4+-`) carries $1\text{ point}$.
   * **Pattern A2 — Bundled Multi-Move Mate Problems**: In *Chess Evolution 1*, Ch. 20 (*Mate in three moves*, Ex. 20-1 to 20-12, all $\star\star$), the instructions state that the student must write down the first two moves and be certain of mate on move $3$. The root move alone earns **$0\text{ points}$**; the full $2\text{ points}$ are awarded as a single block at the completion of the 3-move mating net.
   * **Pattern A3 — "Find the Trap / Avoid the Blunder" Exercises**: In chapters where the exercise presents a position right before a historical game blunder (e.g., *Boost 1* Ch. 9 Ex. 9-3, 9-4, 9-9, 9-10; *Boost 2* Ch. 15 Ex. 15-3, 15-7, 15-10; *Evolution 2* Ch. 5 Ex. 5-8, 5-9, 5-10, 5-11 and Ch. 13 Ex. 13-4, 13-10), playing the historical blunder at the root earns **$0\text{ points}$**. Instead, $1\text{ point}$ is awarded for rejecting the blunder in favor of a sound root move, and $1\text{ additional point}$ is awarded for identifying the opponent's refutation of the trap.
   * **Pattern A4 — Pre-Move Static Evaluation Split**: In *Build Up 1*, Ch. 16 (*Queen against pawn*, Ex. 16-1 to 16-12), $1\text{ point}$ is explicitly awarded for the pre-move **position evaluation** (`+-`, `=`, or `-+`), while the remaining $1\text{ to }2\text{ points}$ are awarded at the key technical move(s).

2. **Root Move $= 1\text{ Point}$ (Incremental Milestone Scoring)**:
   * **Pattern B1 — Single-Star ($\star$) Tactical/Endgame Exercises**: The root move (paired with its immediate forced resolution) earns $1\text{ point}$.
   * **Pattern B2 — Multi-Star ($\star\star$ to $\star\star\star\star$) Calculation Trees with Distinct Hurdles**: The root move earns $1\text{ point}$ (or $2\text{ points}$) immediately when finding the initial breakthrough, quiet move, or sacrifice is an independent conceptual hurdle, while the remaining points are attached to subsequent critical choices (e.g., ply $3$, ply $5$, or defensive sidelines).
     * *Source Citations*:
       * *Build Up 1*, Ch. 4, Ex. 4-8 ($\star\star\star$): `1.Kb3! (1 point)` $\rightarrow$ `2.Kc2! (1 point)` $\rightarrow$ `4.c5! (1 point)`.
       * *Build Up 3*, Ch. 1, Ex. 1-1 ($\star\star\star$): `30.e6! (1 point)` $\rightarrow$ `32.Rxd5!! (1 point)` $\rightarrow$ `33.Bf8+! ... (1 point for these side lines)`.

3. **Root Move $= 2$, $3$, or $4\text{ Points}$ (Full-Weight Strategic/Positional Root Scoring)**:
   * **Pattern C — Strategic, Positional, and Opening Decisions**: In chapters focused on strategy, positional play, and openings (e.g., *Build Up 1* Ch. 3, 8, 14, 20; *Build Up 2* Ch. 2, 4, 6, 8; *Boost 2* Ch. 2, 4, 6, 9, 11, 14, 17, 18, 21, 23; *Evolution 2* Ch. 2, 4, 6, 9, 11, 12, 14, 17, 18, 20, 21, 23, 24; *Build Up 3* Ch. 2, 5), the root move itself frequently carries the **entire point value** ($2$, $3$, or $4\text{ points}$, such as `1.b3! (4 points)` in *Build Up 2* Ex. 2-2) at ply $1$, because the test measures the student's ability to formulate the right strategic plan or prophylactic move rather than calculate a deep forcing tree.

#### B. Proposed Engineering Interpretation (Root Scoring Algorithm)
* Represent each exercise solution as a weighted DAG $G = (V, E)$ where total base weight $\sum_{v \in V_{\text{main}}} w(v) = S$ (the star rating $S \in \{1, 2, 3, 4\}$).
* Assign $w(v_{\text{root}}) = 0$ if and only if:
  1. $v_{\text{root}}$ is a sacrifice or check that loses material unless a non-trivial move at depth $d \ge 3$ is found, OR
  2. The exercise is a fixed-depth mate problem (e.g., Mate in 2 or Mate in 3) where points are bundled at the terminal mate node.
* Assign $w(v_{\text{root}}) = S$ (full weight at root) when the chapter category is `Positional Play`, `Strategy`, or `Opening` and no forced tactical continuation is required to justify the move's soundness.
* Assign $0 < w(v_{\text{root}}) < S$ when the exercise is a multi-step calculation/endgame problem where both the initial candidate move and subsequent follow-up plies/branches represent distinct non-trivial decisions.

---

### 1.3 Rule (b): Opponent Defensive Replies Carrying Bonus / Extra Points

#### A. Source-Derived Rules
Yusupov explicitly attaches points to opponent defensive replies (sub-variations branching off the main game line) in four specific scenarios:

1. **Acceptance vs. Refusal of a Sacrifice (Dual-Branch Verification)**:
   * When the root move offers a sacrifice and the opponent can either accept it (entering a mating net or windmill) or decline it (entering a material-gain or positional line), points are split across both opponent replies.
   * *Source Citations*:
     * *Boost 1*, Ch. 1, Ex. 1-1 ($\star\star$): `1.Qxg5!!` — refuting `1...Bxh3` earns $1\text{ point}$; refuting `1...hxg5` via the windmill earns `another 1 point for this variation`.
     * *Evolution 2*, Ch. 13, Ex. 13-2 ($\star\star\star$): `18.Bxh7+! Kxh7 19.Qh5+ Kg8 20.Bxg7! (1 point)` — refuting the decline `20...f5` / `20...f6` with `21.Qh8+ Kf7 22.Bxf8` earns `1 point for this variation`, while refuting the acceptance `20...Kxg7 21.Qg5+ Kh8 22.Qf6+!` earns `another 1 point`.
2. **Most Tenacious Non-Game Defense (Engine/Analytical Resistance)**:
   * When the historical opponent played a weak move or resigned prematurely, Yusupov requires the student to refute the most stubborn objective defense in a sub-variation.
   * *Source Citations*:
     * *Build Up 1*, Ch. 3, Ex. 3-6 ($\star\star\star$): `1...Nd4! (2 points)` — accounting for the stubborn counter-check `2.Nc7+!` earns `1 extra point if you took this reply into consideration`.
     * *Evolution 2*, Ch. 3, Ex. 3-8 ($\star\star\star$): `1.Nf5! (1 point)` — refuting the resilient `1...Bf7!` (instead of the game blunder `1...Qf8??`) via `2.Nh6+ Kg7 3.Nxf7 Re6! 4.Nd6+` earns `1 point for this variation`.
     * *Evolution 2*, Ch. 19, Ex. 19-2 ($\star\star\star$): `15.Nd5! (2 points)` — refuting `15...Nd4` with `16.Ndxe7+ Kh8 17.Ng6+! hxg6 18.e7` earns `1 point for this variation`.
3. **Divergent King Escapes / Geometry Branches**:
   * When the defending king has multiple legal flight squares that require different mating patterns or quiet follow-up moves, refuting the secondary flight square(s) carries $1\text{ point}$.
   * *Source Citations*:
     * *Evolution 1*, Ch. 1, Ex. 1-4 ($\star\star\star$): After `1.Bxf6+! Kxf6 2.Qd8+ (1 point)`, mating against `2...Kg6` and `2...Kf5` earns `1 point for these variations`, while mating against `2...Kg7` earns `another 1 point`.
4. **Opponent Counter-Tactics, Stalemate Traps, and Refutations of Tempting Errors**:
   * In endgame and calculation chapters, Yusupov awards $1\text{ point}$ (or $1\text{ bonus point}$) for calculating why a tempting alternative root move or greedy capture fails to a hidden opponent resource (stalemate, intermediate check, or counter-pin).
   * *Source Citations*:
     * *Build Up 3*, Ch. 3, Ex. 3-2 ($\star\star\star\star$): `1.Ka1!! (2 points)` + `An extra 1 point, if you saw why the other king moves do not win: a) 1.Kb2? ... b) 1.Kb1? ...` + `1 point for this variation` (`5...d3 6.cxd3 Kxb3 7.Kd2+-`).
     * *Build Up 3*, Ch. 3, Ex. 3-4 ($\star\star\star$): `1...Kb7!= (1 point)` + `1 point if you also worked out why the other bad moves lose` + `another 1 point for this variation` (`2.a6+ Ka7! 3.b6+ Kxa6! 4.bxc7 Kb7 5.cxd6 Kc8=`).
     * *Boost 1*, Ch. 5, Ex. 5-9 ($\star\star\star$): `1.Rcc7! (2 points)` + `1 bonus point for this variation` (`3.Qe1+! Ne4 4.Nxe4 Rd1 5.Nd6+ Kd8 6.Rcd7#`) + `1 bonus point` for the alternative `1.Rd7+` line.

#### B. Proposed Engineering Interpretation (Sub-Variation Weighting)
* In an interactive grading engine, classify opponent replies at node $u$ into:
  * **Trivial/Dominated Replies** ($w = 0$): Replies where the refutation is a 1-ply recapture or immediate mate in 1.
  * **Critical Defensive Branches** ($w \ge 1$): Replies where (i) the opponent declines a sacrifice, (ii) the opponent plays the tablebase/engine best resistance requiring a distinct tactical motif (e.g., quiet move, intermediate check, opposition), or (iii) the opponent sets a stalemate/perpetual-check trap.
* **Bonus Points Handling**: Yusupov distinguishes between **base variation points** (which sum to the star rating $S$) and **bonus points** (`1 bonus point for this variation`), which allow a student to earn $+1$ extra point on an exercise if they calculate an optional deep sideline.

---

### 1.4 Rule (c): Critical Sub-Variation Omission Penalty & Partial/Consolation Credit

#### A. Source-Derived Rules
1. **Omission of Required Sub-Variations (Node Forfeiture)**:
   * Because Yusupov explicitly partitions the exercise's star total across the main line and critical sub-variations, omitting a required sub-variation forfeits the exact point(s) assigned to that branch.
   * Where Yusupov labels a multi-move sequence with `(another 1 point for the whole variation)`, omitting any critical ply within that sequence yields $0\text{ points}$ for that block.
2. **Wrong Move Order Penalty**:
   * Executing the correct thematic idea in an inaccurate move order that allows the opponent a defensive resource forfeits the main line points and receives either **$0\text{ points}$** (if it loses/blunders) or **$1\text{ consolation point}$** (if it still leads to a playable/unclear game or a much harder win).
   * *Source Citations*:
     * *Evolution 1*, Ch. 9, Ex. 9-7 ($\star\star\star$): Playing `1.Rd7+!!` and its variation earns $2\text{ points}$; playing the game move order `1.Bb6+?! Rc7 2.Rd7+!` earns `only 1 consolation point if you opted for this move order; Black can put up a defence!`, and failing to find `6...Kc8!` later forfeits the final point.
     * *Build Up 1*, Ch. 22, Ex. 22-3 ($\star\star$): `1.a6! bxa6 2.f7+! (2 points)`, whereas reversing the move order with `1.f7+? Rxf7 2.a6` earns `1 consolation point` because `2...b5!` wins for Black.
3. **Suboptimal Candidate Move Hierarchy (Partial Credit vs. Consolation Points)**:
   * Yusupov explicitly grades second-best and third-best root moves using a multi-tiered partial credit scale:
     * **Full Credit ($S\text{ points}$)**: The optimal move (or an explicitly listed equivalent win, e.g., `(also 2 points)`).
     * **Intermediate Partial Credit ($1\text{ to }2\text{ points}$ in $3\text{--}4\text{ star}$ problems)**: A sound, good move that retains an advantage or wins more slowly/complexly than the optimal continuation (e.g., *Build Up 1* Ex. 3-2: `7.d5! (3 points)`, `7.e5!? (2 points)`, `7.Nc3 / 7.0-0 / 7.Bg5 (1 point)`).
     * **Consolation Credit (`1 consolation point`)**: A natural developing move, passive defense, or thematic try that misses the sharpest tactical/strategic point or allows the opponent to equalize.
4. **Negative Scoring**:
   * **Explicit Rule**: There are **no negative point deductions** (below $0$) for any single exercise in any volume of the series. The minimum score on any exercise is $0\text{ points}$.

#### B. Proposed Engineering Interpretation (DAG Grading Function)
For a position with star rating $S$, let $T_{\text{student}}$ be the student's submitted move tree:
$$\text{Score}(T_{\text{student}}) = \min\left(S + B_{\max},\; \sum_{v \in V(G)} w(v) \cdot \mathbb{I}(v \in T_{\text{student}})\right)$$
where:
* If the student's root move $r \notin R_{\text{optimal}}$ but $r \in R_{\text{consolation}}$, $\text{Score}(T_{\text{student}}) = w_{\text{consolation}}(r) \in \{1, 2\}$ (halting further main-line point accumulation).
* If the student's root move $r \in R_{\text{optimal}}$, the student earns $w(r)$ plus the sum of weights $w(v)$ for every required main-line continuation node and defensive sub-variation branch $v$ that is completely and accurately resolved in $T_{\text{student}}$.

---

## 2. Spiral Progression & Mastery Thresholds (`Comp 5`)

### 2.1 Source-Derived Elo Tiers vs. Prompt Labels
* **Clarification of Source Text Elo Bands**:
  * In the *Introduction* (p. 6 of all volumes), Yusupov explicitly defines the three annual stages of his academy programme as:
    * **Stage 1 (*The Fundamentals* — Volumes 1–3 & *Revision & Exam 1*)**: **Under Elo 1500** (German title: *Tigersprung auf DWZ 1500*; building foundations to cross Elo 1500).
    * **Stage 2 (*Beyond the Basics* — Volumes 1–3)**: **Under Elo 1800** (*Build Up 2* Introduction, p. 6: *"aimed at players whose playing level lies between Elo 1500 and 1800... to cross the barrier of 1800"*).
    * **Stage 3 (*Mastery* — Volumes 1–3)**: **Under Elo 2100** (German title: *Tigersprung auf DWZ 2100*; aimed at players between Elo 1800 and 2100 to cross the 2100 barrier).
  * *Note on Prompt Labels*: The prompt's parenthetical shift (`1500–1800`, `1800–2100`, `2100–2300+`) is an external user/engineering mapping (e.g., mapping FIDE/DWZ to online ratings such as Lichess/Chess.com); in the source text, the three tiers correspond to **$<1500$**, **$1500\text{--}1800$**, and **$1800\text{--}2100$** FIDE/DWZ.

---

### 2.2 Spiral Progression Across the Three Tiers (Source-Derived Curriculum Map)

Yusupov's curriculum spirals across all six domains (**Tactics, Positional Play, Strategy, Calculating Variations, Opening, Endgame**). Below is the exact skill transition extracted from the chapters present in the provided books across the three tiers:

| Theme / Domain | Tier 1: *The Fundamentals* (`<1500` / Vol. 1) | Tier 2: *Beyond the Basics* (`1500–1800` / Vol. 2) | Tier 3: *Mastery* (`1800–2100` / Vol. 3) |
| :--- | :--- | :--- | :--- |
| **1. Combinations Involving Promotion** *(Build Up 1 Ch. 19, 21; Evolution 1 Ch. 19 $\rightarrow$ Boost 2 Ch. 10, 13; Evolution 2 Ch. 10 $\rightarrow$ Build Up 3 Ch. 1)* | **Elementary Promotion Tactics**: Simple 3v3 pawn breakthroughs (Cozio), basic deflection/decoy of a single blockading piece, double attack threatening a knight and promotion, underpromotion to a knight with check/fork, and two connected passed pawns on the 6th rank vs. a lone rook. ($1\text{--}2\text{ stars}$, Max $20\text{--}21\text{ pts}$). | **Interference, Blocking & Pawn Phalanx**: Line-blocking combinations (`1...Bd6!!` interference) to sever defensive communication along files/diagonals, decoying defenders to block their own king/pawns, and sacrificing the exchange or a rook to advance a connected central/queenside pawn phalanx. ($1\text{--}3\text{ stars}$, Max $18\text{--}27\text{ pts}$). | **Multi-Phase Middlegame & Endgame Promotion Combinations**: Sacrificing pieces (`74...b4!!`, `1...Bxb2!!`) to create passed pawns that shatter fortresses, using far-advanced pawns as a mating net weapon (`14...Rh1!! 15.Kxh1 g2+`), quiet intermediate moves prior to queening, and counter-attacking with a newly promoted queen. ($1\text{--}4\text{ stars}$, Max $27\text{ pts}$). |
| **2. Pawn Endings** *(Build Up 1 Ch. 4, 10; Boost 1 Ch. 24; Evolution 1 Ch. 4 $\rightarrow$ Build Up 2 Ch. 10, 20, 24 $\rightarrow$ Build Up 3 Ch. 3)* | **Foundational Geometry & Opposition**: Key squares, rule of the square, direct/distant/diagonal opposition, flanking, rook-pawn stalemate draws, reserve tempi, and basic conversion of an extra pawn (deflection plan, semi-stalemate, $g+h$ vs. $h$-pawn colour rule). ($1\text{--}4\text{ stars}$, Max $16\text{--}26\text{ pts}$). | **Complex Zugzwang & Mined Squares**: Mutual zugzwang, corresponding/mined squares, triangulation, pawn breakthroughs in multi-pawn structures, and accurate evaluation of transitions into pawn endings. ($1\text{--}3\text{ stars}$). | **Deep Concrete Calculation Without Moving Pieces**: Exhaustive tree calculation ($10\text{--}15+\text{ plies}$) in complex multi-pawn endgames; combining distant corresponding-square manoeuvres with strict preservation of reserve tempi on the opposite wing before executing a multi-pawn breakthrough. ($1\text{--}4\text{ stars}$, Max $30\text{ pts}$). |
| **3. Positional Play & Pawn Structures** *(Build Up 1 Ch. 6, 20; Boost 1 Ch. 2, 4, 14; Evolution 1 Ch. 11, 22 $\rightarrow$ Build Up 2 Ch. 6, 13, 18, 23; Boost 2 Ch. 2, 9, 14, 17, 21; Evolution 2 Ch. 2, 9, 17, 20, 21 $\rightarrow$ Build Up 3 Ch. 2, 6, 7, 9, 13, 18, 19, 21)* | **Static Weaknesses & Outposts**: Relative piece values, identifying single weak squares and outposts on the 6th rank ($c6/d6/e6$), counting pawn islands, attacking isolated/backward pawns, and basic realization of material advantage. ($1\text{--}3\text{ stars}$, Max $17\text{--}24\text{ pts}$). | **Dynamic vs. Static Balance & Multi-Front Play**: Good vs. bad bishops, Capablanca's rule, the bishop pair, blockading mobile pawn chains, the 4 Golden Principles of Technique (1. No counterplay, 2. Don't rush, 3. Two weaknesses, 4. Correct exchanges), and space advantage. ($1\text{--}4\text{ stars}$, Max $17\text{--}29\text{ pts}$). | **Holistic Position Evaluation & Specialized Pawn Structures**: Filtering 8 positional criteria down to the single "guiding thread" of a position (e.g., punishing uncoordinated rooks and king displacement); systematic paired mastery of playing *with* and *against* the Isolated Queen's Pawn (Ch. 6 & 7: central breakthrough, kingside attack, queenside attack), Backward Pawn (Ch. 9), Blockade (Ch. 13), Hanging Pawns (Ch. 18 & 19), and Doubled Pawns (Ch. 21). ($1\text{--}3\text{ stars}$, Max $28\text{ pts}$). |
| **4. Rook vs. Minor Piece & Fortresses** *(Build Up 1 Ch. 22; Boost 1 Ch. 6, 12, 16; Evolution 1 Ch. 12, 16, 24 $\rightarrow$ Boost 2 Ch. 5, 12, 20, 24; Evolution 2 Ch. 5, 12, 24 $\rightarrow$ Build Up 3 Ch. 4, 10, 15, 24)* | **Elementary Fortresses & Minor Piece Endings**: Wrong-colored bishop + rook pawn fortresses, 2 knights vs. pawn, elementary fortresses (Fortresses I–VIII), B vs. Pawns ("scissors", single diagonal), N vs. Pawn barriers, and Q vs. R. ($1\text{--}3\text{ stars}$, Max $21\text{--}27\text{ pts}$). | **Fundamental Rook Endings**: Philidor position (1st & 2nd methods), Lucena (building a bridge), short vs. long side, flank and frontal attacks, Rule of 6, Vancura defence, and avoiding typical endgame blunders. ($1\text{--}3\text{ stars}$, Max $21\text{--}27\text{ pts}$). | **Rook vs. Bishop & Rook vs. Knight Theory**: Safe vs. dangerous corner in $R\text{ vs. }B$ (without pawns), Cozio/Berger/Lequesne/Guretzky-Cornitz theoretical positions with $R+P\text{ vs. }B$, multi-pawn fortresses on one wing, and breaking fortresses via mutual zugzwang; plus $R\text{ vs. }N$ (Ch. 24), Bishop Endings (Ch. 10), and Opposite-Coloured Bishops (Ch. 15). ($1\text{--}3\text{ stars}$, Max $24\text{ pts}$). |
| **5. Calculating Variations** *(Build Up 1 Ch. 9, 18; Boost 1 Ch. 9, 20; Evolution 1 Ch. 9, 20 $\rightarrow$ Build Up 2 Ch. 7, 19; Boost 2 Ch. 8, 15; Evolution 2 Ch. 8, 15 $\rightarrow$ Build Up 3 Ch. 12, 17, 23)* | **Forced Variations & Short Mates**: Mate in 2, Mate in 3, setting and spotting traps, and calculating forcing sequences (checks, captures, mate threats). ($1\text{--}3\text{ stars}$, Max $12\text{--}24\text{ pts}$). | **Candidate Moves & Error Elimination**: Systematic selection of candidate moves, accurate short-variation calculation ($3\text{--}4\text{ plies}$), and eliminating the 4 typical calculation errors (missing candidate moves, ignoring opponent's best reply, missing early alternatives, stopping calculation prematurely). ($1\text{--}4\text{ stars}$, Max $19\text{--}26\text{ pts}$). | **Advanced Grandmaster Calculation Methods**: Training visualization with complex endgame studies (Ch. 12), the Elimination Method (Ch. 17), and the Comparison Method (Ch. 23). |
| **6. Opening Repertoire with `1.d4`** *(Build Up 1 Ch. 3, 24; Boost 1 Ch. 8, 18; Evolution 1 Ch. 7, 18 $\rightarrow$ Boost 2 Ch. 4, 11, 18, 23; Evolution 2 Ch. 4, 11, 18, 23 $\rightarrow$ Build Up 3 Ch. 5, 11, 16, 22)* | **Opening Principles**: Rapid development, centre control, king safety, open games ($f7/f2$ targets), gambits, and basic Closed Sicilian plans. ($1\text{--}3\text{ stars}$, Max $19\text{--}31\text{ pts}$). | **Structured Repertoire Systems**: "Follow my leader" model games in the French Advance (Sveshnikov), Queen's Gambit Lasker Variation, Torre/Barry Attack, London System, Reti/English Double Fianchetto, and Marshall/Flohr-Mikenas gambits. ($1\text{--}4\text{ stars}$, Max $18\text{--}26\text{ pts}$). | **Nuanced Move-Order & Multi-Structure Repertoire**: Colle-Zukertort system (`1.d4 Nf6 2.Nf3 e6 3.e3`, Ch. 5 & 16) differentiated across three opponent setups (`...d5/...c5`, `...d5` without `...c5`, and setups without `...d5`), advanced French Defence (Ch. 11), and Black repertoire against `1.d4` (Ch. 22). ($1\text{--}2\text{ stars}$, Max $23\text{ pts}$). |

---

### 2.3 `Comp 5` Graduation Telemetry Thresholds

#### A. Source-Derived Rules
1. **Four-Tier Telemetry Classification**:
   * At the end of every chapter test and Final Test, Yusupov defines three graduation cutoffs relative to the `Maximum number of points` ($M$):
     * **Excellent** ($\ge E$)
     * **Good** ($\ge G$ and $< E$)
     * **Pass mark** ($\ge P$ and $< G$)
     * **Fail / Remediation Required** ($< P$)
2. **Mandatory Remediation Loop**:
   * **Chapter Tests**: *"If you scored less than [Pass mark] points, we recommend that you read the chapter again and repeat the exercises which you got wrong."*
   * **Final Tests**: *"If you scored less than [Pass mark] points, we recommend that you read again those chapters dealing with the areas where you made a lot of mistakes and repeat the exercises which you got wrong."*
   * **Revision & Exam 1 Tests** (*Introduction*, p. 8): *"To pass each extra test you need to score at least 50% of the points. If you score fewer points, I recommend that you go over again the relevant chapter from the Fundamentals series and then repeat the test."*

#### B. Complete Source-Derived Telemetry Lookup Table
Across the provided volumes, Yusupov's exact point thresholds for every chapter test maximum ($M$), Final Test, and Revision Part are as follows:

| Test Type / Max Points ($M$) | Pass Mark ($P$) | Good ($G$) | Excellent ($E$) | Source Occurrences (Examples) |
| :--- | :--- | :--- | :--- | :--- |
| **Chapter Test ($M = 12$)** | $6$ ($50.0\%$) | $9$ ($75.0\%$) | $11$ ($91.7\%$) | *Build Up 1* Ch. 9; *Boost 1* Ch. 20 |
| **Chapter Test ($M = 14$)** | $8$ ($57.1\%$) | $10$ ($71.4\%$) | $12$ ($85.7\%$) | *Build Up 2* Ch. 5 |
| **Chapter Test ($M = 15$)** | $8$ ($53.3\%$) | $11$ ($73.3\%$) | $13$ ($86.7\%$) | *Build Up 1* Ch. 7, 17; *Boost 1* Ch. 21; *Build Up 2* Ch. 9 |
| **Chapter Test ($M = 16$)** | $8\text{--}9$ ($50.0\text{--}56.3\%$) | $11\text{--}12$ ($68.8\text{--}75.0\%$) | $14$ ($87.5\%$) | *Build Up 1* Ch. 1, 5; *Boost 1* Ch. 24; *Evolution 1* Ch. 5; *Build Up 2* Ch. 1, 3 |
| **Chapter Test ($M = 17$)** | $8\text{--}10$ ($47.1\text{--}58.8\%$) | $12\text{--}13$ ($70.6\text{--}76.5\%$) | $15$ ($88.2\%$) | *Build Up 1* Ch. 12; *Boost 1* Ch. 2, 15, 22; *Evolution 1* Ch. 6, 10; *Build Up 2* Ch. 6; *Boost 2* Ch. 19 |
| **Chapter Test ($M = 18$)** | $9$ ($50.0\%$) | $12\text{--}13$ ($66.7\text{--}72.2\%$) | $15\text{--}16$ ($83.3\text{--}88.9\%$) | *Boost 1* Ch. 19, 23; *Evolution 1* Ch. 4; *Boost 2* Ch. 2, 13, 16; *Evolution 2* Ch. 4 |
| **Chapter Test ($M = 19$)** | $9\text{--}10$ ($47.4\text{--}52.6\%$) | $12\text{--}14$ ($63.2\text{--}73.7\%$) | $16\text{--}17$ ($84.2\text{--}89.5\%$) | *Build Up 1* Ch. 6, 21, 23; *Boost 1* Ch. 3, 4, 17, 18; *Evolution 1* Ch. 17; *Boost 2* Ch. 9, 10; *Evolution 2* Ch. 8, 11 |
| **Chapter Test ($M = 20$)** | $10\text{--}11$ ($50.0\text{--}55.0\%$) | $14\text{--}15$ ($70.0\text{--}75.0\%$) | $17\text{--}18$ ($85.0\text{--}90.0\%$) | *Build Up 1* Ch. 2, 14, 19; *Boost 1* Ch. 8, 10, 11, 14; *Evolution 1* Ch. 2, 22; *Boost 2* Ch. 1; *Evolution 2* Ch. 2 |
| **Chapter Test ($M = 21$)** | $10\text{--}11$ ($47.6\text{--}52.4\%$) | $14\text{--}16$ ($66.7\text{--}76.2\%$) | $18\text{--}19$ ($85.7\text{--}90.5\%$) | *Build Up 1* Ch. 11, 13, 24; *Boost 1* Ch. 16; *Evolution 1* Ch. 7, 8, 19, 24; *Build Up 2* Ch. 4, 8; *Boost 2* Ch. 7, 11, 12; *Evolution 2* Ch. 7 |
| **Chapter Test ($M = 22$)** | $11\text{--}12$ ($50.0\text{--}54.5\%$) | $15\text{--}16$ ($68.2\text{--}72.7\%$) | $18\text{--}19$ ($81.8\text{--}86.4\%$) | *Build Up 1* Ch. 4, 15; *Boost 1* Ch. 5, 7; *Evolution 1* Ch. 1, 3, 16, 23; *Build Up 2* Ch. 7; *Boost 2* Ch. 24; *Evolution 2* Ch. 3, 6 |
| **Chapter Test ($M = 23$)** | $11\text{--}12$ ($47.8\text{--}52.2\%$) | $15\text{--}16$ ($65.2\text{--}69.6\%$) | $19\text{--}20$ ($82.6\text{--}87.0\%$) | *Build Up 1* Ch. 18, 20; *Boost 1* Ch. 1, 9, 13; *Evolution 1* Ch. 15, 18; *Boost 2* Ch. 6, 18; *Evolution 2* Ch. 1, 13, 15, 16, 22; *Build Up 3* Ch. 5 |
| **Chapter Test ($M = 24$)** | $12$ ($50.0\%$) | $16\text{--}18$ ($66.7\text{--}75.0\%$) | $20\text{--}22$ ($83.3\text{--}91.7\%$) | *Boost 1* Ch. 6, 12; *Evolution 1* Ch. 9, 11, 13, 20; *Boost 2* Ch. 14, 15, 23; *Evolution 2* Ch. 14, 19, 21, 23; *Build Up 3* Ch. 4 |
| **Chapter Test ($M = 25$)** | $12\text{--}13$ ($48.0\text{--}52.0\%$) | $17\text{--}18$ ($68.0\text{--}72.0\%$) | $21\text{--}22$ ($84.0\text{--}88.0\%$) | *Build Up 1* Ch. 22; *Boost 2* Ch. 3, 20; *Evolution 2* Ch. 18 |
| **Chapter Test ($M = 26$)** | $12\text{--}13$ ($46.2\text{--}50.0\%$) | $17\text{--}18$ ($65.4\text{--}69.2\%$) | $21\text{--}23$ ($80.8\text{--}88.5\%$) | *Build Up 1* Ch. 10; *Boost 2* Ch. 4, 8, 17; *Evolution 2* Ch. 9, 12, 17, 20 |
| **Chapter Test ($M = 27$)** | $12\text{--}14$ ($44.4\text{--}51.9\%$) | $17\text{--}20$ ($63.0\text{--}74.1\%$) | $22\text{--}24$ ($81.5\text{--}88.9\%$) | *Build Up 1* Ch. 8; *Evolution 1* Ch. 12, 14; *Build Up 2* Ch. 2; *Boost 2* Ch. 5; *Evolution 2* Ch. 10; *Build Up 3* Ch. 1 |
| **Chapter Test ($M = 28$)** | $12\text{--}15$ ($42.9\text{--}53.6\%$) | $18\text{--}21$ ($64.3\text{--}75.0\%$) | $24\text{--}25$ ($85.7\text{--}89.3\%$) | *Evolution 2* Ch. 24; *Build Up 3* Ch. 2 |
| **Chapter Test ($M = 29$)** | $13\text{--}15$ ($44.8\text{--}51.7\%$) | $19\text{--}21$ ($65.5\text{--}72.4\%$) | $24\text{--}25$ ($82.8\text{--}86.2\%$) | *Build Up 1* Ch. 16; *Boost 2* Ch. 21; *Evolution 2* Ch. 5 |
| **Chapter Test ($M = 30$)** | $15\text{--}16$ ($50.0\text{--}53.3\%$) | $20\text{--}21$ ($66.7\text{--}70.0\%$) | $25\text{--}26$ ($83.3\text{--}86.7\%$) | *Evolution 1* Ch. 21; *Build Up 3* Ch. 3 |
| **Chapter Test ($M = 31$)** | $15$ ($48.4\%$) | $20$ ($64.5\%$) | $25$ ($80.6\%$) | *Build Up 1* Ch. 3 |
| **Chapter Test ($M = 33$)** | $17$ ($51.5\%$) | $23$ ($69.7\%$) | $28$ ($84.8\%$) | *Boost 2* Ch. 22 |
| **Final Test (*Build Up 1*, $M = 47$)** | $24$ ($51.1\%$) | $36$ ($76.6\%$) | $41$ ($87.2\%$) | *Build Up 1* p. 251 |
| **Final Test (*Boost 1*, $M = 38$)** | $21$ ($55.3\%$) | $28$ ($73.7\%$) | $33$ ($86.8\%$) | *Boost 1* p. 255 |
| **Final Test (*Evolution 1*, $M = 48$)** | $24$ ($50.0\%$) | $36$ ($75.0\%$) | $42$ ($87.5\%$) | *Evolution 1* p. 254 |
| **Final Test (*Boost 2*, $M = 42$)** | $21$ ($50.0\%$) | $30$ ($71.4\%$) | $37$ ($88.1\%$) | *Boost 2* p. 276 |
| **Final Test (*Evolution 2*, $M = 45$)** | $22$ ($48.9\%$) | $32$ ($71.1\%$) | $39$ ($86.7\%$) | *Evolution 2* p. 295 |
| **Revision Part I (*Build Up 1*, $M = 285$)** | $145$ ($50.9\%$) | $185$ ($64.9\%$) | $230$ ($80.7\%$) | *Revision & Exam 1* p. 72 |
| **Revision Part II (*Boost 1*, $M = 304$)** | $155$ ($51.0\%$) | $200$ ($65.8\%$) | $250$ ($82.2\%$) | *Revision & Exam 1* p. 134 |
| **Revision Part III (*Evolution 1*, $M = 310$)** | $155$ ($50.0\%$) | $205$ ($66.1\%$) | $255$ ($82.3\%$) | *Revision & Exam 1* p. 199 |

#### C. Proposed Engineering Interpretation (Normalized Telemetry Thresholds)
When generalizing Yusupov's chapter and exam thresholds into a normalized telemetry system for an adaptive training engine:
* **Pass Mark Threshold ($P$)**: $\approx 50\%$ of $M$ (specifically $\lfloor 0.50 \cdot M \rfloor$ to $\lceil 0.52 \cdot M \rceil$). Scoring $< P$ triggers a **Mandatory Module Reset** (re-reading the lesson and repeating failed exercises).
* **Good Threshold ($G$)**: $\approx 68\%\text{--}75\%$ of $M$. Scoring $\ge G$ indicates solid mastery sufficient to progress to the next module without remediation.
* **Excellent Threshold ($E$)**: $\approx 84\%\text{--}88\%$ of $M$. Scoring $\ge E$ indicates mastery at the top of the current tier's target rating band.
* **Unstated Telemetry Fields (`unknown` in source)**:
  * Rolling window / spaced-repetition decay rates: **`unknown` (not specified in source)**.
  * Exact time-penalty curves for exceeding 1–2 hours per test: **`unknown` (not specified in source; Yusupov explicitly states "However, there is no time limit; some students may need more time for specific lessons")**.