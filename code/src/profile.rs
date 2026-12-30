//! khoji profile PROGRAM: where does a program spend its time? 99 times a
//! second of its processor time, the kernel notes where the program is,
//! and the calls that led there (a sample). khoji counts the samples.
use crate::debug::Debugger;
use crate::flame;
use crate::sys::{self, Status};
use crate::{fail, options, say, value};
use std::collections::HashMap;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::sleep;
use std::time::Duration;

/// 99 samples a second, not 100, so that sampling does not keep step with
/// work the program does 10, 100 or 1000 times a second: the period, in ns.
const PERIOD: u64 = 10_101_010;

/// The settings for perf_event_open (struct perf_event_attr, 136 bytes).
fn settings() -> Vec<u8> {
    let mut attr = vec![0u8; 136];
    let mut put = |at: usize, value: u64, size: usize| {
        attr[at..at + size].copy_from_slice(&value.to_ne_bytes()[..size])
    };
    put(0, 1, 4); // type: PERF_TYPE_SOFTWARE, a clock the kernel keeps
    put(4, 136, 4); // the size of these settings
    put(8, 0, 8); // config: PERF_COUNT_SW_CPU_CLOCK, processor time
    put(16, PERIOD, 8); // a sample every PERIOD nanoseconds of it
    put(24, 1 | 2 | 32, 8); // each sample holds: IP (where), TID (who), CALLCHAIN (the calls)
    // Flags, bit by bit: disabled (0) until the program runs execve
    // (enable_on_exec, 12); not in the kernel (exclude_kernel 5,
    // exclude_hv 6, and no kernel calls in the callchain:
    // exclude_callchain_kernel 21), which khoji may not look into.
    put(40, 1 | (1 << 5) | (1 << 6) | (1 << 12) | (1 << 21), 8);
    attr
}

/// The buffer the kernel writes samples into: one page of numbers about
/// the buffer, then the data pages, used round and round. The kernel says
/// how far it has written (data_head); khoji says how far it has read
/// (data_tail), and the kernel writes only into the space before that.
struct Ring {
    start: *mut u8,
    data: usize,
    size: usize,
}

impl Ring {
    /// A number in the first page, which the kernel reads and writes too.
    fn number(&self, at: usize) -> &AtomicU64 {
        unsafe { &*(self.start.add(at) as *const AtomicU64) }
    }

    /// The byte `at` bytes into the data, going round at its end.
    fn byte(&self, at: u64) -> u8 {
        unsafe { *self.start.add(self.data + (at % self.size as u64) as usize) }
    }

    fn word_at(&self, at: u64) -> u64 {
        u64::from_ne_bytes(std::array::from_fn(|i| self.byte(at + i as u64)))
    }
}

/// Open the counter on the program and map its buffer: 1 + 64 pages.
fn open(pid: i32) -> io::Result<Ring> {
    let fd = match sys::perf_event_open(&settings(), pid) {
        Ok(fd) => fd,
        Err(e) => {
            let level = std::fs::read_to_string("/proc/sys/kernel/perf_event_paranoid").unwrap_or_default();
            fail(&format!(
                "PROFILE refused: {}; perf_event_paranoid is {}, and khoji needs 2 or less",
                sys::why(&e),
                level.trim()
            ))
        }
    };
    let page = sys::page_size();
    let start = sys::map_shared(fd, 65 * page)?;
    Ok(Ring { start, data: page, size: 64 * page })
}

/// Take the samples the kernel has written since the last time, each as
/// its stack of addresses: where the program was, then the return
/// addresses, inner first. Then give the space back to the kernel. Returns
/// how many samples the kernel lost because the buffer was full.
fn take(ring: &Ring, stacks: &mut Vec<Vec<u64>>) -> u64 {
    // data_head (at 1024): Acquire, so that the samples before it are
    // there to read. data_tail (at 1032): only khoji writes it.
    let head = ring.number(1024).load(Ordering::Acquire);
    let mut at = ring.number(1032).load(Ordering::Relaxed);
    let mut lost = 0;
    while at < head {
        let header = ring.word_at(at);
        let (kind, size) = (header as u32, header >> 48); // type: 4 bytes; size: the top 2
        if kind == 9 {
            // PERF_RECORD_SAMPLE: ip, pid and tid, then nr and nr addresses.
            let count = ring.word_at(at + 24);
            let stack = (0..count).map(|i| ring.word_at(at + 32 + 8 * i));
            // The kernel marks where user-space addresses begin with
            // PERF_CONTEXT_USER (-512); such markers are not addresses.
            stacks.push(stack.filter(|&a| a < (-4096i64) as u64).collect());
        } else if kind == 2 {
            lost += ring.word_at(at + 16); // PERF_RECORD_LOST: id, then how many
        }
        at += size;
    }
    // Release: khoji has read the samples before the kernel may write there.
    ring.number(1032).store(head, Ordering::Release);
    lost
}

/// Name each address of each stack: the function it is in, without the
/// "+0x..." (or the file, for a library function with no name). A return
/// address is the instruction after the call: khoji names the call itself,
/// 4 bytes before. Stacks come out outer first: _start, ..., main, ...
fn name_all(pid: i32, stacks: &[Vec<u64>]) -> Vec<Vec<String>> {
    let mut d = Debugger {
        pid,
        symbols: Vec::new(),
        base: 0,
        breaks: HashMap::new(),
        files: HashMap::new(),
        seen: 0,
    };
    let mut named = Vec::new();
    for stack in stacks {
        let mut names = Vec::new();
        for (i, &address) in stack.iter().enumerate() {
            let place = d.name(if i == 0 { address } else { address - 4 });
            names.push(place.split('+').next().unwrap_or("").to_string());
        }
        names.reverse();
        named.push(names);
    }
    named
}

