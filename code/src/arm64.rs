//! Everything in khoji that is true only of arm64 (64-bit ARM) Linux: the
//! numbers of the system calls, the processor's registers, the breakpoint
//! instruction. x86_64.rs has the same for Intel and AMD machines; on any
//! other kind of machine khoji does not build.
#[cfg(not(all(target_arch = "aarch64", target_os = "linux")))]
compile_error!("khoji is written for arm64 and x86-64 Linux, and this machine is another kind.");
use crate::sys;
use std::io;

/// The system calls khoji knows by name: (number on arm64, name, how many
/// arguments it takes). The numbers are from the kernel's
/// include/uapi/asm-generic/unistd.h; arm64 uses that generic table.
pub const CALLS: &[(u64, &str, usize)] = &[
    (17, "getcwd", 2),
    (19, "eventfd2", 2),
    (20, "epoll_create1", 1),
    (21, "epoll_ctl", 4),
    (22, "epoll_pwait", 6),
    (23, "dup", 1),
    (24, "dup3", 3),
    (25, "fcntl", 3),
    (29, "ioctl", 3),
    (34, "mkdirat", 3),
    (35, "unlinkat", 3),
    (48, "faccessat", 3),
    (49, "chdir", 1),
    (50, "fchdir", 1),
    (53, "fchmodat", 3),
    (54, "fchownat", 5),
    (56, "openat", 4),
    (57, "close", 1),
    (59, "pipe2", 2),
    (61, "getdents64", 3),
    (62, "lseek", 3),
    (63, "read", 3),
    (64, "write", 3),
    (65, "readv", 3),
    (66, "writev", 3),
    (67, "pread64", 4),
    (68, "pwrite64", 4),
    (72, "pselect6", 6),
    (73, "ppoll", 5),
    (78, "readlinkat", 4),
    (79, "newfstatat", 4),
    (80, "fstat", 2),
    (82, "fsync", 1),
    (88, "utimensat", 4),
    (92, "personality", 1),
    (93, "exit", 1),
    (94, "exit_group", 1),
    (95, "waitid", 5),
    (96, "set_tid_address", 1),
    (98, "futex", 6),
    (99, "set_robust_list", 2),
    (101, "nanosleep", 2),
    (113, "clock_gettime", 2),
    (115, "clock_nanosleep", 4),
    (117, "ptrace", 4),
    (123, "sched_getaffinity", 3),
    (124, "sched_yield", 0),
    (128, "restart_syscall", 0),
    (129, "kill", 2),
    (131, "tgkill", 3),
    (132, "sigaltstack", 2),
    (133, "rt_sigsuspend", 2),
    (134, "rt_sigaction", 4),
    (135, "rt_sigprocmask", 4),
    (139, "rt_sigreturn", 0),
    (154, "setpgid", 2),
    (155, "getpgid", 1),
    (157, "setsid", 0),
    (160, "uname", 1),
    (163, "getrlimit", 2),
    (165, "getrusage", 2),
    (166, "umask", 1),
    (167, "prctl", 5),
    (172, "getpid", 0),
    (173, "getppid", 0),
    (174, "getuid", 0),
    (175, "geteuid", 0),
    (176, "getgid", 0),
    (177, "getegid", 0),
    (178, "gettid", 0),
    (179, "sysinfo", 1),
    (198, "socket", 3),
    (199, "socketpair", 4),
    (200, "bind", 3),
    (201, "listen", 2),
    (202, "accept", 3),
    (203, "connect", 3),
    (204, "getsockname", 3),
    (205, "getpeername", 3),
    (206, "sendto", 6),
    (207, "recvfrom", 6),
    (208, "setsockopt", 5),
    (209, "getsockopt", 5),
    (210, "shutdown", 2),
    (211, "sendmsg", 3),
    (212, "recvmsg", 3),
    (214, "brk", 1),
    (215, "munmap", 2),
    (216, "mremap", 5),
    (220, "clone", 5),
    (221, "execve", 3),
    (222, "mmap", 6),
    (226, "mprotect", 3),
    (233, "madvise", 3),
    (241, "perf_event_open", 5),
    (242, "accept4", 4),
    (260, "wait4", 4),
    (261, "prlimit64", 4),
    (270, "process_vm_readv", 6),
    (276, "renameat2", 5),
    (277, "seccomp", 3),
    (278, "getrandom", 3),
    (279, "memfd_create", 2),
    (281, "execveat", 5),
    (291, "statx", 5),
    (293, "rseq", 4),
    (434, "pidfd_open", 2),
    (435, "clone3", 2),
    (436, "close_range", 3),
    (437, "openat2", 4),
    (439, "faccessat2", 4),
];

