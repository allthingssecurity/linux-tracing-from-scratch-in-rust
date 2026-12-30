//! khoji debug: a small debugger. It stops the program where a function
//! starts (a breakpoint), shows the registers and the calls that led there
//! (the frames), goes on one instruction at a time, and stops the program
//! when it writes a variable (a watchpoint).
use crate::arch::{self, Regs};
use crate::elf::{self, Elf, Symbol};
use crate::sys::{self, Status};
use crate::{fail, options, say, value};
use std::collections::HashMap;
use std::fs;
use std::io;

// Why a SIGTRAP came (its si_code): a watchpoint. (For a breakpoint the
// code depends on the processor: arch::TRAP_BREAK.)
const TRAP_HWBKPT: i32 = 4;

pub struct Debugger {
    pub pid: i32,
    /// The program's functions and variables, and where its file starts.
    pub symbols: Vec<Symbol>,
    pub base: u64,
    /// Breakpoints: their address, and the instruction the BRK took the place of.
    pub breaks: HashMap<u64, u32>,
    /// Files khoji has read the symbols of, to name addresses in them.
    pub files: HashMap<String, (u64, Vec<Symbol>)>,
    /// The watched variable's value when khoji last looked at it.
    pub seen: i64,
}

impl Debugger {
    /// Start the program and stop it once execve has loaded it: its file is
    /// in memory now, and none of its own code has run yet.
    pub fn start(program: &[String]) -> io::Result<Debugger> {
        let pid = sys::spawn(program, &[])?;
        sys::set_options(pid, sys::TRACEEXEC | sys::EXITKILL)?;
        sys::resume(pid, sys::PTRACE_CONT, 0)?;
        let (_, word) = sys::wait(pid)?;
        if sys::status(word) != Status::Stopped(sys::SIGTRAP, sys::EVENT_EXEC) {
            return Err(io::Error::other(format!("{} did not start (status {word:#x})", program[0])));
        }
        let path = fs::read_link(format!("/proc/{pid}/exe"))?.to_string_lossy().into_owned();
        let file = Elf::read(&path)?;
        let base = if file.moves { elf::base(pid, &path).unwrap_or(0) } else { 0 };
        Ok(Debugger {
            pid,
            symbols: file.symbols(),
            base,
            breaks: HashMap::new(),
            files: HashMap::new(),
            seen: 0,
        })
    }

    /// The address in memory of a function or variable of the program.
    pub fn address_of(&self, name: &str) -> io::Result<u64> {
        let symbol = elf::find(&self.symbols, name).ok_or(io::Error::other(format!("no symbol {name}")))?;
        Ok(self.base + symbol.value)
    }

    /// The instruction (4 bytes) at `address`, and the 8 bytes around it.
    /// PEEKDATA reads 8 bytes; the instruction is their low half. (On
    /// x86-64: only the low byte, the one int3 covers.)
    fn instruction(&self, address: u64) -> io::Result<(u32, u64)> {
        let word = sys::peek(self.pid, address)?;
        Ok(((word & arch::BREAK_MASK) as u32, word))
    }

    /// Put a breakpoint: write BRK #0 over the instruction at `address`.
    pub fn insert(&mut self, address: u64) -> io::Result<()> {
        let (old, word) = self.instruction(address)?;
        let new = (word & !arch::BREAK_MASK) | arch::BREAK_INSTRUCTION as u64;
        sys::poke(self.pid, address, new)?;
        self.breaks.insert(address, old);
        Ok(())
    }

    /// Take a breakpoint away: put the old instruction back.
    pub fn remove(&mut self, address: u64) -> io::Result<()> {
        let Some(old) = self.breaks.remove(&address) else { return Ok(()) };
        let (_, word) = self.instruction(address)?;
        sys::poke(self.pid, address, (word & !arch::BREAK_MASK) | old as u64)
    }

    /// After a SIGTRAP from a breakpoint: the registers, with pc on the
    /// breakpoint, or None if it is not one of khoji's. On x86-64 the
    /// processor has already gone past the int3: khoji moves it back.
    pub fn at_break(&self) -> io::Result<Option<Regs>> {
        let mut regs = arch::registers(self.pid)?;
        regs.pc -= arch::PC_AFTER_BREAK;
        if !self.breaks.contains_key(&regs.pc) {
            return Ok(None);
        }
        if arch::PC_AFTER_BREAK != 0 {
            arch::set_pc(self.pid, regs.pc)?;
        }
        Ok(Some(regs))
    }

