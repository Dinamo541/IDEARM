import { ArrowLeft, Search } from "lucide-react";
import { useEffect, useState } from "react";

import type { KnowledgeEntry } from "../contract/generated/KnowledgeEntry";
import type { KnowledgeSearchResult } from "../contract/generated/KnowledgeSearchResult";
import { useT } from "../i18n";
import { EmptyState } from "../workbench/EmptyState";

export interface AcademicPanelProps {
  /** Searches the knowledge base. */
  search: (query: string) => Promise<KnowledgeSearchResult[]>;
  /** The entry being read; the search shows while there is none. */
  entry: KnowledgeEntry | null;
  /** Opens the entry with this id. */
  onOpen: (id: string) => void;
  /** Leaves the entry and returns to the search. */
  onBack: () => void;
}

const SEARCH_DELAY_MS = 200;

function EntryView({ entry, onOpen, onBack }: { entry: KnowledgeEntry } & Pick<AcademicPanelProps, "onOpen" | "onBack">) {
  const t = useT();
  return (
    <article className="knowledge-entry">
      <button className="button" onClick={onBack}>
        <ArrowLeft size={14} />
        {t("academic.back")}
      </button>
      <h2 className="result-title">
        <span className="mono">{entry.title}</span>
        <span className={`badge kind-${entry.kind}`}>{entry.kind}</span>
      </h2>
      <p className="result-subtitle">{entry.subtitle}</p>
      <p>{entry.summary}</p>
      {entry.sections.map((section) => (
        <section key={section.title}>
          <div className="section-title">{section.title}</div>
          {section.code ? <pre className="mono">{section.text}</pre> : <p>{section.text}</p>}
        </section>
      ))}
      {entry.related.length > 0 && (
        <section>
          <div className="section-title">{t("academic.related")}</div>
          <div className="flags">
            {entry.related.map((link) => (
              <button key={link.id} className="button mono" onClick={() => onOpen(link.id)}>
                {link.title}
              </button>
            ))}
          </div>
        </section>
      )}
    </article>
  );
}

/** The Academic Center: searches the knowledge base and shows the entry that was opened. */
export function AcademicPanel({ search, entry, onOpen, onBack }: AcademicPanelProps) {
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

  if (entry) return <EntryView entry={entry} onOpen={onOpen} onBack={onBack} />;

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
              <button className="result-row" onClick={() => onOpen(result.id)}>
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