/// A system call's name, from its number: "brk" for 214.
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

/// A system call's number, from its name: 56 for "openat".
pub fn call_number(name: &str) -> Option<u64> {
    CALLS.iter().find(|c| c.1 == name).map(|c| c.0)
}

/// The flags of openat (from the kernel's include/uapi/asm-generic/fcntl.h,
/// with the four that arm64 changes in arch/arm64/include/uapi/asm/fcntl.h:
/// O_DIRECTORY, O_NOFOLLOW, O_DIRECT, O_LARGEFILE). In octal, as C writes them.
pub const OPEN_FLAGS: &[(u64, &str)] = &[
    (0o100, "O_CREAT"),
    (0o200, "O_EXCL"),
    (0o400, "O_NOCTTY"),
    (0o1000, "O_TRUNC"),
    (0o2000, "O_APPEND"),
    (0o4000, "O_NONBLOCK"),
    (0o10000, "O_DSYNC"),
    (0o20000, "O_ASYNC"),
    (0o40000, "O_DIRECTORY"),
    (0o100000, "O_NOFOLLOW"),
    (0o200000, "O_DIRECT"),
    (0o400000, "O_LARGEFILE"),
    (0o1000000, "O_NOATIME"),
    (0o2000000, "O_CLOEXEC"),
    (0o4000000, "__O_SYNC"),
    (0o10000000, "O_PATH"),
];

/// The processor's registers as the kernel hands them over (struct
/// user_pt_regs): x0 to x30, then sp (the stack pointer), pc (the address
/// of the next instruction) and pstate (flags; khoji does not use them).
#[derive(Clone, Default)]
pub struct Regs {
    pub x: [u64; 31],
    pub sp: u64,
    pub pc: u64,
}

/// NT_PRSTATUS: the regset with the general registers.
const NT_PRSTATUS: u32 = 1;

/// Read the registers of a stopped program: 34 numbers of 8 bytes.
pub fn registers(pid: i32) -> io::Result<Regs> {
    let mut bytes = [0u8; 34 * 8];
    sys::get_regset(pid, NT_PRSTATUS, &mut bytes)?;
    let word = |i: usize| u64::from_ne_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap());
    let mut regs = Regs::default();
    for (i, x) in regs.x.iter_mut().enumerate() {
        *x = word(i);
    }
    regs.sp = word(31);
    regs.pc = word(32);
    Ok(regs)
}

/// The registers a system call uses on arm64: the program puts the call's
/// number in x8 and its arguments in x0 to x5, then runs `svc #0`; the
/// kernel puts the answer in x0, over the first argument.
pub fn call_registers(regs: &Regs, entry: bool, count: usize) -> String {
    if !entry {
        return format!("x0 {}", hex_or_number(regs.x[0]));
    }
    let mut text = format!("x8 {}", regs.x[8]);
    for (i, value) in regs.x.iter().take(count).enumerate() {
        text.push_str(&format!(", x{i} {}", hex_or_number(*value)));
    }
    text
}

/// Small numbers in decimal, big ones (addresses) in hex, negative ones with a minus.
pub fn hex_or_number(value: u64) -> String {
    let signed = value as i64;
    if (-4096..0x1_0000).contains(&signed) { signed.to_string() } else { format!("{value:#x}") }
}

/// What a seccomp filter checks first: is this an arm64 system call?
/// (AUDIT_ARCH_AARCH64, from <linux/audit.h>.)
pub const AUDIT_ARCH: u32 = 0xc000_00b7;

/// The processor's name, as khoji writes it.
pub const NAME: &str = "arm64";

/// BRK #0: the instruction a debugger writes over code to stop there. On
/// arm64 every instruction is 4 bytes; this one is 0xd4200000, in memory
/// 00 00 20 d4 (the low byte first). When it runs, the kernel stops the
/// program with SIGTRAP, and pc still points at the BRK itself.
pub const BREAK_INSTRUCTION: u32 = 0xd420_0000;

