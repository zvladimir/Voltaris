import React from "react";
import ReactDOM from "react-dom/client";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "@xyflow/react/dist/style.css";
import "./i18n";
import "./settings";
import "./styles.css";
import "./panels.css";
import App from "./App";
import HelpPage from "./HelpPage";
import RootGuard from "./RootGuard";
import { installDiag } from "./diag";
import { installNativePinch, installNoPageZoom } from "./zoom";

// The help has a window of its own, which loads this same page: the label of the window says
// which one it is. Opened in a plain browser, it is a tab with `#help` instead.
const help = location.hash === "#help" ||
  (isTauri() && getCurrentWindow().label === "help");

if (!help) {
  installDiag();
  installNoPageZoom();
  installNativePinch();
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    {help ? <HelpPage /> : (
      <RootGuard>
        <App />
      </RootGuard>
    )}
  </React.StrictMode>,
);
