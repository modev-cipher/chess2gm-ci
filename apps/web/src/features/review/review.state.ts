import type {
  ChallengeAttemptResult,
  FaultCode,
  LearnerReviewView,
  ObjectiveScoreV2,
  ReceiptView,
} from "@chess2gm/contracts";

export const HOLD_TO_REVEAL_MS = 450;
export const BLIND_CHECK_POLL_MS = 1500;
export const DEFAULT_AUDIT_POLL_MS = 1000;

export type ReviewPollingPlan =
  | { readonly target: "NONE" }
  | { readonly target: "REVIEW"; readonly intervalMs: number }
  | {
      readonly target: "JOB";
      readonly jobId: string;
      readonly intervalMs: number;
    };

export function getReviewPollingPlan(
  view: LearnerReviewView | null,
): ReviewPollingPlan {
  if (!view) {
    return { target: "NONE" };
  }
  if (view.stage === "BLIND_CHECK") {
    return { target: "REVIEW", intervalMs: BLIND_CHECK_POLL_MS };
  }
  if (view.stage === "AUDITING") {
    const intervalMs = view.retryAfterMs ?? DEFAULT_AUDIT_POLL_MS;
    if (view.jobId !== null) {
      return { target: "JOB", jobId: view.jobId, intervalMs };
    }
    return { target: "REVIEW", intervalMs };
  }
  return { target: "NONE" };
}

export function fenTurnSide(fen: string): "w" | "b" {
  const side = fen.trim().split(/\s+/)[1];
  return side === "b" ? "b" : "w";
}

export function scoreToWinPercent(
  score: ObjectiveScoreV2,
  rootSide: "w" | "b" = "w",
): number {
  if (score.kind === "MATE") {
    return score.winningColor === rootSide ? 100 : 0;
  }
  const cp =
    score.perspective === "WHITE" && rootSide === "b" ? -score.cp : score.cp;
  const raw = 50 + 50 * (2 / (1 + Math.exp(-0.00368208 * cp)) - 1);
  const clamped = Math.max(0, Math.min(100, raw));
  return Math.round(clamped * 10) / 10;
}

export function computeWinProbDelta(
  before: ObjectiveScoreV2 | null | undefined,
  after: ObjectiveScoreV2 | null | undefined,
  rootSide: "w" | "b" = "w",
): number | null {
  if (!before || !after) {
    return null;
  }
  const diff =
    scoreToWinPercent(after, rootSide) - scoreToWinPercent(before, rootSide);
  return Math.round(diff * 10) / 10;
}

export type AnalystErrorClass =
  | "Missed Tactic"
  | "Allowed Tactic"
  | "Candidate Omission"
  | "Horizon Cut"
  | "Positional Misjudgment";

const FAULT_CLASS_MAP = {
  AUTHORED_DECISION_NOT_MET: "Candidate Omission",
  AUTHORED_REQUIRED_SLOT_UNMET: "Candidate Omission",
  RETAINED_IMAGE_FAULT: "Horizon Cut",
  GHOST_VACATED_SQUARE_CONFLICT: "Horizon Cut",
  GHOST_OCCUPIED_SQUARE_CONFLICT: "Horizon Cut",
  PHANTOM_PIN_FAULT: "Horizon Cut",
  UNPINNED_DEFENDER_ERROR: "Horizon Cut",
  VACATED_FLIGHT_SQUARE_ERROR: "Horizon Cut",
  ILLEGAL_IMAGINED_MOVE: "Horizon Cut",
  PREMATURE_QUIESCENCE_STOP: "Horizon Cut",
  ODD_PLY_OWN_MOVE_TERMINATION: "Horizon Cut",
  OPTIMISTIC_STOPPING_SHORT: "Horizon Cut",
  PESSIMISTIC_FEAR_PRUNING: "Horizon Cut",
  POST_PROMOTION_HORIZON_STOP: "Horizon Cut",
  CANDIDATE_OMISSION_BLUNDER: "Candidate Omission",
  IMPULSIVE_OBVIOUS_BLUNDER: "Candidate Omission",
  EINSTELLUNG_FIXATION_TRAP: "Candidate Omission",
  HOPE_CHESS_TRAP_ATTEMPT: "Allowed Tactic",
  PASSIVE_RETREAT_BIAS: "Positional Misjudgment",
  CIRCULAR_BRANCH_THRASHING: "Candidate Omission",
  GHOST_CHASING_SELF_SABOTAGE: "Allowed Tactic",
  MISSED_OPPONENT_INTERMEZZO: "Allowed Tactic",
  MOVE_ORDER_INVERSION_FAULT: "Missed Tactic",
  MISSED_RETROACTIVE_ROOT_INVERSION: "Missed Tactic",
  MISSED_OPPONENT_DEFENSIVE_RESOURCE: "Allowed Tactic",
  TABOO_SQUARE_FILTERING_ERROR: "Candidate Omission",
  IRREVERSIBLE_PAWN_IMPULSE_FAULT: "Positional Misjudgment",
  PREMATURE_TENSION_RELEASE: "Positional Misjudgment",
  WORST_PIECE_NEGLECT: "Positional Misjudgment",
  BAD_BISHOP_BAILOUT_OR_SELF_LOCK: "Positional Misjudgment",
  IMPATIENT_CASH_IN_COUNTERPLAY_FAULT: "Positional Misjudgment",
  CRITICAL_MOMENT_INITIATIVE_DECAY: "Positional Misjudgment",
  INVERTED_BLURRY_HORIZON_HIERARCHY: "Horizon Cut",
  CORRECT_CALCULATION_FAULTY_LEAF_EVAL: "Positional Misjudgment",
  ENDGAME_TEMPO_OR_BAHR_MISCOUNT: "Positional Misjudgment",
  ENDGAME_OPPOSITION_OR_TRIANGULATION_FAULT: "Positional Misjudgment",
  ENDGAME_PREMATURE_RESERVE_TEMPO_BURN: "Positional Misjudgment",
  ENDGAME_OCB_BLOCKADE_COLOR_BLUNDER: "Positional Misjudgment",
  ENDGAME_STALEMATE_OR_UNDERPROMOTION_TRAP: "Missed Tactic",
  DECISION_NOT_FULL: "Missed Tactic",
  JUSTIFICATION_NOT_FULL: "Candidate Omission",
} as const satisfies Record<FaultCode, AnalystErrorClass>;

