# Practical Calculation Discipline in Bobby Fischer's *My 60 Memorable Games*

## Methodological & Epistemic Boundaries

1. **Zero Prose Copying:** All game contexts, positional assessments, and tactical explanations below are synthesized in original analytical language from the move trees and evaluations in the 1969 source text. Standard algebraic notation (with source descriptive notation in parentheses) is used to represent variations.
2. **Strict Separation of Source vs. Engineering Interpretation:**
   - **Source-Derived Specifications (`source_derived_spec`):** Contains only patterns, move trees, ply depths, and qualitative decision criteria explicitly evidenced in the provided PDF. Quantitative engine metrics, centipawn thresholds, and neural policy probabilities do not exist in the 1969 text and are explicitly marked `"unknown"`.
   - **Proposed Engineering Interpretations (`proposed_engineering_interpretation`):** Formalizes how the qualitative filters observed in Fischer's annotations can be mapped onto a Stockfish 17+ / Maia-3 rollout architecture. All uncalibrated numerical cutoffs are left as symbolic parameters (`"unknown / requires empirical calibration"`).

---

## Part 1: Clarity & Forcing Conversion Filter (`Comp 4`)

### 1.1 Source-Derived Evidence Across the Corpus

Fischer's annotations repeatedly exhibit a practical calculation filter when holding a strategic or material advantage: rather than entering high-complexity tactical continuations where the opponent retains dynamic resources, checks, or unclear counterplay, he selects forcing sequences (checks, captures, or queen/piece liquidations) that strip the opponent of active options and transition into a structurally decisive middlegame bind or simplified endgame. Conversely, in his self-criticisms, he flags moments where he failed to apply this filter over the board.

