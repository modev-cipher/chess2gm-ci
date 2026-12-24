# Programmed-Instruction Mechanics Extraction: *Bobby Fischer Teaches Chess*

---

## 0. Source Scope, Visibility Audit & Epistemic Boundaries

To comply strictly with your non-invention constraint, this section establishes what is explicitly present in the provided PDF artifact versus what is external or unrendered:

| Element / Field | Status in Provided Source | Source Location / Notes |
| :--- | :--- | :--- |
| **Pages 1–100 (Intro & Chapter 1, Frames 1–66)** | **Explicitly Supported** | Fully rendered images and text covering *Introduction: How to Play Chess* and *Chapter 1: Elements of Checkmate* (Frames 1–66). |
| **Pages 101–348 (Chapters 2–6 & Reverse Pages)** | **UNKNOWN (Unrendered in PDF)** | Pages 101–348 appear as blank placeholders in the provided file stream. Specific frame mechanics from Chapters 2–6 cannot be verified directly from the file. |
| **Skinnerian Programmed-Instruction Structure** | **Explicitly Supported** | Explicitly described in the Preface (pp. 8–9), Co-Author notes (pp. 11–12), and Chapter 1, Frame 1 (p. 28). |
| **3 Check-Evasion Vectors & State Audit** | **Explicitly Supported** | Explicitly formalized and chained across Frames 4–48 (pp. 32–82). |
| **Unpinned Defender & Vacated Flight-Square Traps** | **Explicitly Supported (Ply 1–2)** | Explicitly modeled in 1-move mate discrimination frames (Frames 49–65, pp. 82–100). |
| **Multi-Check Temptation Filtering (3–4 Checks, 1 Mate)** | **Explicitly Supported** | Explicitly structured in Frames 51 and 57–66 (pp. 85–100). |
| **Multi-Move Combinations (2 to 4 Moves / Ply 3–4+)** | **Partially Supported (Scope Only)** | The Preface (p. 8) states the book progresses from 1-move mates to 2-, 3-, and 4-move mates, and Frame 44 (p. 77) introduces a conditional 2-ply prompt. Detailed Ply 3–4 frames reside in the unrendered pages (pp. 101–348). |
| **System Architecture Identifiers (`Comp 1`, `Comp 2`, `Comp 4`)** | **UNKNOWN (External Nomenclature)** | Not present in the source text. Treated below strictly as target engineering mappings. |
| **Quantitative Thresholds, Timers, or Scoring Algorithms** | **UNKNOWN (Not in Source)** | The source explicitly allows self-paced progression without numeric scoring thresholds (p. 9). |

---

## 1. Underlying Skinnerian Programmed-Instruction Mechanics

### 1.1 Source-Derived Instructional Mechanics (Pages 8–9, 11–12, 28–100)
Designed by chess master and programmed-instruction specialist Dr. Stuart Margulies and Donn Mosenfelder in collaboration with Bobby Fischer, the text implements linear Skinnerian operant conditioning through the following explicit mechanisms:

1. **Micro-Stepped Frame Architecture (Frame 1, p. 28):**
   * Information is decomposed into sequential atomic units ("frames").
   * No frame tests a tactical concept that has not been previously isolated and taught in an earlier frame.
   * Each frame builds directly on prior board states and prepares the learner for subsequent variations.
2. **Active Operant Response Formats (Frame 1, p. 28; Frames 6–66):**
   * Passive reading is replaced by mandatory overt responses before advancing:
     * **Binary / Multiple-Choice Discrimination:** Checking boxes to classify whether a specific defense exists or whether a position is mate (e.g., Frames 6–11, 13–18, 26–28, 30–35, 37–43, 46–47, 51–52, 54–58, 61–62, 66).
     * **Component Identification (Fill-in-the-Blank):** Naming the specific piece guarding a flight square, executing a defense, or maintaining a pin (e.g., Frames 20–21, 37–38, 43, 50, 56).
     * **Spatial Vector Execution:** Drawing a physical arrow on the board diagram to indicate the exact move (defensive evasion or mating attack) (e.g., Frames 19, 22–25, 39–42, 44–45, 48, 59–60, 63–65).
     * **Causal Explanation:** Writing a brief explanation of why a move fails (e.g., Frame 53).