    /// Run one instruction, and wait until the kernel stops the program
    /// again. Returns false if the program ended meanwhile.
    pub fn step(&mut self) -> io::Result<bool> {
        sys::resume(self.pid, sys::PTRACE_SINGLESTEP, 0)?;
        let (_, word) = sys::wait(self.pid)?;
        Ok(matches!(sys::status(word), Status::Stopped(..)))
    }

    /// Go on past the breakpoint at `address`: put the old instruction
    /// back, run it alone, and put the BRK in again.
    pub fn step_over(&mut self, address: u64) -> io::Result<()> {
        self.remove(address)?;
        self.step()?;
        self.insert(address)
    }

    /// A name for an address: "main+0x14" in the program, "libc.so.6+0x22f1c"
    /// where a library has no name for it, or the address in hex.
    pub fn name(&mut self, address: u64) -> String {
        let Some(path) = file_at(self.pid, address) else { return format!("{address:#x}") };
        if !path.starts_with('/') {
            return path; // memory with a name but no file, such as [vdso] or [stack]
        }
        if !self.files.contains_key(&path) {
            let symbols = Elf::read(&path).map(|f| f.symbols()).unwrap_or_default();
            let base = elf::base(self.pid, &path).unwrap_or(0);
            self.files.insert(path.clone(), (base, symbols));
        }
        let (base, symbols) = &self.files[&path];
        let file = path.rsplit('/').next().unwrap_or("");
        elf::name_of(symbols, address - base).unwrap_or(format!("{file}+{:#x}", address - base))
    }

    /// The frames: the function the program is in, the one that called
    /// it, and so on. At a function's first instruction, x30 holds where it
    /// returns to, and x29 points at its caller's frame record: the caller's
    /// own saved x29 and x30. Each saved x29 points at the next record.
    pub fn frames(&mut self, regs: &Regs) -> io::Result<Vec<String>> {
        // Return addresses saved by signed code carry a signature in their
        // top bits (pointer authentication); khoji clears it.
        let signature = arch::signature_bits(self.pid);
        let mut frames = vec![self.name(regs.pc), self.name(arch::return_address(self.pid, regs)?)];
        let mut record = regs.x[arch::FRAME_POINTER];
        while record != 0 && frames.len() < 20 {
            let back = sys::peek(self.pid, record + 8)? & !signature;
            if back == 0 {
                break;
            }
            frames.push(self.name(back));
            record = sys::peek(self.pid, record)?;
        }
        Ok(frames)
    }
}

/// The file mapped at `address` in the program's memory, from /proc/PID/maps
/// (or the name of the memory there, such as [vdso], if it has one).
pub fn file_at(pid: i32, address: u64) -> Option<String> {
    let maps = fs::read_to_string(format!("/proc/{pid}/maps")).ok()?;
    for line in maps.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let (start, end) = fields[0].split_once('-')?;
        let start = u64::from_str_radix(start, 16).ok()?;
        let end = u64::from_str_radix(end, 16).ok()?;
        if (start..end).contains(&address) && fields.len() == 6 {
            return Some(fields[5].to_string());
        }
    }
    None
}

/// Put the breakpoint and the watchpoint asked for. Returns the watched
/// variable's name and address, if there is one.
fn set_up(d: &mut Debugger, opts: &[(String, String)]) -> io::Result<Option<(String, u64)>> {
    if let Some(name) = value(opts, "--break") {
        let address = d.address_of(&name)?;
        d.insert(address)?;
        say(&format!("BREAKPOINT at {name} ({address:#x}): {}", arch::break_text(d.breaks[&address])));
    }
    let Some(name) = value(opts, "--watch") else { return Ok(None) };
    let address = d.address_of(&name)?;
    arch::watch(d.pid, address, true)?;
    d.seen = sys::peek(d.pid, address)? as i64;
    let when = if arch::WATCH_BEFORE { "before" } else { "after" };
    say(&format!("WATCHPOINT on {name} ({address:#x}): stop {when} each write"));
    Ok(Some((name, address)))
}

/// khoji debug --break FUNCTION [--step] [--watch VARIABLE] PROGRAM ...
pub fn debug(args: &[String]) -> io::Result<i32> {
    let (opts, program) = options(args);
    let step = value(&opts, "--step").is_some();
    if step && value(&opts, "--watch").is_some() {
        fail("use --step or --watch, one at a time");
    }
    let mut d = Debugger::start(&program)?;
    say(&format!("LOADED {} at {:#x}", program[0], d.base));
    let watched = set_up(&mut d, &opts)?;
    let mut give = 0; // a signal to hand on
    loop {
        sys::resume(d.pid, sys::PTRACE_CONT, give)?;
        give = 0;
        let (_, word) = sys::wait(d.pid)?;
        match sys::status(word) {
            Status::Exited(code) => return done(&program[0], &format!("exit status {code}"), code),
            Status::Killed(n) => {
                return done(&program[0], &format!("killed by {}", sys::signal_name(n)), 128 + n);
            }
            Status::Stopped(sys::SIGTRAP, 0) => d.trapped(step, &watched)?,
            Status::Stopped(signal, _) => give = signal,
        }
    }
}

