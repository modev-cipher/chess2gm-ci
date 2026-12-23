import React from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import {
  applyBoardAndMotionPrefs,
  loadWorkbenchPrefs,
} from "./features/capture/localStore";
import { isDemoOn } from "./lib/demoMode";
import { followHistory } from "./lib/router";
import { initTheme } from "./lib/theme";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/primitives.css";
import "./styles/board.css";
import "./styles/light.css";
import "./styles/cohesion.css";
import "./styles/controls.css";
import "./styles/layout.css";
import "./styles/still-board.css";
import "./styles/workbench.css";
import "./styles/screens.css";
import "./styles/progress.css";
import "./styles/settings.css";
import "./styles/about.css";
import "./styles/motion.css";

initTheme();
followHistory();
applyBoardAndMotionPrefs(loadWorkbenchPrefs());

const initialParams = new URLSearchParams(window.location.search);
if (
  initialParams.get("fixture") === "1" ||
  initialParams.get("shell") === "legacy" ||
  window.location.pathname.startsWith("/dev/")
) {
  await import("./style.css");
}

if (import.meta.env.DEV && isDemoOn()) {
  const { installDemo } = await import("./dev/demo");
  installDemo();
}

const root = document.getElementById("root");
if (!root) throw new Error("Missing app root");
createRoot(root).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
