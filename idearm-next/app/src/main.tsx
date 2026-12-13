import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { reportPresented } from "./state/startupPaint";
import { useWorkbench } from "./state/store";

reportPresented();

// Until the last session is back, the workbench shows placeholders where the project and its files go.
useWorkbench.setState({ starting: true });

// The first draw replaces the skeleton that index.html put in the root.
ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
