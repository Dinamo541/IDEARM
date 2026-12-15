// What the Academic Center shows for a state: the lists with their filters, an entry, or the sources page.
// These components only read their props, so a test renders them without a store or a backend.
import { ArrowLeft, ArrowRight, Check, Copy, FolderPlus, Home, Library, RotateCcw, Search, X } from "lucide-react";
import { useEffect, useState, type KeyboardEvent, type ReactNode } from "react";

import { strokeOf } from "../commands/registry";

import type { KnowledgeEntry } from "../contract/generated/KnowledgeEntry";
import type { KnowledgeItem } from "../contract/generated/KnowledgeItem";
import type { KnowledgeSearchResult } from "../contract/generated/KnowledgeSearchResult";
import type { KnowledgeSource } from "../contract/generated/KnowledgeSource";
import type { ReferenceWork } from "../contract/generated/ReferenceWork";
import { translate, type Locale, type MessageKey } from "../i18n";
import en from "../i18n/en.json";
import {
  BACKENDS,
  BITNESS,
  CPUS,
  DIALECTS,
  LAYERS,
  SEARCH_LIMIT,
  canGoBack,
  centerKeyAction,
  canGoForward,
  facetField,
  facetOf,
  isFilterActive,
  isSearching,
  type Center,
  type CenterState,
  type Layer,
} from "./center";
import "./academic.css";

export interface AcademicViewProps {
  state: CenterState;
  locale: Locale;
  center: Center;
  /** Puts a text on the clipboard. */
  onCopy?: (text: string) => void;
  /** Makes a project named `name` out of the code of an example and opens it. */
  onOpenExample?: (name: string, code: string) => void;
}

type Text = (key: MessageKey, ...args: Array<string | number>) => string;

/** The text of a code the backend sends, such as a section kind; the code itself when the bundles lack it. */
function coded(locale: Locale, prefix: string, code: string, ...args: Array<string | number>): string {
  const key = `${prefix}.${code}`;
  return key in en ? translate(locale, key as MessageKey, ...args) : code;
}

const FACET_LABEL: Record<string, MessageKey> = {
  category: "academic.filter.category",
  registerGroup: "academic.filter.registerGroup",
  syntaxClass: "academic.filter.syntaxClass",
};

/** How many entries a list has, in the words of its layer. A search that fills its limit has more. */
function countText(t: Text, state: CenterState): string {
  const found = state.results?.length ?? 0;
  if (isSearching(state)) return t(found >= SEARCH_LIMIT ? "academic.count.capped" : "academic.count.results", found);
  return t(`academic.count.${state.layer}`, state.catalog?.items.length ?? 0);
}

/** What places a result in its layer: its subtitle, and the text of the code that follows it. */
function placeText(locale: Locale, result: KnowledgeSearchResult): string {
  const [prefix, code] = result.subtitleCode?.split(".") ?? [];
  return [result.subtitle, code ? coded(locale, `academic.${prefix}`, code) : ""].filter(Boolean).join(" · ");
}

function Toolbar({ state, t, center }: { state: CenterState; t: Text; center: Center }) {
  const button = (label: MessageKey, icon: ReactNode, run: () => void, enabled = true, active = false) => (
    <button className={`icon-button${active ? " active" : ""}`} title={t(label)} aria-label={t(label)} disabled={!enabled} onClick={run}>
      {icon}
    </button>
  );
  return (
    <div className="academic-toolbar">
      {button("academic.nav.back", <ArrowLeft size={15} />, () => void center.back(), canGoBack(state))}
      {button("academic.nav.forward", <ArrowRight size={15} />, () => void center.forward(), canGoForward(state))}
      {button("academic.nav.home", <Home size={15} />, () => void center.home())}
      <span className="academic-toolbar-space" />
      {button("academic.sources.open", <Library size={15} />, () => void center.showSources(), true, state.page === "sources")}
    </div>
  );
}

