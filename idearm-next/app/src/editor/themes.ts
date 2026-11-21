// Monaco themes derived from the tokens of the JavaFX workbench.css: the light theme and the dark "Midnight" one.
import type { editor } from "monaco-editor/editor/editor.api";

export type ThemeName = "dark" | "light";

export const MONACO_THEME: Record<ThemeName, string> = {
  dark: "idearm-midnight",
  light: "idearm-light",
};

interface SyntaxHues {
  instruction: string;
  register: string;
  directive: string;
  number: string;
  string: string;
  label: string;
  comment: string;
}

/** `-wb-token-*` of workbench.css. Dark is VS Code Dark+; light keeps one hue per family. */
export const SYNTAX: Record<ThemeName, SyntaxHues> = {
  dark: {
    instruction: "569CD6",
    register: "4EC9B0",
    directive: "C586C0",
    number: "B5CEA8",
    string: "CE9178",
    label: "DCDCAA",
    comment: "6A9955",
  },
  light: {
    instruction: "1D5FD6",
    register: "0B7F72",
    directive: "8A3FD1",
    number: "C2511B",
    string: "2E7D32",
    label: "9A5F00",
    comment: "7D889B",
  },
};

function rules(theme: ThemeName, foreground: string): editor.ITokenThemeRule[] {
  const hues = SYNTAX[theme];
  return [
    { token: "", foreground },
    { token: "identifier", foreground },
    { token: "instruction", foreground: hues.instruction },
    { token: "register", foreground: hues.register },
    { token: "directive", foreground: hues.directive },
    { token: "number", foreground: hues.number },
    { token: "string", foreground: hues.string },
    { token: "label", foreground: hues.label },
    // Upright in Midnight, as in Dark+; italic on the light canvas.
    { token: "comment", foreground: hues.comment, fontStyle: theme === "light" ? "italic" : "" },
  ];
}

export const midnightTheme: editor.IStandaloneThemeData = {
  base: "vs-dark",
  inherit: true,
  rules: rules("dark", "D4D9E1"),
  colors: {
    "editor.background": "#0E1219",
    "editor.foreground": "#D4D9E1",
    "editorGutter.background": "#0E1219",
    // The caret line carries a hairline frame instead of a fill.
    "editor.lineHighlightBackground": "#00000000",
    "editor.lineHighlightBorder": "#1A2230",
    "editorLineNumber.foreground": "#5C687B",
    "editorLineNumber.activeForeground": "#C6CFDC",
    "editorCursor.foreground": "#AECBFA",
    "editor.selectionBackground": "#1D3A5F",
    "editor.inactiveSelectionBackground": "#152437",
    "editor.selectionHighlightBackground": "#1D3A5F66",
    "editor.findMatchBackground": "#5C4518",
    "editor.findMatchHighlightBackground": "#33280F",
    "editorIndentGuide.background1": "#161C26",
    "editorWidget.background": "#141A23",
    "editorWidget.border": "#2A3444",
    "editorSuggestWidget.background": "#141A23",
    "editorSuggestWidget.border": "#2A3444",
    "editorSuggestWidget.selectedBackground": "#1D3A5F",
    "editorHoverWidget.background": "#141A23",
    "editorHoverWidget.border": "#2A3444",
    "editorError.foreground": "#FF7A85",
    "editorWarning.foreground": "#F5C05A",
    "editorInfo.foreground": "#6CB6FF",
    "input.background": "#11161E",
    "input.border": "#1F2733",
    focusBorder: "#3976F6",
    "list.hoverBackground": "#18202B",
    "list.activeSelectionBackground": "#1D3A5F",
    "menu.background": "#141A23",
    "menu.selectionBackground": "#1D3A5F",
    "scrollbarSlider.background": "#2A344480",
    "scrollbarSlider.hoverBackground": "#2A3444CC",
    "scrollbarSlider.activeBackground": "#5C687B",
    "minimap.background": "#0B0E14",
  },
};

export const lightTheme: editor.IStandaloneThemeData = {
  base: "vs",
  inherit: true,
  rules: rules("light", "1E2633"),
  colors: {
    "editor.background": "#FFFFFF",
    "editor.foreground": "#1E2633",
    "editorGutter.background": "#FFFFFF",
    "editor.lineHighlightBackground": "#F4F7FC",
    "editor.lineHighlightBorder": "#EEF1F6",
    "editorLineNumber.foreground": "#9AA3B2",
    "editorLineNumber.activeForeground": "#1E2633",
    "editorCursor.foreground": "#2F6FED",
    "editor.selectionBackground": "#D6E5FD",
    "editor.inactiveSelectionBackground": "#E6EEFC",
    "editorIndentGuide.background1": "#E4E8EF",
    "editorWidget.background": "#FFFFFF",
    "editorWidget.border": "#B9C3D3",
    "editorSuggestWidget.background": "#FFFFFF",
    "editorSuggestWidget.border": "#B9C3D3",
    "editorSuggestWidget.selectedBackground": "#D6E5FD",
    "editorHoverWidget.background": "#FFFFFF",
    "editorHoverWidget.border": "#B9C3D3",
    "editorError.foreground": "#C8283A",
    "editorWarning.foreground": "#9A6200",
    "editorInfo.foreground": "#1D5FD6",
    "input.background": "#FFFFFF",
    "input.border": "#D3DAE5",
    focusBorder: "#2F6FED",
    "list.hoverBackground": "#E8EDF4",
    "list.activeSelectionBackground": "#D6E5FD",
    "scrollbarSlider.background": "#B9C3D380",
    "scrollbarSlider.hoverBackground": "#B9C3D3CC",
    "minimap.background": "#F5F7FA",
  },
};
