//! Everything in khoji that is true only of x86-64 (64-bit Intel and AMD)
//! Linux: the numbers of the system calls, the processor's registers, the
//! breakpoint instruction. arm64.rs has the same for 64-bit ARM machines.
#[cfg(not(all(target_arch = "x86_64", target_os = "linux")))]
compile_error!("khoji is written for arm64 and x86-64 Linux, and this machine is another kind.");
use crate::sys;
use std::io;

/// The system calls khoji knows by name: (number on x86-64, name, how many
/// arguments it takes). The numbers are from the kernel's
/// arch/x86/entry/syscalls/syscall_64.tbl (<asm/unistd_64.h>): x86-64 has
/// a table of its own, with old calls such as open, stat and fork that
/// arm64 never had.
pub const CALLS: &[(u64, &str, usize)] = &[
    (0, "read", 3),
    (1, "write", 3),
    (2, "open", 3),
    (3, "close", 1),
    (4, "stat", 2),
    (5, "fstat", 2),
    (6, "lstat", 2),
    (7, "poll", 3),
    (8, "lseek", 3),
    (9, "mmap", 6),
    (10, "mprotect", 3),
    (11, "munmap", 2),
    (12, "brk", 1),
    (13, "rt_sigaction", 4),
    (14, "rt_sigprocmask", 4),
    (15, "rt_sigreturn", 0),
    (16, "ioctl", 3),
    (17, "pread64", 4),
    (18, "pwrite64", 4),
    (19, "readv", 3),
    (20, "writev", 3),
    (21, "access", 2),
    (22, "pipe", 1),
    (23, "select", 5),
    (24, "sched_yield", 0),
    (25, "mremap", 5),
    (28, "madvise", 3),
    (32, "dup", 1),
    (33, "dup2", 2),
    (34, "pause", 0),
    (35, "nanosleep", 2),
    (37, "alarm", 1),
    (39, "getpid", 0),
    (40, "sendfile", 4),
    (41, "socket", 3),
    (42, "connect", 3),
    (43, "accept", 3),
    (44, "sendto", 6),
    (45, "recvfrom", 6),
    (46, "sendmsg", 3),
    (47, "recvmsg", 3),
    (48, "shutdown", 2),
    (49, "bind", 3),
    (50, "listen", 2),
    (51, "getsockname", 3),
    (52, "getpeername", 3),
    (53, "socketpair", 4),
    (54, "setsockopt", 5),
    (55, "getsockopt", 5),
    (56, "clone", 5),
    (57, "fork", 0),
    (58, "vfork", 0),
    (59, "execve", 3),
    (60, "exit", 1),
    (61, "wait4", 4),
    (62, "kill", 2),
    (63, "uname", 1),
    (72, "fcntl", 3),
    (74, "fsync", 1),
    (78, "getdents", 3),
    (79, "getcwd", 2),
    (80, "chdir", 1),
    (81, "fchdir", 1),
    (82, "rename", 2),
    (83, "mkdir", 2),
    (84, "rmdir", 1),
    (85, "creat", 2),
    (86, "link", 2),
    (87, "unlink", 1),
    (88, "symlink", 2),
    (89, "readlink", 3),
    (90, "chmod", 2),
    (92, "chown", 3),
    (94, "lchown", 3),
    (95, "umask", 1),
    (97, "getrlimit", 2),
    (98, "getrusage", 2),
    (99, "sysinfo", 1),
    (101, "ptrace", 4),
    (102, "getuid", 0),
    (104, "getgid", 0),
    (107, "geteuid", 0),
    (108, "getegid", 0),
    (109, "setpgid", 2),
    (110, "getppid", 0),
    (111, "getpgrp", 0),
    (112, "setsid", 0),
    (121, "getpgid", 1),
    (130, "rt_sigsuspend", 2),
    (131, "sigaltstack", 2),
    (135, "personality", 1),
    (157, "prctl", 5),
    (158, "arch_prctl", 2),
    (186, "gettid", 0),
    (201, "time", 1),
    (202, "futex", 6),
    (204, "sched_getaffinity", 3),
    (213, "epoll_create", 1),
    (217, "getdents64", 3),
    (218, "set_tid_address", 1),
    (219, "restart_syscall", 0),
    (221, "fadvise64", 4),
    (228, "clock_gettime", 2),
    (230, "clock_nanosleep", 4),
    (231, "exit_group", 1),
    (232, "epoll_wait", 4),
    (233, "epoll_ctl", 4),
    (234, "tgkill", 3),
    (247, "waitid", 5),
    (257, "openat", 4),
    (258, "mkdirat", 3),
    (260, "fchownat", 5),
    (262, "newfstatat", 4),
    (263, "unlinkat", 3),
    (267, "readlinkat", 4),
    (268, "fchmodat", 3),
    (269, "faccessat", 3),
    (270, "pselect6", 6),
    (271, "ppoll", 5),
    (273, "set_robust_list", 2),
    (280, "utimensat", 4),
    (281, "epoll_pwait", 6),
    (284, "eventfd", 1),
    (288, "accept4", 4),
    (289, "signalfd4", 4),
    (290, "eventfd2", 2),
    (291, "epoll_create1", 1),
    (292, "dup3", 3),
    (293, "pipe2", 2),
    (294, "inotify_init1", 1),
    (298, "perf_event_open", 5),
    (302, "prlimit64", 4),
    (310, "process_vm_readv", 6),
    (316, "renameat2", 5),
    (317, "seccomp", 3),
    (318, "getrandom", 3),
    (319, "memfd_create", 2),
    (322, "execveat", 5),
    (332, "statx", 5),
    (334, "rseq", 4),
    (434, "pidfd_open", 2),
    (435, "clone3", 2),
    (436, "close_range", 3),
    (437, "openat2", 4),
    (439, "faccessat2", 4),
];

