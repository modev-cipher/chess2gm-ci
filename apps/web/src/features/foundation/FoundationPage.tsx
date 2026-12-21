import { useEffect, useState } from "react";
import { HealthResponseSchema } from "@chess2gm/contracts";
import { Link } from "../../app/RouterContext";

const modes = [
  {
    id: "GUIDED",
    name: "Guided",
    description:
      "Build your calculation with legal input and verified checkpoints.",
  },
  {
    id: "STANDARD",
    name: "Standard",
    description:
      "Explore with minimal visual assistance. Review your checkpoints afterward.",
  },
  {
    id: "STRICT_OTB",
    name: "Strict OTB",
    description:
      "Record explicit coordinates, without legal hints or interruptions.",
  },
] as const;

const back = ["r", "n", "b", "q", "k", "b", "n", "r"];
const glyph: Record<string, string> = {
  wk: "♔",
  wq: "♕",
  wr: "♖",
  wb: "♗",
  wn: "♘",
  wp: "♙",
  bk: "♚",
  bq: "♛",
  br: "♜",
  bb: "♝",
  bn: "♞",
  bp: "♟",
};

export function FoundationPage() {
  const [mode, setMode] = useState<(typeof modes)[number]["id"]>("STANDARD");
  const [connection, setConnection] = useState<
    "connecting" | "connected" | "offline"
  >("connecting");

  useEffect(() => {
    let active = true;
    const controller = new AbortController();
    const timeout = setTimeout(() => controller.abort(), 3000);
    const base = import.meta.env.VITE_API_BASE_URL ?? "/api";
    void fetch(`${base}/health/live`, { signal: controller.signal })
      .then(async (response) => {
        if (!response.ok) throw new Error("API unavailable");
        HealthResponseSchema.parse(await response.json());
        if (active) setConnection("connected");
      })
      .catch(() => {
        if (active) setConnection("offline");
      })
      .finally(() => clearTimeout(timeout));
    return () => {
      active = false;
      clearTimeout(timeout);
      controller.abort();
    };
  }, []);

  return (
    <div className="foundation-page">
      <header className="foundation-header">
        <Link to="/" className="foundation-brand">
          <span aria-hidden="true">♞</span> chess2gm
        </Link>
        <span className="eyebrow">CALCULATION PRACTICE</span>
      </header>
      <div className="foundation-body">
        <section className="intro">
          <p className="eyebrow accent">SEE FURTHER. DECIDE BETTER.</p>
          <h1>
            Your next move
            <br />
            starts in your mind.
          </h1>
          <p>
            Keep the board still. Explore candidates, follow the opponent’s
            resources, and make your decision.
          </p>
        </section>
        <div className="workspace">
          <section className="board-section" aria-label="Root position">
            <div className="board-heading">
              <span>Starting position</span>
              <span className="subtle">White to move</span>
            </div>
            <div
              className="foundation-board"
              role="img"
              aria-label="Standard chess starting position. White pieces on ranks one and two; black pieces on ranks seven and eight."
            >
              {Array.from({ length: 64 }, (_, index) => {
                const rank = 8 - Math.floor(index / 8);
                const file = index % 8;
                const key =
                  rank === 8
                    ? "b" + back[file]
                    : rank === 7
                      ? "bp"
                      : rank === 2
                        ? "wp"
                        : rank === 1
                          ? "w" + back[file]
                          : "";
                return (
                  <div
                    key={index}
                    className={`square ${(Math.floor(index / 8) + file) % 2 ? "dark" : "light"}`}
                    aria-hidden="true"
                  >
                    <span
                      className={
                        key.startsWith("w") ? "white-piece" : "black-piece"
                      }
                    >
                      {glyph[key] ?? ""}
                    </span>
                    {file === 0 && <small className="rank">{rank}</small>}
                    {rank === 1 && (
                      <small className="file">{"abcdefgh"[file]}</small>
                    )}
                  </div>
                );
              })}
            </div>
            <p className="board-caption">
              The visible position stays fixed during mental calculation.
            </p>
          </section>
          <aside>
            <fieldset>
              <legend>Choose your assistance</legend>
              <p className="subtle">
                Your practice mode stays consistent throughout a position.
              </p>
              {modes.map((item) => (
                <label
                  key={item.id}
                  className={`mode-card ${mode === item.id ? "selected" : ""}`}
                >
                  <input
                    type="radio"
                    name="mode"
                    value={item.id}
                    checked={mode === item.id}
                    onChange={() => setMode(item.id)}
                  />
                  <span>
                    <strong>{item.name}</strong>
                    <small>{item.description}</small>
                  </span>
                </label>
              ))}
            </fieldset>
            <div className="foundation-note">
              <span className="eyebrow">WORKSPACE PREVIEW</span>
              <p>
                The board and mode layout are ready for UI iteration. Analysis
                capture and review are being connected.
              </p>
            </div>
          </aside>
        </div>
        <footer className="foundation-footer">
          <span>Train the calculation. Preserve the thinking.</span>
          <span role="status">
            {connection === "connected"
              ? "Connection available"
              : connection === "offline"
                ? "Connection unavailable"
                : "Connecting…"}
          </span>
        </footer>
      </div>
    </div>
  );
}
