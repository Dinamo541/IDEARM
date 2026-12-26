// Loads Monaco from the local bundle (no CDN: the app works offline), wires its web worker through Vite and
// registers the `asm` language, its providers and the three IDEARM themes. Import this module before creating
// an editor.
import "monaco-editor/editor/editor.main";
import * as monaco from "monaco-editor/editor/editor.api";
import EditorWorker from "monaco-editor/editor/editor.worker?worker";

import { ASM_EXTENSIONS, ASM_LANGUAGE_ID, asmLanguage, asmLanguageConfiguration } from "./asmLanguage";
import { registerAsmProviders } from "./providers";
import { MONACO_THEME, darkTheme, lightTheme, midnightTheme } from "./themes";

// `asm` tokenizes on the main thread, so the generic editor worker is the only one Monaco needs here.
self.MonacoEnvironment = {
  getWorker: () => new EditorWorker(),
};

monaco.languages.register({ id: ASM_LANGUAGE_ID, extensions: ASM_EXTENSIONS, aliases: ["x86 Assembly", "asm"] });
monaco.languages.setMonarchTokensProvider(ASM_LANGUAGE_ID, asmLanguage);
monaco.languages.setLanguageConfiguration(ASM_LANGUAGE_ID, asmLanguageConfiguration);
monaco.editor.defineTheme(MONACO_THEME.dark, darkTheme);
monaco.editor.defineTheme(MONACO_THEME.midnight, midnightTheme);
monaco.editor.defineTheme(MONACO_THEME.light, lightTheme);
registerAsmProviders();

export { monaco };
