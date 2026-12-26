import { useEffect } from "react";

import { AcademicView } from "../academic/AcademicView";
import { center, useAcademic } from "../academic/store";
import { openExample } from "../state/actions";
import { useWorkbench } from "../state/store";

/**
 * The Academic Center: the knowledge base layer by layer under one set of filters, a search across every
 * layer, the entry that was opened and the sources behind it all.
 */
export function AcademicPanel() {
  const state = useAcademic();
  const locale = useWorkbench((workbench) => workbench.locale);

  useEffect(() => {
    const { catalog, results } = useAcademic.getState();
    if (!catalog && !results) void center.refresh();
  }, []);

  return (
    <AcademicView
      state={state}
      locale={locale}
      center={center}
      onCopy={(text) => void navigator.clipboard?.writeText(text)}
      onOpenExample={(name, code) => void openExample(name, code)}
    />
  );
}
