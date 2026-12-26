# Parity checklist: Java product and Rust product

Roadmap phase 6 ([roadmap](../product/roadmap.md)). Every user-visible feature of the Java product, with its
state in the Rust product and the test that proves it. Built on 2026-12-01 by read-only subagents, one per
area, from [`docs/user/user-guide.md`](../user/user-guide.md), the Java views in `idearm-app/.../app/view/`
and the CLI in `idearm-cli`. The Java application was not changed.

How to read it:

- **Status** is one of: Done; Partial (some of it works, or it has no way in from the UI); Missing;
  Different (the Rust product does it another way, on purpose or not); Unknown (not confirmed from code).
- **Proof** names a test that exists. Nobody ran the tests one by one for this list, so a named test proves
  that the behaviour is covered, not that this row was watched passing. "none" means no automated test; "hand
  check" names a step of [`hand-check.md`](hand-check.md).
- Rust paths are relative to the repository root. Java paths are relative to the root of the tag
  `v2-java-final`.
- **Decision** is the owner's: `port`, `keep` (the difference stays) or `drop`. Empty until the owner
  answers; the list at the end gathers every row that needs one.

## 1. Command line

Java source: `idearm-cli/src/main/java/io/github/dinamo541/idearm/cli/Main.java`. Rust:
`crates/idearm-cli/src/`. Proof is in `crates/idearm-cli/tests/cli.rs` unless another file is named. The
commands, flags, defaults, exit codes and message texts are the same in both; what is thin is the proof.

| Feature | Java source | Status | Proof | Notes |
|---|---|---|---|---|
| No arguments, `--help`, `-h`: help, exit 0 | `Main.java:54` | Done | `prints_help_when_no_args_or_help_flag` | The test checks `Usage:` only. |
| `--version`, `-v` | `Main.java:59` | Done | `prints_version` | |
| Unknown command: message and help on stderr, exit 2; names are case-insensitive | `Main.java:64`, `:76` | Done | `rejects_unknown_command` | |
| `build [dir]`, configuration `debug` by default, `--config`, `--release`, `--debug` | `Main.java:85` | Done | `build_defaults_to_debug_configuration_and_accepts_release_flag`; `src/commands.rs::a_build_reads_its_folder_configuration_and_format` | The user guide said "release by default"; corrected on 2026-12-04 (P17). |
| `build` without `idearm.toml`: exit 2, text or JSON | `Main.java:104` | Done | `rejects_build_when_project_file_missing`; `build_rejects_missing_project_with_valid_json_output` | |
| `build` result text, `BUILD SUCCEEDED [cfg]` and artifacts | `Main.java:136`, `:569` | Done | `tests/local_tools.rs::builds_and_cleans_hello_project_end_to_end` (ignored without tools) | No default test pins the text. |
| Failed build: `BUILD <STATUS> [cfg]` on stderr, exit 1 | `Main.java:577` | Done | `cli.rs::a_failed_build_says_so_on_stderr_and_ends_with_one` | |
| Problems list with `file:line:col`, errors on stderr | `Main.java:580` | Done | `src/commands.rs::a_problem_is_located_by_file_line_and_column_or_by_its_tool` | The stream each line goes to is untested. |
| `build --json` | `Main.java:612` | Done | `src/commands.rs::a_build_result_as_json_lists_artifacts_and_located_problems` | |
| `run [dir]` with `--config`, `--release`, `--debug`, `--json` | `Main.java:151` | Done | `rejects_run_when_project_file_missing` (error path only) | |
| `run` texts `[RUN] ...`, exit code and duration | `Main.java:196` | Done | `tests/local_tools.rs::a_dos_program_ends_with_its_exit_code_in_the_automatic_dosbox` (ignored without tools) | Whether the test asserts the CLI text is not confirmed. |
| `run --json`, `run` failure text, exit 0 only for exit code 0 | `Main.java:208`, `:228` | Done | `cli.rs::a_run_that_cannot_start_tells_why_and_ends_with_one`; exit 0 by `local_tools.rs::a_dos_program_ends_with_its_exit_code_in_the_automatic_dosbox` (ignored without DOSBox) | |
| `run` forwards stdin lines to the program | `Main.java:212`, `:532` | Done | none | Only a program without a console of its own reads them, which is Linux: the Linux check of phase 7. |
| `dist` and its alias `package`, text and `--json` | `Main.java:239` | Done | `rejects_dist_when_project_file_missing`; `tests/local_tools.rs::packages_hello_world_project_successfully` (ignored without tools) | JSON and failure output untested. |
| `clean [dir]`, text and `--json` | `Main.java:333` | Done | `cleans_a_project_and_reports_it` | Failure output untested. |
| `import [dir] [--toolchain X] [--json]` | `Main.java:351` | Done | `imports_existing_project_directory` | JSON and failure output untested. |
| `new <folder>` with `--name`, `--target`, `--cpu`, `--toolchain`, `--toolchain-version`, `--debug <backend>`, `--json` | `Main.java:400` | Done | `creates_new_project_with_defaults`; `creates_new_project_with_json_output`; `rejects_new_project_when_folder_missing`; `rejects_new_project_when_already_exists` | `--toolchain-version` and `--debug <backend>` untested. |
| `doctor` and bare `tools`: the tool list; exit 1 with no tools | `Main.java:502` | Done | `runs_doctor_command_successfully` | The test accepts exit 0 or 1; the per-tool lines are untested. |
| `tools add <folder>` | `Main.java:485` | Done | `cli.rs::tools_add_refuses_a_folder_without_tools_and_a_folder_that_is_missing` | Only the refusals are tested: registering needs a real tool and would write the user's `tools.toml`. |
| `IDEARM_BUILD_TIMEOUT_SECONDS`, `IDEARM_STAGING_DIR`, `IDEARM_TOOL_PATH` | `Main.java:548`, `:556` | Done | `crates/idearm-infrastructure/src/staging_location.rs` (staging only) | |
| Launchers `scripts/idearm.ps1` and `scripts/idearm.sh`, which the user guide tells students to use | `scripts/` | Done | none; run by hand on 2026-12-26 | Both start the Rust command line from a clone with `cargo run -q -p idearm-cli` (P16, phase 8 step 5): `doctor` and `--version` ran through them on Windows, and an unknown command gave exit code 2. |

## 2. Academic Center and learning aids

Java source: `view/AcademicCenterView.java`, `view/MnemonicsDictionaryDialog.java`, `KnowledgeViewModel`,
and the corpus in `idearm-language`. Rust: `app/src/academic/`, `crates/idearm-application/src/knowledge/`
(`browse.rs`, `entry.rs`, `search.rs`) and the same corpus files in
`crates/idearm-language/resources/knowledge/`.

