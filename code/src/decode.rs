//! Turning a system call's numbers into text, the way strace shows them:
//! `openat(AT_FDCWD, "/etc/ld.so.cache", O_RDONLY|O_CLOEXEC) = 3`.
use crate::arch;
use crate::memory;
use crate::sys;

/// What one argument of a system call is, so that khoji knows how to show it.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    /// A plain number: a file descriptor, a size, a count.
    Number,
    /// An address in the program's memory: in hex, or NULL for 0 (no address).
    Address,
    /// The address of a C string, such as a file's name: shown in quotes.
    Text,
    /// The address of bytes the program hands over; the next argument says how many.
    Bytes,
    /// The address of bytes the kernel fills in; the answer says how many.
    Filled,
    /// A folder, as a file descriptor, or AT_FDCWD (-100): the current folder.
    Folder,
    /// How to open a file: O_RDONLY, O_WRONLY or O_RDWR, and flags.
    OpenFlags,
    /// The permissions of a new file, in octal.
    Mode,
    /// The address of a list of strings: the arguments of execve.
    Strings,
    /// The environment (the address of a list of strings, such as HOME=...):
    /// khoji only counts them. Its address is not shown: it is in khoji's
    /// own memory, which is at other addresses on every run.
    Environment,
    /// A number best read in hex.
    Hex,
    /// What the program may do with new memory: read, write, run it (PROT_...).
    Protection,
    /// How memory is mapped: a file's, or new and empty (MAP_...).
    MapFlags,
    /// What clone should share with the new child or thread (CLONE_...).
    CloneFlags,
    /// The address of a network address (struct sockaddr): where to connect.
    Socket,
    /// A call khoji has no table row for: a number, or hex if it is big.
    Guess,
}
use Kind::*;

/// The calls khoji shows in full. Any other call's arguments are guessed.
const CALLS: &[(&str, &[Kind])] = &[
    ("openat", &[Folder, Text, OpenFlags, Mode]),
    ("read", &[Number, Filled, Number]),
    ("pread64", &[Number, Filled, Number, Number]),
    ("write", &[Number, Bytes, Number]),
    ("close", &[Number]),
    ("execve", &[Text, Strings, Environment]),
    ("newfstatat", &[Folder, Text, Address, Number]),
    ("faccessat", &[Folder, Text, Number]),
    ("access", &[Text, Number]), // x86-64 has access too, without the folder
    ("readlinkat", &[Folder, Text, Filled, Number]),
    ("unlinkat", &[Folder, Text, Number]),
    ("mkdirat", &[Folder, Text, Mode]),
    ("chdir", &[Text]),
    ("brk", &[Address]),
    ("mmap", &[Address, Number, Protection, MapFlags, Number, Number]),
    ("munmap", &[Address, Number]),
    ("mprotect", &[Address, Number, Protection]),
    ("set_tid_address", &[Address]),
    ("set_robust_list", &[Address, Number]),
    ("rseq", &[Address, Number, Number, Hex]),
    ("prlimit64", &[Number, Number, Address, Address]),
    ("getrandom", &[Address, Number, Number]),
    ("exit_group", &[Number]),
    ("clone", &[CloneFlags, Address, Address, Address, Address]),
    ("clone3", &[Address, Number]),
    ("wait4", &[Number, Address, Number, Address]),
    ("connect", &[Number, Socket, Number]),
];

/// How each argument of `name` is shown.
fn kinds(name: &str) -> Vec<Kind> {
    match CALLS.iter().find(|call| call.0 == name) {
        Some(call) => call.1.to_vec(),
        None => vec![Guess; arch::argument_count(name)],
    }
}

/// The arguments of a call as text, at its entry stop. Bytes the kernel
/// will fill in (Filled) are not there yet: `after` adds them at the exit.
pub fn arguments(pid: i32, name: &str, args: &[u64; 6]) -> Vec<String> {
    let mut texts = Vec::new();
    for (i, kind) in kinds(name).into_iter().enumerate() {
        texts.push(argument(pid, kind, args[i], args.get(i + 1).copied().unwrap_or(0)));
    }
    // strace shows openat's mode only when the call may make a file (O_CREAT).
    if name == "openat" && args[2] & 0o100 == 0 {
        texts.truncate(3);
    }
    texts
}

