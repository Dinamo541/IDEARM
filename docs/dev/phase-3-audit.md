# Audit of roadmap phase 3 (2026-11-28)

Roadmap phase 4 asked what proves each item that phase 3 left unticked. Two read-only subagents read the
code and the tests on `feature/rust-react-migration`. Paths are relative to the repository root
(`idearm-next/` when this was written). "Owner" means
only the hand check in [`hand-check.md`](hand-check.md) can prove it.

Tests marked *local tools* are `#[ignore]`d. They passed on 2026-11-28 on the owner's machine:
`cargo test -q -p idearm-app -- --include-ignored` (57 passed) and
`cargo test -q -p idearm-cli --test local_tools -- --include-ignored` (5 passed).

## A. Academic Center (merge `f9853a8`)

| Item | Verdict | Commit | Proof |
|---|---|---|---|
| Entries for every kind of entity | Proven | `b62758c` | `crates/idearm-application/src/knowledge/entry.rs::every_entity_of_the_corpus_has_an_entry_in_both_languages`, `browse.rs::each_layer_lists_its_own_entities_and_none_is_empty` |
| Search | Proven | `e3c59e4`, `71ed00f` | `knowledge/search.rs` (14 tests), `app/src/academic/center.test.ts` "searches across every layer" |
| Filters with smart retention | Proven | `b62758c`, `71ed00f` | `browse.rs::a_filter_that_shows_the_opened_entity_is_kept`, `::a_filter_that_hides_the_opened_entity_is_reset` |
| Deep links from hover and `Shift+F1` | Proven since 2026-12-11; owner for Monaco | `375c4be`, `b6381d5`, `82ca949` | The hover carries the entry id (`editor/document.rs`) and `Shift+F1` reaches its command (`app/src/commands/shortcuts.test.ts`). `app/src/academic/deepLinks.test.tsx` "the link under a hover" runs the link's command and "Shift+F1" opens the entry of the word the editor reports. Monaco drawing and dispatching the link, and `getWordAtPosition`, are seen only by hand (A5 to A7). |
| Sources on entries, Sources page | Proven since 2026-12-11 | `05b00b1`, `92db7c4`, `3d25284`, `82ca949` | `entry.rs::an_entry_shows_the_sources_the_corpus_cites_for_it`, `entry.rs::every_entity_of_the_corpus_shows_a_source`, `app/src-tauri/src/backend/knowledge.rs::the_sources_page_lists_the_works_of_annex_g_and_the_works_the_corpus_cites`, `deepLinks.test.tsx` "the way to the Sources page". |
| Java scenarios ported | Proven since 2026-12-11 | `b62758c`, `e3c59e4`, `3d25284`, `d357cfb` | All 24 have a counterpart. The ones that were ported in part are complete: `browse.rs::the_architecture_of_a_project_stays_selected_for_16_32_and_64_bits`, `browse.rs::an_opened_entity_of_any_kind_lands_on_the_list_of_its_own_layer`, and in `app/src/academic/center.test.ts` "takes each architecture, from the filter and from the project of the word that is opened" and "brings the layer of the entry to the front for an entity of every kind". |
| English and Spanish | Proven | `e3c59e4`, `b9c6e6a` | `backend/knowledge.rs::every_code_an_entry_carries_has_a_text_in_both_languages`, `app/src/i18n/i18n.test.ts` |

Intended difference from Java: the corpus is offered as seven layers, not three.

## C. One-click Run (merge `6e203f5`)

