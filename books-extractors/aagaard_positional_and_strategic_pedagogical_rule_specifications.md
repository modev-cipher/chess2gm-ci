# Pedagogical Rule Specifications: GM Jacob Aagaard's *Positional Play* & *Strategic Play*

## 0. Epistemic & Architectural Boundaries

To maintain strict fidelity to the source texts (*Grandmaster Preparation: Positional Play*, 2012 [hereafter **PP**], and *Grandmaster Preparation: Strategic Play*, 2013 [hereafter **SP**]), every specification object in this document enforces a hard partition between two domains:

1. **`source_derived`**: Qualitative rules, taxonomy, positional concepts, failure modes, and exemplar games explicitly stated by Aagaard. Where an engineering system requires quantitative parameters (such as centipawn evaluation thresholds, search depths, mobility counts, or algorithmic weights) that Aagaard does not define, those fields are explicitly marked as `"unknown"`.
2. **`proposed_engineering_interpretation`**: The translation of Aagaard's qualitative coaching framework into formal symbolic state-delta checks ($\Delta$) for `Comp 3` Socratic dialogue generation and board-structure predicates for `Comp 4` workout tagging.

### Source Taxonomy of Chess Decisions (SP, pp. 21–25; PP, pp. 8–10, 16)
Aagaard divides over-the-board decisions into four distinct categories, which govern how `Comp 3` and `Comp 4` should classify positions:
* **Category 1: Known/Forced Decisions (SP, p. 21)**: Opening preparation, theoretical endgames, recaptures, and forced moves. Typical user errors: spending excessive time on decisions already made, or assuming a recapture is forced when alternatives exist.
* **Category 2: Simple Decisions (SP, p. 22; PP, pp. 8–10, 16)**: Quiet, non-forcing positions of limited immediate tactical significance. A player may make two or three suboptimal choices before position deterioration becomes obvious. Pure calculation cannot solve these positions and leads to frustration. Aagaard notes a common failure mode here: playing *"aesthetic moves"*—moves that look visually natural (such as fianchettoing a bishop by routine) but lack any concrete plan or connection to the position's demands (PP, p. 16).
* **Category 3: Critical Moments (SP, p. 22)**: Highly tactical positions where a single inaccuracy forfeits the game or a decisive advantage.
* **Category 4: Complex Decisions (SP, pp. 23–25)**: Positions combining critical tactical elements with long-term abstract planning beyond the calculation horizon of humans (and sometimes engines). Whereas *positional play* deals with immediate placement and concessions in the current position, *strategic play* aims in a long-term direction—often requiring moves that appear anti-positional in the short term (weighed against dynamic or structural gains further down the line). Even in Category 4 positions, Aagaard instructs players to ask the **3 Core Positional Questions** *before* systematic calculation so that non-obvious candidate moves enter consideration (SP, p. 24).

---

## 1. The 3 Core Positional Questions (`Comp 3` Socratic Framing)

When a user misplays a quiet, non-forcing middlegame position (a Category 2 "Simple Decision" or the pre-calculation phase of a Category 4 "Complex Decision"), `Comp 3` diagnoses the mistake through Aagaard's three foundational questions (PP, p. 8; SP, p. 24):
1. **Where are the weaknesses?** (PP, Chapter 1, pp. 23–70)
2. **Which is the worst-placed piece?** (PP, Chapter 2, pp. 71–118)
3. **What is your opponent's idea?** (PP, Chapter 3, pp. 119–152)

Below are the structured `PedagogicalRuleSpec` JSON objects covering each question and its explicit sub-mechanisms from **PP**.

### 1.1 Question 1: Where are the Weaknesses? (`COMP3-Q1`)