/// The last line. Returns the exit status for khoji's own: the program's,
/// or 128 + the number of the signal that killed it.
pub fn done(name: &str, how: &str, code: i32) -> io::Result<i32> {
    say(&format!("DONE {name} ended, {how}"));
    Ok(code)
}

impl Debugger {
    /// A SIGTRAP: from a breakpoint, or from the watchpoint.
    fn trapped(&mut self, step: bool, watched: &Option<(String, u64)>) -> io::Result<()> {
        let (code, _) = sys::trap_reason(self.pid)?;
        if code == arch::TRAP_BREAK
            && let Some(regs) = self.at_break()?
        {
            self.stopped_at_break(&regs, step)?;
        } else if code == TRAP_HWBKPT
            && let Some((name, address)) = watched
        {
            self.stopped_at_write(name, *address, &arch::registers(self.pid)?)?;
        }
        Ok(())
    }

    /// At a breakpoint: the registers with the arguments, and the frames.
    fn stopped_at_break(&mut self, regs: &Regs, step: bool) -> io::Result<()> {
        let name = self.name(regs.pc);
        let (a, b) = (arch::register_name(0), arch::register_name(1));
        let (x, y) = (arch::hex_or_number(regs.x[0]), arch::hex_or_number(regs.x[1])); // an address in hex
        say(&format!("BREAK {name}, called with {a} {x}, {b} {y}"));
        for (i, frame) in self.frames(regs)?.iter().enumerate() {
            say(&format!("FRAME {i} {frame}"));
        }
        if step { self.step_through(regs) } else { self.step_over(regs.pc) }
    }

    /// The watchpoint stops the program just before the write: read the old
    /// value, switch the watchpoint off for one step (or it would stop at
    /// the same write again and again), read the new value, switch it on.
    /// x86-64 stops just after the write: the old value is the one seen last.
    fn stopped_at_write(&mut self, name: &str, address: u64, regs: &Regs) -> io::Result<()> {
        if !arch::WATCH_BEFORE {
            let new = sys::peek(self.pid, address)? as i64;
            let old = std::mem::replace(&mut self.seen, new);
            say(&format!("WRITE {name}: {old} becomes {new}, just before {}", self.name(regs.pc)));
            return Ok(());
        }
        let old = sys::peek(self.pid, address)? as i64;
        arch::watch(self.pid, address, false)?;
        self.step()?;
        let new = sys::peek(self.pid, address)? as i64;
        arch::watch(self.pid, address, true)?;
        say(&format!("WRITE {name}: {old} becomes {new}, at {}", self.name(regs.pc)));
        Ok(())
    }

    /// --step: run the function one instruction at a time until it returns
    /// (to the address that was in x30 when it started), and show which
    /// registers each instruction changed.
    fn step_through(&mut self, start: &Regs) -> io::Result<()> {
        let back = arch::return_address(self.pid, start)?;
        let at = start.pc;
        self.remove(at)?;
        let mut before = start.clone();
        while before.pc != back {
            let place = self.name(before.pc);
            if !self.step()? {
                return Ok(());
            }
            let after = arch::registers(self.pid)?;
            say(&format!("STEP {place}{}", changes(&before, &after)));
            before = after;
        }
        let answer = arch::register_name(arch::ANSWER);
        say(&format!(
            "RETURN to {}, {answer} {}",
            self.name(back),
            arch::hex_or_number(before.x[arch::ANSWER])
        ));
        self.insert(at)
    }
}

/// The registers that differ: ": x1 0, x3 3".
fn changes(before: &Regs, after: &Regs) -> String {
    let mut text = Vec::new();
    for (i, (old, new)) in before.x.iter().zip(after.x).enumerate() {
        if *old != new {
            text.push(format!("{} {}", arch::register_name(i), arch::hex_or_number(new)));
        }
    }
    if before.sp != after.sp {
        text.push(format!("sp {:#x}", after.sp));
    }
    if text.is_empty() { String::new() } else { format!(": {}", text.join(", ")) }
}