3. **Immediate Reinforcement & Error Correction (Preface, p. 8; Frame 1, p. 28):**
   * Turning the right-hand page reveals the answer box at the top of the next recto page, providing immediate confirmation or corrective explanation before the learner processes the next stimulus.
4. **Minimal-Pair Contrast Shaping (Frames 4, 5, 12, 29, 36, 49):**
   * Before asking the learner to solve problems, each new tactical variable is introduced via side-by-side "minimal pair" diagrams (`A1` vs. `A2`, `B1` vs. `B2`, `C1` vs. `C2`).
   * The two diagrams in a pair are identical except for a single structural modification (e.g., adding a protecting piece, shifting a pawn by one square to block a flight square, removing an interposing piece, or adding a pinning piece). This isolates the exact visual stimulus that governs checkmate validity.
5. **Stimulus Fading & Prompt Withdrawal (Frames 20–21 vs. 39–48):**
   * Early frames provide heavy visual scaffolding: dashed lines showing pin/protection vectors, arrows showing candidate moves, or lettered flight squares (`A, B, C, D, E`) with the first answer completed as a model (Frame 20).
   * Subsequent frames withdraw these visual prompts, requiring the learner to project attack lines, flight squares, and pins mentally across the full board ("watch the whole board," Frame 43, 45).
6. **Bypass Branching Criterion (Frame 3, p. 31):**
   * Experienced players are permitted to skip from Frame 3 directly to Frame 39 (p. 72), with an explicit fallback rule: if Frame 39 or the frames immediately following it prove difficult, the learner must revert to Frame 5.

---

## 2. Backwards-Chaining State Audit (`Comp 1` & `Comp 2`)

### 2.1 Source-Derived Formalization of the 3 Defender Check-Evasion Vectors
The program teaches checkmate not by starting with forward move generation, but by **backwards-chaining from terminal check states** (Frames 4–48). The learner is first given positions where the attacking move has *already been played* (Black is currently in check) and must audit whether the defender possesses any of three legal evasion vectors (introduced in Frame 4, p. 32):

#### Vector 1: Capture the Checking Piece
The defender eliminates the checking piece. The source subdivides this into two distinct sub-audits:
* **Sub-Vector 1A: Capture by the Defending King (Frames 5–11, 25–26, 28, 32):**
  * *Range Condition:* The checking piece must be on a square adjacent to the defending King (within 1-square king range; contrasted in Frames 10–11).
  * *Unprotected Condition:* The checking piece must not be guarded by any other attacking piece (e.g., Bishop in Frames 5 B2, 6–7; Knight in Frames 8–9; Rook in Frame 5 C2; Queen in Frame 18; friendly King in Frame 28).
* **Sub-Vector 1B: Capture by a Non-King Defending Piece (Frames 4, 29–35, 38, 42, 45):**
  * * Attack-Line Condition:* A defending Queen, Rook, Bishop, Knight, or Pawn has a legal capture vector targeting the square of the checking piece (even if the checking piece is protected against capture by the King).
  * *Pin Constraint (Frames 49 A2, 50, 51, 57):* The capturing non-King piece must not be pinned to its own King along a rank, file, or diagonal by another enemy sliding piece.

#### Vector 2: Flee to a Safe Flight Square
The defending King moves 1 square in any direction out of the line of attack (Frames 4, 12–28, 33–34, 40). For a square $s$ adjacent to the defending King to be a valid flight square, it must satisfy three conditions demonstrated in the frames:
* **Occupancy Condition:** Square $s$ is either empty (Frames 12 A1/B1/C1, 14, 23–24, 33–34, 40) OR occupied by an enemy piece that is **unprotected** (demonstrated in **Frame 25 vs. Frame 26**, where the King escapes by capturing an adjacent non-checking enemy Rook in Frame 25, but cannot do so when that Rook is protected by the checking Queen in Frame 26). Square $s$ cannot be occupied by a friendly piece (which causes "smothered" mates when all adjacent squares are blocked by friendly units, as in **Frame 12 A2** and **Frame 59**).
* **Non-Attacked Condition:** Square $s$ is not attacked by the checking piece itself along its new post-move vector (Frame 12 B2) and is not guarded by any secondary enemy piece—including enemy Rooks, Bishops, Queens, Knights, Pawns (Frames 12 C2, 13, 15, 17, 20–21), or the enemy King (Frame 27 A).
* **Check vs. Stalemate Distinction (Frame 4 Diagram C, p. 33; Frame 21, p. 40):** If all adjacent squares are guarded and no other legal move exists, the position is checkmate *only* if the King is currently under attack; otherwise, it is stalemate (draw).

