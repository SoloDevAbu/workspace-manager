import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./style.css";

createRoot(document.getElementById("root")!, {
  onUncaughtError() {
    document.getElementById("root")!.textContent =
      "Unable to display Workspace Manager. Please reopen the app.";
  },
}).render(<App />);
