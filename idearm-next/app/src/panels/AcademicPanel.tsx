import { Search } from "lucide-react";
import { useEffect, useState } from "react";

import type { KnowledgeSearchResult } from "../contract/generated/KnowledgeSearchResult";
import { useT } from "../i18n";
import { EmptyState } from "../workbench/EmptyState";

export interface AcademicPanelProps {
  /** Searches the knowledge base. */
  search: (query: string) => Promise<KnowledgeSearchResult[]>;
  onOpen?: (result: KnowledgeSearchResult) => void;
}

const SEARCH_DELAY_MS = 200;

/** Entry point of the Academic Center: searches the knowledge base. Opening an entry comes with its backend. */
export function AcademicPanel({ search, onOpen }: AcademicPanelProps) {
  const t = useT();
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<KnowledgeSearchResult[] | null>(null);

  useEffect(() => {
    if (!query.trim()) return setResults(null);
    let current = true;
    const timer = window.setTimeout(() => {
      search(query).then(
        (found) => current && setResults(found),
        () => current && setResults([]),
      );
    }, SEARCH_DELAY_MS);
    return () => {
      current = false;
      window.clearTimeout(timer);
    };
  }, [query, search]);

  return (
    <>
      <label className="search-field">
        <Search size={14} />
        <input
          value={query}
          placeholder={t("academic.search")}
          aria-label={t("academic.search")}
          onChange={(event) => setQuery(event.target.value)}
        />
      </label>
      {results === null ? (
        <EmptyState title={t("academic.empty")} />
      ) : results.length === 0 ? (
        <EmptyState title={t("editor.noMatches")} />
      ) : (
        <ul className="result-list">
          {results.map((result) => (
            <li key={result.id}>
              <button className="result-row" onClick={() => onOpen?.(result)}>
                <span className="result-title">
                  <span className="mono">{result.title}</span>
                  <span className={`badge kind-${result.kind}`}>{result.kind}</span>
                </span>
                <span className="result-subtitle">{result.subtitle}</span>
                <span className="result-summary">{result.summary}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}