/// The bytes of a word (8 bytes, the low ones first) that the BRK covers: 4.
pub const BREAK_MASK: u64 = 0xffff_ffff;

/// The BRK, and the instruction it took the place of, in words.
pub fn break_text(old: u32) -> String {
    format!("BRK #0 in place of {old:#010x}")
}

/// Why the SIGTRAP came (its si_code), when a BRK made it: TRAP_BRKPT.
pub const TRAP_BREAK: i32 = 1;

/// How far pc has gone past the breakpoint when the program stops: not at
/// all, it is still on the BRK. (x86-64 is one byte further.)
pub const PC_AFTER_BREAK: u64 = 0;

/// Move the stopped program to `pc`: it goes on from there. (khoji needs
/// this after an int3 on x86-64; on arm64 pc is already on the BRK.)
pub fn set_pc(pid: i32, pc: u64) -> io::Result<()> {
    let mut bytes = [0u8; 34 * 8];
    sys::get_regset(pid, NT_PRSTATUS, &mut bytes)?;
    bytes[32 * 8..33 * 8].copy_from_slice(&pc.to_ne_bytes());
    sys::set_regset(pid, NT_PRSTATUS, &bytes)
}

/// Register x`i`'s name: x0 for 0. x0 to x7 hold a function's arguments.
pub fn register_name(i: usize) -> String {
    format!("x{i}")
}

/// Which register holds a function's answer when it returns: x0.
pub const ANSWER: usize = 0;

/// The frame pointer x29 and the link register x30. At the first
/// instruction of a function, x30 holds where to return to, and x29 still
/// points at the caller's frame record: two words, the caller's own saved
/// x29 and x30.
pub const FRAME_POINTER: usize = 29;
pub const LINK_REGISTER: usize = 30;

/// Where a function that has just started returns to: the address in x30.
pub fn return_address(_pid: i32, regs: &Regs) -> io::Result<u64> {
    Ok(regs.x[LINK_REGISTER])
}

/// NT_ARM_PAC_MASK: which bits of an address hold a pointer signature.
const NT_ARM_PAC_MASK: u32 = 0x406;

/// The bits that pointer authentication uses in code addresses, or 0 if
/// this processor does not sign pointers. A signed return address carries
/// a signature in its top bits; clearing them gives the plain address.
pub fn signature_bits(pid: i32) -> u64 {
    let mut bytes = [0u8; 16]; // two masks: for data, then for code
    match sys::get_regset(pid, NT_ARM_PAC_MASK, &mut bytes) {
        Ok(_) => u64::from_ne_bytes(bytes[8..16].try_into().unwrap()),
        Err(_) => 0,
    }
}

/// NT_ARM_HW_WATCH: the processor's watchpoint slots.
const NT_ARM_HW_WATCH: u32 = 0x403;

/// A watchpoint stops the program just before the write (on x86-64: just after).
pub const WATCH_BEFORE: bool = true;

/// Set watchpoint slot 0 to stop the program just before it writes any of
/// the 8 bytes at `address`, or switch it off. The control word, bit by bit:
/// enable (bit 0), only in programs, not the kernel (2 in bits 1-2), on
/// stores (2 in bits 3-4), and which of the 8 bytes count (0xff in bits 5-12).
pub fn watch(pid: i32, address: u64, on: bool) -> io::Result<()> {
    let control: u32 = (0xff << 5) | (2 << 3) | (2 << 1) | on as u32;
    let mut bytes = [0u8; 8 + 16]; // a header word, then one slot: address, control
    bytes[8..16].copy_from_slice(&address.to_ne_bytes());
    bytes[16..20].copy_from_slice(&control.to_ne_bytes());
    sys::set_regset(pid, NT_ARM_HW_WATCH, &bytes)
}

/// The perf_event_open system call, which glibc has no function for.
pub const PERF_EVENT_OPEN: i64 = 241;

/// The kind of a slot for a library function in .rela.plt: R_AARCH64_JUMP_SLOT.
pub const JUMP_SLOT: u64 = 1026;

/// How a uprobe names the registers with a function's first two arguments,
/// and its answer.
pub const PROBE_REGISTERS: [&str; 3] = ["%x0", "%x1", "%x0"];

/// The seccomp system call.
pub const SECCOMP: i64 = 277;
