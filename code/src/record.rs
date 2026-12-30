//! khoji record PROGRAM: a flight recorder for a program and its whole
//! family, such as an AI agent and the commands it runs: which programs
//! ran, which files they opened, where they connected. At the end, the
//! family tree with what each one did.
use crate::trace::{Call, Program, Tracer};
use crate::{count, say};
use std::io;

/// Files that nearly every program opens as it starts: libraries, their
/// cache, shared data such as language settings (/usr/share), and the
/// kernel's own files. khoji counts them, and does not list them.
const SYSTEM_FILES: &[&str] = &["/lib/", "/usr/lib/", "/etc/ld.so.cache", "/usr/share/", "/proc/", "/sys/"];

/// Note in `program` what a call did; the line to print about it, if any.
/// `failed` is empty, or the error the call gave.
fn what_it_did(program: &mut Program, call: &Call, failed: &str) -> Option<String> {
    let texts = &call.texts;
    match call.name.as_str() {
        "execve" | "execveat" if failed.is_empty() => {
            program.ran.push(texts[0].clone());
            Some(format!("RUN {} {}", texts[0], texts[1]))
        }
        "openat" if SYSTEM_FILES.iter().any(|s| texts[1].trim_matches('"').starts_with(s)) => {
            program.system_files += 1;
            None
        }
        "openat" => {
            program.opened.push(texts[1].clone());
            Some(format!("OPEN {} {}{failed}", texts[1], texts[2]))
        }
        "connect" => {
            program.connected.push(texts[1].clone());
            Some(format!("CONNECT {}{failed}", texts[1]))
        }
        _ => None,
    }
}

/// khoji record PROGRAM ...: follow the whole family, stopping only at the
/// calls that matter here.
pub fn record(args: &[String]) -> io::Result<i32> {
    let opts = [
        ("--follow".to_string(), String::new()),
        ("--filter".to_string(), "execve,execveat,openat,connect".to_string()),
    ];
    let mut tracer = Tracer::new(&opts)?;
    tracer.record = true;
    tracer.start(args)?;
    tracer.watch()
}

impl Tracer {
    /// After a call returns: note what it did, and say so.
    pub fn note(&mut self, pid: i32, call: &Call, answer: i64, is_error: bool) {
        if !self.record {
            return;
        }
        let failed =
            if is_error { format!(": {}", crate::sys::error_text(-answer as i32)) } else { String::new() };
        let program = self.programs.get_mut(&pid).unwrap();
        if let Some(line) = what_it_did(program, call, &failed) {
            self.tell(pid, &line);
        }
    }

    /// The family tree: each program under its parent, with what it did.
    pub fn tree(&self) {
        if !self.record {
            return;
        }
        say("TREE each program under the one that started it: what it ran, and how much it opened");
        for pid in &self.order {
            let Some(program) = self.finished.get(pid) else { continue };
            if program.thread {
                continue;
            }
            let mut depth = 0;
            let mut parent = program.parent;
            while let Some(p) = self.finished.get(&parent) {
                depth += 1;
                parent = p.parent;
            }
            let ran = program.ran.last().map_or("(no program of its own)", |r| r.as_str());
            let did = [
                count(program.opened.len(), "file"),
                count(program.connected.len(), "connection"),
                count(program.system_files, "system file"),
            ];
            say(&format!("TREE {}{pid} {ran}: {}", "  ".repeat(depth), did.join(", ")));
        }
    }
}