```json
{
  "spec_id": "COMP3-Q1-WEAKNESSES",
  "component_target": "Comp_3_Socratic_Framing",
  "pedagogical_focus": "Question 1: Where are the weaknesses?",
  "position_regime": "Non-forcing middlegame (Category 2 Simple Decisions & Category 4 Pre-Calculation)",
  "source_citations": [
    "PP, pp. 11-13 (Visualizing the Three Questions)",
    "PP, pp. 23-47 (Chapter 1: Weaknesses)",
    "SP, p. 24 (Author's Preface)"
  ],
  "source_derived": {
    "core_definition": "A square of importance that is poorly defended or undefended and can be exploited by the opponent. The square may be empty, occupied by a pawn, or occupied by a piece (PP, p. 28).",
    "sub_mechanisms": [
      {
        "id": "Q1-M1-PAWN-WEAKNESS",
        "name": "Static vs. Short-Term Pawn Weaknesses",
        "rule_summary": "Pawn weaknesses (isolated, backward, doubled, or overextended constellations) are primarily static and long-term. What matters is not merely their existence, but the relative ease or difficulty of attacking versus defending them, and how short-term tactical concessions compound long-term structural defects (PP, pp. 29-33).",
        "exemplar_games": [
          "Grischuk - Mastrovasilis, Istanbul 2012 (PP, p. 29: targeting the critical c5-pawn over less accessible weaknesses on a7, c6, f5, h7)",
          "Kramnik - Ivanchuk, Istanbul 2012 (PP, pp. 29-31: 23.Na4? creates weak queenside pawns that interact fatally with long-term kingside pawn rigidity on f2/g2)",
          "Adhiban - Sethuraman, Vung Tau 2008 (PP, pp. 31-33: exploiting an overloaded c7-pawn and weak c5-pawn)"
        ]
      },
      {
        "id": "Q1-M2-SQUARE-COMPLEX",
        "name": "Weakened Squares and Missing Bishop Complexes",
        "rule_summary": "Every pawn advance forfeits control over adjacent squares. While weak pawns are static, weak squares typically generate dynamic possibilities and outposts for enemy pieces (PP, p. 33). A major sub-pattern is the 'missing/absent bishop' theme, where exchanging or misrouting a bishop leaves the squares of its color complex vulnerable to occupation or penetration (PP, pp. 53, 207; SP, p. 241).",
        "exemplar_games": [
          "Kramnik - Aronian, Istanbul 2012 (PP, pp. 24-28: early ...a6 and dark-squared bishop trade leave b6/c5/c7 weak)",
          "P.H. Nielsen - Areshchenko, Germany 2011 (PP, pp. 33-34: 29.e4? weakens the f3-square and d3-pawn instead of consolidating with 29.f3!)",
          "Kasparov - Vallejo Pons, Linares 2004 (PP, pp. 34-38: weighing the b6/c5/d6 dark-square constellation against the weakened h6/g7 kingside squares)"
        ]
      },
      {
        "id": "Q1-M3-HOOKS",
        "name": "Hooks (Advanced Pawn Targets)",
        "rule_summary": "An advanced pawn acts as a 'hook' that the opponent can challenge with a pawn thrust to force open files, fracture a pawn chain, or expose the king (PP, pp. 38-42).",
        "exemplar_games": [
          "Kramnik - Ivanchuk, Istanbul 2012 (PP, p. 39: White's b3-pawn serves as a hook for Black's ...a7-a5-a4-axb3)",
          "Matthias - Shengelia, Germany 2005 (PP, pp. 39-40: Black's ...h6 acts as a hook for White's g4-h4-g5 line-opening attack)",
          "Adams - Giorgadze, Groningen 1997 (PP, pp. 40-41: Black's g6-pawn acts as a hook for h4-h5)",
          "Adhiban - Sethuraman, Vung Tau 2008 (PP, pp. 41-42: Black's f6-pawn serves as a hook for 11.e5!)"
        ]
      },
      {
        "id": "Q1-M4-KING-SHELTER",
        "name": "King Position Weaknesses",
        "rule_summary": "The safety of the king is a critical positional factor. A square near the king is weak not merely when undefended, but when multiple enemy pieces can converge on it while defenders are pinned, overloaded, or absent (PP, pp. 42-44).",
        "exemplar_games": [
          "N.N. - Nohr, Aarhus 1992 (PP, pp. 42-43: g2 is the true weakness rather than h2 because all Black pieces can target g2 while the f2-knight is pinned)",
          "Cheparinov - Halkias, Helsingor 2012 (PP, pp. 43-44: combining threats against the weakly defended h7-pawn and a7-pawn)"
        ]
      },
      {
        "id": "Q1-M5-CREATING-FIXING",
        "name": "Creating and Fixing Weaknesses",
        "rule_summary": "Players must actively provoke weaknesses in the opponent's camp (e.g., forcing a pawn move that creates holes or split pawns) and 'fix' existing weaknesses (using pawns or piece pressure so the opponent cannot liquidate the weak pawn or square) (PP, pp. 44-47).",
        "exemplar_games": [
          "Carlsen - Gelfand, Moscow 2006 (PP, pp. 44-45: 12...d5! and 14...c5! create dark-square weaknesses on f2/e3/d4)",
          "Ponomariov - Korchnoi, Donetsk 2001 (PP, pp. 45-46: 27.Qg4! provokes ...g6, weakening Black's kingside dark squares)",
          "Spassky - Donner, Leiden 1970 (PP, pp. 46-47: 21.Bf1-c4! fixes the backward e6-pawn along the a2-g8 diagonal)"
        ]
      }
    ],
    "quantitative_thresholds": {
      "centipawn_loss_trigger": "unknown",
      "weakness_accessibility_weight": "unknown",
      "king_safety_attacker_count_threshold": "unknown",
      "search_depth": "unknown"
    }
  },
  "proposed_engineering_interpretation": {
    "symbolic_delta_checks": [
      {
        "check_id": "DELTA_SELF_WEAKNESS_CREATED",
        "description": "Compare board state before user move (S_pre) and after user move (S_user) vs. engine/coach best move (S_best). Trigger if S_user creates a new backward/isolated pawn, leaves an important central/flank square without pawn protection while opponent retains the matching-color bishop or knight, or advances a flank pawn that becomes a 'hook' attackable by an opponent pawn lever within 1-2 moves, whereas S_best avoids this concession."
      },
      {
        "check_id": "DELTA_MISSED_TARGET_FIXING",
        "description": "Trigger if S_pre contains an opponent backward/isolated pawn capable of advancing to liquidate itself, and S_best blocks, pins, or fixes that square/pawn while S_user allows the opponent pawn to advance or trade off."
      },
      {
        "check_id": "DELTA_MISSED_HOOK_EXPLOITATION",
        "description": "Trigger if S_pre features an advanced opponent pawn ('hook') protecting the king or a key complex, and S_best initiates or prepares a pawn lever against that hook while S_user plays a non-interacting move."
      }
    ],
    "socratic_prompts": {
      "on_self_square_or_pawn_weakened": [
        "Every pawn move strengthens some squares but permanently gives up control of others. Which square or pawn in your camp just became harder to defend after your move?",
        "Look at the squares around your pawn structure—can your opponent occupy or attack the square you just left behind?"
      ],
      "on_hook_created_or_ignored": [
        "Notice the advanced pawn on that flank. Does it act as a shield, or does it give the opponent a 'hook' to challenge and open lines?",
        "Where is the hook in your opponent's pawn structure, and how can you challenge it to open a file?"
      ],
      "on_missed_fixing_or_exploitation": [
        "Your opponent has a vulnerable pawn/square, but right now it still has a chance to free itself. How can you fix that weakness in place before it escapes?",
        "Which weakness in the opponent's camp is easiest for your pieces to gang up on right now, and which ones are merely optical?"
      ]
    }
  }
}
```

### 1.2 Question 2: Which is the Worst-Placed Piece? (`COMP3-Q2`)