| Feature | Java source | Status | Proof | Notes |
|---|---|---|---|---|
| Corpus: 298 instructions in 18 families | `idearm-language` resources | Done | `crates/idearm-language/tests/suite/knowledge/corpus.rs::loads_all_primary_instructions`, `::the_coverage_report_lists_all_18_families_without_omissions` | |
| Corpus: registers (146), syntax items, DOS and BIOS services, CPU exceptions, concepts, learning paths | same | Done | `corpus.rs::identifiers_are_unique_across_all_entities`, `::the_nine_learning_paths_exist` | The id counts per file match Java; full content was not compared. |
| Corpus text in EN and ES | `text/{en,es}/` | Done | `corpus.rs::every_instruction_has_both_languages`; `knowledge/entry.rs::every_entity_of_the_corpus_has_an_entry_in_both_languages` | |
| The Center is its own window, beside the editor | `AcademicCenterView` (a non-modal stage) | Different | `app/src/academic/AcademicView.test.tsx` "offers the knowledge base as layers, named in the language of the UI" | In Rust it is a view of the side bar. No "Back to editor" button and no `Esc` to close. |
| Three tabs: mnemonics, registers, special operands | `AcademicCenterView` | Different | `app/src/academic/center.test.ts` "lists the first layer, and each layer lists its own entries" | Seven layers in Rust: it adds services, exceptions, concepts and learning paths. Recorded as intended in the phase 3 audit. |
| Search across layers, accent-insensitive, in both languages | `KnowledgeViewModel` | Done | `knowledge/search.rs::acarreo_and_carry_find_the_carry_flag_and_the_carry_instructions`, `::normalizes_case_accents_and_surrounding_space` | Rust caps the list at 60 and says so. |
| Search results in groups, and the top result opens by itself | `KnowledgeViewModel` | Different | `knowledge/search.rs::the_flat_list_is_ordered_by_score_and_a_blank_query_finds_nothing` | Rust shows one flat list ordered by score and opens nothing by itself. |
| Clear search, empty state, count label | `AcademicCenterView` | Done | `AcademicView.test.tsx` "says so when the filters leave nothing", "shows the filters with the one of the layer in front, and counts what is listed" | |
| Filters: architecture, CPU, dialect, and one facet per layer (category, register group, syntax class) | `AcademicCenterView` combos | Done | `knowledge/browse.rs::filters_instructions_by_bitness`, `::filters_instructions_by_the_cpu_they_need`, `::filters_syntax_items_by_class_and_by_dialect`, `::filters_registers_by_group` | |
| Reset filters | `resetFilters()` | Done | `center.test.ts` "resets every filter at once" | |
| A filter that hides the opened entry is reset, one that shows it is kept (ADR-016) | `selectInstruction` (instructions only) | Done | `knowledge/browse.rs::a_filter_that_shows_the_opened_entity_is_kept`, `::a_filter_that_hides_the_opened_entity_is_reset`; hand check A5, A6 | Rust does it for every kind of entry. |
| Instruction page: syntax, forms, operands, the nine flags, pitfalls, example | `renderInstructionEntryDetail` | Done | `knowledge/entry.rs::a_form_lists_its_operands_and_the_ones_it_uses_without_naming_them`, `::an_instruction_shows_its_nine_flags_or_none_when_it_changes_none` | The flag tooltip has no test. |
| Register page: widths, bit offsets, partial writes, flag fields | `renderRegisterDetail` | Done | `knowledge/entry.rs::a_register_shows_every_width_of_its_storage_and_only_the_others_open`, `::the_64_bit_register_explains_what_a_partial_write_does`, `::the_flags_register_lists_its_fields` | |
| Syntax item page, with badges that narrow the list | `renderSyntaxDetail` | Done | `knowledge/entry.rs::a_syntax_item_tells_its_class_and_the_dialects_that_have_it` | The badge click (`center.narrow`) has no test of its own. |
| DOS and BIOS service page, CPU exception page, concept page | `renderServiceDetail`, `renderConceptDetail` | Done | `knowledge/entry.rs::a_dos_function_shows_its_contract`, `::a_cpu_exception_is_an_entry_of_its_own_kind_without_a_selector`, `::a_concept_links_what_it_builds_on_and_what_it_relates_to` | |
| Example: copy the code, with a "Copied" confirmation | `renderExampleSection` | Done | `app/src/academic/AcademicView.test.tsx` (the button is on the example) | P11, 2026-12-04: the button reads Copied for two seconds. That change of text has no test; hand check A10. |
| Example: "Open example" creates a project from it | `WorkbenchView.java:309` | Done | `crates/idearm-application/src/knowledge/instantiate_example.rs` (four tests); `app/src-tauri/tests/backend.rs::an_example_becomes_a_project_of_its_own_next_to_the_open_one` | P11, 2026-12-04: Open as Project, beside Copy Example. The project goes next to the open one, or into `IDEARM_Projects` in the user's home, as in Java. It is a DOS program (`dos-exe-16`) debugged by the built-in emulator. The owner asked on 2026-12-04 for `dos-com-16` on the emulator, as Java asked; neither product has that profile or an `internal-emu` toolchain in its catalog, so Java's request was refused (`instantiate_example.rs::an_example_without_choices_is_a_dos_program_debugged_by_the_built_in_emulator` proves both). Decided by the owner on 2026-12-04: no `.COM` profile before 3.0.0, the example stays as it is. Hand check A10. |
| History: back, forward, home | `navigateBack`, `navigateForward`, `navigateHome` | Done | `center.test.ts` "goes back and forward through the entries read, without repeating one opened twice", "returns to the lists with their filters, and home clears them" | |
| Previous and next instruction buttons | `selectPrevious`, `selectNext` | Dropped | none | P11, 2026-12-04: the lists and the history do it. |
| Keys inside the Center: `Ctrl+K` or `Ctrl+F` to the search box, `Alt+Left` and `Alt+Right` for history, `Esc` to close | `setupKeyboardShortcuts` | Different | `app/src/academic/center.test.ts` "the keys inside the Center"; `app/src/workbench/chrome.test.ts` "Ctrl+K" | P11, 2026-12-04: the four keys work while the focus is inside the Center; there `Ctrl+K` does not start a chord. `Esc` does not apply: the Center is a side view, not a window. Hand check A11. |
| Links between entries (`idearm://kb/...`) | `navigateTo` | Done | `knowledge/entry.rs::every_link_of_every_entry_opens_an_entry` | |
| Hover: educational text, and a link that opens the entry | `HoverText`, `HoverCardPopup` | Done | `crates/idearm-application/src/editor/hover.rs::registers_have_rich_educational_details`; `app/src/academic/deepLinks.test.tsx` "the link under a hover"; hand check A7 | The test runs the link's command; Monaco drawing and dispatching the link is seen only in A7. |
| `Shift+F1` on a word opens its entry | Java opens the dictionary | Done | `app/src/commands/shortcuts.test.ts`; `app/src/academic/deepLinks.test.tsx` "Shift+F1"; hand check A5, A6 | The tests start at the word the editor reports; Monaco's `getWordAtPosition` is seen only by hand. |
| Explain the selection (`mov ax,[bx+si+4]`, `DS:DX`) | `HoverText` | Done | `crates/idearm-application/src/editor/explain.rs::takes_apart_an_instruction_with_a_memory_operand`, `::tells_the_meanings_of_a_colon_apart` | |
| Sources of each entry | `entry.sources()` | Done | `knowledge/entry.rs::an_entry_shows_the_sources_the_corpus_cites_for_it` | |
| Mnemonics Dictionary dialog, under Help | `MnemonicsDictionaryDialog` | Different | `shortcuts.test.ts` (`Shift+F1` is `view.academic`) | No separate dialog: the Center replaces it. It is reached from View, the palette, `Shift+F1` and the welcome page; there is no Help entry. |
| Texts of the Center in EN and ES, and a language change redraws the open entry | `messages_*.properties` | Done | `AcademicView.test.tsx` "has a text in both languages for every layer, kind and section the view titles by code"; `center.test.ts` "asks for the list and the open entry again when the language changes" | |

Java test scenarios: of the 18 in `AcademicCenterViewTest` and the 6 in `KnowledgeViewModelTest`, all have a
Rust or Vitest counterpart. The three that were ported in part until 2026-12-11
(`setTargetBitnessUpdatesSelectedBitnessProperty`, `selectEntityNavigatesToSyntaxItem` and
`selectEntityNavigatesToInstruction`) are complete: 16, 32 and 64 bits and the layer of every kind of entity
are tested in `knowledge/browse.rs` and in `app/src/academic/center.test.ts`.

Only in Rust: the four extra layers; the "Runs on" filter, which hides what the 8086 emulator cannot run; the
Sources page with the reference works; learning-path pages with exercises and solutions; "Show in Academic
Center" on a problem of the Problems panel.

## 3. Workbench shell

Java source: `view/WorkbenchView.java`, `WorkbenchMenuBar`, `WorkbenchToolBar`, `StatusBarView`,
`WelcomeView`, `OpenRecentDialog`, the `ui/` package and `bootstrap/`. Rust: `app/src/workbench/`,
`app/src/commands/`, `app/src/state/` and `app/src-tauri/`. `shortcuts.test.ts` is
`app/src/commands/shortcuts.test.ts`; its test "reach their commands" checks every documented key.

