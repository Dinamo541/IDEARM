// Placeholders shown inside the workbench while the last session comes back, so the Explorer and the editor
// do not say "nothing is open" for the moment before the project and its files return. The drawing is that
// of the skeleton index.html shows before the workbench exists (styles/skeleton.css).
const bars = (count: number) => Array.from({ length: count }, (_, index) => <i key={index} />);

export const ExplorerSkeleton = () => (
  <div className="skeleton-rows" aria-hidden>
    {bars(7)}
  </div>
);

export const EditorSkeleton = () => (
  <div className="skeleton-rows lines" aria-hidden>
    {bars(8)}
  </div>
);
