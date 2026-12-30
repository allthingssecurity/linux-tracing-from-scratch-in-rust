//! khoji kernel PROGRAM: the kernel's own logbook, ftrace. Its controls are
//! plain text files in /sys/kernel/tracing (tracefs). khoji makes its own
//! space there (an instance), turns on a few events for PROGRAM, and reads
//! what the kernel writes, line by line, from trace_pipe. The program's
//! output goes into the same log (see `start`), so it comes out in its
//! place among the events.
use crate::elf::{self, Elf};
use crate::{fail, options, say, value};
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::process::CommandExt;
use std::os::unix::process::ExitStatusExt;
use std::process::{Child, Command, ExitStatus};
use std::thread::sleep;
use std::time::Duration;

const TRACING: &str = "/sys/kernel/tracing";
const SPACE: &str = "/sys/kernel/tracing/instances/khoji";

/// The kernel's events khoji turns on: when the program starts (exec),
/// opens a file (the entry and exit of openat), and ends.
const EVENTS: &[&str] = &[
    "sched/sched_process_exec",
    "syscalls/sys_enter_openat",
    "syscalls/sys_exit_openat",
    "sched/sched_process_exit",
];

/// Write `text` into a control file of tracefs.
fn write(path: &str, text: &str) -> io::Result<()> {
    fs::write(path, text).map_err(|e| io::Error::new(e.kind(), format!("{path}: {e}")))
}

/// Add a line to kprobe_events or uprobe_events. They must be opened to
/// append: opened plainly (to replace), the kernel deletes every probe first.
fn add_probe(file: &str, line: &str) -> io::Result<()> {
    say(&format!("PROBE {line}"));
    let mut events = OpenOptions::new().append(true).open(format!("{TRACING}/{file}"))?;
    events.write_all(format!("{line}\n").as_bytes())
}

/// Turn on one event in khoji's space, for this program's name only.
fn turn_on(event: &str, name: &str) -> io::Result<()> {
    write(&format!("{SPACE}/events/{event}/filter"), &format!("comm == \"{name}\""))?;
    write(&format!("{SPACE}/events/{event}/enable"), "1")
}

/// --kprobe 'FUNCTION ARGS': a probe where a kernel function starts.
fn kprobe(spec: &str) -> io::Result<String> {
    add_probe("kprobe_events", &format!("p:khoji/kprobe {spec}"))?;
    Ok("khoji/kprobe".to_string())
}

/// --uprobe FUNCTION: probes where a function of the program starts (with
/// its first two arguments, in x0 and x1; rdi and rsi on x86-64) and
/// returns (with x0; rax).
fn uprobe(path: &str, function: &str) -> io::Result<Vec<String>> {
    let file = Elf::read(path)?;
    let symbols = file.symbols();
    let symbol = elf::find(&symbols, function).ok_or(io::Error::other(format!("no function {function}")))?;
    let offset = file.file_offset(symbol.value).ok_or(io::Error::other("not in the file"))?;
    let [a, b, answer] = crate::arch::PROBE_REGISTERS;
    add_probe("uprobe_events", &format!("p:khoji/{function} {path}:{offset:#x} a={a}:s64 b={b}:s64"))?;
    add_probe("uprobe_events", &format!("r:khoji/{function}_return {path}:{offset:#x} answer={answer}:s64"))?;
    Ok(vec![format!("khoji/{function}"), format!("khoji/{function}_return")])
}

/// Who ran sudo: the program runs as them, with their home folder, and
/// only khoji runs as root.
fn sudo_user() -> Option<(u32, u32, String)> {
    let uid: u32 = std::env::var("SUDO_UID").ok()?.parse().ok()?;
    let gid: u32 = std::env::var("SUDO_GID").ok()?.parse().ok()?;
    let users = fs::read_to_string("/etc/passwd").ok()?;
    let user = users
        .lines()
        .map(|l| l.split(':').collect::<Vec<_>>())
        .find(|u| u.len() > 5 && u[2] == uid.to_string())?;
    Some((uid, gid, user[5].to_string()))
}

/// Start the program, at the same addresses on every run. Its output goes
/// to the space's trace_marker: each write becomes a line of the kernel's
/// log (tracing_mark_write), between the events before it and after it.
/// Printed by khoji's own, the output could land a little early or late.
fn start(program: &[String]) -> io::Result<Child> {
    let mut command = Command::new(&program[0]);
    command.args(&program[1..]);
    command.stdout(OpenOptions::new().write(true).open(format!("{SPACE}/trace_marker"))?);
    if let Some((uid, gid, home)) = sudo_user() {
        command.uid(uid).gid(gid).env("HOME", home);
    }
    unsafe {
        command.pre_exec(|| {
            crate::sys::same_addresses();
            Ok(())
        });
    }
    command.spawn()
}

/// The event in a line from trace_pipe. A line starts with the program's
/// name and pid, the processor, flags and the time, which change from run
/// to run; then ": " and the event, which khoji prints.
fn event_text(line: &str) -> Option<&str> {
    let after = &line[line.find("] ")? + 2..];
    Some(&after[after.find(": ")? + 2..])
}

/// The event with each pid number (pid=1234, old_pid=1234) written as PID:
/// the kernel's pid numbers change from run to run.
fn without_pids(text: &str) -> String {
    let words: Vec<String> = text
        .split(' ')
        .map(|word| match word.split_once("pid=") {
            Some((before, number)) if number.parse::<u32>().is_ok() => format!("{before}pid=PID"),
            _ => word.to_string(),
        })
        .collect();
    words.join(" ")
}