export function classifyFaultCode(code: FaultCode): AnalystErrorClass {
  return FAULT_CLASS_MAP[code];
}

export interface CausalTakeaway {
  readonly errorClass: AnalystErrorClass | null;
  readonly headline: string;
  readonly detail: string;
}

export function formatCausalTakeaway(receipt: ReceiptView): CausalTakeaway {
  const initialFaults = receipt.initialAudit?.faults ?? [];
  const finalFaults = receipt.finalAudit?.faults ?? [];
  const primaryId =
    receipt.initialAudit?.primaryFault ?? receipt.finalAudit?.primaryFault;
  const allFaults = initialFaults.length > 0 ? initialFaults : finalFaults;
  const primary =
    (primaryId
      ? allFaults.find((fault) => fault.faultId === primaryId)
      : undefined) ?? allFaults[0];

  const errorClass = primary ? classifyFaultCode(primary.code) : null;
  const detail = receipt.summary.trim() || "Resolution recorded.";
  return {
    errorClass,
    headline: errorClass ?? "Verified Outcome",
    detail,
  };
}

export function findDivergencePly(
  playerLine: readonly string[],
  bestLine: readonly string[] | null,
): number | null {
  if (!bestLine || bestLine.length === 0 || playerLine.length === 0) {
    return null;
  }
  const limit = Math.min(playerLine.length, bestLine.length);
  for (let i = 0; i < limit; i++) {
    if (playerLine[i] !== bestLine[i]) {
      return i + 1;
    }
  }
  return null;
}

export const SOUND_ALTERNATIVE_MESSAGE =
  "Try again — sound move, look for a stronger continuation.";

export function isSoundAlternativeAttempt(
  feedback: Pick<ChallengeAttemptResult, "verified" | "repaired"> & {
    readonly soundAlternative?: boolean | undefined;
  },
): boolean {
  return (
    feedback.verified &&
    !feedback.repaired &&
    feedback.soundAlternative === true
  );
}

export function computeCleanDepth(receipt: ReceiptView): number | null {
  const committedLine = receipt.playerLines[0] ?? [];
  if (committedLine.length === 0) {
    return 0;
  }
  if (receipt.initialAudit && receipt.initialAudit.faults.length === 0) {
    return committedLine.length;
  }
  const divPly = findDivergencePly(committedLine, receipt.bestLine);
  if (divPly !== null) {
    return Math.max(0, divPly - 1);
  }
  const firstFault = receipt.initialAudit?.faults[0];
  if (firstFault && firstFault.nodeId === "root") {
    return 0;
  }
  return null;
}

export function formatElapsedSeconds(elapsedMs: number): string {
  const totalSeconds = Math.max(0, Math.floor(elapsedMs / 1000));
  if (totalSeconds < 60) {
    return `${totalSeconds}s`;
  }
  const mins = Math.floor(totalSeconds / 60);
  const secs = totalSeconds % 60;
  return `${mins}m ${String(secs).padStart(2, "0")}s`;
}