function Filters({ state, t, center }: { state: CenterState; t: Text; center: Center }) {
  const { filter, layer, catalog } = state;
  const field = facetField(layer);
  const facets = catalog?.facets ?? [];
  return (
    <div className="academic-filters">
      <label>
        <span>{t("academic.filter.architecture")}</span>
        <select value={filter.bitness} onChange={(event) => void center.setBitness(Number(event.target.value))}>
          {BITNESS.map((bits) => (
            <option key={bits} value={bits}>
              {t(`academic.bitness.${bits === 0 ? "all" : bits}`)}
            </option>
          ))}
        </select>
      </label>
      <label>
        <span>{t("academic.filter.cpu")}</span>
        <select value={filter.cpu ?? ""} onChange={(event) => void center.setCpu(event.target.value || null)}>
          <option value="">{t("academic.filter.allCpus")}</option>
          {CPUS.map((cpu) => (
            <option key={cpu} value={cpu}>
              {cpu}
            </option>
          ))}
        </select>
      </label>
      <label>
        <span>{t("academic.filter.dialect")}</span>
        <select value={filter.dialect} onChange={(event) => void center.setDialect(event.target.value)}>
          {DIALECTS.map((dialect) => (
            <option key={dialect} value={dialect}>
              {dialect === "COMMON" ? t("academic.filter.allDialects") : dialect}
            </option>
          ))}
        </select>
      </label>
      <label>
        <span>{t("academic.filter.backend")}</span>
        <select value={filter.backend ?? ""} onChange={(event) => void center.setBackend(event.target.value || null)}>
          <option value="">{t("academic.filter.allBackends")}</option>
          {BACKENDS.map((backend) => (
            <option key={backend} value={backend}>
              {t(`academic.backend.${backend}`)}
            </option>
          ))}
        </select>
      </label>
      {field && !isSearching(state) && (
        <label>
          <span>{t(FACET_LABEL[field])}</span>
          <select value={facetOf(filter, layer) ?? ""} onChange={(event) => void center.setFacet(event.target.value || null)}>
            <option value="">{t(`academic.filter.all.${field}`, catalog?.total ?? 0)}</option>
            {facets.map((facet) => (
              <option key={facet.value} value={facet.value}>
                {facet.label}
              </option>
            ))}
          </select>
        </label>
      )}
      <div className="academic-filter-foot">
        <span className="academic-count">{countText(t, state)}</span>
        {isFilterActive(filter) && (
          <button className="button academic-reset" onClick={() => void center.resetFilters()}>
            <RotateCcw size={12} />
            {t("academic.filter.reset")}
          </button>
        )}
      </div>
    </div>
  );
}

function ResultList({ items, searching, locale, t, center }: { items: KnowledgeSearchResult[]; searching: boolean; locale: Locale; t: Text; center: Center }) {
  if (items.length === 0) return <p className="academic-empty">{t("academic.noMatches")}</p>;
  return (
    <ul className="result-list">
      {items.map((result) => (
        <li key={result.id}>
          <button className="result-row" onClick={() => void center.open(result.id)}>
            <span className="result-title">
              <span className="mono">{result.title}</span>
              {searching && <span className={`badge kind-${result.kind}`}>{coded(locale, "academic.kind", result.kind)}</span>}
            </span>
            <span className="result-subtitle">{placeText(locale, result)}</span>
            <span className="result-summary">{result.summary}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}

function Browse({ state, locale, t, center }: { state: CenterState; locale: Locale; t: Text; center: Center }) {
  const searching = isSearching(state);
  const items = searching ? state.results : (state.catalog?.items ?? null);
  return (
    <>
      <label className="search-field">
        <Search size={14} />
        <input
          value={state.filter.query}
          placeholder={t("academic.search")}
          aria-label={t("academic.search")}
          onChange={(event) => void center.setQuery(event.target.value)}
        />
        {state.filter.query !== "" && (
          <button className="icon-button" title={t("academic.search.clear")} aria-label={t("academic.search.clear")} onClick={() => void center.setQuery("")}>
            <X size={13} />
          </button>
        )}
      </label>
      <Filters state={state} t={t} center={center} />
      {!searching && (
        <div className="academic-layers" role="tablist" aria-label={t("academic.layers")}>
          {LAYERS.map((layer: Layer) => (
            <button
              key={layer}
              role="tab"
              aria-selected={layer === state.layer}
              className={layer === state.layer ? "active" : ""}
              onClick={() => void center.selectLayer(layer)}
            >
              {t(`academic.layer.${layer}`)}
            </button>
          ))}
        </div>
      )}
      {state.notFound && <p className="academic-notice">{t("academic.notFound", state.notFound)}</p>}
      {items && <ResultList items={items} searching={searching} locale={locale} t={t} center={center} />}
    </>
  );
}

// ---- An entry ----

interface EntryProps {
  locale: Locale;
  t: Text;
  center: Center;
  onCopy?: (text: string) => void;
  /** Opens the code of an example of this entry as a project. */
  onOpenExample?: (code: string) => void;
}

/** How long the copy button says that it copied. */
const COPIED_FOR = 2000;

function CopyButton({ text, t, onCopy }: { text: string; t: Text; onCopy: (text: string) => void }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), COPIED_FOR);
    return () => clearTimeout(timer);
  }, [copied]);
  return (
    <button
      className="button"
      onClick={() => {
        onCopy(text);
        setCopied(true);
      }}
    >
      {copied ? <Check size={12} /> : <Copy size={12} />}
      <span aria-live="polite">{t(copied ? "academic.example.copied" : "academic.example.copy")}</span>
    </button>
  );
}

