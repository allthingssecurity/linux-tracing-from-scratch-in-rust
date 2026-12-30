//! khoji lib PROGRAM: the calls a program makes into the C library, the
//! way ltrace shows them. khoji puts a breakpoint on each library function
//! the program uses, and one where each call returns to.
use crate::arch;
use crate::debug::{self, Debugger, done};
use crate::decode::{self, Kind, Kind::*};
use crate::elf::{self, Elf};
use crate::sys::{self, Status};
use crate::{options, say};
use std::collections::HashMap;
use std::io;

/// The library functions khoji knows: their arguments, and their answer
/// (None: they give none, "void" in C). For printf and its kind, the
/// arguments after the format are left out ("...").
const FUNCTIONS: &[(&str, &[Kind], Option<Kind>)] = &[
    ("puts", &[Text], Some(Number)),
    ("printf", &[Text], Some(Number)),
    ("__printf_chk", &[Number, Text], Some(Number)),
    ("snprintf", &[Address, Number, Text], Some(Number)),
    ("getenv", &[Text], Some(Text)),
    ("strlen", &[Text], Some(Number)),
    ("open", &[Text, OpenFlags], Some(Number)),
    ("read", &[Number, Filled, Number], Some(Number)),
    ("write", &[Number, Bytes, Number], Some(Number)),
    ("close", &[Number], Some(Number)),
    ("perror", &[Text], None),
    ("malloc", &[Number], Some(Address)),
    ("free", &[Address], None),
    ("__cxa_finalize", &[Address], None),
];

/// What khoji knows about a function: from the table, or a guess (one
/// argument, a number for the answer).
fn known(name: &str) -> (&'static [Kind], Option<Kind>) {
    match FUNCTIONS.iter().find(|f| f.0 == name) {
        Some(f) => (f.1, f.2),
        None => (&[Guess], Some(Guess)),
    }
}

/// The program's links to the library. For each library function it
/// calls, the file has a slot (in the GOT, the global offset table) that
/// the dynamic loader fills with the function's address. The list of
/// slots is the section .rela.plt: 24 bytes each, the slot's place, then
/// its kind (low half) and which symbol of .dynsym (high half).
fn slots(file: &Elf) -> Vec<(String, u64)> {
    let symbols = file.table(elf::DYNSYM);
    let mut slots = Vec::new();
    for section in file.sections.iter().filter(|s| s.name == ".rela.plt") {
        for at in (section.offset..section.offset + section.size).step_by(24) {
            let place = elf::u64_at(&file.bytes, at);
            let info = elf::u64_at(&file.bytes, at + 8);
            if info & 0xffff_ffff == arch::JUMP_SLOT {
                slots.push((symbols[(info >> 32) as usize].name.clone(), place));
            }
        }
    }
    slots
}

/// A call that has started and not yet returned.
struct Open {
    name: String,
    args: [u64; 6],
    texts: Vec<String>,
}

pub fn lib(args: &[String]) -> io::Result<i32> {
    let (_, program) = options(args);
    let mut d = Debugger::start(&program)?;
    let path = std::fs::read_link(format!("/proc/{}/exe", d.pid))?.to_string_lossy().into_owned();
    // Run to main: by then the dynamic loader has loaded the library and
    // filled every slot (Ubuntu links programs with BIND_NOW).
    let main = d.address_of("main")?;
    d.insert(main)?;
    sys::resume(d.pid, sys::PTRACE_CONT, 0)?;
    sys::wait(d.pid)?;
    d.remove(main)?;
    let mut targets = HashMap::new();
    for (name, slot) in slots(&Elf::read(&path)?) {
        let address = sys::peek(d.pid, d.base + slot)?;
        if address == 0 {
            continue; // a weak link to nothing, such as __gmon_start__
        }
        say(&format!("LINK {name} goes to {}", d.name(address)));
        d.insert(address)?;
        targets.insert(address, name);
    }
    watch(&mut d, &targets, &path, &program[0])
}

/// Go on from breakpoint to breakpoint until the program ends.
fn watch(d: &mut Debugger, targets: &HashMap<u64, String>, path: &str, name: &str) -> io::Result<i32> {
    let mut open: HashMap<u64, Vec<Open>> = HashMap::new(); // by the address they return to
    let mut give = 0;
    loop {
        sys::resume(d.pid, sys::PTRACE_CONT, give)?;
        give = 0;
        let (_, word) = sys::wait(d.pid)?;
        let pc = match sys::status(word) {
            Status::Exited(code) => return done(name, &format!("exit status {code}"), code),
            Status::Killed(n) => return done(name, &format!("killed by {}", sys::signal_name(n)), 128 + n),
            Status::Stopped(sys::SIGTRAP, 0) => match d.at_break()? {
                Some(regs) => regs.pc,
                None => continue, // not a breakpoint of khoji's
            },
            Status::Stopped(signal, _) => {
                give = signal; // not khoji's: hand it on
                continue;
            }
        };
        if let Some(function) = targets.get(&pc) {
            started(d, function, path, &mut open)?;
        } else if let Some(calls) = open.get_mut(&pc) {
            let call = calls.pop().unwrap();
            if calls.is_empty() {
                open.remove(&pc); // no call returns here now: take the breakpoint away
                d.remove(pc)?;
            }
            returned(d, call)?;
        }
    }
}

/// A library function has started. If the program itself called it (and
/// not the library, from inside), note the call and put a breakpoint
/// where it returns to: the address in x30.
fn started(
    d: &mut Debugger,
    function: &str,
    path: &str,
    open: &mut HashMap<u64, Vec<Open>>,
) -> io::Result<()> {
    let regs = arch::registers(d.pid)?;
    let back = arch::return_address(d.pid, &regs)?;
    if debug::file_at(d.pid, back).as_deref() == Some(path) {
        let args: [u64; 6] = regs.x[..6].try_into().unwrap();
        let (kinds, _) = known(function);
        let texts = kinds
            .iter()
            .enumerate()
            .map(|(i, &k)| decode::argument(d.pid, k, args[i], args[i + 1]))
            .collect();
        if !open.contains_key(&back) {
            d.insert(back)?;
        }
        open.entry(back).or_default().push(Open { name: function.to_string(), args, texts });
    }
    d.step_over(regs.pc)
}

/// A call has returned: show it, with its answer from x0.
fn returned(d: &mut Debugger, mut call: Open) -> io::Result<()> {
    let x0 = arch::registers(d.pid)?.x[arch::ANSWER];
    let (kinds, answer) = known(&call.name);
    for (i, &kind) in kinds.iter().enumerate() {
        if kind == Filled {
            call.texts[i] = decode::argument(d.pid, Bytes, call.args[i], x0);
        }
    }
    if call.name.ends_with("printf") {
        call.texts.push("...".to_string());
    }
    let answer = match answer {
        Some(kind) => decode::argument(d.pid, kind, x0, 0),
        None => "<void>".to_string(),
    };
    say(&format!("LIB {}({}) = {answer}", call.name, call.texts.join(", ")));
    Ok(())
}
