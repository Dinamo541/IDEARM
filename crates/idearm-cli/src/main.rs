use std::io;
use std::sync::{Arc, Mutex};

use idearm_cli::Stream;

fn main() {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let out: Stream = Arc::new(Mutex::new(io::stdout()));
    let err: Stream = Arc::new(Mutex::new(io::stderr()));
    let code = idearm_cli::run(&args, Some(Box::new(io::stdin())), &out, &err);
    std::process::exit(code);
}