```json
{
  "spec_id": "COMP3-Q2-WORST-PIECE",
  "component_target": "Comp_3_Socratic_Framing",
  "pedagogical_focus": "Question 2: Which is the worst-placed piece?",
  "position_regime": "Non-forcing middlegame (Category 2 Simple Decisions & Category 4 Pre-Calculation)",
  "source_citations": [
    "PP, pp. 71-95 (Chapter 2: Pieces)",
    "SP, pp. 91-98 (Chapter 2: Pieces)"
  ],
  "source_derived": {
    "core_definition": "Following Tarrasch's maxim that one poorly-placed piece makes the whole position bad (PP, p. 71), a player must identify the piece with the lowest current contribution (or the one obstructing friendly pieces) and find its 'ideal square'—where its potential dynamic value is maximized—or exchange/sacrifice to liberate the army (PP, p. 72).",
    "sub_mechanisms": [
      {
        "id": "Q2-M1-IDEAL-SQUARES",
        "name": "Routing the Worst-Placed Piece to its Ideal Square",
        "rule_summary": "Identify the piece doing the least work (or obstructing rooks/bishops) and map a multi-move trajectory to its ideal square. Note the distinction between a genuinely bad bishop (no future scope) and a 'bad' bishop defending good pawns that retains future prospects (PP, pp. 72-80).",
        "exemplar_games": [
          "Vaulin - Prandstetter, Pardubice 1996 (PP, pp. 72-74: Black routes the hemmed-in c8-bishop via ...Bd7-e8-g6-e4; White routes the offside c2-knight via Ne1-d3-e5)",
          "Pedersen - Aagaard, Denmark 2012 (PP, pp. 77-78: White reroutes the c3-knight via Nb1-d2-b3 to target the weak c5-square)",
          "Aagaard - Isonzo, Arco 2005 (PP, pp. 78-80: placing the bishop on f3 to defend e4 and restrain ...d5/...f5, then activating the dormant f1-rook via Kg2 and Rh1-a1)",
          "Aabling-Thomsen - Aagaard, Helsingor 2012 (PP, pp. 91-95: systematic multi-stage plan placing the c8-bishop on d5 and routing the b6-knight via ...Nc8-e7-f5)"
        ]
      },
      {
        "id": "Q2-M2-CREATING-SQUARES-FOR-PIECES",
        "name": "Creating Squares and Scope via Pawn Play",
        "rule_summary": "A primary purpose of pawn play is creating outposts, open files, or diagonals for restricted pieces. Sometimes simply securing control over a square (without immediately occupying it) ties down the opponent's army (PP, pp. 80-84).",
        "exemplar_games": [
          "Kozakov - Topalovic, Varazdin 2003 (PP, pp. 74-77: 17...f6!? opens the f-file and creates the e8-h5-g6-e4 route for the locked d7-bishop)",
          "Gelfand - Markowski, Polanica Zdroj 1998 (PP, pp. 80-82: 22.e5! sacrifices a pawn so the passive c3-knight can reach the dominant e4-square)",
          "Portisch - Kristiansen, Skopje 1972 (PP, pp. 83-84: 16.a4! fixes the queenside to secure the c4-square for White's knight)"
        ]
      },
      {
        "id": "Q2-M3-EXCHANGES",
        "name": "Strategic Exchanges",
        "rule_summary": "Exchange your worst-placed piece (such as a bad bishop or offside knight) for an active opponent piece or key defender. Always evaluate an exchange by the quality and coordination of the pieces that remain on the board, and never execute a superficial 'bad-bishop' trade if it leaves the rest of your pieces without a plan and gives the opponent time to expand (PP, pp. 84-88).",
        "exemplar_games": [
          "Aagaard - Hossain, Dresden 2008 (PP, pp. 85-87: 13...Bg5? trades Black's bad bishop but wastes time and leaves the remaining Black pieces planless while White expands on the queenside)",
          "Khalifman - J. Polgar, Las Vegas 1999 (PP, pp. 87-88: 22.Bh3! trades White's inactive e2-bishop for Black's key e6-defender)"
        ]
      },
      {
        "id": "Q2-M4-POSITIONAL-SACRIFICES",
        "name": "Positional Sacrifices for Piece Activation",
        "rule_summary": "Sacrifice a pawn or the exchange to secure an unassailable outpost for a minor piece, open lines for dormant pieces, or permanently shut enemy rooks/bishops out of the game (PP, pp. 89-91).",
        "exemplar_games": [
          "Milov - Yermolinsky, Las Vegas 2006 (PP, pp. 89-90: 11.e5! sacrifices a pawn to claim the e4-square for White's pieces and kill Black's dynamic counterplay)",
          "Radjabov - Kramnik, Istanbul 2012 (PP, pp. 90-91: 26...Rec5 and 27...R8xc6 sacrifices the exchange to eliminate White's c6-knight and lock the position)"
        ]
      },
      {
        "id": "Q2-M5-LOOSE-PIECES",
        "name": "Loose Pieces Drop Off (LPDO)",
        "rule_summary": "Undefended pieces are tactical and positional weaknesses. Spotting loose pieces allows players to execute tempo-gaining maneuvers or tactical strikes that improve piece placement (PP, p. 91).",
        "exemplar_games": [
          "Kazhgaleyev - Zherebukh, Cappelle la Grande 2010 (PP, p. 91: 22.Qe4! exploits the undefended b7-bishop and h7-pawn simultaneously)"
        ]
      }
    ],
    "quantitative_thresholds": {
      "piece_mobility_floor": "unknown",
      "obstruction_penalty_weight": "unknown",
      "exchange_evaluation_delta": "unknown",
      "search_depth": "unknown"
    }
  },
  "proposed_engineering_interpretation": {
    "symbolic_delta_checks": [
      {
        "check_id": "DELTA_WORST_PIECE_IGNORED",
        "description": "Identify the friendly piece with the lowest mobility/forward scope or one that blocks a friendly rook/bishop in S_pre. Trigger if S_best initiates a maneuver, pawn break, or exchange involving this least-active piece, whereas S_user moves an already well-placed piece ('aesthetic move') without improving the worst-placed piece."
      },
      {
        "check_id": "DELTA_UNFAVORABLE_PIECE_TRADE",
        "description": "Trigger if S_user initiates a minor-piece exchange that either (a) trades an active friendly piece for a passive/restricted opponent piece, or (b) trades a 'bad' friendly piece at the cost of developmental tempi that allow the opponent to seize key squares in S_user, whereas S_best retains tension or prepares the rest of the army."
      },
      {
        "check_id": "DELTA_LOOSE_PIECE_EXPOSURE",
        "description": "Trigger if S_user leaves a friendly piece undefended (or fails to exploit an undefended opponent piece in S_pre) that S_best targets via a double attack, X-ray, or tempo-gaining regrouping."
      }
    ],
    "socratic_prompts": {
      "on_worst_piece_ignored": [
        "Scan all of your pieces—including your rooks and knights. Which one is currently doing the least work or getting in the way of its teammates?",
        "If you could pick up your least active piece and place it on any dream square on the board, what would that 'ideal square' be, and how can you route it there?"
      ],
      "on_aesthetic_or_superficial_move": [
        "Your move looks natural on the surface, but does it actually improve your worst-placed piece or connect to a concrete plan?",
        "Before trading that piece, look at the pieces that will remain on the board—whose remaining army is better coordinated?"
      ],
      "on_loose_pieces": [
        "Check which pieces and pawns on the board are currently undefended. Does that loose piece give you—or your opponent—a tactical target to gain time?"
      ]
    }
  }
}
```

