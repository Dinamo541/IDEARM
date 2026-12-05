//! Runs a command as the program would, capturing what it prints.

use std::sync::{Arc, Mutex};

use idearm_cli::Stream;

pub struct Outcome {
    pub code: i32,
    pub out: String,
    pub err: String,
}

/// Runs the command with nobody at the keyboard.
pub fn run(args: &[&str]) -> Outcome {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (out, err) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let (out_stream, err_stream): (Stream, Stream) = (out.clone(), err.clone());
    let code = idearm_cli::run(&args, None, &out_stream, &err_stream);
    let text = |buffer: &Mutex<Vec<u8>>| String::from_utf8_lossy(&buffer.lock().unwrap()).into_owned();
    Outcome {
        code,
        out: text(&out),
        err: text(&err),
    }
}
