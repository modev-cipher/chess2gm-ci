import { useEffect, useMemo, useState } from "react";
import { BranchIcon } from "../../components/Icons";
import { fenMoveNumber, fenTurn } from "../../lib/domainClient";
import { formatNotation } from "../../lib/format";
import { useWorkbenchPrefs, type NotationStyle } from "./localStore";
import { buildCollapsedCandidateSummary } from "./treeMicroscope";
import {
  displayMoveLabel,
  EVAL_OPTIONS,
  formatEvalGlyph,
  rootCandidateOf,
  type CaptureNode,
  type DeclaredEval,
  type TreeState,
} from "./treeState";
import { assistanceSpec } from "./visualPolicy";

const VERDICT_SHORT: Record<DeclaredEval, string> = {
  "+-": "White wins",
  "+/-": "White better",
  "=": "Equal",
  "-/+": "Black better",
  "-+": "Black wins",
  UNCLEAR: "Unclear",
};

const SCALE_VERDICTS: readonly DeclaredEval[] = ["+-", "+/-", "=", "-/+", "-+"];

function candidateTag(index: number): string {
  return String.fromCharCode(65 + (index % 26));
}

function collectLinearSpine(
  nodes: Record<string, CaptureNode>,
  startId: string,
): CaptureNode[] {
  const out: CaptureNode[] = [];
  let cursor = nodes[startId];
  let guard = 0;
  while (cursor && guard < 256) {
    out.push(cursor);
    cursor =
      cursor.children.length > 0 ? nodes[cursor.children[0]!] : undefined;
    guard += 1;
  }
  return out;
}

function moveLabelForPly(
  ply: number,
  rootSide: "w" | "b",
  startMoveNum: number,
): string {
  const offset = ply - 1 + (rootSide === "b" ? 1 : 0);
  const moveNum = startMoveNum + Math.floor(offset / 2);
  const isWhite = (ply + (rootSide === "b" ? 1 : 0)) % 2 === 1;
  return isWhite ? `${moveNum}.` : `${moveNum}…`;
}

function TreeVariationFlow({
  nodes,
  nodeId,
  notationFormat,
  notationStyle,
  maskNotation,
  curNodeId,
  rootSide,
  startMoveNum,
  onSelect,
  isVar = false,
}: {
  nodes: Record<string, CaptureNode>;
  nodeId: string;
  notationFormat: "SAN" | "COORDINATES";
  notationStyle: NotationStyle;
  maskNotation: boolean;
  curNodeId: string;
  rootSide: "w" | "b";
  startMoveNum: number;
  onSelect: (id: string) => void;
  isVar?: boolean;
}) {
  const spine = collectLinearSpine(nodes, nodeId);
  if (spine.length === 0) return null;

  const content = spine.map((node, index) => {
    const forcePrefix =
      index === 0 || (node.ply + (rootSide === "b" ? 1 : 0)) % 2 === 1;
    const prefix = forcePrefix
      ? moveLabelForPly(node.ply, rootSide, startMoveNum)
      : "";
    const rawLabel = displayMoveLabel(node, notationFormat);
    const label = maskNotation
      ? "•••"
      : notationFormat === "SAN"
        ? formatNotation(rawLabel, notationStyle)
        : rawLabel;
    const evalGlyph = formatEvalGlyph(node.declaredEval as DeclaredEval | null);
    const sideVariants = node.children.slice(1);
    const isAt = node.nodeId === curNodeId;

    return (
      <span key={node.nodeId}>
        <button
          type="button"
          className={isAt ? "sb-mv at" : "sb-mv"}
          aria-current={isAt ? "step" : "false"}
          onClick={() => onSelect(node.nodeId)}
        >
          {prefix ? <span className="no">{prefix}</span> : null}
          <span>{label}</span>
          {evalGlyph ? <span className="ev">{evalGlyph}</span> : null}
          {node.note.trim() ? (
            <span className="nt" title={node.note} aria-label="Has note">
              ✎
            </span>
          ) : null}
        </button>
        {sideVariants.map((varId) => (
          <TreeVariationFlow
            key={varId}
            nodes={nodes}
            nodeId={varId}
            notationFormat={notationFormat}
            notationStyle={notationStyle}
            maskNotation={maskNotation}
            curNodeId={curNodeId}
            rootSide={rootSide}
            startMoveNum={startMoveNum}
            onSelect={onSelect}
            isVar
          />
        ))}
      </span>
    );
  });

  if (isVar) {
    return <span className="sb-var">{content}</span>;
  }
  return <div className="sb-flow">{content}</div>;
}