### 1.3 Question 3: What is Your Opponent's Idea? (`COMP3-Q3`)

```json
{
  "spec_id": "COMP3-Q3-PROPHYLAXIS",
  "component_target": "Comp_3_Socratic_Framing",
  "pedagogical_focus": "Question 3: What is your opponent's idea?",
  "position_regime": "Non-forcing middlegame (Category 2 Simple Decisions & Category 4 Pre-Calculation)",
  "source_citations": [
    "PP, pp. 15-21 (The Three Questions in Action: Ganguly - Aagaard)",
    "PP, pp. 119-129 (Chapter 3: Prophylaxis)",
    "SP, pp. 143-149 (Chapter 3: Prophylaxis)"
  ],
  "source_derived": {
    "core_definition": "Prophylactic thinking is paying attention to the opponent's ideas—both positional and tactical. It does not mean blindly preventing every opponent plan, but taking their intentions into account before committing to a move (PP, pp. 120, 265; SP, p. 144).",
    "sub_mechanisms": [
      {
        "id": "Q3-M1-LAST-MOVE-INTENT",
        "name": "The Idea Behind the Opponent's Last Move",
        "rule_summary": "Always ask what concrete tactical or positional point the opponent's last move prepared, and search for hidden flaws or intermediate resources in their intended sequence (PP, pp. 120-122).",
        "exemplar_games": [
          "Aagaard - Shengelia, Porto Carras 2011 (PP, pp. 120-121: Black spots the tactical flaw in White's 14.Rc1? via 14...Nxd4! and 16...Rxc4!)",
          "Grigoryan - Zherebukh, Athens 2012 (PP, pp. 121-122: Black plays 29...Kf7??, overlooking White's intermediate 30.f5 Bxf5 31.fxg6+!)"
        ]
      },
      {
        "id": "Q3-M2-SHORT-TERM-GOALS",
        "name": "What Would Your Opponent Do If It Were Their Move Now?",
        "rule_summary": "Mentally pass the turn to identify the opponent's immediate threat or short-term break before executing your own plan (PP, p. 122).",
        "exemplar_games": [
          "Ahmed - Shaw, Edinburgh 2003 (PP, p. 122: Black plays 29...Bd7? focusing only on his own ...Nf5 dream, overlooking White's immediate 30.Be3! and f4-f5 break down the e-file)"
        ]
      },
      {
        "id": "Q3-M3-LONG-TERM-GOALS",
        "name": "Anticipating Long-Term Regroupings and Freeing Breaks",
        "rule_summary": "When holding a static advantage or navigating a quiet position, identify how the opponent intends to free their game (e.g., via a pawn break like ...c5/...d6/...e5/...g5 or a long knight transfer) and neutralize or prepare for it before launching premature attacks (PP, pp. 16-21, 122-127).",
        "exemplar_games": [
          "Ganguly - Aagaard, Helsingor 2010 (PP, pp. 16-21: White fails to play f2-f3 or Ne1-d3, allowing Black's knight to trek from b8-a6-c7-e8-d6-e4-c3)",
          "Eljanov - Kamsky, Kallithea 2008 (PP, pp. 123-124: 14.e3! and 15.Rac1! overprotect d4 and c4 in advance of Black's ...Rc8 and ...d6/d5 counterplay)",
          "Gligoric - Unzicker, Bath 1973 (PP, pp. 125-126: 30.Kg2! prevents Black's ...c4 sacrifice before occupying e5)",
          "Kosintseva - Mkrtchian, Jermuk 2012 (PP, pp. 119, 127: White plays 21.Rf3? instead of 21.c4!, allowing 21...Bc6! to freeze the c2-weakness before ...Nc8)"
        ]
      },
      {
        "id": "Q3-M4-COMBINED-PROPHYLAXIS",
        "name": "Combining Prophylaxis with Active Goals",
        "rule_summary": "The highest form of prophylaxis executes a move that simultaneously advances one's own development or central pressure while rendering the opponent's planned regrouping impossible (PP, pp. 127-129).",
        "exemplar_games": [
          "Ferry - Aagaard, Bearsden 2007 (PP, pp. 127-129: 16...d6! challenges the center while preventing White's Nd3-f4/Bb4 untangling plan)"
        ]
      }
    ],
    "quantitative_thresholds": {
      "opponent_threat_severity_threshold": "unknown",
      "prophylactic_horizon_plies": "unknown",
      "search_depth": "unknown"
    }
  },
  "proposed_engineering_interpretation": {
    "symbolic_delta_checks": [
      {
        "check_id": "DELTA_NULL_MOVE_OPPONENT_THREAT",
        "description": "Execute a null-move (pass turn) in S_pre to identify the opponent's top candidate plan (M_opp_plan: e.g., a freeing pawn break, an outpost occupation, a pin/X-ray tactic, or a multi-step piece transfer). Trigger if S_best prevents, delays, or prepares a refutation against M_opp_plan, whereas S_user allows M_opp_plan to execute with a significant evaluation swing in the opponent's favor."
      },
      {
        "check_id": "DELTA_MISSED_INTERMEDIATE_COUNTER",
        "description": "Trigger if S_user initiates an exchange or attack that fails to an opponent intermediate move (zwischenzug) or counter-strike along an open/X-rayed line within the immediate tactical horizon."
      }
    ],
    "socratic_prompts": {
      "on_missed_immediate_idea": [
        "If you passed your turn right now and gave your opponent two moves in a row, what is the very first move they would want to play?",
        "Look closely at your opponent's last move. What concrete threat or tactical resource did it just set up?"
      ],
      "on_missed_long_term_plan": [
        "How is your opponent planning to free their cramped pieces or challenge your control of the center over the next few moves?",
        "Can you find a move that improves your own position while simultaneously stopping your opponent's main regrouping idea?"
      ]
    }
  }
}
```

---

## 2. The 5 Strategic Decision Arenas (`Comp 4` Mining)

In *Grandmaster Preparation: Strategic Play* (**SP**), Aagaard transitions from "Simple Decisions" (where positional rules of thumb dominate) to "Complex Decisions" (Category 4), where **calculation, positional evaluation, and long-term abstract thinking** merge (SP, pp. 21, 23–25). Aagaard organizes these complex strategic workouts into **5 Strategic Decision Arenas**:
1. **Squares** (SP, Chapter 1, pp. 33–90)
2. **Pieces** (SP, Chapter 2, pp. 91–142)
3. **Prophylaxis** (SP, Chapter 3, pp. 143–192)
4. **Dynamics** (SP, Chapter 4, pp. 193–257)
5. **Fighting the Tide** (SP, Chapter 5, pp. 259–301)