| Feature | Java source | Status | Proof | Notes |
|---|---|---|---|---|
| File, New File (`Ctrl+N`) | `WorkbenchMenuBar` | Different | `shortcuts.test.ts` "reach their commands" | Java names the file in the explorer; Rust opens an untitled document. |
| File, New Folder | `WorkbenchMenuBar` | Different | hand check section 8 (the explorer's New Folder) | No item in the File menu: the explorer's toolbar and context menu create the folder (P3). |
| File, New Project (`Ctrl+Shift+N`) and the welcome page's New Project | `WorkbenchMenuBar`, `WelcomeView` | Done | `app/src/state/projectSetup.test.tsx`; `app/src/commands/shortcuts.test.ts` | P2, 2026-12-03 (ADR-023). Hand check N1 to N4. Create stays disabled while no toolchain for the target is ready (amendment 1). |
| File, Open File, Open Project, Open Recent (`Ctrl+R`) | `WorkbenchMenuBar` | Done | `shortcuts.test.ts` "reach their commands" | |
| File, Import Project | `WorkbenchMenuBar` | Dropped | none needed | P2, ADR-023: opening a folder offers to set it up as a project. The CLI keeps `import`. |
| File, Save, Save As, Save All (`Ctrl+K S`) | `WorkbenchMenuBar` | Done | `shortcuts.test.ts` "reach their commands" | The key is tested, the save itself in section 4. |
| File, Reopen with Encoding and Save with Encoding; the status bar's encoding badge opens the same menu | `WorkbenchMenuBar`, `StatusBarView` | Different | `app/src-tauri/tests/backend.rs::a_file_tells_its_line_ending_and_is_reopened_and_checked_in_a_chosen_encoding`; `analysis.test.ts` "keeps the encoding of a document only when saving in it worked" | Since 2026-12-04 (P12): two File commands and the badge open one dialog with both actions, not a submenu. Reopening is refused while the document has unsaved changes. Hand check W21 and W22. |
| File, Exit; closing the window asks about unsaved files | `WorkbenchMenuBar` | Done | `app/src/workbench/workbench.test.tsx` "lets the window close only when no document has unsaved changes" | P4, 2026-12-03: File, Exit, the close button and `Alt+F4` all ask (Save All, Don't Save, Cancel). Hand check E1 to E4. |
| Close editor (`Ctrl+W`, `Ctrl+F4`) with Save, Don't Save, Cancel | `EditorAreaView` | Done | `shortcuts.test.ts` "reach their commands" | The prompt has no test. |
| View, Command Palette (`Ctrl+Shift+P`, `F1`) | `CommandPaletteDialog` | Done | `app/src/commands/registry.test.ts` "matches every word, in any order and case" | |
| View, Terminal (`` Ctrl+` ``) | `WorkbenchMenuBar` | Done | `shortcuts.test.ts` "reach their commands" | Rust adds `Ctrl+Ñ`. |
| View, Toggle Minimap | `WorkbenchMenuBar` | Done | hand check W30 | |
| View, Full Screen (`Ctrl+Alt+F11`, and `F11` outside a debug session) | `WindowChrome` | Done | `shortcuts.test.ts` "make the F11 key toggle full screen outside a debug session and step into during one" | `Esc` leaves full screen since 2026-12-04, when nothing else wants the key: `chrome.test.ts` "Esc in full screen"; hand check W20. |
| Project, Build (`F7`), Clean and Build (`Shift+F7`), Clean | `WorkbenchMenuBar` | Done | `shortcuts.test.ts` "reach their commands" | |
| Project, Package (dist) | `WorkbenchMenuBar` | Done | `app/src/run/runActions.test.tsx` "Project, Package"; `app/src-tauri/tests/backend.rs::packaging_is_refused_when_the_release_build_cannot_be_made`, `::packaging_a_project_writes_its_distribution_into_dist` (ignored without tools) | P7, 2026-12-04: saves, packages and shows what `dist/` holds. It cannot be stopped once started. Hand check C20. |
| Project, Properties | `ProjectPropertiesDialog` | Done | `app/src/state/projectSetup.test.tsx` | P6, 2026-12-03. See section 5. |
| Run, Run (`Ctrl+F5`), Debug (`F5`), Stop (`Shift+F5`), the steps, Toggle Breakpoint (`F9`) | `WorkbenchMenuBar` | Done | `shortcuts.test.ts` "reach their commands" | |
| Run, Run (keep open) | `WorkbenchMenuBar` | Dropped | hand check C16 | P14, kept difference: a DOSBox run always waits for a key. |
| Help, Doctor | `DoctorDialog` | Done | `app/src/state/tools.test.ts` | P1, 2026-12-03: Help, Tool Doctor, and the palette. See section 5. |
| Help, About | `WorkbenchMenuBar` | Done | hand check A8 | |
| The menus fold into one button in a narrow window | `WorkbenchMenuBar.setCompact` | Done | hand check T10 | Below 760 px. |
| Toolbar: Command Center | `WorkbenchToolBar` | Done | `app/src/workbench/workbench.test.tsx` "opens the command palette from the Command Center" | |
| Toolbar: Run, Debug, Build | `WorkbenchToolBar` | Different | `app/src/run/runActions.test.tsx` | Rust has one Run group at the top right of the editor, with an arrow for Run, Debug and Build (ADR-019). |
| Toolbar: Recent button | `WorkbenchToolBar` | Different | hand check W25 | Reached from the menu, `Ctrl+R` and the welcome page. |
| Toolbar: Theme and Language buttons | `WorkbenchToolBar` | Different | `app/src/workbench/chrome.test.ts` "is named in the status bar when the theme command changes it" | At the bottom of the activity bar in Rust. |
| Window buttons, drag, double click, resize, Snap Layouts | `WindowChrome` (ADR-015) | Done | `workbench.test.tsx` "asks the window to minimize, maximize and close from its own buttons"; hand check section T | ADR-020. `window_chrome.rs` has no test of its own. |
| Minimum window size 500 x 360, panes fit a small window | `WorkbenchView` | Done | `chrome.test.ts` "holds at the minimum window size: the editor keeps 240 x 120" | |
| Show and hide the side bar (`Ctrl+B`) and the panel (`Ctrl+J`) | `WorkbenchView` | Done | `shortcuts.test.ts` "hide and show every area of the window from the View menu" | |
| Status bar: message, target, toolchain, caret position | `StatusBarView` | Done | `workbench.test.tsx` "status bar"; hand check E19 | Target and toolchain hide below 700 px, as in Java (a media query, added 2026-12-03). Hand check E19. |
| Welcome page: Open Project, Recent, Commands, Dictionary, tips | `WelcomeView` | Done | `workbench.test.tsx` "wraps its content in the block that scrolls from the logo down" | The test checks the layout, not each card. |
| Open Recent: search, Clear history | `OpenRecentDialog` | Done | `crates/idearm-infrastructure/src/persistence/recent_items.rs::clearing_history_does_not_delete_any_referenced_file` | |
| Open Recent: All, Projects, Files filter | `OpenRecentDialog` | Done | `app/src/state/state.test.ts` "Open Recent narrows by kind and by what is typed, in the name or the path" | P13, 2026-12-04. Hand check W25. |
| Open Recent: remove one entry | `OpenRecentDialog` | Done | `crates/idearm-application/src/recent_items.rs::one_item_is_forgotten_by_its_kind_and_place_and_the_others_stay`; `app/src-tauri/tests/backend.rs::recent_items_are_kept_in_the_settings_folder_of_the_user` | P13, 2026-12-04: `remove_recent_item`, a button on each row. Hand check W25. |
| Recent items kept, newest first, opened files only | `RecentItemsViewModel` | Done | `crates/idearm-application/src/recent_items.rs::opened_items_are_kept_most_recent_first_until_cleared`; `app/src-tauri/tests/backend.rs::recent_items_are_kept_in_the_settings_folder_of_the_user` | The limit of 20 per kind has no test. |
| Themes dark and light | `WorkbenchTheme` | Done | `app/src/styles/tokens.test.ts` "define the same colour tokens in dark, light and Midnight" | Rust adds Midnight. |
| Theme, language and layout are remembered | `WorkbenchSession` (`session.properties`) | Different | `chrome.test.ts` "keeps the look of whoever saved `dark` when it meant Midnight" | Rust keeps them in the WebView's local storage, not in the settings folder that the user guide §9 names. |
| Window position, size and maximized state are restored | `WindowSession` (`window.properties`) | Done | `crates/idearm-domain/src/model.rs::a_window_is_reachable_when_enough_of_its_top_edge_is_on_a_screen`; `infrastructure/persistence/session.rs::a_window_placement_round_trips_with_negative_coordinates` | P5, 2026-12-04: `window.json` in the settings folder. A place no screen shows any more is not used. Full screen and minimized are not restored. Hand check W24. |
| The last project is reopened at start | `App.java:109` | Done | `app/src/state/lastSession.test.ts` "comes back with its project, the tabs that still exist, their carets and the tab that was showing" | P5, 2026-12-04: a plain folder comes back too; one that is gone is left out without a message. Hand check W23. |
| The open files and their carets are reopened | `WorkbenchSession` | Done | `app/src/state/lastSession.test.ts` "comes back with its project, the tabs that still exist, their carets and the tab that was showing"; `app/src-tauri/tests/backend.rs::the_session_is_empty_the_first_time_and_is_kept_for_the_next_backend` | P5, 2026-12-04: `session.json` in the settings folder, written half a second after a change and before the window closes. Documents without a file are not kept. Hand check W23. |
| Per-project `.idearm/workspace.properties` | `WorkbenchSession` | Dropped | none | P5, 2026-12-04: one session for the app, in the settings folder. In Rust `.idearm/` holds the breakpoints only. |
| Settings folder `%APPDATA%/IDEARM` or `~/.idearm`, `IDEARM_USER_DATA_DIR` | `WorkbenchBootstrap` | Done | `app/src-tauri/tests/backend.rs::recent_items_are_kept_in_the_settings_folder_of_the_user` | |
| Smoke runs: `IDEARM_SMOKE` and its six variants | `App.java:36` | Dropped | none needed | P14: the mock backend (`pnpm dev`) and Vitest do that job in Rust. |
| Tooltips after 450 ms that name the shortcut | `HoverHelp` | Done | `chrome.test.ts` (`tooltipPlace`); hand check N33 and W27 | One tooltip layer since 2026-12-04: 450 ms, the theme's colours, the shortcut after the name. |
| A chord's first key expires after 2 s | `WorkbenchView:483` | Done | `registry.test.ts` "forgets the first stroke after the timeout" | |

Only in Rust: Midnight; every area but the title bar can be hidden; three layout buttons in the title bar;
problem counts and the app version in the status bar; the status bar's debug colour; View commands for each
view; Help, Sources.

## 4. Editor and language features

Java source: the `editor/` package, `view/EditorAreaView.java`, `view/DocumentOutlineView.java` and the
module `idearm-language`. Rust: `app/src/editor/` (Monaco), `app/src/panels/`,
`crates/idearm-application/src/editor/` and `crates/idearm-language/`. `linter.rs` is
`crates/idearm-language/tests/suite/linter.rs`.

| Feature | Java source | Status | Proof | Notes |
|---|---|---|---|---|
| Tabs: active mark, dot on unsaved changes, close button | `EditorAreaView` | Done | `app/src/workbench/workbench.test.tsx` "mark the active file and show a dot only on a document with unsaved changes" | |
| Closing a tab activates its neighbour; `Ctrl+Tab` cycles | `EditorAreaView.cycle()` | Done | `app/src/state/state.test.ts` "cycles through the tabs in both directions" | |
| Breadcrumbs | `EditorAreaView` | Done | `workbench.test.tsx` "read folder, file, segment, procedure" | Rust adds the segment and the procedure. |
| The encoding (UTF-8 or Windows-1252) is detected and kept on save | `EditorDocumentViewModel` | Done | `crates/idearm-domain/src/files/text_decoding.rs::an_ansi_file_with_accents_opens_as_windows_1252` | |
| The line endings are kept on save | `EditorDocumentViewModel` | Done | `crates/idearm-application/src/documents.rs::saving_keeps_the_line_separator_and_changes_the_encoding` | |
| The status bar shows the encoding and the line ending (`UTF-8 · LF`) | `StatusBarView` | Done | the same backend test (the line ending the file tells); `state.test.ts` "takes the text, the encoding and the line ending of a file reopened in another encoding" | Since 2026-12-04 (P12). Hand check W21. |
| Undo, redo, clipboard, move, duplicate and delete line, indent, comment with `;`, go to line | `EditorCommand`, `LineEditing` | Done | hand check W10 (open for `Ctrl+Shift+Z`) | Monaco's own commands; none has an automated test. `Ctrl+Shift+Z` is taken by `CodeEditor.tsx` since 2026-12-03. |
| Find and replace | `EditorActions` | Done | hand check E24 | Monaco's widget also has regular expressions, whole word and case. |
| Word wrap (`Alt+Z`) | `EditorCommand.WRAP` | Done | `shortcuts.test.ts` "reach their commands" | |
| Completion (`Ctrl+Space`): instructions, registers, directives and the project's symbols | `CompletionPopup` | Done | `crates/idearm-application/src/editor/completion.rs::includes_instructions_and_symbols` | Monaco's popup, without Java's kind badges. |
| Completion leaves out what the target CPU lacks | `CompletionView` | Done | `completion.rs::what_the_context_cannot_use_is_left_out` | |
| Hover on instructions, registers, directives, punctuation, numbers, `INT n` and project symbols | `HoverText`, `HoverCardPopup` | Done | `crates/idearm-application/src/editor/hover.rs::numbers_carry_their_value_for_the_user_interface`, `::a_project_symbol_wins_over_an_instruction_which_becomes_the_secondary_card` | |
| Hover on a variable shows its value while the debugger is paused | `QueryHover` | Done | `app/src-tauri/tests/backend.rs::a_variable_shows_its_value_in_the_hover_while_its_project_is_debugged` | Emulator sessions only. |
| Hover on a problem shows its message and the suggestion | `DiagnosticMarks` | Done | `app/src/editor/markers.test.ts` "speak the language of the UI" | Read from code on 2026-12-03: the suggestion is part of the message (`lint.unknown-instruction-suggestion`), which the marker carries in the UI's language. The hover itself is Monaco's; hand check: hover over `MOVV`. |
| Syntax highlighting for TASM, MASM and NASM | `AssemblySyntaxHighlighter` | Different | `app/src/editor/asmLanguage.test.ts` "cover the three dialects" | One grammar for the three dialects, with word lists written by hand. Java takes the words from the instruction catalog (ADR-011), so the colour and the linter cannot disagree there. |
| Live lint while typing | `LiveLintCoordinator` (400 ms) | Done | `crates/idearm-application/src/editor/lint_source.rs::reports_a_mistyped_mnemonic_on_every_target` | 300 ms in Rust. |
| The 13 lint codes: `lint.unknown-instruction` and `-suggestion`, `lint.missing-exit`, `lint.undefined-target`, `lint.addressing.invalid`, `lint.cpu-baseline` and its five variants, `lint.long-mode-invalid`, `lint.dos-non-ascii-string` | the rules of `idearm-language` | Done | `linter.rs::reports_a_mistyped_mnemonic_and_suggests_the_real_one`, `::warns_on_missing_program_termination`, `::warns_on_undefined_jump_target`, `::rejects_two_bases_with_explicit_reason`, `::warns_on_cpu_baseline_violations`, `::long_mode_detects_invalid_instructions`, `::warns_on_non_ascii_in_a_string_literal_data_definition` | The same 13 codes on both sides. |
| The linter knows the file's encoding | `LintSource` | Done | the same backend test; `analysis.test.ts` "tells the linter the encoding the file is saved in" | Since 2026-12-04 (P12) the editor passes the document's encoding, so `lint.dos-non-ascii-string` is silent for a file saved as CP437. What Java passes was not confirmed. |
| Squiggles by severity, the whole line when the tool gives no column | `DiagnosticMarks` | Done | `asmLanguage.test.ts` "covers the whole line when the tool gives no column" | |
| Problems panel: build and lint problems | `DiagnosticItemViewModel` | Done | `workbench.test.tsx` "problems panel"; hand check E25 | A row opens on one click (P14). Since 2026-12-04 a message the bundle words another way tells the backend's English text on hover. |
| Outline: segments, procedures, labels, nested | `DocumentOutlineView` | Done | `crates/idearm-application/src/editor/outline.rs::nests_the_labels_of_a_procedure_inside_it` | In the Explorer; `Ctrl+Shift+O` also works. |
| Go to definition (`F12`) | `RichTextFxEditorComponent` | Done | `crates/idearm-application/src/editor/document.rs::definition_and_references_follow_the_symbol_under_the_cursor`; `shortcuts.test.ts` "leave the editor's own keys to the editor"; `state.test.ts` "finds the document a place from the backend names" | Since 2026-12-04 (P10) a Monaco provider asks the backend; a definition in another file opens it in a tab. Hand check W18. |
| Find references (`Shift+F12`) and the References tab | `ReferenceItemViewModel` | Different | the same tests | Since 2026-12-04 (P10) Monaco's peek view lists the references, read-only, files without a tab included. The References tab is dropped, as decided. Hand check W19. |
| Editor context menu: Show in Academic Center, Go to definition, Find references | `setupContextMenu` | Different | hand check E22 | Monaco's default menu. |
| The symbol index follows the files | `ProjectSymbolIndex` | Done | `document.rs::a_project_index_holds_its_sources_and_skips_generated_folders`; `app/src-tauri/tests/backend.rs::a_symbol_written_by_another_program_is_found_once_the_watch_reports_it` | P13, 2026-12-04: a change on disk under the open project, saved here or made by another program, makes the next editor query read the sources again. Only the open project is watched. Java's behaviour was not confirmed. Hand check W26. |
| Minimap, with the breakpoints and the execution line drawn on it | `CodeMinimap` | Different | none | Monaco's minimap. P13, 2026-12-04: the debug marks on it are dropped. |
| Spaces and tabs drawn inside the selection | `WhitespaceSelectionRenderer` | Done | hand check E24 | `renderWhitespace: "selection"` is set in `CodeEditor.tsx` since 2026-12-03. |
| Breakpoint margin: click to toggle | `RichTextFxEditorComponent` | Done | `state.test.ts` "toggles a line on and off, whatever the spelling of the path" | The click itself is untested. |
| Breakpoint margin: hollow mark for a disabled breakpoint, ghost mark under the pointer | `RichTextFxEditorComponent` | Done | `app/src/state/state.test.ts` "lists the enabled lines of one document"; `app/src/editor/breakpointMargin.test.ts` "the ghost breakpoint of the margin"; hand check D14, D24 | P8, 2026-12-03: a disabled breakpoint has a hollow mark (hand check D14). 2026-12-11: the line under the pointer shows a dimmed mark (`7f2a982`), seen in a browser in the three themes; hand check D24 looks at it in the window. |

Only in Rust: each tab keeps its own caret, scroll and undo history; regular expressions in find; the
segment and procedure in the breadcrumbs; "Show in Academic Center" in the hover.

## 5. Projects, explorer, tools, build and run

Java source: `view/ProjectExplorerView.java`, `NewProjectDialog`, `ProjectPropertiesDialog`, `DoctorDialog`,
`BottomPanelView`, `TerminalPanelView` and the modules `idearm-application`, `idearm-infrastructure`,
`idearm-toolchain-dos` and `idearm-toolchain-nasm`. Rust: the crates of the same names, and
`app/src/panels/`, `app/src/run/` and `app/src/terminal/`. Paths that start with `application/`,
`infrastructure/`, `toolchain-dos/` and `toolchain-nasm/` stand for `crates/idearm-<name>/src/`.

The pattern of this area: the use case is ported and tested, and the CLI reaches it, but the app has no
Tauri command and no screen for it. Those rows are Partial, with "no way in from the app" in the note. The
app's commands are the ones in `app/src-tauri/src/commands.rs`.

| Feature | Java source | Status | Proof | Notes |
|---|---|---|---|---|
| New project wizard: name, location, target, CPU, toolchain, debugger | `NewProjectDialog` | Done | `application/create.rs::creates_project_structure_and_persists_it`, `::rejects_invalid_project_names`, `::rejects_existing_project`; `app/src-tauri/tests/backend.rs` (`create_project`); `app/src/state/projectSetup.test.tsx` | P2, 2026-12-03 (ADR-023): a dialog, not a wizard; the CPU is the profile's and changes in Properties. Import is dropped from the app: Open Project on a folder without `idearm.toml` offers to write it (hand check N5 to N11). Not yet watched in the running app. |
| Templates: DOS 16-bit, Windows 64-bit, Windows 32-bit, Linux 64-bit | `NewProjectDialog` | Done | `create.rs::the_dos_starter_greets_with_the_project_name_and_ends_the_program`, `::creates_win_pe64_project_with_nasm_starter`, `::the_win_pe32_starter_starts_at_the_decorated_main_and_calls_the_api_with_stdcall`, `::the_linux_starter_writes_and_exits_through_system_calls` | Same limit. Since 2026-12-11 (`8fbacd8`) each of the four target profiles has a test of its starter's content; the 64-bit Windows one checks little. |
| Import a folder that has no `idearm.toml` | `WorkbenchMenuBar` | Dropped | `application/import.rs::imports_multi_module_project_with_main_entry` | No way in from the app, as decided with P2 (ADR-023): opening a folder offers to set it up as a project. The CLI has `import`. |
| Open a project | `WorkbenchMenuBar` | Done | `app/src-tauri/tests/backend.rs::a_project_file_is_read_and_written_and_a_path_outside_it_is_refused`; hand check W1, W2 | Rust also runs a loose file as an implicit project (ADR-019). |
| Project properties: run environment, debugger, main file, "Build only this file", include folders | `ProjectPropertiesDialog` | Done | `application/properties.rs` (12 tests); `app/src-tauri/tests/backend.rs` (`get_project_properties`, `save_project_properties`); `app/src/state/projectSetup.test.tsx` | P6, 2026-12-03 (ADR-023): also target profile, CPU and toolchain. "Build only this file" is not in the dialog. Hand check N12 to N17. Replacing an unreadable `idearm.toml` keeps it as `idearm.toml.bak` (amendment 1; `project_toml.rs::a_description_that_cannot_be_read_is_only_written_over_when_asked_to`). Not yet watched in the running app. |
| Explorer: tree, folders first, open a file, refresh, reveal the active file | `ProjectExplorerView` | Done | `application/project_files.rs::shows_every_entry_on_disk_with_folders_first` | `ExplorerPanel.tsx` has no test. |
| Explorer: new file and new folder, with the name checked while typing | `ProjectExplorerView` | Done | `project_files.rs::creates_files_with_a_lower_case_extension_and_the_typed_name`, `::reports_an_existing_name_while_typing`; `app/src/state/explorer.test.ts` | P3, 2026-12-03: header buttons and context menu, the name typed in the tree. Hand check E5, E6. |
| Explorer: rename (`F2`) | `ProjectExplorerView` | Done | `project_files.rs::renames_to_a_different_case_only`, `::the_sources_follow_a_renamed_file_or_a_renamed_folder_above_them`; `app/src-tauri/tests/backend.rs` | P3, 2026-12-03. As in Java (`WorkbenchViewModel.followInProjectDescription`), `idearm.toml` follows: entry, modules and include folders; breakpoints and open tabs move too. Open: a failed save of `idearm.toml` after the rename is not reported, and renaming `idearm.toml` itself does not reopen the project. Hand check E7, E8. |
| Explorer: delete to the Recycle Bin, after a confirmation | `ProjectExplorerView` | Done | `project_files.rs::deletes_entries_inside_the_project`; `app/src/workbench/workbench.test.tsx` (`ConfirmDelete`) | P3, 2026-12-03: `Delete` or the context menu, always confirmed. The tests delete permanently; the Recycle Bin path is hand check E9. |
| Explorer: copy path, copy relative path, collapse all | `ProjectExplorerView` | Done | `app/src/state/explorer.test.ts` | P3, 2026-12-03. Hand check E11, E12. |
| Explorer: follows changes made on disk | `ProjectExplorerViewModel` | Done | `app/src-tauri/tests/backend.rs` (`watch_project`) | P3, 2026-12-03: the tree is read again on the `project-files-changed` event. Since 2026-12-03 a tab without unsaved changes is read again (`app/src/state/workspace.test.tsx`); one with them is left alone and the status bar says so. Hand check E13, E20, E21. |
| Explorer: icons per kind of file | `ExplorerIcons` | Done | hand check E14 | Compared on 2026-12-03: Java tells sources, includes, `.toml`, programs (`.exe`, `.com`) and the rest apart. Rust now has an icon for `.toml` and for programs; `.inc` shares the source icon. Hand check E14. |
| Tools are found from the environment, the registered folders, the usual folders and `PATH` | `ToolDetector` | Done | `infrastructure/tools/detector.rs::finds_tools_below_a_picked_folder` | |
| Tool Doctor: each tool with its version, kind, path and whether it is ready; Rescan | `DoctorDialog` | Done | `app/src-tauri/tests/backend.rs` (`list_tools`, `rescan_tools`); `app/src/state/tools.test.ts` | P1, 2026-12-03: Java's columns and its rule for ready (the executable and its companions exist). The CLI's `doctor` still has no ready column. Hand check E15, E16. |
| Add a tools folder (`tools.toml`) | `DoctorDialog` | Done | `infrastructure/tools/registry.rs::a_registered_folder_is_remembered_with_its_roles`; `app/src-tauri/tests/backend.rs` (`add_tools_folder`) | P1, 2026-12-03: a folder picker in the Tool Doctor. Hand check E17. |
| TASM with TLINK, MASM with LINK, NASM with GNU ld | the toolchain modules | Done | `toolchain-dos/borland/tasm_assembler.rs::assembles_debug_with_listing`; `toolchain-dos/microsoft/masm_assembler.rs::assembles_debug_with_listing`; `toolchain-nasm/provider.rs::resolves_nasm_and_ld_without_an_emulator` | With the real tools: the `local_tools` tests and hand check section C. |
| Build, Clean, Clean and Build | `WorkbenchMenuBar` | Done | `application/clean.rs::invokes_clean_on_workspace_under_lock`; `app/src/run/runActions.test.tsx` "builds the project on Build Project" | |
| Outputs (`obj`, `lst`, `map`, the program), published only when the build succeeds | `idearm-infrastructure` | Done | `infrastructure/workspace/build_workspace.rs::publishes_artifacts_and_cleans_the_workspace`, `::a_missing_artifact_publishes_nothing` | |
| A build that is up to date is reused | `idearm-application` | Done | `application/fresh_build.rs::editing_an_included_file_makes_the_build_stale` | |
| A folder with accents or spaces is built from a staging folder | `idearm-infrastructure` | Done | `infrastructure/workspace/staging_location.rs::an_accented_user_folder_without_short_names_uses_program_data` | |
| Tool messages become problems with file and line (TASM, TLINK, MASM, LINK, NASM, ld) | the diagnostics parsers | Done | `toolchain-dos/borland/tasm_diagnostics.rs::parses_syntax_error_from_fixture`; `toolchain-dos/microsoft/masm_diagnostics.rs::parses_undefined_symbol_error`; `toolchain-nasm/diagnostics.rs::parses_standard_error_with_line` | |
| Lint warnings of the whole project after a build | `LintProject` | Done | `application/lint_project.rs`; `app/src-tauri/tests/backend.rs::a_build_adds_the_warnings_of_every_source_to_its_own_problems`; `app/src/state/state.test.ts` "Problems leaves out the build's lint warnings about open documents" | P13, 2026-12-04: Project, Build adds them after its own problems, unless it was stopped. A build started by Run or Debug, or of a loose file, does not. Hand check C21. |
| Build timeout of 60 s, changed with `IDEARM_BUILD_TIMEOUT_SECONDS` | `Main.java:556` | Done | `app/src-tauri/src/backend/composition.rs::the_build_timeout_is_the_configured_number_of_seconds` | The variable is the only way in both products. |
| Package (dist): release build, `dosbox.conf`, `run.bat`, zip | `menu.project.package` | Done | `infrastructure/workspace/dos_dist_packager.rs::the_zip_holds_the_whole_distribution`; `app/src-tauri/tests/backend.rs::packaging_a_project_writes_its_distribution_into_dist` (ignored without tools) | P7, 2026-12-04: Project, Package (dist/)... Hand check C20. |
| Run in DOSBox, Stop, the exit code shown | `menu.run.run` | Done | `toolchain-dos/execution/run_provider.rs::the_batch_records_the_exact_exit_code_and_closes_the_emulator`; `app/src/run/run.test.ts`; hand check C3, C16, C17 | |
| Run (Pause on Exit) | `menu.run.runKeepOpen` | Different | hand check C16 | No menu item. A DOSBox run of the app waits for a key before it closes (hand check C16). |
| Run a native program | `idearm-infrastructure` | Done | `infrastructure/process/host_execution.rs::a_real_program_reads_a_line_and_answers` | On Windows it opens its own console window. |
| Values that would inject DOSBox commands are refused; long names are warned about | `idearm-application` | Done | `application/run.rs::values_that_would_inject_dosbox_commands_never_reach_the_emulator` | |
| Runtime resources are copied beside the program | `[resources]` | Done | `toolchain-dos/execution/run_provider.rs::resources_keep_their_place_next_to_the_program` | Not for implicit projects (ADR-019). |
| Projects of several modules, includes, excludes, another program left out | `[sources]` | Done | `application/source_set.rs::expands_a_module_pattern_into_sorted_files`; `application/build.rs::leaves_another_program_out_of_the_build_and_says_so` | |
| Build Log with a closing summary | `BottomPanelView` | Done | `app/src/state/state.test.ts` "closes the build log with the errors and a line that says how the build ended" | |
| Program console: typing key by key (KEYS mode) | `BottomPanelView` | Different | none needed | P14, kept difference: Rust sends whole lines (user guide, section 10). |
| Terminal | `TerminalPanelView` (one line-based terminal) | Different | `app/src/terminal/sessions.test.ts` "sends each key as it is typed and draws what the shell answers"; `infrastructure/process/terminal.rs::closing_a_terminal_leaves_no_process_behind`; hand check section B | A real terminal in tabs (ADR-018). |

Only in Rust: one-press Run of a loose file, with the answer to "how is it built?" remembered (ADR-019);
MASM's `ML` runs natively; the explorer's name check warns about names DOS tools cannot see.

## 6. Visual debugger

Java source: `view/DebuggerPanelView.java`, `DebugViewModel` and the module `idearm-emu8086`. Rust:
`crates/idearm-emu8086/`, `crates/idearm-infrastructure/src/process/gdb_session.rs`
(`gdb_session.rs` below), `crates/idearm-application/src/debug_project.rs` and `app/src/panels/`. Emulator
tests are in `crates/idearm-emu8086/tests/`.

| Feature | Java source | Status | Proof | Notes |
|---|---|---|---|---|
| Start (`F5`), Continue, Stop (`Shift+F5`) | `DebugViewModel` | Done | `app/src/run/runActions.test.tsx` "starts one debug session of the project when F5 is pressed twice"; `emu8086_debug_session.rs::resume_to_breakpoint`, `::stop_ends_the_session` | Hand check D1, D11. |
| Step Into, Step Over, Step Out | `DebugViewModel` | Done | `emu8086_debug_session.rs::initial_pause_and_step_into`, `::step_over_call`; `emu8086_conformance_regression.rs::nested_calls_and_step_into_over_out` | |
| Pause (`F6`) | `pause()` | Done | `emu8086_debug_session.rs::a_paused_endless_loop_reports_where_it_is`; `app/src/commands/shortcuts.test.ts` | P8, 2026-12-03: `F6`. Hand check D13. |
| Restart debugging (`Ctrl+Shift+F5`) | `menu.run.restartDebug` | Done | `app/src/run/runActions.test.tsx` "restarting the debug session"; `app/src/commands/shortcuts.test.ts` | P8, 2026-12-03: stops the session, waits for its end and debugs the active file again. Hand check D17. |
| Breakpoints: `F9`, the list, remove one, saved in `.idearm/breakpoints.json` | `BreakpointItemViewModel` | Done | `crates/idearm-application/src/breakpoints.rs::toggles_breakpoint_on_and_off`; `crates/idearm-infrastructure/src/persistence/breakpoints.rs::saves_and_loads_breakpoints_round_trip` | Hand check D6. |
| Enable and disable a breakpoint from the list | `BreakpointItemViewModel` | Done | `emu8086_debug_session.rs::a_disabled_breakpoint_does_not_stop_the_program`; `app/src-tauri/tests/backend.rs::a_breakpoint_is_disabled_in_place_and_all_of_them_are_cleared_at_once`; `app/src/state/debugger.test.tsx` | P8, 2026-12-03: a check box per breakpoint; a running session gets the change. Hand check D14. |
| Clear All Breakpoints | `menu.run.clearBreakpoints` | Done | `app/src-tauri/tests/backend.rs::a_breakpoint_is_disabled_in_place_and_all_of_them_are_cleared_at_once`; `app/src/state/debugger.test.tsx` | P8, 2026-12-03: Run menu and a button in the list. Hand check D15. |
| A breakpoint changed while paused counts from the next Continue | `DebugViewModel` | Done | `emu8086_debug_session.rs::a_breakpoint_set_while_paused_stops_on_the_next_resume` | |
| Current line highlighted, with an arrow in the margin | `DebuggerPanelView` | Done | `app/src/state/state.test.ts` "tracks where the debugger is stopped and clears it when the session ends" | Hand check D1 to D3. |
| Registers, 16-bit, in hex and decimal, changed ones highlighted | `RegisterItemViewModel` | Done | `app/src/panels/debugViews.test.tsx`; `crates/idearm-domain/src/debug.rs::detects_changed_registers_and_flags` | Hand check D2 to D4. |
| Registers: binary column | `RegisterItemViewModel` | Done | `app/src/panels/debugViews.test.tsx` "shows a 16-bit register in hex, decimal and binary" | P9, 2026-12-04: for the 16-bit registers. Hand check D18. |
| Registers: right click copies the value in a chosen base | `DebuggerPanelView` | Dropped | none | P9, 2026-12-04: the three bases are on screen and can be selected. |
| Flag badges (CF, ZF, SF, OF, PF, AF, IF, DF) with a tooltip that explains each | `DebuggerPanelView` | Done | `app/src/panels/debugViews.test.tsx` "explains each flag where the pointer rests on it" | P9, 2026-12-04: Java's texts, in both languages. Hand check D18. |
| Registers of 32-bit and 64-bit programs | `RegisterItemViewModel` | Done | `crates/idearm-domain/src/debug.rs::supports_extended_64_bit_registers`; `gdb_session.rs::the_general_registers_are_read_at_every_stop`; `app/src/panels/debugViews.test.tsx` "shows a wide register in hex and decimal, however large" | P9, 2026-12-04: hex and decimal; no binary for a wide register. Hand check D19. |
| Memory dump | `refreshMemoryDump` | Done | `emu8086_debug_session.rs::read_memory_and_stack`; `gdb_session.rs::reads_memory_at_a_flat_address`; `app/src/state/actions.test.ts` "opens the memory view at the data segment on the first stop and reads the same bytes at the next" | P9, 2026-12-04: opens at `DS:0000`, or at the stack pointer of a 32/64-bit program, and shows the same bytes again after every stop. A flat address may be a register name: `tasks.rs::debug_read_memory` looks it up. Hand check D18 and D19. |
| Stack words | `DebuggerPanelView` | Done | `emu8086_debug_session.rs::read_memory_and_stack` | Emulator sessions; empty under GDB. |
| Call stack under GDB, a row opens its line | `CallFrameItemViewModel` | Different | `gdb_session.rs::parses_call_stack_frames` | In the bottom Debugger tab, not beside the stack. The emulator also shows frames in Rust. |
| Watches: add, remove, evaluated at every stop | `WatchItemViewModel` | Done | `gdb_session.rs::evaluates_an_expression`; `emu8086_debug_session.rs::evaluates_watches_written_as_in_the_source`; `app/src/state/debugger.test.tsx`; `app/src/state/actions.test.ts` "reads the watches at every stop" | P8, 2026-12-03: in the Debugger tab of the bottom panel, between the breakpoints and the call stack. As in Java, the list lasts as long as the window. Hand check D16. |
| Disassembly | `DebuggerPanelView` | Done | `emu8086_debug_session.rs::disassembles_from_the_current_instruction`; `gdb_session.rs::disassembles_from_the_program_counter_while_paused` | |
| Program output, and input typed in the console (emulator) | `DebugViewModel` | Done | `emu8086_faults_and_input.rs::a_program_reading_a_line_waits_for_the_user_to_type_it` | The input box of the panel has no test. |
| Backend: the 8086 emulator for DOS programs | `idearm-emu8086` | Done | `emulator_debug_integration.rs::a_student_can_step_through_a_dos_program_and_read_its_registers` | Hand check section D. |
| Backend: Turbo Debugger or CodeView in DOSBox | `idearm-toolchain-dos` | Done | `crates/idearm-toolchain-dos/src/execution/debug_provider.rs::stages_debug_session_with_turbo_debugger`, `::codeview_is_started_for_masm_programs`; `app/src/panels/debugViews.test.tsx` "what a session can do" | P9, 2026-12-04: the debug bar says, in Java's words, that the session lives in the DOSBox window. Hand check D20. |
| Backend: GDB for 32-bit and 64-bit programs | `idearm-toolchain-nasm` | Done | `crates/idearm-application/src/debug_project.rs::launches_gdb_debug_session_for_64_bit_target`; `crates/idearm-infrastructure/tests/local_tools.rs::gdb_stops_at_a_breakpoint_inspects_the_program_and_reports_its_exit_code` (ignored without GDB) | No test of a 32-bit session. |
| The controls follow what the backend can do | `DebugViewModel` | Done | `app/src/state/actions.test.ts`; `app/src/panels/debugViews.test.tsx` "what a session can do" | P9, 2026-12-04: Pause, the three steps and Read follow the capabilities once the session named them. The keys still reach the backend, which refuses. Hand check D20. |
| Emulator faults stop on the line with a reason; an unsupported DOS function is a warning | `idearm-emu8086` | Done | `emu8086_faults_and_input.rs::division_by_zero_pauses_on_the_div_line_with_an_explanation`, `::an_unsupported_dos_function_is_reported_once_and_the_program_goes_on` | |
| Emulator services: INT 21h (00, 01, 02, 06 to 0A, 0B, 25, 2A, 2C, 30, 35, 3F, 40, 4C), INT 10h, 16h, 1Ah, INT 20h | `DosInterruptHandler.java` | Done | `dos_interrupt_handler.rs` (`int21h_*`, `int10h_*`, `int16h_*`, `int1ah_*`) | The same set on both sides. CPU coverage was not compared instruction by instruction. |

Only in Rust: the debug side bar with its own switch; debugging one loose file without a project
(ADR-019); breakpoints follow a renamed file; the emulator derives call frames.

## 7. Known limits of the Java product

The roadmap asks for each to be settled as fixed, kept or dropped. This is what the Rust product does today;
the choice is the owner's (decision P15).

| Limit of the Java product | Rust today | Proof |
|---|---|---|
| Under GDB on Linux the program's input is empty | The same: `gdb_session.rs` starts the program with `< /dev/null` off Windows, and the GDB session does not announce program input. On Windows the program gets its own console. Kept (P15) and documented: user guide §5.6 and the troubleshooting page. | none |
| The explorer shows every file, including `.idearm/` | Fixed on 2026-12-04 (P15): the explorer leaves out the project's own `.idearm` folder and nothing else. | `crates/idearm-application/src/project_files.rs::shows_every_entry_on_disk_but_the_ide_folder_with_folders_first`; hand check E23 |
| On Linux the window controls are unverified on a real desktop | The same. Off Windows the bar is dragged through Tauri's drag region; ADR-020 says that path was never run. | `app/src/workbench/chrome.test.ts` "uses one mechanism per system" (the choice of path only) |
| macOS is untested | The same, and the window has no macOS controls of its own. | none |

## 8. Decisions for the owner

Each line is a group of rows above, with a recommendation. Answer `port`, `keep` or `drop` per line; a
ported line becomes a work item of phase 6.

**Answered on 2026-12-03: the owner accepted every recommendation, P1 to P18, as written.** The order of
the work starts with P4, then P3, then P1.

**Approved by the owner on 2026-12-11**, as the list stood at `45d3d3b`: no row is Partial or Unknown.

Work the student would lose today:

- **P1. Tool Doctor and Add tools folder in the app.** Recommended: port. Without it TASM and MASM can only
  be registered from the command line.
- **P2. New project wizard, `Ctrl+Shift+N`, the welcome page's New Project, and Import Project.**
  Recommended: port the wizard; drop Import from the app if Open Project can offer to create `idearm.toml`.
- **P3. Explorer: new file, new folder, rename, delete, copy path, collapse all, and following changes on
  disk.** Recommended: port; the use cases are tested and only the commands and the UI are missing.
- **P4. Closing the window with unsaved files.** Recommended: port the question. Today the work is lost.
- **P5. Session restore: the window's place and size, the last project, the open files and carets.**
  Recommended: port, kept in the settings folder; drop the per-project `.idearm/workspace.properties`.
  Ported so on 2026-12-04; waiting for the owner's hand check (W23, W24).
- **P6. Project properties** (run environment, debugger, main file, include folders). Recommended: port a
  small dialog.
- **P7. Package (dist) in the Project menu.** Recommended: port; the packagers are tested. Ported on
  2026-12-04; waiting for the owner's hand check C20.
- **P8. Debugger: watches, enable and disable a breakpoint, Clear All Breakpoints, Restart, `F6` for
  Pause.** Recommended: port all five; the sessions already support them. Ported on 2026-12-03; waiting
  for the owner's hand check D13 to D17.
- **P9. Debugger views: binary column, hex for 32-bit and 64-bit registers, flag tooltips, a first memory
  view, controls that follow the backend.** Recommended: port; copy-in-a-base on right click can be dropped.
  Ported so on 2026-12-04; waiting for the owner's hand check D18 to D20.
- **P10. `F12`, `Shift+F12` and the References tab.** Recommended: port both keys with Monaco's own peek
  view and drop the tab. Already listed in the roadmap. Ported on 2026-12-04; waiting for the owner's hand
  check W18 and W19.
- **P11. Academic Center: "Open example" as a project.** Recommended: port; only the command and the button
  are missing. Also: the "Copied" confirmation, the keys inside the Center (`Ctrl+K`, `Alt+Left`,
  `Alt+Right`), previous and next instruction (recommended: drop), and whether a search opens its first
  result (recommended: keep as it is). Done so on 2026-12-04; waiting for the owner's hand check A10 and A11.
- **P12. Encoding: Reopen with Encoding, Save with Encoding, and the line ending in the status bar.**
  Recommended: port, since course files in Windows-1252 are common; also pass the file's encoding to the
  linter. Ported on 2026-12-04; waiting for the owner's hand check W21 and W22.
- **P13. Smaller items.** Open Recent's filter and remove-one (port); lint of the whole project after a
  build (port); `Esc` leaves full screen (port, already in the roadmap); the symbol index follows saved and
  external changes (port, already in the roadmap); the minimap's debug marks (drop). `Esc` was ported on
  2026-12-04 (hand check W20), and the other three later that day (hand check W25, W26 and C21); the
  minimap's debug marks are dropped.

Differences to confirm as intended (recommended: keep all):

- **P14.** The Center is a side bar view with seven layers and replaces the Mnemonics Dictionary; one Run
  group instead of toolbar buttons; a real terminal instead of the line terminal; one click opens a problem;
  theme, language and layout live in the WebView's storage (the user guide §9 must then say so); one
  highlighting grammar for the three dialects (with a new test that compares its words with the catalog);
  whole-line program input instead of KEYS mode; the call stack in the bottom tab; Run always waits for a
  key in DOSBox instead of a separate "Run (keep open)"; the Java smoke variables are not ported.

  Settled on 2026-12-04, each told in the user guide, section 10:

  | Difference | Settled as | Proof |
  |---|---|---|
  | The Academic Center is a side bar view with seven layers and replaces the Mnemonics Dictionary | kept | hand check A1 to A11 |
  | One Run group in the title bar instead of toolbar buttons | kept | `run/run.test.ts` |
  | A real terminal instead of the line terminal | kept | hand check section 3 |
  | One click opens a problem | kept | `ProblemsPanel.tsx`; the guide said double-click and is fixed |
  | Theme, language and layout live in the WebView's storage | kept | the guide's section 9 has the row |
  | One highlighting grammar for the three dialects | **fixed** | it lacked 109 instructions and 8 directives of the catalog; `asmLanguage.test.ts`, "one grammar for the three dialects", compares the grammar with the corpus |
  | Whole-line program input instead of KEYS mode | kept | hand check C-section, program input |
  | The call stack is in the bottom Debugger tab | kept | `debugViews.test.tsx` |
  | Run always waits for a key in DOSBox; no separate "Run (keep open)" | kept | `idearm-toolchain-dos` run plan tests |
  | The Java smoke variables (`IDEARM_SMOKE`, `IDEARM_VISUAL_SMOKE`) | dropped | none needed |

Known limits and the command line:

- **P15.** The four limits of section 7. Recommended: keep the GDB input limit and document it; hide
  `.idearm/` in the explorer; leave Linux window controls to the check of phase 7; macOS stays unsupported. Done on 2026-12-04:
  `.idearm/` is hidden (hand check E23) and the user guide already told the GDB limit.
- **P16.** `scripts/idearm.ps1` and `scripts/idearm.sh` start the Java jar. Recommended: point them at the
  Rust CLI in phase 8, when Rust becomes the product. **Moved to phase 8** on 2026-12-04; it is a step of
  [`release-3.0.0.md`](release-3.0.0.md).
- **P17.** The user guide says `build` is "release by default"; both products default to `debug`.
  Recommended: fix the guide. Fixed on 2026-12-04.
- **P18.** The build timeout stays an environment variable, as in Java. Recommended: keep. Decided by the
  owner on 2026-12-04: it stays `IDEARM_BUILD_TIMEOUT_SECONDS`, with no setting in the UI.

The five rows that were not confirmed from code (the suggestion in a problem's hover, spaces drawn inside
the selection, the status bar in a narrow window, `idearm.toml` after a rename, the explorer's icons) were
settled from code on 2026-12-03 and their rows say how; the owner still looks at the status bar and the
icons. Rows whose proof is "none" need a
test or a hand-check step before they count as proven.

Reviewed on 2026-12-04: the rows that had no proof got a test (three in `cli.rs`, the Problems panel, the
grammar) or a hand-check step (E24, E25, W30). The rows that still say "none" are dropped features, known
limits, the launchers of P16 and `run` forwarding the terminal's lines, which only a Linux program uses.
