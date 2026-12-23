import React from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import {
  applyBoardAndMotionPrefs,
  loadWorkbenchPrefs,
} from "./features/capture/localStore";
import { initTheme } from "./lib/theme";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/primitives.css";
import "./styles/board.css";
import "./styles/cohesion.css";
import "./styles/still-board.css";
import "./styles/workbench.css";
import "./styles/screens.css";
import "./styles/progress.css";
import "./styles/settings.css";
import "./styles/about.css";

initTheme();
applyBoardAndMotionPrefs(loadWorkbenchPrefs());

const initialParams = new URLSearchParams(window.location.search);
if (
  initialParams.get("fixture") === "1" ||
  initialParams.get("shell") === "legacy" ||
  window.location.pathname.startsWith("/dev/")
) {
  await import("./style.css");
}

const root = document.getElementById("root");
if (!root) throw new Error("Missing app root");
createRoot(root).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