interface TreeMapDot {
  nodeId: string;
  x: number;
  y: number;
  parentId: string | null;
  label: string;
  evalGlyph: string;
}

function buildTreeMapLayout(
  state: TreeState,
  notationFormat: "SAN" | "COORDINATES",
  maskNotation: boolean,
): { dots: TreeMapDot[]; width: number; height: number } {
  const dots: TreeMapDot[] = [];
  let rowCursor = 0;

  function walk(nodeId: string, col: number): number {
    const node = state.nodes[nodeId];
    if (!node) return rowCursor;
    const myRow =
      node.children.length === 0
        ? rowCursor++
        : walk(node.children[0]!, col + 1);
    for (let i = 1; i < node.children.length; i += 1) {
      walk(node.children[i]!, col + 1);
    }
    dots.push({
      nodeId,
      x: 16 + col * 38,
      y: 16 + myRow * 24,
      parentId: node.parentId,
      label:
        nodeId === "root"
          ? "Start"
          : maskNotation
            ? `Ply ${node.ply}`
            : displayMoveLabel(node, notationFormat),
      evalGlyph: formatEvalGlyph(node.declaredEval as DeclaredEval | null),
    });
    return myRow;
  }

  walk("root", 0);
  const maxX = dots.reduce((m, d) => Math.max(m, d.x), 80) + 28;
  const maxY = Math.max(56, rowCursor * 24 + 20);
  return { dots, width: Math.max(180, maxX), height: maxY };
}

