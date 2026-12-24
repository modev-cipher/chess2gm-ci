import init, {
  replayJson,
  replayHistoryJson,
  validateSnapshotJson,
  legalMovesJson,
  applyMoveJson,
  classifyIllegalJson,
  deriveLegalityJson,
  sanLineJson,
} from "../../../packages/chess-domain/generated/chess_domain";

let readyPromise: Promise<unknown> | null = null;

function ensureReady(): Promise<unknown> {
  if (!readyPromise) {
    readyPromise = init().catch((err) => {
      readyPromise = null;
      throw err;
    });
  }
  return readyPromise;
}

// Mirrors ReplayError::code in packages/chess-domain/src/lib.rs.
const replayErrorCodes = new Set([
  "INVALID_REQUEST",
  "INPUT_LIMIT",
  "INVALID_ROOT",
  "LEGALITY_EVIDENCE_MISMATCH",
]);

const operations = {
  replay: replayJson,
  history: replayHistoryJson,
  snapshot: validateSnapshotJson,
  legalMoves: legalMovesJson,
  applyMove: applyMoveJson,
  classifyIllegal: classifyIllegalJson,
  deriveLegality: deriveLegalityJson,
  san: sanLineJson,
  sanLine: sanLineJson,
} as const;

self.onmessage = async (event: MessageEvent<unknown>) => {
  const request = event.data;
  if (
    typeof request !== "object" ||
    request === null ||
    !("requestId" in request) ||
    !("payload" in request) ||
    typeof request.requestId !== "number" ||
    !Number.isSafeInteger(request.requestId) ||
    typeof request.payload !== "string"
  ) {
    return;
  }
  const { requestId, payload } = request;
  try {
    await ensureReady();
    const operation = "operation" in request ? request.operation : "replay";
    if (
      typeof operation !== "string" ||
      !Object.hasOwn(operations, operation)
    ) {
      throw "INVALID_REQUEST";
    }
    const handler = operations[operation as keyof typeof operations];
    const result = handler(payload);
    self.postMessage({ requestId, status: "ok", payload: result });
  } catch (error) {
    const code =
      typeof error === "string" && replayErrorCodes.has(error)
        ? error
        : "INVALID_REPLAY";
    self.postMessage({ requestId, status: "error", code });
  }
};
