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
        /// process_vm_readv(pid, here, count, there, count, flags): copy bytes
        /// out of another program's memory, in one call.
        pub fn process_vm_readv(
            pid: i32,
            local: *const IoVec,
            local_count: u64,
            remote: *const IoVec,
            remote_count: u64,
            flags: u64,
        ) -> isize;
        /// prctl(option, ...): settings of this program itself.
        pub fn prctl(option: i32, ...) -> i32;
        /// syscall(number, ...): any system call by its number, for the
        /// calls glibc has no function for (seccomp, perf_event_open).
        pub fn syscall(number: i64, ...) -> i64;
        /// mmap(address, length, protection, flags, fd, offset): map memory.
        pub fn mmap(
            address: *mut u8,
            length: usize,
            protection: i32,
            flags: i32,
            fd: i32,
            offset: i64,
        ) -> *mut u8;
        /// sysconf(name): a setting of the system, such as the size of a page.
        pub fn sysconf(name: i32) -> i64;
        /// fcntl(fd, command, value): change how a file descriptor works.
        pub fn fcntl(fd: i32, command: i32, ...) -> i32;
    }

    /// Where some bytes are, and how many: C's struct iovec.
    #[repr(C)]
    pub struct IoVec {
        pub base: *mut u8,
        pub len: usize,
    }
}
pub use c::fcntl;
pub use c::{IoVec, process_vm_readv};

// The ptrace requests khoji uses (from <linux/ptrace.h>).
const PTRACE_TRACEME: u32 = 0;
const PTRACE_PEEKDATA: u32 = 2;
const PTRACE_POKEDATA: u32 = 5;
pub const PTRACE_CONT: u32 = 7;
pub const PTRACE_SINGLESTEP: u32 = 9;
pub const PTRACE_SYSCALL: u32 = 24;
const PTRACE_SETOPTIONS: u32 = 0x4200;
const PTRACE_GETEVENTMSG: u32 = 0x4201;
const PTRACE_GETSIGINFO: u32 = 0x4202;
const PTRACE_GETREGSET: u32 = 0x4204;
const PTRACE_SETREGSET: u32 = 0x4205;
const PTRACE_SEIZE: u32 = 0x4206;
const PTRACE_INTERRUPT: u32 = 0x4207;
const PTRACE_GET_SYSCALL_INFO: u32 = 0x420e;
const PTRACE_SET_SYSCALL_INFO: u32 = 0x4212;

// Options: what else the kernel should stop the program for, or do.
pub const TRACESYSGOOD: u64 = 0x1; // mark system call stops with 0x80
pub const TRACEFORK: u64 = 0x2; // stop at fork, and trace the child too
pub const TRACEVFORK: u64 = 0x4; // the same for vfork
pub const TRACECLONE: u64 = 0x8; // the same for clone (threads)
pub const TRACEEXEC: u64 = 0x10; // stop at a successful execve
pub const TRACESECCOMP: u64 = 0x80; // stop when a seccomp filter says so
pub const TRACEEXIT: u64 = 0x40; // stop as it ends, while its memory is still there
pub const EXITKILL: u64 = 0x10_0000; // if khoji ends, end the program too

// Events: why the program stopped, in the third byte of the status word.
pub const EVENT_FORK: i32 = 1;
pub const EVENT_VFORK: i32 = 2;
pub const EVENT_CLONE: i32 = 3;
pub const EVENT_EXEC: i32 = 4;
pub const EVENT_EXIT: i32 = 6;
pub const EVENT_SECCOMP: i32 = 7;
pub const EVENT_STOP: i32 = 128;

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

/// The names of the error numbers khoji knows (from <errno.h>).
const ERRORS: &[(i32, &str)] = &[
    (1, "EPERM"),
    (2, "ENOENT"),
    (3, "ESRCH"),
    (4, "EINTR"),
    (5, "EIO"),
    (6, "ENXIO"),
    (7, "E2BIG"),
    (8, "ENOEXEC"),
    (9, "EBADF"),
    (10, "ECHILD"),
    (11, "EAGAIN"),
    (12, "ENOMEM"),
    (13, "EACCES"),
    (14, "EFAULT"),
    (16, "EBUSY"),
    (17, "EEXIST"),
    (18, "EXDEV"),
    (19, "ENODEV"),
    (20, "ENOTDIR"),
    (21, "EISDIR"),
    (22, "EINVAL"),
    (23, "ENFILE"),
    (24, "EMFILE"),
    (25, "ENOTTY"),
    (27, "EFBIG"),
    (28, "ENOSPC"),
    (29, "ESPIPE"),
    (30, "EROFS"),
    (31, "EMLINK"),
    (32, "EPIPE"),
    (34, "ERANGE"),
    (36, "ENAMETOOLONG"),
    (38, "ENOSYS"),
    (39, "ENOTEMPTY"),
    (40, "ELOOP"),
    (61, "ENODATA"),
    (88, "ENOTSOCK"),
    (95, "EOPNOTSUPP"),
    (98, "EADDRINUSE"),
    (100, "ENETDOWN"),
    (101, "ENETUNREACH"),
    (104, "ECONNRESET"),
    (110, "ETIMEDOUT"),
    (111, "ECONNREFUSED"),
    (113, "EHOSTUNREACH"),
    (114, "EALREADY"),
    (115, "EINPROGRESS"),
];