| Item | Verdict | Commit | Proof |
|---|---|---|---|
| Button enabled and disabled | Proven | `101621d`, `2579538` | `app/src/run/runActions.test.tsx` "the toolbar", `run.test.ts` "the Run button" |
| Save, build, run; never an older program | Proven | `2579538`, `0d8d916` | `runActions.test.tsx` "starts nothing when a document cannot be saved", `crates/idearm-application/src/run.rs::a_failed_build_launches_nothing_even_when_an_older_program_exists`; end to end with *local tools* in `app/src-tauri/src/backend/run_file.rs` |
| One session | Proven | `2579538`, `25d649b` | `runActions.test.tsx` "starts one session when it is pressed twice", `backend/tasks.rs::only_one_program_runs_at_a_time_and_a_build_is_not_one` |
| Stop | Partly, owner | `101621d` | The button is drawn and `tasks.rs::a_run_stopped_before_it_started_ends_as_stopped` passes. No test stops a session that is running. |
| Classifier | Proven | `0d8d916`, `3d4f456` | `crates/idearm-application/src/classify.rs` (16 tests) |
| Asks once and remembers | Proven | `0d8d916`, `2579538` | `implicit_project.rs::an_answer_is_remembered_for_its_file_and_survives_a_new_session` |
| Writes nothing into the folder | Proven | `0d8d916`, `3d4f456` | `implicit_project.rs::a_loose_source_is_prepared_as_a_project_without_writing_into_its_folder`, `crates/idearm-infrastructure/src/workspace/source_mirror.rs` |
| Session and exit code | Proven; seen in DOSBox by the owner | `101621d`, `2579538` | `run.test.ts` "the session of a program" |

The answer to an unsure file is kept per file inside the record of its folder (ADR-019). An implicit project
does not copy run-time data files, as ADR-019 states.

## D. VS Code-like editor (merge `9a23a5e`)

| Item | Verdict | Commit | Proof |
|---|---|---|---|
| Welcome page in a short window | Partly, owner | `e15050f` | `app/src/styles/tokens.test.ts` and `workbench.test.tsx` read the CSS and the markup. Nobody has seen it run. |
| Shortcuts | Proven | `b6381d5`, `782c153` | `app/src/commands/shortcuts.test.ts` "reach their commands". Every binding the page marks as done has a handler in `workbenchCommands.ts`; F12, Shift+F12, Esc in full screen and Ctrl+Shift+N are marked as not done and have none. Monaco's own editing keys have no test. |
| `debug.executable.unreadable`, editor markers | Proven | `ae0f0de` | `i18n.test.ts`, `app/src/editor/markers.test.ts` "speak the language of the UI" |
| Recent items | Proven | `edfafcf`, `d1c7f1b` | `crates/idearm-application/src/recent_items.rs::every_opened_file_is_remembered_whether_it_belongs_to_a_project_or_not` |

Title bar: the spike of ADR-020 drove the wave 2 bar on the primary monitor at 100 %, not the current
`TitleBar.tsx`, and `app/src-tauri/src/window_chrome.rs` has no test. The owner's check repeats all of it.

## E. Debugger parity (merge `5f05593`)

| Item | Verdict | Commit | Proof |
|---|---|---|---|
| Variable values | Proven, in the hover | `548fbb8`, `fbfacb7` | `crates/idearm-emu8086/tests/debug_session_port.rs::a_variable_is_read_through_ds_as_a_byte_or_a_word`, `editor/hover.rs::a_variable_shows_its_live_value_while_a_debugger_is_paused`; end to end with *local tools* in `app/src-tauri/tests/backend.rs`. There is no variables view as in Java. |
| `Resumed` | Proven for the emulator | `548fbb8` | `debug_session_port.rs::resumed_is_reported_only_by_the_commands_that_run_freely`. Not checked for the GDB session. |
| The 64-line match | Proven | `548fbb8` | `tests/source_map.rs::a_listing_line_is_matched_at_most_64_source_lines_ahead` |
| The empty `dist` folder | Proven | `6dedc73` | `crates/idearm-infrastructure/src/workspace/dist_packager.rs::an_empty_dist_folder_without_the_marker_is_accepted` |
| The addressing mode | Proven | `548fbb8`, `38efb3b` | `process/gdb_session.rs::memory_is_addressed_flat_before_any_register_is_known`, `backend/tasks.rs::the_memory_addressing_is_the_one_the_session_declares` |
| The DX test | Proven | `548fbb8`, `9480518` | `crates/idearm-emu8086/tests/emulator_debug_integration.rs::dx_holds_the_offset_of_message_in_the_hello_example`. DX is 0000h before and after the instruction, which is why the owner saw no change. |
| Highlighted registers | Proven; seen by the owner | `38efb3b` | `app/src/panels/debugViews.test.tsx` "are highlighted until a stop that leaves them as they were" |

## Gaps

These are candidates for phase 6, not fixes of phase 4:

- no variables view, only the hover;
- no test stops a running session, drives the current title bar, or covers Monaco's editing keys;
- `Resumed` in the GDB session is not compared with Java.