/// One argument as text. `next` is the argument after it: for Bytes, how
/// many bytes there are.
pub fn argument(pid: i32, kind: Kind, value: u64, next: u64) -> String {
    match kind {
        Number => (value as i64).to_string(),
        Address => address(value),
        Text => string(pid, value),
        Bytes => bytes(pid, value, next),
        Filled => address(value),
        Folder => folder(value),
        OpenFlags => open_flags(value),
        Mode => format!("0{value:o}"),
        Strings => strings(pid, value),
        Environment => environment(pid, value),
        Hex => format!("{value:#x}"),
        Protection => names(value, PROTECTION, "PROT_NONE"),
        MapFlags => names(value, MAP_FLAGS, "0"),
        CloneFlags => clone_flags(value),
        Socket => socket(pid, value, next),
        Guess => guess(value),
    }
}

/// At the exit stop: the bytes the kernel filled in, now that the answer
/// says how many there are.
pub fn after(pid: i32, name: &str, args: &[u64; 6], answer: i64, texts: &mut [String]) {
    for (i, kind) in kinds(name).into_iter().enumerate() {
        if kind == Filled && answer >= 0 {
            texts[i] = bytes(pid, args[i], answer as u64);
        }
    }
}

/// The answer: a number, an address for the calls that hand one back,
/// or -1 and the error, the way the C library and strace show it. (The
/// kernel's own answer for an error is minus the error's number.)
pub fn answer(name: &str, value: i64, is_error: bool) -> String {
    if is_error {
        return format!("-1 {}", sys::error_text(-value as i32));
    }
    match name {
        "brk" | "mmap" | "mremap" => format!("{value:#x}"),
        _ => value.to_string(),
    }
}

/// A whole line: `write(1, "hello\n", 6) = 6`.
pub fn line(name: &str, texts: &[String], answer: &str) -> String {
    format!("{name}({}) = {answer}", texts.join(", "))
}

fn address(value: u64) -> String {
    if value == 0 { "NULL".to_string() } else { format!("{value:#x}") }
}

fn guess(value: u64) -> String {
    if value > 0xffff_ffff { format!("{value:#x}") } else { value.to_string() }
}

fn folder(value: u64) -> String {
    if value as i32 == -100 { "AT_FDCWD".to_string() } else { (value as i32).to_string() }
}

/// A C string from the program's memory, in quotes.
fn string(pid: i32, address: u64) -> String {
    match memory::read_string(pid, address) {
        Ok(text) => quote(&text, usize::MAX),
        Err(_) => self::address(address),
    }
}

/// At most 32 of `count` bytes, in quotes; "..." after them if there are more.
fn bytes(pid: i32, address: u64, count: u64) -> String {
    match memory::read_bytes(pid, address, count.min(32) as usize) {
        Ok(data) if count > 32 => quote(&data, 32) + "...",
        Ok(data) => quote(&data, 32),
        Err(_) => self::address(address),
    }
}

/// Bytes as a string in quotes, as C and strace write them: letters as
/// they are, a newline as \n, a tab as \t, and any other byte as \ and its
/// value in octal (three digits if a digit follows, so that it reads right).
pub fn quote(data: &[u8], limit: usize) -> String {
    let data = &data[..data.len().min(limit)];
    let mut text = String::from("\"");
    for (i, &b) in data.iter().enumerate() {
        let digit_next = data.get(i + 1).is_some_and(|n| (b'0'..=b'7').contains(n));
        match b {
            b'\n' => text.push_str("\\n"),
            b'\t' => text.push_str("\\t"),
            b'"' => text.push_str("\\\""),
            b'\\' => text.push_str("\\\\"),
            0x20..=0x7e => text.push(b as char),
            _ if digit_next => text.push_str(&format!("\\{b:03o}")),
            _ => text.push_str(&format!("\\{b:o}")),
        }
    }
    text.push('"');
    text
}

/// PROT_ flags, from <asm-generic/mman-common.h>; PROT_BTI from arm64's own
/// <asm/mman.h>: the code is checked for branch targets (BTI).
const PROTECTION: &[(u64, &str)] =
    &[(1, "PROT_READ"), (2, "PROT_WRITE"), (4, "PROT_EXEC"), (0x10, "PROT_BTI")];