function Badge({ badge, kind, locale, t, center }: { badge: KnowledgeItem; kind: string } & EntryProps) {
  const chip = (text: string, narrow?: () => void, title?: string, tone = "") =>
    narrow ? (
      <button className={`academic-chip clickable ${tone}`} title={title ?? t("academic.badge.filter")} onClick={narrow}>
        {text}
      </button>
    ) : (
      <span className={`academic-chip ${tone}`} title={title}>
        {text}
      </span>
    );
  switch (badge.tag) {
    case "category":
      return chip(badge.label, () => void center.narrow({ category: badge.value }));
    case "registerGroup":
      return chip(badge.label, () => void center.narrow({ registerGroup: badge.value }));
    case "syntaxClass":
      return chip(badge.label, () => void center.narrow({ syntaxClass: badge.value }));
    case "dialect":
      return chip(badge.label, () => void center.narrow({ dialect: badge.value }));
    case "bitness": {
      const valid = badge.text === "valid";
      const text = `${t("academic.badge.bits", badge.value)} ${valid ? "✓" : "✗"}`;
      const title = t(valid ? "academic.compat.valid" : "academic.compat.invalid", badge.value);
      return chip(text, valid ? () => void center.narrow({ bitness: Number(badge.value) }) : undefined, title, valid ? "" : "invalid");
    }
    case "cpu":
      // A coprocessor is not a CPU the filter offers.
      return chip(t("academic.badge.cpu", badge.label), (CPUS as readonly string[]).includes(badge.label) ? () => void center.narrow({ cpu: badge.label }) : undefined);
    case "environment":
      return chip(`${badge.label} · ${coded(locale, "academic.vectorStatus", badge.value)}`);
    case "topic":
      return chip(coded(locale, "academic.topic", badge.value));
    case "level":
      return chip(coded(locale, "academic.level", badge.value));
    case "assemblable":
      return chip(t(badge.value === "code" ? "academic.assemblable.code" : "academic.assemblable.notation"), undefined, undefined, badge.value === "code" ? "" : "invalid");
    default:
      return chip(badge.label || kind);
  }
}

function Item({ item, section, ...props }: { item: KnowledgeItem; section: string } & EntryProps) {
  const { locale, t, center, onCopy, onOpenExample } = props;
  const children = item.items.map((child, index) => <Item key={index} item={child} section={section} {...props} />);
  switch (item.tag) {
    case "text":
      return <p>{item.text}</p>;
    case "code":
      return (
        <div className="academic-code">
          <pre className="mono">{item.text}</pre>
          {section === "example" && (onCopy || onOpenExample) && (
            <div className="academic-code-actions">
              {onCopy && <CopyButton text={item.text} t={t} onCopy={onCopy} />}
              {onOpenExample && (
                <button className="button" title={t("academic.example.open.hint")} onClick={() => onOpenExample(item.text)}>
                  <FolderPlus size={12} />
                  {t("academic.example.open")}
                </button>
              )}
            </div>
          )}
        </div>
      );
    case "flag":
      return (
        <span className={`academic-flag effect-${item.value.toLowerCase()}`} title={`${coded(locale, "academic.flag.full", item.label)}\n${coded(locale, "academic.flag.effect", item.value)}`}>
          <span className="mono">{item.label}</span>
          <span className="mono">{item.text}</span>
        </span>
      );
    case "form": {
      const explicit = item.items.filter((child) => child.tag === "operand");
      const implicit = item.items.filter((child) => child.tag === "implicit");
      const operands = (caption: MessageKey, list: KnowledgeItem[]) =>
        list.length > 0 && (
          <>
            <div className="academic-caption">{t(caption)}</div>
            <ul>
              {list.map((operand, index) => (
                <li key={index}>
                  <span className="mono">{operand.label}</span>{" "}
                  <span className="academic-muted">{[coded(locale, "academic.access", operand.value), operand.text].filter(Boolean).join(": ")}</span>
                </li>
              ))}
            </ul>
          </>
        );
      return (
        <div className="academic-card">
          <div className="mono academic-card-title">{item.label}</div>
          <div className="academic-muted">{t("academic.badge.cpu", item.text)}</div>
          {operands("academic.form.operands", explicit)}
          {operands("academic.form.implicit", implicit)}
        </div>
      );
    }
    case "exercise":
      return (
        <div className="academic-card">
          <div className="mono academic-card-title">{item.label}</div>
          {children}
        </div>
      );
    case "solution":
      return (
        <details className="academic-solution">
          <summary>{t("academic.exercise.solution")}</summary>
          {children}
        </details>
      );
    case "caveat":
      return <p className="academic-caveat">{t("academic.availability.emulator", item.text)}</p>;
    default: {
      // A row: a name in the fixed-width face, which opens an entry when it has a link, and what it means.
      const current = item.value === "current";
      const status = section === "availability" && item.value ? coded(locale, "academic.availability", item.value) : "";
      return (
        <div className="academic-row">
          {item.link ? (
            <button className="button mono" onClick={() => void center.open(item.link!)}>
              {item.label}
            </button>
          ) : (
            <button className={`button mono${current ? " current" : " plain"}`} disabled>
              {item.label}
            </button>
          )}
          <span>
            {[status, item.text].filter(Boolean).join(" — ")}
            {current && <span className="academic-here"> {t("academic.register.current")}</span>}
          </span>
        </div>
      );
    }
  }
}

