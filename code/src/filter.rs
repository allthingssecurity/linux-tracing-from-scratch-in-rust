//! --filter openat,write: stop the program only at these calls. A seccomp
//! filter, a small program khoji hands to the kernel, picks them out; at
//! every other call the program does not stop at all, so it runs fast.
use crate::arch;
use crate::sys::Instruction;
use crate::trace::Tracer;
use crate::{say, value};
use std::io;

// The BPF instructions the filter uses (from <linux/filter.h>).
const LOAD_WORD: u16 = 0x20; // BPF_LD | BPF_W | BPF_ABS: load 4 bytes of seccomp_data
const JUMP_IF_EQUAL: u16 = 0x15; // BPF_JMP | BPF_JEQ | BPF_K
const RETURN: u16 = 0x06; // BPF_RET | BPF_K
// What the filter answers (from <linux/seccomp.h>).
const ALLOW: u32 = 0x7fff_0000; // SECCOMP_RET_ALLOW: let the call run
const TRACE: u32 = 0x7ff0_0000; // SECCOMP_RET_TRACE: stop for the tracer first
const AUDIT_ARCH: u32 = arch::AUDIT_ARCH;

fn step(code: u16, jump_true: u8, jump_false: u8, value: u32) -> Instruction {
    Instruction { code, jump_true, jump_false, value }
}

/// The filter for these call numbers. In words: if this is not an arm64
/// call, allow it. Load the call's number. Is it the first number? Then
/// trace it. The second? ... None of them: allow it.
pub fn filter(numbers: &[u64]) -> Vec<Instruction> {
    let n = numbers.len();
    let mut program = vec![
        step(LOAD_WORD, 0, 0, 4), // seccomp_data.arch, at byte 4
        step(JUMP_IF_EQUAL, 1, 0, AUDIT_ARCH),
        step(RETURN, 0, 0, ALLOW),
        step(LOAD_WORD, 0, 0, 0), // seccomp_data.nr, at byte 0
    ];
    for (i, &number) in numbers.iter().enumerate() {
        // If equal, skip the rest of the tests and the ALLOW: to the TRACE.
        program.push(step(JUMP_IF_EQUAL, (n - i) as u8, 0, number as u32));
    }
    program.push(step(RETURN, 0, 0, ALLOW));
    program.push(step(RETURN, 0, 0, TRACE));
    program
}

/// --show-filter: the filter in words, one line per instruction.
fn show(program: &[Instruction]) {
    for (i, step) in program.iter().enumerate() {
        let text = match (step.code, step.value) {
            (LOAD_WORD, 4) => "load the kind of processor (arch)".to_string(),
            (LOAD_WORD, _) => "load the call's number".to_string(),
            (JUMP_IF_EQUAL, AUDIT_ARCH) => format!("if it is {}, go on at 3", arch::NAME),
            (JUMP_IF_EQUAL, n) => {
                let to = i + 1 + step.jump_true as usize;
                format!("if it is {n} ({}), go to {to}", arch::call_name(n as u64))
            }
            (_, ALLOW) => "answer ALLOW: let the call run".to_string(),
            _ => "answer TRACE: stop for khoji".to_string(),
        };
        say(&format!("FILTER {i}: {text}"));
    }
}

impl Tracer {
    /// Read --filter: the names of the calls to stop at.
    pub fn set_filter(&mut self, opts: &[(String, String)]) -> io::Result<()> {
        let Some(names) = value(opts, "--filter") else { return Ok(()) };
        for name in names.split(',') {
            let number = arch::call_number(name).ok_or(io::Error::other(format!("no call named {name}")))?;
            self.filter.push(name.to_string());
            self.stop_at.push(number);
        }
        // ch04 family: khoji needs to see the calls in which a program waits.
        if self.follow {
            for name in crate::family::WAITING {
                self.stop_at.push(arch::call_number(name).unwrap());
            }
        }
        if value(opts, "--show-filter").is_some() {
            show(&filter(&self.stop_at));
        }
        Ok(())
    }

    /// The filter to put on the program: none if there is no --filter.
    pub fn filter_program(&self) -> Vec<Instruction> {
        if self.filter.is_empty() { Vec::new() } else { filter(&self.stop_at) }
    }
}
