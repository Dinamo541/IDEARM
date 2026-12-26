// Monaco themes that match the three themes of styles/tokens.css (ADR-021): dark and light follow VS Code's
// Dark Modern and Light Modern, Midnight is IDEARM's own.
import type { editor } from "monaco-editor/editor/editor.api";

export type ThemeName = "dark" | "light" | "midnight";

/** The order in which the theme command goes through them. */
export const THEMES: readonly ThemeName[] = ["dark", "light", "midnight"];

export const MONACO_THEME: Record<ThemeName, string> = {
  dark: "idearm-dark",
  light: "idearm-light",
  midnight: "idearm-midnight",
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

const DARK_PLUS: SyntaxHues = {
  instruction: "569CD6",
  register: "4EC9B0",
  directive: "C586C0",
  number: "B5CEA8",
  string: "CE9178",
  label: "DCDCAA",
  comment: "6A9955",
};

/** The two dark themes use the hues of VS Code Dark+; light keeps one hue per family. */
export const SYNTAX: Record<ThemeName, SyntaxHues> = {
  midnight: DARK_PLUS,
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

export const darkTheme: editor.IStandaloneThemeData = {
  base: "vs-dark",
  inherit: true,
  rules: rules("dark", "CCCCCC"),
  colors: {
    "editor.background": "#1F1F1F",
    "editor.foreground": "#CCCCCC",
    "editorGutter.background": "#1F1F1F",
    "editor.lineHighlightBackground": "#00000000",
    "editor.lineHighlightBorder": "#282828",
    "editorLineNumber.foreground": "#6E7681",
    "editorLineNumber.activeForeground": "#CCCCCC",
    "editorCursor.foreground": "#AEAFAD",
    "editor.selectionBackground": "#264F78",
    "editor.inactiveSelectionBackground": "#3A3D41",
    "editorIndentGuide.background1": "#2B2B2B",
    "editorWidget.background": "#252526",
    "editorWidget.border": "#454545",
    "editorSuggestWidget.background": "#252526",
    "editorSuggestWidget.border": "#454545",
    "editorSuggestWidget.selectedBackground": "#37373D",
    "editorHoverWidget.background": "#252526",
    "editorHoverWidget.border": "#454545",
    "editorError.foreground": "#F48771",
    "editorWarning.foreground": "#CCA700",
    "editorInfo.foreground": "#6CB6FF",
    "input.background": "#313131",
    "input.border": "#454545",
    focusBorder: "#3976F6",
    "list.hoverBackground": "#2A2D2E",
    "list.activeSelectionBackground": "#37373D",
    "menu.background": "#252526",
    "menu.selectionBackground": "#2F62D0",
    "scrollbarSlider.background": "#79797966",
    "scrollbarSlider.hoverBackground": "#646464B3",
    "scrollbarSlider.activeBackground": "#BFBFBF66",
    "minimap.background": "#1F1F1F",
  },
};

export const midnightTheme: editor.IStandaloneThemeData = {
  base: "vs-dark",
  inherit: true,
  rules: rules("midnight", "D4D9E1"),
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
  rules: rules("light", "3B3B3B"),
  colors: {
    "editor.background": "#FFFFFF",
    "editor.foreground": "#3B3B3B",
    "editorGutter.background": "#FFFFFF",
    "editor.lineHighlightBackground": "#00000000",
    "editor.lineHighlightBorder": "#EEEEEE",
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
    "minimap.background": "#FFFFFF",
  },
};
