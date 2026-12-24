// Fixture positions for the prototype. Historical positions; every line is replayed by
// scripts/validate-fixtures.mjs. Scores marked `sf` were precomputed with a local Stockfish 18
// (MultiPV, depth 18–24) on 2026-10-22 and are fixture data, not live engine output.
// fischer72, kasparov99 and colle were scored on 2026-10-26 (see the root-scores.js header); their receipt scores are those numbers.
// `difficulty` is a provisional fixture rating for the skill estimate; `mustKnow` marks positions kept for long-term review even when solved.
// Orientation copy never names the theme, answer or source; `source` is revealed only in the receipt.

export const POSITIONS = {
  opera: {
    id: 'opera',
    fen: '3rkb1r/p2nqppp/5n2/1B2p1B1/4P3/1Q6/PPP2PPP/2KR3R w k - 3 13',
    context: 'From a 19th-century game',
    clock: null,
    previous: { san: 'Rd8', by: 'b', from: 'a8', to: 'd8' },
    players: { w: 'White', b: 'Black' },
    estMinutes: 10,
    difficulty: 1550,
    source: 'Morphy vs Duke Karl of Brunswick & Count Isouard, Paris 1858 (the “Opera Game”)',
    audit: {
      expected: ['+-', '+/-'],
      acceptScore: 300,
      bestRoot: 'd1d7',
      keyLine: ['d1d7', 'f6d7', 'g5e7', 'f8e7', 'b5d7', 'd8d7', 'b3b8', 'd7d8', 'b8e5'],
      minPlies: 1,
      wrongRoot: {
        fault: 'CANDIDATE_OMISSION_BLUNDER',
        question: 'Black’s king is still in the centre and the knight on d7 is pinned. Which capture keeps every one of your pieces working?',
        squares: ['d7', 'e8'],
        hint: 'Count attackers and defenders on d7. Your rook, bishop and queen all bear on the pin.',
        hintSquares: ['d1', 'b5'],
        spar: [
          { expect: ['d1d7'], wrong: 'That gives Black time to untangle. Look again at what the pin on d7 allows.' },
          { reply: 'f6d7', say: 'Black recaptures with the knight — the most stubborn defence.' },
          { expect: ['g5e7'], wrong: 'Black’s queen on e7 is still attacked. Take something before it escapes.', resolves: true },
        ],
      },
    },
    receipt: {
      explanation: '13.Rxd7! trades the pinning rook for the pinned knight while Black is still uncastled. After the best defence 13…Nxd7 14.Bxe7 Bxe7 15.Bxd7+ Rxd7 16.Qb8+ Rd8 17.Qxe5, White stays a clean exchange and pawn ahead with the attack intact. In the game Black chose 13…Rxd7 and was mated by 17.Rd8#.',
      learning: 'When the opponent’s king is uncastled and a defender is pinned, captures that open lines usually outrank quiet improving moves. Several quiet moves still win here, but they let Black untangle.',
      alternatives: [
        { san: 'Rxd7', uci: 'd1d7', score: { type: 'CP', cp: 546 }, note: 'Best. Keeps the initiative and wins material by force.' },
        { san: 'Rd5', uci: 'd1d5', score: { type: 'CP', cp: 445 }, note: 'Also winning, slower.' },
        { san: 'Rd3', uci: 'd1d3', score: { type: 'CP', cp: 403 }, note: 'Also winning, slower.' },
        { san: 'Kb1', uci: 'c1b1', score: { type: 'CP', cp: 391 }, note: 'Safe, but releases the pressure.' },
      ],
    },
  },

  saavedra: {
    id: 'saavedra',
    fen: '8/8/1KP5/3r4/8/8/8/k7 w - - 0 1',
    context: 'Composed endgame',
    clock: null,
    previous: null,
    players: { w: 'White', b: 'Black' },
    estMinutes: 12,
    difficulty: 1900,
    source: 'Saavedra study, 1895 (from a position by G. E. Barbier)',
    audit: {
      expected: ['+-'],
      acceptScore: 150,
      bestRoot: 'c6c7',
      keyLine: ['c6c7', 'd5d6', 'b6b5', 'd6d5', 'b5b4', 'd5d4', 'b4b3', 'd4d3', 'b3c2', 'd3d4', 'c7c8r', 'd4a4', 'c2b3'],
      minPlies: 11,
      traps: [
        {
          path: ['c6c7', 'd5d6', 'b6b5', 'd6d5', 'b5b4', 'd5d4', 'b4b3', 'd4d3', 'b3c2', 'd3d4', 'c7c8q'],
          fault: 'ENDGAME_STALEMATE_OR_UNDERPROMOTION_TRAP',
          question: 'You promote to a queen on c8. Before you call it winning: where can Black’s rook go with check, and what would Black’s king have left if you take it?',
          squares: ['c8', 'd4'],
          hint: 'Black’s king on a1 has no moves of its own. Any piece that guards a2 and b2 at the same moment as the rook disappears creates stalemate.',
          hintSquares: ['a2', 'b2'],
          sparFrom: 10,
        },
      ],
      short: {
        fault: 'POST_PROMOTION_HORIZON_STOP',
        question: 'Your line stops before the pawn is safely promoted. Follow it one step further: what does Black do once the checks run out?',
        squares: ['c7', 'd4'],
        hint: 'The rook has one last trick on the fourth rank. Compare promoting to a queen with promoting to something that cannot give stalemate.',
        hintSquares: ['c4', 'c8'],
        sparFrom: 10,
      },
      wrongRoot: {
        fault: 'CANDIDATE_OMISSION_BLUNDER',
        question: 'Black’s rook is about to win the c-pawn. Is there a move that makes the pawn faster than the rook?',
        squares: ['c6', 'd5'],
        hint: 'A pawn on the seventh rank must be dealt with at once. Where can the rook give checks from, and where does your king hide from them?',
        hintSquares: ['c7', 'b6'],
        sparFrom: 0,
      },
      spar: [
        { expect: ['c6c7'], wrong: 'Black plays …Rd6+ or …Rc5 and the pawn falls. The pawn has to move now.' },
        { reply: 'd5d6', say: '1…Rd6+ — the only way to fight.' },
        { auto: ['b6b5', 'd6d5', 'b5b4', 'd5d4', 'b4b3', 'd4d3', 'b3c2', 'd3d4'], say: 'The king walks down the b-file until the checks run out: Kb5, Kb4, Kb3, Kc2. Black answers 5…Rd4!, threatening …Rc4+.' },
        {
          expect: ['c7c8r'],
          wrong: {
            c7c8q: 'After 6.c8=Q Rc4+! 7.Qxc4 it is stalemate — Black’s king has no squares and no other piece to move.',
            default: 'Black’s rook reaches c4 and the pawn falls. The pawn has to promote now — but to what?',
          },
          demo: { c7c8q: ['d4c4', 'c8c4'] },
        },
        { reply: 'd4a4', say: '6…Ra4 stops Ra8 mate. Now find the move that wins anyway.' },
        { expect: ['c2b3'], wrong: 'Black’s rook gets back into play. Attack it and threaten mate on the first rank at the same time.', resolves: true },
      ],
    },
    receipt: {
      explanation: '1.c7! is the only winning move. After 1…Rd6+ the white king walks down the b-file until the checks run out, and Black plays 5…Rd4!, hoping for 6.c8=Q? Rc4+! 7.Qxc4 stalemate. 6.c8=R! avoids it and threatens Ra8#; after 6…Ra4 7.Kb3! White wins the rook or mates.',
      learning: 'When a promotion ends your line, check stalemate before you evaluate it. Promoting is a move like any other: the opponent still gets a reply.',
      alternatives: [
        { san: 'c7', uci: 'c6c7', score: { type: 'CP', cp: 238 }, note: 'The only winning move; tablebases confirm the win.' },
        { san: 'Kb7', uci: 'b6b7', score: { type: 'CP', cp: 0 }, note: 'Draw. Black gets the pawn.' },
        { san: 'Kc7', uci: 'b6c7', score: { type: 'CP', cp: 0 }, note: 'Draw.' },
        { san: 'Ka7', uci: 'b6a7', score: { type: 'CP', cp: 0 }, note: 'Draw.' },
      ],
    },
  },

  reti: {
    id: 'reti',
    fen: '7K/8/k1P5/7p/8/8/8/8 w - - 0 1',
    context: 'Composed endgame',
    clock: null,
    previous: null,
    players: { w: 'White', b: 'Black' },
    estMinutes: 10,
    difficulty: 1750,
    mustKnow: true,
    source: 'Richard Réti, 1921',
    audit: {
      expected: ['='],
      acceptScore: -100,
      bestRoot: 'h8g7',
      keyLine: ['h8g7', 'h5h4', 'g7f6', 'a6b6', 'f6e5', 'b6c6', 'e5f4'],
      minPlies: 3,
      wrongRoot: {
        fault: 'ENDGAME_TEMPO_OR_BAHR_MISCOUNT',
        question: 'Your king looks too far from the h-pawn. Count again: is there a route that approaches the h-pawn and your own pawn at the same time?',
        squares: ['h8', 'h5'],
        hint: 'A king step on a diagonal covers the same ground as a straight step. Try a path through the long diagonal.',
        hintSquares: ['g7', 'f6'],
        sparFrom: 0,
      },
      spar: [
        { expect: ['h8g7'], wrong: { c6c7: 'After 1.c7 Kb7 the pawn falls and the h-pawn queens.', default: 'Black’s pawn runs and your king never catches it. Count the tempi again.' } },
        { reply: 'h5h4', say: '1…h4. Black runs.' },
        { expect: ['g7f6'], wrong: 'Keep heading for both targets at once — along the diagonal.' },
        { reply: 'h4h3', say: '2…h3. Black keeps running.' },
        { expect: ['f6e7'], wrong: 'Now the h-pawn is gone. Support your own pawn instead.' },
        { reply: 'h3h2', say: '3…h2.' },
        { expect: ['c6c7'], wrong: 'Push the pawn now — your king is close enough to escort it.' },
        { reply: 'a6b7', say: '4…Kb7.' },
        { expect: ['e7d7'], wrong: 'Escort the pawn to c8.', resolves: true },
      ],
    },
    receipt: {
      explanation: '1.Kg7! heads for the h-pawn and the c-pawn at once. After 1…h4 2.Kf6 Kb6 (2…h3 3.Ke7 h2 4.c7 Kb7 5.Kd7 and both sides queen) 3.Ke5! the king catches the h-pawn or supports c7: 3…Kxc6 4.Kf4 draws.',
      learning: 'Diagonal king moves can serve two goals at once. When a race looks lost by count, look for a route that also creates a threat.',
      alternatives: [
        { san: 'Kg7', uci: 'h8g7', score: { type: 'CP', cp: 0 }, note: 'The only draw.' },
        { san: 'c7', uci: 'c6c7', score: { type: 'MATE', distancePlies: 31, winningColor: 'b' }, note: 'Loses. 1…Kb7 wins the pawn.' },
        { san: 'Kh7', uci: 'h8h7', score: { type: 'MATE', distancePlies: 29, winningColor: 'b' }, note: 'Loses. Too slow.' },
        { san: 'Kg8', uci: 'h8g8', score: { type: 'MATE', distancePlies: 29, winningColor: 'b' }, note: 'Loses.' },
      ],
    },
  },

  lucena: {
    id: 'lucena',
    fen: '1K1k4/1P6/8/8/8/8/r7/2R5 w - - 0 1',
    context: 'Rook endgame',
    clock: null,
    previous: null,
    players: { w: 'White', b: 'Black' },
    estMinutes: 8,
    difficulty: 1650,
    mustKnow: true,
    source: 'Lucena position, after Salvio 1634',
    audit: {
      expected: ['+-'],
      acceptScore: 300,
      bestRoot: 'c1d1',
      keyLine: ['c1d1', 'd8e7', 'd1d4', 'a2a1', 'b8c7', 'a1c1', 'c7b6', 'c1b1', 'b6c6', 'b1c1', 'c6b5', 'c1b1', 'd4b4'],
      minPlies: 3,
      wrongRoot: {
        fault: 'PASSIVE_RETREAT_BIAS',
        question: 'Your king is stuck in front of its pawn. What has to happen before the king can step out without endless checks?',
        squares: ['b8', 'd8'],
        hint: 'Push Black’s king away first, then prepare a shield for your own king on the fourth rank.',
        hintSquares: ['d1', 'd4'],
        sparFrom: 0,
      },
      spar: [
        { expect: ['c1d1'], wrong: 'Black’s king stays close and your king can’t get out. Cut it off first.' },
        { reply: 'd8e7', say: '1…Ke7.' },
        { expect: ['d1d4'], wrong: 'Prepare the shield: the rook belongs on the fourth rank.', resolves: true },
      ],
    },
    receipt: {
      explanation: '1.Rd1+ Ke7 2.Rd4! builds the bridge. The king comes out with 3.Kc7, and when the checks start (…Rc1+, Kb6 …Rb1+, Kc6 …Rc1+, Kb5 …Rb1+), 4.Rb4 blocks the last one.',
      learning: 'Technique positions reward naming the plan before calculating: cut off, shield, walk out. Several moves win here, but the bridge wins without counting checks.',
      alternatives: [
        { san: 'Rd1+', uci: 'c1d1', score: { type: 'CP', cp: 3876 }, note: 'The standard method.' },
        { san: 'Rc4', uci: 'c1c4', score: { type: 'CP', cp: 3801 }, note: 'Also wins: the bridge built in advance.' },
        { san: 'Rc7', uci: 'c1c7', score: { type: 'CP', cp: 1136 }, note: 'Wins, less directly.' },
      ],
    },
  },

  fischer72: {
    id: 'fischer72',
    fen: '1r3n1k/r3q1p1/p3p2p/2p1P3/2Bp1P2/7Q/PP4PP/2R2RK1 w - - 5 25',
    context: 'From a world championship match',
    clock: null,
    previous: { san: 'Nf8', by: 'b', from: 'd7', to: 'f8' },
    players: { w: 'White', b: 'Black' },
    estMinutes: 8,
    difficulty: 1700,
    source: 'Fischer vs Spassky, World Championship, Reykjavik 1972, game 6 (before 25.b3)',
    audit: {
      expected: ['+-', '+/-'],
      acceptScore: 150,
      bestRoot: 'b2b3',
      keyLine: ['b2b3', 'a6a5', 'a2a4', 'e7d8', 'f4f5'],
      minPlies: 3,
      wrongRoot: {
        fault: 'CANDIDATE_OMISSION_BLUNDER',
        question: 'Before choosing an active move, ask what Black wants to play next. Which of your pawns or pieces can Black’s rooks reach?',
        squares: ['b8', 'b2'],
        hint: 'Black’s rook on b8 is aimed at b2. A capture or sacrifice here gives material away; a quiet move can take the target off the file.',
        hintSquares: ['b2', 'c4'],
        spar: [
          {
            expect: ['b2b3', 'f4f5', 'f1f3', 'f1f2', 'c1c2', 'c1b1', 'c1d1', 'c1e1', 'a2a4', 'c4d3', 'g1h1', 'h3h5', 'a2a3', 'h3g3', 'c4b3', 'h3f3', 'c1a1', 'h3g4', 'h3a3'],
            wrong: {
              h3h6: 'After …gxh6 White has given the queen for a pawn. Nothing here is forcing.',
              h3e6: 'After …Nxe6 White has given the queen for a pawn.',
              c4e6: 'After …Nxe6 White is a piece down for a pawn.',
              default: 'That gives material away or lets Black’s rook take on b2. Keep your edge with a quiet move.',
            },
            resolves: true,
          },
        ],
      },
    },
    receipt: {
      explanation: '25.b3 is a quiet move: it takes the b2-pawn off the file Black’s rook is aimed at and keeps the bishop on c4 supported. After most other moves the engine’s main line has Black answering …Rxb2. Nothing forcing works: 25.Qxh6? gxh6 and 25.Bxe6? Nxe6 just lose material. In the game Fischer played 25.b3 a5 26.f5 and won.',
      learning: 'When nothing is forcing, ask what the opponent wants next. A quiet move that removes their target can be the best move on the board. Several quiet moves keep White’s edge here; the captures lose.',
      alternatives: [
        { san: 'b3', uci: 'b2b3', score: { type: 'CP', cp: 262 }, note: 'Best. Takes the pawn off the b-file.' },
        { san: 'f5', uci: 'f4f5', score: { type: 'CP', cp: 257 }, note: 'Also keeps White’s edge.' },
        { san: 'Rce1', uci: 'c1e1', score: { type: 'CP', cp: 224 }, note: 'Still better for White, but allows …Rxb2.' },
        { san: 'Bxe6', uci: 'c4e6', score: { type: 'CP', cp: -306 }, note: 'Loses a piece for a pawn after …Nxe6.' },
        { san: 'Qxh6+', uci: 'h3h6', score: { type: 'CP', cp: -575 }, note: 'Loses the queen for a pawn after …gxh6.' },
      ],
    },
  },

  kasparov99: {
    id: 'kasparov99',
    fen: '2kr3r/1b2qp1p/pn1p1npQ/1pp5/4P3/PNN2P2/1PP3PP/1K1R1B1R w - - 2 17',
    context: 'From a modern tournament game',
    clock: null,
    previous: { san: 'Nb6', by: 'b', from: 'd7', to: 'b6' },
    players: { w: 'White', b: 'Black' },
    estMinutes: 10,
    difficulty: 1800,
    source: 'Kasparov vs Topalov, Wijk aan Zee 1999 (before 17.g3)',
    audit: {
      expected: ['=', '+/-'],
      acceptScore: -40,
      bestRoot: 'h6e3',
      keyLine: ['h6e3', 'f6d5', 'c3d5', 'b7d5'],
      minPlies: 2,
      wrongRoot: {
        fault: 'CANDIDATE_OMISSION_BLUNDER',
        question: 'Is there really a forcing line here? Check what Black gets after your move, especially in the centre.',
        squares: ['h6', 'd6'],
        hint: 'Black’s main plan is …d5. Your queen on h6 is far from the centre. Moves that keep the balance bring pieces back rather than giving material.',
        hintSquares: ['e3', 'f4'],
        spar: [
          {
            expect: ['h6e3', 'h6h4', 'h6f4', 'g2g3', 'h6h3', 'b3a5', 'h6g5', 'f1e2', 'a3a4', 'h6c1', 'b3c1', 'g2g4', 'h1g1'],
            wrong: {
              e4e5: 'After …dxe5 Black is a pawn up and the centre is open.',
              c3d5: '…Nxd5 exd5 Bxd5 and Black has won a pawn.',
              f1b5: '…axb5 Nxb5 is not enough for the piece.',
              default: 'That gives Black the better game. No move wins here; keep the balance.',
            },
            resolves: true,
          },
        ],
      },
    },
    receipt: {
      explanation: 'The position is level: the engine’s best move scores +0.36. White’s queen on h6 is far from the centre, and Black’s plan is …d5. Bringing the queen back with 17.Qe3, Qh4 or Qf4 keeps the balance; after 17.Qe3 Nd5 18.Nxd5 Bxd5 play stays level. Kasparov played 17.g3, also level. Forcing tries lose material: 17.e5? dxe5, 17.Nd5? Nxd5 18.exd5 Bxd5 and 17.Bxb5? axb5 18.Nxb5.',
      learning: 'Not every position has a win. When none exists, the task is a sound move that keeps your pieces working and gives nothing away. Many moves hold here; the forcing ones don’t.',
      alternatives: [
        { san: 'Qe3', uci: 'h6e3', score: { type: 'CP', cp: 36 }, note: 'Best. The queen returns to the centre.' },
        { san: 'Qh4', uci: 'h6h4', score: { type: 'CP', cp: 33 }, note: 'Also level.' },
        { san: 'g3', uci: 'g2g3', score: { type: 'CP', cp: 23 }, note: 'The game move. Also level.' },
        { san: 'e5', uci: 'e4e5', score: { type: 'CP', cp: -181 }, note: 'Loses a pawn after …dxe5.' },
        { san: 'Nd5', uci: 'c3d5', score: { type: 'CP', cp: -201 }, note: 'Loses a pawn after …Nxd5 exd5 Bxd5.' },
        { san: 'Bxb5', uci: 'f1b5', score: { type: 'CP', cp: -218 }, note: 'Not enough for the piece.' },
      ],
    },
  },

  colle: {
    id: 'colle',
    fen: 'r1bq1rk1/pp3ppp/2nbpn2/2pp4/3P4/2PBPN2/PP1N1PPP/R1BQ1RK1 w - - 5 8',
    context: 'Opening position',
    clock: null,
    previous: { san: 'O-O', by: 'b', from: 'e8', to: 'g8' },
    players: { w: 'White', b: 'Black' },
    estMinutes: 6,
    difficulty: 1450,
    source: 'Colle System, main line after 7…O-O (standard opening position)',
    audit: {
      expected: ['='],
      acceptScore: -50,
      bestRoot: 'd4c5',
      keyLine: ['d4c5', 'd6c5', 'b2b4', 'c5d6'],
      minPlies: 2,
      wrongRoot: {
        fault: 'MISSED_OPPONENT_DEFENSIVE_RESOURCE',
        question: 'Your line assumes Black has to answer the way you expect. Which black pieces can take back, and which squares do they still guard?',
        squares: ['f6', 'h7'],
        hint: 'The knight on f6 guards both h7 and h5. Count what is left for White after the knight takes back.',
        hintSquares: ['f6', 'h5'],
        spar: [
          {
            expect: ['d4c5', 'd1e2', 'f1e1', 'e3e4', 'h2h3', 'd3b1', 'a2a4', 'b2b3', 'd3c2', 'd1c2', 'c3c4', 'a2a3', 'a1b1', 'd3e2', 'g1h1'],
            wrong: {
              d3h7: '8.Bxh7+? Nxh7! and White is a piece down for a pawn. 8…Kxh7 9.Ng5+ Kg8 also holds: the knight on f6 still covers h5.',
              default: 'That gives Black the better game. The position is level; keep it that way.',
            },
            demo: { d3h7: ['f6h7'] },
            demoBack: 'Back to the position. Choose a move that keeps the balance.',
            resolves: true,
          },
        ],
      },
    },
    receipt: {
      explanation: 'The position is level. 8.Bxh7+? looks like the classic bishop sacrifice, but the knight on f6 still guards h7 and h5: 8…Nxh7 leaves White a piece down for a pawn, and 8…Kxh7 9.Ng5+ Kg8 also holds because the queen can’t reach h5. Quiet moves such as 8.dxc5, 8.Qe2 (preparing e4) and 8.Re1 keep the balance.',
      learning: 'A familiar sacrifice works only when its conditions are met. Before you play it, check which defender still covers the key squares and what the opponent does if they simply take.',
      alternatives: [
        { san: 'dxc5', uci: 'd4c5', score: { type: 'CP', cp: 10 }, note: 'Best by a small margin. Level.' },
        { san: 'Qe2', uci: 'd1e2', score: { type: 'CP', cp: 1 }, note: 'Level. Prepares e4.' },
        { san: 'Re1', uci: 'f1e1', score: { type: 'CP', cp: 0 }, note: 'Level.' },
        { san: 'e4', uci: 'e3e4', score: { type: 'CP', cp: -4 }, note: 'Level.' },
        { san: 'Bxh7+', uci: 'd3h7', score: { type: 'CP', cp: -391 }, note: 'Fails to …Nxh7; …Kxh7 also holds.' },
      ],
    },
  },
};

export const SESSION_PLAN = ['opera', 'saavedra', 'reti', 'lucena'];
// Used only by the Mixed drill: positions without a hidden win sit beside ones with one.
export const MIXED_PLAN = ['fischer72', 'opera', 'colle', 'kasparov99', 'reti'];

export const EVAL_ORDER = ['+-', '+/-', '=', '-/+', '-+', 'UNCLEAR'];
export const EVAL_GLYPH = { '+-': '+−', '+/-': '±', '=': '=', '-/+': '∓', '-+': '−+', UNCLEAR: '∞' };
export const EVAL_LABEL = {
  '+-': 'White is winning',
  '+/-': 'White is better',
  '=': 'Equal',
  '-/+': 'Black is better',
  '-+': 'Black is winning',
  UNCLEAR: 'Unclear',
};
