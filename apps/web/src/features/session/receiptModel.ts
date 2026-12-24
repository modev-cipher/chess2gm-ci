import type { FaultCode, ReceiptView } from "@chess2gm/contracts";
import { fenMoveNumber, fenTurn } from "../../lib/domainClient";
import { formatPlatformLabel, timeControlTitle } from "../../lib/format";
import {
  classifyFaultCode,
  computeCleanDepth,
  computeWinProbDelta,
  fenTurnSide,
  findDivergencePly,
  scoreToWinPercent,
  type AnalystErrorClass,
} from "../review/review.state";

export type ReceiptTrack = "ATTEMPT" | "CRITICAL" | "ALT";

export type ReceiptErrorClass = AnalystErrorClass | "Sound Calculation";

export interface SourceGameMeta {
  readonly platform?: string | null | undefined;
  readonly timeControl?: string | null | undefined;
  readonly timeControlClass?: string | null | undefined;
  readonly moveNumber?: number | null | undefined;
  readonly movePlayed?: string | null | undefined;
}

export interface DivergencePlyCell {
  readonly ply: number;
  readonly movePrefix: string;
  readonly attemptUci: string | null;
  readonly criticalUci: string | null;
  readonly isDivergence: boolean;
  readonly isMatched: boolean;
}

export interface DivergenceDiffModel {
  readonly cells: readonly DivergencePlyCell[];
  readonly divergencePly: number | null;
  readonly divergenceCallout: string | null;
  readonly maxPlies: number;
}

export interface ReceiptImpactMetrics {
  readonly winPct: number | null;
  readonly winDeltaPp: number | null;
  readonly cleanDepth: number | null;
  readonly outcomeTone: "good" | "warn" | "neutral";
}

export interface CandidateTabContent {
  readonly tag: string;
  readonly text: string;
  readonly evalGlyph: string;
  readonly isMasked: boolean;
  readonly ariaLabel: string;
}

export function formatCandidateTabContent(params: {
  readonly tag: string;
  readonly moveLabel: string;
  readonly evalGlyph: string;
  readonly plyCount: number;
  readonly maskNotation: boolean;
}): CandidateTabContent {
  if (params.maskNotation) {
    const unit = params.plyCount === 1 ? "move" : "moves";
    return {
      tag: params.tag,
      text: `${params.plyCount} ${unit}`,
      evalGlyph: "",
      isMasked: true,
      ariaLabel: `Candidate ${params.tag}, ${params.plyCount} ${unit}`,
    };
  }
  return {
    tag: params.tag,
    text: params.moveLabel,
    evalGlyph: params.evalGlyph,
    isMasked: false,
    ariaLabel: params.moveLabel
      ? `Candidate ${params.tag}: ${params.moveLabel}`
      : `Candidate ${params.tag}`,
  };
}

export function plyMovePrefix(
  ply: number,
  rootSide: "w" | "b",
  startMoveNum: number,
): string {
  const offset = ply - 1 + (rootSide === "b" ? 1 : 0);
  const moveNum = startMoveNum + Math.floor(offset / 2);
  const isWhiteMove = (ply + (rootSide === "b" ? 1 : 0)) % 2 === 1;
  return isWhiteMove ? `${moveNum}.` : `${moveNum}…`;
}

function plyInWords(
  ply: number,
  rootSide: "w" | "b",
  startMoveNum: number,
): string {
  const prefix = plyMovePrefix(ply, rootSide, startMoveNum);
  return `${prefix.endsWith("…") ? "Black" : "White"}’s move ${Number.parseInt(prefix, 10)}`;
}