| Game & Page | Position / Move | Rejected High-Complexity / Counterplay Line | Selected (or Retrospectively Mandated) Forcing Conversion Line | Source-Supported Rationale (Paraphrased) |
| :--- | :--- | :--- | :--- | :--- |
| **Game 8:** Fischer–Keres, Zurich 1959 (pp. 53–54) | Move 34 (after `33... Qxb5`) | `34. Qxf5? Re1+` (wins for Black) or `34. Bxf5?? Rh6` (wins for Black); or `34. Rc7 Qe8` allowing `35. Bxf5? Re1+ 36. Kh2 Qe5+` | `34. Qh4! Qc6 35. Qxc6+ Rxc6` (`34 Q-R4! Q-B3 35 QxQ+ RxQ`) | Forces a queen trade into an endgame where Black's fragmented pawn structure can be attacked systematically without tactical counter-tricks. |
| **Game 15:** Smyslov–Fischer, Candidates' 1959 (p. 101) | Move 44–45 (after `44. f7`) | `44... Bxd3 45. f8=Q e1=Q` or `44... Rc3 45. f8=Q e1=Q` (dual-queen tactical board) | `44... Rc3 45. f8=Q Bxf8 46. Re4 Bf5 47. Rxe2 Bxd3 48. cxd3 Rxd3+` (`44... R-B6 45 P-B8=Q BxQ`) | Although allowing mutual pawn promotion won faster in terms of move count, Fischer liquidated the promoted queen immediately to eliminate all tactical complications and enter a trivial rook endgame. |
| **Game 19:** Gudmundsson–Fischer, Reykjavik 1960 (p. 128) | Move 19 (after `19. exf4`) | `19... Rfe8 20. Ne4! Qe1+ 21. Kh2 gxf4 22. Ng3` (or `21... Bd4 22. Be3!`) | `19... Bxc3! 20. bxc3 Rae8 21. Bd3 Re1+ 22. Kh2 Qg1+ 23. Kg3 Rfe8` (`19... BxN!`) | Eliminating the knight on `c3` immediately removes White's active defensive coordination and forces a linear sequence of checks. |
| **Game 23:** Fischer–Tal, Leipzig 1960 (p. 144) | Move 14 (after `13... O-O-O`) | `14. Bg5? Nxe5! 15. Nxe5 Bxb5 16. Nxf7 Bxf1!` (murky, double-edged tactical melee) | `14. Bxc6! Bxc6 15. Qxa7 d4 16. Qa6+ Bb7 17. Nxd4 Rxg2+ 18. Kxg2 Bh3+ 19. Kxh3 Qxa6 20. Bg5` (`14 BxN!`) | In post-mortem self-criticism, Fischer notes that trading on `c6` first forces a deterministic simplification sequence that neutralizes Black's counterplay and consolidates a winning advantage. |
| **Game 26:** Fischer–Reshevsky, Match 1961 (p. 161) | Move 21 (after `20... dxc4`) | `21. Nxd4? Kh8 22. Bf4 Qg6 23. Qd2 Bxh3!` (gives Black breathing room and counterplay) | `21. Bd4! Bxd4 22. Rxg7+ Bg7 23. Rag1 Qh6+ 24. Kb1 Be6 25. Rxg7+ Qxg7 26. Rxg7+ Kxg7 27. Qg3+ Kh8 28. Qe5+ Kg8 29. Qg5+ Kh8 30. Qf6+ Kg8 31. Ne2` (`21 B-Q4!`) | Retrospectively identified by Fischer as the mandatory modern conversion: forcing a cascade of exchanges on `g7` leaves Black's king and pawns in a hopeless bind with zero counterplay. |
| **Game 32:** Fischer–Tal, Bled 1961 (p. 196) | Move 23 (after `22... e5`) | `23. Qxe5+? Qxe5 24. fxe5 Rxg3` (allows Black endgame drawing chances) | `23. fxe5! Rxf6 24. exf6 Qc5 25. Bxh7 Qg5 26. Bxg8 Qxg3 27. Rhf1 Qxh2 28. Bxf7+ Kd8` (`23 PxP!`) | Rejects a premature queen trade that activates Black's rook, choosing instead a forcing capture chain that liquidates Black's kingside and transitions into a technically won endgame. |
| **Game 35:** Fischer–Bolbochan, Stockholm 1962 (p. 212) | Move 25 (after `24... Qa7`) | `25. Nf6+!? Bxf6 26. gxf6 g6 27. Qg5 Kh8` (sacrificial attack without a guaranteed forced mate) | `25. Nxe7+ Qxe7 26. Rxa6 Rfe8 27. a4!` (or game continuation `25. Rcc3 g6! 26. Qg4`) | Rejects the speculative knight sacrifice on `f6` because it lacks a crystal-clear forced win; identifies `25. Nxe7+` as the objectively cleanest endgame conversion. |
| **Game 38:** Fischer–Keres, Curacao 1962 (pp. 234–235) | Move 21 & Move 23 | `23. Nh6+ Kg7 24. Rxd5 Rxd5 25. Nxf7 Qxf6!` (speculative tactical combination that allows defensive counter-resources) | `21. Rad1! g6 22. Ng4 Nc4 23. Bh6 Be6 24. Bb3!` (`21 QR-Q1!` and `23 B-R6`) | Rejects a violent, uncertain sacrifice on `f7` because Black is already positionally paralyzed; chooses quiet, forcing positional constriction that converts spatial dominance into material at move 27 (`27. Qxc4!`). |

---

### 1.2 Structured `PedagogicalRuleSpec` JSON (`Comp 4`)

