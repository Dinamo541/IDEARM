# History

This folder is the project's archive. Nothing here is current guidance: the files describe plans, reviews
and results of the Java application as they stood when they were written, and they are kept unchanged
(only relative link targets were fixed when the files moved here on 2026-11-27). For what to do now, read
[`PLAN.md`](../../PLAN.md), [`docs/product/vision.md`](../product/vision.md) and
[`docs/product/roadmap.md`](../product/roadmap.md).

The dates come from each file's own text. Where a file states none, the date of its first commit is given
and marked as such.

| File | What it is | Written |
|---|---|---|
| [`technical-plan.md`](technical-plan.md) | The original technical plan of the Java IDE: analysis, requirements, domain model, architecture, roadmap and risks. The rules in `PLAN.md` §2 and ADR-001 to ADR-008 cite its sections. | 2026-09-14 |
| [`action-plan.md`](action-plan.md) | Prioritized work list from a full review of every module, with phases and done criteria. | Created 2026-09-21; its items carry status notes added later |
| [`window-management-review.md`](window-management-review.md) | Verification of window management and branding: native Windows integration, behavior, checks performed and limits. | Sections dated 2026-09-23 and 2026-10-02 |
| [`assembly-ide-parity-plan.md`](assembly-ide-parity-plan.md) | Plan to reach parity with the professor's Assembly IDE and to modernize the editor. | 2026-10-13 |
| [`team-integration-status.md`](team-integration-status.md) | Integration review of the parallel tasks that followed the parity plan: owners, scope and acceptance status. | 2026-10-14 |
| [`8086-debug-parity-results.md`](8086-debug-parity-results.md) | Conformance and parity results of the 8086 debugger in `idearm-emu8086` (task B of the parallel work). | 2026-10-14 |
| [`editor-parity-spike.md`](editor-parity-spike.md) | Spike report on editor parity with Monaco, comparing JavaFX WebView and standalone browser hosting; an addendum to ADR-005. Its code is in `spikes/editor-parity/`. | 2026-10-14 |
| [`idearm-debugger-visual-review.md`](idearm-debugger-visual-review.md) | Review of the visual debugger panel of the Java app and its layout improvements. | 2026-10-14 |
| [`debug-lifecycle-review.md`](debug-lifecycle-review.md) | Review of the run and debug lifecycle in the application layer (task D): the duplicate debug exit line and its root cause analysis. | No date in the file; first commit 2026-10-14 |
| [`plan-history.md`](plan-history.md) | Sections 7 (roadmap and status, every dated entry and phase checklist), 9 (next steps and handoff notes) and 11 (open questions) of `PLAN.md`, copied verbatim before `PLAN.md` was shortened. | Dates in the text run from 2026-09-14 to 2026-11-27; copied 2026-11-27 |
| [`roadmap-to-phase-3.md`](roadmap-to-phase-3.md) | `docs/product/roadmap.md` as it stood when phases 0 to 3 were done or merged, with every item and tick of those phases. The current roadmap was restructured from it. | Written 2026-11-27; copied 2026-11-28 |

Some of these files link to absolute `file:///` paths of the machine they were written on. Those links
were left as they are.