export function buildDivergenceDiffModel(params: {
  readonly rootFen: string;
  readonly attemptLine: readonly string[];
  readonly criticalLine: readonly string[];
  readonly hasInitialFault: boolean;
}): DivergenceDiffModel {
  const { rootFen, attemptLine, criticalLine, hasInitialFault } = params;
  const rootSide = fenTurn(rootFen);
  const startMoveNum = fenMoveNumber(rootFen);
  const maxPlies = Math.max(attemptLine.length, criticalLine.length);

  let divergencePly = findDivergencePly(attemptLine, criticalLine);
  let stoppedShort = false;

  if (
    divergencePly === null &&
    hasInitialFault &&
    attemptLine.length > 0 &&
    criticalLine.length > attemptLine.length
  ) {
    divergencePly = attemptLine.length + 1;
    stoppedShort = true;
  }

  const cells: DivergencePlyCell[] = [];
  for (let i = 0; i < maxPlies; i += 1) {
    const ply = i + 1;
    const attemptUci = attemptLine[i] ?? null;
    const criticalUci = criticalLine[i] ?? null;
    const isMatched =
      attemptUci !== null &&
      criticalUci !== null &&
      attemptUci === criticalUci &&
      (divergencePly === null || ply < divergencePly);
    cells.push({
      ply,
      movePrefix: plyMovePrefix(ply, rootSide, startMoveNum),
      attemptUci,
      criticalUci,
      isDivergence: divergencePly === ply,
      isMatched,
    });
  }

  const divergenceCallout =
    divergencePly !== null
      ? stoppedShort
        ? `You stopped before ${plyInWords(divergencePly, rootSide, startMoveNum)}`
        : `The lines part on ${plyInWords(divergencePly, rootSide, startMoveNum)}`
      : null;

  return {
    cells,
    divergencePly,
    divergenceCallout,
    maxPlies,
  };
}

export function computeReceiptImpact(
  receipt: ReceiptView,
): ReceiptImpactMetrics {
  const rootSide = fenTurnSide(receipt.rootFen);
  const initialScore = receipt.initialAudit?.objectiveScore ?? null;
  const finalScore = receipt.finalAudit?.objectiveScore ?? null;

  const winDeltaPp = computeWinProbDelta(initialScore, finalScore, rootSide);
  const anchorScore = finalScore ?? initialScore;
  const winPct = anchorScore ? scoreToWinPercent(anchorScore, rootSide) : null;
  const cleanDepth = computeCleanDepth(receipt);

  let outcomeTone: "good" | "warn" | "neutral" = "neutral";
  switch (receipt.resolution.outcome) {
    case "INITIAL_SUCCESS":
    case "INITIAL_ASSISTED_SUCCESS":
    case "UNASSISTED_CORRECTION":
      outcomeTone = "good";
      break;
    case "ASSISTED_CORRECTION":
    case "GIVEN_UP":
    case "CLOSED_WITHOUT_CORRECTION":
      outcomeTone = "warn";
      break;
    case "CLOSED_NOT_ASSESSED":
    case "ABANDONED":
      outcomeTone = "neutral";
      break;
  }

  return {
    winPct,
    winDeltaPp:
      winDeltaPp !== null && initialScore !== finalScore ? winDeltaPp : null,
    cleanDepth,
    outcomeTone,
  };
}

export function deriveReceiptErrorClass(
  receipt: ReceiptView,
): ReceiptErrorClass {
  const initialFaults = receipt.initialAudit?.faults ?? [];
  const finalFaults = receipt.finalAudit?.faults ?? [];
  const primaryId =
    receipt.initialAudit?.primaryFault ?? receipt.finalAudit?.primaryFault;
  const allFaults = initialFaults.length > 0 ? initialFaults : finalFaults;
  const primary =
    (primaryId ? allFaults.find((f) => f.faultId === primaryId) : undefined) ??
    allFaults[0];
  if (primary) {
    return classifyFaultCode(primary.code);
  }
  return "Sound Calculation";
}

function readOptionalString(obj: unknown, key: string): string | null {
  if (!obj || typeof obj !== "object") return null;
  const value = (obj as Record<string, unknown>)[key];
  return typeof value === "string" && value.trim().length > 0
    ? value.trim()
    : null;
}

