# ADR-025: Assembler and linker adapters that cannot fail

Date: 2026-12-04. Status: Proposed. The owner approves it. It applies to the Rust rewrite.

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

## Consequences

- A new test in `idearm-application`: building a project without sources fails with a coded error before a
  tool runs. If the plan already refuses it, the test only records that.
- The parity checklist row for the adapter-level rejections says where each one is checked now.
- Nothing changes in the ports.
