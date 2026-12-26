# ADR-025: Assembler and linker adapters that cannot fail

Date: 2026-12-04. Status: Accepted by the owner on 2026-12-04, with the addition of the section "Decision".
It applies to the Rust rewrite.

## Context

In the Java product an adapter may refuse a request. `TlinkLinkerAdapter.link` and `MasmLinkerAdapter.link`
throw `DomainException("toolchain.unsupported-target")` when the target is not DOS MZ or when there is no
object file.

In Rust the ports return a value and nothing else (`crates/idearm-domain/src/port.rs`):

```rust
fn assemble(&self, request: &AssembleRequest) -> ToolInvocation;
fn link(&self, request: &LinkRequest) -> ToolInvocation;
```

So the two Java rejections are gone from the adapters. What still protects a build:

- The target is checked before any adapter is called: `idearm-domain/src/build/compatibility.rs` refuses a
  project whose target its provider does not list in `supports()`. Project setup, Properties and the
  classifier ask the same list.
- An adapter is reached only through its provider, so a TLINK adapter never sees a request of a provider
  that is not Borland's.

What nothing protects: a link request with no object file. No test builds a project without sources, and
this ADR did not find where such a plan would be refused.

## Options

1. **Keep the ports infallible** and keep every rejection before the adapter: the target in the
   compatibility check, an empty source list in the build plan. An adapter stays a pure formatter of
   arguments.
2. **Return `Result<ToolInvocation, CodedError>`** from `assemble` and `link`. Every adapter and every
   caller changes (the adapters of the three toolchains, the plan builder, the test doubles), and each adapter may again refuse
   what it cannot format.
3. **Add a `validate(&request) -> Result<(), CodedError>`** to the ports with a default that accepts, and
   leave `assemble` and `link` as they are. Adapters that have something to refuse override it.

## Recommendation

Option 1, with one addition: the build plan refuses a project with no source to assemble, with a coded
error, and a test proves it.

Reasons:

- The Java rejections checked two things. The target is already checked earlier and in one place, for
  every toolchain, which is better than once per adapter. The empty object list is not a property of one
  linker; it belongs to the plan.
- No adapter today has a request it cannot format. Option 2 pays its cost in every adapter and caller for a
  case that does not exist, and option 3 adds a method nobody would override.
- If an adapter ever meets a request only it can judge (a switch one version of a tool lacks), option 3 can
  be added then without changing `assemble` and `link`.

## Decision

The owner accepted the recommendation (option 1) on 2026-12-04: a refusal is shown as an error in Problems
and in the Build Log, and no build is tried again with another assembler. The owner added how failures
must be reported:

- **Errors the tools report** (syntax errors, link errors) go to Problems, as before.
- **Unexpected failures** must leave a trace. They are: a tool or DOSBox that crashes or closes abruptly, a
  non-zero exit without a diagnostic, and a GDB or emulator session that dies.
  - The Build Log and the Debug Console keep their text after the process is gone, and end with a line
    that says what ended and how: the exit code, that the user stopped it, or that it ended unexpectedly
    and why.
  - The same is appended, in English and with its date, to a small session log in the settings folder:
    `logs/session.log`. It can be read after everything closed. It restarts at 256 KiB and keeps the file
    before it as `session.1.log`.

No signal is reported: on Windows a process that is killed only leaves an exit code, and the runners do
not tell a signal apart on Linux yet. The line says "ended unexpectedly" with the reason the runner gave.

## Consequences

- The session log is written by the shell (`app/src-tauri/src/backend/session_log.rs`) from the event
  that ends each build, run and debug task, so the three kinds of task and the loose-file runs share it.
  The file is `FileSessionLog` in `idearm-infrastructure`.
- The Debug Console's closing line is `programEnding` and a build that fails without a diagnostic says so
  in the Build Log (`build.log.failedSilently`), both in `app/src/panels/buildSummary.ts`.
- The plan test is `planner.rs::a_project_without_an_entry_source_is_refused_and_any_other_plan_links_an_object`:
  a project always has an entry source, so a link request always has an object.

- A new test in `idearm-application`: building a project without sources fails with a coded error before a
  tool runs. If the plan already refuses it, the test only records that.
- The parity checklist row for the adapter-level rejections says where each one is checked now.
- Nothing changes in the ports.