function readOptionalNumber(obj: unknown, key: string): number | null {
  if (!obj || typeof obj !== "object") return null;
  const value = (obj as Record<string, unknown>)[key];
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/**
 * Formats a concise 1-line post-resolution provenance header for positions mined from
 * the user's own imported games. Returns null if no sourceGame metadata is present.
 */
export function formatSourceGameProvenance(
  sourceGame: ReceiptView["sourceGame"],
  meta?: SourceGameMeta | null,
): string | null {
  if (!sourceGame) return null;

  const platformRaw =
    meta?.platform ?? readOptionalString(sourceGame, "platform");
  const tcRaw =
    meta?.timeControlClass ??
    meta?.timeControl ??
    readOptionalString(sourceGame, "timeControlClass") ??
    readOptionalString(sourceGame, "timeControl");
  const movePlayed =
    meta?.movePlayed ?? readOptionalString(sourceGame, "movePlayed");

  const moveNum =
    meta?.moveNumber ??
    readOptionalNumber(sourceGame, "moveNumber") ??
    (sourceGame.ply > 0 ? Math.ceil(sourceGame.ply / 2) : null);

  const originParts: string[] = [];
  if (platformRaw) {
    originParts.push(formatPlatformLabel(platformRaw));
  }
  if (tcRaw) {
    originParts.push(timeControlTitle(tcRaw));
  }

  const gameLabel =
    originParts.length > 0
      ? `From your ${originParts.join(" ")} game`
      : "From your imported game";

  const tailParts: string[] = [];
  if (moveNum !== null && moveNum > 0) {
    tailParts.push(
      movePlayed ? `move ${moveNum} (${movePlayed})` : `move ${moveNum}`,
    );
  } else if (movePlayed) {
    tailParts.push(`you played ${movePlayed}`);
  }

  return tailParts.length > 0
    ? `${gameLabel}, ${tailParts.join(", ")}`
    : gameLabel;
}

const FAULT_SKILL_TAGS: Readonly<
  Partial<Record<FaultCode, readonly [string, string]>>
> = {
  RETAINED_IMAGE_FAULT: ["Visualization", "Retained Image"],
  GHOST_VACATED_SQUARE_CONFLICT: ["Visualization", "Vacated Square"],
  GHOST_OCCUPIED_SQUARE_CONFLICT: ["Visualization", "Occupied Square"],
  PHANTOM_PIN_FAULT: ["Visualization", "Phantom Pin"],
  UNPINNED_DEFENDER_ERROR: ["Visualization", "Unpinned Defender"],
  VACATED_FLIGHT_SQUARE_ERROR: ["Visualization", "Flight Square"],
  ILLEGAL_IMAGINED_MOVE: ["Visualization", "Board Geometry"],
  PREMATURE_QUIESCENCE_STOP: ["Calculation", "Quiescence"],
  ODD_PLY_OWN_MOVE_TERMINATION: ["Calculation", "Horizon Control"],
  OPTIMISTIC_STOPPING_SHORT: ["Calculation", "Horizon Control"],
  PESSIMISTIC_FEAR_PRUNING: ["Calculation", "Fear Pruning"],
  POST_PROMOTION_HORIZON_STOP: ["Endgame", "Promotion Horizon"],
  CANDIDATE_OMISSION_BLUNDER: ["Candidate Selection", "Candidate Omission"],
  IMPULSIVE_OBVIOUS_BLUNDER: ["Candidate Selection", "Impulse Check"],
  EINSTELLUNG_FIXATION_TRAP: ["Candidate Selection", "Fixation"],
  HOPE_CHESS_TRAP_ATTEMPT: ["Tactics", "Forcing Replies"],
  MISSED_OPPONENT_INTERMEZZO: ["Tactics", "Intermezzo"],
  MOVE_ORDER_INVERSION_FAULT: ["Calculation", "Move Order"],
  MISSED_RETROACTIVE_ROOT_INVERSION: ["Calculation", "Move Order"],
  MISSED_OPPONENT_DEFENSIVE_RESOURCE: ["Defense", "Defensive Resource"],
  PASSIVE_RETREAT_BIAS: ["Evaluation", "Activity"],
  IRREVERSIBLE_PAWN_IMPULSE_FAULT: ["Evaluation", "Pawn Structure"],
  PREMATURE_TENSION_RELEASE: ["Evaluation", "Tension"],
  WORST_PIECE_NEGLECT: ["Evaluation", "Piece Activity"],
  BAD_BISHOP_BAILOUT_OR_SELF_LOCK: ["Evaluation", "Minor Pieces"],
  IMPATIENT_CASH_IN_COUNTERPLAY_FAULT: ["Evaluation", "Prophylaxis"],
  CRITICAL_MOMENT_INITIATIVE_DECAY: ["Evaluation", "Initiative"],
  CORRECT_CALCULATION_FAULTY_LEAF_EVAL: ["Evaluation", "Leaf Verdict"],
  ENDGAME_TEMPO_OR_BAHR_MISCOUNT: ["Endgame", "Tempo"],
  ENDGAME_OPPOSITION_OR_TRIANGULATION_FAULT: ["Endgame", "Opposition"],
  ENDGAME_PREMATURE_RESERVE_TEMPO_BURN: ["Endgame", "Reserve Tempo"],
  ENDGAME_OCB_BLOCKADE_COLOR_BLUNDER: ["Endgame", "Blockade"],
  ENDGAME_STALEMATE_OR_UNDERPROMOTION_TRAP: ["Endgame", "Stalemate Motif"],
};

const DRILL_SKILL_MAP: Readonly<Record<string, string>> = {
  FIND_THE_WIN: "Tactics",
  RESOURCE_HUNT: "Defense",
  CLEAN_CONVERSION: "Endgame",
  CHECKPOINT_369: "Visualization",
  QUESTION: "Evaluation",
  NEXT_MOVE: "Candidate Selection",
  MIXED: "Calculation",
  TIMED_MIXED_BLOCK: "Calculation",
  ASSISTED_EVAL_BAR: "Evaluation",
  PLAY_OUT: "Conversion",
};

export interface ReceiptSkillStripData {
  readonly tags: readonly string[];
  readonly recurrenceText: string | null;
}

export function deriveReceiptSkills(
  receipt: ReceiptView,
  drill?: string | null,
): ReceiptSkillStripData {
  const tags: string[] = [];
  const pushUnique = (tag: string | null | undefined) => {
    if (!tag) return;
    if (!tags.includes(tag)) tags.push(tag);
  };

  const initialFaults = receipt.initialAudit?.faults ?? [];
  const finalFaults = receipt.finalAudit?.faults ?? [];
  const primaryId =
    receipt.initialAudit?.primaryFault ?? receipt.finalAudit?.primaryFault;
  const faults = initialFaults.length > 0 ? initialFaults : finalFaults;
  const primary =
    (primaryId ? faults.find((f) => f.faultId === primaryId) : undefined) ??
    faults[0];

  if (primary) {
    const mapped = FAULT_SKILL_TAGS[primary.code];
    if (mapped) {
      pushUnique(mapped[0]);
      pushUnique(mapped[1]);
    } else {
      pushUnique("Calculation");
    }
  } else {
    pushUnique(
      drill ? (DRILL_SKILL_MAP[drill] ?? "Calculation") : "Calculation",
    );
    pushUnique("No fault found");
  }

  if (drill && DRILL_SKILL_MAP[drill]) {
    pushUnique(DRILL_SKILL_MAP[drill]);
  }

  const activeGrade =
    receipt.finalAudit?.grade ?? receipt.initialAudit?.grade ?? null;
  if (activeGrade) {
    pushUnique(
      `Branches ${activeGrade.coveredBranches}/${activeGrade.totalBranches}`,
    );
  }

  if (receipt.recallSoundness) {
    const label =
      receipt.recallSoundness.assessment === "SOUND"
        ? "Recall sound"
        : receipt.recallSoundness.assessment === "UNSOUND"
          ? "Recall unsound"
          : "Recall unassessed";
    pushUnique(label);
  }

  // Optional recurrence count if surfaced in extended receipt payloads.
  const rawRecurrence =
    readOptionalNumber(receipt, "recurrenceCount") ??
    readOptionalNumber(receipt.sourceGame, "recurrenceCount");
  const recurrenceText =
    rawRecurrence !== null && rawRecurrence > 1
      ? `Seen in ${rawRecurrence} games`
      : null;

  return {
    tags: tags.slice(0, 4),
    recurrenceText,
  };
}
