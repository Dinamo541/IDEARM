# ADR-018: The integrated terminal is a pseudo-terminal drawn by xterm.js

Date: 2026-11-27. Status: Accepted. The automatic proof below passed, and the project owner
gave the explicit yes on 2026-12-03, after the hand check of roadmap phase 3, package B.

## Context

The terminal of the rewrite ran its shell through pipes and showed the output as a log with a text box
under it. A shell that talks through pipes is not interactive: it does not echo, edit its line, complete,
color its output or know the size of the panel, and Ctrl+C cannot reach the command it runs. The owner's
hand check found it showing "Stopped" and taking no input. The vision asks for a terminal that behaves like
the one in VS Code.

Two things had to be proven before code could depend on them, because [ADR-017](ADR-017-rust-and-react-rewrite.md)
records link problems on the `stable-x86_64-pc-windows-gnu` toolchain and a strict Content Security Policy
in the Tauri WebView.

## Decision

- **Backend:** `HostTerminalSession` starts the shell in a pseudo-terminal through the crate `portable-pty`
  0.9 (ConPTY on Windows, a Unix PTY elsewhere), behind the existing `TerminalRunner` port. The port takes
  the terminal size at start (`TerminalSize`), `TerminalSession::resize` changes it, and
  `TerminalSession::send_input` types the text as given, with no line end added. The output stays text:
  the bytes are decoded as UTF-8 as they arrive, escape sequences included.
- **Shell:** `powershell.exe -NoLogo` on Windows; `$SHELL`, or `/bin/bash`, with `TERM=xterm-256color`
  elsewhere.
- **Ownership:** on Windows the shell is assigned to a Job Object that ends its members when it closes, as
  the build tools already are (ADR-002). Elsewhere the process group the shell leads is signalled.
- **Frontend:** `@xterm/xterm` 6.0 with `@xterm/addon-fit` 0.11 draws each terminal, with its DOM renderer.
  The keys xterm.js reports go to `terminal_write` unchanged, and each `output` event is written to xterm.js
  unchanged. The addon computes how many cells fit, and that size goes to `terminal_start` and
  `terminal_resize`.
- **Wire contract:** no type, event or command signature changed. What changed is the meaning of
  `terminal_write` (raw keys instead of lines) and that `columns` and `rows` are now used.

## Evidence (2026-11-27, Windows 11 Pro 10.0.26300, `stable-x86_64-pc-windows-gnu` 1.100.0)

Backend, `cargo test -q -p idearm-infrastructure terminal` (4 tests pass in about 3 s):

- `portable-pty` 0.9.0 builds and links with this toolchain with no extra flag, and starts
  `powershell.exe` in a ConPTY.
- A typed command runs and its output is read back.
- `$Host.UI.RawUI.WindowSize` reports 100x30 at start and 90x20 after a resize.
- Keys typed without a line end are echoed, and colored output arrives with escape sequences.
- Ctrl+C (the character U+0003) stops `ping -t 127.0.0.1`, and the shell takes the next command.
- Dropping the session leaves no process behind: a `ping -t` started in the background is gone.

Frontend, in the application built with `pnpm tauri build --debug --no-bundle` (so with the production
CSP of `tauri.conf.json`, served from `http://tauri.localhost/`), driven through the WebView2 DevTools
protocol:

- xterm.js renders and the PowerShell prompt appears, in the folder of the open project. No
  `securitypolicyviolation` event, no console error and no exception were reported. The CSP was not
  changed: xterm's DOM renderer needs `style-src 'unsafe-inline'`, which Monaco already required.
- A typed command runs; red text is drawn red; Ctrl+C stops `ping -t`; `cls` clears the screen; the up
  arrow recalls the previous command; Tab completes `Get-ChildIt` to `Get-ChildItem`; a program that reads
  one raw key (`[Console]::ReadKey`) gets it.
- Toggling the side bar changed the PTY from 104x8 to 138x8 cells.
- Two terminals in tabs keep their own text; killing one removes its tab; Ctrl+` hides the panel and
  shows it again with its text; the terminal follows the light and the dark theme.
- After the application was stopped, its shell process was gone.

Two facts found by the spike, which the code now depends on:

- **ConPTY asks for the cursor position before the shell can write.** `portable-pty` creates the
  pseudo-console with the inherit-cursor flag, so the first output is `ESC[6n` and nothing else
  comes until the terminal answers `ESC[row;colR`. xterm.js answers by itself through its data event,
  which is one more reason the frontend must send that event to the PTY unchanged. A test without xterm.js
  has to answer too.
- **A process that ignores Ctrl+C passes that on to the shell's commands.** A process started in a new
  process group, as test runners and some launchers start theirs, ignores Ctrl+C, and its children inherit
  that: `ping -t` kept running. The terminal therefore calls `SetConsoleCtrlHandler(NULL, FALSE)` before it
  starts a shell. The IDE is a windowed program with no console of its own to be interrupted from.

## Not yet proven

- The owner's hand check: typing into the real terminal, how it looks, and the feel of history, completion
  and resizing.
- Copy with Ctrl+C on a selection and paste with Ctrl+V. They are left to the WebView's copy and paste
  events, which the DevTools protocol does not reproduce faithfully.
- The `cfg(unix)` code has never been compiled (as in ADR-017).
- Programs that draw the whole screen (a text editor) were not tried.

## Alternatives

- **Call the ConPTY API directly through `windows-sys`**, which the workspace already uses. It avoids a
  dependency and its transitive crates, but needs about 200 lines of unsafe code for the pipes, the
  attribute list and the process creation, and a separate Unix implementation. Worth it only if
  `portable-pty` stops building on this toolchain.
- **Another PTY crate** (`conpty`, `winpty-rs`): Windows only, so the Linux build would need a second one.
- **Stay on pipes:** costs nothing, and fails every item of the hand check.
- **xterm's WebGL renderer** would be faster on heavy output but needs a canvas context and its own addon;
  the DOM renderer is enough for a shell and already works under the CSP.

## Consequences

- `portable-pty` (MIT) brings `filedescriptor`, `serial2`, `shared_library`, `winreg` 0.10, `winapi`,
  `downcast-rs`, `shell-words`, `lazy_static` and, on Unix, `nix` with its `cfg_aliases` into the lock
  file. By `cargo tree --format "{p} {l}"` all are MIT or MIT/Apache-2.0, except `serial2`, which is
  BSD-2-Clause or Apache-2.0. `@xterm/xterm` and `@xterm/addon-fit` are MIT by `pnpm licenses list`. The notices file of phase 4 must list them.
- `portable-pty` loads a `conpty.dll` found beside the executable in preference to the system one. IDEARM
  ships none, so the system ConPTY is used; the installer must not add one by accident.
- A terminal that is closed or whose application dies takes everything it started with it.
- Workbench shortcuts made of Ctrl and one letter go to the shell while a terminal has the keyboard, except
  Ctrl+B and Ctrl+J. Function keys and every other shortcut still run their commands.