/// An error number's name and meaning: "ENOENT (No such file or directory)".
/// The meaning comes from the C library, as `man 3 strerror` gives it.
pub fn error_text(number: i32) -> String {
    let name = ERRORS.iter().find(|e| e.0 == number).map_or("E?", |e| e.1);
    let meaning = io::Error::from_raw_os_error(number).to_string();
    let meaning = meaning.split(" (os error").next().unwrap_or("");
    format!("{name} ({meaning})")
}

/// An error number by its name: 28 for ENOSPC.
pub fn error_number(name: &str) -> Option<i32> {
    ERRORS.iter().find(|e| e.1 == name).map(|e| e.0)
}

/// An error as khoji prints it: "EPERM (Operation not permitted)".
pub fn why(e: &io::Error) -> String {
    match e.raw_os_error() {
        Some(number) => error_text(number),
        None => e.to_string(),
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

/// The same for one program, but answer at once (WNOHANG, 1): its status
/// word, or None if it has not stopped or ended since the last time.
pub fn wait_now(pid: i32) -> io::Result<Option<i32>> {
    let mut word = 0;
    let who = check(unsafe { c::waitpid(pid, &mut word, 0x4000_0000 | 1) })?;
    Ok((who != 0).then_some(word))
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
pub fn spawn(program: &[String], filter: &[Instruction]) -> io::Result<i32> {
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
            if !filter.is_empty() {
                install_filter(filter);
            }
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

/// One instruction of a seccomp filter: a small program, in the language
/// of BPF, that the kernel runs at each system call (struct sock_filter).
#[repr(C)]
pub struct Instruction {
    pub code: u16,
    /// Where to jump if the test is true, and if it is false: how many
    /// instructions to skip.
    pub jump_true: u8,
    pub jump_false: u8,
    pub value: u32,
}

/// A whole filter: how many instructions, and where they are (struct sock_fprog).
#[repr(C)]
struct Filter {
    len: u16,
    instructions: *const Instruction,
}

/// In the child, before execv: put the filter on this program and all it runs.
/// First the child gives up gaining rights from the programs it runs
/// (PR_SET_NO_NEW_PRIVS, 38): only then may a program without root set
/// a filter. Then seccomp(SECCOMP_SET_MODE_FILTER, 0, filter).
fn install_filter(filter: &[Instruction]) {
    let whole = Filter { len: filter.len() as u16, instructions: filter.as_ptr() };
    unsafe {
        if c::prctl(38, 1u64, 0u64, 0u64, 0u64) != 0
            || c::syscall(crate::arch::SECCOMP, 1u64, 0u64, &whole) != 0
        {
            c::_exit(126); // the child cannot print here, so it ends with 126
        }
    }
}

/// Read one set of the stopped program's registers (a "regset", named by
/// `kind`) into `bytes`; returns how many bytes the kernel filled in.
pub fn get_regset(pid: i32, kind: u32, bytes: &mut [u8]) -> io::Result<usize> {
    let mut place = IoVec { base: bytes.as_mut_ptr(), len: bytes.len() };
    ptrace(PTRACE_GETREGSET, pid, kind as u64, &mut place as *mut IoVec as u64)?;
    Ok(place.len)
}

/// Write one set of registers of the stopped program from `bytes`.
pub fn set_regset(pid: i32, kind: u32, bytes: &[u8]) -> io::Result<()> {
    let place = IoVec { base: bytes.as_ptr() as *mut u8, len: bytes.len() };
    ptrace(PTRACE_SETREGSET, pid, kind as u64, &place as *const IoVec as u64).map(|_| ())
}

/// What PTRACE_GET_SYSCALL_INFO says at a system call stop (struct
/// ptrace_syscall_info, 88 bytes), and the bytes themselves.
pub struct CallInfo {
    /// What kind of stop: 1 entry, 2 exit, 3 seccomp (0: none of these).
    pub op: u8,
    /// At an entry: which call, and its six arguments.
    pub number: u64,
    pub args: [u64; 6],
    /// At an exit: the answer, and whether it is an error number.
    pub answer: i64,
    pub is_error: bool,
    pub bytes: [u8; 88],
}
pub const ENTRY: u8 = 1;
pub const EXIT: u8 = 2;
pub const SECCOMP_STOP: u8 = 3;

/// The 8-byte number at `at` in `bytes`.
fn word(bytes: &[u8], at: usize) -> u64 {
    u64::from_ne_bytes(bytes[at..at + 8].try_into().unwrap())
}

/// Ask the kernel which system call the program is stopped at, entering or
/// leaving it, and with which numbers: the same on every kind of processor.
/// (The kernel answers this only for stops marked by TRACESYSGOOD.)
pub fn syscall_info(pid: i32) -> io::Result<CallInfo> {
    let mut bytes = [0u8; 88];
    ptrace(PTRACE_GET_SYSCALL_INFO, pid, 88, bytes.as_mut_ptr() as u64)?;
    let mut args = [0u64; 6];
    for (i, arg) in args.iter_mut().enumerate() {
        *arg = word(&bytes, 32 + 8 * i);
    }
    // Entry and exit share the bytes from 24 on: number or answer, then
    // the arguments or the error flag.
    Ok(CallInfo {
        op: bytes[0],
        number: word(&bytes, 24),
        args,
        answer: word(&bytes, 24) as i64,
        is_error: bytes[32] != 0,
        bytes,
    })
}

/// Change the call the program is stopped at: give the bytes from
/// syscall_info back, with the number or the answer changed (Linux 6.16).
pub fn set_syscall_info(pid: i32, bytes: &[u8; 88]) -> io::Result<()> {
    ptrace(PTRACE_SET_SYSCALL_INFO, pid, 88, bytes.as_ptr() as u64).map(|_| ())
}

/// The number that comes with an event: for fork, vfork and clone, the
/// pid of the new child or thread.
pub fn event_message(pid: i32) -> io::Result<u64> {
    let mut message = 0u64;
    ptrace(PTRACE_GETEVENTMSG, pid, 0, &mut message as *mut u64 as u64)?;
    Ok(message)
}

/// Start tracing a program that is already running, with these options,
/// without stopping it (PTRACE_SEIZE).
pub fn seize(pid: i32, options: u64) -> io::Result<()> {
    ptrace(PTRACE_SEIZE, pid, 0, options).map(|_| ())
}

/// Stop a seized program wherever it is (PTRACE_INTERRUPT).
pub fn interrupt(pid: i32) -> io::Result<()> {
    ptrace(PTRACE_INTERRUPT, pid, 0, 0).map(|_| ())
}

/// Why a SIGTRAP came: the signal's code (1 for a breakpoint, 4 for a
/// watchpoint) and the address it is about (struct siginfo, 128 bytes).
pub fn trap_reason(pid: i32) -> io::Result<(i32, u64)> {
    let mut bytes = [0u8; 128];
    ptrace(PTRACE_GETSIGINFO, pid, 0, bytes.as_mut_ptr() as u64)?;
    let code = i32::from_ne_bytes(bytes[8..12].try_into().unwrap());
    Ok((code, word(&bytes, 16)))
}

/// Read 8 bytes of the program's memory with PTRACE_PEEKDATA. The C
/// library hands back the word itself, so -1 can be a word or "failed":
/// on success it sets errno to 0, so a -1 with errno 0 is a word.
pub fn peek(pid: i32, address: u64) -> io::Result<u64> {
    let word = unsafe { c::ptrace(PTRACE_PEEKDATA, pid, address, 0u64) };
    let error = io::Error::last_os_error();
    if word == -1 && error.raw_os_error() != Some(0) {
        return Err(error);
    }
    Ok(word as u64)
}

/// Write 8 bytes into the program's memory, even where its code is (the
/// kernel lets a tracer write there; the program itself may not).
pub fn poke(pid: i32, address: u64, value: u64) -> io::Result<()> {
    ptrace(PTRACE_POKEDATA, pid, address, value).map(|_| ())
}

/// x86-64 only: write 8 bytes of the kernel's struct user for the program
/// (PTRACE_POKEUSER, 6), where its debug registers are.
#[cfg(target_arch = "x86_64")]
pub fn poke_user(pid: i32, offset: u64, value: u64) -> io::Result<()> {
    ptrace(6, pid, offset, value).map(|_| ())
}

/// perf_event_open(attr, pid, cpu, group, flags): a counter of events in
/// program `pid`, on any processor (cpu -1), in no group (-1), closed if
/// khoji runs another program (PERF_FLAG_FD_CLOEXEC, 8). Returns its file descriptor.
pub fn perf_event_open(attr: &[u8], pid: i32) -> io::Result<i32> {
    let fd =
        unsafe { c::syscall(crate::arch::PERF_EVENT_OPEN, attr.as_ptr(), pid as i64, -1i64, -1i64, 8u64) };
    check(fd).map(|fd| fd as i32)
}

/// Map `size` bytes of the file `fd` into khoji's memory, shared with the
/// kernel, to read and write (PROT_READ|PROT_WRITE 3, MAP_SHARED 1).
pub fn map_shared(fd: i32, size: usize) -> io::Result<*mut u8> {
    let place = unsafe { c::mmap(std::ptr::null_mut(), size, 3, 1, fd, 0) };
    if place as isize == -1 { Err(io::Error::last_os_error()) } else { Ok(place) }
}

/// The size of a page of memory: 4096 bytes on most machines; 16 KiB or
/// 64 KiB on some arm64 ones (_SC_PAGESIZE is 30).
pub fn page_size() -> usize {
    unsafe { c::sysconf(30) as usize }
}