Aagaard explicitly notes that in positions of great complexity, general principles can be overridden by concrete tactics (SP, p. 23), and categorizing complex positions into five boxes involves some overlap (SP, pp. 23, 26, 260). Below are the structured specifications and board-structure predicates for `Comp 4` to mine, tag, and serve mixed positional/tactical workouts across these five arenas.

### 2.1 Arena 1: Squares (`COMP4-ARENA-1-SQUARES`)

```json
{
  "arena_id": "COMP4-ARENA-1-SQUARES",
  "arena_name": "Squares",
  "component_target": "Comp_4_Workout_Mining",
  "source_citations": [
    "SP, pp. 24-25 (Preface: Marin - Rowson)",
    "SP, pp. 33-90 (Chapter 1: Squares, 2 introductory games + 28 exercises)"
  ],
  "source_derived": {
    "arena_definition": "Complex positions shaped by a fight for specific squares or color complexes—as weaknesses, strongpoints/outposts, or structural targets—where players must weigh long-term square control against short-term material or tactical concessions (SP, p. 34).",
    "board_structure_characteristics": [
      "Provoking or punishing premature opponent pawn advances that permanently weaken squares behind them (e.g., Shirov - Solak, SP, pp. 34-35: retreating ...Nf5-h6-g8!! to provoke g2-g4 and target light-square/kingside weaknesses; Mamedyarov - Sasikiran, SP, pp. 35-38: punishing 7...a5? which weakens b5 and d6/c7).",
      "Exchanging a strong minor piece (or sacrificing a pawn) to eliminate the opponent's defender of a key square complex or to open the position when ahead in development (e.g., Aronian - Karjakin, SP, pp. 46-47: 29.Nxe6! fxe6 30.d5! to shatter the c6-prop and expose e4/b7/d6; Ivanisevic - Miladinovic, SP, pp. 45-46: 18.Bxe7 Qxe7 19.d6! cxd6 20.Nd5 to establish a dominant knight outpost).",
      "Using pawn breaks or pawn sacrifices to clear a central outpost for a friendly knight or bishop while locking in the opponent's minor pieces (e.g., Caruana - Hautot, SP, pp. 79-80: 19.d5! exd5 20.Nxb6! to dominate the light squares and get good knight vs. bad bishop; Milos - Mekhitarian, SP, pp. 70-71: 13.b5 Bb7 14.c5!! sacrificing a pawn to claim the c4-outpost attacking b6 and d6).",
      "Accepting an optically ugly hole or temporary self-blocked bishop to permanently hem in an enemy minor piece and seize long-term space (e.g., Marin - Rowson, SP, pp. 25-26: 21...c5!!)."
    ],
    "unsupported_parameters": {
      "outpost_evaluation_bonus_cp": "unknown",
      "color_complex_weakness_score": "unknown",
      "engine_horizon_depth": "unknown"
    }
  },
  "proposed_engineering_interpretation": {
    "comp4_mining_predicates": {
      "pre_move_board_predicates": [
        "PRESENCE_OF_CONTESTED_OUTPOST: At least one central or advanced flank square (ranks 4-6 for White, 3-5 for Black) cannot be easily attacked by enemy pawns, or is defended by a single 'prop' pawn (e.g., c6, d6, e6).",
        "ASYMMETRIC_MINOR_PIECES_OR_MISSING_BISHOP: One side lacks a bishop of a specific color (or has a fianchettoed/hemmed-in bishop), creating potential color-complex vulnerability.",
        "FLUID_OR_TENSE_PAWN_CHAIN: Presence of pawn tension or potential pawn levers (e.g., c4-c5, d4-d5, b4-b5, f4-f5) adjacent to a key square complex."
      ],
      "solution_move_predicates": [
        "SOLUTION_ESTABLISHES_OR_UNDERMINES_SQUARE: The best line involves (a) a pawn push/sacrifice that vacates or undermines a key square (e.g., d5-d6, c4-c5, b5-b4), (b) an anti-intuitive minor-piece exchange (e.g., trading a good knight for a bishop) to remove the sole guard of a square complex, or (c) a provocative retreat/waiting move that induces a weakening pawn push.",
        "NON_TRIVIAL_TACTICAL_JUSTIFICATION: The positional square-claim requires calculating concrete tactical refutations of opponent counter-strikes over multiple plies."
      ]
    },
    "workout_serving_tags": [
      "arena:squares",
      "motif:outpost_creation",
      "motif:color_complex_domination",
      "motif:undermining_pawn_prop",
      "motif:good_knight_vs_bad_bishop"
    ]
  }
}
```

### 2.2 Arena 2: Pieces (`COMP4-ARENA-2-PIECES`)

