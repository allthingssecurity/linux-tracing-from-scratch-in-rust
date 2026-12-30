//! The few things khoji asks of the C library (glibc) directly, because
//! Rust's standard library has no word for them, and a safe Rust function
//! for each thing khoji asks ptrace. `man 2 ptrace` describes every request.
use std::ffi::{CString, c_char};
use std::io;

/// The C functions, as glibc declares them. Each is a thin wrapper around the
/// kernel's system call of the same name; `man 2 NAME` describes it.
mod c {
    use std::ffi::c_char;
    unsafe extern "C" {
        /// fork(): make a copy of this program. The copy (the child) gets 0
        /// back; the original (the parent) gets the child's pid.
        pub fn fork() -> i32;
        /// execv(path, argv): replace this program by the one at `path`,
        /// with the arguments `argv`. Comes back only if that fails.
        pub fn execv(path: *const c_char, argv: *const *const c_char) -> i32;
        /// _exit(status): end this program at once.
        pub fn _exit(status: i32) -> !;
        /// raise(signal): send a signal to this program itself.
        pub fn raise(signal: i32) -> i32;
        /// personality(flags): settings for the programs this one will run.
        pub fn personality(flags: u64) -> i32;
        /// ptrace(request, pid, address, data): watch and steer another program.
        pub fn ptrace(request: u32, ...) -> i64;
        /// waitpid(pid, status, options): wait until a child changes, and say how.
        pub fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    }
}

// The ptrace requests khoji uses (from <linux/ptrace.h>).
const PTRACE_TRACEME: u32 = 0;
pub const PTRACE_SYSCALL: u32 = 24;
const PTRACE_SETOPTIONS: u32 = 0x4200;

// Options: what else the kernel should stop the program for, or do.
pub const TRACESYSGOOD: u64 = 0x1; // mark system call stops with 0x80
pub const TRACEEXEC: u64 = 0x10; // stop at a successful execve
pub const EXITKILL: u64 = 0x10_0000; // if khoji ends, end the program too

// Events: why the program stopped, in the third byte of the status word.
pub const EVENT_EXEC: i32 = 4;

// Signals (the same numbers on arm64 and x86-64).
pub const SIGTRAP: i32 = 5;
pub const SIGSTOP: i32 = 19;

/// The names of signals 1 to 31.
const SIGNALS: [&str; 31] = [
    "SIGHUP",
    "SIGINT",
    "SIGQUIT",
    "SIGILL",
    "SIGTRAP",
    "SIGABRT",
    "SIGBUS",
    "SIGFPE",
    "SIGKILL",
    "SIGUSR1",
    "SIGSEGV",
    "SIGUSR2",
    "SIGPIPE",
    "SIGALRM",
    "SIGTERM",
    "SIGSTKFLT",
    "SIGCHLD",
    "SIGCONT",
    "SIGSTOP",
    "SIGTSTP",
    "SIGTTIN",
    "SIGTTOU",
    "SIGURG",
    "SIGXCPU",
    "SIGXFSZ",
    "SIGVTALRM",
    "SIGPROF",
    "SIGWINCH",
    "SIGIO",
    "SIGPWR",
    "SIGSYS",
];

/// A signal's name, such as SIGTRAP for 5.
pub fn signal_name(signal: i32) -> String {
    match SIGNALS.get((signal - 1) as usize) {
        Some(name) => name.to_string(),
        None => format!("signal {signal}"),
    }
}

/// A C function's answer as a Rust result: a negative number means
/// "failed", and errno (read by last_os_error) says why.
pub fn check<T: Into<i64> + Copy>(r: T) -> io::Result<T> {
    if r.into() < 0 { Err(io::Error::last_os_error()) } else { Ok(r) }
}

/// Run ptrace. Only the functions below call it, each with a request whose
/// address and data are right for it.
fn ptrace(request: u32, pid: i32, address: u64, data: u64) -> io::Result<i64> {
    check(unsafe { c::ptrace(request, pid, address, data) })
}