```json
{
  "rule_id": "FISCHER_COMP4_CLARITY_FORCING_CONVERSION",
  "component_tag": "Comp 4",
  "rule_name": "Clarity and Forcing Liquidation Filter",
  "source_derived_spec": {
    "source_work": "My 60 Memorable Games (Bobby Fischer, 1969)",
    "evidence_citations": [
      {
        "game_number": 8,
        "players": "Fischer vs. Keres (Zurich 1959)",
        "page_numbers": [53, 54],
        "ply_anchor": "Move 34 (White)",
        "chosen_line": "34. Qh4! Qc6 35. Qxc6+ Rxc6",
        "rejected_lines": [
          "34. Qxf5? Re1+",
          "34. Bxf5?? Rh6",
          "34. Rc7 Qe8 35. Bxf5? Re1+ 36. Kh2 Qe5+"
        ],
        "stated_principle_paraphrased": "Force an endgame transition when the opponent's structural pawn weaknesses are permanent and middlegame queens only provide tactical camouflages and perpetual-check resources."
      },
      {
        "game_number": 15,
        "players": "Smyslov vs. Fischer (Candidates' 1959)",
        "page_numbers": [101],
        "ply_anchor": "Move 44-45 (Black)",
        "chosen_line": "44... Rc3 45. f8=Q Bxf8 46. Re4 Bf5 47. Rxe2 Bxd3 48. cxd3 Rxd3+",
        "rejected_lines": [
          "44... Bxd3 45. f8=Q e1=Q 46. Rxd3 Qb1+ 47. Ka4 Rxa2",
          "44... Rc3 45. f8=Q e1=Q"
        ],
        "stated_principle_paraphrased": "Sacrifice speed of victory (move count) to eliminate multi-queen tactical complications when a forced capture sequence yields a trivially winning rook ending."
      },
      {
        "game_number": 19,
        "players": "Gudmundsson vs. Fischer (Reykjavik 1960)",
        "page_numbers": [128],
        "ply_anchor": "Move 19 (Black)",
        "chosen_line": "19... Bxc3! 20. bxc3 Rae8 21. Bd3 Re1+ 22. Kh2 Qg1+ 23. Kg3 Rfe8",
        "rejected_lines": [
          "19... Rfe8 20. Ne4! Qe1+ 21. Kh2 gxf4 22. Ng3"
        ],
        "stated_principle_paraphrased": "Eliminate key defensive minor pieces via immediate capture before initiating heavy-piece checks so the defender's legal replies are strictly minimized."
      },
      {
        "game_number": 26,
        "players": "Fischer vs. Reshevsky (2nd Match Game 1961)",
        "page_numbers": [161],
        "ply_anchor": "Move 21 (White)",
        "chosen_line": "21. Bd4! Bxd4 22. Rxg7+ Bg7 23. Rag1 Qh6+ 24. Kb1 Be6 25. Rxg7+ Qxg7 26. Rxg7+ Kxg7 27. Qg3+ Kh8 28. Qe5+",
        "rejected_lines": [
          "21. Nxd4? Kh8 22. Bf4 Qg6 23. Qd2 Bxh3!"
        ],
        "stated_principle_paraphrased": "In an attack with a material deficit, prefer a deep forcing liquidation that strips away the opponent's defensive bishop and rooks to establish an inescapable bind."
      },
      {
        "game_number": 32,
        "players": "Fischer vs. Tal (Bled 1961)",
        "page_numbers": [196],
        "ply_anchor": "Move 23 (White)",
        "chosen_line": "23. fxe5! Rxf6 24. exf6 Qc5 25. Bxh7 Qg5 26. Bxg8 Qxg3 27. Rhf1 Qxh2 28. Bxf7+ Kd8",
        "rejected_lines": [
          "23. Qxe5+? Qxe5 24. fxe5 Rxg3"
        ],
        "stated_principle_paraphrased": "Avoid Routine simplifications that activate the opponent's remaining pieces; select the capture order that liquidates into an endgame with an insurmountable material/structural edge."
      },
      {
        "game_number": 38,
        "players": "Fischer vs. Keres (Curacao 1962)",
        "page_numbers": [234, 235],
        "ply_anchor": "Move 21 & Move 23 (White)",
        "chosen_line": "21. Rad1! g6 22. Ng4 Nc4 23. Bh6 Be6 24. Bb3!",
        "rejected_lines": [
          "23. Nh6+ Kg7 24. Rxd5 Rxd5 25. Nxf7 Qxf6!"
        ],
        "stated_principle_paraphrased": "Reject speculative sacrifices against a cramped opponent when patient, forcing piece centralization and pin-building guarantee a risk-free material harvest."
      }
    ],
    "qualitative_trigger_conditions": [
      "Player holds a clear positional bind, structural superiority, or material advantage.",
      "At least two candidate continuations exist: Candidate A (tactically complex, sacrificial, or allowing opponent counter-threats) and Candidate B (forcing captures/checks or positional clamping that eliminates opponent counterplay)."
    ],
    "qualitative_action_directive": "Reject Candidate A unless a forced mate or decisive material gain is calculated to the end without opponent counter-resources; commit to Candidate B to liquidate counterplay into a deterministic endgame or bind.",
    "quantitative_engine_thresholds_in_source": "unknown",
    "rollout_algorithm_in_source": "unknown"
  },
  "proposed_engineering_interpretation": {
    "status": "PROPOSED_INTERPRETATION_NOT_IN_SOURCE",
    "target_environment": "Stockfish 17+ (MultiPV + WDL/Centipawn evaluation) coupled with Maia-3 (human policy prior & rollout tree)",
    "formal_mining_filter_specification": {
      "input_state": "Board position s at ply t where side-to-move holds an advantage.",
      "candidate_generation": "Run Stockfish 17+ MultiPV = k to identify top candidate moves {m_1, m_2, ..., m_k}.",
      "equivalence_condition": "Two candidates m_murky and m_clear both maintain a winning evaluation in Stockfish 17+, i.e., WDL_win(s, m_murky) >= theta_win and WDL_win(s, m_clear) >= theta_win, where |Eval(s, m_murky) - Eval(s, m_clear)| <= delta_eval.",
      "complexity_and_counterplay_metrics": {
        "opponent_counterplay_entropy": "H_opp(m) = Shannon entropy of Stockfish Q-values or Maia-3 policy distribution across opponent responses along the principal variation of m.",
        "sharpness_fragility_score": "Fragility(m) = proportion of child/grandchild nodes in a depth-d rollout under Maia-3 policy where a non-top-1 human move drops WDL_win by more than delta_blunder.",
        "material_simplification_delta": "Delta_Mat(m) = total piece value on board at ply t minus total piece value at ply t + 2n along the forced PV of m."
      },
      "selection_predicate": "Flag position s as a Comp-4 Clarity Conversion instance if Fragility(m_murky) >> Fragility(m_clear), Delta_Mat(m_clear) > Delta_Mat(m_murky) (or legal opponent forcing replies count C_opp(m_clear) == 0), and human Maia-3 policy P_Maia(m_murky | s) >= tau_temptation.",
      "uncalibrated_parameters": {
        "theta_win": "unknown (requires empirical calibration)",
        "delta_eval": "unknown (requires empirical calibration)",
        "delta_blunder": "unknown (requires empirical calibration)",
        "tau_temptation": "unknown (requires empirical calibration)"
      }
    }
  }
}
```

