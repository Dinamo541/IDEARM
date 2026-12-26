# Verified facts (do not re-investigate)

Copied verbatim from `PLAN.md` §8 on 2026-11-27 (roadmap phase 2); only the link targets were changed.
Add new facts here, with the date and how they were verified.

Details and numbers: `spikes/REPORT.md`, in the tag `v2-java-final`.

**Reference projects**
- Mastermind uses **MASM 6.11**, not TASM. Its `build.py` builds a single file inside DOSBox, mounts the project
  root with write access, and its `--package` bundles MASM with the sources. `debug.py` calls a non-existent
  `build._cleanup`. `src/main.asm` never terminates the program; `Extras.asm` defines a second `main`.
- Turtoria downloads TASM from an unofficial mirror and uses DOSBox Staging; Architecture_Project_2 ships TASM
  binaries next to its sources and opens non-8.3 resource files (`inv_bottom.spr`) at run time.

**Tools**
- `ML.EXE` 6.11 is a Win32 console binary and runs natively (≈ 20–60 ms per file). `LINK.EXE` 5.31 is DOS-only and
  **prompts for input unless its command line ends with `;`**. Objects are OMF; executables are DOS MZ, which do
  not run on 64-bit Windows.
- Exit codes: TASM 0 = clean, 1 = errors, 2 = fatal · TLINK 1 on error · LINK 5.31 2 on error · ML 1 on error.
- **TLINK writes the .EXE even when linking fails.** Decide success by exit code, never by output existence.
- Diagnostic formats (all captured in `fixtures/diagnostics/`):
  - TASM: `**Error** S:\ERRSYM.ASM(12) Undefined symbol: PRINTNUMBER` · `**Fatal** S:\NOEND.ASM(19) Unexpected end of file encountered` · `**Fatal** Command line: Can't locate file: S:\NOFILE.ASM` · `*Warning* S:\WARN.ASM(7) Reserved word used as symbol: LENGTH` (warnings need `/w2`)
  - TLINK: `Error: Undefined symbol PRINTNUMBER in module S:\EXTERN.ASM` · `Error: HELPER defined in module S:\DUPA.ASM is duplicated in module S:\DUPB.ASM` · `Warning: No stack`
  - ML 6.11: `C:\...\ERRSYM.ASM(12): error A2006: undefined symbol : printNumber` · `C:\...\WARN.ASM(3): warning A4011: multiple .MODEL directives found : .MODEL ignored`
  - LINK 5.31: `C:\OBJ\EXTERN.OBJ(C:\...\EXTERN.ASM) : error L2029: 'printNumber' : unresolved external` · `LINK : warning L4021: no stack segment` · with response files it echoes `Object Modules [.obj]: ...` prompt lines
- **TASM does not reject 80186 instructions under `.8086`:** it silently expands them into 8086 sequences. ML 6.11
  reports A2001/A2070. The CPU-baseline lint must live in the IDE.
- MASM 6 makes every `PROC` public, so two modules with `main PROC` fail in LINK (L2025); TASM only reports symbols
  declared `PUBLIC`.
- **TASM's MASM mode and MASM 6.11 are not interchangeable:** `loadmap.asm` builds cleanly with TASM 3.2/4.1 (3.5 s
  session) but ML 6.11 reports 15 errors.
- Listings (`.LST`) from both assemblers give line number, offset and bytes per source line; MAP files give the
  segment layout and entry point.
- TASM, TLINK and ML accept LF-only line endings and UTF-8 bytes in comments and strings.
- Response files work: `TASM @FILE`, `TLINK @FILE` (one long line or `+` continuation), `LINK @FILE` (`+` continuation).

**DOSBox family**
- DOSBox-X `-silent -exit -fastlaunch` runs headless: one program assembled and linked from Java in ≈ 1.5 s.
  DOSBox 0.74-3 has no silent mode, but **`SDL_VIDEODRIVER=dummy` + `SDL_AUDIODRIVER=dummy` hide it** (TASM HELLO
  in 1.8 s, correct artifacts and exit codes). **Staging crashes with the dummy driver** (`0xC0000409`), so it cannot
  build hidden. `-noconsole` is Windows-only (S7).
- **`config -securemode` as the last `[autoexec]` line after the mounts** blocks `MOUNT`/`IMGMOUNT`/`BOOT` in 0.74-3,
  DOSBox-X 2026.08.31 and Staging 0.82.2, and later batch lines keep running (S7).
- `memsize` 1–63 works in every dialect; 0.74-3 clamps 64 to 63 (S7).
- ML 6.11 runs inside DOSBox 0.74-3 when `DOSXNT.EXE` (MASM `BIN`) is on the DOS `PATH` (S7).
- 0.74-3 and Staging both ship as `dosbox`/`dosbox.exe` without a Windows version resource; their version text
  (`DOSBox 0.74-3`, `dosbox-staging 0.82.2`) is inside the binary beyond the first 512 KB (S7).