export function TreeRail({
  state,
  showTreeMap,
  onToggleTreeMap,
  checkpointCount,
  checkpointMode,
  onToggleCheckpointMode,
  noteOpen,
  onSelectNode,
  onDeclareEval,
  onSetNote,
  onTransferToRoot,
}: {
  state: TreeState;
  showTreeMap: boolean;
  onToggleTreeMap: () => void;
  checkpointCount: number;
  checkpointMode: boolean;
  onToggleCheckpointMode: () => void;
  noteOpen: boolean;
  onSelectNode: (nodeId: string) => void;
  onDeclareEval: (nodeId: string, code: DeclaredEval | null) => void;
  onSetNote: (nodeId: string, note: string) => void;
  onTransferToRoot: (candidateId: string) => void;
}) {
  const spec = assistanceSpec(state.mode);
  const { notationStyle } = useWorkbenchPrefs();
  const notationFormat: "SAN" | "COORDINATES" = spec.visual.maskNotation
    ? "COORDINATES"
    : "SAN";
  const activeCandidateId =
    rootCandidateOf(state.nodes, state.curNodeId) ??
    state.candidateIds[0] ??
    null;
  const committedCandId =
    state.committedNodeId ?? state.candidateIds[0] ?? null;
  const curNode = state.nodes[state.curNodeId];
  const rootSide = fenTurn(state.rootFen);
  const startMoveNum = fenMoveNumber(state.rootFen);
  const [microscopeOverride, setMicroscopeOverride] = useState<boolean | null>(
    null,
  );

  useEffect(() => {
    setMicroscopeOverride(null);
  }, [state.treeId]);

  const microscopeActive = microscopeOverride ?? state.candidateIds.length >= 2;

  const mapLayout = useMemo(
    () => buildTreeMapLayout(state, notationFormat, spec.visual.maskNotation),
    [state, notationFormat, spec.visual.maskNotation],
  );
  const dotById = useMemo(
    () => new Map(mapLayout.dots.map((d) => [d.nodeId, d])),
    [mapLayout],
  );

  if (state.candidateIds.length === 0) {
    return (
      <div className="sb-lines-empty">
        <BranchIcon />
        <b>No lines yet</b>
        <span>
          {spec.requireExplicitCoordinates
            ? "Select or drag from–to on the board to record a move."
            : "Play a first move on the board. Branch any time by going back and trying another move."}
        </span>
      </div>
    );
  }

  return (
    <div className="sb-tree-stack">
      <div className="sb-tree-tools">
        {spec.visual.maskNotation ? (
          <span className="sb-small muted">Notation masked until commit</span>
        ) : (
          <span />
        )}
        <div className="sb-tree-actions">
          {!showTreeMap ? (
            <button
              type="button"
              className={
                microscopeActive ? "sb-micro-pill is-on" : "sb-micro-pill"
              }
              aria-pressed={microscopeActive}
              data-testid="microscope-toggle"
              title="Fold inactive candidate branches into single-line summaries"
              onClick={() => setMicroscopeOverride(!microscopeActive)}
            >
              Microscope
            </button>
          ) : null}
          <button
            type="button"
            className="wb-text-btn"
            aria-expanded={showTreeMap}
            onClick={onToggleTreeMap}
          >
            {showTreeMap ? "Notation" : "Tree"}
          </button>
        </div>
      </div>

      {showTreeMap ? (
        <div className="sb-treemap">
          <svg
            className="wb-map-svg"
            viewBox={`0 0 ${mapLayout.width} ${mapLayout.height}`}
            role="img"
            aria-label="Calculation tree"
          >
            {mapLayout.dots.map((d) => {
              if (!d.parentId) return null;
              const p = dotById.get(d.parentId);
              if (!p) return null;
              return (
                <line
                  key={`e-${d.nodeId}`}
                  x1={p.x}
                  y1={p.y}
                  x2={d.x}
                  y2={d.y}
                  className="wb-map-edge"
                />
              );
            })}
            {mapLayout.dots.map((d) => {
              const isCur = d.nodeId === state.curNodeId;
              return (
                <g
                  key={d.nodeId}
                  role="button"
                  tabIndex={0}
                  aria-label={d.label}
                  aria-pressed={isCur}
                  className={isCur ? "wb-map-node is-cur" : "wb-map-node"}
                  onClick={() => onSelectNode(d.nodeId)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      onSelectNode(d.nodeId);
                    }
                  }}
                >
                  <circle cx={d.x} cy={d.y} r={isCur ? 7 : 5} />
                  <text x={d.x} y={d.y - 10} textAnchor="middle">
                    {d.nodeId === "root" ? "Start" : d.label}
                    {d.evalGlyph ? ` ${d.evalGlyph}` : ""}
                  </text>
                </g>
              );
            })}
          </svg>
        </div>
      ) : (
        <div className="sb-cand-list">
          {state.candidateIds.map((candId, idx) => {
            const isCurCand = activeCandidateId === candId;
            const tag = candidateTag(idx);
            if (microscopeActive && !isCurCand) {
              const summary = buildCollapsedCandidateSummary({
                tag,
                nodes: state.nodes,
                candId,
                notationFormat,
                notationStyle,
                maskNotation: spec.visual.maskNotation,
              });
              return (
                <button
                  key={candId}
                  type="button"
                  className="sb-cand-collapsed"
                  data-testid={`cand-collapsed-${tag}`}
                  aria-label={summary.ariaLabel}
                  onClick={() => onSelectNode(candId)}
                >
                  <span className="letter" aria-hidden="true">
                    {summary.tag}
                  </span>
                  <span className="sb-cand-sum">
                    {summary.moveText ? (
                      <>
                        <span className="sb-cand-mv">{summary.moveText}</span>
                        <span className="sb-cand-dot" aria-hidden="true">
                          ·
                        </span>
                      </>
                    ) : null}
                    <span className="sb-cand-plies sb-num">
                      {summary.plyText}
                    </span>
                    {summary.verdictGlyph ? (
                      <>
                        <span className="sb-cand-dot" aria-hidden="true">
                          ·
                        </span>
                        <span className="sb-cand-ev sb-num">
                          {summary.verdictGlyph}
                        </span>
                      </>
                    ) : null}
                  </span>
                </button>
              );
            }
            return (
              <div
                key={candId}
                className={isCurCand ? "sb-cand cur" : "sb-cand"}
              >
                <span className="letter" aria-hidden="true">
                  {tag}
                </span>
                <TreeVariationFlow
                  nodes={state.nodes}
                  nodeId={candId}
                  notationFormat={notationFormat}
                  notationStyle={notationStyle}
                  maskNotation={spec.visual.maskNotation}
                  curNodeId={state.curNodeId}
                  rootSide={rootSide}
                  startMoveNum={startMoveNum}
                  onSelect={onSelectNode}
                />
              </div>
            );
          })}
        </div>
      )}

      {curNode && curNode.nodeId !== "root" ? (
        <div className="sb-here">
          {checkpointMode && spec.checkpointMode !== "NONE" ? (
            <div
              className="sb-qcard"
              role="group"
              aria-label={
                spec.checkpointMode === "VERIFIED_ANCHORS"
                  ? "Checkpoint"
                  : "Anchor"
              }
            >
              <div className="sb-here-head mb-0">
                <span>Which squares changed?</span>
                <span className="sb-num">{checkpointCount} saved</span>
              </div>
              <p className="sb-small muted">
                Tap squares on the board to mark what changed from the start
                position.
              </p>
              <div className="row-actions">
                <button
                  type="button"
                  className="b sm"
                  onClick={onToggleCheckpointMode}
                >
                  Done
                </button>
              </div>
            </div>
          ) : null}

          <div className="sb-here-head mb-0">
            <span>
              {curNode.children.length === 0
                ? "Verdict at the end of this line"
                : "Verdict for this position"}
            </span>
            {activeCandidateId &&
            state.candidateIds.length > 1 &&
            activeCandidateId !== committedCandId ? (
              <button
                type="button"
                className="wb-mini-btn"
                onClick={() => onTransferToRoot(activeCandidateId)}
              >
                Make main choice
              </button>
            ) : null}
          </div>

          <div className="sb-vscale" role="group" aria-label="Leaf assessment">
            <div className="sb-vscale-wrap">
              <div className="sb-vscale-track">
                {SCALE_VERDICTS.map((code) => {
                  const opt = EVAL_OPTIONS.find((e) => e.code === code)!;
                  const active = curNode.declaredEval === code;
                  return (
                    <button
                      key={code}
                      type="button"
                      className="sb-vbtn"
                      aria-pressed={active}
                      title={opt.label}
                      onClick={() =>
                        onDeclareEval(curNode.nodeId, active ? null : code)
                      }
                    >
                      <b>{opt.glyph}</b>
                      <span>{VERDICT_SHORT[code]}</span>
                    </button>
                  );
                })}
              </div>
            </div>
            {(() => {
              const opt = EVAL_OPTIONS.find((e) => e.code === "UNCLEAR")!;
              const active = curNode.declaredEval === "UNCLEAR";
              return (
                <button
                  type="button"
                  className="sb-vbtn unclear"
                  aria-pressed={active}
                  title={opt.label}
                  onClick={() =>
                    onDeclareEval(curNode.nodeId, active ? null : "UNCLEAR")
                  }
                >
                  <b>{opt.glyph}</b>
                  <span>{VERDICT_SHORT.UNCLEAR}</span>
                </button>
              );
            })()}
          </div>

          {noteOpen || curNode.note.trim().length > 0 ? (
            <textarea
              className="sb-notefield"
              aria-label="Note on this move"
              placeholder="A thought to keep with this move"
              maxLength={240}
              value={curNode.note}
              onChange={(e) => onSetNote(curNode.nodeId, e.target.value)}
            />
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