---

## Part 2: Prophylactic Counterplay Refutation & Zwischenzugs (`Comp 2` & `Comp 3`)

### 2.1 Source-Derived Evidence Across the Corpus

Throughout *My 60 Memorable Games*, Fischer's annotations display a signature micro-calculation habit: before executing a natural capture or committing to a candidate move, he inserts a short **2-to-4 ply parenthetical refutation** (`(not ...)` or `(if ...)`) that tests:
1. **Prophylactic Counterplay Refutation (`Comp 2`):** Whether a tempting candidate move or capture fails to an immediate opponent counter-punch (pin, fork, back-rank check, or intermediate threat) within 2–4 plies.
2. **Capture-Chain Zwischenzugs (`Comp 3`):** Whether either side can disrupt an apparent "automatic" capture/recapture chain by inserting an intermediate check, threat, or desperado capture (`zwischenzug`) before completing the recapture.

| Game & Page | Ply / Context | 2–4 Ply Parenthetical Refutation / Zwischenzug Sequence | Tactical Mechanism Identified in Source | Component Classification |
| :--- | :--- | :--- | :--- | :--- |
| **Game 1:** Fischer–Sherwin, NJ Open 1957 (p. 11 & p. 13) | Move 9 note & Move 21 | Move 9: `(if 10... b4; 11. e5! bxc3?; 12. exf6 cxb2; 13. Bxb2! wins a piece)`<br>Move 21: `21. hxg6` played instead of `(21. Bxa8? Nxf4; 22. Kxf4 Bb7+; 23. f3 Qxa8)` | Move 9: Counter-attacking capture chain refutes pawn push.<br>Move 21: 4-ply refutation shows capturing the rook loses the initiative and material to an intermediate knight capture and bishop check. | `Comp 2` & `Comp 3` |
| **Game 2:** Fischer–Larsen, Portoroz 1958 (p. 18) | Move 21 note | `(not 21... a4?; 22. gxf6 axb3; 23. fxg7! bxa2+; 24. Qxa2! e5; 25. Qh2 wins)` (`21... P-R5?; 22 PxN PxB; 23 PxB! PxBP+; 24 QxP!`) | 4-ply desperado/intermediate pawn-capture race (`gxf6`, `axb3`, `fxg7!`, `bxa2+`, `Qxa2!`) refuting Black's queenside counter-attack. | `Comp 3` |
| **Game 4:** Pilnik–Fischer, Mar del Plata 1959 (p. 32) | Move 27 | `27. Qxb6` played; `(not 27. Nxd8?? Qxf2; 28. Rxf2 a2; 29. Rff1 Bd4; 30. Rcc1 Rxd8 wins)` | 4-ply parenthetical refutation of a greedy rook capture due to an intermediate queen trade and unstoppable passed pawn threat. | `Comp 2` & `Comp 3` |
| **Game 6:** Fischer–Shocron, Mar del Plata 1959 (p. 45) | Move 39–40 | `39. Rxe3! Qc8!` `(having seen 39... fxe3? 40. Qxe6+ Kf8 41. Qxe5)` followed by `40. Bd7! Resigns` `(on 40... Qxd7; 41. Rxg6+ wins the Queen)` | Double-zwischenzug: Black rejects `39... fxe3?` to play the counter-pin `39... Qc8!`, which Fischer refutes one ply deeper with the deflection/discovered-attack zwischenzug `40. Bd7!`. | `Comp 2` & `Comp 3` |
| **Game 8:** Fischer–Keres, Zurich 1959 (p. 52–53) | Move 22–25 & Move 31 | Move 23: `22. Bxc1 dxc4 23. Nh6+! gxh6 24. Qg4+ Kh8 25. Qxd4` `(instead of routine 23. Qxd4 Nc5=)`<br>Move 31: `31. Rc1!` `(not 31. Rxe1? Bxe1 32. Qxf4? Bg3! wins)` | Move 23: 3-ply intermediate check (`Nh6+!`) inserted inside a recapture sequence to wreck Black's kingside.<br>Move 31: 3-ply parenthetical refutation of a capture chain due to a bishop trap (`Bg3!`). | `Comp 3` & `Comp 2` |
| **Game 12:** Gligorich–Fischer, Candidates' 1959 (p. 79) | Move 21 & Move 24 | Move 21: `21... Bd7!` `(not 21... Nxg4? 22. Rxg4! Rxg4 23. Rd8+ Rg8 24. Qg7 mate)`<br>Move 24: `24. Rxg8+ Kxg8!` `(instead of 24... Rxg8?) 25. Rxd7 Qe5` `(if 26. Rxa7? Rxa7 27. Qxa7 Qf4+ wins a piece)` | Move 21: 4-ply mating refutation of a greedy capture.<br>Move 24: Recapture selection (`Kxg8!`) combined with a 3-ply parenthetical fork refutation (`Qf4+`) if White grabs the a-pawn. | `Comp 2` & `Comp 3` |
| **Game 16:** Fischer–Petrosian, Candidates' 1959 (p. 108) | Move 25 note & Move 26 | Move 25 note: `27. c4! Nc7 (if 27... dxc3 e.p.?; 28. R1xf3! Rxf3; 29. Qg6+)`<br>Move 26: `26. Qe2! a5 (not 26... Rhf8?; 27. c4! Nc3 28. R1xf3 wins)` | 3-ply parenthetical refutations inside capture chains exploiting pins and intermediate checks (`Qg6+`). | `Comp 2` & `Comp 3` |
| **Game 25:** Lombardy–Fischer, USA Champ. 1960–61 (p. 155–156) | Move 15–17 | `14... Ng4! 15. Nxg4 Qxc1+ 16. Bxc1 Bxb5 17. Nd5 Bh4+! 18. g3 Bxg3 19. Rxc1 Bd8` | Intermediate check (`17... Bh4+!`, "the scorpion's sting at the tail-end of the combination") inserted before retreating the attacked bishop on `b5`, winning a vital tempo and pawn. | `Comp 3` |
| **Game 30:** Gligorich–Fischer, Bled 1961 (p. 186–187) | Move 21–24 | Move 21: `21... Bd4+!` `(not 21... Bxb2? 22. Nxb2 Bxa1 23. Nb6 [23... Bd4+? 24. Qxd4])`<br>Move 22–24: `22. Kg2 Nxh3! 23. Nxd4! Nxf2 24. Nb6! Qc7!` | Move 21: 3-ply parenthetical refutation of immediate capture on `b2`, mandating the intermediate check `21... Bd4+!`.<br>Move 24: Intermediate mate threat (`24... Qc7!`) inside a multi-piece capture chain. | `Comp 2` & `Comp 3` |
| **Game 46:** Fischer–Benko, USA Champ. 1963–64 (p. 286–287) | Move 18–21 | `18. Bxd4 cxd4 19. Rf6! Kg8 20. e5 h6 21. Ne2!` `(not 19. e5 f5!)` and `(not 21. Rxd6? Qxe5!)` | Move 19: Classic zwischenzug (`19. Rf6!`) inserted after `18. Bxd4 cxd4` to block Black's counter-punch `19... f5!`.<br>Move 21: 2-ply parenthetical refutation (`21. Rxd6? Qxe5!`) preventing a premature capture. | `Comp 2` & `Comp 3` |
| **Game 50:** Fischer–Celle, Exhibition 1964 (p. 306–307) | Move 22–24 | `22. Rxd7+! Qxd7 23. f6+! Nxf6` `(not 23... Ke8? 24. Re1+ Qe6 25. Qxc8#; or 23... Kxf6 24. Qxd7)` `24. Re1+` | Intermediate pawn check (`23. f6+!`) inserted inside a queen-recapture sequence, deflecting the knight/king and turning a routine endgame liquidation into an immediate rout. | `Comp 3` |
| **Game 54:** Fischer–Najdorf, Santa Monica 1966 (p. 334) | Move 38 note | `38. Rc8! Rxc8 39. Nb6+ Kc5 40. Rc1+! Kxb6 41. Rxc8!` `(instead of 40. dxc8=Q+? Rxc8 41. Nxc8 a3)` | 3-ply intermediate check (`40. Rc1+!`) inserted inside a promotion/capture chain to win the rook with tempo and prevent Black's passed pawn counterplay. | `Comp 3` |