- **Linux (Ubuntu 24.04, 2026-09-22):** apt's `dosbox` is 0.74-3; with no display at all it does not fail but runs
  without a window (SDL falls back, exit 0). A program run by GDB inherits GDB's stdin, which carries MI commands:
  give it `< /dev/null` through `-exec-arguments` (GDB starts it through a shell). JavaFX tests and the IDE run under
  `xvfb-run`; maximize/restore/minimize checks fail there even with Openbox (real desktop still to check).
- `mount X "path" -ro` is honored by DOSBox-X and Staging and **ignored by DOSBox 0.74-3**.
- Host paths with spaces and non-ASCII characters **cannot be mounted reliably** (only DOSBox 0.74-3 with an ANSI conf
  worked) → always mount an ASCII-only staging folder.
- A DOS program can open a long file name only in DOSBox-X with `[dos] lfn=true` (both the classic and the LFN API
  then work).
- **A redirection inside `IF` creates its file even when the condition is false** → use environment variables as
  flags in generated batches.
- Staging localizes shell messages to the host language → never parse DOS shell output.
- `>` redirection captures tool output and DOS program output.
- **The `[autoexec]` section is copied into a 4 KiB AUTOEXEC.BAT.** A longer one aborts the emulator with
  `E_Exit: SYSTEM:Autoexec.bat file overflow`, so anything long (the 1..255 errorlevel ladder) belongs in a batch
  file on the mounted drive. Verified 2026-09-15 with DOSBox-X 2026.08.31.
- **A batch started from autoexec without `call` never returns**, so a trailing `exit` never runs and the emulator
  stays at the DOS prompt after the program ends. Use `call NAME.BAT`, and end the batch with `exit` as well.
- The exit-code ladder reproduces a program's exact DOS status: a program ending with `AH=4Ch, AL=7` is reported
  as 7 through the `EXITCODE.TXT` sentinel.
- DOS matches file names case-insensitively, so batches and response files written in lower case (`run.bat`,
  `s001.rsp`) work in DOSBox-X, while every file DOS creates comes out upper case (`MAIN.OBJ`).

**Native toolchain (MSYS2 UCRT64, verified 2026-09-16/17)**
- MSYS2's ld 2.46 emulates only `i386pep` and `i386pe` (no ELF output) but reads `elf64-x86-64` and `elf32-i386`
  objects. It links directly against DLLs: `-LC:/Windows/System32 -lkernel32` (64-bit), `-LC:/Windows/SysWOW64`
  (32-bit). PE32 imports need `--enable-stdcall-fixup` to silence the `_ExitProcess@4` warning.
- NASM's `win32`/`win64` formats only support `cv8` debug information, which GDB 17.2 does not read
  ("No symbol table is loaded"). ELF objects with `-g -F dwarf`, linked into a PE, give GDB source lines.
- With DWARF, ld reports `<compilation folder>\/<source as given to NASM>:<line>:(.text+0x1): undefined reference`;
  NASM's compilation folder is the source's own folder, so only the part after the `/` join is a usable path.
- ld prints its full path as the message prefix (`C:\msys64\ucrt64\bin\ld.exe: ...`), and a missing entry symbol is
  only a warning; the output program then starts at the beginning of `.text`.
- `cmd /c start "" /wait cmd /c run.cmd` opens a console window but does not return the program's exit code; the
  batch writes it to a file. An access violation arrives as `-1073741819` (`0xC0000005`).
- GDB/MI reports `exit-code` in octal. `-gdb-set new-console on` gives the debuggee its own window on Windows.
  `-data-list-register-values x` lists 92 registers on amd64, including FPU, vector and pseudo registers.
- GDB/MI answers are read by one thread: a listener running on that thread must not wait for another answer.
- DOSBox-X 2026.08.31 declares its version only in its Windows version resource (`ProductVersion`), near the end of
  its 23 MB executable.
- On the module path, `ServiceLoader.load(X.class)` throws unless the calling module declares `uses X`; the class
  path does not check this.

**Assembler listings**
- **TASM's first listing column counts listing lines, not source lines.** Lines from an `INCLUDE` (marked with a
  nesting digit in column 1) and continuation lines of a long `DB` both take numbers, so later numbers drift from
  the source (real example: `MOV AX, @DATA` on source line 9 is listed as line 15). Match listing text to the
  source instead.
- TASM rewrites runs of spaces as tabs in the echoed source text, even inside string literals; compare with
  whitespace collapsed. Relocatable bytes carry markers (`0000s`, `0000r`, `0000e`).