/// MAP_ flags, from <linux/mman.h> and <asm-generic/mman-common.h>.
const MAP_FLAGS: &[(u64, &str)] = &[
    (0x01, "MAP_SHARED"),
    (0x02, "MAP_PRIVATE"),
    (0x10, "MAP_FIXED"),
    (0x20, "MAP_ANONYMOUS"),
    (0x800, "MAP_DENYWRITE"),
    (0x4000, "MAP_NORESERVE"),
    (0x8000, "MAP_POPULATE"),
    (0x20000, "MAP_STACK"),
    (0x100000, "MAP_FIXED_NOREPLACE"),
];

/// The names of the flags set in `value`, joined by |; `none` if none is
/// set; what is left over, if khoji has no name for it, in hex.
fn names(value: u64, table: &[(u64, &str)], none: &str) -> String {
    let mut found: Vec<String> = table.iter().filter(|f| value & f.0 != 0).map(|f| f.1.to_string()).collect();
    let rest = table.iter().fold(value, |rest, f| rest & !f.0);
    if rest != 0 {
        found.push(format!("{rest:#x}"));
    }
    if found.is_empty() { none.to_string() } else { found.join("|") }
}

/// O_RDONLY, O_WRONLY or O_RDWR (the low two bits), then each flag set.
fn open_flags(value: u64) -> String {
    let access = ["O_RDONLY", "O_WRONLY", "O_RDWR", "O_ACCMODE"][(value & 3) as usize];
    let mut names = vec![access.to_string()];
    let mut rest = value & !3;
    for &(bit, name) in arch::OPEN_FLAGS {
        if rest & bit != 0 {
            names.push(name.to_string());
            rest &= !bit;
        }
    }
    if rest != 0 {
        names.push(format!("0{rest:o}"));
    }
    names.join("|")
}

/// The arguments of execve: `["ls", "-l"]`.
fn strings(pid: i32, address: u64) -> String {
    match memory::read_strings(pid, address) {
        Ok(list) => {
            let texts: Vec<String> = list.iter().map(|s| quote(s, 32)).collect();
            format!("[{}]", texts.join(", "))
        }
        Err(_) => self::address(address),
    }
}

/// The environment of execve: how many strings it holds.
fn environment(pid: i32, address: u64) -> String {
    let n = memory::read_strings(pid, address).map_or(0, |list| list.len());
    format!("/* {} */", crate::count(n, "var"))
}

/// What clone shares with the new child or thread. The low byte is the
/// signal the parent gets when the child ends (17, SIGCHLD, for a child).
fn clone_flags(value: u64) -> String {
    const FLAGS: &[(u64, &str)] = &[
        (0x100, "CLONE_VM"),
        (0x200, "CLONE_FS"),
        (0x400, "CLONE_FILES"),
        (0x800, "CLONE_SIGHAND"),
        (0x4000, "CLONE_VFORK"),
        (0x10000, "CLONE_THREAD"),
        (0x40000, "CLONE_SYSVSEM"),
        (0x80000, "CLONE_SETTLS"),
        (0x100000, "CLONE_PARENT_SETTID"),
        (0x200000, "CLONE_CHILD_CLEARTID"),
        (0x1000000, "CLONE_CHILD_SETTID"),
    ];
    let mut names: Vec<String> = FLAGS.iter().filter(|f| value & f.0 != 0).map(|f| f.1.to_string()).collect();
    let signal = (value & 0xff) as i32;
    if signal != 0 {
        names.push(sys::signal_name(signal));
    }
    names.join("|")
}

/// Where a program connects to: struct sockaddr. Its first two bytes say
/// which family: 2 (AF_INET) is an IPv4 address and a port, and 1
/// (AF_UNIX) a socket file on this machine, by its name.
fn socket(pid: i32, address: u64, size: u64) -> String {
    let Ok(data) = memory::read_bytes(pid, address, size.min(110) as usize) else {
        return self::address(address);
    };
    match data.get(..2).map(|b| u16::from_ne_bytes([b[0], b[1]])) {
        Some(2) if data.len() >= 8 => {
            let port = u16::from_be_bytes([data[2], data[3]]); // network byte order
            format!("{{AF_INET {}.{}.{}.{} port {port}}}", data[4], data[5], data[6], data[7])
        }
        Some(1) => {
            let name: Vec<u8> = data[2..].iter().take_while(|&&b| b != 0).copied().collect();
            format!("{{AF_UNIX {}}}", quote(&name, usize::MAX))
        }
        _ => self::address(address),
    }
}