---

### 2.2 Structured `PedagogicalRuleSpec` JSON (`Comp 2` & `Comp 3`)

```json
[
  {
    "rule_id": "FISCHER_COMP2_PROPHYLACTIC_COUNTERPLAY_REFUTATION",
    "component_tag": "Comp 2",
    "rule_name": "Short-Horizon (2-4 Ply) Prophylactic Counterplay Refutation Gate",
    "source_derived_spec": {
      "source_work": "My 60 Memorable Games (Bobby Fischer, 1969)",
      "ply_depth_range": "2 to 4 plies (parenthetical 'not ...' or 'if ...' branches)",
      "evidence_citations": [
        {
          "game_number": 1,
          "players": "Fischer vs. Sherwin (New Jersey Open 1957)",
          "page_numbers": [13],
          "ply_anchor": "Move 21 (White)",
          "candidate_tested_and_rejected": "21. Bxa8? Nxf4 22. Kxf4 Bb7+ 23. f3 Qxa8",
          "committed_move": "21. hxg6",
          "refutation_motif": "Opponent intermediate capture with check/tempo regains material and seizes the initiative."
        },
        {
          "game_number": 4,
          "players": "Pilnik vs. Fischer (Mar del Plata 1959)",
          "page_numbers": [32],
          "ply_anchor": "Move 27 (White)",
          "candidate_tested_and_rejected": "27. Nxd8?? Qxf2 28. Rxf2 a2 29. Rff1 Bd4 30. Rcc1 Rxd8",
          "committed_move": "27. Qxb6",
          "refutation_motif": "Greedy rook capture fails to intermediate queen exchange and unstoppable passed pawn push."
        },
        {
          "game_number": 8,
          "players": "Fischer vs. Keres (Zurich 1959)",
          "page_numbers": [53],
          "ply_anchor": "Move 31 (White)",
          "candidate_tested_and_rejected": "31. Rxe1? Bxe1 32. Qxf4? Bg3!",
          "committed_move": "31. Rc1!",
          "refutation_motif": "3-ply trap where exchanging rooks to win a pawn allows a lethal bishop skewer/trap."
        },
        {
          "game_number": 30,
          "players": "Gligorich vs. Fischer (Bled 1961)",
          "page_numbers": [186],
          "ply_anchor": "Move 21 (Black)",
          "candidate_tested_and_rejected": "21... Bxb2? 22. Nxb2 Bxa1 23. Nb6 (if 23... Bd4+? 24. Qxd4)",
          "committed_move": "21... Bd4+!",
          "refutation_motif": "Direct capture of the b2-pawn and a1-rook fails to a 3-ply knight blockade/fork on b6 that traps the bishop."
        },
        {
          "game_number": 46,
          "players": "Fischer vs. Benko (USA Championship 1963-64)",
          "page_numbers": [287],
          "ply_anchor": "Move 21 (White)",
          "candidate_tested_and_rejected": "21. Rxd6? Qxe5!",
          "committed_move": "21. Ne2!",
          "refutation_motif": "2-ply parenthetical refutation showing that cashing in on d6 immediately allows the opponent's queen to capture a key central attacking pawn with tempo."
        }
      ],
      "qualitative_trigger_conditions": [
        "A candidate move m_cand (often a material grab, natural recapture, or thematic pawn push) is under consideration.",
        "The opponent possesses latent tactical resources (undefended pieces, aligned king/queen, passed pawn, or active counter-break)."
      ],
      "qualitative_action_directive": "Before committing to m_cand, execute a 2-to-4 ply adversarial check for forcing opponent counter-punches (checks, desperado captures, pins, or tempo-gaining threats). If a refutation exists, veto m_cand and select a prophylactic or preparatory move.",
      "quantitative_engine_thresholds_in_source": "unknown"
    },
    "proposed_engineering_interpretation": {
      "status": "PROPOSED_INTERPRETATION_NOT_IN_SOURCE",
      "target_environment": "Stockfish 17+ / Maia-3 Hybrid Verification Gate",
      "formal_mining_filter_specification": {
        "tempting_blunder_identification": "Identify a human-tempting move m_tempt where P_Maia(m_tempt | s) >= tau_human, but Stockfish 17+ evaluation drops sharply: Eval(s, m_tempt) - Eval(s, m_best) <= -delta_refute.",
        "short_horizon_refutation_constraint": "Verify that the evaluation drop is fully realized within 2 to 4 plies along Stockfish's principal variation via a forcing tactical motif (check, capture, pin, or trapping move) where the opponent's refutation move r_1 has a large gap over the second-best reply: Eval_opp(r_1) - Eval_opp(r_2) >= delta_unique.",
        "uncalibrated_parameters": {
          "tau_human": "unknown (requires empirical calibration)",
          "delta_refute": "unknown (requires empirical calibration)",
          "delta_unique": "unknown (requires empirical calibration)"
        }
      }
    }
  },
  {
    "rule_id": "FISCHER_COMP3_CAPTURE_CHAIN_ZWISCHENZUG",
    "component_tag": "Comp 3",
    "rule_name": "Intermediate Move (Zwischenzug) Insertion Inside Capture Chains",
    "source_derived_spec": {
      "source_work": "My 60 Memorable Games (Bobby Fischer, 1969)",
      "ply_depth_range": "2 to 4 plies inside capture/exchange sequences",
      "evidence_citations": [
        {
          "game_number": 6,
          "players": "Fischer vs. Shocron (Mar del Plata 1959)",
          "page_numbers": [45],
          "ply_anchor": "Move 39-40 (White)",
          "routine_recapture_rejected": "After 39. Rxe3! Qc8! (opponent counter-attack on Queen), retreating the Queen passively.",
          "zwischenzug_line": "40. Bd7! Qxd7 41. Rxg6+",
          "tactical_effect": "Counters an opponent's intermediate Queen attack with a higher-priority deflection/pin zwischenzug that wins the Queen."
        },
        {
          "game_number": 8,
          "players": "Fischer vs. Keres (Zurich 1959)",
          "page_numbers": [52, 53],
          "ply_anchor": "Move 23 (White)",
          "routine_recapture_rejected": "23. Qxd4 Nc5=",
          "zwischenzug_line": "23. Nh6+! gxh6 24. Qg4+ Kh8 25. Qxd4",
          "tactical_effect": "Inserts an intermediate check before recapturing the piece on d4, permanently shattering the opponent's kingside pawn shield."
        },
        {
          "game_number": 25,
          "players": "Lombardy vs. Fischer (USA Championship 1960-61)",
          "page_numbers": [155, 156],
          "ply_anchor": "Move 17 (Black)",
          "routine_recapture_rejected": "Retreating the attacked bishop on b5 immediately after 15. Nxg4 Qxc1+ 16. Bxc1 Bxb5 17. Nd5.",
          "zwischenzug_line": "17... Bh4+! 18. g3 Bxg3 19. Rxc1 Bd8",
          "tactical_effect": "Tail-end intermediate check wins an extra kingside pawn and weakens White's structure before the bishop retreats."
        },
        {
          "game_number": 30,
          "players": "Gligorich vs. Fischer (Bled 1961)",
          "page_numbers": [186, 187],
          "ply_anchor": "Move 21-24 (Black)",
          "routine_recapture_rejected": "21... Bxb2? (instead of 21... Bd4+!) and at Move 24 capturing the knight on b6 instead of 24... Qc7!.",
          "zwischenzug_line": "21... Bd4+! 22. Kg2 Nxh3! 23. Nxd4! Nxf2 24. Nb6! Qc7! 25. Rxf2 Qxb6",
          "tactical_effect": "Inserts an intermediate check (21... Bd4+!) to displace the King onto a tactical square, followed by an intermediate mate threat (24... Qc7!) to preserve the won exchange."
        },
        {
          "game_number": 46,
          "players": "Fischer vs. Benko (USA Championship 1963-64)",
          "page_numbers": [286, 287],
          "ply_anchor": "Move 19 (White)",
          "routine_recapture_rejected": "18. Bxd4 cxd4 19. e5 f5!",
          "zwischenzug_line": "18. Bxd4 cxd4 19. Rf6! Kg8 20. e5",
          "tactical_effect": "Inserts a rook-interference zwischenzug inside the sequence to physically block the f-pawn before pushing e5."
        },
        {
          "game_number": 50,
          "players": "Fischer vs. Celle (California Exhibition 1964)",
          "page_numbers": [306, 307],
          "ply_anchor": "Move 23 (White)",
          "routine_recapture_rejected": "22. Rxd7+! Qxd7 23. Re1+ Ne5 24. Rxe5+ Kf6 25. Qxd7 Kxe5 26. Qxg7+",
          "zwischenzug_line": "22. Rxd7+! Qxd7 23. f6+! Nxf6 24. Re1+ Ne4 25. Rxe4+ Kf6 26. Qxd7",
          "tactical_effect": "Inserts an intermediate pawn check (23. f6+!) before recapturing the Queen on d7, congesting Black's pieces on f6/e4 and winning a whole rook instead of a mere endgame edge."
        },
        {
          "game_number": 54,
          "players": "Fischer vs. Najdorf (Santa Monica 1966)",
          "page_numbers": [334],
          "ply_anchor": "Move 40 (White, post-mortem note)",
          "routine_recapture_rejected": "38. Rc8! Rxc8 39. Nb6+ Kc5 40. dxc8=Q+? Rxc8 41. Nxc8 a3",
          "zwischenzug_line": "38. Rc8! Rxc8 39. Nb6+ Kc5 40. Rc1+! Kxb6 41. Rxc8!",
          "tactical_effect": "Replaces an automatic recapture/promotion on c8 with an intermediate rook check that deflects the King and captures on c8 with a rook rather than a knight."
        }
      ],
      "qualitative_trigger_conditions": [
        "A capture or exchange sequence is initiated at ply t (e.g., Piece A captures Piece B on square X).",
        "An automatic recapture on square X (or routine continuation of the trade) is the default human expectation."
      ],
      "qualitative_action_directive": "Scan for 1-to-2 ply intermediate forcing moves (checks, mate threats, deflection sacrifices, or blocking interpositions) before executing the expected recapture. Commit to the zwischenzug if it degrades the opponent's king safety, wins tempo, or prevents opponent counterplay.",
      "quantitative_engine_thresholds_in_source": "unknown"
    },
    "proposed_engineering_interpretation": {
      "status": "PROPOSED_INTERPRETATION_NOT_IN_SOURCE",
      "target_environment": "Stockfish 17+ / Maia-3 Capture-Chain Interruption Detector",
      "formal_mining_filter_specification": {
        "capture_chain_context": "At ply t-1, a capture occurs on target square sq_target, creating a material imbalance or hanging piece.",
        "automatic_recapture_baseline": "Define m_auto as the direct recapture on sq_target (or immediate retreat of an attacked piece), where Maia-3 assigns high human prior P_Maia(m_auto | s) >= tau_auto.",
        "zwischenzug_condition": "The Stockfish 17+ optimal move m_zwisch is a non-recapture forcing move (check, mate threat, or higher-value counter-attack) on a square sq_zwisch != sq_target, followed at ply t+2 by the delayed resolution of sq_target.",
        "value_gain_condition": "Eval(s, m_zwisch) - Eval(s, m_auto) >= delta_zwisch.",
        "uncalibrated_parameters": {
          "tau_auto": "unknown (requires empirical calibration)",
          "delta_zwisch": "unknown (requires empirical calibration)"
        }
      }
    }
  }
]
```