```json
{
  "arena_id": "COMP4-ARENA-2-PIECES",
  "arena_name": "Pieces",
  "component_target": "Comp_4_Workout_Mining",
  "source_citations": [
    "SP, pp. 91-142 (Chapter 2: Pieces, 3 introductory games + 26 exercises)"
  ],
  "source_derived": {
    "arena_definition": "Complex positions centered on long-term piece organization, coordination, activity, and quality—knowing 'where the pieces belong'—ranging from natural, harmonious piece mobilization to unconventional, ugly-looking maneuvers or sacrifices that elevate piece quality (SP, pp. 91-97).",
    "board_structure_characteristics": [
      "Sacrificing static material (such as a flank pawn) to deny an enemy piece an active square while stranding that enemy piece on the rim out of play (e.g., Carlsen - Naiditsch, SP, pp. 92-95: 19.g3! denies ...Nf4 and leaves Black's h5-knight stranded while White's rooks and bishop dominate the open files).",
      "Multi-move minor-piece regroupings across the back ranks to untangle cramped pieces, prepare a central break, or trade off a bad bishop (e.g., Pap - Buhmann, SP, pp. 95-96: 12...Ng4! heading to h6 and f5; Shaw - Atalik, SP, pp. 96-97: 18...Nh8! routing the e6-knight via g7 to h5; Anand - Carlsen, SP, pp. 139-141: 21...Ne8!! routing the obstructing g7-knight to f6 while keeping the d7-knight for defense).",
      "Recognizing when static piece advantages (bishop pair, superior minor pieces, or outpost control) justify forcing an endgame even with opposite-side castling and an apparent attacking setup (e.g., Sax - Quinteros, SP, pp. 110-111: 19.Qc4!!).",
      "Activating a dormant rook or bishop via unexpected geometry or pawn sacrifices (e.g., Kramnik - Van Wely, SP, pp. 119-123: 18.c5!! sacrificing a pawn to open the long a1-h8 diagonal for the b2-bishop and deflect the Black queen; Beliavsky - Salov, SP, p. 123: 24...c5! 25.Bxb7 Bc8!! to activate the terrible d7-bishop; Debashis - Shimanov, SP, pp. 130-131: 20.Ra2!! preparing Rab2).",
      "Exploiting undefended major pieces and X-rays along files/diagonals to execute a dream positional break (e.g., Short - Ganguly, SP, pp. 134-135: 19...f5!! exploiting X-rays against White's e1-rook and f3-queen)."
    ],
    "unsupported_parameters": {
      "piece_harmony_index": "unknown",
      "stranded_piece_penalty_cp": "unknown",
      "regrouping_tempo_limit": "unknown"
    }
  },
  "proposed_engineering_interpretation": {
    "comp4_mining_predicates": {
      "pre_move_board_predicates": [
        "SEVERE_PIECE_DISPARITY: At least one minor or major piece on either side has severely restricted mobility (e.g., trapped on the rim like Nh5/Na5, blocked by own pawns like a bad bishop on b2/d7/g7, or a rook on a1/h1 with no open file).",
        "LATENT_GEOMETRIC_ALIGNMENT: Optional presence of X-rays between rooks/queens across semi-open central files (e.g., e-file, f-file) or long diagonals."
      ],
      "solution_move_predicates": [
        "SOLUTION_REORGANIZES_OR_LIBERATES_PIECES: The principal variation features either (a) a multi-ply retreat/rerouting of a minor piece (often via the 1st/8th rank) to a new sector, (b) a pawn sacrifice that opens a blocked diagonal/file for the worst-placed piece while sidelining an enemy piece, or (c) a queen trade/tactical strike that converts superior piece coordination into a decisive endgame or attack."
      ]
    },
    "workout_serving_tags": [
      "arena:pieces",
      "motif:deep_piece_regrouping",
      "motif:stranding_enemy_piece",
      "motif:diagonal_liberation_sacrifice",
      "motif:endgame_transition"
    ]
  }
}
```

### 2.3 Arena 3: Prophylaxis (`COMP4-ARENA-3-PROPHYLAXIS`)

```json
{
  "arena_id": "COMP4-ARENA-3-PROPHYLAXIS",
  "arena_name": "Prophylaxis",
  "component_target": "Comp_4_Workout_Mining",
  "source_citations": [
    "SP, pp. 143-192 (Chapter 3: Prophylaxis, 4 introductory games + 23 exercises)"
  ],
  "source_derived": {
    "arena_definition": "Complex positions where success depends on anticipating the opponent's tactical and strategic possibilities—either stifling their active plans in advance, stepping out of latent pins/X-rays, or calculating deep enough to spot the tactical flaw in their intended counterplay (SP, pp. 144-147).",
    "board_structure_characteristics": [
      "Preventing an opponent's freeing pawn break or counter-attack by choosing the exact preparatory square or move order (e.g., Salgado Lopez - Strikovic, SP, pp. 147-149: 17.Ra3!! instead of 17.Ra1?, so 17...b5? fails tactically to 21.Rb3!; Gelfand - Sutovsky, SP, pp. 191-192: 26.a4!! before 26.Bxb6? to deny Black's ...Rb8 counterplay; I. Sokolov - Rogers, SP, pp. 157-159: 26.f4!! and 27.f5! to stop Black's ...Ne6 and c8-bishop activation).",
      "Recognizing when an opponent's seemingly natural plan has a deep tactical refutation at the end of a forced line (e.g., Ivanchuk - Vallejo Pons, SP, p. 146: 25.Bh3!! refuting Black's ...Rac8/...Nb6 plan; Debashis - Yu Yangyi, SP, p. 145: 20...c5! relying on the distant resource 29...Qxc7+!).",
      "Quiet king or rook moves that step out of dangerous pins, X-rays, or back-rank tactics before the opponent can exploit them (e.g., I. Sokolov - Short, SP, pp. 179-181: 26.Kg1!! stepping out of the d-file pin/X-ray; Khismatullin - Inarkiev, SP, pp. 162-164: 27.Kh1!! preparing f3-f4 without allowing ...Qxh4 with check; Aagaard - Stojanovski, SP, pp. 177-179: 12...Kf8!! running to g7 to render White's Bxf7+/Bh6+ idea harmless).",
      "Exchanging a piece that looks strong on the surface in order to preemptively kill the opponent's attacking or defensive counterplay (e.g., J. Polgar - Kaidanov, SP, pp. 181-182: 20.Bxe5!! giving up the bishop pair so Black cannot trade off White's d5-bishop via ...Nb6xd5; Lenic - Sutovsky, SP, pp. 184-185: 18...Bh6!! trading Black's fianchettoed bishop to leave White's dark-squared bishop permanently entombed)."
    ],
    "unsupported_parameters": {
      "prophylactic_urgency_score": "unknown",
      "counterplay_suppression_threshold": "unknown",
      "search_depth": "unknown"
    }
  },
  "proposed_engineering_interpretation": {
    "comp4_mining_predicates": {
      "pre_move_board_predicates": [
        "STRONG_OPPONENT_COUNTER_IDEA: In S_pre, the opponent possesses a high-value latent threat (an active pawn break like ...b5/...c5/...e5/...f5, a pin/X-ray along a file/diagonal against the king or queen, or a maneuver to trade off the player's best piece).",
        "FALSE_NATURAL_CANDIDATE_TRAP: At least one visually natural/routine candidate move for the active player (e.g., a standard rook retreat, immediate capture, or automatic attack) allows the opponent's counter-idea to equalize or turn the tables."
      ],
      "solution_move_predicates": [
        "SOLUTION_NEUTRALIZES_OPPONENT_IDEA: The winning move is a prophylactic adjustment (e.g., a quiet king/rook sidestep, an exact move-order refinement, a preventative pawn advance, or a preemptive exchange) that refutes or suppresses the opponent's primary counter-plan while preserving the player's strategic edge."
      ]
    },
    "workout_serving_tags": [
      "arena:prophylaxis",
      "motif:preventing_freeing_break",
      "motif:stepping_out_of_pin_xray",
      "motif:move_order_precision",
      "motif:preemptive_exchange"
    ]
  }
}
```