- ML 6.11 listings print no line numbers: ` 0000  B8 4C00` for code and tab-indented text for lines without code.
- Data and code segments both start at offset 0000; only code-segment lines may be mapped to execution addresses.

**Processes**
- `Process.destroy()` stops DOSBox-X in ≈ 120 ms. Without a Job Object, DOSBox stays running when its owner dies; a
  Job Object created through Java's FFM API (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) kills it.
- Child output must always be redirected (read or discarded); inherited handles keep the parent's pipes open.
- **A file lock is per JVM, not per call:** a use case that holds the project and delegates to another one locks
  the same file twice and `tryLock` reports the caller's own lock as busy. The workspace lock is therefore
  re-entrant for the thread that owns it, and still refuses any other thread.
- A child process inherits the whole machine environment unless it is cleared: builds pass an explicit allowlist so
  `INCLUDE`, `LIB`, `TASM` or `MASM` cannot make the same project build differently on another machine.
- **On Windows, watching a folder keeps a handle on it**: a watched folder that is deleted stays "pending delete"
  and a new folder with the same name cannot be created until the watch key is cancelled. Watch the project root
  recursively (`ExtendedWatchEventModifier.FILE_TREE`) instead of each subfolder.
- `Files.move` does nothing when source and target differ only in letter case on Windows (they are the same file);
  a case-only rename needs a temporary name in between.
- **`Path.toRealPath()` expands Windows 8.3 short names**, so comparing it with `toAbsolutePath().normalize()` takes
  a short path (`C:\...\JOSPRE~1\...`) for a link. `toRealPath(LinkOption.NOFOLLOW_LINKS)` also expands them but does
  not resolve links or junctions: the two differ only when a link is on the way (verified 2026-09-22, JDK 25).
- `SHFileOperationW` with `FOF_ALLOWUNDO | FOF_WANTNUKEWARNING` sends entries to the Recycle Bin and asks before
  destroying anything it cannot recycle (x64 `SHFILEOPSTRUCTW`: 56 bytes; `wFunc` at 8, `pFrom` at 16, `fFlags` at 32).

**Java platform and editor (IDEARM 2.x, in the tag `v2-java-final`)**
- JavaFX 25 requires JDK 23+; on JDK 25 it needs `--enable-native-access=javafx.graphics` to avoid a warning.
- ResourceBundle lookups use explicit per-language bundles (no base bundle): `ResourceBundle.Control` cannot be used
  from a named module, and the JVM default locale on this machine is Spanish.
- RichTextFX 0.11.5 does not start on JavaFX 25; 0.11.7 does. With per-paragraph highlighting, typing in the 104 KB
  `loadmap.asm` takes p95 11 ms (incubator `CodeArea`: 33 ms). Re-highlighting the whole file per keystroke is too slow.
- javafx-maven-plugin 0.0.8 does not put `jfx-incubator-*` artifacts on the module path, and `javafx:run` does not
  compile (use `compile javafx:run`).

