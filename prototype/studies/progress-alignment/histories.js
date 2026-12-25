export const MODES = {
  standard: "Standard",
  guided: "Guided",
  strict: "Strict OTB",
};
export const SKILLS = [
  "Tactics",
  "Calculation",
  "Positional play",
  "Strategy",
  "Endgames",
  "Openings",
];

const rapid = {
  rating: {
    measure: "Rapid rating",
    unit: "rating",
    status: "improved",
    delta: "+64 points",
    baseline: {
      value: 1512,
      range: [1486, 1538],
      sample: "84 rated games",
      period: "3 Aug–13 Sep 2026",
    },
    recent: {
      value: 1576,
      range: [1555, 1597],
      sample: "96 rated games",
      period: "5 Oct–15 Nov 2026",
    },
  },
  conversion: {
    measure: "Conversion of winning positions",
    unit: "rate",
    status: "variation",
    baseline: {
      value: 61,
      range: [50, 71],
      sample: "49 of 80 games with a winning position",
      period: "3 Aug–13 Sep 2026",
    },
    recent: {
      value: 66,
      range: [55, 75],
      sample: "56 of 85 games with a winning position",
      period: "5 Oct–15 Nov 2026",
    },
  },
};

const blitz = {
  rating: {
    measure: "Blitz rating",
    unit: "rating",
    status: "variation",
    baseline: {
      value: 1435,
      range: [1392, 1478],
      sample: "39 rated games",
      period: "3 Aug–13 Sep 2026",
    },
    recent: {
      value: 1448,
      range: [1408, 1488],
      sample: "43 rated games",
      period: "5 Oct–15 Nov 2026",
    },
  },
  conversion:
    "Engine configuration changed between periods. Earlier games need to be rechecked before comparing conversion.",
};

const calculation = {
  measure: "Calculation",
  unit: "score",
  status: "variation",
  baseline: {
    value: 13,
    total: 20,
    range: [9, 17],
    sample: "20 items unseen on chess2gm",
    period: "13 Sep 2026",
  },
  recent: {
    value: 15,
    total: 20,
    range: [11, 18],
    sample: "20 items unseen on chess2gm",
    period: "15 Nov 2026",
  },
};

const calculationDecline = {
  ...calculation,
  status: "declined",
  delta: "−12 items",
  baseline: {
    value: 18,
    total: 20,
    range: [15, 20],
    sample: "20 items unseen on chess2gm",
    period: "13 Sep 2026",
  },
  recent: {
    value: 6,
    total: 20,
    range: [3, 10],
    sample: "20 items unseen on chess2gm",
    period: "15 Nov 2026",
  },
};

const standard = {
  decision: [31, 48],
  justification: [26, 43],
  pending: 2,
  assessmentPending: 0,
  abandoned: 1,
  notAssessed: 5,
  blind: [4, 13],
  self: [5, 10],
  helped: [3, 10],
  shown: 2,
  soundChanged: 1,
  review: [
    [8, 11],
    [4, 7],
    [2, 3],
  ],
  due: 3,
  pattern: [6, 14],
  trend: [
    [13, 18],
    [8, 16],
    [10, 14],
  ],
  difficulty: ["Matched", "Harder", "Harder"],
  depth: "Median line depth 6 plies · median 2 candidates · 43 submitted trees",
  confidence: [
    ["Sure", 14, 19],
    ["Somewhat sure", 9, 16],
    ["Unsure", 3, 8],
  ],
  skillCounts: [12, 15, 6, 5, 8, 2],
};

const guided = {
  decision: [15, 21],
  justification: [13, 18],
  pending: 0,
  assessmentPending: 0,
  abandoned: 0,
  notAssessed: 3,
  blind: [1, 5],
  self: [2, 4],
  helped: [1, 4],
  shown: 1,
  soundChanged: 0,
  review: [
    [4, 6],
    [1, 2],
    [0, 0],
  ],
  due: 1,
  trend: [
    [7, 10],
    [8, 11],
  ],
  difficulty: ["Matched", "Matched"],
  depth: "Median line depth 5 plies · median 2 candidates · 18 submitted trees",
  confidence: [
    ["Sure", 8, 11],
    ["Somewhat sure", 4, 6],
    ["Unsure", 1, 1],
  ],
  skillCounts: [7, 6, 3, 2, 2, 1],
};

