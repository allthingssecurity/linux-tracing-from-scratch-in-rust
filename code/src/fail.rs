//! --fail CALL=ERROR and --answer CALL=NUMBER: a fire drill. khoji changes
//! the first such call, to see what the program does when things go wrong.
//! For a failure, khoji stops the call from running at all (it changes its
//! number to -1, which is no call), then gives back the error at the exit.
use crate::sys::{self, CallInfo};
use crate::trace::{Call, Tracer};
use std::io;

/// "write=ENOSPC" → ("write", "ENOSPC").
fn split(text: &str) -> io::Result<(String, String)> {
    let (name, value) = text.split_once('=').ok_or(io::Error::other(format!("{text}: write CALL=VALUE")))?;
    Ok((name.to_string(), value.to_string()))
}

/// Put an 8-byte number into the bytes of struct ptrace_syscall_info.
fn put(bytes: &mut [u8; 88], at: usize, value: i64) {
    bytes[at..at + 8].copy_from_slice(&value.to_ne_bytes());
}

impl Tracer {
    /// Read the --fail and --answer options.
    pub fn set_drills(&mut self, opts: &[(String, String)]) -> io::Result<()> {
        for (option, text) in opts {
            if option == "--fail" {
                let (name, error) = split(text)?;
                let number =
                    sys::error_number(&error).ok_or(io::Error::other(format!("no error named {error}")))?;
                self.fails.push((name, number));
            } else if option == "--answer" {
                let (name, answer) = split(text)?;
                let number =
                    answer.parse().map_err(|_| io::Error::other(format!("{answer} is not a number")))?;
                self.answers.push((name, number));
            }
        }
        Ok(())
    }

    /// At the entry of a call: is it the first one to fail? Then skip it.
    /// Is it the first one to get another answer? Then note it.
    pub fn drill_at_entry(&mut self, pid: i32, mut call: Call, info: &CallInfo) -> io::Result<Call> {
        if let Some(i) = self.fails.iter().position(|f| f.0 == call.name) {
            let error = self.fails.remove(i).1;
            let mut bytes = info.bytes;
            put(&mut bytes, 24, -1); // the call's number: -1, no call
            sys::set_syscall_info(pid, &bytes)?;
            self.tell(
                pid,
                &format!("FAIL {} is skipped; it will fail with {}", call.name, sys::error_text(error)),
            );
            call.fail = Some(error);
        } else if let Some(i) = self.answers.iter().position(|a| a.0 == call.name) {
            call.answer = Some(self.answers.remove(i).1);
        }
        Ok(call)
    }

    /// At the exit: give the answer khoji chose, in place of the kernel's.
    /// The program sees only this one. Returns the answer and if it is an error.
    pub fn drill_at_exit(&mut self, pid: i32, call: &Call, info: &CallInfo) -> io::Result<(i64, bool)> {
        let (answer, is_error) = match (call.fail, call.answer) {
            (Some(error), _) => (-(error as i64), true), // the kernel's way: minus the error's number
            (None, Some(answer)) => (answer, false),
            (None, None) => return Ok((info.answer, info.is_error)),
        };
        if let Some(answer) = call.answer {
            self.tell(pid, &format!("ANSWER {} gave {}; khoji makes it {answer}", call.name, info.answer));
        }
        let mut bytes = info.bytes;
        put(&mut bytes, 24, answer);
        bytes[32] = is_error as u8;
        sys::set_syscall_info(pid, &bytes)?;
        Ok((answer, is_error))
    }
}
