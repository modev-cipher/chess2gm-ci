# Blind Theme Audit (50-puzzle sample)

Assign theme labels strictly from the root FEN and UCI solution line without looking up Lichess tags.

| Audit ID | Root FEN | Solution Moves (UCI) | Reviewer Theme | Notes |
| --- | --- | --- | --- | --- |
| TA-001 | `r1bq1bnr/2pp2pp/p2k4/np3Q2/4P3/4B3/PPP2PPP/RN2K2R w KQ - 4 12` | `e3c5 d6c6 f5d5` | mating net |  |
| TA-002 | `1r4k1/q3p1n1/3p2p1/6P1/p2P3Q/P4P2/3r4/KR5R w - - 2 31` | `b1b8 a7b8 h4h8 g8f7 h8b8` | double attack |  |
| TA-003 | `5R2/6p1/2p1p1kp/4P3/3PNP2/2P2nPK/1r6/8 b - - 2 33` | `f3g1 h3h4 b2h2 h4g4 h6h5` | mating net |  |
| TA-004 | `8/1r6/2k5/8/7r/P2p4/3K4/1R2R3 w - - 0 55` | `e1c1 c6d5 b1b7` | deflection or decoy |  |
| TA-005 | `8/4Pk1p/b2p3P/1q1P2n1/4P3/2r5/P2Q2K1/R7 w - - 0 34` | `d2f4 f7e7 f4g5 e7e8 g5g8` | double attack |  |
| TA-006 | `R7/5pkp/3B2p1/1r6/5PK1/5P2/8/4b3 w - - 8 31` | `d6f8 g7f6 a8a6 b5b6 a6b6` | mating net |  |
| TA-007 | `8/pp2R1pk/2brR2p/3p4/5PKP/8/PP6/8 b - - 14 32` | `d6e6 e7e6 c6d7 f4f5 d7e6 f5e6 h7g6` | none of the three |  |
| TA-008 | `6rk/pp4pp/8/3p4/7q/P7/1B4Q1/5RK1 w - - 3 30` | `b2g7 g8g7 f1f8 g7g8 g2g8` | mating net |  |
| TA-009 | `2rr2k1/p5pp/1p2R3/5p2/1Pn4q/P2B2R1/2Q2PPP/6K1 b - - 0 30` | `c4e5 e6e5 c8c2` | double attack |  |
| TA-010 | `1rb2r1k/p1p3b1/1p1p1q2/3Q2N1/8/2P1P2P/PP2K1PB/5R1R b - - 2 22` | `c8a6 e2d2 a6f1` | double attack |  |
| TA-011 | `r3r1k1/n2q1pp1/2p4p/ppQ1p3/2P4P/3P2R1/nBP2PP1/4RK2 w - - 0 23` | `e1e5 f7f6 e5e8 a8e8 b2f6` | deflection or decoy |  |
| TA-012 | `7k/p4Q1p/5Np1/2p5/3r1PK1/P2q3P/6P1/7R b - f3 0 31` | `d3f5 g4h4 f5f4` | double attack |  |
| TA-013 | `8/b7/P4kpp/1N3p2/2p2K2/2P2P1P/6P1/8 b - - 4 46` | `a7f2 h3h4 g6g5 h4g5 h6g5` | mating net |  |
| TA-014 | `r1br2k1/7p/4pPpP/2p5/p3N3/2Q5/1PP1KP2/7q w - - 0 27` | `f6f7 g8f7 c3g7 f7e8 e4f6` | mating net |  |
| TA-015 | `3r4/ppp3pk/6rp/4P1P1/4Q3/q1P1P3/P4P2/R3K2R b KQ - 0 23` | `a3c3 e1e2 c3b2 e2f3 d8f8` | double attack |  |
| TA-016 | `8/p5kp/4Q3/4b1B1/P3q3/6PK/5P2/4r3 w - - 0 42` | `g5h6 g7h8 e6c8` | mating net |  |
| TA-017 | `r3r1k1/pp3p1p/5p2/3NN3/5P2/5R2/PqP2nPP/3R2K1 w - - 0 23` | `f3g3 f2g4 g3g4 g8f8 e5d7` | mating net |  |
| TA-018 | `r5k1/1p3ppp/2p1r3/p2p2q1/P2Pn2n/B3P1PP/1P2QP2/1BR2R1K b - - 0 22` | `g5g3 f2g3 e4g3 h1h2 g3e2` | double attack |  |
| TA-019 | `r2q2kr/pppb3n/6Bp/3pp1pP/1B1P1p2/P2Qn3/1PP3PN/R3K2R w KQ - 0 20` | `g6f7 g8f7 d3g6` | mating net |  |
| TA-020 | `4r3/pp3pkp/1bp3pN/3p2P1/3P3q/4B1R1/PQ1K1P2/8 b - - 1 30` | `e8e3 d2e3 h4e4 e3d2 b6a5` | deflection or decoy |  |
| TA-021 | `8/pp2rpk1/4rb1p/2qpNQpP/6P1/2P5/PP1K2P1/4RR2 w - - 0 29` | `e5f7 g7f7 f5g6` | deflection or decoy |  |
| TA-022 | `3k4/1p1q4/6r1/6n1/7p/4P2P/5PBK/2R4Q b - - 11 38` | `g5f3 g2f3 d7d6` | mating net |  |
| TA-023 | `r2k4/1p1b1p2/p2p2pp/2qN4/2P2P2/1P4P1/P4nBP/Q5K1 w - - 2 25` | `a1f6 d8c8 f6h8 d7e8 h8e8` | mating net |  |
| TA-024 | `r4rk1/1p3qp1/2p4p/3p4/p1nP2p1/2P3P1/PPQ1RPK1/1NB2R2 b - - 4 24` | `f7f3 g2g1 f8f5` | mating net |  |
| TA-025 | `4r2r/1p3p1p/p4Qpk/3NPp2/8/8/Pq4PP/4R2K w - - 8 26` | `d5e3 b2e5 e3g4 f5g4 e1e5 e8e5 f6e5` | double attack |  |
| TA-026 | `8/8/8/2p1r1p1/2r2k2/2PR1p2/2P2K2/6R1 w - - 4 53` | `d3f3 f4e4 g1g4 e4d5 f3d3 d5e6 g4c4` | double attack |  |
| TA-027 | `3N4/1R6/5ppp/3n3k/8/6PK/2r4P/8 w - - 0 48` | `g3g4 h5g5 d8e6` | mating net |  |
| TA-028 | `6k1/4Qpp1/2p4p/8/P2b4/B6P/4q1BK/2n5 w - - 4 38` | `e7d8 g8h7 d8d4` | double attack |  |
| TA-029 | `2r4k/R5pp/3BQp2/3K1P2/3P3P/6P1/4q3/8 b - - 7 45` | `e2f3 e6e4 f3b3` | mating net |  |
| TA-030 | `3R4/5kpp/pq2p3/1p2Pp2/1P2bP1Q/P7/4r1PP/7K w - - 2 35` | `h4h5 g7g6 h5h7` | mating net |  |
| TA-031 | `8/8/pkp1R2p/1pN5/PP6/2r5/6P1/3n2K1 w - - 0 37` | `e6e7 a6a5 e7b7` | mating net |  |
| TA-032 | `r1b1kb1r/ppp1pppp/2n2n2/8/2B1P3/2N1B3/PP3PPP/3RK1NR w Kkq - 1 8` | `c3b5 c8d7 b5c7 e8d8 c7a8` | double attack |  |
| TA-033 | `8/2k5/6p1/4P3/5P1p/1R4PP/1p3K2/1r6 b - - 0 55` | `b1h1 b3b2 h1h2 f2f3 h2b2` | double attack |  |
| TA-034 | `r3kn2/pp1n3p/2pb3q/5b2/2BPp3/5N2/PPPQ1PPP/4RRK1 b q - 3 19` | `d6h2 f3h2 h6d2` | deflection or decoy |  |
| TA-035 | `r1b1kb1r/ppp3p1/4p1p1/3p4/6QB/8/P1P2PPP/qN2R1K1 w kq - 0 15` | `g4g6 e8d7 g6e6` | mating net |  |
| TA-036 | `2b2r2/p5pk/1rp2bRp/4pP1Q/2Bpq3/1P1R3P/6PK/8 w - - 0 32` | `g6h6 g7h6 h5g6 h7h8 g6h6` | mating net |  |
| TA-037 | `r1bqr1k1/ppn2p1p/2pb2pQ/5p2/2BP4/6N1/PPP2PPP/R1B1R1K1 w - - 2 13` | `c4f7 g8f7 h6h7` | deflection or decoy |  |
| TA-038 | `2r1k3/1p5Q/6p1/pP1pq3/2n5/2P5/5PPP/3R2K1 w - - 0 30` | `h7g8 e8d7 d1d5 e5d5 g8d5` | double attack |  |
| TA-039 | `r4rk1/pp4pp/n2N4/2pb1p2/P4B2/2P3Q1/2q2PPP/R5K1 w - - 0 19` | `f4h6 f8f7 d6f7 g8f7 g3g7` | mating net |  |
| TA-040 | `6k1/5ppp/2b5/6K1/P1BQ1P2/1P6/7q/1R6 b - - 1 32` | `h2g3 g5f5 g3g6 f5e5 g6f6` | mating net |  |
| TA-041 | `8/5kpp/5b2/2pp1P2/8/1P1nPKP1/r6P/1RBR4 b - - 7 30` | `d3e5 f3f4 a2f2` | mating net |  |
| TA-042 | `3r2k1/4qppp/p3b3/2p1N3/8/2Q5/PP1r1PPP/R3R1K1 w - - 3 24` | `e5c6 e7h4 g2g3 h4h5 c6d8` | double attack |  |
| TA-043 | `1b2r1k1/pp3pp1/2p5/5Pqp/P2P2N1/1PB4Q/2B1R1KP/R7 b - - 0 28` | `e8e2 g2f1 h5g4 h3g3 b8g3` | none of the three |  |
| TA-044 | `4r3/2p4p/p7/2Rp4/4pkP1/1P3P2/P1P2K1P/8 b - - 0 29` | `e4f3 c5d5 e8e2 f2f1 e2h2` | double attack |  |
| TA-045 | `6k1/p4p1p/4b1p1/4b3/2q4P/P4QP1/2P1BB1K/1r5R b - - 2 26` | `c4h4 h2g2 h4h1` | mating net |  |
| TA-046 | `2kr3r/1p6/3p2p1/1Q1Np2p/PR2P2P/4bP2/2q1B3/4K2R b K - 0 25` | `c2c1 e2d1 c1d2 e1f1 d2f2` | mating net |  |
| TA-047 | `5rk1/pp6/5qp1/3p3p/3P3P/1P1QR1P1/P1R3K1/5r2 b - - 4 38` | `f6f2 c2f2 f8f2 g2h3 f1h1` | mating net |  |
| TA-048 | `5r2/7p/5q2/4k3/2B5/Q4nP1/5PKP/8 w - - 13 38` | `a3c5 e5e4 c5d5` | mating net |  |
| TA-049 | `6k1/6p1/2N2p2/pPqp3p/P3nP1r/4R3/3Q2P1/6K1 w - - 3 41` | `d2d5 c5d5 c6e7 g8f8 e7d5` | double attack |  |
| TA-050 | `rk6/ppp2R2/3bB3/8/6nB/1P1P1pN1/P1P3pP/4R1K1 b - - 14 30` | `d6c5 d3d4 c5d4 e1e3 d4e3` | mating net |  |
