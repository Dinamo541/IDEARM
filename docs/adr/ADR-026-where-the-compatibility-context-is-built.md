# ADR-026: Where the compatibility context is built

Date: 2026-12-04. Status: Accepted by the owner on 2026-12-04, as proposed. It applies to the Rust rewrite.

## Context

A `CompatibilityContext` says what a document is written for: CPU generation, processor mode, features,
dialect, platform, ABI and debug backend. Completion, hover and Explain use it to say whether an
instruction or a directive is available ([ADR-014](ADR-014-compatibility-resolution.md)).

The type lives in the language layer on both sides. What differs is the function that builds one from a
project:

- Java: `CompatibilityContext.from(TargetProfile, targetCpu, ToolchainSelection, DebugConfiguration, ...)`,
  a static method of the type, in `idearm-language`.
- Rust: `compatibility_context(profile, target_cpu, toolchain, debug, features)` in
  `crates/idearm-application/src/compatibility.rs`, with its three tests.

Both are possible in Rust: `idearm-language` already depends on `idearm-domain`, so the function could
move without a new dependency.

## Options

1. **Leave it in application.** The language crate keeps the type and its resolution rules; the mapping
   from a project to a context is a use-case concern, next to the queries that call it.
2. **Move it to language**, as in Java, as `CompatibilityContext::from_project(...)`.
3. **Move it to domain.** Not possible as it stands: the context type is in language, and domain must not
   depend on language.

## Recommendation

Option 1: leave it where it is.

Reasons:

- The function reads project types (`TargetProfile`, `ToolchainSelection`, `DebugConfiguration`) and
  nothing of the language's own data. The language crate uses the domain today only for small shared
  types; putting project mapping there widens what language knows about projects.
- Its only callers are the editor queries of `idearm-application`. Nothing in language needs a context
  made from a project; language builds its own from a CPU level (`to_compatibility_context`).
- Moving it changes no behaviour and costs a move of code and tests. Parity with the Java layout is not a
  goal by itself (ADR-017).

## Consequences

- No code changes. The roadmap item is closed by recording the difference as intended.
- `docs/dev/architecture.md` says that the context type is in language and that application builds one
  from a project.
- If a second caller outside application appears (the CLI printing compatibility, for example), it calls
  the application function; the question is reopened only if a crate below application needs it.