### 2.4 Arena 4: Dynamics (`COMP4-ARENA-4-DYNAMICS`)

```json
{
  "arena_id": "COMP4-ARENA-4-DYNAMICS",
  "arena_name": "Dynamics",
  "component_target": "Comp_4_Workout_Mining",
  "source_citations": [
    "SP, pp. 193-257 (Chapter 4: Dynamics, 4 introductory games + 28 exercises)"
  ],
  "source_derived": {
    "arena_definition": "Complex positions governed by dynamic factors—time, lead in development, initiative, momentum, and open lines against the king. Aagaard compares handling dynamics to driving Formula One: a player must maintain maximum speed and momentum ('use it or lose it', Steinitz's dictum) while knowing when to 'slow down for the bends'—transitioning from 'revolution' (violent confrontation) back to 'evolution' (quietly including remaining pieces or regrouping after the board changes) (SP, pp. 194, 196-197, 214-215, 247).",
    "board_structure_characteristics": [
      "Prioritizing dynamic momentum and open lines over static structural defects or material (e.g., Peralta - Graf, SP, pp. 209-210: White is structurally close to lost on the queenside/center, so he strikes immediately with 20.g5! and 21.Ra2! to double on the f-file; Wang Yue - Anand, SP, pp. 236-238: 15.Bc4!! sacrificing a piece to exploit Black's lag in development before White's center collapses).",
      "Using a lead in development or an opponent's 'hook' to force an immediate confrontation before the opponent can consolidate (e.g., Greet - Swan, SP, pp. 211-213: 12.e5!! opening the center before Black plays ...e5 and ...Bd6; Fluvia Poyatos - Strohhaeker, SP, pp. 210-211: 14...b4! attacking the a3-hook before White's kingside attack rolls; Krasenkow - Ftacnik, SP, pp. 239-241: 11...e5!! sacrificing the exchange to seize the initiative and dark squares).",
      "The Evolution-Revolution-Evolution cycle: pausing in the middle of a violent attack (or after an exchange sacrifice) to play a quiet move that brings the worst-placed piece into the attack or prepares a decisive breach (e.g., Rapport - Antipov, SP, pp. 193, 196-197: after sacrificing the exchange with 24.Rxe6!, playing the quiet 27.Rc1!! to bring the a1-rook against the d6-weakness and 28.h5!! to prepare Bg6; Jobava - Mamedyarov, SP, pp. 201-203: 10.Kf1!! and 18.Bh3!; Tomashevsky - Maletin, SP, pp. 213-216: after 15.g4! revolution, regrouping the c3-knight with 21.Ne4!)."
    ],
    "unsupported_parameters": {
      "development_lead_tempo_threshold": "unknown",
      "initiative_decay_rate": "unknown",
      "quiet_move_in_attack_eval_gap": "unknown"
    }
  },
  "proposed_engineering_interpretation": {
    "comp4_mining_predicates": {
      "pre_move_board_predicates": [
        "STATIC_VS_DYNAMIC_IMBALANCE: One side holds a transient dynamic advantage (lead in development, uncastled/exposed enemy king, piece concentration, or open files) often paired with a static disadvantage (pawn/exchange deficit, fractured pawns, or impending central collapse if passive).",
        "URGENCY_WINDOW: A passive or routine consolidating move allows the opponent to complete development or trade off attacking pieces, causing the evaluation to drop sharply ('use it or lose it')."
      ],
      "solution_move_predicates": [
        "SOLUTION_DRIVES_OR_MODULATES_MOMENTUM: The solution involves either (a) a 'Revolution' strike (a pawn break, piece/exchange sacrifice, or hook-challenge that opens lines immediately), or (b) an 'Evolution-in-Attack' move (a quiet, non-capturing, non-checking move like Rc1, Kf1, Bh3, Rb8, or h5 in a tactically charged position that brings the last inactive piece into the attack)."
      ]
    },
    "workout_serving_tags": [
      "arena:dynamics",
      "motif:evolution_revolution_cycle",
      "motif:quiet_move_in_attack",
      "motif:lead_in_development_strike",
      "motif:dynamic_over_static"
    ]
  }
}
```

### 2.5 Arena 5: Fighting the Tide (`COMP4-ARENA-5-FIGHTING-THE-TIDE`)

