//! khoji trace PROGRAM: run a program and show each system call it makes,
//! with its arguments and its answer, the way strace does.
use crate::arch;
use crate::decode;
use crate::sys::{self, Status};
use crate::{count, options, say, say_for, value};
use std::collections::HashMap;
use std::io;

/// A system call, between its entry stop and its exit stop.
pub struct Call {
    pub name: String,
    pub args: [u64; 6],
    /// The arguments as text, made at the entry stop.
    pub texts: Vec<String>,
    /// What khoji changes: an error to fail it with, an answer to give.
    pub fail: Option<i32>,
    pub answer: Option<i64>,
}

/// What khoji keeps about each program it traces.
#[derive(Default)]
pub struct Program {
    /// The call it is in, between the entry stop and the exit stop.
    pub call: Option<Call>,
    /// Its parent (0 if khoji started or joined it), and whether it is a
    /// thread of its parent rather than a program of its own.
    pub parent: i32,
    pub thread: bool,
    /// Its first stop has come; it is kept stopped until its parent waits;
    /// it is in a call that waits for others.
    pub started: bool,
    pub held: bool,
    pub waiting: bool,
    /// For khoji record: the programs it ran, the files it opened, the
    /// places it connected to, and the system files it opened.
    pub ran: Vec<String>,
    pub opened: Vec<String>,
    pub connected: Vec<String>,
    pub system_files: usize,
}

pub struct Tracer {
    pub programs: HashMap<i32, Program>,
    /// The program khoji started (or joined), its name, and how it ended.
    pub first: i32,
    pub name: String,
    pub end: String,
    /// --registers CALL: show the registers at the stops of this call.
    pub registers: String,
    pub follow: bool,
    /// --filter: the calls the program stops at; and the numbers the
    /// kernel's filter stops it at (those, and any khoji needs itself).
    pub filter: Vec<String>,
    pub stop_at: Vec<u64>,
    /// --fail CALL=ERROR and --answer CALL=NUMBER, until they are used.
    pub fails: Vec<(String, i32)>,
    pub answers: Vec<(String, i64)>,
    /// khoji record: no line per call; notes for the story at the end.
    pub record: bool,
    pub order: Vec<i32>,
    pub finished: HashMap<i32, Program>,
    pub calls: u64,
    pub stops: u64,
    /// The first program's exit status, for khoji's own.
    pub code: i32,
}

pub fn trace(args: &[String]) -> io::Result<i32> {
    let (opts, program) = options(args);
    let mut tracer = Tracer::new(&opts)?;
    tracer.start(&program)?;
    tracer.watch()
}

impl Tracer {
    pub fn new(opts: &[(String, String)]) -> io::Result<Tracer> {
        let mut tracer = Tracer {
            programs: HashMap::new(),
            first: 0,
            name: String::new(),
            end: String::new(),
            registers: value(opts, "--registers").unwrap_or_default(),
            follow: value(opts, "--follow").is_some(),
            filter: Vec::new(),
            stop_at: Vec::new(),
            fails: Vec::new(),
            answers: Vec::new(),
            record: false,
            order: Vec::new(),
            finished: HashMap::new(),
            calls: 0,
            stops: 0,
            code: 0,
        };
        tracer.set_filter(opts)?;
        tracer.set_drills(opts)?;
        Ok(tracer)
    }

    /// Start the program, stopped; make khoji's settings; let it go on.
    pub fn start(&mut self, program: &[String]) -> io::Result<()> {
        let pid = sys::spawn(program, &self.filter_program())?;
        self.first = pid;
        self.name = program[0].rsplit('/').next().unwrap_or("").to_string();
        self.programs.insert(pid, Program { started: true, ..Program::default() });
        self.order.push(pid);
        sys::set_options(pid, self.ptrace_options() | sys::EXITKILL)?;
        self.go_on(pid, 0)
    }

    /// What the kernel should stop the program for: system calls, marked
    /// with 0x80 (TRACESYSGOOD), and a successful execve (TRACEEXEC).
    pub fn ptrace_options(&self) -> u64 {
        let mut options = sys::TRACESYSGOOD | sys::TRACEEXEC;
        if self.follow {
            options |= sys::TRACEFORK | sys::TRACEVFORK | sys::TRACECLONE;
        }
        if !self.filter.is_empty() {
            options |= sys::TRACESECCOMP;
        }
        options
    }

    /// Wait for stops, one at a time, until every program has ended.
    /// Returns the first program's exit status.
    pub fn watch(&mut self) -> io::Result<i32> {
        while !self.programs.is_empty() {
            let (pid, word) = sys::wait(-1)?;
            // A stop, unless the program has ended: that answer is no stop.
            self.stops += matches!(sys::status(word), Status::Stopped(..)) as u64;
            match sys::status(word) {
                Status::Exited(code) => self.ended(pid, format!("exit status {code}"), code)?,
                // As a shell does: 128 + the signal's number.
                Status::Killed(number) => {
                    self.ended(pid, format!("killed by {}", sys::signal_name(number)), 128 + number)?
                }
                Status::Stopped(signal, event) => self.stopped(pid, signal, event)?,
            }
        }
        self.tree();
        self.done();
        Ok(self.code)
    }

    /// The last line: how the program ended, and how many calls it made.
    fn done(&self) {
        let (calls, stops) = (count(self.calls as usize, "system call"), count(self.stops as usize, "stop"));
        say(&format!("DONE {} ended, {}; {calls} seen, {stops}", self.name, self.end));
    }

    /// Print a line about program `pid`. A line about another program than
    /// the one khoji started carries its pid: `khoji 5: ...`.
    pub fn tell(&self, pid: i32, text: &str) {
        if pid == self.first && !self.follow {
            say(text);
        } else {
            say_for(pid, text);
        }
    }

