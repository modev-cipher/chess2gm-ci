import {
  getAssistancePolicy,
  type AssistancePolicyEntry,
  type EvidenceMode as AssistanceMode,
} from "@chess2gm/contracts";

export const TRACE_FADE_MS = 600;

export type LegalityPolicy = "REQUIRED" | "RELAXED";

export interface VisualAssistancePolicy {
  ghostPieces: boolean;
  variationLines: boolean;
  numberedCandidateArrows: boolean;
  legalDestDots: boolean;
  transientTraceMs: number;
  strictSquareCuesOnly: boolean;
  maskNotation: boolean;
  checkpointMode: "VERIFIED_ANCHORS" | "SILENT_ANCHOR" | "NONE";
  preCommitReminder: boolean;
  confirmSheet: boolean;
}

export interface AssistanceSpec {
  mode: AssistanceMode;
  policy: AssistancePolicyEntry;
  legality: LegalityPolicy;
  notationFormat: "SAN" | "COORDINATES";
  allowDestinationAuto: boolean;
  allowLegalMenu: boolean;
  requireExplicitCoordinates: boolean;
  checkpointMode: "VERIFIED_ANCHORS" | "SILENT_ANCHOR" | "NONE";
  preCommitReminder: boolean;
  allowsEvalBarDrill: boolean;
  visual: VisualAssistancePolicy;
}

export function assistanceSpec(mode: AssistanceMode): AssistanceSpec {
  const policy = getAssistancePolicy(mode);
  const learningAids = policy.visualAssistance === "LEARNING_AIDS";
  const registrationOnly = policy.visualAssistance === "REGISTRATION_ONLY";
  const transientTraceOnly = policy.visualAssistance === "TRANSIENT_TRACE";
  const checkpointMode: "VERIFIED_ANCHORS" | "SILENT_ANCHOR" | "NONE" =
    policy.verifyCheckpoint
      ? "VERIFIED_ANCHORS"
      : policy.validateLegality
        ? "SILENT_ANCHOR"
        : "NONE";

  return {
    mode,
    policy,
    legality: policy.validateLegality ? "REQUIRED" : "RELAXED",
    notationFormat: policy.validateLegality ? "SAN" : "COORDINATES",
    allowDestinationAuto: policy.destinationAuto,
    allowLegalMenu: policy.legalMenu,
    requireExplicitCoordinates: !policy.destinationAuto && !policy.legalMenu,
    checkpointMode,
    preCommitReminder: policy.preCommitReminder,
    allowsEvalBarDrill: policy.validateLegality,
    visual: {
      ghostPieces: learningAids,
      variationLines: learningAids,
      numberedCandidateArrows: learningAids,
      legalDestDots: learningAids,
      transientTraceMs: transientTraceOnly ? TRACE_FADE_MS : 0,
      strictSquareCuesOnly: registrationOnly,
      maskNotation: !policy.validateLegality,
      checkpointMode,
      preCommitReminder: policy.preCommitReminder,
      confirmSheet: policy.validateLegality,
    },
  };
}