/**
 * The work, the section and the page of a source, as far as the citation and the reference list give them;
 * then how far the reference list says the work was consulted, and whether the link to it is an inference.
 */
function SourceLine({ source, locale, t }: { source: KnowledgeSource; locale: Locale; t: Text }) {
  const parts = [source.work, source.section, source.page && t("academic.source.page", source.page), source.detail].filter(Boolean);
  return (
    <li>
      {parts.length > 0 && <span>{parts.join(" · ")}</span>}
      {source.status && <span className={`academic-chip status-${source.status}`}>{coded(locale, "academic.sources.status", source.status)}</span>}
      {source.inferred && <span className="academic-muted">{t("academic.sources.inferred")}</span>}
      <span className="mono academic-citation">{source.citation}</span>
    </li>
  );
}

function EntryView({ entry, ...props }: { entry: KnowledgeEntry } & EntryProps) {
  const { locale, t, center } = props;
  return (
    <article className="knowledge-entry academic-entry">
      <button className="button" onClick={center.showLists}>
        <ArrowLeft size={14} />
        {t("academic.back")}
      </button>
      <h2 className="result-title">
        <span className="mono">{entry.title}</span>
        <span className={`badge kind-${entry.kind}`}>{coded(locale, "academic.kind", entry.kind)}</span>
      </h2>
      <div className="academic-chips">
        {entry.badges.map((badge, index) => (
          <Badge key={index} badge={badge} kind={entry.kind} {...props} />
        ))}
      </div>
      <p className="academic-summary">{entry.summary}</p>
      {entry.sections.map((section) => (
        <section key={section.kind} className={`academic-section section-${section.kind}`}>
          <div className="section-title">{coded(locale, "academic.section", section.kind)}</div>
          {section.kind === "flags" && section.items.length === 0 && <p className="academic-muted">{t("academic.flags.none")}</p>}
          <div className="academic-items">
            {section.items.map((item, index) => (
              <Item key={index} item={item} section={section.kind} {...props} />
            ))}
          </div>
          {section.kind === "flags" && section.items.length > 0 && <p className="academic-muted">{t("academic.flags.legend")}</p>}
          {section.kind === "syntax" && <p className="academic-muted">{t("academic.syntax.legend")}</p>}
          {section.kind === "registerFamily" && <p className="academic-muted">{t("academic.register.familyHint")}</p>}
        </section>
      ))}
      {entry.related.length > 0 && (
        <section className="academic-section">
          <div className="section-title">{t("academic.related")}</div>
          <div className="academic-chips">
            {entry.related.map((link) => (
              <button key={link.id} className="button mono" onClick={() => void center.open(link.id)}>
                {link.title}
              </button>
            ))}
          </div>
        </section>
      )}
      <section className="academic-section academic-sources">
        <div className="section-title">{t("academic.sources.title")}</div>
        {entry.sources.length === 0 ? (
          <p className="academic-muted">{t("academic.sources.none")}</p>
        ) : (
          <ul>
            {entry.sources.map((source, index) => (
              <SourceLine key={index} source={source} locale={locale} t={t} />
            ))}
          </ul>
        )}
        <button className="button" onClick={() => void center.showSources()}>
          <Library size={12} />
          {t("academic.sources.all")}
        </button>
      </section>
    </article>
  );
}

