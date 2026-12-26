// A list to choose one value from, drawn by the app: the system's own list ignores the theme. It follows
// the select-only combobox pattern, so the keyboard and a screen reader use it as they use a native list.
// The focus stays on the button; the options are named to assistive technology by `aria-activedescendant`.
import { Check, ChevronDown } from "lucide-react";
import { useEffect, useId, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";

export type SelectOption = [value: string, text: string];

export interface SelectProps {
  value: string;
  options: SelectOption[];
  onChange: (value: string) => void;
  /** The id of the element that names the list. */
  labelledBy: string;
}

/** The option an arrow, Home or End moves to from `index`, or null for any other key. */
export function movedOption(key: string, index: number, count: number): number | null {
  if (count === 0) return null;
  switch (key) {
    case "ArrowDown":
      return Math.min(index + 1, count - 1);
    case "ArrowUp":
      return Math.max(index - 1, 0);
    case "Home":
    case "PageUp":
      return 0;
    case "End":
    case "PageDown":
      return count - 1;
    default:
      return null;
  }
}

/** The first option after `index` whose text starts with what was typed, going round; null when none does. */
export function typedOption(texts: string[], typed: string, index: number): number | null {
  let wanted = typed.toLocaleLowerCase();
  if (wanted === "") return null;
  // The same letter again and again walks the options that start with it.
  if ([...wanted].every((letter) => letter === wanted[0])) wanted = wanted[0];
  // One letter typed again moves on to the next match; more letters stay on the option while it matches.
  const first = wanted.length === 1 ? index + 1 : index;
  for (let step = 0; step < texts.length; step++) {
    const at = (first + step + texts.length) % texts.length;
    if (texts[at].toLocaleLowerCase().startsWith(wanted)) return at;
  }
  return null;
}

/** How long the letters typed count as one word. */
const TYPING_PAUSE_MS = 600;
/** Room kept between the list and the edge of the window. */
const EDGE = 8;
const ROW_HEIGHT = 26;

export function Select({ value, options, onChange, labelledBy }: SelectProps) {
  const id = useId();
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const typed = useRef({ text: "", at: 0 });
  const chosen = Math.max(
    options.findIndex(([option]) => option === value),
    0,
  );
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(chosen);
  const [place, setPlace] = useState<CSSProperties>({});

  const show = () => {
    const rect = button.current!.getBoundingClientRect();
    const below = window.innerHeight - rect.bottom - EDGE;
    const above = rect.top - EDGE;
    // The list opens under the button, or over it when there is more room there and it does not fit below.
    const up = below < Math.min(options.length * ROW_HEIGHT + 10, 160) && above > below;
    setPlace({
      left: rect.left,
      width: rect.width,
      maxHeight: Math.max(up ? above : below, ROW_HEIGHT * 2),
      ...(up ? { bottom: window.innerHeight - rect.top + 2 } : { top: rect.bottom + 2 }),
    });
    setActive(chosen);
    setOpen(true);
  };
  const choose = (index: number) => {
    setOpen(false);
    if (options[index] && options[index][0] !== value) onChange(options[index][0]);
  };

  // The list is placed once, when it opens: if what is under it moves, it closes instead of drifting.
  useEffect(() => {
    if (!open) return;
    const hide = (event: Event) => {
      if (event.target instanceof Node && list.current?.contains(event.target)) return;
      setOpen(false);
    };
    window.addEventListener("scroll", hide, true);
    window.addEventListener("resize", hide);
    return () => {
      window.removeEventListener("scroll", hide, true);
      window.removeEventListener("resize", hide);
    };
  }, [open]);
  useEffect(() => {
    if (open) list.current?.children[active]?.scrollIntoView({ block: "nearest" });
  }, [open, active]);

  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (event.ctrlKey || event.metaKey) return;
    const { key } = event;
    if (!open) {
      if (key === "ArrowDown" || key === "ArrowUp" || key === "Enter" || key === " ") {
        event.preventDefault();
        show();
      } else if (key.length === 1) {
        // Typing on the closed list chooses at once, as the system's list does.
        const found = typedOption(textsOf(options), typing(typed.current, key), chosen);
        if (found !== null) choose(found);
      }
      return;
    }
    const moved = movedOption(key, active, options.length);
    if (moved !== null) {
      event.preventDefault();
      setActive(moved);
    } else if (key === "Enter" || key === " ") {
      event.preventDefault();
      choose(active);
    } else if (key === "Escape") {
      // Only the list closes, not the dialog it is in.
      event.preventDefault();
      event.stopPropagation();
      setOpen(false);
    } else if (key === "Tab") {
      choose(active);
    } else if (key.length === 1) {
      const found = typedOption(textsOf(options), typing(typed.current, key), active);
      if (found !== null) setActive(found);
    }
  };

  return (
    <>
      <button
        ref={button}
        type="button"
        className="select"
        role="combobox"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={`${id}-list`}
        aria-labelledby={`${labelledBy} ${id}-value`}
        aria-activedescendant={open ? `${id}-${active}` : undefined}
        onClick={() => (open ? setOpen(false) : show())}
        onKeyDown={onKeyDown}
        onBlur={() => setOpen(false)}
      >
        <span id={`${id}-value`}>{options[chosen]?.[1]}</span>
        <ChevronDown size={14} aria-hidden />
      </button>
      {/* Kept in the page while closed, so the button always has the list it says it controls. */}
      <ul
        ref={list}
        id={`${id}-list`}
        className="select-list"
        role="listbox"
        aria-labelledby={labelledBy}
        hidden={!open}
        style={place}
        // A press on the list must not take the focus from the button, which would close it.
        onPointerDown={(event) => event.preventDefault()}
      >
        {options.map(([option, text], index) => (
          <li
            key={option}
            id={`${id}-${index}`}
            role="option"
            aria-selected={index === chosen}
            className={index === active ? "active" : undefined}
            onPointerMove={() => setActive(index)}
            onClick={() => choose(index)}
          >
            {text}
            {index === chosen && <Check size={14} aria-hidden />}
          </li>
        ))}
      </ul>
    </>
  );
}

const textsOf = (options: SelectOption[]) => options.map(([, text]) => text);

/** What has been typed so far, starting again after a pause. */
function typing(state: { text: string; at: number }, key: string): string {
  const now = Date.now();
  state.text = now - state.at > TYPING_PAUSE_MS ? key : state.text + key;
  state.at = now;
  return state.text;
}
