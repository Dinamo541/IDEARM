import { useEffect, useState } from "react";

import { api } from "./contract/api";
import type { AppInfo } from "./contract/generated/AppInfo";

// Placeholder shell that proves the React → Tauri → Rust path. The workbench replaces it.
function App() {
  const [info, setInfo] = useState<AppInfo | null>(null);

  useEffect(() => {
    api.appInfo().then(setInfo).catch(console.error);
  }, []);

  return <main>{info ? `${info.name} ${info.version}` : "…"}</main>;
}

export default App;