#### Vector 3: Interpose a Defending Piece Along the Check Vector
A non-King defending piece moves to an empty square strictly between the checking piece and the defending King, blocking the line of attack (Frames 4, 36–37, 39, 43).
* **Sliding-Attacker Condition:** Interposition is only possible against distant checks by sliding pieces (Rook, Bishop, Queen) where at least one empty square lies between the attacker and the King. (Checks by Knights or adjacent pieces cannot be interposed).
* **Mobility & Pin Constraint (Frames 49 B2, 50, 61, 65):** The interposing piece must have a legal move to the intervening square and must not be pinned to the defending King along another vector.

---

### 2.2 Source-Derived Detection of State-Update Failures (Vacated Flight Squares & Unpinned Defenders)
While the provided excerpt (Pages 1–100) covers Ply 1–2 (White's checking move and Black's immediate evasion response) and leaves Ply 3–4 (2-move combinations in Chapters 2–6) in the unrendered pages (pp. 101–348), **Frames 49–65 explicitly establish the exact board-state update failures** where an attacker's move invalidates a mate by altering existing board constraints:

1. **Failure to Update an Unpinned Defender (Frames 51, 61, 65):**
   * **Mechanism in Source:** In **Frame 61** (pp. 95–96), a defending Black Rook is initially pinned to the Black King by White's Queen along a diagonal. White has two candidate checks: checking with the Pawn or checking with the Queen. If the learner selects the Queen check, the Queen moves off the pinning diagonal to deliver check on the back rank. This state change **unpins the defending Rook**, allowing it to interpose and refute the mate. Similarly, in **Frame 51** (pp. 85–86), moving the pinning Bishop or pinning Queen to give check releases the pin on Black's Queen or Pawn.
   * **Source Rule:** Whenever a piece that maintains a pin on a defender is used as the moving/checking piece, the learner must update the defender's status from *pinned (inactive)* to *unpinned (active)* unless the checking move continues to maintain the exact same pin line or captures the pinned piece.
2. **Failure to Update a Newly Opened (Vacated) Flight Square (Frames 62, 63, 65):**
   * **Mechanism in Source:** In **Frame 62** (pp. 96–97), White's Queen initially guards two squares adjacent to the Black King. White can check with either the Rook or the Queen. When the learner visualizes moving the White Queen to the back rank to give check, the Queen **vacates her original square and changes her attack vector**, which opens two previously guarded flight squares for the Black King.
   * **Source Rule:** When an attacking piece moves to deliver check, the learner cannot treat its pre-move control squares as static. All flight squares guarded by that piece in its origin state must be re-evaluated against its post-move attack vectors.
3. **Failure to Verify Self-Pin of the Attacking Piece (Frames 49 C2, 53):**
   * **Mechanism in Source:** In **Frame 49 C2** (p. 83) and **Frame 53** (pp. 87–88), a White Queen is positioned to deliver what looks like an unstoppable checkmate, and Black's defenders are pinned. However, the White Queen itself is pinned to the White King by a Black Rook. Moving the Queen to deliver check would expose the White King to capture.

---

### 2.3 Proposed Engineering Interpretation for `Comp 1` & `Comp 2`
*(Note: The following translates the source-derived rules above into a formal specification for your `Comp 1` and `Comp 2` modules. Elements extending to Ply 3–4 are extrapolated from the Ply 1–2 source rules, as Pages 101–348 are unrendered).*

* **Backwards-Chaining Audit Pipeline (`Comp 1` Training Loop):**
  1. **Stage 1 (Terminal State Audit - Ply $N$):** Present terminal check states first (mirroring Frames 6–48). Require the user to audit Vector 1A (King capture), Vector 1B (Non-King capture), Vector 2 (Flight squares), and Vector 3 (Interposition) before allowing forward move selection.
  2. **Stage 2 (Pre-Terminal Move Selection - Ply $N-1$):** Present positions 1 ply prior to mate (mirroring Frames 51–66).