```json
{
  "arena_id": "COMP4-ARENA-5-FIGHTING-THE-TIDE",
  "arena_name": "Fighting the Tide",
  "component_target": "Comp_4_Workout_Mining",
  "source_citations": [
    "SP, pp. 259-301 (Chapter 5: Fighting the Tide, 4 introductory games + 18 exercises)"
  ],
  "source_derived": {
    "arena_definition": "Positions where a player faces an unfavorable trend—being down material, suffering under a static bind, or having lost opening momentum—and must make a critical defensive or counter-attacking decision: lashing out dynamically to complicate matters and activate dormant pieces rather than being slowly crushed ('rage, rage against the dying of the light'), or recognizing when momentum is gone and shifting to damage control (SP, pp. 259-267).",
    "board_structure_characteristics": [
      "Refusing passive submission when down a pawn or positionally squeezed, and instead using every dynamic resource to activate dormant pieces and create counterplay (e.g., Adams - Dominguez Perez, SP, pp. 259, 264-265: instead of trading off the passive bishop with 29...Bf4?, playing 29...Qc2! 30.Nc5 Rab8 31.Qa6 Be3! 32.Ncd3 Nf4! to launch all pieces into active counterplay; Thybo - Vignesh, SP, pp. 260-262: sacrificing a piece for pawns or swinging the queen with 17.Qb3!? rather than retreating passively with 17.Nh3).",
      "Breaking out of a positional bind or dark/light-square deadlock via a timely pawn, exchange, or piece sacrifice before the opponent consolidates their clamp (e.g., Topalov - Giri, SP, pp. 271-273: 24...e5!! freeing the entombed bishops; Zaragatski - Wantola, SP, pp. 275-276: 13...Bxf3! 14.Bxf3 cxd4! 15.Bxa8 Qxa8 sacrificing the exchange to dominate the dark squares; Caruana - So, SP, p. 297: 21...Rxd4! and 24...Rxg3+! sacrificing two exchanges for light-square counterplay; Di Berardino - Barbosa, SP, pp. 299-301: 14...c4!! and 15...Bf5!!).",
      "Distinguishing between constructive counterplay and self-destructive lashing out: preventing the opponent's space-gaining bind early (e.g., Adams - Conquest, SP, pp. 262-264: playing 8...a5! to preserve the ...c5 option rather than 8...Rc8? followed by a desperate 12...f6!? that creates fatal holes without achieving activity), and recognizing when an opening initiative has evaporated so one transitions to solid defense rather than playing as if still attacking (e.g., Kovalev - Shimanov, SP, pp. 266-267: playing 11.Be2 after losing momentum in the Panov rather than 11.Bb3?)."
    ],
    "unsupported_parameters": {
      "defensive_evaluation_floor_cp": "unknown",
      "desperation_sacrifice_threshold": "unknown",
      "search_depth": "unknown"
    }
  },
  "proposed_engineering_interpretation": {
    "comp4_mining_predicates": {
      "pre_move_board_predicates": [
        "ADVERSE_STATIC_TREND: The player to move is either down material (e.g., a pawn) or suffering under a severe static/spatial bind (cramped minor pieces, opponent rook on an open file, or impending positional suffocation).",
        "PASSIVE_CONTINUATION_LOSES: Routine, passive defensive moves (or compliant piece trades) lead to a steadily worsening, lifeless position."
      ],
      "solution_move_predicates": [
        "SOLUTION_DISRUPTS_THE_TIDE: The best continuation is a bold counter-punch—a freeing pawn break (e.g., ...e5, ...c4, ...f5), an exchange/piece sacrifice, or an active queen/piece invasion—that liquidates the opponent's bind, activates the defender's worst-placed pieces, or forces a dynamic equilibrium."
      ]
    },
    "workout_serving_tags": [
      "arena:fighting_the_tide",
      "motif:defensive_counter_sacrifice",
      "motif:breaking_the_bind",
      "motif:activating_entombed_pieces",
      "motif:practical_resistance"
    ]
  }
}
```

---

## 3. Unified Summary Matrix: Source vs. Engineering Mapping

| System Module | Aagaard Source Concept | Source Book & Location | Explicit Source Rule / Principle | Proposed Engineering Implementation (`Comp 3` / `Comp 4`) | Unsupported / `"unknown"` Parameters |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`Comp 3` Socratic Framing** | **Q1: Where are the weaknesses?** | **PP**, Ch. 1 (pp. 23–70) | Identify poorly defended/undefended squares, pawns, hooks, and king-shelter targets; provoke and fix weaknesses. | Symbolic $\Delta$ checks comparing $S_{\text{pre}}$, $S_{\text{user}}$, and $S_{\text{best}}$ for self-inflicted weaknesses, ignored hooks, or unfixed opponent targets + Socratic prompts. | Exact centipawn thresholds, attacker-count formulas, and accessibility weights (`"unknown"`). |
| **`Comp 3` Socratic Framing** | **Q2: Which is the worst-placed piece?** | **PP**, Ch. 2 (pp. 71–118) | Locate the least effective or obstructing piece; route it to its ideal square, create squares via pawn play, trade it off, or spot loose pieces. | Symbolic $\Delta$ checks for mobility/scope stagnation of the worst piece, "aesthetic" planless moves, bad trades, and loose pieces + Socratic prompts. | Numerical mobility floors, obstruction weights, and exchange values (`"unknown"`). |
| **`Comp 3` Socratic Framing** | **Q3: What is your opponent's idea?** | **PP**, Ch. 3 (pp. 119–152) | Ask the purpose of the last move, pass the turn mentally for short-term threats, anticipate long-term freeing plans, and combine prophylaxis with action. | Null-move opponent-plan projection in $S_{\text{pre}}$ vs. $S_{\text{user}}$ and $S_{\text{best}}$ + intermediate-move refutation checks + Socratic prompts. | Prophylactic search horizon in plies and threat-severity cutoffs (`"unknown"`). |
| **`Comp 4` Workout Mining** | **Arena 1: Squares** | **SP**, Ch. 1 (pp. 33–90) | Fight for specific squares, outposts, and color complexes via pawn levers, provocative retreats, and anti-dogmatic exchanges. | Tag complex positions where the principal variation sacrifices material or trades a good piece to claim/undermine a square complex. | Outpost bonus centipawns and color-complex scoring formulas (`"unknown"`). |
| **`Comp 4` Workout Mining** | **Arena 2: Pieces** | **SP**, Ch. 2 (pp. 91–142) | Long-term piece organization, back-rank regroupings, stranding enemy pieces, diagonal-clearing sacrifices, and favorable endgame transitions. | Tag positions with severe piece-activity disparity where the solution executes a multi-ply rerouting, stranding sacrifice, or X-ray break. | Piece harmony indices and regrouping tempo limits (`"unknown"`). |
| **`Comp 4` Workout Mining** | **Arena 3: Prophylaxis** | **SP**, Ch. 3 (pp. 143–192) | Deep tactical and strategic prophylaxis: preventing opponent counterplay, sidestepping pins/X-rays, and refuting flawed opponent plans. | Tag positions where a natural candidate move fails to an opponent counter-plan, and the solution is a precise preventative/preparatory move. | Counterplay suppression scores and eval-swing thresholds (`"unknown"`). |
| **`Comp 4` Workout Mining** | **Arena 4: Dynamics** | **SP**, Ch. 4 (pp. 193–257) | Managing momentum ("Formula One"): striking before a lead in development vanishes ("Revolution") and playing quiet piece-inclusion moves mid-attack ("Evolution"). | Tag positions with static-vs-dynamic imbalance where the solution is either an immediate line-opening sacrifice or a quiet evolution move in an attack. | Development-lead tempo counts and initiative decay rates (`"unknown"`). |
| **`Comp 4` Workout Mining** | **Arena 5: Fighting the Tide** | **SP**, Ch. 5 (pp. 259–301) | Resisting an adverse static trend or bind by launching active counterplay, freeing sacrifices, or pragmatic transition to defense. | Tag positions where the active player is statically worse/cramped and passive moves lose, while the solution is a disruptive counter-sacrifice or break. | Defensive evaluation floors and desperation sacrifice cutoffs (`"unknown"`). |