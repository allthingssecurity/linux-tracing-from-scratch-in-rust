//! khoji look PID: what /proc says about a running program, without stopping
//! it or asking it anything. For each running program the kernel shows a
//! folder /proc/PID, and makes up each file in it at the moment you read it.
use crate::{count, say};
use std::fs;
use std::io;

/// The value of one line of /proc/PID/status: for `State`, the line
/// `State:  S (sleeping)` gives `S (sleeping)`.
fn field(status: &str, name: &str) -> String {
    let line = status.lines().find(|l| l.starts_with(&format!("{name}:")));
    line.map(|l| l[name.len() + 1..].trim().to_string()).unwrap_or_default()
}

/// The open files: /proc/PID/fd has one link per file descriptor, named by
/// its number and pointing at what is open there.
fn open_files(dir: &str) -> io::Result<Vec<(u32, String)>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(format!("{dir}/fd"))? {
        let entry = entry?;
        let fd = entry.file_name().to_string_lossy().parse().unwrap_or(0);
        let target = fs::read_link(entry.path())?;
        files.push((fd, target.to_string_lossy().into_owned()));
    }
    files.sort();
    Ok(files)
}

/// The memory map: /proc/PID/maps has one line per piece of memory, such as
/// `aaaaaaaa0000-aaaaaaaa1000 r-xp 00000000 fd:01 1234  /home/you/lab/sleepy`.
/// Pieces with the same name are added up: (name, KiB, how many pieces).
fn memory(dir: &str) -> io::Result<Vec<(String, u64, usize)>> {
    let mut parts: Vec<(String, u64, usize)> = Vec::new();
    for line in fs::read_to_string(format!("{dir}/maps"))?.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let (start, end) = fields[0].split_once('-').unwrap_or(("0", "0"));
        let size = u64::from_str_radix(end, 16).unwrap_or(0) - u64::from_str_radix(start, 16).unwrap_or(0);
        let name = fields.get(5).unwrap_or(&"(no name)").to_string();
        match parts.iter_mut().find(|p| p.0 == name) {
            Some(part) => {
                part.1 += size / 1024;
                part.2 += 1;
            }
            None => parts.push((name, size / 1024, 1)),
        }
    }
    Ok(parts)
}

/// The first line: the program's name, state, parent, threads, tracer.
fn header(pid: &str, status: &str) {
    let tracer = field(status, "TracerPid");
    let traced = if tracer == "0" { "nobody".to_string() } else { format!("pid {tracer}") };
    let threads = field(status, "Threads").parse().unwrap_or(0);
    say(&format!(
        "LOOK pid {pid} ({}), state {}, parent {}, {}, traced by {traced}",
        field(status, "Name"),
        field(status, "State"),
        field(status, "PPid"),
        count(threads, "thread")
    ));
}

/// The last line: files, pieces of memory, and the calls counted in
/// /proc/PID/io: the read and write calls the program has made so far.
fn totals(dir: &str, files: usize, pieces: usize) {
    let io = fs::read_to_string(format!("{dir}/io")).unwrap_or_default();
    let reads = field(&io, "syscr").parse().unwrap_or(0);
    let writes = field(&io, "syscw").parse().unwrap_or(0);
    say(&format!(
        "DONE {} open, memory in {}, {} and {} so far",
        count(files, "file"),
        count(pieces, "piece"),
        count(reads, "read call"),
        count(writes, "write call")
    ));
}

pub fn look(pid: &str) -> io::Result<()> {
    let dir = format!("/proc/{pid}");
    if fs::metadata("/proc/self").is_err() {
        return Err(io::Error::other("there is no /proc here: khoji look needs Linux"));
    }
    let status = fs::read_to_string(format!("{dir}/status"))
        .map_err(|e| io::Error::new(e.kind(), format!("no program with pid {pid:?}: {e}")))?;
    header(pid, &status);
    let files = open_files(&dir)?;
    for (fd, target) in &files {
        say(&format!("FILE {fd} {target}"));
    }
    let parts = memory(&dir)?;
    for (name, kib, pieces) in &parts {
        say(&format!("MEMORY {name}: {kib} KiB in {}", count(*pieces, "piece")));
    }
    totals(&dir, files.len(), parts.iter().map(|p| p.2).sum());
    Ok(())
}