* **State-Update Diagnostic Logic (`Comp 2` Error Detector):**
  When a user selects a non-mating check at Ply 1 (or visualizes a check at Ply 3 in a 2-move sequence), `Comp 2` classifies the visualization failure by comparing the **Pre-Move Constraint Set ($S_{t-1}$)** against the **Post-Move Constraint Set ($S_t$)**:
  * **Diagnostic Flag A (`UNPINNED_DEFENDER_ERROR`):** Triggered when a defending piece $d$ was pinned by attacking piece $a$ in $S_{t-1}$ ($\text{Pinned}(d, S_{t-1}) = \text{True}$), the user moves piece $a$ (or blocks piece $a$'s line of sight with another piece) to deliver check at $S_t$, and $d$ is now legal to capture the checking piece or interpose ($\text{Pinned}(d, S_t) = \text{False}$). (Directly models Frame 51 & Frame 61).
  * **Diagnostic Flag B (`VACATED_FLIGHT_SQUARE_ERROR`):** Triggered when a King flight square $f$ was controlled solely by attacking piece $a$ in $S_{t-1}$, the user moves piece $a$ to a checking square where $a$ no longer attacks $f$ in $S_t$, and the defending King can legally flee to $f$. (Directly models Frame 62 & Frame 65).
  * **Diagnostic Flag C (`BLOCKED_GUARD_VECTOR_ERROR`):** Triggered when an attacking piece $a_1$ moves to a square that obstructs the line of sight of a friendly long-range piece $a_2$, either unpinning a defender or unguarding a flight square previously covered by $a_2$.

---

## 3. Multi-Check Temptation Filtering (`Comp 4` / Impulse Suppression)

### 3.1 Source-Derived Pattern Structure (Frames 51, 57–66, Pages 85–100)
Once the learner masters single-check evaluation, the book introduces **Multi-Check Temptation Frames** (explicitly labeled as *"tempting checks"* in Frame 64, p. 98). In these frames, 2 to 4 legal checks exist in the position, but at most 1 results in checkmate.

Below is the exact structural taxonomy of the multi-check frames in Chapter 1:

| Frame # (Pages) | Number & Type of Candidate Checks | Why the Tempting Distractor Checks Fail | Why the Single Mating Check Succeeds |
| :--- | :--- | :--- | :--- |
| **Frame 51** (pp. 85–86) | **4 options** across 3 pieces (*BxQ, QxQ, QxP, N checks*) | Capturing with the Bishop or Queen abandons the pins they maintain on Black's Queen and Pawn, or exposes the checking piece to recapture. | **Knight check** leaves the White Bishop and White Queen stationary, preserving simultaneous pins on two Black defenders. |
| **Frame 57** (pp. 91–92) | **3 checks** (2 Queen checks, 1 Knight check) | Both Queen checks allow Black's pieces to capture the Queen or the King to escape. | **Knight check** exploits the fact that the adjacent Black Pawn is pinned to the King by a distant White Rook. |
| **Frame 58** (pp. 92–93) | **4 checks** by the *same piece* (Queen to squares A, B, C, or D) | Checks at A, B, and C either leave the Queen unguarded next to the King, allow capture by a defender, or leave a flight square unguarded. | **Queen to D** delivers check from a square protected by a friendly piece while simultaneously covering all flight squares. |
| **Frame 59** (pp. 93–94) | **Multiple checks** (Queen checks vs. Knight check) | Queen checks can be captured by Black's defending pieces. | **Knight check** delivers a smothered mate because Black's King is completely hemmed in by its own pieces and the Knight cannot be interposed. |
| **Frame 60** (pp. 94–95) | **3 checks** by 3 different pieces (Pawn, Queen, Rook) | Pawn and Rook checks allow capture or flight. | **Queen check** coordinates with the Rook and Pawn to cover both the checking square and all flight squares. |
| **Frame 61** (pp. 95–96) | **2 checks** (Queen check vs. Pawn check) | **Queen check** vacates the diagonal pinning Black's Rook, freeing the Black Rook to interpose. | **Pawn check** delivers check while the White Queen remains on the diagonal, keeping Black's Rook pinned. |
| **Frame 62** (pp. 96–97) | **2 checks** (Queen check vs. Rook check) | **Queen check** moves the Queen away from her central post, opening two flight squares for the Black King. | **Rook check** uses the Rook to attack the King while the stationary Queen continues to guard the flight squares and protect the Rook. |
| **Frame 63** (pp. 97–98) | **Multiple discovered checks** (Rook moves uncovering Bishop check) | Most Rook moves uncover check from the Bishop but leave flight squares open for the Black King. | The **Rook moves to the exact square** that cuts off the Black King's remaining flight squares while uncovering the Bishop's check. |
| **Frame 64** (pp. 98–99) | **4 checks** (*"there are four checks, but only one mate"*) + enemy mate threat | Three distractor checks fail to contain the King or get captured; any non-mating move loses because Black threatens immediate mate. | The single valid **Queen check** is protected and seals all flight squares in one move. |
| **Frame 65** (pp. 99–100) | **Multiple Queen/Bishop checks** | Moving the Queen straight down to the back rank gives check but leaves 1 flight square open for the Black King. | **Queen checks on the diagonal/file** where one White Bishop pins the defending Black Rook, the second White Bishop protects the Queen, and the Queen's new square cuts off the lone flight square. |
| **Frame 66** (p. 100) | **Multiple checks, 0 or 1 mate** (Open discrimination series) | All candidate checks in "no-mate" frames fail at least one of the 3 evasion vectors. | Trains the learner to reject *all* checks when none satisfies the complete 3-vector audit. |

---

### 3.2 Core Design Rules Extracted from Multi-Check Frames
1. **Role-Separation Rule (Controller/Pinner vs. Striker):**
   * Across Frames 51, 57, 61, 62, and 65, the most common distractor is using the **highest-value piece (typically the Queen)** to deliver the check when that piece is already performing a critical *static constraint role* (pinning a defender or guarding flight squares).
   * The correct solution requires suppressing the impulse to move the primary controller/pinner and instead using a **secondary piece (Pawn, Knight, or Rook)** to deliver the check while the primary piece remains stationary to enforce the pin or flight-square blockade.
2. **Multi-Constraint Convergence (Frame 65 Pattern):**
   * High-difficulty frames require the learner to verify up to four simultaneous relationships on the single mating check:
     1. Piece $A_1$ (e.g., Queen) delivers check AND blocks flight square $f_1$.
     2. Piece $A_2$ (e.g., Bishop 1) protects Piece $A_1$ from capture by the King.
     3. Piece $A_3$ (e.g., Bishop 2) pins Defending Piece $D_1$ (e.g., Rook) so $D_1$ cannot capture $A_1$ or interpose.
3. **Zero-Mate Discrimination (Frame 66 Pattern):**
   * To prevent learners from assuming every puzzle has a forced mate and guessing by elimination, Frame 66 introduces positions with *many legal checks but zero mates*, requiring a binary existence check (`can mate in one move` vs. `cannot mate`) before move selection.

### 3.3 Proposed Engineering Interpretation for `Comp 4` -> `Comp 1` Impulse Suppression
*(Note: Engineering translation of the source's temptation-filtering structure).*

* **Candidate Generation Filter (`Comp 4` Puzzle Selector):**
  Select board states where $|\text{LegalChecks}| \in \{3, 4\}$ and $|\text{MatingMoves}| \in \{0, 1\}$.
* **Distractor Construction Archetypes:**
  Ensure the 2–3 non-mating checks in each frame include:
  1. **The "Queen-Impulse" Trap (Frames 61–62):** A legal check with the Queen that abandons her current pin line or flight-square guard, paired with a quiet-looking Pawn, Knight, or Rook check that preserves the Queen's static control.
  2. **The "Same-Piece Geometry" Trap (Frame 58):** 3–4 legal checking squares for the *same* piece (e.g., Queen), where only 1 square simultaneously aligns with a friendly protector and covers all escape squares.
  3. **The "Null-Mate" Control Trial (Frame 66):** Positions with 3–4 checks where *every* check fails at least one evasion audit, training the user in `Comp 1` to abort the checking impulse entirely rather than forcing a flawed tactical sequence.