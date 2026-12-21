# Structured Design and Coaching Rules from IM Willy Hendriks (*Move First, Think Later* & *On the Origin of Good Moves*)

---

## 0. Epistemic Boundaries & Component Scope

To adhere strictly to the source material without inventing algorithms, thresholds, or architectural specifications, this document separates **Source-Derived Rules** (cognitive observations, didactic critiques, empirical experiments, and concrete game analyses explicitly provided by Hendriks) from **Proposed Engineering Interpretations** (how those principles map onto system components `Comp 1`, `Comp 3`, and `Comp 5`).

### Architectural Definitions in Source Text
* **`Comp 1` Formal Specification in Source:** `unknown` (interpreted in this document as the **Move Generation, Impulse Modeling, & Iterative Calculation Engine** based on the prompt's mapping).
* **`Comp 3` Formal Specification in Source:** `unknown` (interpreted in this document as the **Interactive Socratic Coach & Prompt Generation Module** based on the prompt's mapping).
* **`Comp 5` Formal Specification in Source:** `unknown` (interpreted in this document as the **Post-Game Analysis, Curriculum/Puzzle Curation, & Longitudinal Performance Tracking Module**).
* **Algorithmic Thresholds / Centipawn Cutoffs / Search Depth Limits:** `unknown` (unless explicitly cited as an illustrative example by Hendriks, such as his engine evaluation examples of $-0.05$, $+0.10$, $+0.15$, $+0.42$, or $+7.56$).

---

## 1. Pattern-Driven Impulse vs. Iterative Refutation (`Comp 1` & `Comp 3`)

### 1.1 Source-Derived Cognitive Framework

#### Rule 1.1.1: Simultaneous Perception of Features and Moves ("Move First")
* **Source Basis (*MFTL* Ch. 1, pp. 14–16; Epilogue, pp. 248–249; *OOGM* Ch. 35, pp. 762–767):**
  * Players do not examine static positional characteristics first, construct an abstract strategic plan second, and deduce a concrete move third (which Hendriks terms the *dogma of the respectable order*).
  * Instead, an unconscious, self-organizing cognitive module triggers candidate moves immediately upon viewing a board state through visual-spatial similarity matching (*recognizing the similar*).
  * A positional characteristic (such as a weak square on $f7$, a pinned pawn on $d6$, or an awkwardly placed bishop on $g6$) has no independent relevance and is not consciously perceived unless it is simultaneously linked to a concrete, effective move (e.g., $\text{Ng5}$/$\text{Bxf7}$, $\text{Rc6}$, or $19.\text{h4!}$ in *Gutman–Bakker, 2008*).
  * Plans and positional evaluations are frequently the *product* of testing concrete moves rather than the prerequisite for finding them.

#### Rule 1.1.2: Neural Network Accessibility — Highways vs. Remote Villages
* **Source Basis (*MFTL* Ch. 3, pp. 31–39; Ch. 4, pp. 42–47; Ch. 19, pp. 172–175; Ch. 20, pp. 178–179):**
  * Chess memory stores dynamic action patterns (moves and maneuvers) alongside static configurations.
  * High-frequency, historically rewarded moves (such as $\text{Bxf7+}$, $\text{Bxh7+}$, or central knight jumps like $\text{Ne4}$ and $\text{Nd5}$) act like multi-lane highways in the brain: they fire automatically, even in positions where they do not work.
  * Low-frequency geometric moves—specifically long backward queen or rook moves ($\text{Qh1!}$, $\text{Qg3!!}$, $\text{Qd1!}$, $\text{Ra1}$) and backward knight retreats to the first rank ($\text{Nd1!}$, $\text{Ne1!}$)—resemble remote villages. Players routinely miss them even at $1$-ply or $2$-ply depth (e.g., Kramnik missing mate-in-one after $34...\text{Qe3?? } 35.\text{Qh7\#}$ against *Deep Fritz, 2006* because the mating net relied on a backward-acting knight on $f8$).

#### Rule 1.1.3: Conscious Calculation as Trial-and-Error Refutation Inversion ("Think Later")
* **Source Basis (*MFTL* Ch. 1, p. 15; Ch. 2, pp. 24–25; Ch. 20, pp. 184–185; Ch. 23, pp. 209–211; *OOGM* Ch. 9, pp. 231–235; Ch. 31, pp. 658–660):**
  * Conscious calculation does not follow Alexander Kotov's linear rule of examining each candidate branch once in strict isolation. Rather, it operates as a spiral, back-and-forth *trial-and-error* process.
  * A player begins by testing an intuitive, high-priority impulse (typically an active move with a well-placed piece).
  * When calculating the impulse to Ply $2$, Ply $3$, or Ply $4$, the player encounters a specific tactical refutation or defensive resource by the opponent.
  * The exact mechanism of that refutation (e.g., a counter-capture on a key square, an intermezzo check, a defensive queen maneuver, or an unguarded piece at the end of the line) provides the serendipitous insight required to **invert the move order** or insert a preparatory move that neutralizes the refutation.

---

### 1.2 Source Case Studies of Impulse $\rightarrow$ Ply-3 Failure $\rightarrow$ Move-Order Refinement

| Case Study & Source Location | Initial Pattern Impulse (Ply $1$) | Refutation Mechanism (Ply $2$–$6$) | Discovered Refinement / Move-Order Inversion |
| :--- | :--- | :--- | :--- |
| **1. Double-Attack Discovery**<br>(*MFTL* Ch. 2, Ex. 5, p. 24) | White impulses $1.\text{Qe3}$, intending $2.\text{Nxc6}$ followed by $3.\text{Qxa7}$. | At Ply $2$, Black refutes the threat either by moving the $a7$-rook or by capturing $1...\text{Nxd4!}$. | Testing $1.\text{Qe3 Nxd4 } 2.\text{Qxd4}$ (Ply $3$) reveals that a white queen on $d4$ forks the undefended rooks on $a7$ and $h8$. White inverts the move order: **$1.\text{Nxc6! Bxc6 } 2.\text{Qd4!}$**. |
| **2. Overloaded Defender & Pin**<br>(*Balashov–Sunye Neto, 1982*, *MFTL* Ch. 1, Ex. 1, pp. 14–15) | **Impulse A:** $1.\text{Nf5+ Bxf5 } 2.\text{Qxf5}$ (aiming for $3.\text{Rc6}$).<br>**Impulse B:** $1.\text{Bxd6+ Qxd6 } 2.\text{Rc6}$. | **Refutation A:** At Ply $4$, $2...\text{bxa4}$ counterattacks White's $b4$-bishop.<br>**Refutation B:** After $1.\text{Bxd6+ Qxd6 } 2.\text{Rc6}$, Black has the hidden defence $2...\text{e4!}$ (Ply $4$). | Seeing how $\text{Rc6}$ functions in the $\text{Bxd6+}$ line, White plays **$1.\text{Rc6!}$** first. If $1...\text{Bxc6 } 2.\text{dxc6}$ (Ply $2$), then **$3.\text{Nd5!}$** (Ply $3$) overloads Black's position. |
| **3. Pin & Central Break Inversion**<br>(*Kaplan–Ribeiro, 1972*, *MFTL* Ch. 20, Ex. 104, pp. 184–185) | White impulses $27.\text{Nc6 Rxc6 } 28.\text{Rxd8+ Kh7}$. | In that line, White spots the trick $29.\text{e4 dxe4?? } 30.\text{Bxe4+}$ winning the $c6$-rook, but sees it fails to the check $29...\text{Rc1+}$. | White reverses the move order and plays **$27.\text{e4!?}$** at Ply $1$, threatening $28.\text{exd5}$ while preventing $27...\text{dxe4?}$ due to the $28.\text{Nc6}$ sequence (though engine analysis finds $27...\text{dxe4! } 28.\text{Nc6 Bd5!!}$). |
| **4. Greek Gift Defensive Refutation**<br>(*Charbonneau–Hussein, 2008*, *MFTL* Ch. 23, Ex. 116, pp. 210–211) | White impulses the standard sacrifice $11.\text{Bxh7+? Kxh7 } 12.\text{Ng5+ Kg8 } 13.\text{Qh5}$. | At Ply $6$, Black refutes the mate threat not with $13...\text{Bxg5? } 14.\text{hxg5}$, but with **$13...\text{Qa5+!}$** followed by $14...\text{Qf5}$. | Recognizing the $\text{Qa5+}-\text{f5}$ defensive mechanism, White delays the sacrifice and plays **$11.\text{Bd6!}$** (or $11.\text{0-0-0}$) first, ready to answer $11...\text{Re8?}$ with $12.\text{Bxh7+!}$. |
| **5. Preparatory Elimination of Defensive Resource**<br>(*Van Heeswijk–Hendriks, 2000* & *Ivanchuk–Karjakin, 2011*, *OOGM* Ch. 9, pp. 231–235) | Black impulses the standard sacrifice $18...\text{Bxh3}$ (Hendriks) / $15...\text{Bxh3}$ (Karjakin). | In Hendriks's calculation, $18...\text{Bxh3 } 19.\text{gxh3 Nf3+ } 20.\text{Kg2 Qe4}$ fails to the quiet king retreat **$21.\text{Kh1!}$** (Ply $5$). In Karjakin's calculation, $15...\text{Bxh3 } 16.\text{gxh3 Qf6}$ fails to **$17.\text{Qd1!}$** (Ply $3$). | Both players reject the immediate sacrifice, play a normal developing move ($18...\text{Bd7}$ / $15...\text{Be6}$), and execute **$\text{Bxh3!}$** on the next move after White's reply ($19.\text{Bd2?}$ / $16.\text{Rad1?}$) removes the exact defensive resource discovered earlier. |
| **6. Back-Rank Intermezzo Refutation**<br>(*Gypser–Ristic, 2000*, *MFTL* Ch. 17, Ex. 77, p. 146) | Black impulses the winning-looking capture $18...\text{Rxc3?}$. | After $19.\text{Bxc3 Qxc3}$ (Ply $2$), White does not play a passive defence, but refutes the line at Ply $3$ with **$20.\text{Rac1!!}$**, exploiting Black's uncastled king and back-rank pin. | Recognizing the Ply-$3$ pin refutation requires Black to suppress the $18...\text{Rxc3?}$ impulse and castle ($18...\text{0-0}$) first. |

---

### 1.3 Design & Coaching Rules for `Comp 1` and `Comp 3`

#### A. Rules Derived Strictly from Source
1. **No Pre-Move Verbal Filtering:** Candidate generation must begin from active piece impulses and visual-spatial patterns rather than from a top-down checklist of static imbalances.
2. **Validate Impulses via Concrete Refutation:** When a user (or model) proposes an intuitive candidate move, evaluate it by looking for the opponent's concrete tactical reply at shallow depth (Ply $2$–$6$) rather than judging whether the move conforms to abstract positional maxims.
3. **Refutation-Guided Move-Order Inversion:** When an intuitive attacking move or tactical sacrifice fails due to a specific opponent response at Ply $2$–$4$ (such as a capture, check, pin, or defensive piece activation), test whether executing the second move of the sequence first—or inserting a preparatory move that blocks the opponent's defensive resource—makes the tactic work.
4. **Flag Low-Frequency Geometric Blind Spots:** Account for human cognitive bias ("forward-moving bias" / "leaning-forward effect", *MFTL* pp. 172–174) where players overlook long backward queen/rook moves and backward knight moves even when variations are only $1$ to $3$ plies deep.

#### B. Proposed Engineering Interpretations for `Comp 1` & `Comp 3`
* **`Comp 1` (Impulse & Refutation-Inversion Analyzer):**
  * *Impulse Classification:* When the user selects an suboptimal move $M_{\text{user}}$ (e.g., $1.\text{Qe3}$ in Ex. 5 or $1.\text{Bxd6+}$ in Ex. 1), `Comp 1` should check whether $M_{\text{user}}$ shares tactical motifs or target squares with the optimal line $M_{\text{best}}$ (e.g., $1.\text{Nxc6! Bxc6 } 2.\text{Qd4!}$ or $1.\text{Rc6!}$).
  * *Ply-2/Ply-3 Refutation Extraction:* `Comp 1` extracts the opponent's direct refutation at Ply $2$ ($R_{\text{ply2}}$) and the resulting state at Ply $3$ ($S_{\text{ply3}}$). It checks whether the permutation $(M_2, M_1)$ or a preparatory move $M_{\text{prep}}$ neutralizes $R_{\text{ply2}}$.
  * *Geometric Bias Tagging:* `Comp 1` tags optimal moves that involve backward vectors (e.g., $\Delta \text{rank} < 0$ for White, especially long-range queen/rook retreats or knight retreats to the back rank) as high-difficulty human blind spots, regardless of how shallow the engine search depth is.
* **`Comp 3` (Socratic Trial-and-Error Coach):**
  * *Validate the Impulse First:* Instead of scolding the user for "not assessing the position first," `Comp 3` validates the pattern impulse behind $M_{\text{user}}$.
  * *Prompt the Ply-2/Ply-3 Refutation:* `Comp 3` plays or asks the user to look at Black's concrete reply at Ply $2$ (just as Hendriks coached his young student in Ex. 5: asking what happens if the rook moves or if Black captures $1...\text{Nxd4}$).
  * *Prompt the Move-Order Inversion:* Once the user sees the Ply-$3$ position (e.g., noticing that $2.\text{Qxd4}$ attacks both rooks), `Comp 3` prompts the user to invert the move order so the tactic succeeds without the flaw.
* **Unsupported / Unknown Parameters:**
  * Exact centipawn thresholds for defining an "impulse match": `unknown`.
  * Algorithmic graph-matching weights for permutation detection in `Comp 1`: `unknown`.

---

## 2. Anti-Dogmatic Coaching Prompts (`Comp 3`)

### 2.1 Source-Derived Critique of Dogmatic Instruction

#### Rule 2.1.1: Abolish "The Dogma of the Respectable Order"
* **Source Basis (*MFTL* Ch. 1, pp. 14–20; Ch. 2, pp. 22–28; Ch. 13, pp. 119–120):**
  * Traditional trainers demand that students sit quietly, catalog static positional features ("imbalances"), formulate a verbal strategic plan, and only then look for individual moves.
  * Hendriks demonstrates that this is a victim of **hindsight bias**: book authors and trainers already know the best move in a selected diagram, and they unconsciously tailor their description of the position's "characteristics" so the move appears to flow logically from those characteristics.
  * **Coaching Mandate:** Never interrupt a student who proposes a concrete move to demand a general positional assessment first (as the pedantic trainer did to "Paul" in *MFTL* p. 14 when Paul immediately found the winning $1.\text{Rc6!}$).

#### Rule 2.1.2: Abolish "The Delusion of the Verbal Protocol"
* **Source Basis (*MFTL* Ch. 1, pp. 17–20; Ch. 7, pp. 66–72; Ch. 10, pp. 88–92; *OOGM* Ch. 25, p. 526; Ch. 31, pp. 655–657):**
  * Language in chess is useful *descriptively* (after the best moves are known), but fails *prescriptively* (as a step-by-step protocol to discover moves in complex positions).
  * General strategic maxims have low empirical validity when tested against actual databases. For example, Hendriks tested the famous rule *"Meet an attack on the wing with a counterattack in the center"* across $N = 110$ random games featuring $17.\text{g4}$ (with queens on the board):
    * In $76$ games ($\approx 69\%$), the center was closed, absent, or governed by immediate concrete tactics that made central counterplay irrelevant.
    * In the remaining $34$ games where a central pawn break was physically possible:
      * Almost impossible to execute: $9$ games
      * Very bad: $7$ games
      * Bad: $6$ games
      * Merely one playable option among others: $10$ games
      * **Actually the best move:** $2$ games ($1.8\%$ of all $110$ games; $5.9\%$ of the $34$ open-center games).
  * Similarly, in database research on the bishop pair vs. knight pair ($N > 61,000$ games, *MFTL* Ch. 8, pp. 73–75), the raw score of $58\%$ to $42\%$ in favor of the bishops was heavily confounded by a $36$-point average rating advantage for the players holding the bishop pair (which accounts for a $55\%$ expected score by rating alone, reducing the net advantage to $53\%$ vs. $47\%$).

#### Rule 2.1.3: Concrete Tactical Truth Always Overrides Positional Checklists
* **Source Basis (*MFTL* Ch. 1, pp. 19–20; Ch. 2, pp. 26–28; Ch. 11, pp. 94–98; *OOGM* Ch. 27, pp. 568–574):**
  * **Case 1 (*Dembo–Günther, 2004*, *MFTL* Ex. 3, pp. 19–20):** Following Andrew Soltis's book, Hendriks presented this position to teach a slow positional maneuver ($21.\text{Bd1!?}$). When students in two separate groups suggested the direct capture $21.\text{Rxg7!}$, Hendriks initially dismissed it using standard positional dogma ("White has too few pieces left for an attack" and "White must not allow Black's bad knight on $a5$ to trade itself for White's strong attacking bishop on $b3$"). Engine verification proved the students right: **$21.\text{Rxg7! Kxg7 } 22.\text{Bxh6+ Kh8 } 23.\text{Rg1 Qe7 } 24.\text{Qg3!}$** wins immediately by force.
  * **Case 2 (*Silman–Gross, 1992*, *MFTL* Ex. 8, p. 26):** Silman praised a $1000$-rated student for trying to preserve his bishop to respect the "bishop vs. knight imbalance" despite playing weak moves ($1.\text{a3?!}$, $2.\text{b4?!}$) and blundering a piece, while failing to credit $1.\text{Bg5}$ or point out that **$6.\text{Bg5!}$**—which seeks to trade off the bishop—gives White a clear concrete advantage.
  * **Case 3 (*Cherbak–Lazarev, 1960*, *MFTL* Ex. 9, pp. 27–28):** Students rapidly found the winning knight transfer **$20.\text{Ne2! Qb6+ } 21.\text{Kg2 Rfd8 } 22.\text{Nf4}$** ($-\text{h5}$) without even noticing the primary static imbalance of the position (that Black is a whole piece up).
  * **Case 4 (Endgame Simplification Dogma, *MFTL* Ex. 54, p. 95):** A youth player in a completely won position played $45.\text{Rd6+? Bxd6 } 46.\text{Bxd6}$ because her coaches had taught her the general rule to "keep it simple" when ahead. The concrete tactical reply **$46...\text{Rb8! } 47.\text{Bb6 Rd8!}$** trapped her pieces and cost her the game.

#### Rule 2.1.4: Eliminate "Barnum Statements" and Amateur Psychologizing
* **Source Basis (*MFTL* Ch. 9, pp. 78–87; Ch. 10, pp. 88–90; Ch. 17, pp. 145–153):**
  * **No Barnum / Forer Advice:** Never issue vague, two-sided platitudes that cover all possible outcomes while pretending to offer specific wisdom (e.g., Tisdall's simultaneous advice to *"seize the initiative, even if it costs material"* and *"prolong resistance, don't make things worse"*, or Silman's advice to *"find an active idea and follow it with energy"* while *"not getting carried away and adjusting to your opponent's plans"*).
  * **No Scoreboard Journalism:** Never praise a risky decision with a bold proverb when it wins (*"Timid moves are the reckless ones"*, applied by Soltis to *Kramnik–Kasparov, 2000*, $18.\text{gxf3}$ instead of $18.\text{Qxd8}$) when the exact opposite proverb (*"When ahead in a match, let your opponent take the risks"*) would have been cited had the player miscalculated and lost. Kramnik's decision was governed by concrete calculation of the forcing maneuver $\text{Nb5}-\text{d6}-\text{f7}$, not by a proverb.
  * **No Amateur Psychoanalysis of Tactical Errors:** Never diagnose a concrete calculation oversight as a deep psychological flaw (critique of Amatzia Avni's *Practical Chess Psychology*, *MFTL* pp. 145–152). When White played $13.\text{Nh3?}$ in *Sulashvili–Cornette, 2000* (Ex. 79) and lost to $13...\text{Nc5!}$ (threatening $14...\text{Nxa2+\#}$ and $14...\text{Ncd3+}$), the error was a concrete tactical oversight, not a psychological delusion about "forgetting that a retreating piece can attack." Similarly, when Hendriks missed $40.\text{Rf3+!}$ at Ply $5$ against GM Ivan Nemet (*MFTL* Ex. 80, pp. 148–149), the cause was simply a $1$-ply calculation shortfall, not "euphoria" or "over-optimism."

---

### 2.2 Anti-Dogmatic Prompting Rules for `Comp 3`

#### A. Rules Derived Strictly from Source
1. **Never Lecture with Static Checklists:** `Comp 3` must never ask the user to list static positional imbalances, pawn structure labels, or general plans before allowing or evaluating a concrete move.
2. **Never Dismiss a Move Using Positional Clichés:** `Comp 3` must never reject a user's candidate move by citing a general rule (e.g., "don't trade your bishop for a knight," "don't attack on the wing when the center is open," "don't advance flank pawns"). Every rejection must be grounded in a concrete refutation line (‘Well, what do you play here after [Move X]?’).
3. **No Barnum Statements or Contradictory Maxims:** `Comp 3` must never output generic self-help advice, hedged two-way proverbs, or retrospective "scoreboard journalism."
4. **No Psychological Diagnosis of Blunders:** `Comp 3` must never attribute a user's blunder to "tunnel vision," "greed," "fear," "overconfidence," or "loss of focus." It must address only the specific move or tactical detail that was missed on the board.
5. **Notation is the Primary Language:** Keep verbal commentary concise and subservient to concrete variations. Positions and moves are not illustrations of higher verbal principles—the concrete moves and variations *are* the lesson.

#### B. Proposed Engineering Interpretations for `Comp 3` Prompt Guardrails

| Forbidden Dogmatic / Barnum Prompt Pattern (`Comp 3` Blacklist) | Hendriks-Aligned Socratic Prompt Pattern (`Comp 3` Whitelist) |
| :--- | :--- |
| *"Before we look at your move $1.\text{Rc6}$, let's step back: what are the main positional characteristics and imbalances of this position?"* | *"You spotted $1.\text{Rc6}$ right away! If Black captures with $1...\text{Bxc6 } 2.\text{dxc6}$, what concrete follow-up did you have in mind?"* |
| *"Trading your strong bishop on $b3$ for Black's passive knight on $a5$ violates positional principles, and $21.\text{Rxg7}$ leaves you with too few attacking pieces."* | *"Let's test $21.\text{Rxg7!}$ concretely: after $21...\text{Kxg7 } 22.\text{Bxh6+ Kh8 } 23.\text{Rg1}$, how do you meet Black's defence $23...\text{Qe7}$?"* |
| *"Remember the golden rule: when your opponent attacks on the wing with $\text{g4}$, you must counterattack in the center with $...\text{e5}$!"* | *"White just pushed $17.\text{g4}$. Does $17...\text{e5}$ actually work after $18.\text{dxe6 fxe6 } 19.\text{Bc4!}$, or is there a concrete way to exploit the square White just weakened?"* |
| *"You played $18...\text{Rxc3?}$ because you got overconfident and lost your sense of danger. You need to balance active ideas with defensive awareness."* | *"You calculated $18...\text{Rxc3 } 19.\text{Bxc3 Qxc3}$, which looks like it wins a pawn. Look closely at the $c$-file and your king on $e8$—what surprising move does White have at move $20$?"* |

* **Unsupported / Unknown Parameters:**
  * Exact NLP prompt-template weights or LLM temperature settings for `Comp 3`: `unknown`.

---

## 3. Rules and Workflows for `Comp 5` (Post-Game Analysis, Puzzle Curation, & Longitudinal Tracking)

While the prompt highlights `Comp 1` and `Comp 3` in its two numbered focus areas and requests rules for `Comp 5` in the header, Hendriks provides explicit, actionable rules for post-game engine analysis, training puzzle selection, expectation management, and statistical result tracking that map directly to `Comp 5`.

### 3.1 Source-Derived Rules for Post-Game Analysis & Engine Interaction

#### Rule 3.1.1: Pre-Engine Human Candidate Logging
* **Source Basis (*MFTL* Ch. 23, pp. 209–211):**
  * Before activating an analysis engine after a game, the player **must** record all candidate moves, variations, and feared threats they consciously considered during the game.
  * *Why:* An engine only displays the top $4$ or $5$ objectively best moves. If a player considered a tempting human sacrifice (such as $11.\text{Bxh7+?}$ in Exercise 116) and rejected it—or missed why it was wrong—the engine will not proactively explain the refutation ($11...\text{Kxh7 } 12.\text{Ng5+ Kg8 } 13.\text{Qh5 Qa5+! } 14.--\text{ Qf5}$) unless the human line is explicitly entered and queried.

#### Rule 3.1.2: Active Engine Interrogation via Null-Moves and Threat Execution
* **Source Basis (*MFTL* Ch. 23, p. 209; Ch. 25, pp. 231–232):**
  * Merely staring at an engine's numeric evaluation and top move (e.g., seeing $"17.\text{Ne4 } +0.42"$) teaches the player nothing.
  * **Threat Execution Rule:** If the player feared an opponent's move (e.g., $17...\text{Rxb2}$) and does not understand how the engine's recommended move ($17.\text{Ne4}$) prevents it, the player must play $17...\text{Rxb2}$ on the board to see how the engine refutes it.
  * **Null-Move Probing Rule:** When an engine recommends a mysterious quiet move (such as $22...\text{Kg7!}$ in *Sutovsky–Ivanchuk, 2011*, *MFTL* Ex. 130, pp. 231–232), the player should insert consecutive **null moves** (skipping White's turn) to watch the engine unveil its concrete multi-move threat sequence ($23.--\text{ Rh8}$, $24.--\text{ Rd5}$, $25.--\text{ Rdh5}$, reaching $-7.00$).

### 3.2 Source-Derived Rules for Puzzle Curation & Expectation Management

#### Rule 3.2.1: Mitigate Puzzle Expectation Bias via Mixed Sets & "False Traps"
* **Source Basis (*MFTL* Preface, p. 9; Ch. 24, pp. 216–221; Ch. 25, pp. 224–231; Ch. 26, pp. 234–239):**
  * Presenting a position in a themed tactics chapter (e.g., "Discovered Attack" or "Sacrifices") artificially inflates performance by alerting the student that a flashy, forcing solution exists. In *Kasparov–Hübner, 1985* (*MFTL* Ex. 117, pp. 216–217), over half of Hendriks's students played dubious sacrifices ($32.\text{Nxf7?}$ or $32.\text{Nxg6?}$) instead of the strong rook lift $32.\text{Rb3!}$ ($-\text{h3}$) simply because they assumed a puzzle required a violent combination.
  * **Mixed & Clue-Free Presentation:** Exercises must mix tactical blows, quiet strategic maneuvers, defensive only-moves, and equal positions without thematic labels or hints.
  * **False-Combination Traps:** Include positions where the standard sacrificial pattern fails to a hidden counter-blow (e.g., *MFTL* Ex. 120, pp. 218–219, where the routine Greek Gift variation $1.\text{Rxh7?}$ is refuted by the intermezzo $1...\text{Qxc2+!}$, forcing White to play a quiet move like $1.\text{Qd2}$ instead).
  * **Random Puzzling (The TWIC Method):** Select positions at pre-decided move numbers from recent tournament games (e.g., Game $200$ Move $10$, Game $300$ Move $15$, *MFTL* p. 234) where no special "killer move" is guaranteed, requiring the student to choose a move and evaluate the position under realistic game uncertainty, followed by an engine check that penalizes blunders (unlike traditional "guess-the-move" books that only award positive points).

#### Rule 3.2.2: Opening-Driven Pattern ("Meme") Accumulation
* **Source Basis (*MFTL* Ch. 23, pp. 204–207; *OOGM* Ch. 32, pp. 672–689; Ch. 33, pp. 694–710; Ch. 35, pp. 745–768; Ch. 36, pp. 771–785):**
  * Contrary to trainers who forbid opening study below $2400$ Elo, Hendriks argues that studying openings is the most effective vehicle for improvement because it has an immediate **study $\leftrightarrow$ practice feedback loop** in every game played (unlike rare theoretical endgames or abstract middlegame books).
  * Opening study should focus on accumulating concrete, replicable tactical and positional "memes" tied to specific structures—such as $\text{Ba3}$ to trap an uncastled king in the center, the $\text{Bxh6}$/$\text{Bxh3}$ sacrifice, the $\text{h2-h4-h5-h6}$ rook-pawn advance, fighting for the $d5$/$f5$ outposts, and exploiting the Wyvill formation ($\text{b3}$, $\text{Ba3}$, $\text{Na4}$, $\text{c4}$).
  * Endgame training should prioritize periodically rehearsing high-value "verdict" positions (e.g., Lolli's drawing construction, Stamma's rook sacrifice, basic $\text{R+P}$ and $\text{B+P}$ fortresses) so they can be executed on increment without calculation errors.

### 3.3 Source-Derived Rules for Statistical Tracking & Anti-Psychologizing of Results

#### Rule 3.3.1: Account for Normal Statistical Variance Before Diagnosing "Form"
* **Source Basis (*MFTL* Ch. 15, pp. 127–134):**
  * Using a mathematical model of a $9$-round tournament between equal opponents (probabilities: $P(\text{Win}) = \frac{1}{3}$, $P(\text{Draw}) = \frac{1}{3}$, $P(\text{Loss}) = \frac{1}{3}$), the expected score is $4.5$, and the exact expected absolute deviation from $4.5$ is **$0.970761477$** ($\approx 1.0$ full point), with the following probability distribution:
    * $4.5 - 4.5$: $15.9\%$
    * $5.0 - 4.0$ or $4.0 - 5.0$: $29.5\%$
    * $5.5 - 3.5$ or $3.5 - 5.5$: $23.4\%$
    * $6.0 - 3.0$ or $3.0 - 6.0$: $15.8\%$
    * $6.5 - 2.5$ or $2.5 - 6.5$: $9.0\%$
    * $7.0 - 2.0$ or $2.0 - 7.0$: $4.2\%$
    * $7.5 - 1.5$ or $1.5 - 7.5$: $1.6\%$
    * $8.0 - 1.0$ or $1.0 - 8.0$: $0.45\%$
    * $8.5 - 0.5$ or $0.5 - 8.5$: $0.09\%$
    * $9.0 - 0.0$ or $0.0 - 9.0$: $0.001\%$
  * Furthermore, $50\%$ of the variance in a player's tournament result comes from fluctuations in the *opponents'* blunder rates.
  * **Coaching Mandate:** Do not draw conclusions from small samples (e.g., $5$ games with a new opening is meaningless; $\approx 50$ games is needed to evaluate an opening's performance). Never invent psychological explanations ("bad form," "lack of confidence," "lost sharpness," "hot-hand streak," or "Angstgegner") for tournament over- or under-scores of $\pm 1$ to $\pm 2$ points that fall completely within normal binomial/trinomial variance.

---

### 3.4 Proposed Engineering Interpretations for `Comp 5`
* **Pre-Engine Reflection Gate (`Comp 5`):** In post-game review, lock the engine evaluation bar until the user inputs their own candidate moves and the specific refutations they feared at key turns. `Comp 5` then automatically runs the engine on the user's unplayed candidate branches (especially rejected sacrifices) to verify whether the sacrifice was actually sound (as in Ex. 115) or refuted by a specific defensive move (as in Ex. 116).
* **Null-Move Threat Visualizer (`Comp 5`):** When an engine suggests a quiet positional or prophylactic move that the user does not understand, `Comp 5` executes a $2$-to-$3$ turn null-move sequence to visually demonstrate the engine's concrete threat plan on the board.
* **Personal Tactics & "Random Puzzle" Generator (`Comp 5`):**
  * Harvests missed combinations and played combinations from the user's own online games (minimum $5$-minute blitz or slower, *MFTL* p. 211, 239; bullet games are excluded) into a personal spaced-repetition database.
  * Serves clue-free mixed puzzles that include non-tactical game positions ("Random Puzzling") and "false sacrifice" traps to prevent puzzle-expectation bias.
* **Statistical Variance Filter (`Comp 5`):** Suppresses automated "form," "streak," or "psychological slump" alerts when a user's recent tournament or session score lies within the expected random deviation ($\approx \pm 1.0$ point per $9$ games) or when an opening sample size is below $N = 50$ games.
* **Unsupported / Unknown Parameters:**
  * Specific spaced-repetition interval formulas or UI layout specifications for `Comp 5`: `unknown`.