/// A system call's name, from its number: "brk" for 12.
pub fn call_name(number: u64) -> String {
    match CALLS.iter().find(|c| c.0 == number) {
        Some(call) => call.1.to_string(),
        None => format!("call_{number}"),
    }
}

/// How many arguments a system call takes (6, the most, if khoji does not know).
pub fn argument_count(name: &str) -> usize {
    CALLS.iter().find(|c| c.1 == name).map_or(6, |c| c.2)
}

/// A system call's number, from its name: 257 for "openat".
pub fn call_number(name: &str) -> Option<u64> {
    CALLS.iter().find(|c| c.1 == name).map(|c| c.0)
}

/// The flags of openat (from the kernel's include/uapi/asm-generic/fcntl.h:
/// x86-64 uses the generic values). In octal, as C writes them.
pub const OPEN_FLAGS: &[(u64, &str)] = &[
    (0o100, "O_CREAT"),
    (0o200, "O_EXCL"),
    (0o400, "O_NOCTTY"),
    (0o1000, "O_TRUNC"),
    (0o2000, "O_APPEND"),
    (0o4000, "O_NONBLOCK"),
    (0o10000, "O_DSYNC"),
    (0o20000, "O_ASYNC"),
    (0o40000, "O_DIRECT"),
    (0o100000, "O_LARGEFILE"),
    (0o200000, "O_DIRECTORY"),
    (0o400000, "O_NOFOLLOW"),
    (0o1000000, "O_NOATIME"),
    (0o2000000, "O_CLOEXEC"),
    (0o4000000, "__O_SYNC"),
    (0o10000000, "O_PATH"),
];

/// The registers khoji uses, from the kernel's struct user_regs_struct. x
/// holds them in the order in which a function gets its arguments: rdi,
/// rsi, rdx, rcx, r8, r9 (so x[0] and x[1] are the first two arguments, as
/// on arm64), then rax (a function's answer), rbx, rbp (the frame
/// pointer), r10 to r15. `number` is orig_rax: the system call's number.
#[derive(Clone, Default)]
pub struct Regs {
    pub x: [u64; 15],
    pub number: u64,
}

/// The names of the registers in x, in khoji's order.
const NAMES: [&str; 15] =
    ["rdi", "rsi", "rdx", "rcx", "r8", "r9", "rax", "rbx", "rbp", "r10", "r11", "r12", "r13", "r14", "r15"];

/// Where each register of x is in struct user_regs_struct (27 numbers of
/// 8 bytes: r15 r14 r13 r12 rbp rbx r11 r10 r9 r8 rax rcx rdx rsi rdi
/// orig_rax rip cs eflags rsp ss, then the segment registers).
const PLACES: [usize; 15] = [14, 13, 12, 11, 9, 8, 10, 5, 4, 7, 6, 3, 2, 1, 0];

/// Which register of x holds an answer: rax.
pub const ANSWER: usize = 6;

/// NT_PRSTATUS: the regset with the general registers.
const NT_PRSTATUS: u32 = 1;

/// Read the registers of a stopped program: 27 numbers of 8 bytes.
pub fn registers(pid: i32) -> io::Result<Regs> {
    let mut bytes = [0u8; 27 * 8];
    sys::get_regset(pid, NT_PRSTATUS, &mut bytes)?;
    let word = |i: usize| u64::from_ne_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap());
    let mut regs = Regs::default();
    for (x, place) in regs.x.iter_mut().zip(PLACES) {
        *x = word(place);
    }
    regs.number = word(15);
    Ok(regs)
}

/// The registers a system call uses on x86-64: the program puts the call's
/// number in rax and its arguments in rdi, rsi, rdx, r10, r8 and r9 (r10,
/// not rcx: the `syscall` instruction itself writes rcx), then runs
/// `syscall`. The kernel keeps the number in orig_rax, and puts the
/// answer in rax.
pub fn call_registers(regs: &Regs, entry: bool, count: usize) -> String {
    if !entry {
        return format!("rax {}", hex_or_number(regs.x[ANSWER]));
    }
    let mut text = format!("orig_rax {}", regs.number);
    for &i in [0, 1, 2, 9, 4, 5].iter().take(count) {
        text.push_str(&format!(", {} {}", NAMES[i], hex_or_number(regs.x[i])));
    }
    text
}

/// Small numbers in decimal, big ones (addresses) in hex, negative ones with a minus.
pub fn hex_or_number(value: u64) -> String {
    let signed = value as i64;
    if (-4096..0x1_0000).contains(&signed) { signed.to_string() } else { format!("{value:#x}") }
}

/// What a seccomp filter checks first: is this an x86-64 system call?
/// (AUDIT_ARCH_X86_64, from <linux/audit.h>.) A program may also make
/// x32 calls: the same arch, with 0x40000000 added to the number; khoji
/// lets them run, as no number of khoji's has that bit.
pub const AUDIT_ARCH: u32 = 0xc000_003e;

/// The processor's name, as khoji writes it.
pub const NAME: &str = "x86-64";

/// The seccomp system call.
pub const SECCOMP: i64 = 317;
