//! khoji (Hindi for "one who searches", a tracker): one program for the ways
//! Linux lets you watch another program run. Each way is one command:
//!
//!   khoji COMMAND [OPTIONS] [PROGRAM ARGUMENTS]
//!
//! Standard library only; the few C functions it needs are in sys.rs.
mod look;
// What belongs to the processor (system call numbers, registers, the
// breakpoint instruction): arm64.rs, or x86_64.rs on Intel and AMD machines.
#[cfg_attr(target_arch = "x86_64", path = "x86_64.rs")]
#[cfg_attr(not(target_arch = "x86_64"), path = "arm64.rs")]
mod arch;
mod attach;
mod debug;
mod decode;
mod elf;
mod fail;
mod family;
mod filter;
mod flame;
mod kernel;
mod library;
mod memory;
mod profile;
mod record;
mod stops;
mod sys;
mod trace;

use std::io::Write;

const USAGE: &str = "usage: khoji COMMAND ...
  khoji look PID              what /proc says about a running program
  khoji run PROGRAM ...       run PROGRAM and name every stop
  khoji trace PROGRAM ...     run PROGRAM and show each system call it makes
      --registers CALL        also show the registers at the stops of CALL
      --follow                also follow its children and threads
  khoji attach PID            join a running program and show its calls
      --filter CALL,CALL      stop the program only at these calls
      --show-filter           and show the seccomp filter that does it
      --fail CALL=ERROR       make the first CALL fail with ERROR (ENOSPC, ...)
      --answer CALL=NUMBER    change the answer of the first CALL to NUMBER
  khoji debug PROGRAM ...     run PROGRAM under a small debugger
      --break FUNCTION        stop each time FUNCTION starts
      --step                  then go through it one instruction at a time
      --watch VARIABLE        stop each time the program writes VARIABLE
  khoji lib PROGRAM ...       show the calls PROGRAM makes into the C library
  khoji profile PROGRAM ...   sample where PROGRAM spends its time; draw a flame graph
      --exact                 print the exact sample counts, not rounded ones
      --svg FILE              and draw the flame graph into FILE
  khoji kernel PROGRAM ...    the kernel's own events for PROGRAM (needs root)
      --kprobe 'FUNCTION ARGS'  also a probe at the start of a kernel function
      --uprobe FUNCTION       a probe at the start and end of a function of PROGRAM
      --raw                   print the kernel's lines as they are
  khoji record PROGRAM ...    follow PROGRAM's whole family: what ran, opened, connected
";

/// Print one of khoji's lines, `khoji: WORD details`, to stderr (as strace
/// does, so that the program's own output stays apart). One write for the
/// whole line, so that it never mixes with the program's output.
pub fn say(line: &str) {
    let _ = std::io::stderr().write_all(format!("khoji: {line}\n").as_bytes());
}

/// The same for a line about program `pid`: `khoji 5: WORD details`.
pub fn say_for(pid: i32, line: &str) {
    let _ = std::io::stderr().write_all(format!("khoji {pid}: {line}\n").as_bytes());
}

/// Print a message and stop khoji.
pub fn fail(message: &str) -> ! {
    say(message);
    std::process::exit(1);
}

/// "1 thread", "2 threads": a count with its word.
pub fn count(n: usize, word: &str) -> String {
    let s = if n == 1 { "" } else { "s" };
    format!("{} {word}{s}", thousands(n as u64))
}

/// A number with commas between the thousands: 200,113.
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// khoji's own options that come with a value: `--filter openat,write`.
const WITH_VALUE: &[&str] =
    &["--registers", "--filter", "--fail", "--answer", "--break", "--watch", "--svg", "--kprobe", "--uprobe"];

/// The options before the program, as (name, value) pairs, and then the
/// program with its own arguments.
pub fn options(args: &[String]) -> (Vec<(String, String)>, Vec<String>) {
    let mut opts = Vec::new();
    let mut i = 0;
    while i < args.len() && args[i].starts_with("--") {
        let name = args[i].clone();
        let mut value = String::new();
        if WITH_VALUE.contains(&name.as_str()) {
            i += 1;
            value = args.get(i).cloned().unwrap_or_default();
        }
        opts.push((name, value));
        i += 1;
    }
    (opts, args[i..].to_vec())
}

/// The value of option `name`, if it was given.
pub fn value(opts: &[(String, String)], name: &str) -> Option<String> {
    opts.iter().find(|(n, _)| n == name).map(|(_, v)| v.clone())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest = args.get(1..).unwrap_or_default();
    let result = match args.first().map(String::as_str).unwrap_or("") {
        "look" => look::look(rest.first().map(String::as_str).unwrap_or("")).map(|()| 0),
        "run" => stops::run(rest),
        "trace" => trace::trace(rest),
        "attach" => attach::attach(rest),
        "debug" => debug::debug(rest),
        "lib" => library::lib(rest),
        "profile" => profile::profile(rest),
        "kernel" => kernel::kernel(rest),
        "record" => record::record(rest),
        _ => fail(USAGE.trim_end()),
    };
    // khoji ends with the traced program's exit status, so that a script
    // can tell when the program failed.
    match result {
        Ok(code) => std::process::exit(code),
        Err(e) => fail(&e.to_string()),
    }
}
