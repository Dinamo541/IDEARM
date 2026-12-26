//! The IDEARM command-line interface: the same use cases the workbench runs,
//! without a window. [`run`] is the whole program; `main` only hands it the
//! process arguments and streams.

mod commands;
pub mod composition;
mod json;

use std::io::{Read, Write};
use std::sync::{Arc, Mutex, PoisonError};

use idearm_domain::info;

/// Where a command writes. Shared, because a running program reports its output from its own threads.
pub type Stream = Arc<Mutex<dyn Write + Send>>;

/// What the user types for a program that runs in this terminal.
pub type Keyboard = Box<dyn Read + Send>;

/// Runs one command and returns the exit code of the process: 0 on success, 1
/// when the command failed and 2 when it was not understood or has no project to
/// work on. `keyboard` is `None` when nobody can type.
pub fn run(args: &[String], keyboard: Option<Keyboard>, out: &Stream, err: &Stream) -> i32 {
    let Some(first) = args.first() else {
        print_help(out);
        return 0;
    };
    if first == "--help" || first == "-h" {
        print_help(out);
        return 0;
    }
    if first == "--version" || first == "-v" {
        println(out, &format!("{} v{}", info::NAME, info::version()));
        return 0;
    }

    let command = first.to_lowercase();
    let rest = &args[1..];
    match command.as_str() {
        "build" => commands::build(rest, out, err),
        "run" => commands::run(rest, keyboard, out, err),
        "dist" | "package" => commands::dist(rest, out, err),
        "clean" => commands::clean(rest, out, err),
        "import" => commands::import(rest, out, err),
        "new" => commands::new(rest, out, err),
        "doctor" => commands::doctor(out),
        "tools" if args.len() >= 3 && args[1].eq_ignore_ascii_case("add") => commands::tools_add(&args[2], out, err),
        "tools" => commands::doctor(out),
        _ => {
            println(err, &format!("Unknown command: {command}"));
            print_help(err);
            2
        }
    }
}

fn print_help(out: &Stream) {
    let title = format!("{} - Specialized x86 Assembly IDE (Headless CLI)", info::NAME);
    let lines = [
        title.as_str(),
        "",
        "Usage:",
        "  idearm new <folder> [--name <name>] [--target <profile>] [--cpu <cpu>] [--toolchain <toolchain>] [--json]",
        "  idearm build <directory> [--config <name>] [--release] [--json]",
        "  idearm run <directory> [--release] [--json]",
        "  idearm dist | package <directory> [--json]",
        "  idearm clean <directory> [--json]",
        "  idearm import <directory> [--toolchain <name>] [--json]",
        "  idearm doctor | tools",
        "  idearm tools add <folder>       register the tools in a folder (TASM, MASM, DOSBox, NASM...)",
        "  idearm --version",
        "  idearm --help",
    ];
    println(out, &lines.join("\n"));
}

/// Writes at once, so the output of a running program is seen while it runs. A
/// stream that cannot be written to is ignored: there is nowhere to report it.
fn print(stream: &Stream, text: &str) {
    let mut stream = stream.lock().unwrap_or_else(PoisonError::into_inner);
    let _ = stream.write_all(text.as_bytes()).and_then(|()| stream.flush());
}

fn println(stream: &Stream, text: &str) {
    print(stream, &format!("{text}\n"));
}