// ---- About → Sources ----

function Work({ work, locale, t }: { work: ReferenceWork; locale: Locale; t: Text }) {
  const datum = (label: MessageKey, value: string) =>
    value !== "" && (
      <div className="academic-datum">
        <span className="academic-muted">{t(label)}</span> <span>{value}</span>
      </div>
    );
  return (
    <li className="academic-card academic-work">
      <div className="academic-card-title">{work.title || work.key}</div>
      {work.status && <span className={`academic-chip status-${work.status}`}>{coded(locale, "academic.sources.status", work.status)}</span>}
      {datum("academic.sources.note", work.note)}
      {datum("academic.sources.author", work.author)}
      {datum("academic.sources.originalTitle", work.originalTitle)}
      {datum("academic.sources.edition", work.edition)}
      {datum("academic.sources.pages", work.pages)}
      {datum("academic.sources.revision", work.revision)}
      {datum("academic.sources.url", work.url)}
      {work.annexSection && datum("academic.sources.annex", work.annexSection)}
      {work.inferred && <div className="academic-muted">{t("academic.sources.inferred")}</div>}
      {work.citationCount > 0 ? (
        <details>
          <summary>{t("academic.sources.cited", work.citationCount)}</summary>
          <ul className="mono academic-citations">
            {work.citations.map((citation) => (
              <li key={citation}>{citation}</li>
            ))}
          </ul>
        </details>
      ) : (
        <div className="academic-muted">{t("academic.sources.notCited")}</div>
      )}
    </li>
  );
}

function SourcesPage({ works, locale, t, center }: { works: ReferenceWork[] | null; locale: Locale; t: Text; center: Center }) {
  const recorded = works?.filter((work) => work.annexSection !== null) ?? [];
  const cited = works?.filter((work) => work.annexSection === null) ?? [];
  const list = (title: MessageKey, hint: MessageKey, group: ReferenceWork[]) => (
    <section className="academic-section">
      <div className="section-title">{t(title)}</div>
      <p className="academic-muted">{t(hint)}</p>
      <ul className="academic-works">
        {group.map((work) => (
          <Work key={work.key} work={work} locale={locale} t={t} />
        ))}
      </ul>
    </section>
  );
  return (
    <article className="knowledge-entry academic-entry">
      <button className="button" onClick={center.showLists}>
        <ArrowLeft size={14} />
        {t("academic.back")}
      </button>
      <h2 className="result-title">{t("academic.sources.heading")}</h2>
      <p className="academic-summary">{t("academic.sources.intro")}</p>
      {works && list("academic.sources.recorded", "academic.sources.recorded.hint", recorded)}
      {works && list("academic.sources.citedOnly", "academic.sources.citedOnly.hint", cited)}
    </article>
  );
}

/** The Academic Center for one state, in one language. */
export function AcademicView({ state, locale, center, onCopy, onOpenExample }: AcademicViewProps) {
  const t: Text = (key, ...args) => translate(locale, key, ...args);
  const entry = state.entry;
  // The keys of the Java Academic Center, while the focus is inside this one.
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const action = centerKeyAction(strokeOf(event.nativeEvent));
    if (!action) return;
    event.preventDefault();
    if (action === "back") return void (canGoBack(state) && center.back());
    if (action === "forward") return void (canGoForward(state) && center.forward());
    const root = event.currentTarget;
    const focusSearch = () => root.querySelector<HTMLInputElement>(".search-field input")?.focus();
    // The search box is on the lists; from an entry they are shown first.
    if (state.page !== "browse") center.showLists();
    setTimeout(focusSearch);
  };
  return (
    <div className="academic-center" tabIndex={-1} onKeyDown={onKeyDown}>
      <Toolbar state={state} t={t} center={center} />
      {state.page === "entry" && state.entry ? (
        <EntryView
          entry={state.entry}
          locale={locale}
          t={t}
          center={center}
          onCopy={onCopy}
          onOpenExample={onOpenExample && entry ? (code) => onOpenExample(`example_${entry.title.toLowerCase()}`, code) : undefined}
        />
      ) : state.page === "sources" ? (
        <SourcesPage works={state.sources} locale={locale} t={t} center={center} />
      ) : (
        <Browse state={state} locale={locale} t={t} center={center} />
      )}
    </div>
  );
}