/// Let a stopped program go on: to its next stop at a system call
/// (PTRACE_SYSCALL), or until something else stops it (PTRACE_CONT).
/// `signal` is the signal to hand it on the way, or 0 for none.
pub fn resume(pid: i32, how: u32, signal: i32) -> io::Result<()> {
    ptrace(how, pid, 0, signal as u64).map(|_| ())
}

/// Tell the kernel what else to stop the program for (the options above).
pub fn set_options(pid: i32, options: u64) -> io::Result<()> {
    ptrace(PTRACE_SETOPTIONS, pid, 0, options).map(|_| ())
}

/// What a status word from waitpid says. The kernel packs it into one
/// number: the right byte says what happened, the bytes to its left more.
#[derive(Debug, PartialEq)]
pub enum Status {
    /// Ended by itself, with this exit status (the second byte).
    Exited(i32),
    /// Ended by this signal (the right byte, without its top bit).
    Killed(i32),
    /// Stopped (the right byte is 0x7f), by a signal (the second byte),
    /// with an event (the third byte), or 0 if there was none.
    Stopped(i32, i32),
}

/// Unpack a status word by hand, as the W... macros of <sys/wait.h> do.
pub fn status(word: i32) -> Status {
    if word & 0x7f == 0 {
        Status::Exited((word >> 8) & 0xff)
    } else if word & 0xff == 0x7f {
        Status::Stopped((word >> 8) & 0xff, word >> 16)
    } else {
        Status::Killed(word & 0x7f)
    }
}

/// Wait until the program `pid` stops or ends (-1: any program khoji
/// traces). Returns which program, and its status word. __WALL (0x40000000)
/// says: threads and children of every kind count too.
pub fn wait(pid: i32) -> io::Result<(i32, i32)> {
    let mut word = 0;
    let who = check(unsafe { c::waitpid(pid, &mut word, 0x4000_0000) })?;
    Ok((who, word))
}

/// Find a program the way a shell does: a name with a / in it is a path;
/// any other name is looked for in each folder of $PATH.
fn find_program(name: &str) -> io::Result<String> {
    if name.contains('/') {
        return Ok(name.to_string());
    }
    let path = std::env::var("PATH").unwrap_or_default();
    for folder in path.split(':') {
        let candidate = format!("{folder}/{name}");
        if std::fs::metadata(&candidate).is_ok_and(|m| m.is_file()) {
            return Ok(candidate);
        }
    }
    Err(io::Error::other(format!("{name}: no such program on $PATH")))
}

/// Load the programs this one runs at the same addresses on every run, as
/// gdb does: no address randomization (ADDR_NO_RANDOMIZE, 0x0040000).
pub fn same_addresses() {
    unsafe {
        c::personality(0x0040000);
    }
}

/// Start `program` (its name, then its arguments) as a child that khoji
/// traces, and return its pid. The child asks to be traced, then stops
/// itself before it runs anything of the program, so that khoji can make
/// its settings first. Then khoji lets it go on, and it runs the program.
pub fn spawn(program: &[String]) -> io::Result<i32> {
    // Everything the child needs is made now: after fork, the child must
    // not allocate memory (the copy of khoji in it is only half there).
    let name = program.first().ok_or(io::Error::other("which program?"))?;
    let path = CString::new(find_program(name)?)?;
    let args: Vec<CString> = program.iter().map(|a| CString::new(a.as_str())).collect::<Result<_, _>>()?;
    let mut argv: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).collect();
    argv.push(std::ptr::null());
    let pid = check(unsafe { c::fork() })?;
    if pid == 0 {
        unsafe {
            same_addresses();
            c::ptrace(PTRACE_TRACEME, 0, 0u64, 0u64);
            c::raise(SIGSTOP);
            c::execv(path.as_ptr(), argv.as_ptr());
            c::_exit(127); // execv failed
        }
    }
    // The parent: wait until the child has stopped itself.
    let (_, word) = wait(pid)?;
    if status(word) != Status::Stopped(SIGSTOP, 0) {
        return Err(io::Error::other(format!("the child did not stop as planned (status {word:#x})")));
    }
    Ok(pid)
}
