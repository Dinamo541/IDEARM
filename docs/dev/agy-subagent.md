# Antigravity CLI (`agy`) as a code-writing subagent

Status: **proposal**, tried on 2026-12-25 with `agy` 1.6.1 on Windows 11, in the worktree
`.claude/worktrees/agy-smoke`. Not yet used for a real work package. It follows the rules for code-writing
subagents in [`docs/product/roadmap.md`](../product/roadmap.md), with the differences listed below.

## What was verified

- In print mode (`-p`) a command that would ask for confirmation is denied, and the run ends there with an
  empty answer. Only commands matched by an allow rule run.
- On Windows a rule must match the **whole command line**. `command(git status)` allows `git status` and
  nothing else, so `git status --short` was denied. A rule that covers arguments is written as
  `command(regex:...)`; the pattern is matched against the whole line.
- With [`scripts/agy-settings.json`](../../scripts/agy-settings.json) and `--mode accept-edits`:
  - a file was written in the worktree;
  - `git status --short`, `cargo --version` and
    `cargo fmt --all --check --manifest-path idearm-next/Cargo.toml` ran, each with exit code 0;
  - `git branch -a` was refused by the deny rule, and the run went on;
  - `git status --short; whoami` and `Set-Location idearm-next; cargo fmt --all --check` were denied, because
    the allowed patterns accept no `;`, `&`, `|`, quotes or spaces inside an argument.
- `agy` has no working-directory parameter and adds `Set-Location` by itself, which is denied. The brief must
  tell it to stay in the worktree root and pass `--manifest-path idearm-next/Cargo.toml`.

Not tried: `cargo test`, `cargo check` and `cargo clippy` (the same rule as `cargo fmt`, but a first build in
a worktree takes long), anything with `pnpm` (no rule is written for it), and `--mode auto`.

## How the orchestrator runs it

1. The orchestrator creates the worktree and its branch, and runs
   `git merge --ff-only feature/rust-react-migration` there. `agy` cannot: every git command that changes
   the repository is denied.
2. From the worktree root:

   ```powershell
   agy -p "<brief>" --mode accept-edits --settings <repo>\scripts\agy-settings.json `
       --output-format stream-json --print-timeout 600s
   ```

   `--settings` applies to that run only and is never saved. Never use `--dangerously-skip-permissions`.
3. The brief is the one every subagent gets, plus: do not change directory, do not chain commands, run each
   command as its own call, and use `--manifest-path idearm-next/Cargo.toml` for `cargo`.
4. Read the last `result` event. A `denied_actions` entry means the run stopped early; what `agy` wrote before
   it is still in the worktree.
5. The orchestrator reviews the diff, runs the checks itself and commits in the worktree, naming Antigravity
   in the commit message. Then it merges and removes the worktree, as for any other subagent.

## Differences from the other subagents

- `agy` does not commit; the orchestrator does, after its own checks.
- `agy` sends the files it reads to Google's service. Use it only for files that are already public in this
  repository, never for anything under `spikes/out/` or the user's reference projects.
- Its result is reviewed like any contribution: the checks the brief names are run again by the orchestrator.
