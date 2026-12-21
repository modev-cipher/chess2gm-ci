// Scripted product films for Today. These positions are never used in a session, so the demo can't
// reveal what the learner will calculate. Every line is replayed by scripts/validate-fixtures.mjs;
// evaluations were checked with local Stockfish 18 (depth 18).
//
// The film shows the real workbench in miniature, driven by a cursor. `think` lines are the player's
// own thoughts (the caption); everything the product says appears inside the miniature UI.
//
// Steps (played in order):
//   think    { text }                                  caption: what the player is thinking
//   move     { uci, from?: label|'root', as? }         dragged on the fixed board; the pieces stay put
//   eval     { glyph }                                 the player's verdict for the current move
//   check    { squares }                               Guided checkpoint: mark changed squares, verified
//   pick     { label }                                 "Play this" on a line
//   submit   { attempt, confidence? }                  Submit → confirm (optionally say how sure) → the analysis is checked
//   selfcheck                                          coach: something doesn't hold (no location given)
//   recheck                                            the player goes back to their analysis unaided
//   pinpoint { at: label, squares, text }              the player asks; coach shows where to look (≤2 squares)
//   live     { at: label }                             the board becomes live from that position
//   play     { uci, who: 'you' | 'them' }              a real move on the live board
//   outcome  { kind }                                  result, and only now the source
export const DEMO_SCENARIOS = [
  {
    id: 'reti-1910',
    title: 'Compare, verify, commit',
    mode: 'GUIDED',
    fen: 'rnb1kb1r/pp3ppp/2p5/4q3/4n3/3Q4/PPPB1PPP/2KR1BNR w kq - 0 9',
    source: 'Réti – Tartakower, Vienna 1910',
    summary: 'A player compares two candidate moves without moving any piece, checks the position in their head, and commits. The first attempt is sound.',
    steps: [
      { t: 'think', text: 'White to move. The obvious idea first.' },
      { t: 'move', from: 'root', uci: 'd1e1', as: 'A' },
      { t: 'eval', glyph: '+/-' },
      { t: 'think', text: 'Re1 hits the queen. Fine — but is there something forcing?' },
      { t: 'move', from: 'root', uci: 'd3d8', as: 'B' },
      { t: 'think', text: 'Queen to d8, check. It looks like a blunder…' },
      { t: 'move', uci: 'e8d8' },
      { t: 'move', uci: 'd2g5', as: 'B3' },
      { t: 'think', text: 'Double check. Let me make sure I still see the board right.' },
      { t: 'check', squares: ['d3', 'd2', 'e8', 'd8', 'g5'] },
      { t: 'move', uci: 'd8c7' },
      { t: 'move', uci: 'g5d8' },
      { t: 'eval', glyph: '+-' },
      { t: 'move', from: 'B3', uci: 'd8e8' },
      { t: 'move', uci: 'd1d8' },
      { t: 'eval', glyph: '+-' },
      { t: 'think', text: 'Both king moves are mate. Qd8+ it is.' },
      { t: 'pick', label: 'B' },
      { t: 'submit', attempt: 1 },
      { t: 'outcome', kind: 'INITIAL_SUCCESS' },
    ],
  },
  {
    id: 'legal-1750',
    title: 'Find the flaw yourself',
    mode: 'STRICT_OTB',
    fen: 'rn1qkbnr/ppp2p1p/3p2p1/4p3/2B1P1b1/2N2N2/PPPP1PPP/R1BQK2R w KQkq - 0 5',
    source: 'Légal’s mate pattern, 18th century',
    summary: 'In Strict OTB a player records a line by naming squares. The self-check says something does not hold, without saying where. The player finds the missed reply on their own.',
    steps: [
      { t: 'think', text: 'Strict OTB, like over the board: nothing gets checked until I submit.' },
      { t: 'move', from: 'root', uci: 'f3e5', as: 'A' },
      { t: 'think', text: 'Knight takes e5 and leaves the queen hanging. If he grabs it…' },
      { t: 'move', uci: 'g4d1' },
      { t: 'move', uci: 'c4f7' },
      { t: 'move', uci: 'e8e7' },
      { t: 'move', uci: 'c3d5' },
      { t: 'eval', glyph: '+-' },
      { t: 'think', text: '…it’s mate. Winning.' },
      { t: 'submit', attempt: 1, confidence: 'SURE' },
      { t: 'selfcheck' },
      { t: 'think', text: 'No hint about where. What did I skip? He doesn’t have to take the queen.' },
      { t: 'recheck' },
      { t: 'move', from: 'A', uci: 'd6e5' },
      { t: 'move', uci: 'd1g4' },
      { t: 'eval', glyph: '+/-' },
      { t: 'think', text: 'Pawn takes, queen takes g4: still a clean pawn up. Attempt 1 stays as it was.' },
      { t: 'submit', attempt: 2 },
      { t: 'outcome', kind: 'UNASSISTED_CORRECTION' },
    ],
  },
  {
    id: 'lasker-1912',
    title: 'A pinpoint, then the live board',
    mode: 'STANDARD',
    fen: 'rn3rk1/pbppq1pp/1p2pb2/4N2Q/3PN3/3B4/PPP2PPP/R3K2R w KQ - 6 11',
    source: 'Ed. Lasker – Thomas, London 1912',
    summary: 'A player sacrifices the queen but stops the line too early. After asking for help, a pinpoint shows where to look, and the board becomes live so they can play the king hunt to mate.',
    steps: [
      { t: 'think', text: 'Everything points at h7.' },
      { t: 'move', from: 'root', uci: 'h5h7', as: 'A' },
      { t: 'move', uci: 'g8h7' },
      { t: 'move', uci: 'e4f6' },
      { t: 'move', uci: 'h7h6' },
      { t: 'move', uci: 'e5g4' },
      { t: 'move', uci: 'h6g5', as: 'A6' },
      { t: 'think', text: 'The king is dragged into the open. That has to be winning.' },
      { t: 'eval', glyph: '+-' },
      { t: 'submit', attempt: 1 },
      { t: 'selfcheck' },
      { t: 'think', text: 'I’m a queen down and not sure why it works. I’ll ask where to look.' },
      { t: 'pinpoint', at: 'A6', squares: ['g5', 'h2'], text: 'Your line stops with the king on g5 — and you’re a queen down. Can you show it’s really caught?' },
      { t: 'live', at: 'A6' },
      { t: 'play', who: 'you', uci: 'h2h4' },
      { t: 'play', who: 'them', uci: 'g5f4' },
      { t: 'play', who: 'you', uci: 'g2g3' },
      { t: 'play', who: 'them', uci: 'f4f3' },
      { t: 'play', who: 'you', uci: 'd3e2' },
      { t: 'play', who: 'them', uci: 'f3g2' },
      { t: 'play', who: 'you', uci: 'h1h2' },
      { t: 'play', who: 'them', uci: 'g2g1' },
      { t: 'play', who: 'you', uci: 'e1d2' },
      { t: 'think', text: 'Checks all the way down to g1. Mate.' },
      { t: 'outcome', kind: 'ASSISTED_CORRECTION' },
    ],
  },
];
