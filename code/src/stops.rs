//! khoji run PROGRAM: start a program, stop it at every system call, and
//! name each stop. ptrace does not trace anything by itself: it stops a
//! program, and lets khoji look before it goes on.
use crate::arch::call_name;
use crate::sys::{self, Status};
use crate::{count, say};
use std::io;

/// Which system call a stopped program is in, from its card in /proc:
/// /proc/PID/syscall starts with the call's number.
fn call_number(pid: i32) -> io::Result<u64> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/syscall"))?;
    let first = text.split_whitespace().next().unwrap_or("");
    first.parse().map_err(|_| io::Error::other(format!("/proc/{pid}/syscall says {first:?}")))
}

pub fn run(program: &[String]) -> io::Result<i32> {
    let pid = sys::spawn(program, &[])?;
    let name = program[0].rsplit('/').next().unwrap_or("");
    say(&format!("START {name} as pid {pid}, stopped by SIGSTOP before it begins (status 0x137f)"));
    // Mark system call stops with 0x80 (TRACESYSGOOD), stop at execve
    // (TRACEEXEC), and end the program if khoji ends (EXITKILL).
    sys::set_options(pid, sys::TRACESYSGOOD | sys::TRACEEXEC | sys::EXITKILL)?;
    let mut inside = false; // between a call's entry stop and its exit stop
    let (mut calls, mut stops) = (0, 1);
    let mut signal = 0; // a signal to hand on to the program
    loop {
        // Go on, and stop at the next system call's entry or exit.
        sys::resume(pid, sys::PTRACE_SYSCALL, signal)?;
        let (_, word) = sys::wait(pid)?;
        // A stop, unless the program has ended: that answer is no stop.
        stops += matches!(sys::status(word), Status::Stopped(..)) as usize;
        signal = 0;
        match sys::status(word) {
            Status::Exited(_) | Status::Killed(_) => return done(name, word, calls, stops),
            Status::Stopped(number, _) if number == sys::SIGTRAP | 0x80 => {
                // The stops come in pairs: entry, exit, entry, exit ...
                inside = !inside;
                calls += inside as usize;
                call_stop(pid, inside, word)?;
            }
            Status::Stopped(number, event) => signal = other_stop(number, event, word),
        }
    }
}

/// A system call stop: which call, entry or exit.
fn call_stop(pid: i32, inside: bool, word: i32) -> io::Result<()> {
    let when = if inside { "entry" } else { "exit" };
    let n = call_number(pid)?;
    say(&format!("STOP system call {n} ({}), {when} (status {word:#x})", call_name(n)));
    Ok(())
}

/// Any other stop: execve's, or a signal, which khoji hands on (returned).
fn other_stop(number: i32, event: i32, word: i32) -> i32 {
    if number == sys::SIGTRAP && event == sys::EVENT_EXEC {
        say(&format!("STOP execve has loaded the new program (status {word:#x})"));
        return 0;
    }
    say(&format!("STOP signal {number} ({}), handed on (status {word:#x})", sys::signal_name(number)));
    number
}

/// The last line: how the program ended, and the counts. Returns the exit
/// status a shell gives: the program's own, or 128 + the signal's number.
fn done(name: &str, word: i32, calls: usize, stops: usize) -> io::Result<i32> {
    match sys::status(word) {
        Status::Killed(number) => {
            say(&format!("DONE {name} was killed by {}; {}", sys::signal_name(number), count(stops, "stop")));
            Ok(128 + number)
        }
        Status::Exited(code) => {
            let (calls, stops) = (count(calls, "system call"), count(stops, "stop"));
            say(&format!("DONE {name} ended, exit status {code} (status {word:#x}); {calls}, {stops}"));
            Ok(code)
        }
        Status::Stopped(..) => Ok(0),
    }
}