/// Read what the kernel has written so far, and print each whole line: an
/// event, or what the program wrote, as it wrote it (to khoji's output).
fn read_lines(pipe: &mut fs::File, rest: &mut String, raw: bool) {
    let mut buf = [0u8; 65536];
    while let Ok(n @ 1..) = pipe.read(&mut buf) {
        rest.push_str(&String::from_utf8_lossy(&buf[..n]));
    }
    while let Some(end) = rest.find('\n') {
        let line: String = rest.drain(..=end).collect();
        if raw {
            say(&format!("RAW {}", line.trim_end()));
            continue;
        }
        match event_text(&line).map(|text| text.trim_end_matches('\n')) {
            Some(text) => match text.strip_prefix("tracing_mark_write: ") {
                Some(output) => print_output(output),
                None => say(&format!("EVENT {}", without_pids(text))),
            },
            None => print_output(line.trim_end_matches('\n')), // more lines of one write
        }
    }
}

/// The events to turn on: the probes asked for, with the exec before them;
/// or, without probes, the exec, openat and the end. Returns the events,
/// and the probes (to take away at the end).
fn events(opts: &[(String, String)], path: &str) -> io::Result<(Vec<String>, Vec<String>)> {
    let probes = match (value(opts, "--kprobe"), value(opts, "--uprobe")) {
        (Some(spec), _) => vec![kprobe(&spec)?],
        (None, Some(function)) => uprobe(path, &function)?,
        (None, None) => return Ok((EVENTS.iter().map(|e| e.to_string()).collect(), Vec::new())),
    };
    let mut events = vec![EVENTS[0].to_string()];
    events.extend(probes.iter().cloned());
    Ok((events, probes))
}

/// A line the program wrote, to khoji's output: one write, at once.
fn print_output(line: &str) {
    let mut out = io::stdout().lock();
    let _ = out.write_all(format!("{line}\n").as_bytes()).and_then(|()| out.flush());
}

/// Print the kernel's lines while the program runs, and the last ones
/// after it has ended. Returns how it ended.
fn follow(pipe: &mut fs::File, mut child: Child, raw: bool) -> io::Result<ExitStatus> {
    let mut rest = String::new();
    let status = loop {
        read_lines(pipe, &mut rest, raw);
        if let Some(status) = child.try_wait()? {
            break status;
        }
        sleep(Duration::from_millis(10));
    };
    sleep(Duration::from_millis(50)); // the last lines
    read_lines(pipe, &mut rest, raw);
    Ok(status)
}

/// khoji kernel [--kprobe 'FUNCTION ARGS'] [--uprobe FUNCTION] [--raw] PROGRAM ...
pub fn kernel(args: &[String]) -> io::Result<i32> {
    let (opts, program) = options(args);
    if fs::read_dir(TRACING).is_err() {
        fail("KERNEL refused: only root may use /sys/kernel/tracing; run khoji kernel with sudo");
    }
    let path = fs::canonicalize(&program[0])?.to_string_lossy().into_owned(); // before khoji makes anything
    if fs::create_dir(SPACE).is_err() {
        fail(&format!("{SPACE} is there already, or cannot be made: ./run clean takes it away"));
    }
    // The kernel keeps 15 letters of a program's name (its comm).
    let name: String = path.rsplit('/').next().unwrap_or("").chars().take(15).collect();
    let (events, probes) = events(&opts, &path)?;
    for event in &events {
        turn_on(event, &name)?;
    }
    let raw = value(&opts, "--raw").is_some();
    let mut pipe = fs::File::open(format!("{SPACE}/trace_pipe"))?;
    set_nonblocking(&pipe);
    if !raw {
        say(&format!("START {name}: each event without the columns before it (pid, processor, flags, time)"));
        say("NOTE pid numbers in the events are written as PID; khoji kernel --raw shows the lines whole");
    }
    let child = start(&program)?;
    let status = follow(&mut pipe, child, raw)?;
    // khoji's own exit status: the program's, or 128 + the signal's number.
    let code = match (status.code(), status.signal()) {
        (Some(code), _) => {
            say(&format!("DONE {name} ended, exit status {code}"));
            code
        }
        (None, signal) => {
            let number = signal.unwrap_or(0);
            say(&format!("DONE {name} ended, killed by {}", crate::sys::signal_name(number)));
            128 + number
        }
    };
    tidy_up(&events, &probes, pipe)?;
    Ok(code)
}

/// Make trace_pipe answer at once when it has nothing (O_NONBLOCK), rather
/// than wait for the next event.
fn set_nonblocking(pipe: &fs::File) {
    use std::os::fd::AsRawFd;
    unsafe {
        crate::sys::fcntl(pipe.as_raw_fd(), 4, 0o4000); // F_SETFL, O_NONBLOCK
    }
}

/// Leave tracefs as khoji found it, in this order: the events off, the
/// pipe closed (an open pipe keeps the space busy), the space removed, then
/// the probes (a probe cannot go while an event of it is on).
fn tidy_up(events: &[String], probes: &[String], pipe: fs::File) -> io::Result<()> {
    for event in events {
        write(&format!("{SPACE}/events/{event}/enable"), "0")?;
    }
    drop(pipe);
    fs::remove_dir(SPACE)?;
    for probe in probes {
        let file = if probe == "khoji/kprobe" { "kprobe_events" } else { "uprobe_events" };
        let mut events = OpenOptions::new().append(true).open(format!("{TRACING}/{file}"))?;
        events.write_all(format!("-:{probe}\n").as_bytes())?;
    }
    Ok(())
}