    /// A program has ended, `how` in words, with exit status `code`.
    fn ended(&mut self, pid: i32, how: String, code: i32) -> io::Result<()> {
        let Some(program) = self.programs.remove(&pid) else { return Ok(()) };
        if pid == self.first {
            self.end = how;
            self.code = code;
        } else if !program.thread {
            self.tell(pid, &format!("END {how}"));
        }
        // Its children that are kept stopped need not wait for it any more.
        self.release(pid)?;
        if self.record {
            self.finished.insert(pid, program);
        }
        Ok(())
    }

    /// A program has stopped: say why, and let it go on.
    fn stopped(&mut self, pid: i32, signal: i32, event: i32) -> io::Result<()> {
        // A new child can stop before its parent's fork event says so.
        let program = self.programs.entry(pid).or_default();
        if !program.started {
            return self.first_stop(pid);
        }
        let mut give = 0;
        // A system call stop is marked with 0x80 (TRACESYSGOOD). A filter
        // (chapter 5) stops the program with an event instead: SECCOMP.
        let seccomp = signal == sys::SIGTRAP && event == sys::EVENT_SECCOMP;
        if signal == sys::SIGTRAP | 0x80 || seccomp {
            self.system_call(pid)?;
        } else if signal == sys::SIGTRAP && event != sys::EVENT_EXEC && event != 0 {
            return self.event(pid, event);
        } else if signal == sys::SIGTRAP && event == sys::EVENT_EXEC {
            // execve has loaded the new program; its exit stop comes next.
        } else if event == sys::EVENT_STOP {
            // The stop that PTRACE_INTERRUPT asked for (khoji attach).
        } else {
            self.tell(pid, &format!("SIGNAL {} handed on", sys::signal_name(signal)));
            give = signal;
        }
        self.go_on(pid, give)
    }

    /// Let a stopped program go on to its next system call stop, handing it
    /// `signal` (0 for none). With a filter (chapter 5), the kernel stops it
    /// at the calls khoji asked for; in between it runs freely (PTRACE_CONT),
    /// except to the exit stop of the call it is in.
    pub fn go_on(&mut self, pid: i32, signal: i32) -> io::Result<()> {
        let in_call = self.programs.get(&pid).is_some_and(|p| p.call.is_some());
        let how = if self.filter.is_empty() || in_call { sys::PTRACE_SYSCALL } else { sys::PTRACE_CONT };
        match sys::resume(pid, how, signal) {
            Err(e) if e.raw_os_error() == Some(3) => Ok(()), // ESRCH: it was killed meanwhile
            other => other,
        }
    }

    /// A system call stop: the kernel says whether it is the entry or the exit.
    fn system_call(&mut self, pid: i32) -> io::Result<()> {
        let info = sys::syscall_info(pid)?;
        match info.op {
            sys::ENTRY => self.entry(pid, &info),
            sys::SECCOMP_STOP => self.entry(pid, &info),
            sys::EXIT => self.exit(pid, &info),
            _ => Ok(()),
        }
    }

    /// The program is about to make a call: note which, with what.
    fn entry(&mut self, pid: i32, info: &sys::CallInfo) -> io::Result<()> {
        self.calls += 1;
        let name = arch::call_name(info.number);
        if name == self.registers {
            self.show_registers(pid, true, arch::argument_count(&name))?;
        }
        let texts = decode::arguments(pid, &name, &info.args);
        let call = Call { name, args: info.args, texts, fail: None, answer: None };
        let call = self.drill_at_entry(pid, call, info)?;
        // exit and exit_group never come back, so no exit stop follows.
        if call.name == "exit" || call.name == "exit_group" {
            self.show_call(pid, &decode::line(&call.name, &call.texts, "?"));
        }
        self.check_waiting(pid, &call.name)?;
        if let Some(program) = self.programs.get_mut(&pid) {
            program.call = Some(call);
        }
        Ok(())
    }

    /// The call is done: show it with its answer.
    fn exit(&mut self, pid: i32, info: &sys::CallInfo) -> io::Result<()> {
        // After khoji joins a running program, the first exit stop can come
        // without its entry: there is nothing to show for it.
        let Some(program) = self.programs.get_mut(&pid) else { return Ok(()) };
        program.waiting = false;
        let Some(mut call) = program.call.take() else { return Ok(()) };
        let (answer, is_error) = self.drill_at_exit(pid, &call, info)?;
        if call.name == self.registers {
            self.show_registers(pid, false, 0)?;
        }
        decode::after(pid, &call.name, &call.args, answer, &mut call.texts);
        let text = decode::answer(&call.name, answer, is_error);
        self.show_call(pid, &decode::line(&call.name, &call.texts, &text));
        self.note(pid, &call, answer, is_error);
        Ok(())
    }

    /// Show one call's line, unless the filter (chapter 5) or khoji record
    /// (chapter 11) leaves it out.
    fn show_call(&self, pid: i32, line: &str) {
        let name = line.split('(').next().unwrap_or("");
        if !self.filter.is_empty() && !self.filter.iter().any(|f| f == name) {
            return;
        }
        if self.record {
            return;
        }
        self.tell(pid, &format!("CALL {line}"));
    }

    /// The registers at a stop: those of the call at its entry, x0 at its exit.
    fn show_registers(&self, pid: i32, entry: bool, count: usize) -> io::Result<()> {
        let regs = arch::registers(pid)?;
        let when = if entry { "entry" } else { "exit" };
        self.tell(pid, &format!("REGISTERS at the {when}: {}", arch::call_registers(&regs, entry, count)));
        Ok(())
    }
}