const limited = {
  countsOnly: true,
  decision: [2, 3],
  justification: [1, 2],
  pending: 1,
  assessmentPending: 0,
  abandoned: 0,
  notAssessed: 1,
  blind: [0, 1],
  self: [0, 1],
  helped: [1, 1],
  shown: 0,
  soundChanged: 0,
  review: [
    [1, 2],
    [0, 0],
    [0, 0],
  ],
  due: 0,
  trend: [[2, 3]],
  difficulty: ["Matched"],
  depth: "2 submitted trees",
  confidence: [["Sure", 1, 1]],
  skillCounts: [1, 1, 0, 0, 1, 0],
};

const established = {
  label: "Established learner",
  games: { rapid, blitz },
  benchmark: {
    standard: calculation,
    guided: {
      reason:
        "One completed Guided form. A matched re-test has yet to be taken.",
    },
    strict: { reason: "No Strict OTB baseline.", offerBaseline: true },
  },
  training: { standard, guided, strict: limited },
  goal: true,
  minutes: [
    [40, 75],
    [15, 210],
    [25, 55],
    [22, 42],
    [35, 108],
    [48, 0],
  ],
  weeks: [
    [3, 3],
    [4, 3],
    [2, 3],
    [3, 3],
  ],
  streak: 1,
  longest: 4,
};

export const HISTORIES = {
  mixed: established,
  new: {
    label: "New learner",
    needsCalibration: true,
    games: {},
    benchmark: {},
    training: {},
    weeks: [],
  },
  sparse: {
    ...established,
    label: "Limited history",
    games: {
      rapid: {
        note: "Only 6 rated games in the baseline period (3 Aug–13 Sep 2026) and 4 since. More games are needed for a comparison.",
      },
    },
    benchmark: {
      standard: {
        reason:
          "You skipped the optional benchmark after calibration. You can still take a baseline.",
        offerBaseline: true,
      },
    },
    training: { standard: limited },
    goal: false,
    minutes: [
      [0, 8],
      [0, 12],
      [0, 0],
      [0, 0],
      [4, 0],
      [0, 0],
    ],
    weeks: [[1, 3]],
    streak: 0,
    longest: 0,
  },
  variable: {
    ...established,
    label: "Mixed results and variation",
    games: {
      rapid: {
        ...rapid,
        rating: {
          ...blitz.rating,
          measure: "Rapid rating",
          baseline: {
            ...rapid.rating.baseline,
            value: 1556,
            range: [1528, 1584],
          },
          recent: { ...rapid.rating.recent, value: 1576, range: [1544, 1608] },
        },
      },
      blitz,
    },
  },
  decline: {
    ...established,
    label: "Decline on a comparable measure",
    games: {
      rapid: {
        ...rapid,
        rating: {
          ...rapid.rating,
          status: "declined",
          delta: "−70 points",
          recent: { ...rapid.rating.recent, value: 1442, range: [1421, 1463] },
        },
        conversion: {
          ...rapid.conversion,
          status: "declined",
          delta: "−30 percentage points",
          baseline: {
            ...rapid.conversion.baseline,
            value: 80,
            range: [70, 87],
            sample: "64 of 80 games with a winning position",
          },
          recent: {
            ...rapid.conversion.recent,
            value: 50,
            range: [39, 61],
            sample: "40 of 80 games with a winning position",
          },
        },
      },
      blitz,
    },
    benchmark: { ...established.benchmark, standard: calculationDecline },
  },
  mismatch: {
    ...established,
    label: "Incomparable conditions",
    games: { rapid: { ...rapid, conversion: blitz.conversion }, blitz },
    benchmark: {
      standard: {
        reason:
          "Your baseline was taken on desktop. The recent form was taken on a phone. Match the device, assistance and time limit to compare.",
        incomparable: true,
      },
      guided: {
        reason:
          "No unseen matched form is currently available. Your previous result remains in your history.",
      },
      strict: { reason: "No Strict OTB baseline.", offerBaseline: true },
    },
  },
  interrupted: {
    ...established,
    label: "Interrupted import and practice",
    importError: true,
    benchmark: {
      ...established.benchmark,
      standard: {
        reason:
          "An interrupted benchmark ended before completion. It produced no score. Its shown positions are spent.",
      },
      guided: {
        reason:
          "The form finished with too few assessed endgame items. It produced no eligible benchmark result.",
      },
    },
    training: {
      ...established.training,
      standard: { ...standard, pending: 3, assessmentPending: 1, abandoned: 2 },
    },
  },
};