**Start of the Rust app (measured 2026-12-05 on the owner's PC, five starts each)**
- Times are counted from the first line of the program to the call that shows the window ("shown") and to
  two frames after the last session is back ("ready"); they are the `startup` lines of `logs/session.log`.
  The time Windows takes to create the process, and the moment the frame reaches the screen, are not in them.
- Release build, nothing to restore: shown after 487 to 979 ms (median 604), ready after 987 to 1462 ms
  (median 1081). Release build restoring `examples/hello` with `src/main.asm`, maximized: shown after 440 to
  637 ms (median 561), ready after 1132 to 1261 ms (median 1231).
- Debug build against a running Vite server, as `pnpm tauri dev` leaves it once compiled: shown after 456 to
  531 ms (median about 500), ready after 1142 to 1723 ms (median about 1200).
- The session log has a second line since 2026-12-13, `startup: on screen ...`: when the first frame (the
  skeleton) and the first text (the workbench) reached the screen, from the browser's paint entries. Debug
  build on the owner's PC, first run of a new WebView2 profile: first text on screen 4286 ms after the start
  with the GPU ("ready" 4282 ms) and 3384 ms with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--disable-gpu`
  ("ready" 3414 ms). Software rendering alone does not delay the screen on this PC. In Windows Sandbox the
  owner saw an empty window for 14 to 48 s with "ready" logged at 6.23 s (MSI from e239f09). Measured there
  on 2026-12-14 (MSI from d62d6d0): on the page's clock, ready after 4418 ms and first frame on screen after
  35556 ms, so the wait is WebView2's presentation, not the page. Windows Sandbox has a virtual GPU by default
  (Microsoft's `.wsb` documentation). Without it (`<vGPU>Disable</vGPU>`, same MSI, 2026-12-14) two starts put
  the first frame on screen after 868 and 764 ms of the page's clock, 8642 and 7659 ms after the start, of which
  7807 and 6604 ms are before the window shows. That GPU is the likely cause; the same guest was not tried with it.
- "Could not find the WebView2 Runtime" on a Windows that has the runtime: the `EBWebView` value of
  `HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\ClientState\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}` names a
  version folder that does not exist. Proven in Windows Sandbox on 2026-12-14: it named 158.0.4370.61, only
  159.0.4402.55 was there, and changing that value alone ended the error. The Sandbox's base image was rebuilt
  on 2026-12-13 at 05:11 with the Windows update KB5143579; the owner's run before that had no error.
- The AppImage needs a CPU that reports AVX. Seen in the VirtualBox guest `IDEARM-Ubuntu-26.04` (Ubuntu
  26.04.1) with the AppImage of run 49508183308 (`2876048`): on 2026-12-18, while VBS on the Windows host hid
  AVX from the guest, `./IDEARM_*.AppImage` ended with `Illegal instruction (core dumped)`, exit 132, at
  `vpxor %xmm0,%xmm0,%xmm0` in the `libglib-2.0.so.0` the AppImage carries; the `.deb` of the same run opened
  on that guest. On 2026-12-25, with VBS off and `avx` in `/proc/cpuinfo`, the same file opened, built and ran
  a `linux-elf64` project, and `nasm -v` and `git --version` worked in its terminal. `libfuse2t64` was not
  installed in either run. The report is `~/idearm-check/results.md` in that guest, not in this repository.
- On the page's own clock the skeleton is in the page 50 to 150 ms after the page begins to load: most of
  the time before the window shows is WebView2 starting, not the page.
- A window created with `visible: false` and maximized while hidden is not shown by `maximize()`; `show()` then
  shows it maximized (tao on Windows 11, Tauri 2.12). Before `show()` the process has one visible top-level
  window, tao's own 6 x 6 "Tao Thread Event Target", which draws nothing.
- A maximized window without decorations keeps one pixel out of its client area on each edge where a
  taskbar hides itself (tao 0.37.3, `WM_NCCALCSIZE`: "keep a 1px for taskbar auto-hide to work"). Nothing
  paints that pixel: after a start in the maximized state it was white, the last row of the screen
  (`ffffff` at y = 1079 of 1080, release exe, 100 % and 125 %, 2026-12-05); kept by force and maximized
  while shown it was `000000` (2026-12-06). `window_chrome.rs` lays a strip over it, a layered pop-up window
  owned by the main one, `WS_EX_TRANSPARENT`: the last row is the colour of the page and the taskbar still
  comes up under the pointer (debug exe, 2026-12-06). tao asks `ABM_GETAUTOHIDEBAR` for each edge; on
  2026-12-06 it answered 0 on every edge of this PC although `ABM_GETSTATE` said the taskbar hides itself,
  and the client area reached the last row.
- Painting outside the client area (`GetWindowDC` on `WM_NCPAINT`, default drawing left out) turns off the
  frame DWM composes for the window for good: `DWMWA_NCRENDERING_ENABLED` reads 0 afterwards, and once the
  window is restored Windows draws its old frame, light blue (`b9d1ea` active, `d7e4f2` inactive), at once.
  Setting `DWMWA_NCRENDERING_POLICY` to `DWMNCRP_ENABLED` on restore does not bring it back: the attribute
  stays 0 and the blue frame returns when the window is activated again (3 of 5 runs, release exe,
  2026-12-06). `DWMWA_CAPTION_COLOR`, `DWMWA_BORDER_COLOR` and `DWMWA_USE_IMMERSIVE_DARK_MODE` do not colour
  the kept pixel. So nothing paints there.

**Packaging of the Rust app (verified 2026-12-05)**
- `target/release/idearm-app.exe` built with `stable-x86_64-pc-windows-gnu` imports `WebView2Loader.dll`, the
  only DLL it needs that Windows does not have. Copied alone into an empty folder it ends with `0xC0000135`
  before its first line runs. `tauri-build` copies the DLL beside the executable, and the MSI installs both.
- There is no switch to link the loader statically with this toolchain: `webview2-com-sys` 0.39.1 links
  `WebView2LoaderStatic.lib` only under `target_env = "msvc"` and `WebView2Loader.dll` otherwise (its
  `src/lib.rs`). Tauri's `staticVCRuntime` is about the Visual C++ runtime, not this loader. Read in the
  source, not checked on a built file: an MSVC build, such as the one of `windows-latest`, needs no DLL.
