import { useMemo, useState } from "react";
import { EvidenceModeSchema, type EvidenceMode } from "@chess2gm/contracts";
import type { BoardOrientation } from "../board/board.types";
import { WebFeedbackAdapter } from "../../platform/feedback";
import { LocalStoragePreferences } from "../../platform/preferences";
import { EntryLayer } from "./EntryLayer";
import { ASSISTANCE_MODES, MODE_LABELS } from "./visual.policy";

interface PresetPosition {
  readonly id: string;
  readonly label: string;
  readonly fen: string;
}

const PRESETS: readonly PresetPosition[] = [
  {
    id: "start",
    label: "Starting position",
    fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
  },
  {
    id: "castling",
    label: "Castling",
    fen: "4k3/8/8/8/8/8/8/4K2R w K - 0 1",
  },
  {
    id: "en-passant",
    label: "En passant",
    fen: "k7/8/8/3pP3/8/8/8/4K3 w - d6 0 2",
  },
  {
    id: "promotion",
    label: "Promotion",
    fen: "4k3/P7/8/8/8/8/8/4K3 w - - 0 1",
  },
  {
    id: "disambiguation",
    label: "Disambiguation",
    fen: "4k3/8/8/8/8/8/1N3N2/4K3 w - - 0 1",
  },
  {
    id: "pin",
    label: "Pinned rook",
    fen: "k3r3/8/8/8/8/8/4R3/4K3 w - - 0 1",
  },
];

const MODES: ReadonlyArray<{
  readonly id: EvidenceMode;
  readonly label: string;
}> = ASSISTANCE_MODES.map((id) => ({ id, label: MODE_LABELS[id] }));

function readInitialQuery(): {
  readonly mode: EvidenceMode;
  readonly presetId: string;
} {
  if (typeof window === "undefined") {
    return { mode: "GUIDED", presetId: "start" };
  }
  const params = new URLSearchParams(window.location.search);
  const parsedMode = EvidenceModeSchema.safeParse(params.get("mode"));
  const mode: EvidenceMode = parsedMode.success ? parsedMode.data : "GUIDED";
  const rawPreset = params.get("preset") ?? "start";
  const presetId = PRESETS.some((p) => p.id === rawPreset)
    ? rawPreset
    : "start";
  return { mode, presetId };
}

export function CapturePreviewPage() {
  const initial = useMemo(() => readInitialQuery(), []);
  const [mode, setMode] = useState<EvidenceMode>(initial.mode);
  const [presetId, setPresetId] = useState<string>(initial.presetId);
  const [orientation, setOrientation] = useState<BoardOrientation>("white");

  const feedback = useMemo(
    () =>
      new WebFeedbackAdapter({ preferences: new LocalStoragePreferences() }),
    [],
  );

  const activePreset = useMemo(
    () => PRESETS.find((p) => p.id === presetId) ?? PRESETS[0]!,
    [presetId],
  );

  return (
    <section className="page-section" aria-labelledby="capture-preview-heading">
      <div className="page-header">
        <h1 id="capture-preview-heading">Mental capture workbench</h1>
        <p className="page-lead">
          Fixed-root board capture across Guided, Standard, and Strict OTB
          modes.
        </p>
      </div>

      <div className="capture-toolbar">
        <fieldset className="control-group">
          <legend>Mode</legend>
          <div className="control-row">
            {MODES.map((item) => (
              <button
                key={item.id}
                type="button"
                className="control-btn"
                aria-pressed={mode === item.id}
                data-mode-option={item.id}
                onClick={() => setMode(item.id)}
              >
                {item.label}
              </button>
            ))}
          </div>
        </fieldset>

        <fieldset className="control-group">
          <legend>Position preset</legend>
          <div className="control-row">
            {PRESETS.map((preset) => (
              <button
                key={preset.id}
                type="button"
                className="control-btn"
                aria-pressed={presetId === preset.id}
                data-preset-option={preset.id}
                onClick={() => setPresetId(preset.id)}
              >
                {preset.label}
              </button>
            ))}
          </div>
        </fieldset>

        <fieldset className="control-group">
          <legend>Orientation</legend>
          <div className="control-row">
            {(["white", "black"] as const).map((side) => (
              <button
                key={side}
                type="button"
                className="control-btn"
                aria-pressed={orientation === side}
                onClick={() => setOrientation(side)}
              >
                {side[0]!.toUpperCase() + side.slice(1)}
              </button>
            ))}
          </div>
        </fieldset>
      </div>

      <EntryLayer
        key={`${mode}:${activePreset.id}`}
        rootFen={activePreset.fen}
        mode={mode}
        orientation={orientation}
        feedback={feedback}
      />
    </section>
  );
}
