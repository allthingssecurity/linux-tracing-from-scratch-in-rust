//! khoji attach PID: join a program that is already running, and show its
//! calls from then on. Linux allows this only to some: see ptrace_scope.
use crate::sys;
use crate::trace::{Program, Tracer};
use crate::{count, fail, options, say};
use std::fs;
use std::io;

/// The threads of a running program: one folder each in /proc/PID/task.
fn threads(pid: i32) -> io::Result<Vec<i32>> {
    let mut tids = Vec::new();
    for entry in fs::read_dir(format!("/proc/{pid}/task"))? {
        tids.push(entry?.file_name().to_string_lossy().parse().unwrap_or(0));
    }
    tids.sort();
    Ok(tids)
}

pub fn attach(args: &[String]) -> io::Result<i32> {
    let (opts, rest) = options(args);
    let pid: i32 =
        rest.first().and_then(|p| p.parse().ok()).ok_or(io::Error::other("attach to which pid?"))?;
    let name = fs::read_to_string(format!("/proc/{pid}/comm"))?.trim().to_string();
    let mut tracer = Tracer::new(&opts)?;
    let tids = threads(pid)?;
    tracer.follow |= tids.len() > 1; // several threads: each line says whose it is
    tracer.first = pid;
    tracer.name = name.clone();
    for &tid in &tids {
        // PTRACE_SEIZE joins without stopping the program; PTRACE_INTERRUPT
        // then stops it, wherever it is. (No EXITKILL: if khoji ends first,
        // the program goes on as if nothing happened.)
        if let Err(e) = sys::seize(tid, tracer.ptrace_options()) {
            let scope = fs::read_to_string("/proc/sys/kernel/yama/ptrace_scope").unwrap_or_default();
            fail(&format!("ATTACH pid {pid} refused: {}; ptrace_scope is {}", sys::why(&e), scope.trim()));
        }
        sys::interrupt(tid)?;
        tracer.programs.insert(tid, Program { started: true, thread: tid != pid, ..Program::default() });
    }
    say(&format!("ATTACH pid {pid} ({name}), {}", count(tids.len(), "thread")));
    tracer.watch()
}