/// Let the program run to its end, and take the samples while it runs:
/// khoji wakes every 10 ms, so the buffer never fills. ptrace stops the
/// program only twice: after execve, and as it ends (TRACEEXIT), when its
/// memory is still there for naming addresses. Returns the named stacks,
/// how many samples were lost, and the program's exit status.
fn run(pid: i32, ring: &Ring) -> io::Result<(Vec<Vec<String>>, u64, i32)> {
    let (mut addresses, mut stacks, mut lost) = (Vec::new(), Vec::new(), 0);
    sys::resume(pid, sys::PTRACE_CONT, 0)?;
    loop {
        lost += take(ring, &mut addresses);
        let Some(word) = sys::wait_now(pid)? else {
            sleep(Duration::from_millis(10));
            continue;
        };
        let mut give = 0;
        match sys::status(word) {
            Status::Stopped(sys::SIGTRAP, sys::EVENT_EXIT) => {
                lost += take(ring, &mut addresses); // the last ones
                stacks = name_all(pid, &addresses);
            }
            Status::Stopped(sys::SIGTRAP, _) => {} // after execve
            Status::Stopped(signal, _) => give = signal,
            Status::Exited(code) => return Ok((stacks, lost, code)),
            Status::Killed(n) => return Ok((stacks, lost, 128 + n)),
        }
        sys::resume(pid, sys::PTRACE_CONT, give)?;
    }
}

/// khoji profile [--exact] [--svg FILE] PROGRAM ...
pub fn profile(args: &[String]) -> io::Result<i32> {
    let (opts, program) = options(args);
    let pid = sys::spawn(&program, &[])?;
    // EXITKILL first: if khoji is refused and stops, the program ends too.
    sys::set_options(pid, sys::TRACEEXEC | sys::TRACEEXIT | sys::EXITKILL)?;
    let ring = open(pid)?;
    let (stacks, lost, code) = run(pid, &ring)?;
    report(&program[0], &stacks, lost, value(&opts, "--exact").is_some());
    if let Some(file) = value(&opts, "--svg") {
        std::fs::write(&file, flame::draw(&program[0], &stacks))?;
        say(&format!("FLAME GRAPH in {file}: open it in a web browser"));
    }
    Ok(code)
}

/// What khoji counts for one function: in how many samples it is on the
/// stack, in how many it is running its own code (at the top of the
/// stack), and how deep in the stack it is most often.
#[derive(Default)]
struct Row {
    on: usize,
    own: usize,
    depths: HashMap<usize, usize>,
}

fn rows(stacks: &[Vec<String>]) -> Vec<(String, Row)> {
    let mut rows: HashMap<String, Row> = HashMap::new();
    for stack in stacks {
        for (depth, function) in stack.iter().enumerate() {
            let row = rows.entry(function.clone()).or_default();
            if !stack[..depth].contains(function) {
                row.on += 1;
                *row.depths.entry(depth).or_default() += 1;
            }
        }
        if let Some(top) = stack.last() {
            rows.get_mut(top).unwrap().own += 1;
        }
    }
    rows.into_iter().collect()
}

/// A share in percent, rounded to the nearest 10: samples wobble a little
/// from run to run, and "about 70%" is what matters.
fn about(part: usize, whole: usize) -> usize {
    (part as f64 * 10.0 / whole.max(1) as f64).round() as usize * 10
}

fn report(name: &str, stacks: &[Vec<String>], lost: u64, exact: bool) {
    let n = stacks.len();
    let mut rows = rows(stacks);
    let depth =
        |row: &Row| row.depths.iter().max_by_key(|(d, count)| (**count, usize::MAX - **d)).map(|(d, _)| *d);
    rows.sort_by_key(|(name, row)| (usize::MAX - about(row.on, n), depth(row), name.clone()));
    if exact {
        say(&format!("PROFILE {name}: {n} samples, {lost} lost"));
    } else {
        let about_n = crate::thousands(((n + 50) / 100 * 100) as u64);
        let rate = (1_000_000_000 + PERIOD / 2) / PERIOD; // samples a second, rounded
        say(&format!("PROFILE {name}: about {about_n} samples, {rate} a second"));
        rows.retain(|(_, row)| row.on * 100 >= 5 * n); // only functions in 5% or more
    }
    let width = rows.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    for (function, row) in &rows {
        say(&format!("FUNCTION {function:width$}  {}", shares(row, n, exact)));
    }
}

/// A function's shares of the `n` samples, exact or rounded.
fn shares(row: &Row, n: usize, exact: bool) -> String {
    if exact {
        let percent = |part: usize| part as f64 * 100.0 / n as f64;
        format!(
            "on the stack in {} ({:.1}%), its own code {} ({:.1}%)",
            row.on,
            percent(row.on),
            row.own,
            percent(row.own)
        )
    } else {
        format!("on the stack in about {}%, its own code about {}%", about(row.on, n), about(row.own, n))
    }
}
