//! khoji (Hindi for "one who searches", a tracker): one program for the ways
//! Linux lets you watch another program run. Each way is one command:
//!
//!   khoji COMMAND [OPTIONS] [PROGRAM ARGUMENTS]
//!
//! Standard library only; the few C functions it needs are in sys.rs.
mod look;

use std::io::Write;

const USAGE: &str = "usage: khoji COMMAND ...
  khoji look PID              what /proc says about a running program
";

/// Print one of khoji's lines, `khoji: WORD details`, to stderr (as strace
/// does, so that the program's own output stays apart). One write for the
/// whole line, so that it never mixes with the program's output.
pub fn say(line: &str) {
    let _ = std::io::stderr().write_all(format!("khoji: {line}\n").as_bytes());
}

/// Print a message and stop khoji.
pub fn fail(message: &str) -> ! {
    say(message);
    std::process::exit(1);
}

/// "1 thread", "2 threads": a count with its word.
pub fn count(n: usize, word: &str) -> String {
    let s = if n == 1 { "" } else { "s" };
    format!("{n} {word}{s}")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or_default();
    let result = match args.first().map(String::as_str).unwrap_or("") {
        "look" => look::look(rest.first().map(String::as_str).unwrap_or("")),
        _ => fail(USAGE.trim_end()),
    };
    if let Err(e) = result {
        fail(&e.to_string());
    }
}
